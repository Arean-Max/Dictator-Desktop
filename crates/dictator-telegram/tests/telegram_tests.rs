use dictator_telegram::{
    classify_intake, parse_update, safe_attachment_name, split_message, BotMessageMeta, BotOwner,
    BotPairing, BotUpdate, IntakeDecision, PairingOutcome,
};

#[test]
fn pairing_and_intake_enforce_strict_owner_isolation() {
    let mut pairing = BotPairing::default();
    let code = pairing.begin(100);
    assert_eq!(code.len(), 9);
    assert_eq!(pairing.attempt("bad", 42, 105), PairingOutcome::Malformed);
    assert_eq!(pairing.attempt("ZZZZZZZZ", 42, 106), PairingOutcome::Wrong);
    assert_eq!(pairing.attempt(&code, 99, 110), PairingOutcome::Paired);
    assert_eq!(pairing.attempt(&code, 99, 111), PairingOutcome::NoCode);

    let owner = BotOwner { user_id: 99, chat_id: 99, name: "Alex".into(), username: None };
    let base = BotMessageMeta {
        update_id: 1,
        sender_id: 99,
        chat_id: 99,
        thread_id: None,
        chat_type: "private".into(),
        is_bot: false,
        is_edit: false,
        is_forward: false,
        is_via_bot: false,
        is_business: false,
        text: "status".into(),
        voice_file_id: None,
        sender_name: "Alex".into(),
        username: None,
    };
    assert_eq!(classify_intake(&base, Some(&owner)), IntakeDecision::OwnerText("status".into()));

    let mut group = base.clone();
    group.chat_type = "group".into();
    assert_eq!(classify_intake(&group, Some(&owner)), IntakeDecision::Ignore);

    let mut fwd = base.clone();
    fwd.is_forward = true;
    assert_eq!(classify_intake(&fwd, Some(&owner)), IntakeDecision::Ignore);

    assert_eq!(safe_attachment_name("a\u{202E}gpj.exe", 1024).as_deref(), Some("agpj.exe"));
    let long = format!("{}\n\n{}", "alpha ".repeat(10), "beta ".repeat(10));
    assert_eq!(split_message(&long, 70).len(), 2);
}

#[test]
fn service_messages_and_missing_message_callback_parse() {
    let forum_service = serde_json::json!({
        "update_id": 10,
        "message": {
            "message_id": 50,
            "from": { "id": 99, "is_bot": false, "first_name": "Alex" },
            "chat": { "id": -1001234567890i64, "type": "supergroup" },
            "forum_topic_created": { "name": "BuildLogs", "icon_color": 7322096 }
        }
    });
    assert!(parse_update(10, &forum_service).is_none());

    let pinned_service = serde_json::json!({
        "update_id": 11,
        "message": {
            "message_id": 51,
            "from": { "id": 99, "is_bot": false, "first_name": "Alex" },
            "chat": { "id": 99, "type": "private" },
            "pinned_message": { "message_id": 12 }
        }
    });
    assert!(parse_update(11, &pinned_service).is_none());

    let cb_without_message = serde_json::json!({
        "update_id": 12,
        "callback_query": {
            "id": "cbq-1",
            "from": { "id": 99, "is_bot": false, "first_name": "Alex" },
            "data": "y:t1"
        }
    });
    match parse_update(12, &cb_without_message) {
        Some(BotUpdate::Callback(cb)) => {
            assert_eq!(cb.sender_id, 99);
            assert_eq!(cb.chat_id, 0);
            assert_eq!(cb.message_id, 0);
            assert_eq!(cb.data, "y:t1");
        }
        _ => panic!("expected callback update"),
    }

    let topic_msg = serde_json::json!({
        "update_id": 13,
        "message": {
            "message_id": 52,
            "message_thread_id": 77,
            "from": { "id": 99, "is_bot": false, "first_name": "Alex" },
            "chat": { "id": 99, "type": "private" },
            "text": "hello"
        }
    });
    match parse_update(13, &topic_msg) {
        Some(BotUpdate::Message(m)) => {
            assert_eq!(m.thread_id, Some(77));
            assert_eq!(m.text, "hello");
        }
        _ => panic!("expected message update"),
    }
}
