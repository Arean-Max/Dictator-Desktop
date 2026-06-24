use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use dictator_core::CoreError;
use zeroize::Zeroizing;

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
}
