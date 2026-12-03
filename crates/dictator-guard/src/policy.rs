use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionRule {
    Allow,
    Ask,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramPolicy {
    pub enabled: bool,
    pub full_access: bool,
    pub max_messages: u32,
    pub actions: BTreeMap<String, ActionRule>,
    pub blocked_chats: BTreeSet<String>,
}

impl Default for TelegramPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            full_access: false,
            max_messages: 25,
            actions: BTreeMap::new(),
            blocked_chats: BTreeSet::new(),
        }
    }
}

impl TelegramPolicy {
    pub fn evaluate(&self, chat_id: &str, action: &str, lockdown: bool) -> ActionRule {
        if !self.enabled || chat_id == "777000" || chat_id.starts_with("secret:") || self.blocked_chats.contains(chat_id) {
            return ActionRule::Never;
        }
        let rule = self.actions.get(action).copied().unwrap_or(ActionRule::Ask);
        if lockdown && rule == ActionRule::Allow {
            return ActionRule::Ask;
        }
        if self.full_access && rule == ActionRule::Ask && !is_destructive(action) {
            return ActionRule::Allow;
        }
        rule
    }
}

fn is_destructive(action: &str) -> bool {
    matches!(action, "delete_messages" | "edit_message" | "block_user" | "leave_chat" | "change_privacy")
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedAnswers {
    entries: BTreeMap<String, bool>,
}

impl RememberedAnswers {
    pub fn lookup(&self, kind: &str, subject: &str, lockdown: bool) -> Option<bool> {
        let key = format!("{kind}:{subject}");
        let allowed = *self.entries.get(&key)?;
        if lockdown && allowed {
            return None;
        }
        Some(allowed)
    }

    pub fn set(&mut self, kind: &str, subject: &str, allowed: bool) {
        self.entries.insert(format!("{kind}:{subject}"), allowed);
    }

    pub fn forget(&mut self, kind: &str, subject: &str) -> bool {
        self.entries.remove(&format!("{kind}:{subject}")).is_some()
    }
}

