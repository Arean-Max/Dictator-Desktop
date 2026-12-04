pub mod client;
pub mod format;
pub mod pairing;
pub mod rules;

pub use client::{parse_update, BotCallback, BotIdentity, BotUpdate, TelegramBotClient};
pub use format::{split_message, TELEGRAM_TEXT_LIMIT};
pub use pairing::{BotOwner, BotPairing, PairingOutcome};
pub use rules::{
    classify_intake, classify_intake_scoped, conversation_key, is_stop_command,
    safe_attachment_name, BotMessageMeta, IntakeDecision,
};
