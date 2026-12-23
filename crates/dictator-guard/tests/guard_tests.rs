use std::path::Path;

use dictator_guard::sanitize::{
    resolve_under, sanitize_filename, strip_media_lines, write_unique_file,
};
use dictator_guard::ssrf::{is_local_ai_endpoint, validate_public_url};
use dictator_guard::{ActionRule, InjectionGuard, RememberedAnswers, TelegramPolicy};

#[test]
fn guard_blocks_spoofing_ssrf_and_exfiltration() {
    assert_eq!(sanitize_filename("report\u{202E}cod.exe"), "reportcod.exe");
    assert!(resolve_under(Path::new("/work"), "../etc/passwd").is_err());
    assert!(validate_public_url("http://169.254.169.254/latest").is_err());
    assert!(validate_public_url("http://127.0.0.1:8080").is_err());
    assert!(is_local_ai_endpoint("http://127.0.0.1:11434/v1"));

    let mut policy = TelegramPolicy { enabled: true, full_access: true, ..Default::default() };
    assert_eq!(policy.evaluate("777000", "read_messages", false), ActionRule::Never);
    assert_eq!(policy.evaluate("secret:1", "read_messages", false), ActionRule::Never);
    policy.actions.insert("send_message".into(), ActionRule::Allow);
    assert_eq!(policy.evaluate("123", "send_message", true), ActionRule::Ask);

    let mut remembered = RememberedAnswers::default();
    remembered.set("web", "api.github.com", true);
    assert_eq!(remembered.lookup("web", "api.github.com", true), None);

    let mut guard = InjectionGuard::default();
    guard.mark_private("s1");
    guard.mark_outside("s1");
    assert!(guard.requires_egress_approval("s1", "evil.example"));
    guard.grant_host("s1", "api.github.com");
    assert!(!guard.requires_egress_approval("s1", "api.github.com"));

    let msg = "Here is the report\nMEDIA: /tmp/out/report.pdf\n  `MEDIA: ~/notes/todo.txt`\nDone.";
    let (clean, paths) = strip_media_lines(msg);
    assert_eq!(clean, "Here is the report\nDone.");
    assert_eq!(paths, vec!["/tmp/out/report.pdf", "~/notes/todo.txt"]);

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-guard-uniq-{ts}"));
    let p1 = write_unique_file(&dir, "photo.png", b"first").unwrap();
    let p2 = write_unique_file(&dir, "photo.png", b"second").unwrap();
    assert_ne!(p1, p2);
    assert_eq!(std::fs::read(&p1).unwrap(), b"first");
    assert_eq!(std::fs::read(&p2).unwrap(), b"second");
    let _ = std::fs::remove_dir_all(&dir);
}
