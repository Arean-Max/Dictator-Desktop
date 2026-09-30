use std::path::PathBuf;
use std::process::Command as StdCommand;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dictator_dictation::transcribe_local_whisper_with_bin;
use dictator_guard::sanitize::resolve_under;
use dictator_guard::ssrf::validate_public_url;
use dictator_sandbox::{
    host_system_metrics, list_workspace_dir, run_sandboxed, MemoryKind, MemoryStore, SandboxBackend,
    SandboxSpec,
};
use zeroize::Zeroizing;

use crate::engines::invoke_mcp_tool;
use crate::state::CustomMcpServer;

const MAX_READ_BYTES: usize = 32 * 1024;
const MAX_SEND_FILE_BYTES: usize = 16 * 1024 * 1024;
const MAX_TOOL_ROUNDS: usize = 6;

#[derive(Clone)]
pub struct AgentEnv {
    pub workspace: PathBuf,
    pub db_path: PathBuf,
    pub backend: SandboxBackend,
    pub internet_access: bool,
    pub sandbox_memory_mb: u32,
    pub auto_approve: bool,
    pub lockdown: bool,
    pub mcp_servers: Vec<CustomMcpServer>,
    pub proxy_port: u16,
    pub proxy_token: Zeroizing<String>,
    pub provider: String,
    pub model: String,
    pub max_tokens: u32,
    pub custom_instructions: String,
}

#[derive(Clone)]
pub struct PausedAgentTurn {
    pub env: AgentEnv,
    pub messages: Vec<serde_json::Value>,
    pub pending_calls: Vec<PendingToolCall>,
    pub attachments: Vec<(String, Vec<u8>, Option<String>)>,
    pub round: usize,
}

