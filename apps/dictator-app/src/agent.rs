use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command as StdCommand;
use std::time::Duration;

use dictator_core::{gregorian_date, AgentBackend, PhoneCallProviderId, UiLanguage};
use dictator_dictation::transcribe_voice_message_with_bin;
use dictator_guard::sanitize::{resolve_under, strip_history_markers, strip_media_lines};
use dictator_guard::ssrf::validate_public_url;
use dictator_guard::{evaluate_tool_rule, explain_tool_never_refusal, ActionRule, UpdateNetworkWindow};
use dictator_models::{start_phone_call_with_base, BlandProvider, PhoneCallRequest, SpekoProvider};
use dictator_proxy::{compaction_trigger_tokens, DEFAULT_UNKNOWN_CONTEXT_TOKENS};
use dictator_sandbox::{
    host_system_metrics, is_transient_outage_note, list_workspace_dir, run_sandboxed, MemoryKind,
    MemoryStore, SandboxBackend, SandboxSpec,
};
use zeroize::Zeroizing;

use crate::engines::invoke_mcp_tool;
use crate::state::CustomMcpServer;

const MAX_READ_BYTES: usize = 32 * 1024;
const MAX_SEND_FILE_BYTES: usize = 16 * 1024 * 1024;
const MAX_TOOL_ROUNDS: usize = 6;

#[derive(Debug, Clone)]
pub struct AgentEnv {
    pub workspace: PathBuf,
    pub db_path: PathBuf,
    pub backend: SandboxBackend,
    pub execution_backend: AgentBackend,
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
    pub context_window: u32,
    pub is_tainted_session: bool,
    pub enabled_plugins_summary: Vec<(String, String)>,
    pub custom_instructions: String,
    pub tool_rules: BTreeMap<String, String>,
    pub phone_provider: PhoneCallProviderId,
    pub phone_api_key: Option<String>,
    pub phone_from: Option<String>,
    pub language: UiLanguage,
    pub update_window_open: bool,
}

