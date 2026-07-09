use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use dictator_core::{Journal, UsageCounter};
use dictator_models::ModelProvider;
use dictator_vault::SecretVault;
use hyper::body::Bytes;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use zeroize::Zeroizing;

use crate::policy::ProxyPolicy;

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
    _state: Arc<ProxyState>,
    _req: hyper::Request<hyper::body::Incoming>,
) -> Result<hyper::Response<http_body_util::Full<Bytes>>, hyper::Error> {
    Ok(hyper::Response::new(http_body_util::Full::new(Bytes::new())))
}
