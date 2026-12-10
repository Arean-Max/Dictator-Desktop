use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Exposure {
    pub read_private: bool,
    pub read_outside: bool,
    pub guest: bool,
    pub granted_hosts: BTreeSet<String>,
}

impl Exposure {
    pub fn is_tainted(&self) -> bool {
        self.read_private && self.read_outside
    }

    pub fn is_windowed(&self) -> bool {
        self.is_tainted() || self.guest
    }
}

#[derive(Debug, Default)]
pub struct InjectionGuard {
    sessions: BTreeMap<String, Exposure>,
}

impl InjectionGuard {
    pub fn mark_private(&mut self, session: &str) {
        self.sessions.entry(session.to_string()).or_default().read_private = true;
    }

    pub fn mark_outside(&mut self, session: &str) {
        self.sessions.entry(session.to_string()).or_default().read_outside = true;
    }

    pub fn grant_host(&mut self, session: &str, host: &str) {
        self.sessions
            .entry(session.to_string())
            .or_default()
            .granted_hosts
            .insert(host.to_ascii_lowercase());
    }

    pub fn requires_egress_approval(&self, session: &str, host: &str) -> bool {
        let Some(exp) = self.sessions.get(session) else {
            return false;
        };
        exp.is_windowed() && !exp.granted_hosts.contains(&host.to_ascii_lowercase())
    }

    pub fn can_remember_always(&self, session: &str) -> bool {
        self.sessions
            .get(session)
            .is_none_or(|exp| !exp.read_outside && !exp.is_tainted() && !exp.guest)
    }
}
