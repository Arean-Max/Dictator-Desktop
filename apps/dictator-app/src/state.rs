use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use dictator_core::{rotate_backup_file, AppPaths, HarnessConfig, Journal, UsageCounter};
use dictator_dictation::{
    load_vocabulary_file, save_vocabulary_file, AudioCapture, DictationHistory,
    DictationVocabulary, DotScopeSimulation, DotScopeTuning,
};
use dictator_guard::{
    migrate_never_to_tool_rules, RememberedAnswers, TelegramPolicy, UpdateNetworkWindow,
};
use dictator_models::{
    scan_local_models, HealthStatus, HfModelFile, HfRepoSummary, LocalLlamaServer,
    LocalModelFile, ModelProvider, PhoneCallsLedger, ProbeHealthTracker,
};
use dictator_proxy::ProxyState;
use dictator_sandbox::{
    default_home_dir, detect_backend, ensure_workspace_opencode_config, generate_hex_secret_64,
    host_memory_stats, host_system_metrics, parse_ssh_config_aliases, ActivityEntry, HostStats,
    MemoryKind, MemoryRecord, MemoryStore, SandboxBackend, SandboxOutput, SystemMetrics,
};
use dictator_telegram::{BotOwner, BotPairing};
use dictator_vault::SecretVault;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use zeroize::Zeroizing;

use dictator_ipc::IpcRequest;
use crate::section::Section;

