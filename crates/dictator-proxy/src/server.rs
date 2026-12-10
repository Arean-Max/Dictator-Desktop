use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use dictator_core::{CustomApiMode, Journal, ReasoningEffort, UsageCounter};
use dictator_models::ModelProvider;
use dictator_vault::SecretVault;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Bytes;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use zeroize::Zeroizing;

use crate::policy::{ProxyDecision, ProxyPolicy, ProxyRequestOptions};

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone)]
pub struct UpstreamTarget {
    pub provider: ModelProvider,
    pub base_url: String,
    pub secret_name: String,
    pub placeholder_token: Zeroizing<String>,
    pub policy: ProxyPolicy,
    pub daily_limit: u32,
    pub custom_api: CustomApiMode,
    pub custom_sends_effort: bool,
    pub reasoning_effort: ReasoningEffort,
    pub prompt_cache_key: Option<String>,
    pub remote_mode: bool,
    pub remote_token: Zeroizing<String>,
}

impl Default for UpstreamTarget {
    fn default() -> Self {
        Self {
            provider: ModelProvider::builtin().into_iter().next().unwrap(),
            base_url: "http://127.0.0.1:11434/v1".into(),
            secret_name: "LOCAL_API_KEY".into(),
            placeholder_token: Zeroizing::new(String::new()),
            policy: ProxyPolicy::default(),
            daily_limit: 500,
            custom_api: CustomApiMode::Auto,
            custom_sends_effort: true,
            reasoning_effort: ReasoningEffort::Auto,
            prompt_cache_key: None,
            remote_mode: false,
            remote_token: Zeroizing::new(String::new()),
        }
    }
}

pub struct ProxyState {
    pub target: RwLock<UpstreamTarget>,
    pub vault: Arc<SecretVault>,
    pub usage: Arc<UsageCounter>,
    pub journal: Arc<Journal>,
    pub http: reqwest::Client,
}

impl ProxyState {
    pub fn new(
        target: UpstreamTarget,
        vault: Arc<SecretVault>,
        usage: Arc<UsageCounter>,
        journal: Arc<Journal>,
    ) -> Result<Self, dictator_core::CoreError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|e| dictator_core::CoreError::Io(e.to_string()))?;
        Ok(Self { target: RwLock::new(target), vault, usage, journal, http })
    }
}

pub async fn start_proxy(
    port: u16,
    state: Arc<ProxyState>,
) -> Result<(SocketAddr, JoinHandle<()>), dictator_core::CoreError> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let io = TokioIo::new(stream);
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let svc = service_fn(move |req| handle_stub(Arc::clone(&st), req));
                let _ = http1::Builder::new().serve_connection(io, svc).await;
            });
        }
    });
    Ok((addr, handle))
}

async fn handle_stub(
    state: Arc<ProxyState>,
    req: Request<hyper::body::Incoming>,
) -> Result<Response<Full<Bytes>>, hyper::Error> {
    Ok(handle_request(state, req).await)
}