#[derive(Clone)]
pub struct PendingToolCall {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

pub enum AgentTurnOutcome {
    Completed {
        reply: String,
        attachments: Vec<(String, Vec<u8>, Option<String>)>,
    },
    NeedsConfirmation {
        summary: String,
        paused: PausedAgentTurn,
    },
}

pub fn build_system_prompt(env: &AgentEnv, memories: &[String]) -> String {
    let os_name = if cfg!(windows) { "Windows" } else { "Linux" };
    let mcp_list: Vec<String> = env
        .mcp_servers
        .iter()
        .filter(|m| m.enabled)
        .map(|m| m.name.clone())
        .collect();
    let mem_block = if memories.is_empty() {
        "none".to_string()
    } else {
        memories.join("\n- ")
    };
    let rules_block = if env.custom_instructions.trim().is_empty() {
        String::new()
    } else {
        format!("\nCustom instructions:\n{}", env.custom_instructions.trim())
    };
    format!(
        "You are Dictator, a private local-first desktop assistant on {os_name}.\n\
        Workspace: {} (sandbox {:?}, network {}).\n\
        Active MCP servers: {}.\n\
        Recalled memories:\n- {mem_block}{rules_block}\n\
        Use tools carefully when actions are requested, keep replies concise, and never fabricate outputs.",
        env.workspace.display(),
        env.backend,
        if env.internet_access { "enabled" } else { "isolated" },
        if mcp_list.is_empty() { "none".into() } else { mcp_list.join(", ") },
    )
}

pub fn agent_tool_definitions() -> Vec<serde_json::Value> {
    vec![
        tool_def(
            "run_command",
            "Execute a shell command inside the agent sandbox workspace.",
            serde_json::json!({
                "type": "object",
                "properties": { "command": { "type": "string" } },
                "required": ["command"]
            }),
        ),
        tool_def(
            "list_files",
            "List files inside the sandbox workspace directory.",
            serde_json::json!({
                "type": "object",
                "properties": { "relative": { "type": "string" } }
            }),
        ),
        tool_def(
            "read_file",
            "Read a UTF-8 text file inside the sandbox workspace.",
            serde_json::json!({
                "type": "object",
                "properties": { "relative": { "type": "string" } },
                "required": ["relative"]
            }),
        ),
        tool_def(
            "write_file",
            "Write UTF-8 text content to a file inside the sandbox workspace.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "relative": { "type": "string" },
                    "content": { "type": "string" }
                },
                "required": ["relative", "content"]
            }),
        ),
        tool_def(
            "edit_file",
            "Replace exact target text inside a UTF-8 file in the sandbox workspace.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "relative": { "type": "string" },
                    "target": { "type": "string" },
                    "replacement": { "type": "string" }
                },
                "required": ["relative", "target", "replacement"]
            }),
        ),
        tool_def(
            "search_files",
            "Search for matching lines across text files inside the sandbox workspace.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "relative": { "type": "string" }
                },
                "required": ["query"]
            }),
        ),
        tool_def(
            "remember",
            "Save a durable short fact about the user into local SQLite memory.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "kind": { "type": "string", "enum": ["profile", "preference", "person", "project", "routine", "fact"] }
                },
                "required": ["text"]
            }),
        ),
        tool_def(
            "recall",
            "Search saved facts from local SQLite memory.",
            serde_json::json!({
                "type": "object",
                "properties": { "query": { "type": "string" } }
            }),
        ),
        tool_def(
            "system_status",
            "Read live CPU, RAM, disk usage, sandbox driver, and active model info.",
            serde_json::json!({ "type": "object", "properties": {} }),
        ),
        tool_def(
            "call_mcp_tool",
            "Call a tool on an enabled stdio MCP plugin server.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "server": { "type": "string" },
                    "tool": { "type": "string" },
                    "arguments": { "type": "object" }
                },
                "required": ["server", "tool"]
            }),
        ),
        tool_def(
            "send_file",
            "Attach a workspace file to send back in chat.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "relative": { "type": "string" },
                    "caption": { "type": "string" }
                },
                "required": ["relative"]
            }),
        ),
        tool_def(
            "web_search",
            "Search the web when sandbox internet access is enabled.",
            serde_json::json!({
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"]
            }),
        ),
        tool_def(
            "fetch_url",
            "Fetch readable text from a public HTTP/HTTPS URL when internet access is enabled.",
            serde_json::json!({
                "type": "object",
                "properties": { "url": { "type": "string" } },
                "required": ["url"]
            }),
        ),
        tool_def(
            "add_task",
            "Create a persistent task or reminder in local SQLite storage.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "due": { "type": "string" }
                },
                "required": ["title"]
            }),
        ),
        tool_def(
            "list_tasks",
            "List saved tasks and reminders from local SQLite storage.",
            serde_json::json!({
                "type": "object",
                "properties": { "include_done": { "type": "boolean" } }
            }),
        ),
        tool_def(
            "complete_task",
            "Mark a saved task completed by numeric ID.",
            serde_json::json!({
                "type": "object",
                "properties": { "id": { "type": "integer" } },
                "required": ["id"]
            }),
        ),
    ]
}

fn tool_def(name: &str, desc: &str, parameters: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "type": "function",
        "function": {
            "name": name,
            "description": desc,
            "parameters": parameters,
        }
    })
}

pub async fn run_agent_turn(
    env: AgentEnv,
    history: Vec<serde_json::Value>,
    allow_mutating_without_confirm: bool,
) -> Result<AgentTurnOutcome, String> {
    let recalled = MemoryStore::open(&env.db_path)
        .ok()
        .and_then(|s| s.list_memories(8).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|m| m.content)
        .collect::<Vec<_>>();
    let mut messages = Vec::with_capacity(history.len() + 1);
    messages.push(serde_json::json!({
        "role": "system",
        "content": build_system_prompt(&env, &recalled),
    }));
    messages.extend(history);
    let paused = PausedAgentTurn {
        env,
        messages,
        pending_calls: Vec::new(),
        attachments: Vec::new(),
        round: 0,
    };
    step_agent_loop(paused, allow_mutating_without_confirm).await
}

