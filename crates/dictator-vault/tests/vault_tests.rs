use std::time::{SystemTime, UNIX_EPOCH};

use dictator_vault::SecretVault;

#[test]
fn vault_encrypts_reopens_and_redacts() {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-vault-test-{ts}"));
    let file = dir.join("vault.enc");
    {
        let vault = SecretVault::open(file.clone(), b"master-pass".to_vec()).unwrap();
        assert!(!SecretVault::is_valid_name("bad-name"));
        assert!(SecretVault::is_valid_name("OPENAI_KEY"));
        vault.set("OPENAI_KEY", "sk-test\"123456").unwrap();
        let redacted = vault.redact_str("Authorization: Bearer sk-test\"123456");
        assert_eq!(redacted, "Authorization: Bearer [secret OPENAI_KEY]");
        let json_escaped = vault.redact_str(r#"{"k":"sk-test\"123456"}"#);
        assert_eq!(json_escaped, r#"{"k":"[secret OPENAI_KEY]"}"#);
    }
    let reopened = SecretVault::open(file.clone(), b"master-pass".to_vec()).unwrap();
    assert_eq!(reopened.get("OPENAI_KEY").unwrap().as_str(), "sk-test\"123456");
    assert!(SecretVault::open(file, b"wrong-pass".to_vec()).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
