use dictator_telegram::{
    classify_intake, safe_attachment_name, split_message, BotMessageMeta, BotOwner, BotPairing, IntakeDecision,
    PairingOutcome,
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