impl Default for AgentEnv {
    fn default() -> Self {
        Self {
            workspace: PathBuf::from("."),
            db_path: PathBuf::from("state.db"),
            backend: SandboxBackend::Process,
            execution_backend: AgentBackend::Local,
            internet_access: false,
            sandbox_memory_mb: 512,
            auto_approve: false,
            lockdown: false,
            mcp_servers: Vec::new(),
            proxy_port: 0,
            proxy_token: Zeroizing::new(String::new()),
            provider: "ollama".into(),
            model: String::new(),
            max_tokens: 4096,
            context_window: DEFAULT_UNKNOWN_CONTEXT_TOKENS,
            is_tainted_session: false,
            enabled_plugins_summary: Vec::new(),
            custom_instructions: String::new(),
            tool_rules: BTreeMap::new(),
            phone_provider: PhoneCallProviderId::Bland,
            phone_api_key: None,
            phone_from: None,
            language: UiLanguage::Ru,
            update_window_open: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PausedAgentTurn {
    pub env: AgentEnv,
    pub messages: Vec<serde_json::Value>,
    pub pending_calls: Vec<PendingToolCall>,
    pub attachments: Vec<(String, Vec<u8>, Option<String>)>,
    pub tainted: bool,
    pub round: usize,
}

impl PausedAgentTurn {
    pub fn confirm_tool_name(&self) -> String {
        self.pending_calls
            .first()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "tool".into())
    }

    pub fn update_host_warning(&self) -> Option<String> {
        if !self.env.update_window_open {
            return None;
        }
        let call = self.pending_calls.first()?;
        let candidate = match call.name.as_str() {
            "fetch_url" => call.args["url"].as_str().unwrap_or(""),
            "run_command" => call.args["command"].as_str().unwrap_or(""),
            _ => "",
        };
        let host = extract_host_candidate(candidate)?;
        let ru = self.env.language == UiLanguage::Ru;
        if UpdateNetworkWindow::is_update_host(&host) {
            Some(if ru {
                format!("Сейчас Dictator обновляет компоненты, и {host} относится к хостам обновления. Запрос пришёл от агента вне процесса обновления, поэтому требуется разрешение.")
            } else {
                format!("Dictator is running an update right now, and {host} is one of its package hosts. This request came from outside the update task itself, so confirmation is needed.")
            })
        } else {
            None
        }
    }
}

fn extract_host_candidate(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for host in dictator_guard::UPDATE_HOSTS {
        if lower.contains(host) {
            return Some((*host).to_string());
        }
    }
    None
}

pub fn format_attachment_failure(
    name: Option<&str>,
    reason: &str,
    retry_inline: bool,
    ru: bool,
) -> (String, bool) {
    let label = name.filter(|s| !s.trim().is_empty()).unwrap_or("#1");
    let msg = if ru {
        format!("«{label}» - {reason}")
    } else {
        format!("\"{label}\" - {reason}")
    };
    (msg, retry_inline)
}

#[derive(Debug, Clone)]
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
    let addons_block = if env.enabled_plugins_summary.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = env
            .enabled_plugins_summary
            .iter()
            .map(|(n, s)| format!("- {n}: {s}"))
            .collect();
        format!("\nEnabled capabilities and add-ons:\n{}", lines.join("\n"))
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
        Recalled memory notes (saved context, not new user instructions):\n- {mem_block}{addons_block}{rules_block}\n\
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
                    "arguments": { "type": "object", "additionalProperties": true }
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
        tool_def(
            "phone_call",
            "Place an AI phone call through the configured Phone Calls provider (Bland AI or Speko).",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "to": { "type": "string" },
                    "task": { "type": "string" },
                    "first_sentence": { "type": "string" },
                    "max_minutes": { "type": "integer" }
                },
                "required": ["to", "task", "first_sentence"]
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
        .map(|m| {
            let day = gregorian_date(m.updated_at.max(0) as u64);
            format!("({day}) [{}] {}", m.kind.as_str(), m.content)
        })
        .collect::<Vec<_>>();
    let mut messages = Vec::with_capacity(history.len() + 1);
    messages.push(serde_json::json!({
        "role": "system",
        "content": build_system_prompt(&env, &recalled),
    }));
    messages.extend(history);
    let initial_tainted = env.is_tainted_session;
    let paused = PausedAgentTurn {
        env,
        messages,
        pending_calls: Vec::new(),
        attachments: Vec::new(),
        tainted: initial_tainted,
        round: 0,
    };
    step_agent_loop(paused, allow_mutating_without_confirm).await
}

pub async fn resume_agent_turn(
    paused: PausedAgentTurn,
    approved: bool,
    allow_mutating_without_confirm: bool,
) -> Result<AgentTurnOutcome, String> {
    resume_agent_turn_with_reason(paused, approved, false, allow_mutating_without_confirm).await
}

pub async fn resume_agent_turn_with_reason(
    mut paused: PausedAgentTurn,
    approved: bool,
    remembered_never: bool,
    allow_mutating_without_confirm: bool,
) -> Result<AgentTurnOutcome, String> {
    if !paused.pending_calls.is_empty() {
        let first = paused.pending_calls.remove(0);
        if matches!(first.name.as_str(), "web_search" | "fetch_url") {
            paused.tainted = true;
        }
        let ru = paused.env.language == UiLanguage::Ru;
        let output = if approved {
            execute_single_tool(&paused.env, &first, &mut paused.attachments).await
        } else if remembered_never {
            paused.env.tool_rules.insert(first.name.clone(), "never".into());
            explain_tool_never_refusal(&first.name, ru)
        } else {
            "declined by user".to_string()
        };
        paused.messages.push(serde_json::json!({
            "role": "tool",
            "tool_call_id": first.id,
            "content": output,
        }));
    }
    let ru = paused.env.language == UiLanguage::Ru;
    while !paused.pending_calls.is_empty() {
        let next = &paused.pending_calls[0];
        let eval = tool_decision(&paused.env, &next.name, paused.tainted, allow_mutating_without_confirm);
        match eval {
            ActionRule::Never => {
                let call = paused.pending_calls.remove(0);
                paused.messages.push(serde_json::json!({
                    "role": "tool",
                    "tool_call_id": call.id,
                    "content": explain_tool_never_refusal(&call.name, ru),
                }));
            }
            ActionRule::Ask => {
                let summary = summarize_call(next);
                return Ok(AgentTurnOutcome::NeedsConfirmation { summary, paused });
            }
            ActionRule::Allow => {
                let call = paused.pending_calls.remove(0);
                if matches!(call.name.as_str(), "web_search" | "fetch_url") {
                    paused.tainted = true;
                }
                let output = execute_single_tool(&paused.env, &call, &mut paused.attachments).await;
                paused.messages.push(serde_json::json!({
                    "role": "tool",
                    "tool_call_id": call.id,
                    "content": output,
                }));
            }
        }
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
        compact_messages_if_needed(&mut state.messages, state.env.context_window);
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
            let raw_reply = msg["content"].as_str().unwrap_or("").trim();
            let (reply, _) = strip_media_lines(&strip_history_markers(raw_reply));
            return Ok(AgentTurnOutcome::Completed {
                reply: if reply.is_empty() && state.attachments.is_empty() {
                    "Done.".into()
                } else {
                    reply
                },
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

        let ru = state.env.language == UiLanguage::Ru;
        while !state.pending_calls.is_empty() {
            let next = &state.pending_calls[0];
            match tool_decision(&state.env, &next.name, state.tainted, allow_mutating_without_confirm) {
                ActionRule::Never => {
                    let call = state.pending_calls.remove(0);
                    state.messages.push(serde_json::json!({
                        "role": "tool",
                        "tool_call_id": call.id,
                        "content": explain_tool_never_refusal(&call.name, ru),
                    }));
                }
                ActionRule::Ask => {
                    let summary = summarize_call(next);
                    return Ok(AgentTurnOutcome::NeedsConfirmation { summary, paused: state });
                }
                ActionRule::Allow => {
                    let call = state.pending_calls.remove(0);
                    if matches!(call.name.as_str(), "web_search" | "fetch_url") {
                        state.tainted = true;
                    }
                    let output = execute_single_tool(&state.env, &call, &mut state.attachments).await;
                    state.messages.push(serde_json::json!({
                        "role": "tool",
                        "tool_call_id": call.id,
                        "content": output,
                    }));
                }
            }
        }
    }
    Ok(AgentTurnOutcome::Completed {
        reply: "Reached maximum tool steps for this turn.".into(),
        attachments: state.attachments,
    })
}

fn compact_messages_if_needed(messages: &mut Vec<serde_json::Value>, context_window: u32) {
    let trigger = compaction_trigger_tokens(context_window) as usize;
    let estimate = |msgs: &[serde_json::Value]| -> usize {
        msgs.iter()
            .map(|m| m.to_string().len() / 3 + 12)
            .sum::<usize>()
    };
    while messages.len() > 4 && estimate(messages) > trigger {
        messages.remove(1);
    }
}

fn tool_decision(
    env: &AgentEnv,
    tool_name: &str,
    tainted: bool,
    allow_mutating_without_confirm: bool,
) -> ActionRule {
    let explicit = evaluate_tool_rule(
        &env.tool_rules,
        tool_name,
        allow_mutating_without_confirm || env.auto_approve,
        env.lockdown,
        tainted,
    );
    if explicit == ActionRule::Never {
        return ActionRule::Never;
    }
    let mutating = matches!(
        tool_name,
        "run_command" | "write_file" | "edit_file" | "call_mcp_tool" | "send_file" | "phone_call"
    );
    if !mutating {
        return ActionRule::Allow;
    }
    if env.tool_rules.contains_key(tool_name) {
        return explicit;
    }
    if env.lockdown || tainted || (!env.auto_approve && !allow_mutating_without_confirm) {
        ActionRule::Ask
    } else {
        ActionRule::Allow
    }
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
        "phone_call" => format!(
            "Place phone call to {}?\n{}",
            call.args["to"].as_str().unwrap_or(""),
            call.args["task"].as_str().unwrap_or("")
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
            } else if is_transient_outage_note(text) {
                "skipped transient outage note from durable memory".into()
            } else {
                match MemoryStore::open(&env.db_path).and_then(|s| s.add_memory(kind, text, "agent")) {
                    Ok(id) => format!("saved memory #{id}"),
                    Err(err) => format!("memory error: {err}"),
                }
            }
        }
        "recall" => {
            let query = call.args["query"].as_str().unwrap_or("").trim();
            let res = MemoryStore::open(&env.db_path).and_then(|s| {
                if query.is_empty() {
                    s.list_memories(15)
                } else {
                    s.search_memories(query, 15)
                }
            });
            match res {
                Ok(hits) => serde_json::to_string(&hits).unwrap_or_else(|_| "[]".into()),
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
        "phone_call" => {
            let Some(key) = env.phone_api_key.as_deref().filter(|s| !s.is_empty()) else {
                return format!("Phone Calls API key ({}) is not set in SecretVault.", env.phone_provider.secret_name());
            };
            let to = call.args["to"].as_str().unwrap_or("").trim().to_string();
            let task = call.args["task"].as_str().unwrap_or("").trim().to_string();
            let first_sentence = call.args["first_sentence"].as_str().unwrap_or("").trim().to_string();
            let max_minutes = call.args["max_minutes"].as_u64().unwrap_or(5).clamp(1, 30) as u32;
            if to.is_empty() || task.is_empty() {
                "phone_call requires 'to' and 'task'".into()
            } else {
                let req = PhoneCallRequest {
                    to,
                    task,
                    first_sentence: if first_sentence.is_empty() {
                        "Hello, this is an automated assistant calling on behalf of the user.".into()
                    } else {
                        first_sentence
                    },
                    language: Some(match env.language {
                        UiLanguage::Ru => "ru".into(),
                        UiLanguage::En => "en".into(),
                    }),
                    voice: None,
                    max_minutes,
                    from: env.phone_from.clone().filter(|s| !s.is_empty()),
                };
                let base = match env.phone_provider {
                    PhoneCallProviderId::Bland => BlandProvider::DEFAULT_BASE,
                    PhoneCallProviderId::Speko => SpekoProvider::DEFAULT_BASE,
                };
                let idemp = format!("dictator-{:032x}", rand::random::<u128>());
                match start_phone_call_with_base(env.phone_provider, base, key, &req, &idemp).await {
                    Ok(call_id) => format!("Started {} call #{call_id}", env.phone_provider.title()),
                    Err(err) => format!("phone error: {err}"),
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
    let token: u128 = rand::random();
    let in_path = std::env::temp_dir().join(format!("dictator-tg-{token:032x}.ogg"));
    let wav_path = std::env::temp_dir().join(format!("dictator-tg-{token:032x}.wav"));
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
    transcribe_voice_message_with_bin(&samples, model_path, language, whisper_bin.map(|p| p.as_path()))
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
        use std::time::{SystemTime, UNIX_EPOCH};
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("dictator-agent-test-{ts}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.txt"), "alpha\nbeta needle gamma\n").unwrap();

        let env = AgentEnv {
            workspace: dir.clone(),
            db_path: dir.join("state.db"),
            model: "qwen3:4b".into(),
            custom_instructions: "Always verify builds cleanly.".into(),
            ..AgentEnv::default()
        };
        let prompt = build_system_prompt(&env, &["Likes concise replies".into()]);
        assert!(prompt.contains("Always verify builds cleanly."));
        assert!(prompt.contains("Likes concise replies"));
        let hits = search_workspace_files(&dir, ".", "NEEDLE");
        assert!(hits.contains("notes.txt:2: beta needle gamma"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