fn verify_bearer(req: &Request<hyper::body::Incoming>, expected: &str) -> bool {
    let Some(val) = req.headers().get(hyper::header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(token) = val.strip_prefix("Bearer ") else {
        return false;
    };
    token.as_bytes().ct_eq(expected.as_bytes()).into()
}

fn error_response(status: u16, msg: &str) -> Response<Full<Bytes>> {
    let body = serde_json::json!({ "error": { "message": msg } }).to_string();
    Response::builder()
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .unwrap()
}

fn error_policy_response(status: u16, msg: &str) -> Response<Full<Bytes>> {
    let body = serde_json::json!({ "error": { "message": msg, "type": "harness_policy" } }).to_string();
    Response::builder()
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .unwrap()
}

pub fn is_remote_route_allowed(method: &Method, path: &str, query: Option<&str>) -> bool {
    if query.is_some() {
        return false;
    }
    matches!(
        (method, path),
        (&Method::POST, "/llm/v1/chat/completions" | "/v1/chat/completions")
            | (&Method::GET, "/llm/v1/models" | "/v1/models")
    )
}

async fn handle_request(state: Arc<ProxyState>, req: Request<hyper::body::Incoming>) -> Response<Full<Bytes>> {
    let target = state.target.read().unwrap_or_else(|e| e.into_inner()).clone();
    if target.remote_mode {
        if target.remote_token.is_empty() || !verify_bearer(&req, &target.remote_token) {
            state.journal.log(
                "proxy",
                &format!("refused {} {} from remote agent: missing or invalid proxy token", req.method(), req.uri().path()),
            );
            return error_policy_response(401, "unauthorized");
        }
        let method = req.method();
        let path = req.uri().path();
        let query = req.uri().query();
        if !is_remote_route_allowed(method, path, query) {
            state.journal.log(
                "proxy",
                &format!("blocked {} {} from remote agent: remote mode serves chat/completions and models only", method, path),
            );
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(r#"{"error":"unknown route"}"#)))
                .unwrap();
        }
    } else if !verify_bearer(&req, &target.placeholder_token) {
        return error_response(401, "invalid proxy token");
    }
    if !state.usage.record_or_reject(target.daily_limit) {
        return error_response(429, "daily request quota exceeded");
    }
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    let Ok(collected) = Limited::new(req.into_body(), MAX_BODY_BYTES).collect().await else {
        return error_response(413, "request body too large");
    };
    let raw_bytes = collected.to_bytes();
    let opts = ProxyRequestOptions {
        provider_id: target.provider.id.clone(),
        is_custom: target.provider.is_custom,
        custom_sends_effort: target.custom_sends_effort,
        reasoning_effort: target.reasoning_effort,
    };
    let forward = match target
        .policy
        .enforce_with_options(&path, query.as_deref(), &raw_bytes, &opts)
    {
        ProxyDecision::Forward { path, body, .. } => (path, body),
        ProxyDecision::Reject { status, message } => return error_response(status, &message),
    };
    forward_upstream(&state, &target, method, &forward.0, query.as_deref(), forward.1).await
}

fn wants_responses_api(target: &UpstreamTarget, req_body: &[u8]) -> bool {
    if !(target.provider.id == "openai" || target.provider.is_custom) {
        return false;
    }
    if target.provider.is_custom {
        match target.custom_api {
            CustomApiMode::Chat => return false,
            CustomApiMode::Responses => return true,
            CustomApiMode::Auto => {}
        }
    }
    let model = serde_json::from_slice::<serde_json::Value>(req_body)
        .ok()
        .and_then(|v| v["model"].as_str().map(str::to_ascii_lowercase))
        .unwrap_or_default();
    let short = model.rsplit('/').next().unwrap_or("");
    short.starts_with("gpt-6")
}

async fn forward_upstream(
    state: &ProxyState,
    target: &UpstreamTarget,
    method: Method,
    path: &str,
    query: Option<&str>,
    body: Vec<u8>,
) -> Response<Full<Bytes>> {
    let scrubbed_in = state.vault.redact_bytes(&body);
    let is_anthropic = target.provider.id == "anthropic";
    let use_responses = method == Method::POST && path == "chat/completions" && wants_responses_api(target, &scrubbed_in);
    let (upstream_path, upstream_body) = if is_anthropic && path == "chat/completions" {
        ("messages", translate_openai_to_anthropic(&scrubbed_in))
    } else if use_responses {
        (
            "responses",
            translate_openai_to_responses(&scrubbed_in, target.prompt_cache_key.as_deref()),
        )
    } else {
        (path, scrubbed_in)
    };
    let mut url = format!("{}/{}", target.base_url.trim_end_matches('/'), upstream_path);
    if let Some(q) = query
        && !q.is_empty()
    {
        url.push('?');
        url.push_str(q);
    }
    let real_key = state.vault.get(&target.secret_name).unwrap_or_else(|| Zeroizing::new("local".into()));
    let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes()).unwrap_or(reqwest::Method::POST);
    let mut req = state.http.request(req_method, &url).header("content-type", "application/json");
    for (k, v) in target.provider.auth_headers(&real_key) {
        req = req.header(k, v);
    }
    if !upstream_body.is_empty() {
        req = req.body(upstream_body);
    }
    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("application/json").to_string();
            let bytes = resp.bytes().await.unwrap_or_default();
            let clean = state.vault.redact_bytes(&bytes);
            let out_bytes = if is_anthropic && upstream_path == "messages" && (200..300).contains(&status) {
                translate_anthropic_to_openai(&clean)
            } else if use_responses && (200..300).contains(&status) {
                translate_responses_to_openai(&clean)
            } else {
                clean
            };
            state.journal.log("llm", &format!("{} {} -> {}", method, upstream_path, status));
            Response::builder()
                .status(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY))
                .header("content-type", ctype)
                .body(Full::new(Bytes::from(out_bytes)))
                .unwrap()
        }
        Err(err) => {
            state.journal.log("llm", &format!("{} {} failed: {}", method, upstream_path, err));
            error_response(502, "upstream model provider unavailable")
        }
    }
}

