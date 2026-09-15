use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::Instant;

use dictator_dictation::{transcribe_local_whisper, AudioCapture, DotScopeStage};
use dictator_guard::sanitize::fence_untrusted;
use dictator_guard::{ActionRule, TelegramPolicy};
use dictator_ipc::{serve_ipc, IpcRequest, IpcResponse};
use dictator_models::{probe_provider_models, HfClient, HfModelFile, LocalModelFile};
use dictator_proxy::{start_proxy, ProxyPolicy, ProxyState, UpstreamTarget};
use dictator_sandbox::{host_memory_stats, host_system_metrics, run_sandboxed, SandboxSpec};
use dictator_telegram::{
    classify_intake, split_message, BotOwner, BotUpdate, IntakeDecision, PairingOutcome,
    TelegramBotClient,
};
use dictator_vault::SecretVault;
use zeroize::Zeroizing;

use crate::state::{AppEvent, AppState, BotEvent, ChatMessage, DownloadState};

impl AppState {
    pub fn start_background_services(&mut self) {
        self.restart_proxy();
        self.start_ipc_server();
        let current = self.config.provider.clone();
        self.probe_provider(&current);
    }

    pub fn secret_name_for_provider(provider_id: &str) -> &'static str {
        match provider_id {
            "openrouter" => "OPENROUTER_API_KEY",
            "anthropic" => "ANTHROPIC_API_KEY",
            "openai" => "OPENAI_API_KEY",
            "xai" => "XAI_API_KEY",
            _ => "LOCAL_API_KEY",
        }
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
        if self.ipc_handle.is_some() {
            return;
        }
        self.sync_ipc_snapshot();
        let endpoint = self.paths.ipc_endpoint();
        let usage = Arc::clone(&self.usage);
        let snap_ref = Arc::clone(&self.ipc_snapshot);
        let tx = self.tx.clone();
        if let Ok(handle) = self.runtime.block_on(serve_ipc(&endpoint, move |req| match req {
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
                let _ = tx.send(AppEvent::IpcCommand(IpcRequest::StartAgent));
                IpcResponse::Ok { message: "starting agent".into() }
            }
            IpcRequest::StopAgent => {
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
                let _ = tx.send(AppEvent::IpcCommand(IpcRequest::SelectModel {
                    provider: provider.clone(),
                    model: model.clone(),
                }));
                IpcResponse::Ok { message: format!("{provider}/{model}") }
            }
        })) {
            self.ipc_handle = Some(handle);
        }
    }

    pub fn probe_provider(&self, provider_id: &str) {
        let Some(provider) = self
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .cloned()
        else {
            return;
        };
        let base_url = if provider.id == self.config.provider && !self.config.custom_base_url.is_empty() {
            self.config.custom_base_url.clone()
        } else {
            provider.base_url.clone()
        };
        let key = self.read_vault_secret(Self::secret_name_for_provider(&provider.id))
            .unwrap_or_else(|| "local".into());
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let pid = provider.id.clone();
            match probe_provider_models(&provider, &base_url, &key).await {
                Ok(res) => {
                    let _ = tx.send(AppEvent::ProviderProbed {
                        provider_id: pid,
                        status: res.status,
                        models: res.models,
                    });
                }
                Err(_) => {
                    let _ = tx.send(AppEvent::ProviderProbed {
                        provider_id: pid,
                        status: dictator_models::HealthStatus::NotRunning,
                        models: Vec::new(),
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
        let res = self
            .llama_server
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .ensure_started(&item.path, 8080);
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
        let messages: Vec<serde_json::Value> = self
            .chat_messages
            .iter()
            .map(|m| serde_json::json!({ "role": m.role, "content": m.content }))
            .collect();
        let model = if self.config.model.is_empty() {
            "default".to_string()
        } else {
            self.config.model.clone()
        };
        let port = self.proxy_port;
        let token = self.proxy_token.clone();
        let max_tokens = self.config.max_tokens;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let res = request_proxy_completion(port, &token, &model, max_tokens, messages).await;
            let _ = tx.send(AppEvent::ChatCompleted(res));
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

    pub fn toggle_dictation(&mut self) {
        if let Some(cap) = self.capture.take() {
            self.dot_scope.stage = DotScopeStage::Processing;
            let model_path = Path::new(&self.config.whisper_model).to_path_buf();
            let lang = match self.config.language {
                dictator_core::UiLanguage::En => "en",
                dictator_core::UiLanguage::Ru => "ru",
            };
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let res = match cap.finish() {
                    Ok(samples) => transcribe_local_whisper(&samples, &model_path, lang)
                        .map_err(|e| e.to_string()),
                    Err(err) => Err(err.to_string()),
                };
                let _ = tx.send(AppEvent::WhisperCompleted(res));
            });
            return;
        }
        match AudioCapture::start() {
            Ok(cap) => {
                self.capture = Some(cap);
                self.dot_scope.stage = DotScopeStage::Recording;
                self.error = None;
            }
            Err(err) => {
                self.dot_scope.stage = DotScopeStage::Failed;
                self.error = Some(err.to_string());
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
        let proxy_port = self.proxy_port;
        let proxy_token = self.proxy_token.clone();
        let model = self.config.model.clone();
        let max_tokens = self.config.max_tokens;
        let tx = self.tx.clone();
        let handle = self.runtime.spawn(async move {
            run_bot_loop(
                client,
                pairing,
                owner_init,
                policy,
                lockdown,
                proxy_port,
                proxy_token,
                model,
                max_tokens,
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
        self.save_config_if_dirty();
        self.sync_ipc_snapshot();
    }

    fn handle_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::ProxyReady(Ok(port)) => self.proxy_port = port,
            AppEvent::ProxyReady(Err(err)) => self.error = Some(err),
            AppEvent::ProviderProbed { provider_id, status, models } => {
                self.provider_probes.insert(provider_id, (status, models));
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
                        self.record_activity("hf", "ok", &format!("downloaded {path}"));
                        self.notice = Some("Model downloaded cleanly".into());
                    }
                    Err(err) => self.error = Some(err),
                }
            }
            AppEvent::ChatCompleted(res) => {
                self.chat_busy = false;
                match res {
                    Ok(reply) => {
                        self.chat_messages.push(ChatMessage { role: "assistant".into(), content: reply });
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
                Ok(text) => {
                    self.dot_scope.stage = DotScopeStage::Done;
                    self.last_transcript = text.clone();
                    if !text.is_empty() {
                        self.record_activity("dictation", "ok", "local whisper transcript");
                        if self.dictation_ai_cleanup && self.proxy_port > 0 {
                            let port = self.proxy_port;
                            let token = self.proxy_token.clone();
                            let model = if self.config.model.is_empty() { "default".to_string() } else { self.config.model.clone() };
                            let tx = self.tx.clone();
                            self.runtime.spawn(async move {
                                let msgs = vec![
                                    serde_json::json!({ "role": "system", "content": "Fix dictation punctuation and typos only. Output the cleaned text only." }),
                                    serde_json::json!({ "role": "user", "content": text }),
                                ];
                                if let Ok(cleaned) = request_proxy_completion(port, &token, &model, 512, msgs).await
                                    && !cleaned.trim().is_empty()
                                {
                                    let _ = tx.send(AppEvent::TranscriptCleaned(cleaned));
                                }
                            });
                        }
                    }
                }
                Err(err) => {
                    self.dot_scope.stage = DotScopeStage::Failed;
                    self.error = Some(err);
                }
            },
            AppEvent::TranscriptCleaned(cleaned) => {
                self.last_transcript = cleaned;
            }
            AppEvent::IpcCommand(cmd) => self.handle_ipc_command(cmd),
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
                }
            }
            IpcRequest::SelectModel { provider, model } => {
                if dictator_models::ModelProvider::by_id(&provider).is_some() {
                    self.config.provider = provider;
                    if !model.is_empty() {
                        self.config.model = model;
                    }
                    self.sync_proxy_target();
                    self.probe_provider(&self.config.provider);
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

async fn run_bot_loop(
    client: TelegramBotClient,
    pairing: Arc<std::sync::Mutex<dictator_telegram::BotPairing>>,
    mut owner: Option<BotOwner>,
    policy: TelegramPolicy,
    lockdown: bool,
    proxy_port: u16,
    proxy_token: Zeroizing<String>,
    model: String,
    max_tokens: u32,
    tx: mpsc::Sender<AppEvent>,
) {
    let Ok(me) = client.get_me().await else {
        let _ = tx.send(AppEvent::BotUpdated(BotEvent::Error(
            "Telegram bot authentication failed".into(),
        )));
        let _ = tx.send(AppEvent::BotUpdated(BotEvent::Stopped));
        return;
    };
    let name = me.username.unwrap_or(me.first_name);
    let _ = tx.send(AppEvent::BotUpdated(BotEvent::Connected(name)));
    let mut offset = 0i64;
    let mut pending: HashMap<String, (i64, String)> = HashMap::new();
    let mut seq = 0u64;

    loop {
        let updates = match client.get_updates(offset, 25).await {
            Ok((next, list)) => {
                offset = next;
                list
            }
            Err(err) => {
                let _ = tx.send(AppEvent::BotUpdated(BotEvent::Error(err.to_string())));
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                continue;
            }
        };
        for upd in updates {
            match upd {
                BotUpdate::Message(msg) => {
                    match classify_intake(&msg, owner.as_ref()) {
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
                                let _ = client.send_message(msg.chat_id, "Paired cleanly.").await;
                                let _ = tx.send(AppEvent::BotUpdated(BotEvent::Paired(new_owner)));
                            }
                        }
                        IntakeDecision::OwnerText(text) => {
                            let rule = policy.evaluate(&msg.chat_id.to_string(), "reply_text", lockdown);
                            match rule {
                                ActionRule::Allow => {
                                    reply_with_llm(&client, msg.chat_id, &text, proxy_port, &proxy_token, &model, max_tokens).await;
                                    let _ = tx.send(AppEvent::BotUpdated(BotEvent::MessageHandled {
                                        sender: msg.sender_name,
                                        summary: "replied".into(),
                                    }));
                                }
                                ActionRule::Ask => {
                                    seq += 1;
                                    let tok = format!("r{seq}");
                                    pending.insert(tok.clone(), (msg.chat_id, text));
                                    let _ = client.send_confirmation(msg.chat_id, "Allow model reply?", &tok).await;
                                }
                                ActionRule::Never => {}
                            }
                        }
                        IntakeDecision::Ignore => {}
                    }
                }
                BotUpdate::Callback(cb) => {
                    let is_owner = owner.as_ref().is_some_and(|o| o.user_id == cb.sender_id && o.chat_id == cb.chat_id);
                    if !is_owner {
                        continue;
                    }
                    if let Some(tok) = cb.data.strip_prefix("y:") {
                        let _ = client.answer_callback(&cb.id, "Allowed").await;
                        if let Some((chat_id, prompt)) = pending.remove(tok) {
                            let _ = client.edit_message(cb.chat_id, cb.message_id, "Running...").await;
                            reply_with_llm(&client, chat_id, &prompt, proxy_port, &proxy_token, &model, max_tokens).await;
                        }
                    } else if let Some(tok) = cb.data.strip_prefix("n:") {
                        pending.remove(tok);
                        let _ = client.answer_callback(&cb.id, "Denied").await;
                        let _ = client.edit_message(cb.chat_id, cb.message_id, "Denied").await;
                    }
                }
            }
        }
    }
}

async fn reply_with_llm(
    client: &TelegramBotClient,
    chat_id: i64,
    text: &str,
    port: u16,
    token: &str,
    model: &str,
    max_tokens: u32,
) {
    let fenced = fence_untrusted("telegram", text, 16_000);
    let msgs = vec![serde_json::json!({ "role": "user", "content": fenced })];
    let mdl = if model.is_empty() { "default" } else { model };
    let reply = match request_proxy_completion(port, token, mdl, max_tokens, msgs).await {
        Ok(ans) if !ans.trim().is_empty() => ans,
        Ok(_) => "Empty response from model.".into(),
        Err(err) => format!("Model error: {err}"),
    };
    for chunk in split_message(&reply, 4096) {
        let _ = client.send_message(chat_id, &chunk).await;
    }
}
