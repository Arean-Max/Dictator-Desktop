use dictator_guard::sanitize::sanitize_filename;
use serde::{Deserialize, Serialize};

use crate::pairing::BotOwner;

pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_MESSAGE_BYTES: u64 = 40 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotMessageMeta {
    pub update_id: i64,
    pub sender_id: i64,
    pub chat_id: i64,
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

pub fn classify_intake(msg: &BotMessageMeta, owner: Option<&BotOwner>) -> IntakeDecision {
    if msg.chat_type != "private" || msg.is_bot || msg.is_edit || msg.is_forward || msg.is_via_bot || msg.is_business {
        return IntakeDecision::Ignore;
    }
    if let Some(code) = msg.text.strip_prefix("/pair").map(str::trim) {
        if owner.is_none() && !code.is_empty() {
            return IntakeDecision::PairAttempt(code.to_string());
        }
        return IntakeDecision::Ignore;
    }
    match owner {
        Some(paired) if paired.user_id == msg.sender_id && paired.chat_id == msg.chat_id => {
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
