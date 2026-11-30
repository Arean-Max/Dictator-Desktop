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

    pub fn drain_refused_tools(&mut self) -> Vec<String> {
        let keys: Vec<String> = self
            .entries
            .iter()
            .filter_map(|(k, &v)| (!v && k.starts_with("tool:")).then(|| k.clone()))
            .collect();
        let mut drained = Vec::with_capacity(keys.len());
        for k in keys {
            self.entries.remove(&k);
            if let Some(name) = k.strip_prefix("tool:") {
                drained.push(name.to_string());
            }
        }
        drained
    }
}

pub fn parse_action_rule(raw: &str) -> ActionRule {
    match raw.trim().to_ascii_lowercase().as_str() {
        "allow" => ActionRule::Allow,
        "never" => ActionRule::Never,
        _ => ActionRule::Ask,
    }
}

pub fn format_action_rule(rule: ActionRule) -> &'static str {
    match rule {
        ActionRule::Allow => "allow",
        ActionRule::Ask => "ask",
        ActionRule::Never => "never",
    }
}

pub fn evaluate_tool_rule(
    rules: &BTreeMap<String, String>,
    tool: &str,
    auto_approve: bool,
    lockdown: bool,
    tainted: bool,
) -> ActionRule {
    let base = rules
        .get(tool)
        .map(|s| parse_action_rule(s))
        .unwrap_or(ActionRule::Ask);
    if base == ActionRule::Never {
        return ActionRule::Never;
    }
    if lockdown || tainted {
        return ActionRule::Ask;
    }
    if base == ActionRule::Allow || auto_approve {
        return ActionRule::Allow;
    }
    ActionRule::Ask
}

pub fn migrate_never_to_tool_rules(
    remembered: &mut RememberedAnswers,
    rules: &mut BTreeMap<String, String>,
) -> bool {
    let tools = remembered.drain_refused_tools();
    if tools.is_empty() {
        return false;
    }
    for tool in tools {
        rules.insert(tool, "never".into());
    }
    true
}

pub fn explain_tool_never_refusal(tool: &str, ru: bool) -> String {
    if ru {
        format!("Инструмент {tool} переведён в режим Never на вкладке Плагины. Изменить правило пользователь может в Плагинах.")
    } else {
        format!("Tool {tool} is set to Never in Plugins. Tell the user they can re-enable or change it on the Plugins page.")
    }
}

pub const UPDATE_HOSTS: &[&str] = &[
    "github.com",
    "codeload.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
    "nodejs.org",
    "registry.npmjs.org",
    "hermes-assets.nousresearch.com",
    "pypi.org",
    "files.pythonhosted.org",
    "huggingface.co",
    "cdn-lfs.huggingface.co",
    "cdn-lfs-us-1.huggingface.co",
    "static.rust-lang.org",
];

#[derive(Debug, Default, Clone)]
pub struct UpdateNetworkWindow {
    open: bool,
    resolved_ips: BTreeSet<String>,
    reached: BTreeSet<String>,
}

impl UpdateNetworkWindow {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.resolved_ips.clear();
        self.reached.clear();
    }

    pub fn is_update_host(host: &str) -> bool {
        let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
        UPDATE_HOSTS.contains(&clean.as_str())
    }

    pub fn note_resolved(&mut self, host: &str, ips: &[String]) {
        if !self.open || !Self::is_update_host(host) {
            return;
        }
        for ip in ips.iter().take(16) {
            if self.resolved_ips.len() >= 4096 {
                break;
            }
            self.resolved_ips.insert(ip.trim().to_ascii_lowercase());
        }
    }

    pub fn update_reaches(&mut self, host_or_ip: &str, is_updater_unit: bool) -> bool {
        if !self.open || !is_updater_unit {
            return false;
        }
        let clean = host_or_ip.trim().trim_end_matches('.').to_ascii_lowercase();
        if Self::is_update_host(&clean) || self.resolved_ips.contains(&clean) {
            self.reached.insert(clean);
            return true;
        }
        false
    }

    pub fn reached_hosts(&self) -> Vec<String> {
        self.reached.iter().cloned().collect()
    }

    pub fn external_update_host_notice(&self, host: &str, ru: bool) -> Option<String> {
        if !self.open || !Self::is_update_host(host) {
            return None;
        }
        Some(if ru {
            format!("Сейчас Dictator обновляет компоненты, и {host} входит в список адресов обновления. Этот запрос пришёл вне процесса самого обновления, поэтому требуется ваше подтверждение.")
        } else {
            format!("Dictator is running an update right now, and {host} is one of its package hosts. This request came from outside the update task itself, so your confirmation is required.")
        })
    }
}
