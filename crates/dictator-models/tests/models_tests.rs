use std::time::{SystemTime, UNIX_EPOCH};

use dictator_models::{curated_presets, estimate_ram_mb, scan_local_models, validate_repo_id, ModelProvider};

#[test]
fn providers_presets_and_scanner() {
    assert!(ModelProvider::by_id("ollama").unwrap().is_local);
    assert!(!ModelProvider::by_id("openrouter").unwrap().is_local);
    assert_eq!(
        ModelProvider::normalize_custom_url("http://127.0.0.1:11434/v1/chat/completions/").as_deref(),
        Some("http://127.0.0.1:11434/v1")
    );
    assert!(validate_repo_id("Qwen/Qwen3-4B-GGUF").is_ok());
    assert!(validate_repo_id("../etc/passwd").is_err());
    assert!(!curated_presets().is_empty());
    assert!(estimate_ram_mb(2_000 * 1024 * 1024) >= 2700);

    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-models-test-{ts}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("qwen3-4b.gguf"), vec![0u8; 64]).unwrap();
    std::fs::write(dir.join("ggml-tiny.bin"), vec![0u8; 32]).unwrap();
    let found = scan_local_models(&dir).unwrap();
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|m| m.is_speech));
    let _ = std::fs::remove_dir_all(dir);
}