pub async fn resume_agent_turn(
    mut paused: PausedAgentTurn,
    approved: bool,
    allow_mutating_without_confirm: bool,
) -> Result<AgentTurnOutcome, String> {
    if !paused.pending_calls.is_empty() {
        let first = paused.pending_calls.remove(0);
        let output = if approved {
            execute_single_tool(&paused.env, &first, &mut paused.attachments).await
        } else {
            "declined by user".to_string()
        };
        paused.messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": first.id,
            "content": output,
        }));
    }
    while !paused.pending_calls.is_empty() {
        let next = &paused.pending_calls[0];
        if !allow_mutating_without_confirm && requires_confirmation(&paused.env, &next.name) {
            let summary = summarize_call(next);
            return Ok(AgentTurnOutcome::NeedsConfirmation { summary, paused });
        }
        let call = paused.pending_calls.remove(0);
        let output = execute_single_tool(&paused.env, &call, &mut paused.attachments).await;
        paused.messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": call.id,
            "content": output,
        }));
    }
    step_agent_loop(paused, allow_mutating_without_confirm).await
}

async fn step_agent_loop(
    mut state: PausedAgentTurn,
    allow_mutating_without_confirm: bool,
) -> Result<AgentTurnOutcome, String> {
    let tools = agent_tool_definitions();
    let mdl = if state.env.model.is_empty() { "default" } else { state.env.model.as_str() };
    while state.round < MAX_TOOL_ROUNDS {
        state.round += 1;
        let msg = call_proxy_with_fallback(
            state.env.proxy_port,
            &state.env.proxy_token,
            mdl,
            state.env.max_tokens,
            &state.messages,
            &tools,
        )
        .await?;

        let raw_calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        if raw_calls.is_empty() {
            let reply = msg["content"].as_str().unwrap_or("").trim().to_string();
            return Ok(AgentTurnOutcome::Completed {
                reply: if reply.is_empty() { "Done.".into() } else { reply },
                attachments: state.attachments,
            });
        }

        state.messages.push(msg.clone());
        let mut parsed_calls = Vec::new();
        for rc in raw_calls {
            let id = rc["id"].as_str().unwrap_or("call_0").to_string();
            let name = rc["function"]["name"].as_str().unwrap_or("").to_string();
            let args_raw = rc["function"]["arguments"].as_str().unwrap_or("{}");
            let args: serde_json::Value = serde_json::from_str(args_raw).unwrap_or(serde_json::json!({}));
            parsed_calls.push(PendingToolCall { id, name, args });
        }
        state.pending_calls = parsed_calls;

        while !state.pending_calls.is_empty() {
            let next = &state.pending_calls[0];
            if !allow_mutating_without_confirm && requires_confirmation(&state.env, &next.name) {
                let summary = summarize_call(next);
                return Ok(AgentTurnOutcome::NeedsConfirmation { summary, paused: state });
            }
            let call = state.pending_calls.remove(0);
            let output = execute_single_tool(&state.env, &call, &mut state.attachments).await;
            state.messages.push(serde_json::json!({
                "role": "tool",
                "tool_call_id": call.id,
                "content": output,
            }));
        }
    }
    Ok(AgentTurnOutcome::Completed {
        reply: "Reached maximum tool steps for this turn.".into(),
        attachments: state.attachments,
    })
}

fn requires_confirmation(env: &AgentEnv, tool_name: &str) -> bool {
    let mutating = matches!(
        tool_name,
        "run_command" | "write_file" | "edit_file" | "call_mcp_tool" | "send_file"
    );
    if !mutating {
        return false;
    }
    env.lockdown || !env.auto_approve
}

fn summarize_call(call: &PendingToolCall) -> String {
    match call.name.as_str() {
        "run_command" => format!(
            "Run command?\n{}",
            call.args["command"].as_str().unwrap_or("")
        ),
        "write_file" => format!(
            "Write file {}?",
            call.args["relative"].as_str().unwrap_or("")
        ),
        "edit_file" => format!(
            "Edit file {}?",
            call.args["relative"].as_str().unwrap_or("")
        ),
        "call_mcp_tool" => format!(
            "Call MCP tool {}.{}?",
            call.args["server"].as_str().unwrap_or(""),
            call.args["tool"].as_str().unwrap_or("")
        ),
        "send_file" => format!(
            "Send workspace file {}?",
            call.args["relative"].as_str().unwrap_or("")
        ),
        _ => format!("Allow tool {}?", call.name),
    }
}

