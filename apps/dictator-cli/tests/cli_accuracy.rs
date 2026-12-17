use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

#[test]
fn cli_doctor_models_and_mcp_stdio_accuracy() {
    let bin = env!("CARGO_BIN_EXE_dictator");

    let doc_out = Command::new(bin).arg("doctor").output().unwrap();
    assert!(doc_out.status.success());
    let doc: Value = serde_json::from_slice(&doc_out.stdout).unwrap();
    assert_eq!(doc["telemetry"], false);
    assert!(doc["host_ram_mb"].as_u64().unwrap() > 0);
    assert!(doc["avail_ram_mb"].as_u64().unwrap() > 0);
    assert!(doc["sandbox"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(doc["models_dir"].as_str().is_some_and(|s| !s.is_empty()));

    let mod_out = Command::new(bin).arg("models").output().unwrap();
    assert!(mod_out.status.success());
    let mod_txt = String::from_utf8_lossy(&mod_out.stdout);
    assert!(mod_txt.contains("active:"));
    assert!(mod_txt.contains("provider aimlapi"));
    assert!(mod_txt.contains("preset"));
    assert!(mod_txt.contains("qwen"));

    let mut child = Command::new(bin)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"dictator_doctor"}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"disable_lockdown"}}}}"#
        )
        .unwrap();
    }
    let mcp_out = child.wait_with_output().unwrap();
    assert!(mcp_out.status.success());
    let lines: Vec<Value> = String::from_utf8_lossy(&mcp_out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0]["result"]["content"][0]["text"].as_str().unwrap().contains("telemetry"));
    assert!(lines[1].get("error").is_some());

    let cred_out = Command::new(bin)
        .args(["remote-credentials", "--script"])
        .output()
        .unwrap();
    assert!(cred_out.status.success());
    let cred_txt = String::from_utf8_lossy(&cred_out.stdout);
    assert!(cred_txt.contains("hermes profile create dictator"));
    assert!(cred_txt.contains("DICTATOR_PROXY_TOKEN"));
}
