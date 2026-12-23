use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const REPEAT_WINDOW_SECS: u64 = 60;

struct UsageState {
    day: u64,
    count: u32,
    accept_from_secs: u64,
    recent_events: VecDeque<(u64, String, String)>,
}

pub struct UsageCounter {
    inner: Mutex<UsageState>,
}

impl UsageCounter {
    pub const UNLIMITED: u32 = 0;

    pub fn new() -> Self {
        Self {
            inner: Mutex::new(UsageState {
                day: current_day(),
                count: 0,
                accept_from_secs: 0,
                recent_events: VecDeque::new(),
            }),
        }
    }

    pub fn record_or_reject(&self, limit: u32) -> bool {
        let day = current_day();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.day != day {
            guard.day = day;
            guard.count = 0;
        }
        if limit != Self::UNLIMITED && guard.count >= limit {
            return false;
        }
        guard.count += 1;
        true
    }

    pub fn used_today(&self) -> u32 {
        let day = current_day();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.day != day {
            guard.day = day;
            guard.count = 0;
        }
        guard.count
    }

    pub fn clear_at(&self, now_secs: u64) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.day = now_secs / 86_400;
        guard.count = 0;
        guard.accept_from_secs = now_secs.saturating_add(1);
        guard.recent_events.clear();
    }

    pub fn accept_from_secs(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .accept_from_secs
    }

    pub fn record_activity_event(&self, kind: &str, name: &str, timestamp_secs: u64) -> bool {
        let clean_name = name.trim().replace('\n', " ");
        if clean_name.is_empty() {
            return false;
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if timestamp_secs < guard.accept_from_secs {
            return false;
        }
        while let Some((ts, _, _)) = guard.recent_events.front() {
            if timestamp_secs.saturating_sub(*ts) >= REPEAT_WINDOW_SECS {
                guard.recent_events.pop_front();
            } else {
                break;
            }
        }
        let dup = guard.recent_events.iter().rev().any(|(ts, k, n)| {
            ts.abs_diff(timestamp_secs) < REPEAT_WINDOW_SECS && k == kind && n == &clean_name
        });
        if dup {
            return false;
        }
        guard
            .recent_events
            .push_back((timestamp_secs, kind.to_string(), clean_name));
        true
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