pub fn translate_openai_to_anthropic(raw: &[u8]) -> Vec<u8> {
    let Ok(req) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return raw.to_vec();
    };
    let model = req["model"].as_str().unwrap_or("claude-sonnet-4-5");
    let max_tokens = req["max_tokens"].as_u64().unwrap_or(4096);
    let mut system_parts = Vec::new();
    let mut out_msgs: Vec<serde_json::Value> = Vec::new();
    if let Some(msgs) = req["messages"].as_array() {
        for m in msgs {
            let role = m["role"].as_str().unwrap_or("user");
            match role {
                "system" => {
                    if let Some(t) = m["content"].as_str() {
                        system_parts.push(t.to_string());
                    }
                }
                "assistant" => {
                    let mut blocks = Vec::new();
                    if let Some(t) = m["content"].as_str()
                        && !t.is_empty()
                    {
                        blocks.push(serde_json::json!({ "type": "text", "text": t }));
                    }
                    if let Some(calls) = m["tool_calls"].as_array() {
                        for tc in calls {
                            let id = tc["id"].as_str().unwrap_or("call_0");
                            let name = tc["function"]["name"].as_str().unwrap_or("");
                            let args_str = tc["function"]["arguments"].as_str().unwrap_or("{}");
                            let input: serde_json::Value = serde_json::from_str(args_str).unwrap_or(serde_json::json!({}));
                            blocks.push(serde_json::json!({
                                "type": "tool_use",
                                "id": id,
                                "name": name,
                                "input": input,
                            }));
                        }
                    }
                    if !blocks.is_empty() {
                        out_msgs.push(serde_json::json!({ "role": "assistant", "content": blocks }));
                    }
                }
                "tool" => {
                    let call_id = m["tool_call_id"].as_str().unwrap_or("call_0");
                    let content = m["content"].as_str().unwrap_or("");
                    let block = serde_json::json!({
                        "type": "tool_result",
                        "tool_use_id": call_id,
                        "content": content,
                    });
                    if let Some(last) = out_msgs.last_mut()
                        && last["role"] == "user"
                        && let Some(arr) = last["content"].as_array_mut()
                    {
                        arr.push(block);
                    } else {
                        out_msgs.push(serde_json::json!({ "role": "user", "content": [block] }));
                    }
                }
                _ => {
                    let text = m["content"].as_str().unwrap_or("");
                    out_msgs.push(serde_json::json!({ "role": "user", "content": text }));
                }
            }
        }
    }
    let mut payload = serde_json::json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": out_msgs,
    });
    if !system_parts.is_empty() {
        payload["system"] = serde_json::Value::String(system_parts.join("\n\n"));
    }
    if let Some(tools) = req["tools"].as_array() {
        let converted: Vec<serde_json::Value> = tools
            .iter()
            .filter_map(|t| {
                let f = t.get("function")?;
                Some(serde_json::json!({
                    "name": f["name"],
                    "description": f.get("description").cloned().unwrap_or(serde_json::json!("")),
                    "input_schema": f.get("parameters").cloned().unwrap_or(serde_json::json!({ "type": "object", "properties": {} })),
                }))
            })
            .collect();
        if !converted.is_empty() {
            payload["tools"] = serde_json::Value::Array(converted);
        }
    }
    serde_json::to_vec(&payload).unwrap_or_else(|_| raw.to_vec())
}

