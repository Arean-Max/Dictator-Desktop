use std::collections::HashSet;

use dictator_core::ReasoningEffort;
use serde_json::{Map, Value};

pub const DEFAULT_UNKNOWN_CONTEXT_TOKENS: u32 = 200_000;

const RETIRED_TOOL_NAMES: &[&str] = &["cronjob", "todo", "todos", "loom_edit_installed"];

#[derive(Debug, Clone, Default)]
pub struct ProxyPolicy {
    pub default_model: String,
    pub allowed_models: HashSet<String>,
    pub max_tokens: u32,
}

#[derive(Debug, Clone)]
pub struct ProxyRequestOptions {
    pub provider_id: String,
    pub is_custom: bool,
    pub custom_sends_effort: bool,
    pub reasoning_effort: ReasoningEffort,
}

impl Default for ProxyRequestOptions {
    fn default() -> Self {
        Self {
            provider_id: String::new(),
            is_custom: false,
            custom_sends_effort: true,
            reasoning_effort: ReasoningEffort::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyDecision {
    Forward { path: String, body: Vec<u8>, rewritten_model: Option<String> },
    Reject { status: u16, message: String },
}

pub fn effective_context_window(configured: Option<u32>, detected: Option<u32>) -> u32 {
    configured
        .filter(|&v| v > 0)
        .or_else(|| detected.filter(|&v| v > 0))
        .unwrap_or(DEFAULT_UNKNOWN_CONTEXT_TOKENS)
}

pub fn compaction_trigger_tokens(context_window: u32) -> u32 {
    let ctx = context_window.max(4096);
    ((u64::from(ctx) * 72) / 100).clamp(3072, 160_000) as u32
}

pub fn is_forwardable_query(query: &str) -> bool {
    if query.len() > 2048 {
        return false;
    }
    let bytes = query.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if matches!(b, b'\r' | b'\n' | b'#' | b' ') || b < 0x20 || b >= 0x7f {
            return false;
        }
        if b == b'%' {
            if i + 2 >= bytes.len() || !bytes[i + 1].is_ascii_hexdigit() || !bytes[i + 2].is_ascii_hexdigit() {
                return false;
            }
            i += 3;
            continue;
        }
        i += 1;
    }
    true
}

pub fn strip_llm_prefix(path: &str) -> &str {
    let trimmed = path.trim_start_matches('/');
    if let Some(rest) = trimmed.strip_prefix("llm/v1/") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("v1/") {
        rest
    } else {
        trimmed
    }
}

pub fn decode_upstream_path(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.len() > 512 {
        return None;
    }
    for seg in raw.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
    }
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        let allowed_raw = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'.' | b'_' | b'~' | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+'
                    | b',' | b'=' | b':' | b'@' | b'%' | b'/'
            );
        if !allowed_raw {
            return None;
        }
        if b == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let h = hex_digit(bytes[i + 1])?;
            let l = hex_digit(bytes[i + 2])?;
            let val = (h << 4) | l;
            if val == b'%' || val == b'\\' || val == b'?' || val == b'#' || !(0x21..=0x7e).contains(&val) {
                return None;
            }
            decoded.push(val);
            i += 3;
        } else {
            decoded.push(b);
            i += 1;
        }
    }
    let decoded_str = String::from_utf8(decoded).ok()?;
    if decoded_str.contains("..") {
        return None;
    }
    let raw_segs = raw.split('/').count();
    let dec_segs = decoded_str.split('/').count();
    if raw_segs != dec_segs || decoded_str.split('/').any(|s| s.is_empty() || s == ".") {
        return None;
    }
    Some(decoded_str)
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

