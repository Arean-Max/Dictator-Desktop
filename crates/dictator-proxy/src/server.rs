use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use dictator_core::{Journal, UsageCounter};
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

use crate::policy::{ProxyDecision, ProxyPolicy};

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone)]
pub struct UpstreamTarget {
    pub provider: ModelProvider,
    pub base_url: String,
    pub secret_name: String,
    pub placeholder_token: Zeroizing<String>,
    pub policy: ProxyPolicy,
    pub daily_limit: u32,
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

async fn handle_request(state: Arc<ProxyState>, req: Request<hyper::body::Incoming>) -> Response<Full<Bytes>> {
    let target = state.target.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !verify_bearer(&req, &target.placeholder_token) {
        return error_response(401, "invalid proxy token");
    }
    if !state.usage.record_or_reject(target.daily_limit) {
        return error_response(429, "daily request quota exceeded");
    }
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let Ok(collected) = Limited::new(req.into_body(), MAX_BODY_BYTES).collect().await else {
        return error_response(413, "request body too large");
    };
    let raw_bytes = collected.to_bytes();
    let forward = match target.policy.enforce(&path, &raw_bytes) {
        ProxyDecision::Forward { path, body, .. } => (path, body),
        ProxyDecision::Reject { status, message } => return error_response(status, &message),
    };
    forward_upstream(&state, &target, method, &forward.0, forward.1).await
}

async fn forward_upstream(
    state: &ProxyState,
    target: &UpstreamTarget,
    method: Method,
    path: &str,
    body: Vec<u8>,
) -> Response<Full<Bytes>> {
    let scrubbed_in = state.vault.redact_bytes(&body);
    let url = format!("{}/{}", target.base_url.trim_end_matches('/'), path);
    let real_key = state.vault.get(&target.secret_name).unwrap_or_else(|| Zeroizing::new("local".into()));
    let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes()).unwrap_or(reqwest::Method::POST);
    let mut req = state.http.request(req_method, &url).header("content-type", "application/json");
    for (k, v) in target.provider.auth_headers(&real_key) {
        req = req.header(k, v);
    }
    if !scrubbed_in.is_empty() {
        req = req.body(scrubbed_in);
    }
    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("application/json").to_string();
            let bytes = resp.bytes().await.unwrap_or_default();
            let clean = state.vault.redact_bytes(&bytes);
            state.journal.log("llm", &format!("{} {} -> {}", method, path, status));
            Response::builder()
                .status(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY))
                .header("content-type", ctype)
                .body(Full::new(Bytes::from(clean)))
                .unwrap()
        }
        Err(err) => {
            state.journal.log("llm", &format!("{} {} failed: {}", method, path, err));
            error_response(502, "upstream model provider unavailable")
        }
    }
}