pub fn translate_anthropic_to_openai(raw: &[u8]) -> Vec<u8> {
    let Ok(resp) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return raw.to_vec();
    };
    let mut text_parts = Vec::new();
    let mut tool_calls = Vec::new();
    if let Some(blocks) = resp["content"].as_array() {
        for block in blocks {
            match block["type"].as_str() {
                Some("text") => {
                    if let Some(t) = block["text"].as_str() {
                        text_parts.push(t.to_string());
                    }
                }
                Some("tool_use") => {
                    let id = block["id"].as_str().unwrap_or("call_0");
                    let name = block["name"].as_str().unwrap_or("");
                    let args = serde_json::to_string(&block["input"]).unwrap_or_else(|_| "{}".into());
                    tool_calls.push(serde_json::json!({
                        "id": id,
                        "type": "function",
                        "function": { "name": name, "arguments": args }
                    }));
                }
                _ => {}
            }
        }
    }
    let mut msg = serde_json::json!({
        "role": "assistant",
        "content": if text_parts.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(text_parts.join("\n")) }
    });
    if !tool_calls.is_empty() {
        msg["tool_calls"] = serde_json::Value::Array(tool_calls);
    }
    let openai = serde_json::json!({
        "id": resp.get("id").cloned().unwrap_or(serde_json::json!("msg")),
        "object": "chat.completion",
        "model": resp.get("model").cloned().unwrap_or(serde_json::json!("claude")),
        "choices": [{
            "index": 0,
            "message": msg,
            "finish_reason": if resp["stop_reason"] == "tool_use" { "tool_calls" } else { "stop" }
        }]
    });
    serde_json::to_vec(&openai).unwrap_or_else(|_| raw.to_vec())
}