impl ProxyPolicy {
    pub fn is_allowed_path(path: &str) -> Option<&'static str> {
        let rel = strip_llm_prefix(path);
        let decoded = decode_upstream_path(rel)?;
        if decoded != rel {
            return None;
        }
        match decoded.as_str() {
            "chat/completions" => Some("chat/completions"),
            "responses" => Some("responses"),
            "embeddings" => Some("embeddings"),
            "models" => Some("models"),
            _ => None,
        }
    }

    pub fn enforce(&self, path: &str, raw_body: &[u8]) -> ProxyDecision {
        self.enforce_with_options(path, None, raw_body, &ProxyRequestOptions::default())
    }

    pub fn enforce_with_options(
        &self,
        path: &str,
        query: Option<&str>,
        raw_body: &[u8],
        opts: &ProxyRequestOptions,
    ) -> ProxyDecision {
        if let Some(q) = query
            && !is_forwardable_query(q)
        {
            return ProxyDecision::Reject { status: 400, message: "malformed query string".into() };
        }
        let rel = strip_llm_prefix(path);
        if decode_upstream_path(rel).is_none() {
            return ProxyDecision::Reject { status: 400, message: "malformed upstream path".into() };
        }
        let Some(clean_path) = Self::is_allowed_path(path) else {
            return ProxyDecision::Reject { status: 403, message: "endpoint path denied".into() };
        };
        if raw_body.is_empty() {
            return ProxyDecision::Forward { path: clean_path.into(), body: Vec::new(), rewritten_model: None };
        }
        let Ok(mut root) = serde_json::from_slice::<Map<String, Value>>(raw_body) else {
            return ProxyDecision::Reject { status: 400, message: "invalid json payload".into() };
        };
        drop_retired_tools(&mut root);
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
        apply_reasoning_effort(&mut root, opts);
        let body = serde_json::to_vec(&root).unwrap_or_default();
        ProxyDecision::Forward { path: clean_path.into(), body, rewritten_model: rewritten }
    }
}

fn drop_retired_tools(root: &mut Map<String, Value>) {
    let Some(tools) = root.get("tools").and_then(Value::as_array) else {
        return;
    };
    let kept: Vec<Value> = tools
        .iter()
        .filter(|tool| {
            let name = tool
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(Value::as_str)
                .or_else(|| tool.get("name").and_then(Value::as_str));
            !name.is_some_and(|n| RETIRED_TOOL_NAMES.contains(&n))
        })
        .cloned()
        .collect();
    if kept.len() != tools.len() {
        if kept.is_empty() {
            root.remove("tools");
        } else {
            root.insert("tools".into(), Value::Array(kept));
        }
    }
}

fn clamp_tokens(root: &mut Map<String, Value>, cap: u32) {
    for key in ["max_tokens", "max_completion_tokens"] {
        let Some(val) = root.get(key) else {
            continue;
        };
        let Some(num) = val.as_u64() else {
            root.remove(key);
            continue;
        };
        if cap > 0 && num > u64::from(cap) {
            root.insert(key.into(), Value::from(cap));
        }
    }
    if cap > 0 && !root.contains_key("max_tokens") && !root.contains_key("max_completion_tokens") {
        root.insert("max_tokens".into(), Value::from(cap));
    }
}

fn apply_reasoning_effort(root: &mut Map<String, Value>, opts: &ProxyRequestOptions) {
    if opts.is_custom && !opts.custom_sends_effort {
        root.remove("reasoning_effort");
        root.remove("reasoning");
        return;
    }
    let effort = match opts.reasoning_effort {
        ReasoningEffort::Low => "low",
        ReasoningEffort::Medium => "medium",
        ReasoningEffort::High => "high",
        ReasoningEffort::Auto => return,
    };
    if opts.provider_id == "openrouter" {
        root.insert("reasoning".into(), serde_json::json!({ "effort": effort }));
        root.insert("reasoning_effort".into(), Value::String(effort.into()));
    } else if matches!(opts.provider_id.as_str(), "openai" | "xai")
        || (opts.is_custom && opts.custom_sends_effort)
    {
        root.insert("reasoning_effort".into(), Value::String(effort.into()));
    }
}
