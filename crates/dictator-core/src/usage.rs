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

pub fn gregorian_date(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64 + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn gregorian_today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    gregorian_date(secs)
}
