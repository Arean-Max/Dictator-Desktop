use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct UsageCounter {
    inner: Mutex<(u64, u32)>,
}

impl UsageCounter {
    pub const UNLIMITED: u32 = 0;

    pub fn new() -> Self {
        Self { inner: Mutex::new((current_day(), 0)) }
    }

    pub fn record_or_reject(&self, limit: u32) -> bool {
        let day = current_day();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.0 != day {
            *guard = (day, 0);
        }
        if limit != Self::UNLIMITED && guard.1 >= limit {
            return false;
        }
        guard.1 += 1;
        true
    }

    pub fn used_today(&self) -> u32 {
        let day = current_day();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.0 != day {
            *guard = (day, 0);
        }
        guard.1
    }
}

impl Default for UsageCounter {
    fn default() -> Self {
        Self::new()
    }
}

fn current_day() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0)
}
