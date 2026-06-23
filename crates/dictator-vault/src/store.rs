use std::collections::BTreeMap;
use std::path::Path;

use dictator_core::CoreError;
use zeroize::Zeroizing;

use crate::crypto::{self, NONCE_LEN, SALT_LEN};

const MAGIC: &[u8; 4] = b"DVLT";
const VERSION: u8 = 1;
const MAX_VAULT_BYTES: u64 = 2_097_152;

pub fn load_map(path: &Path, passphrase: &[u8]) -> Result<BTreeMap<String, String>, CoreError> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let meta = std::fs::metadata(path)?;
    if meta.len() > MAX_VAULT_BYTES {
        return Err(CoreError::Config("vault file exceeds size limit".into()));
    }
    let raw = std::fs::read(path)?;
    if raw.len() < 5 + SALT_LEN + NONCE_LEN || &raw[..4] != MAGIC || raw[4] != VERSION {
        return Err(CoreError::Config("invalid vault envelope".into()));
    }
    let salt: [u8; SALT_LEN] = raw[5..5 + SALT_LEN].try_into().unwrap();
    let nonce: [u8; NONCE_LEN] = raw[5 + SALT_LEN..5 + SALT_LEN + NONCE_LEN].try_into().unwrap();
    let key = crypto::derive_key(passphrase, &salt)?;
    let pt = crypto::decrypt(&key, &nonce, &raw[5 + SALT_LEN + NONCE_LEN..])?;
    serde_json::from_slice(&pt).map_err(|e| CoreError::Config(e.to_string()))
}

pub fn save_map(path: &Path, passphrase: &[u8], map: &BTreeMap<String, String>) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let pt = Zeroizing::new(serde_json::to_vec(map).map_err(|e| CoreError::Config(e.to_string()))?);
    let salt = crypto::random_bytes::<SALT_LEN>();
    let key = crypto::derive_key(passphrase, &salt)?;
    let (nonce, ct) = crypto::encrypt(&key, &pt)?;
    let mut out = Vec::with_capacity(5 + SALT_LEN + NONCE_LEN + ct.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    let tmp = path.with_extension("enc.tmp");
    std::fs::write(&tmp, out)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}
