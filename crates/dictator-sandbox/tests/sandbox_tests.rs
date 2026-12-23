use std::time::{SystemTime, UNIX_EPOCH};

use dictator_sandbox::{
    host_memory_stats, list_workspace_dir, open_https_url, truncate_chars, ActivityEntry, MemoryKind,
    MemoryStore,
};

#[test]
fn sqlite_memory_activity_and_host_guards() {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-sandbox-test-{ts}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("note.txt"), b"ok").unwrap();

    let store = MemoryStore::open(&dir.join("state.db")).unwrap();
    let id = store.add_memory(MemoryKind::Preference, "Prefer local Qwen3", "user").unwrap();
    assert_eq!(store.list_memories(10).unwrap()[0].content, "Prefer local Qwen3");
    store.forget_memory(id).unwrap();
    assert!(store.list_memories(10).unwrap().is_empty());

    store.log_activity("send_message", "blocked", "secret chat").unwrap();
    let logs: Vec<ActivityEntry> = store.recent_activity(10).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].outcome, "blocked");

    let task_id = store.add_task("Call Anna", "today 17:00").unwrap();
    assert_eq!(store.list_tasks(false, 10).unwrap().len(), 1);
    store.complete_task(task_id).unwrap();
    assert!(store.list_tasks(false, 10).unwrap().is_empty());
    assert!(store.list_tasks(true, 10).unwrap()[0].done);

    store.add_memory(MemoryKind::Fact, "Uses Rust workspace daily", "chat").unwrap();
    store.add_memory(MemoryKind::Fact, "Do not trust empty strings", "chat").unwrap();
    assert!(store.search_memories("   ", 10).unwrap().is_empty());
    let rust_hits = store.search_memories("rust", 10).unwrap();
    assert_eq!(rust_hits.len(), 1);
    assert!(rust_hits[0].content.contains("Rust"));

    assert!(!store.forget_memory_checked(999_999).unwrap());
    let fact_id = rust_hits[0].id;
    assert!(store.forget_memory_checked(fact_id).unwrap());

    store.log_activity_at("telegram", "error", "timed out", 1000, 0).unwrap();
    store.log_activity_at("telegram", "error", "timed out", 1025, 0).unwrap();
    store.log_activity_at("telegram", "error", "delayed", 1900, 2000).unwrap();
    let recent = store.recent_activity(10).unwrap();
    assert_eq!(recent.iter().filter(|a| a.detail == "timed out").count(), 1);
    assert_eq!(recent.iter().filter(|a| a.detail == "delayed").count(), 0);

    assert!(open_https_url("http://example.com").is_err());
    assert!(open_https_url("https://169.254.169.254/").is_err());
    assert!(list_workspace_dir(&dir, "../etc").is_err());
    assert_eq!(list_workspace_dir(&dir, ".").unwrap(), vec!["note.txt", "state.db"]);
    assert!(truncate_chars("abcdef", 3).contains("[truncated 3 chars]"));
    assert!(host_memory_stats().total_mb > 0);
    let _ = std::fs::remove_dir_all(dir);
}
