use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use dictator_core::AgentBackend;
use dictator_dictation::{
    accept_cleanup_digit_guard, transcribe_local_whisper_with_hints, AudioCapture, DotScopeStage,
};
use dictator_guard::sanitize::{fence_untrusted, strip_history_markers, strip_media_lines};
use dictator_guard::{ActionRule, TelegramPolicy};
use dictator_ipc::{serve_ipc, IpcRequest, IpcResponse};
use dictator_models::{probe_provider_models, HfClient, HfModelFile, LocalModelFile};
use dictator_proxy::{effective_context_window, start_proxy, ProxyPolicy, ProxyState, UpstreamTarget};
use dictator_sandbox::{host_memory_stats, host_system_metrics, run_sandboxed, SandboxSpec};
use dictator_telegram::{
    classify_intake_scoped, conversation_key, is_stop_command, split_message, BotOwner,
    BotUpdate, IntakeDecision, PairingOutcome, TelegramBotClient,
};
use dictator_vault::SecretVault;

use crate::agent::{
    resume_agent_turn, resume_agent_turn_with_reason, run_agent_turn, transcribe_voice_bytes,
    AgentEnv, AgentTurnOutcome, PausedAgentTurn,
};
use crate::desktop_os::{
    apply_dictation_output, play_dictation_tone, spawn_hotkey_watcher, spawn_windows_tray,
};
use crate::state::{
    AppEvent, AppState, BotEvent, ChatMessage, DeepMemoryInstallState, DownloadState,
    PendingChatConfirm,
};

impl AppState {
    pub fn start_background_services(&mut self) {
        self.restart_proxy();
        self.start_ipc_server();
        let current = self.config.provider.clone();
        self.probe_provider(&current);
        let _ = spawn_hotkey_watcher(std::sync::Arc::clone(&self.hotkey_spec), self.tx.clone());
        self.tray_active = spawn_windows_tray(self.tx.clone());
        self.keep_awake_guard
            .sync(self.config.keep_awake && self.agent_running);
    }

