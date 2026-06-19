use serde::{Deserialize, Serialize};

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
    pub custom_base_url: String,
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
    pub theme: ThemeMode,
    pub language: UiLanguage,
    pub dictation_hotkey: String,
    pub whisper_model: String,
}

impl Default for HarnessConfig {
    fn default() -> Self {
        Self {
            provider: "ollama".into(),
            model: String::new(),
            fast_model: String::new(),
            custom_base_url: String::new(),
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
            theme: ThemeMode::System,
            language: UiLanguage::En,
            dictation_hotkey: "Alt".into(),
            whisper_model: "tiny".into(),
        }
    }
}

