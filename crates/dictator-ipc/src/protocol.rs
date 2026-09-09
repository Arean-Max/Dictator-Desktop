use serde::{Deserialize, Serialize};

pub const MAX_IPC_LINE_BYTES: usize = 1_048_576;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Ping,
    Status,
    StartAgent,
    StopAgent,
    ToggleDictation,
    ShowSection { section: String },
    SelectModel { provider: String, model: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum IpcResponse {
    Ok { message: String },
    State { running: bool, provider: String, model: String, requests_today: u32 },
    Err { message: String },
}

pub fn encode_line<T: Serialize>(value: &T) -> Result<String, dictator_core::CoreError> {
    let mut line = serde_json::to_string(value).map_err(|e| dictator_core::CoreError::Config(e.to_string()))?;
    line.push('\n');
    Ok(line)
}
