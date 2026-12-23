use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictationHistoryEntry {
    pub text: String,
    pub timestamp_secs: u64,
}

#[derive(Debug, Clone)]
pub struct DictationHistory {
    entries: VecDeque<DictationHistoryEntry>,
    limit: usize,
}

impl Default for DictationHistory {
    fn default() -> Self {
        Self::new(1)
    }
}

impl DictationHistory {
    pub fn new(limit: u8) -> Self {
        Self {
            entries: VecDeque::new(),
            limit: (limit as usize).min(10),
        }
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    pub fn set_limit(&mut self, limit: u8) {
        self.limit = (limit as usize).min(10);
        while self.entries.len() > self.limit {
            self.entries.pop_back();
        }
    }

    pub fn record(&mut self, text: &str, timestamp_secs: u64) {
        if self.limit == 0 || text.trim().is_empty() {
            return;
        }
        self.entries.push_front(DictationHistoryEntry {
            text: text.to_string(),
            timestamp_secs,
        });
        while self.entries.len() > self.limit {
            self.entries.pop_back();
        }
    }

    pub fn entries(&self) -> Vec<&DictationHistoryEntry> {
        self.entries.iter().collect()
    }

    pub fn latest(&self) -> Option<&str> {
        self.entries.front().map(|e| e.text.as_str())
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhisperModelPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub filename: &'static str,
    pub size_mb: u32,
    pub timeout_multiplier: u32,
}

pub fn curated_whisper_models() -> &'static [WhisperModelPreset] {
    &[
        WhisperModelPreset {
            id: "tiny",
            label: "Whisper Tiny",
            filename: "ggml-tiny.bin",
            size_mb: 78,
            timeout_multiplier: 1,
        },
        WhisperModelPreset {
            id: "base",
            label: "Whisper Base",
            filename: "ggml-base.bin",
            size_mb: 148,
            timeout_multiplier: 1,
        },
        WhisperModelPreset {
            id: "small",
            label: "Whisper Small",
            filename: "ggml-small.bin",
            size_mb: 488,
            timeout_multiplier: 2,
        },
        WhisperModelPreset {
            id: "medium",
            label: "Whisper Medium",
            filename: "ggml-medium.bin",
            size_mb: 1533,
            timeout_multiplier: 3,
        },
        WhisperModelPreset {
            id: "large-v3-turbo",
            label: "Whisper Large v3 Turbo",
            filename: "ggml-large-v3-turbo.bin",
            size_mb: 1624,
            timeout_multiplier: 3,
        },
        WhisperModelPreset {
            id: "large-v3",
            label: "Whisper Large v3",
            filename: "ggml-large-v3.bin",
            size_mb: 3095,
            timeout_multiplier: 4,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhisperLanguageOption {
    pub code: &'static str,
    pub label_en: &'static str,
    pub label_ru: &'static str,
}

pub fn curated_whisper_languages() -> &'static [WhisperLanguageOption] {
    &[
        WhisperLanguageOption { code: "auto", label_en: "Auto", label_ru: "Авто" },
        WhisperLanguageOption { code: "en", label_en: "English", label_ru: "English" },
        WhisperLanguageOption { code: "ru", label_en: "Russian", label_ru: "Русский" },
        WhisperLanguageOption { code: "uk", label_en: "Ukrainian", label_ru: "Українська" },
        WhisperLanguageOption { code: "es", label_en: "Spanish", label_ru: "Español" },
        WhisperLanguageOption { code: "de", label_en: "German", label_ru: "Deutsch" },
        WhisperLanguageOption { code: "fr", label_en: "French", label_ru: "Français" },
        WhisperLanguageOption { code: "it", label_en: "Italian", label_ru: "Italiano" },
        WhisperLanguageOption { code: "fa", label_en: "Persian", label_ru: "فارسی" },
    ]
}

pub fn normalize_whisper_lang_code(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "auto" {
        return "auto".into();
    }
    let primary = trimmed.split(['-', '_']).next().unwrap_or("auto");
    match primary {
        "nb" => "no".into(),
        "fil" => "tl".into(),
        "jv" => "jw".into(),
        other if (2..=3).contains(&other.len()) && other.bytes().all(|b| b.is_ascii_alphabetic()) => {
            other.into()
        }
        _ => "auto".into(),
    }
}

pub fn whisper_timeout_multiplier(model_name_or_path: &str) -> u64 {
    let lower = model_name_or_path.to_ascii_lowercase();
    if lower.contains("large-v3-turbo") || lower.contains("turbo") || lower.contains("medium") {
        3
    } else if lower.contains("large") {
        4
    } else if lower.contains("small") {
        2
    } else {
        1
    }
}

pub fn voice_message_timeout_secs(model_name_or_path: &str) -> u64 {
    (180 * whisper_timeout_multiplier(model_name_or_path)).min(540)
}

pub fn dictation_timeout_secs(samples: usize, model_name_or_path: &str) -> u64 {
    let base = (0.5 * (samples as f64) / 16_000.0).max(30.0);
    let mult = whisper_timeout_multiplier(model_name_or_path) as f64;
    (base * mult).ceil() as u64
}
