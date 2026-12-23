use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::PhoneCallProviderId;
use dictator_models::{
    curated_presets, estimate_ram_mb, get_phone_call_state_with_base, online_mcp_apps,
    probe_provider_models, scan_local_models, start_phone_call_with_base,
    stop_phone_call_with_base, validate_phone_key_with_base, validate_repo_id, BlandProvider,
    HealthStatus, ModelProvider, PhoneCallRequest, PhoneCallsLedger, ProbeHealthTracker,
    SpekoProvider,
};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[test]
fn providers_presets_and_scanner() {
    assert!(ModelProvider::by_id("ollama").unwrap().is_local);
    assert!(!ModelProvider::by_id("openrouter").unwrap().is_local);
    assert_eq!(
        ModelProvider::normalize_custom_url("http://127.0.0.1:11434/v1/chat/completions/").as_deref(),
        Some("http://127.0.0.1:11434/v1")
    );
    assert!(validate_repo_id("Qwen/Qwen3-4B-GGUF").is_ok());
    assert!(validate_repo_id("../etc/passwd").is_err());
    assert!(!curated_presets().is_empty());
    assert!(estimate_ram_mb(2_000 * 1024 * 1024) >= 2700);

    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-models-test-{ts}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("qwen3-4b.gguf"), vec![0u8; 64]).unwrap();
    std::fs::write(dir.join("ggml-tiny.bin"), vec![0u8; 32]).unwrap();
    let found = scan_local_models(&dir).unwrap();
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|m| m.is_speech));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn speko_and_bland_phone_providers_and_online_apps() {
    let apps = online_mcp_apps();
    assert!(apps.iter().any(|a| a.id == "speko" && a.url == "https://dictator.speko.ai/mcp"));

    assert_eq!(SpekoProvider::normalize_language(Some("ru_ru")), "ru-RU");
    assert_eq!(SpekoProvider::normalize_language(None), "en");

    let req = PhoneCallRequest {
        to: "+15551230000".into(),
        task: "Confirm reservation for 19:00".into(),
        first_sentence: "Hello, this is an automated assistant.".into(),
        language: Some("en_us".into()),
        voice: Some("natural".into()),
        max_minutes: 3,
        from: Some("+15559998888".into()),
    };
    let s_body = SpekoProvider::build_start_body(&req);
    assert_eq!(s_body["maxDurationSeconds"], 240);
    assert_eq!(s_body["intent"]["language"], "en-US");
    assert_eq!(s_body["metadata"]["source"], "dictator");
    let b_body = BlandProvider::build_start_body(&req);
    assert_eq!(b_body["wait_for_greeting"], true);
    assert_eq!(b_body["record"], false);

    let pending_report = json!({
        "id": "call-1",
        "status": "ended",
        "ended_at": "2026-12-10T10:00:00Z",
        "duration_seconds": 90,
        "transcript": { "entries": [{ "source": "agent", "text": "Hi" }, { "source": "user", "text": "Confirmed" }] }
    });
    let st_waiting = SpekoProvider::parse_state(&pending_report, "call-1", Some(10.0));
    assert!(!st_waiting.completed);
    assert_eq!(st_waiting.status, "in-progress");

    let settled = json!({
        "id": "call-1",
        "status": "ended",
        "ended_at": "2026-12-10T10:00:00Z",
        "duration_seconds": 90,
        "report": { "summary": "Booked", "cost_micro_usd": 250000, "voicemail": { "detected": true } }
    });
    let st_done = SpekoProvider::parse_state(&settled, "call-1", Some(5.0));
    assert!(st_done.completed);
    assert_eq!(st_done.status, "completed");
    assert_eq!(st_done.answered_by.as_deref(), Some("voicemail"));
    assert_eq!(st_done.price, Some(0.25));
    assert_eq!(
        SpekoProvider::parse_status("ended", Some("sip_busy"), Some(&json!({ "sip_code": 486 }))),
        "busy"
    );

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let raw = String::from_utf8_lossy(&buf[..n]);
                let first = raw.lines().next().unwrap_or("");
                let (code, body) = if first.starts_with("GET /credits/balance") {
                    if raw.to_ascii_lowercase().contains("authorization: bearer good-speko") {
                        ("200 OK", r#"{"balanceUsd":12.5}"#)
                    } else {
                        ("401 Unauthorized", r#"{"error":"bad key"}"#)
                    }
                } else if first.starts_with("POST /sessions/phone") {
                    ("200 OK", r#"{"sessionId":"sp-101"}"#)
                } else if first.starts_with("GET /calls/sp-101") {
                    ("200 OK", r#"{"id":"sp-101","status":"ended","report":{"summary":"Done","cost_micro_usd":100000}}"#)
                } else if first.starts_with("POST /calls/sp-101/end") {
                    ("200 OK", r#"{}"#)
                } else if first.starts_with("POST /calls") {
                    ("200 OK", r#"{"call_id":"bl-202"}"#)
                } else if first.starts_with("POST /calls/bl-202/stop") {
                    ("200 OK", r#"{}"#)
                } else {
                    ("404 Not Found", r#"{"error":"nope"}"#)
                };
                let resp = format!(
                    "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });
    let base = format!("http://{addr}");

    let bal = validate_phone_key_with_base(PhoneCallProviderId::Speko, &base, "good-speko").await.unwrap();
    assert!(bal.contains("12.50"));
    assert!(validate_phone_key_with_base(PhoneCallProviderId::Speko, &base, "bad-key").await.is_err());

    let sp_id = start_phone_call_with_base(PhoneCallProviderId::Speko, &base, "good-speko", &req, "k1").await.unwrap();
    assert_eq!(sp_id, "sp-101");
    let bl_id = start_phone_call_with_base(PhoneCallProviderId::Bland, &base, "bland-key", &req, "k2").await.unwrap();
    assert_eq!(bl_id, "bl-202");

    let mut ledger = PhoneCallsLedger::default();
    ledger.record_placed(&sp_id, PhoneCallProviderId::Speko);
    ledger.record_placed(&bl_id, PhoneCallProviderId::Bland);
    assert_eq!(ledger.placed_with(&sp_id, PhoneCallProviderId::Bland), PhoneCallProviderId::Speko);

    let sp_state = get_phone_call_state_with_base(PhoneCallProviderId::Speko, &base, "good-speko", &sp_id).await.unwrap();
    assert_eq!(sp_state.summary.as_deref(), Some("Done"));
    stop_phone_call_with_base(PhoneCallProviderId::Speko, &base, "good-speko", &sp_id).await.unwrap();
    stop_phone_call_with_base(PhoneCallProviderId::Bland, &base, "bland-key", &bl_id).await.unwrap();
}

#[tokio::test]
async fn aimlapi_chat_filter_one_token_probe_and_mcp_app() {
    let aiml = ModelProvider::by_id("aimlapi").expect("aimlapi provider registered");
    assert!(!aiml.is_local);
    assert!(aiml.public_model_list);
    assert_eq!(aiml.chat_model_type, Some("openai/chat-completions"));
    assert!(online_mcp_apps().iter().any(|a| a.id == "aimlapi" && a.command_hint == "https://mcp.aimlapi.com/mcp"));

    let raw = json!({
        "data": [
            { "id": "anthropic/claude-sonnet-5.5", "type": "openai/chat-completions", "context_length": 200000 },
            { "id": "flux/dev", "type": "image" },
            { "id": "text-embedding-3-large", "type": "embedding" }
        ]
    });
    let filtered = aiml.filter_chat_models(&raw);
    assert_eq!(filtered, vec!["anthropic/claude-sonnet-5.5"]);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { break };
            tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let (code, body) = if first.starts_with("GET /models") {
                    (
                        "200 OK",
                        r#"{"data":[{"id":"anthropic/claude-sonnet-5.5","type":"openai/chat-completions","context_length":128000},{"id":"whisper-1","type":"audio"}]}"#,
                    )
                } else if first.starts_with("POST /chat/completions") {
                    if req.to_ascii_lowercase().contains("authorization: bearer aiml-valid") {
                        ("200 OK", r#"{"id":"chatcmpl-1","choices":[{"message":{"content":"ok"}}]}"#)
                    } else {
                        ("401 Unauthorized", r#"{"error":{"message":"invalid key"}}"#)
                    }
                } else {
                    ("404 Not Found", r#"{}"#)
                };
                let resp = format!(
                    "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });
    let base = format!("http://{addr}");

    let bad = probe_provider_models(&aiml, &base, "aiml-bad").await.unwrap();
    assert_eq!(bad.status, HealthStatus::Rejected(401));

    let good = probe_provider_models(&aiml, &base, "aiml-valid").await.unwrap();
    assert_eq!(good.status, HealthStatus::Ok);
    assert_eq!(good.models, vec!["anthropic/claude-sonnet-5.5"]);
    assert_eq!(good.detected_context_window, Some(128000));

    let mut tracker = ProbeHealthTracker::default();
    let (s1, m1) = tracker.record("lm|http://127.0.0.1:1234", HealthStatus::Ok, vec!["qwen".into()]);
    assert_eq!(s1, HealthStatus::Ok);
    assert_eq!(m1, vec!["qwen"]);
    let (s2, m2) = tracker.record("lm|http://127.0.0.1:1234", HealthStatus::Timeout, Vec::new());
    assert_eq!(s2, HealthStatus::Ok);
    assert_eq!(m2, vec!["qwen"]);
    let (s3, m3) = tracker.record("lm|http://127.0.0.1:1234", HealthStatus::Timeout, Vec::new());
    assert_eq!(s3, HealthStatus::NotRunning);
    assert!(m3.is_empty());
}
