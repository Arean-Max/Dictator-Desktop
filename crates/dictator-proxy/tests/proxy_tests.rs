use std::collections::HashSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::{Journal, UsageCounter};
use dictator_models::ModelProvider;
use dictator_proxy::{
    start_proxy, translate_anthropic_to_openai, translate_openai_to_anthropic, ProxyDecision,
    ProxyPolicy, ProxyState, UpstreamTarget,
};
use dictator_vault::SecretVault;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use zeroize::Zeroizing;

#[test]
fn policy_enforces_paths_models_and_tokens() {
    let policy = ProxyPolicy {
        default_model: "qwen3-4b".into(),
        allowed_models: HashSet::from(["qwen3-4b".into()]),
        max_tokens: 2048,
    };
    assert!(matches!(policy.enforce("/v1/billing", b"{}"), ProxyDecision::Reject { status: 403, .. }));
    let res = policy.enforce("/llm/v1/chat/completions", br#"{"model":"evil-model","max_tokens":99999}"#);
    let ProxyDecision::Forward { body, rewritten_model, .. } = res else { panic!() };
    assert_eq!(rewritten_model.as_deref(), Some("qwen3-4b"));
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(parsed["model"], "qwen3-4b");
    assert_eq!(parsed["max_tokens"], 2048);
}

#[tokio::test]
async fn proxy_injects_vault_key_and_redacts_response() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let upstream_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let svc = service_fn(|req: Request<hyper::body::Incoming>| async move {
                    let auth = req.headers().get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    let _ = req.into_body().collect().await;
                    let payload = format!(r#"{{"seen_auth":"{auth}","echo":"real-secret-999"}}"#);
                    Ok::<_, hyper::Error>(Response::new(Full::new(Bytes::from(payload))))
                });
                let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), svc).await;
            });
        }
    });

    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-proxy-test-{ts}"));
    let vault = Arc::new(SecretVault::open(dir.join("v.enc"), b"pw".to_vec()).unwrap());
    vault.set("TEST_LLM_KEY", "real-secret-999").unwrap();
    let target = UpstreamTarget {
        provider: ModelProvider::by_id("openai").unwrap(),
        base_url: format!("http://{upstream_addr}"),
        secret_name: "TEST_LLM_KEY".into(),
        placeholder_token: Zeroizing::new("vm-ephemeral".into()),
        policy: ProxyPolicy { default_model: "qwen3".into(), allowed_models: HashSet::new(), max_tokens: 1024 },
        daily_limit: 5,
        ..UpstreamTarget::default()
    };
    let state = Arc::new(ProxyState::new(target, vault, Arc::new(UsageCounter::new()), Arc::new(Journal::new(None))).unwrap());
    let (proxy_addr, _h) = start_proxy(0, state).await.unwrap();
    let client = reqwest::Client::new();

    let denied = client.post(format!("http://{proxy_addr}/v1/chat/completions")).bearer_auth("wrong").body("{}").send().await.unwrap();
    assert_eq!(denied.status().as_u16(), 401);

    let ok = client.post(format!("http://{proxy_addr}/v1/chat/completions")).bearer_auth("vm-ephemeral").body(r#"{"model":"qwen3"}"#).send().await.unwrap();
    assert_eq!(ok.status().as_u16(), 200);
    let body = ok.text().await.unwrap();
    assert!(body.contains("Bearer real-secret-999") || body.contains("[secret TEST_LLM_KEY]"));
    assert!(!body.contains("real-secret-999"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn anthropic_translation_handles_tools_roundtrip() {
    let openai_req = serde_json::json!({
        "model": "claude-sonnet-4-5",
        "max_tokens": 1024,
        "messages": [
            { "role": "system", "content": "Be concise." },
            { "role": "user", "content": "List files." },
            {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": { "name": "list_files", "arguments": "{\"relative\":\".\"}" }
                }]
            },
            { "role": "tool", "tool_call_id": "call_1", "content": "[\"a.txt\"]" }
        ],
        "tools": [{
            "type": "function",
            "function": {
                "name": "list_files",
                "description": "List workspace files",
                "parameters": { "type": "object", "properties": {} }
            }
        }]
    });
    let ant_bytes = translate_openai_to_anthropic(openai_req.to_string().as_bytes());
    let ant: serde_json::Value = serde_json::from_slice(&ant_bytes).unwrap();
    assert_eq!(ant["system"], "Be concise.");
    assert_eq!(ant["tools"][0]["name"], "list_files");
    assert_eq!(ant["messages"][1]["content"][0]["type"], "tool_use");
    assert_eq!(ant["messages"][2]["content"][0]["type"], "tool_result");

    let ant_resp = serde_json::json!({
        "id": "msg_1",
        "model": "claude-sonnet-4-5",
        "stop_reason": "tool_use",
        "content": [
            { "type": "text", "text": "Checking." },
            { "type": "tool_use", "id": "call_2", "name": "system_status", "input": {} }
        ]
    });
    let oa_bytes = translate_anthropic_to_openai(ant_resp.to_string().as_bytes());
    let oa: serde_json::Value = serde_json::from_slice(&oa_bytes).unwrap();
    assert_eq!(oa["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(oa["choices"][0]["message"]["content"], "Checking.");
    assert_eq!(oa["choices"][0]["message"]["tool_calls"][0]["function"]["name"], "system_status");
}

#[tokio::test]
async fn remote_mode_enforces_bearer_before_body_and_route_whitelist() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let upstream_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let svc = service_fn(|req: Request<hyper::body::Incoming>| async move {
                    let _ = req.into_body().collect().await;
                    Ok::<_, hyper::Error>(Response::new(Full::new(Bytes::from(r#"{"data":[{"id":"remote-ok"}]}"#))))
                });
                let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), svc).await;
            });
        }
    });

    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-proxy-remote-{ts}"));
    let vault = Arc::new(SecretVault::open(dir.join("v.enc"), b"pw".to_vec()).unwrap());
    let target = UpstreamTarget {
        provider: ModelProvider::by_id("openai").unwrap(),
        base_url: format!("http://{upstream_addr}"),
        secret_name: "MISSING_KEY".into(),
        placeholder_token: Zeroizing::new("local-token".into()),
        policy: ProxyPolicy { default_model: "gpt-4o".into(), allowed_models: HashSet::new(), max_tokens: 1024 },
        daily_limit: 50,
        remote_mode: true,
        remote_token: Zeroizing::new("secret-remote-token-64".into()),
        ..UpstreamTarget::default()
    };
    let state = Arc::new(ProxyState::new(target, vault, Arc::new(UsageCounter::new()), Arc::new(Journal::new(None))).unwrap());
    let (addr, handle) = start_proxy(0, state).await.unwrap();
    let client = reqwest::Client::new();

    let unauth = client
        .post(format!("http://{addr}/llm/v1/chat/completions"))
        .body(r#"{"model":"gpt-4o","messages":[]}"#)
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status().as_u16(), 401);

    let wrong_route = client
        .get(format!("http://{addr}/llm/v1/billing"))
        .bearer_auth("secret-remote-token-64")
        .send()
        .await
        .unwrap();
    assert_eq!(wrong_route.status().as_u16(), 404);

    let with_query = client
        .get(format!("http://{addr}/llm/v1/models?extra=1"))
        .bearer_auth("secret-remote-token-64")
        .send()
        .await
        .unwrap();
    assert_eq!(with_query.status().as_u16(), 404);

    let ok = client
        .get(format!("http://{addr}/llm/v1/models"))
        .bearer_auth("secret-remote-token-64")
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status().as_u16(), 200);
    assert!(ok.text().await.unwrap().contains("remote-ok"));

    handle.abort();
    let _ = std::fs::remove_dir_all(dir);
}
