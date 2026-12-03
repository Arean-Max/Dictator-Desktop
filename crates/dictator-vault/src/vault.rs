use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use dictator_core::CoreError;
use zeroize::{Zeroize, Zeroizing};

use crate::redact::{self, SecretPattern};
use crate::store;

struct VaultState {
    values: BTreeMap<String, String>,
    patterns: Vec<SecretPattern>,
}

pub struct SecretVault {
    path: PathBuf,
    passphrase: Zeroizing<Vec<u8>>,
    state: Mutex<VaultState>,
}

impl SecretVault {
    pub fn open(path: PathBuf, passphrase: impl Into<Vec<u8>>) -> Result<Self, CoreError> {
        let passphrase = Zeroizing::new(passphrase.into());
        let values = store::load_map(&path, &passphrase)?;
        let patterns = redact::build_patterns(&values);
        Ok(Self {
            path,
            passphrase,
            state: Mutex::new(VaultState { values, patterns }),
        })
    }

    pub fn is_valid_name(name: &str) -> bool {
        let mut chars = name.chars();
        let Some(first) = chars.next() else { return false };
        if name.len() > 64 || !(first.is_ascii_uppercase() || first == '_') {
            return false;
        }
        chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    }

    pub fn names(&self) -> Vec<String> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.values.keys().cloned().collect()
    }

    pub fn get(&self, name: &str) -> Option<Zeroizing<String>> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.values.get(name).cloned().map(Zeroizing::new)
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), CoreError> {
        if !Self::is_valid_name(name) {
            return Err(CoreError::InvalidInput("secret names must match [A-Z_][A-Z0-9_]*".into()));
        }
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.values.insert(name.to_string(), value.to_string());
        store::save_map(&self.path, &self.passphrase, &guard.values)?;
        guard.patterns = redact::build_patterns(&guard.values);
        Ok(())
    }

    pub fn remove(&self, name: &str) -> Result<bool, CoreError> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let removed = guard.values.remove(name).is_some();
        if removed {
            store::save_map(&self.path, &self.passphrase, &guard.values)?;
            guard.patterns = redact::build_patterns(&guard.values);
        }
        Ok(removed)
    }

    pub fn redact_str(&self, text: &str) -> String {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        redact::redact_str(&guard.patterns, text)
    }

    pub fn redact_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return bytes.to_vec();
        };
        self.redact_str(text).into_bytes()
    }

    pub fn env_pairs(&self) -> Vec<(String, Zeroizing<String>)> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .values
            .iter()
            .filter(|(k, _)| !k.starts_with("INTERNAL_"))
            .map(|(k, v)| (k.clone(), Zeroizing::new(v.clone())))
            .collect()
    }
}

impl Drop for SecretVault {
    fn drop(&mut self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        for value in guard.values.values_mut() {
            value.zeroize();
        }
    }
}