async fn execute_single_tool(
    env: &AgentEnv,
    call: &PendingToolCall,
    attachments: &mut Vec<(String, Vec<u8>, Option<String>)>,
) -> String {
    let outcome = match call.name.as_str() {
        "run_command" => {
            let cmd = call.args["command"].as_str().unwrap_or("").trim();
            if cmd.is_empty() {
                "empty command".into()
            } else {
                let (program, args) = shell_cmd(cmd);
                let spec = SandboxSpec {
                    program,
                    args,
                    workspace: env.workspace.clone(),
                    internet_access: env.internet_access,
                    memory_mb: env.sandbox_memory_mb,
                    timeout_secs: 25,
                    env: Vec::new(),
                };
                match run_sandboxed(env.backend, &spec).await {
                    Ok(out) => format!(
                        "exit={}\nstdout:\n{}\nstderr:\n{}",
                        out.exit_code, out.stdout, out.stderr
                    ),
                    Err(err) => format!("sandbox error: {err}"),
                }
            }
        }
        "list_files" => {
            let rel = call.args["relative"].as_str().unwrap_or(".");
            match list_workspace_dir(&env.workspace, rel) {
                Ok(list) => serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()),
                Err(err) => format!("list error: {err}"),
            }
        }
        "read_file" => {
            let rel = call.args["relative"].as_str().unwrap_or("");
            match resolve_under(&env.workspace, rel).and_then(|p| std::fs::read(p).map_err(Into::into)) {
                Ok(bytes) => {
                    let cap = bytes.len().min(MAX_READ_BYTES);
                    String::from_utf8_lossy(&bytes[..cap]).into_owned()
                }
                Err(err) => format!("read error: {err}"),
            }
        }
        "write_file" => {
            let rel = call.args["relative"].as_str().unwrap_or("");
            let content = call.args["content"].as_str().unwrap_or("");
            match resolve_under(&env.workspace, rel) {
                Ok(path) => {
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    match std::fs::write(&path, content.as_bytes()) {
                        Ok(()) => format!("wrote {} bytes to {}", content.len(), rel),
                        Err(err) => format!("write error: {err}"),
                    }
                }
                Err(err) => format!("path rejected: {err}"),
            }
        }
        "edit_file" => {
            let rel = call.args["relative"].as_str().unwrap_or("");
            let target = call.args["target"].as_str().unwrap_or("");
            let replacement = call.args["replacement"].as_str().unwrap_or("");
            match resolve_under(&env.workspace, rel)
                .and_then(|p| std::fs::read_to_string(&p).map(|text| (p, text)).map_err(Into::into))
            {
                Ok((_, _)) if target.is_empty() => "target text must not be empty".into(),
                Ok((_, text)) if !text.contains(target) => {
                    format!("target substring not found in {rel}")
                }
                Ok((path, text)) => {
                    let updated = text.replacen(target, replacement, 1);
                    match std::fs::write(&path, updated.as_bytes()) {
                        Ok(()) => format!("edited {rel}"),
                        Err(err) => format!("write error: {err}"),
                    }
                }
                Err(err) => format!("edit error: {err}"),
            }
        }
        "search_files" => {
            let query = call.args["query"].as_str().unwrap_or("").trim();
            let rel = call.args["relative"].as_str().unwrap_or(".");
            if query.is_empty() {
                "empty search query".into()
            } else {
                search_workspace_files(&env.workspace, rel, query)
            }
        }
        "remember" => {
            let text = call.args["text"].as_str().unwrap_or("").trim();
            let kind = MemoryKind::from_str(call.args["kind"].as_str().unwrap_or("fact"));
            if text.is_empty() {
                "empty memory".into()
            } else {
                match MemoryStore::open(&env.db_path).and_then(|s| s.add_memory(kind, text, "agent")) {
                    Ok(id) => format!("saved memory #{id}"),
                    Err(err) => format!("memory error: {err}"),
                }
            }
        }
        "recall" => {
            let query = call.args["query"].as_str().unwrap_or("").to_lowercase();
            match MemoryStore::open(&env.db_path).and_then(|s| s.list_memories(50)) {
                Ok(items) => {
                    let hits: Vec<_> = items
                        .into_iter()
                        .filter(|m| query.is_empty() || m.content.to_lowercase().contains(&query))
                        .take(15)
                        .collect();
                    serde_json::to_string(&hits).unwrap_or_else(|_| "[]".into())
                }
                Err(err) => format!("recall error: {err}"),
            }
        }
        "system_status" => {
            let metrics = host_system_metrics(&env.workspace);
            serde_json::json!({
                "cpu_cores": metrics.cpu_cores,
                "cpu_percent": metrics.cpu_percent,
                "mem_used_gb": metrics.mem_used_gb,
                "mem_total_gb": metrics.mem_total_gb,
                "disk_used_gb": metrics.disk_used_gb,
                "disk_total_gb": metrics.disk_total_gb,
                "sandbox": format!("{:?}", env.backend),
                "provider": env.provider,
                "model": env.model,
            })
            .to_string()
        }
        "call_mcp_tool" => {
            let srv_name = call.args["server"].as_str().unwrap_or("");
            let tool_name = call.args["tool"].as_str().unwrap_or("");
            let arguments = call.args.get("arguments").cloned().unwrap_or(serde_json::json!({}));
            if let Some(srv) = env
                .mcp_servers
                .iter()
                .find(|s| s.enabled && s.name.eq_ignore_ascii_case(srv_name))
            {
                match invoke_mcp_tool(srv, tool_name, arguments).await {
                    Ok(res) => serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
                    Err(err) => format!("mcp error: {err}"),
                }
            } else {
                format!("enabled MCP server '{srv_name}' not found")
            }
        }
        "send_file" => {
            let rel = call.args["relative"].as_str().unwrap_or("");
            let cap = call.args["caption"].as_str().map(str::to_string);
            match resolve_under(&env.workspace, rel).and_then(|p| std::fs::read(&p).map_err(Into::into)) {
                Ok(bytes) if bytes.len() <= MAX_SEND_FILE_BYTES => {
                    let fname = PathBuf::from(rel)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file.bin")
                        .to_string();
                    attachments.push((fname.clone(), bytes, cap));
                    format!("attached {fname}")
                }
                Ok(_) => "file exceeds 16 MiB upload limit".into(),
                Err(err) => format!("file error: {err}"),
            }
        }
        "web_search" => {
            if !env.internet_access {
                "internet access is disabled in Computer settings".into()
            } else {
                let query = call.args["query"].as_str().unwrap_or("").trim();
                run_web_search(query).await
            }
        }
        "fetch_url" => {
            if !env.internet_access {
                "internet access is disabled in Computer settings".into()
            } else {
                let raw_url = call.args["url"].as_str().unwrap_or("").trim();
                run_fetch_url(raw_url).await
            }
        }
        "add_task" => {
            let title = call.args["title"].as_str().unwrap_or("").trim();
            let due = call.args["due"].as_str().unwrap_or("").trim();
            if title.is_empty() {
                "empty task title".into()
            } else {
                match MemoryStore::open(&env.db_path).and_then(|s| s.add_task(title, due)) {
                    Ok(id) => format!("created task #{id}: {title}"),
                    Err(err) => format!("task error: {err}"),
                }
            }
        }
        "list_tasks" => {
            let include_done = call.args["include_done"].as_bool().unwrap_or(false);
            match MemoryStore::open(&env.db_path).and_then(|s| s.list_tasks(include_done, 30)) {
                Ok(list) => serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()),
                Err(err) => format!("task list error: {err}"),
            }
        }
        "complete_task" => {
            let id = call.args["id"].as_i64().unwrap_or(0);
            if id <= 0 {
                "invalid task id".into()
            } else {
                match MemoryStore::open(&env.db_path).and_then(|s| s.complete_task(id)) {
                    Ok(()) => format!("completed task #{id}"),
                    Err(err) => format!("complete task error: {err}"),
                }
            }
        }
        other => format!("unknown tool: {other}"),
    };
    if let Ok(store) = MemoryStore::open(&env.db_path) {
        let _ = store.log_activity("tool", "ok", &format!("{} -> {} chars", call.name, outcome.len()));
    }
    outcome
}

