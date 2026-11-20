use dictator_guard::sanitize::sanitize_filename;
use serde::{Deserialize, Serialize};

use crate::pairing::BotOwner;

pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_MESSAGE_BYTES: u64 = 40 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotMessageMeta {
    pub update_id: i64,
    pub sender_id: i64,
    pub chat_id: i64,
    pub thread_id: Option<i64>,
    pub chat_type: String,
    pub is_bot: bool,
    pub is_edit: bool,
    pub is_forward: bool,
    pub is_via_bot: bool,
    pub is_business: bool,
    pub text: String,
    pub voice_file_id: Option<String>,
    pub sender_name: String,
    pub username: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntakeDecision {
    PairAttempt(String),
    OwnerText(String),
    OwnerVoice(String),
    Ignore,
}

pub fn conversation_key(chat_id: i64, thread_id: Option<i64>) -> String {
    match thread_id.filter(|&t| t != 0) {
        Some(t) => format!("{chat_id}:{t}"),
        None => chat_id.to_string(),
    }
}

pub fn is_stop_command(text: &str) -> bool {
    let first = text.trim().split_whitespace().next().unwrap_or("");
    first == "/stop" || first.starts_with("/stop@")
}

pub fn classify_intake(msg: &BotMessageMeta, owner: Option<&BotOwner>) -> IntakeDecision {
    classify_intake_scoped(msg, owner, false)
}

pub fn classify_intake_scoped(
    msg: &BotMessageMeta,
    owner: Option<&BotOwner>,
    allow_owner_group_commands: bool,
) -> IntakeDecision {
    if msg.is_bot || msg.is_edit || msg.is_forward || msg.is_via_bot || msg.is_business {
        return IntakeDecision::Ignore;
    }
    let is_private = msg.chat_type == "private";
    let is_group = matches!(msg.chat_type.as_str(), "group" | "supergroup");
    if !is_private && !(allow_owner_group_commands && is_group) {
        return IntakeDecision::Ignore;
    }
    if is_private && let Some(code) = msg.text.strip_prefix("/pair").map(str::trim) {
        if owner.is_none() && !code.is_empty() {
            return IntakeDecision::PairAttempt(code.to_string());
        }
        return IntakeDecision::Ignore;
    }
    match owner {
        Some(paired) if paired.user_id == msg.sender_id => {
            if is_private && paired.chat_id != msg.chat_id {
                return IntakeDecision::Ignore;
            }
            if is_group {
                let trimmed = msg.text.trim();
                if !(is_stop_command(trimmed) || trimmed.starts_with('/')) {
                    return IntakeDecision::Ignore;
                }
            }
            if let Some(fid) = &msg.voice_file_id
                && msg.text.trim().is_empty()
            {
                IntakeDecision::OwnerVoice(fid.clone())
            } else {
                IntakeDecision::OwnerText(msg.text.clone())
            }
        }
        _ => IntakeDecision::Ignore,
    }
}

pub fn safe_attachment_name(name: &str, size_bytes: u64) -> Option<String> {
    if size_bytes > MAX_FILE_BYTES {
        return None;
    }
    Some(sanitize_filename(name))
}