    pub fn secret_name_for_provider(provider_id: &str) -> &'static str {
        match provider_id {
            "openrouter" => "OPENROUTER_API_KEY",
            "anthropic" => "ANTHROPIC_API_KEY",
            "openai" => "OPENAI_API_KEY",
            "aimlapi" => "AIMLAPI_API_KEY",
            "xai" => "XAI_API_KEY",
            "custom" => "CUSTOM_API_KEY",
            _ => "LOCAL_API_KEY",
        }
    }

    pub fn remove_provider_key(&mut self, provider_id: &str) -> bool {
        if self.config.provider == provider_id {
            self.error = Some("Switch to a different active model provider before disconnecting this account.".into());
            return false;
        }
        let key_name = Self::secret_name_for_provider(provider_id);
        let guard = self.vault.read().unwrap_or_else(|e| e.into_inner());
        let Some(v) = guard.as_ref() else {
            self.error = Some("Unlock Vault before removing stored API keys.".into());
            return false;
        };
        if let Err(err) = v.remove(key_name) {
            self.error = Some(format!("Vault refused to remove {key_name}: {err}"));
            return false;
        }
        drop(guard);
        self.provider_probes.remove(provider_id);
        self.notice = Some(format!("Removed {key_name} from SecretVault"));
        true
    }

    pub fn copy_last_dictation(&mut self, ctx: Option<&eframe::egui::Context>) {
        let text = self
            .dictation_history
            .latest()
            .map(str::to_string)
            .unwrap_or_else(|| self.last_transcript.clone());
        if text.trim().is_empty() {
            return;
        }
        apply_dictation_output(&text, true, false);
        if let Some(c) = ctx {
            c.copy_text(text);
        }
        self.notice = Some("Copied last dictation".into());
    }

    fn build_upstream_target(&self) -> UpstreamTarget {
        let provider = self.current_provider();
        let mut allowed = HashSet::new();
        if !self.config.model.is_empty() {
            allowed.insert(self.config.model.clone());
        }
        if !self.config.fast_model.is_empty() {
            allowed.insert(self.config.fast_model.clone());
        }
        UpstreamTarget {
            base_url: self.effective_base_url(),
            secret_name: Self::secret_name_for_provider(&provider.id).into(),
            provider,
            placeholder_token: self.proxy_token.clone(),
            policy: ProxyPolicy {
                default_model: self.config.model.clone(),
                allowed_models: allowed,
                max_tokens: self.config.max_tokens,
            },
            daily_limit: self.config.daily_limit,
            custom_api: self.config.custom_api,
            custom_sends_effort: self.config.custom_sends_effort,
            reasoning_effort: self.config.reasoning_effort,
            prompt_cache_key: Some(format!("dictator-{}", self.config.provider)),
            remote_mode: self.config.is_remote_backend(),
            remote_token: zeroize::Zeroizing::new(self.remote_proxy_bearer_token()),
        }
    }

    pub fn sync_proxy_target(&self) {
        if let Some(proxy) = self.proxy_state.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
            *proxy.target.write().unwrap_or_else(|e| e.into_inner()) = self.build_upstream_target();
        }
    }

    pub fn restart_proxy(&mut self) {
        if let Some(handle) = self.proxy_handle.take() {
            handle.abort();
        }
        let vault_opt = self.vault.read().unwrap_or_else(|e| e.into_inner()).clone();
        let vault = match vault_opt {
            Some(v) => v,
            None => match SecretVault::open(
                self.paths.data_dir.join(".locked-ephemeral"),
                b"ephemeral-locked-session",
            ) {
                Ok(v) => Arc::new(v),
                Err(err) => {
                    self.error = Some(err.to_string());
                    return;
                }
            },
        };
        let target = self.build_upstream_target();
        let Ok(proxy_inner) = ProxyState::new(
            target,
            vault,
            Arc::clone(&self.usage),
            Arc::clone(&self.journal),
        ) else {
            return;
        };
        let proxy = Arc::new(proxy_inner);
        *self.proxy_state.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(&proxy));
        let tx = self.tx.clone();
        let result = self.runtime.block_on(start_proxy(0, proxy));
        match result {
            Ok((addr, handle)) => {
                self.proxy_port = addr.port();
                self.proxy_handle = Some(handle);
                let _ = tx.send(AppEvent::ProxyReady(Ok(addr.port())));
            }
            Err(err) => {
                let _ = tx.send(AppEvent::ProxyReady(Err(err.to_string())));
            }
        }
    }

    pub fn sync_ipc_snapshot(&self) {
        let mut snap = self.ipc_snapshot.write().unwrap_or_else(|e| e.into_inner());
        snap.running = self.agent_running;
        snap.provider = self.config.provider.clone();
        snap.model = self.config.model.clone();
    }

    fn start_ipc_server(&mut self) {
        let endpoint = self.paths.ipc_endpoint();
        self.start_ipc_server_on(&endpoint);
    }

    pub fn start_ipc_server_on(&mut self, endpoint: &str) {
        if self.ipc_handle.is_some() {
            return;
        }
        self.sync_ipc_snapshot();
        let usage = Arc::clone(&self.usage);
        let snap_ref = Arc::clone(&self.ipc_snapshot);
        let tx = self.tx.clone();
        if let Ok(handle) = self.runtime.block_on(serve_ipc(endpoint, move |req| match req {
            IpcRequest::Ping => IpcResponse::Ok { message: "pong".into() },
            IpcRequest::Status => {
                let snap = snap_ref.read().unwrap_or_else(|e| e.into_inner()).clone();
                IpcResponse::State {
                    running: snap.running,
                    provider: snap.provider,
                    model: snap.model,
                    requests_today: usage.used_today(),
                }
            }
            IpcRequest::StartAgent => {
                snap_ref.write().unwrap_or_else(|e| e.into_inner()).running = true;
                let _ = tx.send(AppEvent::IpcCommand(IpcRequest::StartAgent));
                IpcResponse::Ok { message: "starting agent".into() }
            }
            IpcRequest::StopAgent => {
                snap_ref.write().unwrap_or_else(|e| e.into_inner()).running = false;
                let _ = tx.send(AppEvent::IpcCommand(IpcRequest::StopAgent));
                IpcResponse::Ok { message: "stopping agent".into() }
            }
            IpcRequest::ToggleDictation => {
                let _ = tx.send(AppEvent::IpcCommand(IpcRequest::ToggleDictation));
                IpcResponse::Ok { message: "toggled dictation".into() }
            }
            IpcRequest::ShowSection { ref section } => {
                let _ = tx.send(AppEvent::IpcCommand(IpcRequest::ShowSection {
                    section: section.clone(),
                }));
                IpcResponse::Ok { message: format!("opened {section}") }
            }
            IpcRequest::SelectModel { ref provider, ref model } => {
                if dictator_models::ModelProvider::by_id(provider).is_some() {
                    let mut snap = snap_ref.write().unwrap_or_else(|e| e.into_inner());
                    snap.provider = provider.clone();
                    if !model.is_empty() {
                        snap.model = model.clone();
                    }
                    let _ = tx.send(AppEvent::IpcCommand(IpcRequest::SelectModel {
                        provider: provider.clone(),
                        model: model.clone(),
                    }));
                    IpcResponse::Ok { message: format!("{provider}/{model}") }
                } else {
                    IpcResponse::Err {
                        message: format!("unknown provider: {provider}"),
                    }
                }
            }
        })) {
            self.ipc_handle = Some(handle);
        }
    }

    pub fn probe_provider(&mut self, provider_id: &str) {
        let Some(provider) = self
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .cloned()
        else {
            return;
        };
        let base_url = if (provider.id == self.config.provider || provider.is_custom)
            && !self.config.custom_base_url.is_empty()
        {
            self.config.custom_base_url.clone()
        } else {
            provider.base_url.clone()
        };
        if base_url.trim().is_empty() {
            return;
        }
        let secret_opt = self.read_vault_secret(Self::secret_name_for_provider(&provider.id));
        if !provider.is_local && !provider.is_custom && secret_opt.is_none() {
            return;
        }
        self.model_probe_rev = self.model_probe_rev.saturating_add(1);
        let revision = self.model_probe_rev;
        self.provider_probe_revs.insert(provider.id.clone(), revision);
        let key = secret_opt.unwrap_or_else(|| "local".into());
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let pid = provider.id.clone();
            let probed_url = base_url.clone();
            match probe_provider_models(&provider, &base_url, &key).await {
                Ok(res) => {
                    let _ = tx.send(AppEvent::ProviderProbed {
                        provider_id: pid,
                        base_url: probed_url,
                        revision,
                        status: res.status,
                        models: res.models,
                        detected_context: res.detected_context_window,
                    });
                }
                Err(_) => {
                    let _ = tx.send(AppEvent::ProviderProbed {
                        provider_id: pid,
                        base_url: probed_url,
                        revision,
                        status: dictator_models::HealthStatus::NotRunning,
                        models: Vec::new(),
                        detected_context: None,
                    });
                }
            }
        });
    }

    pub fn read_vault_secret(&self, name: &str) -> Option<String> {
        self.vault
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|v| v.get(name))
            .map(|z| z.to_string())
    }

    pub fn search_hf(&mut self) {
        let query = self.hf_query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.hf_searching = true;
        self.hf_selected_repo = None;
        self.hf_files.clear();
        let token = self.read_vault_secret("HF_TOKEN");
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let res = match HfClient::new() {
                Ok(client) => client
                    .search_gguf(&query, 12, token.as_deref())
                    .await
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(AppEvent::HfSearchDone(res));
        });
    }

    pub fn load_hf_files(&mut self, repo_id: String) {
        self.hf_selected_repo = Some(repo_id.clone());
        self.hf_loading_files = true;
        self.hf_files.clear();
        let token = self.read_vault_secret("HF_TOKEN");
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let res = match HfClient::new() {
                Ok(client) => client
                    .list_gguf_files(&repo_id, token.as_deref())
                    .await
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(AppEvent::HfRepoFiles { repo_id, result: res });
        });
    }

    pub fn download_hf_file(&mut self, repo_id: String, file: HfModelFile) {
        if self.hf_download.is_some() {
            return;
        }
        let filename = file.rfilename.clone();
        self.hf_download = Some(DownloadState {
            repo_id: repo_id.clone(),
            filename: filename.clone(),
            received: 0,
            total: file.size,
        });
        let dest = self.paths.models_dir.clone();
        let token = self.read_vault_secret("HF_TOKEN");
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let result = match HfClient::new() {
                Ok(client) => {
                    let progress_tx = tx.clone();
                    let repo_c = repo_id.clone();
                    let file_c = filename.clone();
                    client
                        .download_file(
                            &repo_id,
                            &filename,
                            &dest,
                            file.sha256.as_deref(),
                            token.as_deref(),
                            move |received, total| {
                                let _ = progress_tx.send(AppEvent::HfDownloadProgress(DownloadState {
                                    repo_id: repo_c.clone(),
                                    filename: file_c.clone(),
                                    received,
                                    total,
                                }));
                            },
                        )
                        .await
                        .map(|p| p.to_string_lossy().into_owned())
                        .map_err(|e| e.to_string())
                }
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(AppEvent::HfDownloadDone { result });
        });
    }

    pub fn activate_local_model(&mut self, item: &LocalModelFile) {
        if item.is_speech {
            self.config.whisper_model = item.path.to_string_lossy().into_owned();
            self.record_activity("model", "ok", &format!("whisper set to {}", item.id));
            self.notice = Some(format!("Selected speech model {}", item.id));
            return;
        }
        self.config.provider = "hf-local".into();
        self.config.model = item.id.clone();
        let llama_bin = self.paths.find_binary(&["llama-server"]);
        let res = self
            .llama_server
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .ensure_started_with_bin(&item.path, 8080, llama_bin.as_deref());
        match res {
            Ok(()) => {
                self.record_activity("model", "ok", &format!("loaded local gguf {}", item.id));
                self.notice = Some(format!("Activated {}", item.id));
            }
            Err(err) => {
                self.error = Some(err.to_string());
            }
        }
    }

    pub fn ensure_local_hf_server_if_needed(&mut self) {
        if self.config.provider != "hf-local" || self.config.model.is_empty() {
            return;
        }
        if let Some(item) = self
            .local_models
            .iter()
            .find(|m| !m.is_speech && m.id == self.config.model)
            .cloned()
        {
            let llama_bin = self.paths.find_binary(&["llama-server"]);
            let _ = self
                .llama_server
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .ensure_started_with_bin(&item.path, 8080, llama_bin.as_deref());
        }
    }

    pub fn build_agent_env(&self) -> AgentEnv {
        let detected_ctx = self.provider_context_windows.get(&self.config.provider).copied();
        let context_window = effective_context_window(self.config.custom_context_window, detected_ctx);
        let enabled_plugins_summary = self
            .plugins
            .iter()
            .filter(|p| p.enabled)
            .map(|p| (p.title.to_string(), p.summary.to_string()))
            .collect();
        let phone_api_key = self.read_vault_secret(self.config.phone_provider.secret_name());
        let phone_from = self
            .config
            .phone_from_by_provider
            .get(self.config.phone_provider.as_str())
            .cloned()
            .filter(|s| !s.trim().is_empty());
        AgentEnv {
            workspace: self.paths.data_dir.clone(),
            db_path: self.paths.db_file(),
            backend: self.backend,
            execution_backend: self.config.backend,
            internet_access: self.config.internet_access,
            sandbox_memory_mb: self.config.sandbox_memory_mb,
            auto_approve: self.config.auto_approve,
            lockdown: self.config.lockdown,
            mcp_servers: self.mcp_servers.clone(),
            proxy_port: self.proxy_port,
            proxy_token: self.proxy_token.clone(),
            provider: self.config.provider.clone(),
            model: self.config.model.clone(),
            max_tokens: self.config.max_tokens,
            context_window,
            is_tainted_session: false,
            enabled_plugins_summary,
            custom_instructions: self.config.custom_instructions.clone(),
            tool_rules: self.config.tool_rules.clone(),
            phone_provider: self.config.phone_provider,
            phone_api_key,
            phone_from,
            language: self.config.language,
            update_window_open: self.update_window.is_open(),
        }
    }

    pub fn reset_chat_session(&mut self) {
        self.chat_generation = self.chat_generation.saturating_add(1);
        self.chat_messages.clear();
        self.chat_pending_queue.clear();
        self.chat_error = None;
        self.chat_busy = false;
    }

    pub fn set_agent_backend(&mut self, next: AgentBackend) {
        if self.config.backend == next {
            return;
        }
        self.config.backend = next;
        self.chat_generation = self.chat_generation.saturating_add(1);
        self.chat_pending_queue.clear();
        self.sync_proxy_target();
    }

    pub fn send_chat_message(&mut self) {
        let prompt = self.chat_input.trim().to_string();
        if prompt.is_empty() || self.chat_busy || self.proxy_port == 0 {
            return;
        }
        self.chat_input.clear();
        self.chat_error = None;
        self.chat_busy = true;
        self.chat_messages.push(ChatMessage { role: "user".into(), content: prompt });
        self.llama_server.lock().unwrap_or_else(|e| e.into_inner()).touch();
        let history: Vec<serde_json::Value> = self
            .chat_messages
            .iter()
            .rev()
            .take(20)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| serde_json::json!({ "role": m.role, "content": m.content }))
            .collect();
        let env = self.build_agent_env();
        let generation = self.chat_generation;
        self.ensure_local_hf_server_if_needed();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let result = run_agent_turn(env, history, false).await;
            let _ = tx.send(AppEvent::ChatTurnDone { generation, result });
        });
    }

    pub fn approve_chat_tool(&mut self, approved: bool) {
        self.resolve_chat_confirm(approved, false);
    }

    pub fn deny_chat_tool_never(&mut self) {
        self.resolve_chat_confirm(false, true);
    }

    pub fn resolve_chat_confirm(&mut self, approved: bool, remember_never: bool) {
        let Some(confirm) = self.chat_pending_queue.pop_front() else {
            return;
        };
        if remember_never {
            self.config.tool_rules.insert(confirm.tool_name.clone(), "never".into());
            self.record_activity("guard", "ok", &format!("set {} rule to Never", confirm.tool_name));
        }
        if self.chat_busy {
            return;
        }
        self.chat_busy = true;
        let generation = self.chat_generation;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let result = resume_agent_turn_with_reason(confirm.paused, approved, remember_never, false).await;
            let _ = tx.send(AppEvent::ChatTurnDone { generation, result });
        });
    }

    pub fn switch_phone_provider(&mut self, next: dictator_core::PhoneCallProviderId) {
        if self.config.phone_provider == next {
            return;
        }
        let prev = self.config.phone_provider;
        self.config.phone_provider = next;
        if let Err(err) = self.config.save(&self.paths.config_file()) {
            self.config.phone_provider = prev;
            self.error = Some(err.to_string());
            return;
        }
        self.saved_config = self.config.clone();
        self.phone_from_input = self
            .config
            .phone_from_by_provider
            .get(next.as_str())
            .cloned()
            .unwrap_or_default();
        self.phone_test_status = None;
        self.chat_pending_queue.retain(|c| c.tool_name != "phone_call");
    }

    pub fn validate_active_phone_key(&mut self) {
        if self.phone_testing {
            return;
        }
        let provider = self.config.phone_provider;
        let Some(key) = self.read_vault_secret(provider.secret_name()) else {
            self.error = Some(format!("Save {} in SecretVault first", provider.secret_name()));
            return;
        };
        self.phone_testing = true;
        self.phone_test_status = Some("Checking...".into());
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let res = dictator_models::validate_phone_key(provider, &key).await;
            let _ = tx.send(AppEvent::PhoneKeyValidated(res));
        });
    }

    pub fn generate_remote_credentials(&mut self) {
        let (agent_key, proxy_token) = self.new_remote_pair_secrets();
        {
            let guard = self.vault.read().unwrap_or_else(|e| e.into_inner());
            if let Some(v) = guard.as_ref() {
                let _ = v.set("REMOTE_AGENT_KEY", &agent_key);
                let _ = v.set("REMOTE_PROXY_TOKEN", &proxy_token);
            }
        }
        self.remote_credentials_script = dictator_sandbox::build_remote_credentials_script(
            &agent_key,
            &proxy_token,
            self.config.remote_agent_port,
            self.config.remote_proxy_port,
        );
        self.sync_proxy_target();
        self.record_activity("remote", "ok", "generated remote SSH credentials script");
        self.notice = Some("Generated remote SSH credentials script".into());
    }

    pub fn reset_chatgpt_account(&mut self) {
        self.config.chatgpt_meta.clear_for_account_switch();
        {
            let guard = self.vault.read().unwrap_or_else(|e| e.into_inner());
            if let Some(v) = guard.as_ref() {
                let _ = v.remove("CHATGPT_OAUTH_TOKEN");
                let _ = v.remove("CHATGPT_REGISTRATION_JSON");
            }
        }
        self.sync_proxy_target();
        self.record_activity("chatgpt", "ok", "cleared ChatGPT OAuth session metadata");
        self.notice = Some("Cleared ChatGPT account registration so next sign-in can pick any account".into());
    }

    pub fn start_deep_memory_install(&mut self) {
        if self.config.is_remote_backend() {
            self.error = Some("Deep Memory cannot be installed in Remote SSH mode".into());
            return;
        }
        if matches!(self.deep_memory_install, DeepMemoryInstallState::Installing { .. }) {
            return;
        }
        self.deep_memory_install = DeepMemoryInstallState::Installing {
            progress: 0.15,
            stage: "Preparing SQLite FTS index...".into(),
        };
        let db_path = self.paths.db_file();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let _ = tx.send(AppEvent::DeepMemoryProgress {
                progress: 0.5,
                stage: "Initializing local tables...".into(),
            });
            let res = dictator_sandbox::MemoryStore::open(&db_path)
                .map(|_| ())
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::DeepMemoryDone(res));
        });
    }

    pub fn run_sandbox_command(&mut self) {
        let raw = self.sandbox_cmd.trim().to_string();
        if raw.is_empty() || self.sandbox_running {
            return;
        }
        self.terminal_log.push(format!("~/work $ {raw}"));
        if self.terminal_log.len() > 80 {
            let trim = self.terminal_log.len() - 80;
            self.terminal_log.drain(0..trim);
        }
        self.sandbox_running = true;
        self.sandbox_output = None;
        let (program, args) = shell_command(&raw);
        let spec = SandboxSpec {
            program,
            args,
            workspace: self.paths.data_dir.clone(),
            internet_access: self.config.internet_access,
            memory_mb: self.config.sandbox_memory_mb,
            timeout_secs: 20,
            env: Vec::new(),
        };
        let backend = self.backend;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let out = run_sandboxed(backend, &spec).await.map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::SandboxCompleted(out));
        });
    }

    pub fn test_dictation_sound(&self) {
        play_dictation_tone(
            dictator_dictation::DictationTone::Done,
            self.config.dictation_sounds,
            self.config.dictation_sound_volume_pct,
        );
    }

    pub fn cancel_dictation(&mut self) {
        if let Some(cap) = self.capture.take() {
            let _ = cap.finish();
            self.dot_scope.stage = DotScopeStage::Done;
            play_dictation_tone(
                dictator_dictation::DictationTone::Cancel,
                self.config.dictation_sounds,
                self.config.dictation_sound_volume_pct,
            );
        }
    }

    pub fn resolve_whisper_model_path(&self) -> PathBuf {
        let configured = Path::new(&self.config.whisper_model);
        if configured.is_file() {
            return configured.to_path_buf();
        }
        if let Some(speech) = self.local_models.iter().find(|m| m.is_speech && m.path.is_file()) {
            return speech.path.clone();
        }
        configured.to_path_buf()
    }

    pub fn toggle_dictation(&mut self) {
        if let Some(cap) = self.capture.take() {
            self.dot_scope.stage = DotScopeStage::Processing;
            play_dictation_tone(
                dictator_dictation::DictationTone::Stop,
                self.config.dictation_sounds,
                self.config.dictation_sound_volume_pct,
            );
            let model_path = self.resolve_whisper_model_path();
            let lang = self.config.speech_language.clone();
            let shortlist = self.config.whisper_languages.clone();
            let hints = self.dictation_vocab.hints.clone();
            let whisper_bin = self.paths.find_binary(&["whisper-cli", "whisper-cpp", "main"]);
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let res = match cap.finish() {
                    Ok(samples) => transcribe_local_whisper_with_hints(
                        &samples,
                        &model_path,
                        &lang,
                        &shortlist,
                        &hints,
                        whisper_bin.as_deref(),
                    )
                    .map_err(|e| e.to_string()),
                    Err(err) => Err(err.to_string()),
                };
                let _ = tx.send(AppEvent::WhisperCompleted(res));
            });
            return;
        }
        if !self.binary_available("whisper-cli") {
            self.dot_scope.stage = DotScopeStage::Failed;
            self.error = Some(
                crate::l10n::tr(
                    self.config.language,
                    "Сначала установите whisper-cli во вкладке Диктовка или Обновления.",
                    "Install whisper-cli in Dictation or Updates first.",
                )
                .into(),
            );
            play_dictation_tone(
                dictator_dictation::DictationTone::Error,
                self.config.dictation_sounds,
                self.config.dictation_sound_volume_pct,
            );
            return;
        }
        if !self.resolve_whisper_model_path().is_file() {
            self.dot_scope.stage = DotScopeStage::Failed;
            self.error = Some(
                crate::l10n::tr(
                    self.config.language,
                    "Сначала скачайте модель Whisper Tiny во вкладке Диктовка.",
                    "Download the Whisper Tiny model in Dictation first.",
                )
                .into(),
            );
            play_dictation_tone(
                dictator_dictation::DictationTone::Error,
                self.config.dictation_sounds,
                self.config.dictation_sound_volume_pct,
            );
            return;
        }
        let dev = self.config.dictation_device.clone();
        match AudioCapture::start_on(Some(&dev)) {
            Ok(cap) => {
                self.capture = Some(cap);
                self.dot_scope.stage = DotScopeStage::Recording;
                self.error = None;
                play_dictation_tone(
                    dictator_dictation::DictationTone::Start,
                    self.config.dictation_sounds,
                    self.config.dictation_sound_volume_pct,
                );
            }
            Err(err) => {
                self.dot_scope.stage = DotScopeStage::Failed;
                self.error = Some(err.to_string());
                play_dictation_tone(
                    dictator_dictation::DictationTone::Error,
                    self.config.dictation_sounds,
                    self.config.dictation_sound_volume_pct,
                );
            }
        }
    }

    pub fn start_telegram_bot(&mut self) {
        self.stop_telegram_bot();
        let Some(token) = self.read_vault_secret("TELEGRAM_BOT_TOKEN") else {
            self.bot_error = Some("Unlock Vault and save TELEGRAM_BOT_TOKEN first".into());
            return;
        };
        let client = match TelegramBotClient::new(token) {
            Ok(c) => c,
            Err(err) => {
                self.bot_error = Some(err.to_string());
                return;
            }
        };
        self.bot_error = None;
        self.bot_running = true;
        let pairing = Arc::clone(&self.pairing);
        let owner_init = self.telegram.owner.clone();
        let policy = self.telegram.policy.clone();
        let lockdown = self.config.lockdown;
        let env = self.build_agent_env();
        let whisper_model = self.resolve_whisper_model_path();
        let whisper_bin = self.paths.find_binary(&["whisper-cli", "whisper-cpp", "main"]);
        let speech_lang = self.config.speech_language.clone();
        let tx = self.tx.clone();
        let handle = self.runtime.spawn(async move {
            run_bot_loop(
                client,
                pairing,
                owner_init,
                policy,
                lockdown,
                env,
                whisper_model,
                whisper_bin,
                speech_lang,
                tx,
            )
            .await;
        });
        self.bot_task = Some(handle);
    }

    pub fn stop_telegram_bot(&mut self) {
        if let Some(handle) = self.bot_task.take() {
            handle.abort();
        }
        self.bot_running = false;
        self.bot_username = None;
    }

    pub fn toggle_agent_running(&mut self) {
        if self.agent_running {
            self.agent_running = false;
            self.stop_telegram_bot();
            self.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
            if let Some(handle) = self.proxy_handle.take() {
                handle.abort();
            }
            self.proxy_port = 0;
            self.record_activity("agent", "ok", "stopped local agent");
            self.notice = Some("Agent stopped".into());
        } else {
            self.agent_running = true;
            self.restart_proxy();
            if self.telegram.policy.enabled && self.read_vault_secret("TELEGRAM_BOT_TOKEN").is_some() {
                self.start_telegram_bot();
            }
            self.record_activity("agent", "ok", "started local agent");
            self.notice = Some("Agent running".into());
        }
    }

    pub fn tick(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ev);
        }
        if self.last_stats_poll.elapsed().as_secs() >= 2 {
            self.host_stats = host_memory_stats();
            self.sys_metrics = host_system_metrics(&self.paths.data_dir);
            self.last_stats_poll = Instant::now();
            self.llama_server
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unload_if_idle(self.config.auto_unload_idle_secs);
        }
        self.keep_awake_guard
            .sync(self.config.keep_awake && self.agent_running);
        {
            let mut hk = self.hotkey_spec.lock().unwrap_or_else(|e| e.into_inner());
            if hk.hotkey != self.config.dictation_hotkey
                || hk.side != self.dictation_side
                || hk.toggle_mode != self.config.dictation_toggle_mode
                || hk.enabled != self.dictation_enabled
            {
                hk.hotkey = self.config.dictation_hotkey.clone();
                hk.side = self.dictation_side;
                hk.toggle_mode = self.config.dictation_toggle_mode;
                hk.enabled = self.dictation_enabled;
            }
        }
        self.save_config_if_dirty();
        self.sync_ipc_snapshot();
    }

    fn handle_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::ProxyReady(Ok(port)) => self.proxy_port = port,
            AppEvent::ProxyReady(Err(err)) => self.error = Some(err),
            AppEvent::ProviderProbed {
                provider_id,
                base_url,
                revision,
                status,
                models,
                detected_context,
            } => {
                if self.provider_probe_revs.get(&provider_id).copied().unwrap_or(0) != revision {
                    return;
                }
                if let Some(ctx) = detected_context {
                    self.provider_context_windows.insert(provider_id.clone(), ctx);
                }
                let key = format!("{provider_id}|{base_url}");
                let (eff_status, eff_models) = self.probe_health.record(&key, status, models);
                self.provider_probes.insert(provider_id, (eff_status, eff_models));
            }
            AppEvent::HfSearchDone(Ok(repos)) => {
                self.hf_searching = false;
                self.hf_repos = repos;
            }
            AppEvent::HfSearchDone(Err(err)) => {
                self.hf_searching = false;
                self.error = Some(err);
            }
            AppEvent::HfRepoFiles { repo_id, result } => {
                self.hf_loading_files = false;
                if self.hf_selected_repo.as_deref() == Some(&repo_id) {
                    match result {
                        Ok(files) => self.hf_files = files,
                        Err(err) => self.error = Some(err),
                    }
                }
            }
            AppEvent::HfDownloadProgress(progress) => self.hf_download = Some(progress),
            AppEvent::HfDownloadDone { result } => {
                self.hf_download = None;
                match result {
                    Ok(path) => {
                        self.refresh_local_models();
                        if let Some(item) = self
                            .local_models
                            .iter()
                            .find(|m| m.path.to_string_lossy() == path)
                            .cloned()
                            && item.is_speech
                        {
                            self.config.whisper_model = path.clone();
                        }
                        self.record_activity("hf", "ok", &format!("downloaded {path}"));
                        self.notice = Some("Model downloaded cleanly".into());
                    }
                    Err(err) => self.error = Some(err),
                }
            }
            AppEvent::ChatTurnDone { generation, result } => {
                if generation != self.chat_generation {
                    return;
                }
                self.chat_busy = false;
                match result {
                    Ok(AgentTurnOutcome::Completed { reply, attachments }) => {
                        let (clean_reply, _) = strip_media_lines(&strip_history_markers(&reply));
                        let extra = if attachments.is_empty() {
                            String::new()
                        } else {
                            let names: Vec<String> = attachments.into_iter().map(|a| a.0).collect();
                            format!("\n[attached: {}]", names.join(", "))
                        };
                        self.chat_messages.push(ChatMessage {
                            role: "assistant".into(),
                            content: format!("{clean_reply}{extra}"),
                        });
                        self.reload_memories();
                        self.reload_activities();
                        self.refresh_workspace_files();
                    }
                    Ok(AgentTurnOutcome::NeedsConfirmation { summary, paused }) => {
                        self.chat_confirm_seq = self.chat_confirm_seq.saturating_add(1);
                        let id = self.chat_confirm_seq;
                        let tool_name = paused.confirm_tool_name();
                        let update_host_warning = paused.update_host_warning();
                        self.chat_pending_queue.push_back(PendingChatConfirm {
                            id,
                            tool_name,
                            summary,
                            update_host_warning,
                            paused,
                        });
                    }
                    Err(err) => self.chat_error = Some(err),
                }
            }
            AppEvent::SandboxCompleted(res) => {
                self.sandbox_running = false;
                match res {
                    Ok(out) => {
                        for line in out.stdout.lines().take(24) {
                            self.terminal_log.push(line.to_string());
                        }
                        for line in out.stderr.lines().take(12) {
                            self.terminal_log.push(format!("err: {line}"));
                        }
                        if self.terminal_log.len() > 80 {
                            let trim = self.terminal_log.len() - 80;
                            self.terminal_log.drain(0..trim);
                        }
                        self.record_activity("sandbox", "ok", &format!("exit {}", out.exit_code));
                        self.sandbox_output = Some(out);
                    }
                    Err(err) => {
                        self.terminal_log.push(format!("error: {err}"));
                        self.error = Some(err);
                    }
                }
            }
            AppEvent::WhisperCompleted(res) => match res {
                Ok(raw_text) => {
                    self.dot_scope.stage = DotScopeStage::Done;
                    let text = self.dictation_vocab.apply(&raw_text);
                    self.last_transcript = text.clone();
                    if !text.is_empty() {
                        self.dictation_history.set_limit(self.config.dictation_history_limit);
                        self.dictation_history.record(&text, Self::now_secs());
                        play_dictation_tone(
                            dictator_dictation::DictationTone::Done,
                            self.config.dictation_sounds,
                            self.config.dictation_sound_volume_pct,
                        );
                        self.record_activity("dictation", "ok", "local whisper transcript");
                        if self.dictation_ai_cleanup && self.proxy_port > 0 {
                            let port = self.proxy_port;
                            let token = self.proxy_token.clone();
                            let model = if self.config.model.is_empty() { "default".to_string() } else { self.config.model.clone() };
                            let tx = self.tx.clone();
                            let fallback = text.clone();
                            let original = text.clone();
                            let sys_prompt = self.dictation_vocab.format_cleanup_system_prompt(
                                "Fix dictation punctuation and typos only. Output the cleaned text only.",
                            );
                            self.runtime.spawn(async move {
                                let msgs = vec![
                                    serde_json::json!({ "role": "system", "content": sys_prompt }),
                                    serde_json::json!({ "role": "user", "content": text }),
                                ];
                                match request_proxy_completion(port, &token, &model, 512, msgs).await {
                                    Ok(cleaned) if !cleaned.trim().is_empty() => {
                                        let _ = tx.send(AppEvent::TranscriptCleaned {
                                            original,
                                            result: Ok(cleaned),
                                        });
                                    }
                                    _ => {
                                        let _ = tx.send(AppEvent::TranscriptCleaned {
                                            original,
                                            result: Err(fallback),
                                        });
                                    }
                                }
                            });
                        } else {
                            apply_dictation_output(
                                &text,
                                self.config.dictation_copy_only,
                                self.config.dictation_restore_clipboard,
                            );
                        }
                    }
                }
                Err(err) => {
                    self.dot_scope.stage = DotScopeStage::Failed;
                    self.error = Some(err);
                    play_dictation_tone(
                        dictator_dictation::DictationTone::Error,
                        self.config.dictation_sounds,
                        self.config.dictation_sound_volume_pct,
                    );
                }
            },
            AppEvent::TranscriptCleaned { original, result } => {
                let final_text = match result {
                    Ok(cleaned) => {
                        let guarded = accept_cleanup_digit_guard(&original, &cleaned);
                        let applied = self.dictation_vocab.apply(&guarded);
                        self.last_transcript = applied.clone();
                        applied
                    }
                    Err(raw) => raw,
                };
                apply_dictation_output(
                    &final_text,
                    self.config.dictation_copy_only,
                    self.config.dictation_restore_clipboard,
                );
            }
            AppEvent::HotkeyDictationSet(want_start) => {
                if want_start && self.capture.is_none() {
                    self.toggle_dictation();
                } else if !want_start && self.capture.is_some() {
                    self.toggle_dictation();
                }
            }
            AppEvent::HotkeyDictationToggle => self.toggle_dictation(),
            AppEvent::HotkeyDictationCancel => self.cancel_dictation(),
            AppEvent::TrayRestoreWindow => self.pending_restore_window = true,
            AppEvent::TrayQuit => self.pending_quit = true,
            AppEvent::IpcCommand(cmd) => self.handle_ipc_command(cmd),
            AppEvent::UpdateChecked(res) => {
                self.app_update_checking = false;
                match res {
                    Ok(info) => {
                        let tag = info.latest_tag.clone();
                        self.app_update_info = Some(info);
                        self.record_activity("updates", "ok", &format!("checked {tag}"));
                    }
                    Err(err) => self.error = Some(err),
                }
            }
            AppEvent::McpProbed { server_name, tools } => match tools {
                Ok(list) => {
                    let count = list.len();
                    self.mcp_tools_cache.insert(server_name.clone(), list);
                    self.notice = Some(format!("MCP {server_name}: {count} tools available"));
                }
                Err(err) => self.error = Some(format!("MCP {server_name}: {err}")),
            },
            AppEvent::EngineInstalled { engine, result } => {
                self.update_window.close();
                match result {
                    Ok(msg) => {
                        self.record_activity("engine", "ok", &msg);
                        self.notice = Some(format!("{engine} ready in bin dir"));
                    }
                    Err(err) => self.error = Some(err),
                }
            }
            AppEvent::PhoneKeyValidated(res) => {
                self.phone_testing = false;
                match res {
                    Ok(status) => {
                        self.phone_test_status = Some(status.clone());
                        self.notice = Some(status);
                    }
                    Err(err) => {
                        self.phone_test_status = Some(err.clone());
                        self.error = Some(err);
                    }
                }
            }
            AppEvent::DeepMemoryProgress { progress, stage } => {
                self.deep_memory_install = DeepMemoryInstallState::Installing { progress, stage };
            }
            AppEvent::DeepMemoryDone(res) => match res {
                Ok(()) => {
                    self.deep_memory_install = DeepMemoryInstallState::Installed;
                    self.memory_store = dictator_sandbox::MemoryStore::open(&self.paths.db_file()).ok();
                    self.reload_memories();
                    self.notice = Some("Deep Memory ready".into());
                }
                Err(err) => {
                    self.deep_memory_install = DeepMemoryInstallState::Failed(err.clone());
                    self.error = Some(err);
                }
            },
            AppEvent::BotUpdated(bot_ev) => self.handle_bot_event(bot_ev),
        }
    }

    fn handle_ipc_command(&mut self, cmd: IpcRequest) {
        match cmd {
            IpcRequest::StartAgent if !self.agent_running => self.toggle_agent_running(),
            IpcRequest::StopAgent if self.agent_running => self.toggle_agent_running(),
            IpcRequest::ToggleDictation => self.toggle_dictation(),
            IpcRequest::ShowSection { section } => {
                if let Some(sec) = crate::section::Section::from_slug(&section) {
                    self.section = sec;
                    self.pending_restore_window = true;
                }
            }
            IpcRequest::SelectModel { provider, model } => {
                if dictator_models::ModelProvider::by_id(&provider).is_some() {
                    if self.config.provider != provider {
                        self.chat_pending_queue.clear();
                        self.chat_generation = self.chat_generation.saturating_add(1);
                    }
                    self.config.provider = provider.clone();
                    if !model.is_empty() {
                        self.config.model = model;
                    }
                    self.sync_proxy_target();
                    self.probe_provider(&provider);
                    self.sync_ipc_snapshot();
                }
            }
            _ => {}
        }
    }

    fn handle_bot_event(&mut self, ev: BotEvent) {
        match ev {
            BotEvent::Connected(name) => {
                self.bot_username = Some(name);
                self.bot_error = None;
                self.bot_running = true;
                self.record_activity("telegram", "ok", "bot api connected");
            }
            BotEvent::Paired(owner) => {
                self.telegram.owner = Some(owner.clone());
                self.save_telegram_state();
                self.record_activity("telegram", "ok", &format!("paired owner {}", owner.user_id));
            }
            BotEvent::MessageHandled { sender, summary } => {
                self.record_activity("telegram", "ok", &format!("{sender}: {summary}"));
            }
            BotEvent::AlwaysAllowed { action, chat_id, title } => {
                self.telegram
                    .policy
                    .remember_always(&action, Some(chat_id.to_string()), title);
                self.save_telegram_state();
                self.record_activity("telegram", "ok", &format!("always allow {action} in {chat_id}"));
            }
            BotEvent::Error(err) => {
                self.bot_error = Some(err);
                self.bot_running = false;
            }
            BotEvent::Stopped => self.bot_running = false,
        }
    }
}