pub fn translate_openai_to_responses(raw: &[u8], prompt_cache_key: Option<&str>) -> Vec<u8> {
    let Ok(req) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return raw.to_vec();
    };
    let model = req["model"].as_str().unwrap_or("gpt-5");
    let mut instructions = Vec::new();
    let mut input_items = Vec::new();
    if let Some(msgs) = req["messages"].as_array() {
        for m in msgs {
            let role = m["role"].as_str().unwrap_or("user");
            match role {
                "system" => {
                    if let Some(t) = m["content"].as_str()
                        && !t.trim().is_empty()
                    {
                        instructions.push(t.to_string());
                    }
                }
                "assistant" => {
                    if let Some(t) = m["content"].as_str()
                        && !t.is_empty()
                    {
                        input_items.push(serde_json::json!({
                            "type": "message",
                            "role": "assistant",
                            "content": t
                        }));
                    }
                    if let Some(calls) = m["tool_calls"].as_array() {
                        for tc in calls {
                            input_items.push(serde_json::json!({
                                "type": "function_call",
                                "call_id": tc["id"].as_str().unwrap_or("call_0"),
                                "name": tc["function"]["name"].as_str().unwrap_or(""),
                                "arguments": tc["function"]["arguments"].as_str().unwrap_or("{}"),
                            }));
                        }
                    }
                }
                "tool" => {
                    input_items.push(serde_json::json!({
                        "type": "function_call_output",
                        "call_id": m["tool_call_id"].as_str().unwrap_or("call_0"),
                        "output": m["content"].as_str().unwrap_or(""),
                    }));
                }
                _ => {
                    input_items.push(serde_json::json!({
                        "type": "message",
                        "role": "user",
                        "content": m["content"].as_str().unwrap_or(""),
                    }));
                }
            }
        }
    }
    let mut payload = serde_json::json!({
        "model": model,
        "input": input_items,
    });
    if !instructions.is_empty() {
        payload["instructions"] = serde_json::Value::String(instructions.join("\n\n"));
    }
    if let Some(max_tok) = req
        .get("max_completion_tokens")
        .or_else(|| req.get("max_tokens"))
        .and_then(|v| v.as_u64())
    {
        payload["max_output_tokens"] = serde_json::Value::from(max_tok);
    }
    if let Some(effort) = req["reasoning_effort"].as_str() {
        payload["reasoning"] = serde_json::json!({ "effort": effort });
    }
    if let Some(cache_key) = prompt_cache_key.filter(|s| !s.is_empty()) {
        payload["prompt_cache_key"] = serde_json::Value::String(cache_key.to_string());
    }
    if let Some(tools) = req["tools"].as_array() {
        let converted: Vec<serde_json::Value> = tools
            .iter()
            .filter_map(|t| {
                let f = t.get("function")?;
                let mut params = f
                    .get("parameters")
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!({ "type": "object", "properties": {}, "additionalProperties": true }));
                if let Some(obj) = params.as_object_mut()
                    && !obj.contains_key("additionalProperties")
                {
                    obj.insert("additionalProperties".into(), serde_json::Value::Bool(true));
                }
                Some(serde_json::json!({
                    "type": "function",
                    "name": f["name"],
                    "description": f.get("description").cloned().unwrap_or(serde_json::json!("")),
                    "parameters": params,
                    "strict": f.get("strict").and_then(|v| v.as_bool()).unwrap_or(false),
                }))
            })
            .collect();
        if !converted.is_empty() {
            payload["tools"] = serde_json::Value::Array(converted);
        }
    }
    serde_json::to_vec(&payload).unwrap_or_else(|_| raw.to_vec())
}

pub fn translate_responses_to_openai(raw: &[u8]) -> Vec<u8> {
    let Ok(resp) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return raw.to_vec();
    };
    let mut text_parts = Vec::new();
    let mut tool_calls = Vec::new();
    if let Some(outputs) = resp["output"].as_array() {
        for item in outputs {
            match item["type"].as_str() {
                Some("message") => {
                    if let Some(contents) = item["content"].as_array() {
                        for block in contents {
                            if let Some(t) = block["text"].as_str() {
                                text_parts.push(t.to_string());
                            }
                        }
                    }
                }
                Some("function_call") => {
                    let id = item["call_id"]
                        .as_str()
                        .or_else(|| item["id"].as_str())
                        .unwrap_or("call_0");
                    let name = item["name"].as_str().unwrap_or("");
                    let args = item["arguments"].as_str().unwrap_or("{}");
                    tool_calls.push(serde_json::json!({
                        "id": id,
                        "type": "function",
                        "function": { "name": name, "arguments": args }
                    }));
                }
                _ => {}
            }
        }
    }
    if text_parts.is_empty()
        && let Some(t) = resp["output_text"].as_str()
        && !t.is_empty()
    {
        text_parts.push(t.to_string());
    }
    let mut msg = serde_json::json!({
        "role": "assistant",
        "content": if text_parts.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(text_parts.join("\n")) }
    });
    if !tool_calls.is_empty() {
        msg["tool_calls"] = serde_json::Value::Array(tool_calls);
    }
    let finish = if msg.get("tool_calls").is_some() { "tool_calls" } else { "stop" };
    let openai = serde_json::json!({
        "id": resp.get("id").cloned().unwrap_or(serde_json::json!("resp")),
        "object": "chat.completion",
        "model": resp.get("model").cloned().unwrap_or(serde_json::json!("responses")),
        "choices": [{
            "index": 0,
            "message": msg,
            "finish_reason": finish,
        }]
    });
    serde_json::to_vec(&openai).unwrap_or_else(|_| raw.to_vec())
}
