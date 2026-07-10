use rand::RngExt;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 8;
const CODE_TTL_SECS: u64 = 600;
const MAX_ATTEMPTS_PER_SENDER: usize = 5;
const MAX_ATTEMPTS_PER_CODE: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotOwner {
    pub user_id: i64,
    pub chat_id: i64,
    pub name: String,
    pub username: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingOutcome {
    Paired,
    Wrong,
    Malformed,
    Expired,
    NoCode,
    RateLimited,
}

#[derive(Debug, Default)]
pub struct BotPairing {
    code: Option<(String, u64, usize)>,
    pub burned: bool,
    sender_failures: std::collections::HashMap<i64, Vec<u64>>,
}

impl BotPairing {
    pub fn begin(&mut self, now_secs: u64) -> String {
        let mut rng = rand::rng();
        let value: String = (0..CODE_LEN)
            .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
            .collect();
        self.code = Some((value.clone(), now_secs + CODE_TTL_SECS, 0));
        self.burned = false;
        format!("{}-{}", &value[..4], &value[4..])
    }

    pub fn cancel(&mut self) {
        self.code = None;
        self.burned = false;
    }

    pub fn active_display(&self, now_secs: u64) -> Option<String> {
        let (val, exp, _) = self.code.as_ref()?;
        (now_secs < *exp).then(|| format!("{}-{}", &val[..4], &val[4..]))
    }

    pub fn attempt(&mut self, input: &str, sender_id: i64, now_secs: u64) -> PairingOutcome {
        self.sender_failures.retain(|_, list| {
            list.retain(|&ts| now_secs.saturating_sub(ts) < CODE_TTL_SECS);
            !list.is_empty()
        });
        if self.sender_failures.get(&sender_id).is_some_and(|v| v.len() >= MAX_ATTEMPTS_PER_SENDER) {
            return PairingOutcome::RateLimited;
        }
        let Some((expected, exp, failures)) = self.code.as_mut() else {
            return PairingOutcome::NoCode;
        };
        if now_secs >= *exp {
            self.code = None;
            return PairingOutcome::Expired;
        }
        let norm: String = input.chars().filter(|c| c.is_ascii_alphanumeric()).flat_map(char::to_uppercase).collect();
        if norm.len() != CODE_LEN || !norm.bytes().all(|b| ALPHABET.contains(&b)) {
            return PairingOutcome::Malformed;
        }
        if bool::from(norm.as_bytes().ct_eq(expected.as_bytes())) {
            self.code = None;
            self.sender_failures.remove(&sender_id);
            return PairingOutcome::Paired;
        }
        self.sender_failures.entry(sender_id).or_default().push(now_secs);
        *failures += 1;
        if *failures >= MAX_ATTEMPTS_PER_CODE {
            self.code = None;
            self.burned = true;
        }
        PairingOutcome::Wrong
    }
}
