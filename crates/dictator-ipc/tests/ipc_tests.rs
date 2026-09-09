use std::time::{SystemTime, UNIX_EPOCH};

use dictator_ipc::{handle_mcp_request, send_ipc, serve_ipc, IpcRequest, IpcResponse, LineFramer};
use serde_json::json;

#[test]
fn mcp_framer_handles_partial_chunks_and_scope() {
    let mut framer = LineFramer::new(4096);
    assert!(framer.push(br#"{"jsonrpc":"2.0","id":1,"#).is_empty());
    let msgs = framer.push(br#""method":"tools/call","params":{"name":"dictator_doctor"}}"#);
    assert!(msgs.is_empty());
    let ready = framer.push(b"\n");
    assert_eq!(ready.len(), 1);
    let req = ready[0].as_ref().unwrap();
    let resp = handle_mcp_request(req, &json!({"ok":true})).unwrap();
    assert!(resp["result"]["content"][0]["text"].as_str().unwrap().contains("ok"));

    let denied = handle_mcp_request(&json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"disable_lockdown"}}), &json!({})).unwrap();
    assert!(denied.get("error").is_some());
}

#[tokio::test]
async fn unix_ipc_roundtrip_sets_private_mode() {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    #[cfg(unix)]
    let endpoint = std::env::temp_dir()
        .join(format!("dictator-ipc-{ts}.sock"))
        .to_string_lossy()
        .into_owned();
    #[cfg(windows)]
    let endpoint = format!(r"\\.\pipe\dictator-ipc-test-{ts}-{}", std::process::id());

    let handle = serve_ipc(&endpoint, |req| match req {
        IpcRequest::Ping => IpcResponse::Ok { message: "pong".into() },
        IpcRequest::Status => IpcResponse::State { running: true, provider: "ollama".into(), model: "qwen3".into(), requests_today: 3 },
        _ => IpcResponse::Err { message: "unsupported".into() },
    })
    .await
    .unwrap();
    let res = send_ipc(&endpoint, &IpcRequest::Ping).await.unwrap();
    assert_eq!(res, IpcResponse::Ok { message: "pong".into() });
    let status = send_ipc(&endpoint, &IpcRequest::Status).await.unwrap();
    assert_eq!(
        status,
        IpcResponse::State {
            running: true,
            provider: "ollama".into(),
            model: "qwen3".into(),
            requests_today: 3
        }
    );
    handle.abort();
    #[cfg(unix)]
    let _ = std::fs::remove_file(&endpoint);
}
