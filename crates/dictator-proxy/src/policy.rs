use std::collections::HashSet;

use serde_json::{Map, Value};

#[derive(Debug, Clone)]
pub struct ProxyPolicy {
    pub default_model: String,
    pub allowed_models: HashSet<String>,
    pub max_tokens: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyDecision {
    Forward { path: String, body: Vec<u8>, rewritten_model: Option<String> },
    Reject { status: u16, message: String },
}

impl ProxyPolicy {
    pub fn is_allowed_path(path: &str) -> Option<&'static str> {
        let trimmed = path.trim_start_matches('/').trim_start_matches("llm/v1/").trim_start_matches("v1/");
        match trimmed {
            "chat/completions" => Some("chat/completions"),
            "embeddings" => Some("embeddings"),
            "models" => Some("models"),
            _ => None,
        }
    }

    pub fn enforce(&self, path: &str, raw_body: &[u8]) -> ProxyDecision {
        let Some(clean_path) = Self::is_allowed_path(path) else {
            return ProxyDecision::Reject { status: 403, message: "endpoint path denied".into() };
        };
        if raw_body.is_empty() {
            return ProxyDecision::Forward { path: clean_path.into(), body: Vec::new(), rewritten_model: None };
        }
        let Ok(mut root) = serde_json::from_slice::<Map<String, Value>>(raw_body) else {
            return ProxyDecision::Reject { status: 400, message: "invalid json payload".into() };
        };
        let mut rewritten = None;
        let requested = root.get("model").and_then(Value::as_str).unwrap_or("");
        if !self.default_model.is_empty()
            && requested != self.default_model
            && !self.allowed_models.contains(requested)
        {
            root.insert("model".into(), Value::String(self.default_model.clone()));
            rewritten = Some(self.default_model.clone());
        }
        clamp_tokens(&mut root, self.max_tokens);
        let body = serde_json::to_vec(&root).unwrap_or_default();
        ProxyDecision::Forward { path: clean_path.into(), body, rewritten_model: rewritten }
    }
}

fn clamp_tokens(root: &mut Map<String, Value>, cap: u32) {
    if cap == 0 {
        return;
    }
    for key in ["max_tokens", "max_completion_tokens"] {
        if let Some(val) = root.get(key).and_then(Value::as_u64)
            && val > u64::from(cap)
        {
            root.insert(key.into(), Value::from(cap));
        }
    }
}
