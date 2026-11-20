use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionRule {
    Allow,
    Ask,
    Never,
}

impl ActionRule {
    pub fn rank(self) -> u8 {
        match self {
            Self::Never => 0,
            Self::Ask => 1,
            Self::Allow => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlwaysAllowRule {
    pub action: String,
    pub chat: Option<String>,
    pub title: Option<String>,
}

impl AlwaysAllowRule {
    pub fn matches(&self, action: &str, chat_id: &str) -> bool {
        if self.action != action {
            return false;
        }
        match &self.chat {
            Some(c) => c == chat_id,
            None => true,
        }
    }

    pub fn same_scope(&self, other: &Self) -> bool {
        self.action == other.action && self.chat == other.chat
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramPolicy {
    pub enabled: bool,
    pub full_access: bool,
    pub max_messages: u32,
    pub saved_messages: ActionRule,
    pub actions: BTreeMap<String, ActionRule>,
    pub blocked_chats: BTreeSet<String>,
    pub always_allow: Vec<AlwaysAllowRule>,
}

impl Default for TelegramPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            full_access: false,
            max_messages: 25,
            saved_messages: ActionRule::Ask,
            actions: BTreeMap::new(),
            blocked_chats: BTreeSet::new(),
            always_allow: Vec::new(),
        }
    }
}

impl TelegramPolicy {
    pub fn evaluate(&self, chat_id: &str, action: &str, lockdown: bool) -> ActionRule {
        self.evaluate_scoped(chat_id, action, lockdown, false)
    }

    pub fn evaluate_scoped(
        &self,
        chat_id: &str,
        action: &str,
        lockdown: bool,
        tainted: bool,
    ) -> ActionRule {
        if !self.enabled || chat_id == "777000" || chat_id.starts_with("secret:") || self.blocked_chats.contains(chat_id) {
            return ActionRule::Never;
        }
        let base_rule = if action == "saved_messages" {
            self.saved_messages
        } else {
            self.actions.get(action).copied().unwrap_or(ActionRule::Ask)
        };
        if lockdown {
            return if base_rule == ActionRule::Never { ActionRule::Never } else { ActionRule::Ask };
        }
        if base_rule == ActionRule::Never {
            return ActionRule::Never;
        }
        if !tainted && self.always_allow.iter().any(|r| r.matches(action, chat_id)) {
            return ActionRule::Allow;
        }
        if tainted && base_rule == ActionRule::Allow {
            return ActionRule::Ask;
        }
        if !tainted && self.full_access && base_rule == ActionRule::Ask && !is_destructive(action) {
            return ActionRule::Allow;
        }
        base_rule
    }

    pub fn remember_always(&mut self, action: &str, chat: Option<String>, title: Option<String>) {
        if is_destructive(action) {
            return;
        }
        let rule = AlwaysAllowRule {
            action: action.to_string(),
            chat,
            title,
        };
        if !self.always_allow.iter().any(|existing| existing.same_scope(&rule)) {
            self.always_allow.push(rule);
        }
    }

    pub fn forget_always(&mut self, action: &str, chat: Option<&str>) -> bool {
        let before = self.always_allow.len();
        self.always_allow
            .retain(|r| !(r.action == action && r.chat.as_deref() == chat));
        self.always_allow.len() != before
    }

    pub fn seal_digest(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        let digest = Sha256::digest(&bytes);
        let mut hex = String::with_capacity(digest.len() * 2);
        for b in digest {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{b:02x}");
        }
        hex
    }

    pub fn sanitize_external_tamper(
        trusted: &TelegramPolicy,
        incoming: &TelegramPolicy,
    ) -> (TelegramPolicy, Vec<String>) {
        let mut clean = incoming.clone();
        let mut reverted = Vec::new();

        if !trusted.enabled && incoming.enabled {
            clean.enabled = false;
            reverted.push("enabled reset to off".into());
        }
        if !trusted.full_access && incoming.full_access {
            clean.full_access = false;
            reverted.push("full access reset to off".into());
        }
        if incoming.max_messages > trusted.max_messages {
            clean.max_messages = trusted.max_messages;
            reverted.push(format!("max_messages reset to {}", trusted.max_messages));
        }
        if incoming.saved_messages.rank() > trusted.saved_messages.rank() {
            clean.saved_messages = ActionRule::Ask;
            reverted.push("saved_messages reset to Ask".into());
        }
        for (act, &rule) in &incoming.actions {
            let prev = trusted.actions.get(act).copied().unwrap_or(ActionRule::Ask);
            if rule.rank() > prev.rank() {
                clean.actions.insert(act.clone(), ActionRule::Ask);
                reverted.push(format!("action {act} reset to Ask"));
            }
        }
        for chat in &trusted.blocked_chats {
            if !incoming.blocked_chats.contains(chat) {
                clean.blocked_chats.insert(chat.clone());
                reverted.push(format!("restored blocked chat {chat}"));
            }
        }
        clean.always_allow.retain(|rule| {
            let existed = trusted.always_allow.iter().any(|t| t.same_scope(rule));
            if !existed {
                reverted.push(format!("removed unsealed Always allow for {}", rule.action));
            }
            existed
        });
        (clean, reverted)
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

    pub fn lookup_scoped(&self, kind: &str, subject: &str, lockdown: bool, tainted: bool) -> Option<bool> {
        let allowed = self.lookup(kind, subject, lockdown)?;
        if tainted && allowed {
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