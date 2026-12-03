pub mod pairing;
pub mod rules;

pub use pairing::{BotOwner, BotPairing, PairingOutcome};
pub use rules::{classify_intake, safe_attachment_name, BotMessageMeta, IntakeDecision};