fn shell_cmd(raw: &str) -> (String, Vec<String>) {
    #[cfg(target_os = "windows")]
    {
        ("cmd".into(), vec!["/C".into(), raw.into()])
    }
    #[cfg(not(target_os = "windows"))]
    {
        ("/usr/bin/sh".into(), vec!["-c".into(), raw.into()])
    }
}

async fn call_proxy_with_fallback(
    port: u16,
    token: &str,
    model: &str,
    max_tokens: u32,
    messages: &[serde_json::Value],
    tools: &[serde_json::Value],
) -> Result<serde_json::Value, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;
    let mut payload = serde_json::json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": messages,
        "tools": tools,
    });
    let resp = post_completion(&client, port, token, &payload).await?;
    if resp.0 == 400 || resp.0 == 422 {
        payload.as_object_mut().map(|m| m.remove("tools"));
        let retry = post_completion(&client, port, token, &payload).await?;
        return extract_message(retry.0, &retry.1);
    }
    extract_message(resp.0, &resp.1)
}

async fn post_completion(
    client: &reqwest::Client,
    port: u16,
    token: &str,
    payload: &serde_json::Value,
) -> Result<(u16, serde_json::Value), String> {
    let resp = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .bearer_auth(token)
        .json(payload)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok((status, json))
}

