use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentLane {
    Main,
    Fast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SandboxMode {
    Auto,
    Container,
    Bubblewrap,
    Process,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentBackend {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SshMode {
    Profile,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhoneCallProviderId {
    Bland,
    Speko,
}

impl PhoneCallProviderId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bland => "bland",
            Self::Speko => "speko",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Bland => "Bland AI",
            Self::Speko => "Speko",
        }
    }

    pub fn secret_name(self) -> &'static str {
        match self {
            Self::Bland => "PHONE_BLAND_API_KEY",
            Self::Speko => "PHONE_SPEKO_API_KEY",
        }
    }

    pub fn key_page(self) -> &'static str {
        match self {
            Self::Bland => "https://app.bland.ai/dashboard/settings",
            Self::Speko => "https://platform.speko.ai/agents/keys",
        }
    }

    pub fn numbers_page(self) -> &'static str {
        match self {
            Self::Bland => "https://app.bland.ai/dashboard/phone-numbers",
            Self::Speko => "https://platform.speko.ai/agents/phone-numbers",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "bland" | "blandai" | "bland_ai" => Some(Self::Bland),
            "speko" => Some(Self::Speko),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ChatGptSessionMeta {
    pub client_id: String,
    pub host_id: String,
    pub email: String,
    pub workspace_id: String,
    pub sign_in_ended: bool,
    pub has_active_session: bool,
}

impl ChatGptSessionMeta {
    pub fn reauthorizes_same_account(&self) -> bool {
        !self.client_id.is_empty() && (self.has_active_session || self.sign_in_ended)
    }

    pub fn clear_for_account_switch(&mut self) {
        self.client_id.clear();
        self.host_id.clear();
        self.email.clear();
        self.workspace_id.clear();
        self.sign_in_ended = false;
        self.has_active_session = false;
    }

    pub fn mark_sign_in_ended(&mut self) {
        self.has_active_session = false;
        self.sign_in_ended = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CustomApiMode {
    Auto,
    Chat,
    Responses,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Auto,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiLanguage {
    En,
    Ru,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HarnessConfig {
    pub provider: String,
    pub model: String,
    pub fast_model: String,
    pub custom_name: String,
    pub custom_base_url: String,
    pub custom_api: CustomApiMode,
    pub custom_sends_effort: bool,
    pub custom_context_window: Option<u32>,
    pub reasoning_effort: ReasoningEffort,
    pub auto_speed: bool,
    pub max_tokens: u32,
    pub daily_limit: u32,
    pub internet_access: bool,
    pub auto_approve: bool,
    pub lockdown: bool,
    pub sandbox_mode: SandboxMode,
    pub sandbox_memory_mb: u32,
    pub auto_unload_idle_secs: u64,
    pub tray_only_on_close: bool,
    pub launch_at_login: bool,
    pub keep_awake: bool,
    pub auto_check_updates: bool,
    pub theme: ThemeMode,
    pub language: UiLanguage,
    pub speech_language: String,
    pub dictation_hotkey: String,
    pub dictation_cancel_hotkey: String,
    pub dictation_toggle_mode: bool,
    pub dictation_sounds: bool,
    pub dictation_sound_volume_pct: u8,
    pub dictation_device: String,
    pub dictation_restore_clipboard: bool,
    pub dictation_copy_only: bool,
    pub dictation_history_limit: u8,
    pub whisper_languages: Vec<String>,
    pub custom_instructions: String,
    pub whisper_model: String,
    pub backend: AgentBackend,
    pub remote_agent_port: u16,
    pub remote_proxy_port: u16,
    pub ssh_mode: SshMode,
    pub ssh_profile: String,
    pub ssh_config_file: String,
    pub ssh_host: String,
    pub ssh_user: String,
    pub ssh_port: u16,
    pub ssh_identity_file: String,
    pub ssh_jump: String,
    pub phone_provider: PhoneCallProviderId,
    pub phone_from_by_provider: BTreeMap<String, String>,
    pub chatgpt_meta: ChatGptSessionMeta,
    pub tool_rules: BTreeMap<String, String>,
}

impl Default for HarnessConfig {
    fn default() -> Self {
        Self {
            provider: "ollama".into(),
            model: String::new(),
            fast_model: String::new(),
            custom_name: String::new(),
            custom_base_url: String::new(),
            custom_api: CustomApiMode::Auto,
            custom_sends_effort: true,
            custom_context_window: None,
            reasoning_effort: ReasoningEffort::Auto,
            auto_speed: true,
            max_tokens: 4096,
            daily_limit: 500,
            internet_access: false,
            auto_approve: false,
            lockdown: false,
            sandbox_mode: SandboxMode::Auto,
            sandbox_memory_mb: 512,
            auto_unload_idle_secs: 300,
            tray_only_on_close: true,
            launch_at_login: false,
            keep_awake: false,
            auto_check_updates: false,
            theme: ThemeMode::Light,
            language: UiLanguage::Ru,
            speech_language: "auto".into(),
            dictation_hotkey: "Alt".into(),
            dictation_cancel_hotkey: "Esc".into(),
            dictation_toggle_mode: false,
            dictation_sounds: true,
            dictation_sound_volume_pct: 50,
            dictation_device: String::new(),
            dictation_restore_clipboard: true,
            dictation_copy_only: false,
            dictation_history_limit: 1,
            whisper_languages: Vec::new(),
            custom_instructions: String::new(),
            whisper_model: "tiny".into(),
            backend: AgentBackend::Local,
            remote_agent_port: 8642,
            remote_proxy_port: 8080,
            ssh_mode: SshMode::Profile,
            ssh_profile: String::new(),
            ssh_config_file: String::new(),
            ssh_host: String::new(),
            ssh_user: String::new(),
            ssh_port: 22,
            ssh_identity_file: String::new(),
            ssh_jump: String::new(),
            phone_provider: PhoneCallProviderId::Bland,
            phone_from_by_provider: BTreeMap::new(),
            chatgpt_meta: ChatGptSessionMeta::default(),
            tool_rules: BTreeMap::new(),
        }
    }
}

impl HarnessConfig {
    pub fn is_remote_backend(&self) -> bool {
        self.backend == AgentBackend::Remote
    }

    pub fn validate_ssh_destination(value: &str) -> Result<String, CoreError> {
        let trimmed = value.trim();
        if trimmed.starts_with('-') {
            return Err(CoreError::Config("SSH host, profile, user, and jump cannot start with '-'".into()));
        }
        if trimmed.contains(['\r', '\n', '\0']) {
            return Err(CoreError::Config("SSH field contains invalid control characters".into()));
        }
        Ok(trimmed.to_string())
    }

    pub fn set_kv(&mut self, key: &str, value: &str) -> Result<(), CoreError> {
        let parse_bool = |v: &str| -> Result<bool, CoreError> {
            match v.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => Ok(true),
                "0" | "false" | "no" | "off" => Ok(false),
                _ => Err(CoreError::Config(format!("invalid boolean for {key}: {v}"))),
            }
        };
        let parse_port = |v: &str| -> Result<u16, CoreError> {
            let p: u16 = v.trim().parse().map_err(|_| CoreError::Config(format!("invalid port for {key}: {v}")))?;
            if p == 0 {
                return Err(CoreError::Config(format!("port for {key} must be 1..65535")));
            }
            Ok(p)
        };
        match key {
            "backend" => {
                self.backend = match value.trim().to_ascii_lowercase().as_str() {
                    "local" => AgentBackend::Local,
                    "remote" => AgentBackend::Remote,
                    _ => return Err(CoreError::Config("backend must be 'local' or 'remote'".into())),
                };
            }
            "remoteAgentPort" | "remote_agent_port" => self.remote_agent_port = parse_port(value)?,
            "remoteProxyPort" | "remote_proxy_port" => self.remote_proxy_port = parse_port(value)?,
            "sshMode" | "ssh_mode" => {
                self.ssh_mode = match value.trim().to_ascii_lowercase().as_str() {
                    "profile" => SshMode::Profile,
                    "manual" => SshMode::Manual,
                    _ => return Err(CoreError::Config("sshMode must be 'profile' or 'manual'".into())),
                };
            }
            "sshProfile" | "ssh_profile" => self.ssh_profile = Self::validate_ssh_destination(value)?,
            "sshConfigFile" | "ssh_config_file" => {
                let v = value.trim();
                self.ssh_config_file = if v == "default" { String::new() } else { v.to_string() };
            }
            "sshHost" | "ssh_host" => self.ssh_host = Self::validate_ssh_destination(value)?,
            "sshUser" | "ssh_user" => self.ssh_user = Self::validate_ssh_destination(value)?,
            "sshPort" | "ssh_port" => self.ssh_port = parse_port(value)?,
            "sshIdentityFile" | "ssh_identity_file" => {
                let v = value.trim();
                self.ssh_identity_file = if v == "default" { String::new() } else { v.to_string() };
            }
            "sshJump" | "ssh_jump" => {
                let v = value.trim();
                self.ssh_jump = if v == "default" { String::new() } else { Self::validate_ssh_destination(v)? };
            }
            "phoneProvider" | "phone_provider" => {
                self.phone_provider = PhoneCallProviderId::from_id(value)
                    .ok_or_else(|| CoreError::Config("phoneProvider must be 'bland' or 'speko'".into()))?;
            }
            "internet" | "internet_access" => self.internet_access = parse_bool(value)?,
            "autoApprove" | "auto_approve" => self.auto_approve = parse_bool(value)?,
            "lockdown" => self.lockdown = parse_bool(value)?,
            "provider" => self.provider = value.trim().to_string(),
            "model" => self.model = value.trim().to_string(),
            "fastModel" | "fast_model" => self.fast_model = value.trim().to_string(),
            "dictationHistoryLimit" | "dictation_history_limit" => {
                let n: u8 = value.trim().parse().map_err(|_| CoreError::Config("invalid dictationHistoryLimit".into()))?;
                if !matches!(n, 0 | 1 | 5 | 10) {
                    return Err(CoreError::Config("dictationHistoryLimit must be 0, 1, 5, or 10".into()));
                }
                self.dictation_history_limit = n;
            }
            "whisperLanguages" | "whisper_languages" => {
                self.whisper_languages = value
                    .split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "customBaseUrl" | "custom_base_url" => self.custom_base_url = value.trim().to_string(),
            "reasoningEffort" | "reasoning_effort" => {
                self.reasoning_effort = match value.trim().to_ascii_lowercase().as_str() {
                    "auto" => ReasoningEffort::Auto,
                    "low" => ReasoningEffort::Low,
                    "medium" => ReasoningEffort::Medium,
                    "high" => ReasoningEffort::High,
                    _ => return Err(CoreError::Config("reasoningEffort must be auto, low, medium, or high".into())),
                };
            }
            _ => return Err(CoreError::Config(format!("unknown config key: {key}"))),
        }
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self, CoreError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let meta = std::fs::metadata(path)?;
        if meta.len() > 1_048_576 {
            return Err(CoreError::Config("config file exceeds 1 MiB limit".into()));
        }
        let raw = std::fs::read_to_string(path)?;
        serde_json::from_str(&raw).map_err(|e| CoreError::Config(e.to_string()))
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_vec_pretty(self).map_err(|e| CoreError::Config(e.to_string()))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

pub fn lockdown_disabled_summary(remote: bool, lang: UiLanguage) -> Vec<&'static str> {
    if remote {
        match lang {
            UiLanguage::Ru => vec![
                "Автоматизации и фоновые задачи отключены",
                "Инструменты Telegram-клиента переведены в ручное подтверждение",
                "Удалённый агент Hermes сохраняет собственный доступ к сети, вебу и терминалу на удалённом хосте; Lockdown ограничивает только инструменты и планировщик этого приложения.",
            ],
            UiLanguage::En => vec![
                "Background automations and scheduled tasks disabled",
                "Telegram client actions require explicit confirmation",
                "The remote Hermes agent keeps its own internet, web and terminal tools; Lockdown covers only Dictator's tools and schedulers on this desktop.",
            ],
        }
    } else {
        match lang {
            UiLanguage::Ru => vec![
                "Автоматизации и фоновые задачи отключены",
                "Доступ в интернет из песочницы заблокирован",
                "Выполнение команд без подтверждения запрещено",
                "Инструменты Telegram-клиента требуют подтверждения",
                "HTML и 3D-виджеты отключены",
            ],
            UiLanguage::En => vec![
                "Background automations and scheduled tasks disabled",
                "Sandbox internet access blocked",
                "Shell commands require manual confirmation",
                "Telegram client actions require explicit confirmation",
                "No HTML or 3D widgets",
            ],
        }
    }
}

pub fn rotate_backup_file(primary_backup: &Path, contents: &[u8]) -> Result<PathBuf, CoreError> {
    if let Some(parent) = primary_backup.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let slots = backup_slot_paths(primary_backup);
    let target = if let Some(free) = slots.iter().find(|p| !p.exists()) {
        free.clone()
    } else {
        slots
            .iter()
            .skip(1)
            .max_by_key(|p| {
                std::fs::metadata(p)
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH)
            })
            .cloned()
            .unwrap_or_else(|| slots[0].clone())
    };
    let tmp = target.with_extension("bak.tmp");
    std::fs::write(&tmp, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, &target)?;
    Ok(target)
}

fn backup_slot_paths(primary: &Path) -> [PathBuf; 3] {
    let parent = primary.parent().unwrap_or_else(|| Path::new("."));
    let stem = primary.file_stem().and_then(|s| s.to_str()).unwrap_or("backup");
    let ext = primary.extension().and_then(|s| s.to_str());
    let make_slot = |suffix: &str| -> PathBuf {
        match ext {
            Some(e) if !e.is_empty() => parent.join(format!("{stem}{suffix}.{e}")),
            _ => parent.join(format!("{stem}{suffix}")),
        }
    };
    [primary.to_path_buf(), make_slot("-2"), make_slot("-3")]
}


