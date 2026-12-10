use std::path::Path;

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
    pub custom_instructions: String,
    pub whisper_model: String,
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
            custom_instructions: String::new(),
            whisper_model: "tiny".into(),
        }
    }
}

impl HarnessConfig {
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