fn extract_message(status: u16, json: &serde_json::Value) -> Result<serde_json::Value, String> {
    if !(200..300).contains(&status) {
        let msg = json["error"]["message"]
            .as_str()
            .unwrap_or("model request failed");
        return Err(msg.to_string());
    }
    Ok(json["choices"][0]["message"].clone())
}

pub fn transcribe_voice_bytes(
    audio_bytes: &[u8],
    model_path: &PathBuf,
    language: &str,
    whisper_bin: Option<&PathBuf>,
) -> Result<String, String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let in_path = std::env::temp_dir().join(format!("dictator-tg-{stamp}.ogg"));
    let wav_path = std::env::temp_dir().join(format!("dictator-tg-{stamp}.wav"));
    std::fs::write(&in_path, audio_bytes).map_err(|e| e.to_string())?;
    let conv = StdCommand::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(&in_path)
        .args(["-ar", "16000", "-ac", "1", "-f", "wav"])
        .arg(&wav_path)
        .output();
    let _ = std::fs::remove_file(&in_path);
    let wav_bytes = match conv {
        Ok(out) if out.status.success() => std::fs::read(&wav_path).map_err(|e| e.to_string()),
        _ => {
            let _ = std::fs::remove_file(&wav_path);
            return Err("ffmpeg is required to decode Telegram voice notes".into());
        }
    };
    let _ = std::fs::remove_file(&wav_path);
    let wav = wav_bytes?;
    let samples = parse_pcm16_wav(&wav);
    if samples.is_empty() {
        return Err("empty voice audio".into());
    }
    transcribe_local_whisper_with_bin(&samples, model_path, language, whisper_bin.map(|p| p.as_path()))
        .map_err(|e| e.to_string())
}

fn parse_pcm16_wav(bytes: &[u8]) -> Vec<f32> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Vec::new();
    }
    let mut off = 12usize;
    while off + 8 <= bytes.len() {
        let id = &bytes[off..off + 4];
        let sz = u32::from_le_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]]) as usize;
        off += 8;
        if id == b"data" {
            let end = off.saturating_add(sz).min(bytes.len());
            return bytes[off..end]
                .chunks_exact(2)
                .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0)
                .collect();
        }
        off = off.saturating_add(sz);
    }
    Vec::new()
}

async fn run_web_search(query: &str) -> String {
    if query.is_empty() {
        return "empty query".into();
    }
    let encoded: String = query
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => vec![b as char],
            b' ' => vec!['+'],
            _ => format!("%{:02X}", b).chars().collect(),
        })
        .collect();
    let url = format!("https://html.duckduckgo.com/html/?q={encoded}");
    run_fetch_url(&url).await
}

