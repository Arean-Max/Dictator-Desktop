pub mod client;
pub mod format;
pub mod pairing;
pub mod rules;

pub use client::{BotCallback, BotIdentity, BotUpdate, TelegramBotClient};
pub use format::{split_message, TELEGRAM_TEXT_LIMIT};
pub use pairing::{BotOwner, BotPairing, PairingOutcome};
pub use rules::{classify_intake, safe_attachment_name, BotMessageMeta, IntakeDecision};
