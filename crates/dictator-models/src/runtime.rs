use std::collections::{BTreeMap, BTreeSet};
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
    Timeout,
    NoModelsLoaded,
    Rejected(u16),
}

#[derive(Debug, Default)]
pub struct ProbeHealthTracker {
    last_ok: BTreeMap<String, (HealthStatus, Vec<String>)>,
    missed_once: BTreeSet<String>,
}

impl ProbeHealthTracker {
    pub fn record(
        &mut self,
        key: &str,
        status: HealthStatus,
        models: Vec<String>,
    ) -> (HealthStatus, Vec<String>) {
        match status {
            HealthStatus::Timeout => {
                if self.missed_once.insert(key.to_string()) {
                    if let Some((prev_status, prev_models)) = self.last_ok.get(key) {
                        return (prev_status.clone(), prev_models.clone());
                    }
                } else {
                    self.missed_once.remove(key);
                    self.last_ok.remove(key);
                }
                (HealthStatus::NotRunning, Vec::new())
            }
            HealthStatus::Ok => {
                self.missed_once.remove(key);
                self.last_ok
                    .insert(key.to_string(), (HealthStatus::Ok, models.clone()));
                (HealthStatus::Ok, models)
            }
            other => {
                self.missed_once.remove(key);
                self.last_ok.remove(key);
                (other, models)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelProbeResult {
    pub status: HealthStatus,
    pub models: Vec<String>,
    #[serde(default)]
    pub detected_context_window: Option<u32>,
}

#[derive(Deserialize)]
struct OpenAiModelsResponse {
    #[serde(default)]
    data: Vec<OpenAiModelItem>,
}

#[derive(Deserialize)]
struct OpenAiModelMeta {
    n_ctx_train: Option<u32>,
}

#[derive(Deserialize)]
struct OpenAiModelItem {
    context_length: Option<u32>,
    max_model_len: Option<u32>,
    max_context_length: Option<u32>,
    meta: Option<OpenAiModelMeta>,
}

pub async fn probe_provider_models(provider: &ModelProvider, base_url: &str, api_key: &str) -> Result<ModelProbeResult, CoreError> {
    let trimmed_base = base_url.trim_end_matches('/');
    if trimmed_base.is_empty() {
        return Ok(ModelProbeResult {
            status: HealthStatus::NotRunning,
            models: Vec::new(),
            detected_context_window: None,
        });
    }
    let url = format!("{trimmed_base}/models");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| CoreError::Io(e.to_string()))?;
    let mut req = client.get(url);
    for (k, v) in provider.auth_headers(api_key) {
        req = req.header(k, v);
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(err) => {
            let status = if err.is_timeout() && !err.is_connect() {
                HealthStatus::Timeout
            } else {
                HealthStatus::NotRunning
            };
            return Ok(ModelProbeResult {
                status,
                models: Vec::new(),
                detected_context_window: None,
            });
        }
    };
    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Ok(ModelProbeResult {
            status: HealthStatus::Rejected(status),
            models: Vec::new(),
            detected_context_window: None,
        });
    }
    if status != 200 {
        return Ok(ModelProbeResult {
            status: HealthStatus::NotRunning,
            models: Vec::new(),
            detected_context_window: None,
        });
    }
    let raw_json: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
    let models = provider.filter_chat_models(&raw_json);
    let body: OpenAiModelsResponse = serde_json::from_value(raw_json).unwrap_or(OpenAiModelsResponse { data: Vec::new() });
    let advertised = body
        .data
        .iter()
        .filter_map(|m| {
            [
                m.context_length,
                m.max_model_len,
                m.max_context_length,
                m.meta.as_ref().and_then(|meta| meta.n_ctx_train),
            ]
            .into_iter()
            .flatten()
            .filter(|&n| n > 0)
            .min()
        })
        .next();
    if provider.public_model_list && !provider.is_local && api_key != "local" && !api_key.is_empty() {
        let probe_model = provider
            .pick_best_model(&models)
            .unwrap_or_else(|| provider.default_model.clone());
        if !probe_model.is_empty() {
            let mut chat_req = client
                .post(format!("{trimmed_base}/chat/completions"))
                .json(&serde_json::json!({
                    "model": probe_model,
                    "messages": [{ "role": "user", "content": "hi" }],
                    "max_tokens": 1
                }));
            for (k, v) in provider.auth_headers(api_key) {
                chat_req = chat_req.header(k, v);
            }
            if let Ok(c_resp) = chat_req.send().await {
                let cs = c_resp.status().as_u16();
                if cs == 401 || cs == 403 {
                    return Ok(ModelProbeResult {
                        status: HealthStatus::Rejected(cs),
                        models: Vec::new(),
                        detected_context_window: None,
                    });
                }
            }
        }
    }
    let active_ctx = probe_props_context(&client, trimmed_base, provider, api_key).await;
    let detected_context_window = match (advertised, active_ctx) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    let health = if models.is_empty() { HealthStatus::NoModelsLoaded } else { HealthStatus::Ok };
    Ok(ModelProbeResult {
        status: health,
        models,
        detected_context_window,
    })
}

async fn probe_props_context(
    client: &reqwest::Client,
    trimmed_base: &str,
    provider: &ModelProvider,
    api_key: &str,
) -> Option<u32> {
    let root = trimmed_base.strip_suffix("/v1").unwrap_or(trimmed_base);
    let mut req = client.get(format!("{root}/props")).timeout(Duration::from_secs(2));
    for (k, v) in provider.auth_headers(api_key) {
        req = req.header(k, v);
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().await.ok()?;
    val["default_generation_settings"]["n_ctx"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0)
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

