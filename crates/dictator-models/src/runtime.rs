use std::path::Path;
use std::time::{Duration, Instant};

use dictator_core::CoreError;
use serde::{Deserialize, Serialize};
use tokio::process::{Child, Command};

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

pub struct LocalLlamaServer {
    child: Option<Child>,
    active_model: Option<String>,
    last_used: Instant,
}

impl LocalLlamaServer {
    pub fn new() -> Self {
        Self { child: None, active_model: None, last_used: Instant::now() }
    }

    pub fn ensure_started(&mut self, model_path: &Path, port: u16) -> Result<(), CoreError> {
        self.ensure_started_with_bin(model_path, port, None)
    }

    pub fn ensure_started_with_bin(
        &mut self,
        model_path: &Path,
        port: u16,
        binary: Option<&Path>,
    ) -> Result<(), CoreError> {
        let model_key = model_path.to_string_lossy().into_owned();
        if self.active_model.as_deref() == Some(&model_key) && self.is_running() {
            self.last_used = Instant::now();
            return Ok(());
        }
        self.stop();
        let prog = binary.unwrap_or_else(|| Path::new("llama-server"));
        let mut cmd = Command::new(prog);
        cmd.args(["--host", "127.0.0.1", "--port", &port.to_string(), "--ctx-size", "4096", "-m", &model_key])
            .kill_on_drop(true);
        if let Some(parent) = prog.parent()
            && !parent.as_os_str().is_empty()
        {
            cmd.current_dir(parent);
            cmd.env("LD_LIBRARY_PATH", parent);
            #[cfg(target_os = "windows")]
            if let Some(cur) = std::env::var_os("PATH") {
                let mut paths = vec![parent.to_path_buf()];
                paths.extend(std::env::split_paths(&cur));
                if let Ok(joined) = std::env::join_paths(paths) {
                    cmd.env("PATH", joined);
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(0x0800_0000);
        }
        let child = cmd
            .spawn()
            .map_err(|e| CoreError::Io(format!("failed to start llama-server: {e}")))?;
        self.child = Some(child);
        self.active_model = Some(model_key);
        self.last_used = Instant::now();
        Ok(())
    }

    pub fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    pub fn unload_if_idle(&mut self, idle_secs: u64) -> bool {
        if idle_secs > 0 && self.is_running() && self.last_used.elapsed().as_secs() >= idle_secs {
            self.stop();
            return true;
        }
        false
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.as_mut().and_then(|c| c.try_wait().ok().flatten()), None) && self.child.is_some()
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
        }
        self.active_model = None;
    }
}

impl Default for LocalLlamaServer {
    fn default() -> Self {
        Self::new()
    }
}