async fn run_fetch_url(raw_url: &str) -> String {
    if let Err(err) = validate_public_url(raw_url) {
        return format!("blocked url: {err}");
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("DictatorDesktop/0.1")
        .build()
    else {
        return "http client error".into();
    };
    let resp = match client.get(raw_url).send().await {
        Ok(r) => r,
        Err(err) => return format!("fetch error: {err}"),
    };
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let cleaned = strip_html_text(&text);
    let cap: String = cleaned.chars().take(6000).collect();
    format!("HTTP {status}\n{cap}")
}

fn strip_html_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len().min(8192));
    let mut in_tag = false;
    let mut skip_block = false;
    let lower = html.to_lowercase();
    let bytes = html.as_bytes();
    let lbytes = lower.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !in_tag && lbytes[i..].starts_with(b"<script") {
            skip_block = true;
            in_tag = true;
        } else if !in_tag && lbytes[i..].starts_with(b"<style") {
            skip_block = true;
            in_tag = true;
        } else if skip_block && lbytes[i..].starts_with(b"</script") {
            skip_block = false;
            in_tag = true;
        } else if skip_block && lbytes[i..].starts_with(b"</style") {
            skip_block = false;
            in_tag = true;
        } else if bytes[i] == b'<' {
            in_tag = true;
        } else if bytes[i] == b'>' {
            in_tag = false;
            if !skip_block && !out.ends_with(' ') && !out.ends_with('\n') {
                out.push(' ');
            }
        } else if !in_tag && !skip_block {
            let ch = html[i..].chars().next().unwrap_or(' ');
            i += ch.len_utf8();
            if ch == '\r' {
                continue;
            }
            if ch == '\n' {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            } else if ch.is_whitespace() {
                if !out.ends_with(' ') && !out.ends_with('\n') {
                    out.push(' ');
                }
            } else {
                out.push(ch);
            }
            continue;
        }
        i += 1;
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

fn search_workspace_files(workspace: &PathBuf, rel: &str, query: &str) -> String {
    let Ok(root) = resolve_under(workspace, rel) else {
        return "invalid relative path".into();
    };
    let needle = query.to_lowercase();
    let mut stack = vec![root];
    let mut hits = Vec::new();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "models" || name == "bin" {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > 256 * 1024 {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let rel_path = path.strip_prefix(workspace).unwrap_or(&path).display().to_string();
            for (idx, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(&needle) {
                    let clipped: String = line.chars().take(120).collect();
                    hits.push(format!("{rel_path}:{}: {clipped}", idx + 1));
                    if hits.len() >= 40 {
                        return hits.join("\n");
                    }
                }
            }
        }
    }
    if hits.is_empty() {
        "no matches found".into()
    } else {
        hits.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_html_extracts_clean_text() {
        let html = "<html><head><style>body{color:red}</style></head><body><h1>Title &amp; More</h1><script>alert(1)</script><p>Hello</p></body></html>";
        assert_eq!(strip_html_text(html), "Title & More Hello");
    }

    #[test]
    fn system_prompt_and_workspace_search_work() {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("dictator-agent-test-{ts}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.txt"), "alpha\nbeta needle gamma\n").unwrap();

        let env = AgentEnv {
            workspace: dir.clone(),
            db_path: dir.join("state.db"),
            backend: SandboxBackend::Process,
            internet_access: false,
            sandbox_memory_mb: 512,
            auto_approve: false,
            lockdown: false,
            mcp_servers: Vec::new(),
            proxy_port: 0,
            proxy_token: Zeroizing::new(String::new()),
            provider: "ollama".into(),
            model: "qwen3:4b".into(),
            max_tokens: 4096,
            custom_instructions: "Always verify builds cleanly.".into(),
        };
        let prompt = build_system_prompt(&env, &["Likes concise replies".into()]);
        assert!(prompt.contains("Always verify builds cleanly."));
        assert!(prompt.contains("Likes concise replies"));
        let hits = search_workspace_files(&dir, ".", "NEEDLE");
        assert!(hits.contains("notes.txt:2: beta needle gamma"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
