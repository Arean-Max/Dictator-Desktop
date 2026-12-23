use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::{AppPaths, HarnessConfig, Journal, LayoutMetrics, MonoPalette, UsageCounter};

#[test]
fn config_roundtrip_and_usage_quota() {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("dictator-core-test-{ts}"));
    let paths = AppPaths::from_roots(root.join("cfg"), root.join("data"), root.join("cache"));
    paths.ensure_dirs().unwrap();
    let mut cfg = HarnessConfig::default();
    cfg.provider = "huggingface-local".into();
    cfg.daily_limit = 2;
    cfg.save(&paths.config_file()).unwrap();
    let loaded = HarnessConfig::load(&paths.config_file()).unwrap();
    assert_eq!(loaded.provider, "huggingface-local");
    assert!(!loaded.internet_access);
    let counter = UsageCounter::new();
    assert!(counter.record_or_reject(2));
    assert!(counter.record_or_reject(2));
    assert!(!counter.record_or_reject(2));
    assert!(counter.record_activity_event("telegram", "dm\nping", 1_000));
    assert!(!counter.record_activity_event("telegram", "dm ping", 1_030));
    counter.clear_at(2_000);
    assert_eq!(counter.used_today(), 0);
    assert!(!counter.record_activity_event("telegram", "delayed", 1_999));
    assert!(counter.record_activity_event("telegram", "fresh", 2_005));
    let journal = Journal::new(Some(paths.journal_file()));
    journal.set_redactor(Arc::new(|s| s.replace("secret_123", "[secret]")));
    journal.log("llm", "key=secret_123");
    assert_eq!(journal.snapshot().len(), 1);
    assert!(journal.snapshot()[0].ends_with("[llm] key=[secret]"));
    assert_eq!(LayoutMetrics::SIDEBAR_WIDTH, 220.0);
    assert!(MonoPalette::DARK.dark && !MonoPalette::LIGHT.dark);
    let _ = std::fs::remove_dir_all(root);
}