#[derive(Debug, Clone, Default)]
pub struct IpcStatusSnapshot {
    pub running: bool,
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TelegramState {
    pub policy: TelegramPolicy,
    pub owner: Option<BotOwner>,
    pub remembered: RememberedAnswers,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomMcpServer {
    pub name: String,
    pub url: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub secrets: Vec<String>,
    pub enabled: bool,
}

impl Default for CustomMcpServer {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: String::new(),
            command: String::new(),
            args: Vec::new(),
            env: BTreeMap::new(),
            secrets: Vec::new(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelTargetSlot {
    Main,
    Fast,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalState {
    About,
    ModelPicker { slot: ModelTargetSlot, filter: String },
    ConfirmResetMemory,
    ConfirmDisconnectTelegram,
}

#[derive(Debug, Clone)]
pub struct PendingChatConfirm {
    pub id: u64,
    pub tool_name: String,
    pub summary: String,
    pub update_host_warning: Option<String>,
    pub paused: crate::agent::PausedAgentTurn,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeepMemoryInstallState {
    NotInstalled,
    Installing { progress: f32, stage: String },
    Installed,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct AppUpdateInfo {
    pub latest_tag: String,
    pub release_url: String,
    pub notes: String,
    pub update_available: bool,
}

#[derive(Debug, Clone)]
pub struct PluginEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: &'static str,
    pub summary: &'static str,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct DownloadState {
    pub repo_id: String,
    pub filename: String,
    pub received: u64,
    pub total: Option<u64>,
}

pub enum BotEvent {
    Connected(String),
    Paired(BotOwner),
    MessageHandled { sender: String, summary: String },
    AlwaysAllowed { action: String, chat_id: i64, title: Option<String> },
    Error(String),
    Stopped,
}

pub enum AppEvent {
    ProviderProbed {
        provider_id: String,
        base_url: String,
        revision: u64,
        status: HealthStatus,
        models: Vec<String>,
        detected_context: Option<u32>,
    },
    HfSearchDone(Result<Vec<HfRepoSummary>, String>),
    HfRepoFiles { repo_id: String, result: Result<Vec<HfModelFile>, String> },
    HfDownloadProgress(DownloadState),
    HfDownloadDone { result: Result<String, String> },
    ChatTurnDone {
        generation: u64,
        result: Result<crate::agent::AgentTurnOutcome, String>,
    },
    SandboxCompleted(Result<SandboxOutput, String>),
    BotUpdated(BotEvent),
    ProxyReady(Result<u16, String>),
    WhisperCompleted(Result<String, String>),
    TranscriptCleaned {
        original: String,
        result: Result<String, String>,
    },
    IpcCommand(IpcRequest),
    UpdateChecked(Result<AppUpdateInfo, String>),
    McpProbed { server_name: String, tools: Result<Vec<String>, String> },
    EngineInstalled { engine: String, result: Result<String, String> },
    PhoneKeyValidated(Result<String, String>),
    DeepMemoryProgress { progress: f32, stage: String },
    DeepMemoryDone(Result<(), String>),
    HotkeyDictationSet(bool),
    HotkeyDictationToggle,
    HotkeyDictationCancel,
    TrayRestoreWindow,
    TrayQuit,
}

pub struct AppState {
    pub section: Section,
    pub search_query: String,
    pub status_panel_open: bool,
    pub hero_menu_open: bool,
    pub show_setup_checklist: bool,
    pub active_modal: Option<ModalState>,
    pub orb_spin: f32,
    pub home_tip_idx: Option<usize>,
    pub app_update_checking: bool,
    pub app_update_info: Option<AppUpdateInfo>,
    pub mcp_tools_cache: BTreeMap<String, Vec<String>>,
    pub mcp_command_input: String,
    pub dictation_more_open: bool,
    pub hotkey_spec: Arc<Mutex<crate::desktop_os::HotkeySpec>>,
    pub keep_awake_guard: crate::desktop_os::KeepAwakeGuard,
    pub tray_active: bool,
    pub pending_restore_window: bool,
    pub pending_quit: bool,
    pub agent_running: bool,
    pub hide_to_tray: bool,
    pub anim_start: Instant,
    pub notice: Option<String>,
    pub error: Option<String>,

    pub paths: AppPaths,
    pub config: HarnessConfig,
    pub saved_config: HarnessConfig,

    pub vault: Arc<RwLock<Option<Arc<SecretVault>>>>,
    pub vault_has_file: bool,
    pub vault_pass_input: Zeroizing<String>,
    pub vault_secret_name: String,
    pub vault_secret_value: Zeroizing<String>,
    pub vault_error: Option<String>,

    pub runtime: tokio::runtime::Runtime,
    pub tx: mpsc::Sender<AppEvent>,
    pub rx: mpsc::Receiver<AppEvent>,
    pub ui_ctx: Arc<RwLock<Option<eframe::egui::Context>>>,
    pub journal: Arc<Journal>,
    pub usage: Arc<UsageCounter>,
    pub memory_store: Option<MemoryStore>,
    pub proxy_state: Arc<RwLock<Option<Arc<ProxyState>>>>,
    pub proxy_port: u16,
    pub proxy_token: Zeroizing<String>,
    pub proxy_handle: Option<JoinHandle<()>>,
    pub ipc_handle: Option<JoinHandle<()>>,
    pub ipc_snapshot: Arc<RwLock<IpcStatusSnapshot>>,
    pub llama_server: Arc<Mutex<LocalLlamaServer>>,

    pub providers: Vec<ModelProvider>,
    pub provider_probes: BTreeMap<String, (HealthStatus, Vec<String>)>,
    pub probe_health: ProbeHealthTracker,
    pub model_probe_rev: u64,
    pub provider_probe_revs: BTreeMap<String, u64>,
    pub provider_context_windows: BTreeMap<String, u32>,
    pub custom_context_input: String,
    pub custom_context_manual: bool,
    pub local_models: Vec<LocalModelFile>,
    pub model_show_add: bool,
    pub model_show_picker: bool,
    pub hf_query: String,
    pub hf_searching: bool,
    pub hf_repos: Vec<HfRepoSummary>,
    pub hf_selected_repo: Option<String>,
    pub hf_files: Vec<HfModelFile>,
    pub hf_loading_files: bool,
    pub hf_download: Option<DownloadState>,
    pub api_key_input: Zeroizing<String>,

    pub dictation_enabled: bool,
    pub dictation_side: usize,
    pub dictation_ai_cleanup: bool,
    pub dictation_history: DictationHistory,
    pub dictation_vocab: DictationVocabulary,
    pub dictation_vocab_input: String,
    pub dictation_vocab_save_failed: bool,
    pub whisper_download_preset: Option<String>,
    pub hotkey_picker_open: bool,
    pub input_devices: Vec<String>,
    pub capture: Option<AudioCapture>,
    pub dot_scope: DotScopeSimulation,
    pub last_transcript: String,
    pub last_frame: Instant,

    pub backend: SandboxBackend,
    pub host_stats: HostStats,
    pub sys_metrics: SystemMetrics,
    pub last_stats_poll: Instant,
    pub computer_tab: usize,
    pub terminal_expanded: bool,
    pub sandbox_cmd: String,
    pub sandbox_running: bool,
    pub sandbox_output: Option<SandboxOutput>,
    pub terminal_log: Vec<String>,

    pub telegram: TelegramState,
    pub telegram_reset_diffs: Vec<String>,
    pub telegram_restorable: Option<TelegramPolicy>,
    pub telegram_review_restore: bool,
    pub pairing: Arc<Mutex<BotPairing>>,
    pub bot_token_input: Zeroizing<String>,
    pub bot_running: bool,
    pub bot_username: Option<String>,
    pub bot_error: Option<String>,
    pub bot_task: Option<JoinHandle<()>>,
    pub block_chat_input: String,
    pub full_access_confirm: bool,
    pub telegram_tab: usize,

    pub plugins_tab: usize,
    pub plugins_query: String,
    pub plugins_connect_id: Option<String>,
    pub plugins: Vec<PluginEntry>,
    pub mcp_servers: Vec<CustomMcpServer>,
    pub mcp_name_input: String,
    pub mcp_url_input: String,
    pub mcp_env_input: String,
    pub mcp_secrets_input: String,

    pub memories: Vec<MemoryRecord>,
    pub tasks: Vec<dictator_sandbox::TaskRecord>,
    pub memory_kind: MemoryKind,
    pub memory_input: String,
    pub memory_tab: usize,
    pub memory_query: String,
    pub memory_deep_enabled: bool,
    pub deep_memory_install: DeepMemoryInstallState,

    pub activities: Vec<ActivityEntry>,
    pub activity_filter: String,
    pub activity_tab: usize,

    pub system_url_input: String,
    pub workspace_files: Vec<String>,
    pub computer_selected_file: Option<(String, String)>,

    pub ssh_aliases: Vec<String>,
    pub remote_credentials_script: String,
    pub phone_from_input: String,
    pub phone_key_input: Zeroizing<String>,
    pub phone_test_status: Option<String>,
    pub phone_testing: bool,
    pub phone_ledger: PhoneCallsLedger,
    pub update_window: UpdateNetworkWindow,

    pub chat_messages: Vec<ChatMessage>,
    pub chat_input: String,
    pub chat_busy: bool,
    pub chat_error: Option<String>,
    pub chat_generation: u64,
    pub chat_confirm_seq: u64,
    pub chat_pending_queue: VecDeque<PendingChatConfirm>,
}

impl AppState {
    pub fn bootstrap() -> Self {
        let paths = AppPaths::resolve().expect("failed to resolve app directories");
        Self::bootstrap_with(paths, true)
    }

    pub fn bootstrap_with(paths: AppPaths, start_services: bool) -> Self {
        let _ = paths.ensure_dirs();
        let mut config = HarnessConfig::load(&paths.config_file()).unwrap_or_default();
        let mut telegram: TelegramState = load_json(&paths.data_dir.join("telegram.json"));
        migrate_never_to_tool_rules(&mut telegram.remembered, &mut config.tool_rules);
        let saved_config = config.clone();

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to build async runtime");

        let (tx, relay_rx) = mpsc::channel();
        let (out_tx, rx) = mpsc::channel();
        let ui_ctx = Arc::new(RwLock::new(None::<eframe::egui::Context>));
        let wakeup_ctx = Arc::clone(&ui_ctx);
        std::thread::spawn(move || {
            while let Ok(ev) = relay_rx.recv() {
                if out_tx.send(ev).is_err() {
                    break;
                }
                if let Some(ctx) = wakeup_ctx
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                {
                    ctx.request_repaint();
                }
            }
        });
        let journal = Arc::new(Journal::new(Some(paths.journal_file())));
        let usage = Arc::new(UsageCounter::new());
        let memory_store = MemoryStore::open(&paths.db_file()).ok();
        let seal_path = paths.data_dir.join("telegram.seal");
        let backup_path = paths.data_dir.join("telegram.backup.json");
        let mut telegram_reset_diffs = Vec::new();
        let mut telegram_restorable = None;
        if let Ok(expected_digest) = std::fs::read_to_string(&seal_path) {
            let expected = expected_digest.trim();
            if !expected.is_empty() && telegram.policy.seal_digest() != expected {
                let backup: TelegramState = load_json(&backup_path);
                let trusted = if backup.policy.seal_digest() == expected {
                    telegram_restorable = Some(backup.policy.clone());
                    backup.policy
                } else {
                    TelegramPolicy::default()
                };
                let (sanitized, diffs) = TelegramPolicy::sanitize_external_tamper(&trusted, &telegram.policy);
                if !diffs.is_empty() {
                    telegram_reset_diffs = diffs;
                    telegram.policy = sanitized;
                }
            }
        }
        let mcp_servers: Vec<CustomMcpServer> = load_json(&paths.data_dir.join("mcp.json"));
        let plugin_flags: BTreeMap<String, bool> = load_json(&paths.data_dir.join("plugins.json"));
        let mut plugins = default_plugins();
        for p in &mut plugins {
            if let Some(&flag) = plugin_flags.get(p.id) {
                p.enabled = flag;
            }
        }
        let local_models = scan_local_models(&paths.models_dir).unwrap_or_default();
        let memories = memory_store.as_ref().and_then(|s| s.list_memories(100).ok()).unwrap_or_default();
        let tasks = memory_store.as_ref().and_then(|s| s.list_tasks(false, 50).ok()).unwrap_or_default();
        let activities = memory_store.as_ref().and_then(|s| s.recent_activity(120).ok()).unwrap_or_default();
        let vault_has_file = paths.vault_file().exists();
        let proxy_token = Zeroizing::new(random_hex_token());
        let sys_metrics = host_system_metrics(&paths.data_dir);
        let ipc_snapshot = Arc::new(RwLock::new(IpcStatusSnapshot {
            running: true,
            provider: config.provider.clone(),
            model: config.model.clone(),
        }));

        let custom_context_input = config
            .custom_context_window
            .map(|n| n.to_string())
            .unwrap_or_default();
        let custom_context_manual = config.custom_context_window.is_some();
        let home_dir = default_home_dir();
        let ssh_cfg_opt = (!config.ssh_config_file.trim().is_empty())
            .then(|| std::path::PathBuf::from(config.ssh_config_file.trim()));
        let ssh_aliases = parse_ssh_config_aliases(ssh_cfg_opt.as_deref(), &home_dir);
        let phone_from_input = config
            .phone_from_by_provider
            .get(config.phone_provider.as_str())
            .cloned()
            .unwrap_or_default();
        let deep_memory_install = if memory_store.is_some() {
            DeepMemoryInstallState::Installed
        } else {
            DeepMemoryInstallState::NotInstalled
        };
        if !config.is_remote_backend() {
            let _ = ensure_workspace_opencode_config(&paths.data_dir);
        }
        let vocab_terms = match load_vocabulary_file(&paths.data_dir.join("vocabulary.json")) {
            Ok(terms) => terms,
            Err(err) => {
                journal.log("dictation", &format!("failed to read vocabulary.json: {err}"));
                Vec::new()
            }
        };
        let dictation_vocab_input = DictationVocabulary::render_lines(&vocab_terms);
        let dictation_vocab = DictationVocabulary::compile(&vocab_terms, Vec::new());
        let dictation_history = DictationHistory::new(config.dictation_history_limit);
        let mut state = Self {
            section: Section::Home,
            search_query: String::new(),
            status_panel_open: false,
            hero_menu_open: false,
            show_setup_checklist: false,
            active_modal: None,
            orb_spin: 0.0,
            home_tip_idx: None,
            app_update_checking: false,
            app_update_info: None,
            mcp_tools_cache: BTreeMap::new(),
            mcp_command_input: String::new(),
            dictation_more_open: false,
            hotkey_spec: Arc::new(Mutex::new(crate::desktop_os::HotkeySpec {
                hotkey: config.dictation_hotkey.clone(),
                side: 1,
                toggle_mode: config.dictation_toggle_mode,
                enabled: true,
            })),
            keep_awake_guard: crate::desktop_os::KeepAwakeGuard::new(),
            tray_active: false,
            pending_restore_window: false,
            pending_quit: false,
            agent_running: true,
            hide_to_tray: false,
            anim_start: Instant::now(),
            notice: None,
            error: None,
            paths,
            config,
            saved_config,
            vault: Arc::new(RwLock::new(None)),
            vault_has_file,
            vault_pass_input: Zeroizing::new(String::new()),
            vault_secret_name: String::new(),
            vault_secret_value: Zeroizing::new(String::new()),
            vault_error: None,
            runtime,
            tx,
            rx,
            ui_ctx,
            journal,
            usage,
            memory_store,
            proxy_state: Arc::new(RwLock::new(None)),
            proxy_port: 0,
            proxy_token,
            proxy_handle: None,
            ipc_handle: None,
            ipc_snapshot,
            llama_server: Arc::new(Mutex::new(LocalLlamaServer::new())),
            providers: ModelProvider::builtin(),
            provider_probes: BTreeMap::new(),
            probe_health: ProbeHealthTracker::default(),
            model_probe_rev: 0,
            provider_probe_revs: BTreeMap::new(),
            provider_context_windows: BTreeMap::new(),
            custom_context_input,
            custom_context_manual,
            local_models,
            model_show_add: false,
            model_show_picker: false,
            hf_query: String::new(),
            hf_searching: false,
            hf_repos: Vec::new(),
            hf_selected_repo: None,
            hf_files: Vec::new(),
            hf_loading_files: false,
            hf_download: None,
            api_key_input: Zeroizing::new(String::new()),
            dictation_enabled: true,
            dictation_side: 1,
            dictation_ai_cleanup: false,
            dictation_history,
            dictation_vocab,
            dictation_vocab_input,
            dictation_vocab_save_failed: false,
            whisper_download_preset: None,
            hotkey_picker_open: false,
            input_devices: dictator_dictation::list_input_devices(),
            capture: None,
            dot_scope: DotScopeSimulation::new(DotScopeTuning::default()),
            last_transcript: String::new(),
            last_frame: Instant::now(),
            backend: detect_backend(),
            host_stats: host_memory_stats(),
            sys_metrics,
            last_stats_poll: Instant::now(),
            computer_tab: 0,
            terminal_expanded: true,
            sandbox_cmd: String::new(),
            sandbox_running: false,
            sandbox_output: None,
            terminal_log: vec!["~/work $ ls -la".into(), "total 0 · isolated workspace ready".into()],
            telegram,
            telegram_reset_diffs,
            telegram_restorable,
            telegram_review_restore: false,
            pairing: Arc::new(Mutex::new(BotPairing::default())),
            bot_token_input: Zeroizing::new(String::new()),
            bot_running: false,
            bot_username: None,
            bot_error: None,
            bot_task: None,
            block_chat_input: String::new(),
            full_access_confirm: false,
            telegram_tab: 0,
            plugins_tab: 0,
            plugins_query: String::new(),
            plugins_connect_id: None,
            plugins,
            mcp_servers,
            mcp_name_input: String::new(),
            mcp_url_input: String::new(),
            mcp_env_input: String::new(),
            mcp_secrets_input: String::new(),
            memories,
            tasks,
            memory_kind: MemoryKind::Fact,
            memory_input: String::new(),
            memory_tab: 0,
            memory_query: String::new(),
            memory_deep_enabled: true,
            deep_memory_install,
            activities,
            activity_filter: String::new(),
            activity_tab: 0,
            system_url_input: "https://github.com/Arean-Max".into(),
            workspace_files: Vec::new(),
            computer_selected_file: None,
            ssh_aliases,
            remote_credentials_script: String::new(),
            phone_from_input,
            phone_key_input: Zeroizing::new(String::new()),
            phone_test_status: None,
            phone_testing: false,
            phone_ledger: PhoneCallsLedger::default(),
            update_window: UpdateNetworkWindow::default(),
            chat_messages: Vec::new(),
            chat_input: String::new(),
            chat_busy: false,
            chat_error: None,
            chat_generation: 0,
            chat_confirm_seq: 0,
            chat_pending_queue: VecDeque::new(),
        };
        state.refresh_workspace_files();
        if start_services {
            state.start_background_services();
        }
        state
    }

    pub fn save_config_if_dirty(&mut self) {
        if self.config != self.saved_config {
            if let Err(err) = self.config.save(&self.paths.config_file()) {
                self.error = Some(err.to_string());
            } else {
                self.saved_config = self.config.clone();
                self.sync_proxy_target();
            }
        }
    }

    pub fn save_telegram_state(&self) {
        save_json(&self.paths.data_dir.join("telegram.json"), &self.telegram);
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.telegram) {
            let _ = rotate_backup_file(&self.paths.data_dir.join("telegram.backup.json"), &bytes);
        }
        save_text_secret(&self.paths.data_dir.join("telegram.seal"), &self.telegram.policy.seal_digest());
    }

    pub fn refresh_ssh_aliases(&mut self) {
        let home = default_home_dir();
        let cfg = (!self.config.ssh_config_file.trim().is_empty())
            .then(|| std::path::PathBuf::from(self.config.ssh_config_file.trim()));
        self.ssh_aliases = parse_ssh_config_aliases(cfg.as_deref(), &home);
    }

    pub fn remote_proxy_bearer_token(&self) -> String {
        if let Some(v) = self.read_vault_secret("REMOTE_PROXY_TOKEN")
            && dictator_sandbox::is_hex_secret_64(&v)
        {
            return v;
        }
        self.proxy_token.to_string()
    }

    pub fn new_remote_pair_secrets(&self) -> (String, String) {
        (generate_hex_secret_64(), generate_hex_secret_64())
    }

    pub fn save_mcp_servers(&self) {
        save_json(&self.paths.data_dir.join("mcp.json"), &self.mcp_servers);
    }

    pub fn save_dictation_vocabulary(&mut self) {
        let now = Self::now_secs();
        let (entries, pre_rejected) = DictationVocabulary::parse_lines(&self.dictation_vocab_input, now);
        let compiled = DictationVocabulary::compile(&entries, pre_rejected);
        let rejected_lines: std::collections::HashSet<&str> =
            compiled.rejected.iter().map(|r| r.line.as_str()).collect();
        let valid_entries: Vec<dictator_dictation::DictationTerm> = entries
            .into_iter()
            .filter(|e| {
                let key = e.heard.first().map(|h| h.as_str()).unwrap_or(e.written.as_str());
                !rejected_lines.contains(key)
            })
            .collect();
        if let Err(err) = save_vocabulary_file(&self.paths.data_dir.join("vocabulary.json"), &valid_entries) {
            self.dictation_vocab_save_failed = true;
            self.error = Some(err);
            return;
        }
        self.dictation_vocab_save_failed = false;
        let rejected_count = compiled.rejected.len();
        let saved_count = valid_entries.len();
        if rejected_count == 0 {
            self.dictation_vocab_input = DictationVocabulary::render_lines(&valid_entries);
            self.notice = Some(format!("Saved {saved_count} vocabulary entries"));
        } else {
            self.notice = Some(format!(
                "Saved {saved_count} vocabulary entries ({rejected_count} skipped)"
            ));
        }
        self.dictation_vocab = compiled;
    }

    pub fn save_plugin_flags(&self) {
        let flags: BTreeMap<&'static str, bool> = self
            .plugins
            .iter()
            .map(|p| (p.id, p.enabled))
            .collect();
        save_json(&self.paths.data_dir.join("plugins.json"), &flags);
    }

    pub fn unlock_vault(&mut self) {
        let pass = self.vault_pass_input.as_bytes().to_vec();
        if pass.len() < 8 {
            self.vault_error = Some("Passphrase must be at least 8 characters".into());
            return;
        }
        match SecretVault::open(self.paths.vault_file(), pass) {
            Ok(v) => {
                let opened = Arc::new(v);
                let redactor_ref = Arc::clone(&opened);
                self.journal.set_redactor(Arc::new(move |s| redactor_ref.redact_str(s)));
                *self.vault.write().unwrap_or_else(|e| e.into_inner()) = Some(opened);
                self.vault_pass_input = Zeroizing::new(String::new());
                self.vault_error = None;
                self.vault_has_file = true;
                self.notice = Some("Vault unlocked".into());
                self.restart_proxy();
            }
            Err(err) => {
                self.vault_error = Some(err.to_string());
            }
        }
    }

    pub fn lock_vault(&mut self) {
        *self.vault.write().unwrap_or_else(|e| e.into_inner()) = None;
        self.notice = Some("Vault locked".into());
        self.restart_proxy();
    }

    pub fn current_provider(&self) -> ModelProvider {
        let mut prov = ModelProvider::by_id(&self.config.provider)
            .unwrap_or_else(|| self.providers[0].clone());
        if prov.id == "custom" {
            if !self.config.custom_name.trim().is_empty() {
                prov.title = self.config.custom_name.trim().to_string();
            }
            if !self.config.custom_base_url.trim().is_empty() {
                prov.base_url = self.config.custom_base_url.trim().to_string();
            }
        }
        prov
    }

    pub fn effective_base_url(&self) -> String {
        if !self.config.custom_base_url.is_empty() {
            return self.config.custom_base_url.clone();
        }
        self.current_provider().base_url
    }

    pub fn refresh_local_models(&mut self) {
        self.local_models = scan_local_models(&self.paths.models_dir).unwrap_or_default();
    }

    pub fn refresh_input_devices(&mut self) {
        self.input_devices = dictator_dictation::list_input_devices();
    }

    pub fn refresh_workspace_files(&mut self) {
        self.workspace_files =
            dictator_sandbox::list_workspace_dir(&self.paths.data_dir, ".").unwrap_or_default();
    }

    pub fn reload_memories(&mut self) {
        if let Some(store) = &self.memory_store {
            self.memories = store.list_memories(100).unwrap_or_default();
            self.tasks = store.list_tasks(false, 50).unwrap_or_default();
        }
    }

    pub fn reload_activities(&mut self) {
        if let Some(store) = &self.memory_store {
            self.activities = store.recent_activity(120).unwrap_or_default();
        }
    }

    pub fn record_activity(&mut self, action: &str, outcome: &str, detail: &str) {
        let now = Self::now_secs();
        if !self.usage.record_activity_event(action, detail, now) {
            return;
        }
        self.journal.log(action, detail);
        if let Some(store) = &self.memory_store {
            let cutoff = self.usage.accept_from_secs() as i64;
            let _ = store.log_activity_at(action, outcome, detail, now as i64, cutoff);
            self.reload_activities();
        }
    }

    pub fn now_secs() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
    }
}

fn default_plugins() -> Vec<PluginEntry> {
    vec![
        PluginEntry { id: "terminal", title: "Local Sandbox Shell", kind: "Service", summary: "Run commands isolated with bwrap/containers", enabled: true },
        PluginEntry { id: "hf-hub", title: "Hugging Face Hub", kind: "App", summary: "Search and download quantized GGUF models", enabled: true },
        PluginEntry { id: "whisper-local", title: "Local Whisper", kind: "Add-on", summary: "Offline speech recognition without cloud upload", enabled: true },
        PluginEntry { id: "telegram-bot", title: "Telegram Bot API", kind: "App", summary: "Safe owner-paired remote control via @BotFather", enabled: true },
        PluginEntry { id: "sqlite-memory", title: "Encrypted Memory DB", kind: "Service", summary: "Embedded SQLite memory with zero JVM/Python overhead", enabled: true },
        PluginEntry { id: "phone-calls", title: "Phone Calls", kind: "Service", summary: "Place outgoing voice calls via Bland AI or Speko", enabled: true },
        PluginEntry { id: "mcp-bridge", title: "Local MCP Socket", kind: "Add-on", summary: "Connect external tools via local UNIX/pipe JSON-RPC", enabled: false },
    ]
}

fn load_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_text_secret(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("seal.tmp");
    if std::fs::write(&tmp, content).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::rename(&tmp, path);
    }
}

fn save_json<T: serde::Serialize>(path: &Path, value: &T) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(value) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

fn random_hex_token() -> String {
    let mut rng = rand::rng();
    let bytes: [u8; 16] = rng.random();
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