fn shell_command(raw: &str) -> (String, Vec<String>) {
    #[cfg(target_os = "windows")]
    {
        ("cmd".into(), vec!["/C".into(), raw.into()])
    }
    #[cfg(not(target_os = "windows"))]
    {
        ("/usr/bin/sh".into(), vec!["-c".into(), raw.into()])
    }
}

async fn request_proxy_completion(
    port: u16,
    token: &str,
    model: &str,
    max_tokens: u32,
    messages: Vec<serde_json::Value>,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;
    let payload = serde_json::json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": messages,
    });
    let resp = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        let msg = json["error"]["message"]
            .as_str()
            .unwrap_or("model request failed");
        return Err(msg.to_string());
    }
    Ok(json["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string())
}

struct PendingBotEntry {
    chat_id: i64,
    thread_id: Option<i64>,
    conv_key: String,
    action_kind: String,
    created: Instant,
    action: PendingBotAction,
}

enum PendingBotAction {
    Prompt(String),
    Tool(PausedAgentTurn),
}

struct BotLoopShared {
    client: Arc<TelegramBotClient>,
    policy: tokio::sync::Mutex<TelegramPolicy>,
    histories: tokio::sync::Mutex<HashMap<String, VecDeque<serde_json::Value>>>,
    pending: tokio::sync::Mutex<HashMap<String, PendingBotEntry>>,
    active_turns: tokio::sync::Mutex<HashMap<String, tokio::task::AbortHandle>>,
    seq: AtomicU64,
    lockdown: bool,
    env: AgentEnv,
    tx: mpsc::Sender<AppEvent>,
}

async fn run_bot_loop(
    client: TelegramBotClient,
    pairing: Arc<std::sync::Mutex<dictator_telegram::BotPairing>>,
    mut owner: Option<BotOwner>,
    policy: TelegramPolicy,
    lockdown: bool,
    env: AgentEnv,
    whisper_model: PathBuf,
    whisper_bin: Option<PathBuf>,
    speech_lang: String,
    tx: mpsc::Sender<AppEvent>,
) {
    let client = Arc::new(client);
    let Ok(me) = client.get_me().await else {
        let _ = tx.send(AppEvent::BotUpdated(BotEvent::Error(
            "Telegram bot authentication failed".into(),
        )));
        let _ = tx.send(AppEvent::BotUpdated(BotEvent::Stopped));
        return;
    };
    let name = me.username.unwrap_or(me.first_name);
    let _ = tx.send(AppEvent::BotUpdated(BotEvent::Connected(name.clone())));
    let shared = Arc::new(BotLoopShared {
        client: Arc::clone(&client),
        policy: tokio::sync::Mutex::new(policy),
        histories: tokio::sync::Mutex::new(HashMap::new()),
        pending: tokio::sync::Mutex::new(HashMap::new()),
        active_turns: tokio::sync::Mutex::new(HashMap::new()),
        seq: AtomicU64::new(0),
        lockdown,
        env,
        tx: tx.clone(),
    });
    let mut offset = 0i64;
    let mut outage_logged = false;

    loop {
        let updates = match client.get_updates(offset, 25).await {
            Ok((next, list)) => {
                if next > offset {
                    offset = next;
                }
                if outage_logged {
                    outage_logged = false;
                    let _ = tx.send(AppEvent::BotUpdated(BotEvent::Connected(name.clone())));
                }
                list
            }
            Err(err) => {
                if !outage_logged {
                    outage_logged = true;
                    let _ = tx.send(AppEvent::BotUpdated(BotEvent::Error(err.to_string())));
                }
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                continue;
            }
        };
        {
            let mut pend = shared.pending.lock().await;
            pend.retain(|_, v| v.created.elapsed().as_secs() < 600);
        }
        for upd in updates {
            match upd {
                BotUpdate::Message(msg) => {
                    let allow_groups = shared.policy.lock().await.enabled;
                    match classify_intake_scoped(&msg, owner.as_ref(), allow_groups) {
                        IntakeDecision::PairAttempt(code) => {
                            let now = AppState::now_secs();
                            let outcome = pairing
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .attempt(&code, msg.sender_id, now);
                            if outcome == PairingOutcome::Paired {
                                let new_owner = BotOwner {
                                    user_id: msg.sender_id,
                                    chat_id: msg.chat_id,
                                    name: msg.sender_name,
                                    username: msg.username,
                                };
                                owner = Some(new_owner.clone());
                                let _ = client
                                    .send_message(
                                        msg.chat_id,
                                        "Paired cleanly. Send text or voice messages anytime.",
                                    )
                                    .await;
                                let _ = tx.send(AppEvent::BotUpdated(BotEvent::Paired(new_owner)));
                            }
                        }
                        IntakeDecision::OwnerVoice(file_id) => {
                            let _ = client.send_chat_action(msg.chat_id, "typing").await;
                            match client.download_file(&file_id).await {
                                Ok(bytes) => {
                                    let mdl = whisper_model.clone();
                                    let wbin = whisper_bin.clone();
                                    let slang = speech_lang.clone();
                                    let text = tokio::task::spawn_blocking(move || {
                                        transcribe_voice_bytes(&bytes, &mdl, &slang, wbin.as_ref())
                                    })
                                    .await
                                    .unwrap_or_else(|e| Err(e.to_string()));
                                    match text {
                                        Ok(spoken) if !spoken.trim().is_empty() => {
                                            spawn_owner_prompt(
                                                Arc::clone(&shared),
                                                msg.chat_id,
                                                msg.thread_id,
                                                msg.sender_name,
                                                spoken,
                                            )
                                            .await;
                                        }
                                        Ok(_) => {
                                            let _ = client
                                                .send_message_in_thread(
                                                    msg.chat_id,
                                                    msg.thread_id,
                                                    "Could not detect speech in voice message.",
                                                )
                                                .await;
                                        }
                                        Err(err) => {
                                            let _ = client
                                                .send_message_in_thread(
                                                    msg.chat_id,
                                                    msg.thread_id,
                                                    &format!("Voice error: {err}"),
                                                )
                                                .await;
                                        }
                                    }
                                }
                                Err(err) => {
                                    let _ = client
                                        .send_message_in_thread(
                                            msg.chat_id,
                                            msg.thread_id,
                                            &format!("Download error: {err}"),
                                        )
                                        .await;
                                }
                            }
                        }
                        IntakeDecision::OwnerText(text) => {
                            let trimmed = text.trim();
                            if is_stop_command(trimmed) {
                                let key = conversation_key(msg.chat_id, msg.thread_id);
                                shared.pending.lock().await.retain(|_, v| v.conv_key != key);
                                let aborted = if let Some(handle) =
                                    shared.active_turns.lock().await.remove(&key)
                                {
                                    handle.abort();
                                    true
                                } else {
                                    false
                                };
                                let reply = if aborted {
                                    "Stopped active run in this thread."
                                } else {
                                    "No active task in this thread."
                                };
                                let _ = client
                                    .send_message_in_thread(msg.chat_id, msg.thread_id, reply)
                                    .await;
                                continue;
                            }
                            if trimmed == "/start" || trimmed == "/help" {
                                let help = "Dictator Bot Ready.\nCommands:\n/status - host & model status\n/stop - cancel running turn in this chat/topic\nSend any message or voice note to run tools and chat.";
                                let _ = client
                                    .send_message_in_thread(msg.chat_id, msg.thread_id, help)
                                    .await;
                                continue;
                            }
                            if trimmed == "/status" {
                                let m = host_system_metrics(&shared.env.workspace);
                                let status = format!(
                                    "Provider: {} / {}\nSandbox: {:?}\nCPU: {}% ({} cores)\nRAM: {:.1}/{:.1} GB",
                                    shared.env.provider,
                                    if shared.env.model.is_empty() {
                                        "default"
                                    } else {
                                        &shared.env.model
                                    },
                                    shared.env.backend,
                                    m.cpu_percent,
                                    m.cpu_cores,
                                    m.mem_used_gb,
                                    m.mem_total_gb
                                );
                                let _ = client
                                    .send_message_in_thread(msg.chat_id, msg.thread_id, &status)
                                    .await;
                                continue;
                            }
                            spawn_owner_prompt(
                                Arc::clone(&shared),
                                msg.chat_id,
                                msg.thread_id,
                                msg.sender_name,
                                text,
                            )
                            .await;
                        }
                        IntakeDecision::Ignore => {}
                    }
                }
                BotUpdate::Callback(cb) => {
                    let Some(paired) = owner.as_ref() else {
                        continue;
                    };
                    if cb.sender_id != paired.user_id {
                        continue;
                    }
                    if let Some(tok) = cb.data.strip_prefix("y:").or_else(|| cb.data.strip_prefix("a:")) {
                        let is_always = cb.data.starts_with("a:");
                        let removed = shared.pending.lock().await.remove(tok);
                        let Some(entry) = removed else {
                            let _ = client
                                .answer_callback(
                                    &cb.id,
                                    "Request expired. Send it again if you still want to run it.",
                                )
                                .await;
                            continue;
                        };
                        let _ = client
                            .answer_callback(&cb.id, if is_always { "Always allowed" } else { "Allowed" })
                            .await;
                        if cb.chat_id != 0 && cb.message_id > 0 {
                            let _ = client.edit_message(cb.chat_id, cb.message_id, "Running...").await;
                        }
                        let _ = client.send_chat_action(entry.chat_id, "typing").await;
                        if is_always && !shared.lockdown {
                            let not_tainted = match &entry.action {
                                PendingBotAction::Tool(p) => !p.tainted,
                                PendingBotAction::Prompt(_) => true,
                            };
                            if not_tainted {
                                shared.policy.lock().await.remember_always(
                                    &entry.action_kind,
                                    Some(entry.chat_id.to_string()),
                                    None,
                                );
                                let _ = shared.tx.send(AppEvent::BotUpdated(BotEvent::AlwaysAllowed {
                                    action: entry.action_kind.clone(),
                                    chat_id: entry.chat_id,
                                    title: None,
                                }));
                            }
                        }
                        let shared_c = Arc::clone(&shared);
                        let key = entry.conv_key.clone();
                        let abort_key = entry.conv_key.clone();
                        let task = tokio::spawn(async move {
                            match entry.action {
                                PendingBotAction::Prompt(prompt) => {
                                    execute_tg_turn(
                                        Arc::clone(&shared_c),
                                        entry.chat_id,
                                        entry.thread_id,
                                        entry.conv_key,
                                        &prompt,
                                        true,
                                    )
                                    .await;
                                }
                                PendingBotAction::Tool(paused) => {
                                    let allow_more = {
                                        let pol = shared_c.policy.lock().await;
                                        pol.full_access && !shared_c.lockdown && !paused.tainted
                                    };
                                    match resume_agent_turn(paused, true, allow_more).await {
                                        Ok(out) => {
                                            deliver_tg_outcome(
                                                &shared_c,
                                                entry.chat_id,
                                                entry.thread_id,
                                                &entry.conv_key,
                                                out,
                                            )
                                            .await
                                        }
                                        Err(err) => {
                                            let _ = shared_c
                                                .client
                                                .send_message_in_thread(
                                                    entry.chat_id,
                                                    entry.thread_id,
                                                    &format!("Agent error: {err}"),
                                                )
                                                .await;
                                        }
                                    }
                                }
                            }
                            shared_c.active_turns.lock().await.remove(&key);
                        });
                        shared
                            .active_turns
                            .lock()
                            .await
                            .insert(abort_key, task.abort_handle());
                    } else if let Some(tok) = cb.data.strip_prefix("n:") {
                        let removed = shared.pending.lock().await.remove(tok);
                        let _ = client.answer_callback(&cb.id, "Denied").await;
                        if cb.chat_id != 0 && cb.message_id > 0 {
                            let _ = client.edit_message(cb.chat_id, cb.message_id, "Denied").await;
                        }
                        if let Some(PendingBotEntry {
                            chat_id,
                            thread_id,
                            conv_key,
                            action: PendingBotAction::Tool(paused),
                            ..
                        }) = removed
                            && let Ok(out) = resume_agent_turn(paused, false, false).await
                        {
                            deliver_tg_outcome(&shared, chat_id, thread_id, &conv_key, out).await;
                        }
                    }
                }
            }
        }
    }
}

async fn spawn_owner_prompt(
    shared: Arc<BotLoopShared>,
    chat_id: i64,
    thread_id: Option<i64>,
    sender: String,
    text: String,
) {
    let conv_key = conversation_key(chat_id, thread_id);
    let rule = shared
        .policy
        .lock()
        .await
        .evaluate_scoped(&chat_id.to_string(), "reply_text", shared.lockdown, false);
    match rule {
        ActionRule::Allow => {
            let _ = shared.client.send_chat_action(chat_id, "typing").await;
            let auto_tools = {
                let pol = shared.policy.lock().await;
                pol.full_access && !shared.lockdown
            };
            let shared_c = Arc::clone(&shared);
            let key_c = conv_key.clone();
            let task = tokio::spawn(async move {
                execute_tg_turn(Arc::clone(&shared_c), chat_id, thread_id, key_c.clone(), &text, auto_tools).await;
                shared_c.active_turns.lock().await.remove(&key_c);
                let _ = shared_c.tx.send(AppEvent::BotUpdated(BotEvent::MessageHandled {
                    sender,
                    summary: "replied".into(),
                }));
            });
            shared
                .active_turns
                .lock()
                .await
                .insert(conv_key, task.abort_handle());
        }
        ActionRule::Ask => {
            let seq = shared.seq.fetch_add(1, Ordering::Relaxed) + 1;
            let tok = format!("r{seq}");
            shared.pending.lock().await.insert(
                tok.clone(),
                PendingBotEntry {
                    chat_id,
                    thread_id,
                    conv_key,
                    action_kind: "reply_text".into(),
                    created: Instant::now(),
                    action: PendingBotAction::Prompt(text),
                },
            );
            let always_lbl = if !shared.lockdown {
                Some("Always allow")
            } else {
                None
            };
            let _ = shared
                .client
                .send_confirmation_with_options(
                    chat_id,
                    thread_id,
                    "Allow model reply?",
                    &tok,
                    always_lbl,
                    None,
                )
                .await;
        }
        ActionRule::Never => {}
    }
}

async fn execute_tg_turn(
    shared: Arc<BotLoopShared>,
    chat_id: i64,
    thread_id: Option<i64>,
    conv_key: String,
    text: &str,
    auto_tools: bool,
) {
    let fenced = fence_untrusted("telegram", text, 16_000);
    let msgs = {
        let mut map = shared.histories.lock().await;
        let q = map.entry(conv_key.clone()).or_insert_with(|| VecDeque::with_capacity(18));
        q.push_back(serde_json::json!({ "role": "user", "content": fenced }));
        while q.len() > 16 {
            q.pop_front();
        }
        q.iter().cloned().collect::<Vec<_>>()
    };
    match run_agent_turn(shared.env.clone(), msgs, auto_tools).await {
        Ok(outcome) => deliver_tg_outcome(&shared, chat_id, thread_id, &conv_key, outcome).await,
        Err(err) => {
            let _ = shared
                .client
                .send_message_in_thread(chat_id, thread_id, &format!("Model error: {err}"))
                .await;
        }
    }
}

async fn deliver_tg_outcome(
    shared: &BotLoopShared,
    chat_id: i64,
    thread_id: Option<i64>,
    conv_key: &str,
    outcome: AgentTurnOutcome,
) {
    match outcome {
        AgentTurnOutcome::Completed { reply, attachments } => {
            let (clean_reply, _) = strip_media_lines(&strip_history_markers(&reply));
            if !clean_reply.is_empty() {
                let mut map = shared.histories.lock().await;
                let q = map
                    .entry(conv_key.to_string())
                    .or_insert_with(|| VecDeque::with_capacity(18));
                q.push_back(serde_json::json!({ "role": "assistant", "content": clean_reply }));
                while q.len() > 16 {
                    q.pop_front();
                }
            }
            if !clean_reply.trim().is_empty() {
                for chunk in split_message(&clean_reply, 4096) {
                    let _ = shared
                        .client
                        .send_message_in_thread(chat_id, thread_id, &chunk)
                        .await;
                }
            } else if attachments.is_empty() {
                let _ = shared
                    .client
                    .send_message_in_thread(chat_id, thread_id, "Done.")
                    .await;
            }
            for (fname, bytes, caption) in attachments {
                let _ = shared
                    .client
                    .send_document(chat_id, &fname, bytes, caption.as_deref())
                    .await;
            }
        }
        AgentTurnOutcome::NeedsConfirmation { summary, paused } => {
            let seq = shared.seq.fetch_add(1, Ordering::Relaxed) + 1;
            let tok = format!("t{seq}");
            let action_kind = paused
                .pending_calls
                .first()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "tool".into());
            let can_always = !shared.lockdown
                && !paused.tainted
                && !matches!(action_kind.as_str(), "delete_messages" | "edit_message");
            shared.pending.lock().await.insert(
                tok.clone(),
                PendingBotEntry {
                    chat_id,
                    thread_id,
                    conv_key: conv_key.to_string(),
                    action_kind,
                    created: Instant::now(),
                    action: PendingBotAction::Tool(paused),
                },
            );
            let always_lbl = can_always.then_some("Always allow");
            let _ = shared
                .client
                .send_confirmation_with_options(chat_id, thread_id, &summary, &tok, always_lbl, None)
                .await;
        }
    }
}
