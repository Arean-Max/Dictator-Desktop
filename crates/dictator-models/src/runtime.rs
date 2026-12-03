use std::time::Duration;

use dictator_core::CoreError;
use serde::{Deserialize, Serialize};

use crate::provider::ModelProvider;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    Ok,
    NotRunning,
    NoModelsLoaded,
    Rejected(u16),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelProbeResult {
    pub status: HealthStatus,
    pub models: Vec<String>,
}

#[derive(Deserialize)]
struct OpenAiModelsResponse {
    #[serde(default)]
    data: Vec<OpenAiModelItem>,
}

#[derive(Deserialize)]
struct OpenAiModelItem {
    id: String,
}

pub async fn probe_provider_models(provider: &ModelProvider, base_url: &str, api_key: &str) -> Result<ModelProbeResult, CoreError> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| CoreError::Io(e.to_string()))?;
    let mut req = client.get(url);
    for (k, v) in provider.auth_headers(api_key) {
        req = req.header(k, v);
    }
    let Ok(resp) = req.send().await else {
        return Ok(ModelProbeResult { status: HealthStatus::NotRunning, models: Vec::new() });
    };
    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Ok(ModelProbeResult { status: HealthStatus::Rejected(status), models: Vec::new() });
    }
    if status != 200 {
        return Ok(ModelProbeResult { status: HealthStatus::NotRunning, models: Vec::new() });
    }
    let body: OpenAiModelsResponse = resp.json().await.unwrap_or(OpenAiModelsResponse { data: Vec::new() });
    let models: Vec<String> = body.data.into_iter().map(|m| m.id).collect();
    let health = if models.is_empty() { HealthStatus::NoModelsLoaded } else { HealthStatus::Ok };
    Ok(ModelProbeResult { status: health, models })
}
