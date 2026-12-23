use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const VOCAB_MAX_LINES: usize = 300;
pub const VOCAB_MAX_LENGTH: usize = 100;
pub const VOCAB_MAX_WORDS: usize = 5;
pub const VOCAB_MAX_HINTS: usize = 100;
pub const GLOSSARY_MAX_CHARS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictationTerm {
    pub written: String,
    #[serde(default)]
    pub heard: Vec<String>,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub added_secs: Option<u64>,
}

fn default_source() -> String {
    "manual".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocabRejection {
    Lines,
    Length,
    Words,
    Empty,
    Duplicate,
    Chain,
    Nested,
    Overlap,
    Conflict,
    Arrows,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedVocabLine {
    pub line: String,
    pub reason: VocabRejection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VocabPair {
    heard: String,
    written: String,
    heard_key: String,
    written_key: String,
    heard_words: Vec<String>,
    written_words: Vec<String>,
}

struct WordTokenIndex {
    buckets: BTreeMap<String, Vec<usize>>,
    items: Vec<Vec<String>>,
}

impl WordTokenIndex {
    fn new() -> Self {
        Self {
            buckets: BTreeMap::new(),
            items: Vec::new(),
        }
    }

    fn insert(&mut self, words: Vec<String>) {
        let id = self.items.len();
        for w in &words {
            self.buckets.entry(w.clone()).or_default().push(id);
        }
        self.items.push(words);
    }

    fn matches_any<F>(&self, words: &[String], mut pred: F) -> bool
    where
        F: FnMut(usize, &[String]) -> bool,
    {
        if self.items.is_empty() || words.is_empty() {
            return false;
        }
        let mut visited = vec![false; self.items.len()];
        for w in words {
            if let Some(ids) = self.buckets.get(w) {
                for &id in ids {
                    if !visited[id] {
                        visited[id] = true;
                        if pred(id, &self.items[id]) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

pub fn accept_cleanup_digit_guard(original: &str, cleaned: &str) -> String {
    let before = extract_digit_groups(original);
    if before.is_empty() {
        return cleaned.to_string();
    }
    let after = extract_digit_groups(cleaned);
    if after.is_empty() || before == after {
        cleaned.to_string()
    } else {
        original.to_string()
    }
}

fn extract_digit_groups(text: &str) -> Vec<String> {
    let mut groups = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_numeric() {
            cur.push(ch);
        } else if !cur.is_empty() {
            groups.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        groups.push(cur);
    }
    groups
}

#[derive(Debug, Clone, Default)]
pub struct DictationVocabulary {
    pub terms: Vec<String>,
    pub hints: Vec<String>,
    pub rejected: Vec<RejectedVocabLine>,
    pairs: Vec<VocabPair>,
    table: BTreeMap<String, Option<String>>,
}

impl DictationVocabulary {
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.pairs.is_empty()
    }

    pub fn parse_lines(raw: &str, now_secs: u64) -> (Vec<DictationTerm>, Vec<RejectedVocabLine>) {
        let mut entries = Vec::new();
        let mut rejected = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((pos, len)) = find_arrow(trimmed) {
                let heard = trimmed[..pos].trim();
                let after = &trimmed[pos + len..];
                let written = after.trim();
                if heard.is_empty() || written.is_empty() {
                    rejected.push(RejectedVocabLine {
                        line: trimmed.into(),
                        reason: VocabRejection::Empty,
                    });
                } else if find_arrow(written).is_some() {
                    rejected.push(RejectedVocabLine {
                        line: trimmed.into(),
                        reason: VocabRejection::Arrows,
                    });
                } else {
                    entries.push(DictationTerm {
                        written: written.into(),
                        heard: vec![heard.into()],
                        source: "manual".into(),
                        added_secs: Some(now_secs),
                    });
                }
            } else {
                entries.push(DictationTerm {
                    written: trimmed.into(),
                    heard: Vec::new(),
                    source: "manual".into(),
                    added_secs: Some(now_secs),
                });
            }
        }
        (entries, rejected)
    }

    pub fn render_lines(entries: &[DictationTerm]) -> String {
        let mut lines = Vec::new();
        for entry in entries {
            let clean: Vec<&str> = entry
                .heard
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if clean.is_empty() {
                lines.push(entry.written.clone());
            } else {
                for h in clean {
                    lines.push(format!("{h} -> {}", entry.written));
                }
            }
        }
        lines.join("\n")
    }

    pub fn compile(entries: &[DictationTerm], pre_rejected: Vec<RejectedVocabLine>) -> Self {
        let mut rejected = pre_rejected;
        let mut raw_items: Vec<(Option<String>, String)> = Vec::new();
        for e in entries {
            if e.heard.is_empty() {
                raw_items.push((None, e.written.clone()));
            } else {
                for h in &e.heard {
                    raw_items.push((Some(h.clone()), e.written.clone()));
                }
            }
        }

        let mut terms = Vec::new();
        let mut candidate_pairs = Vec::new();
        for (idx, (heard_opt, written)) in raw_items.into_iter().enumerate() {
            let label = heard_opt.as_deref().unwrap_or(&written);
            if idx >= VOCAB_MAX_LINES {
                rejected.push(RejectedVocabLine {
                    line: label.into(),
                    reason: VocabRejection::Lines,
                });
                continue;
            }
            if label.chars().count() > VOCAB_MAX_LENGTH || written.chars().count() > VOCAB_MAX_LENGTH {
                rejected.push(RejectedVocabLine {
                    line: label.into(),
                    reason: VocabRejection::Length,
                });
                continue;
            }
            let w_key = norm_key(&written);
            let l_key = norm_key(label);
            if w_key.is_empty() || l_key.is_empty() {
                rejected.push(RejectedVocabLine {
                    line: label.into(),
                    reason: VocabRejection::Empty,
                });
                continue;
            }
            if let Some(heard) = heard_opt {
                let h_words = key_words(&heard);
                let w_words = key_words(&written);
                if h_words.len() > VOCAB_MAX_WORDS || w_words.len() > VOCAB_MAX_WORDS {
                    rejected.push(RejectedVocabLine {
                        line: heard,
                        reason: VocabRejection::Words,
                    });
                    continue;
                }
                candidate_pairs.push(VocabPair {
                    heard_key: l_key,
                    written_key: w_key,
                    heard,
                    written,
                    heard_words: h_words,
                    written_words: w_words,
                });
            } else {
                if key_words(&written).len() > VOCAB_MAX_WORDS {
                    rejected.push(RejectedVocabLine {
                        line: written,
                        reason: VocabRejection::Words,
                    });
                    continue;
                }
                terms.push(written);
            }
        }

        let mut seen_heard = BTreeSet::new();
        let mut deduped = Vec::new();
        for p in candidate_pairs {
            if !seen_heard.insert(p.heard_key.clone()) {
                rejected.push(RejectedVocabLine {
                    line: p.heard,
                    reason: VocabRejection::Duplicate,
                });
                continue;
            }
            deduped.push(p);
        }

        let mut by_written: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (idx, p) in deduped.iter().enumerate() {
            by_written.entry(p.written_key.clone()).or_default().push(idx);
        }
        let mut no_chains = Vec::new();
        for (idx, p) in deduped.iter().enumerate() {
            let chained = by_written.get(&p.heard_key).is_some_and(|list| {
                list.iter()
                    .any(|&other| other != idx && deduped[other].written_key != p.written_key)
            });
            if chained {
                rejected.push(RejectedVocabLine {
                    line: p.heard.clone(),
                    reason: VocabRejection::Chain,
                });
            } else {
                no_chains.push(p.clone());
            }
        }

        let mut written_index = WordTokenIndex::new();
        for p in &no_chains {
            written_index.insert(p.written_words.clone());
        }
        let mut no_nested = Vec::new();
        for (idx, p) in no_chains.iter().enumerate() {
            let mut query = p.heard_words.clone();
            query.extend(p.written_words.iter().cloned());
            let nested = written_index.matches_any(&query, |other_idx, other_written| {
                other_idx != idx
                    && no_chains[other_idx].written_key != no_chains[other_idx].heard_key
                    && contains_word_slice(other_written, &p.heard_words)
            });
            if nested {
                rejected.push(RejectedVocabLine {
                    line: p.heard.clone(),
                    reason: VocabRejection::Nested,
                });
            } else {
                no_nested.push(p.clone());
            }
        }

        let mut accepted_pairs: Vec<VocabPair> = Vec::new();
        let mut accepted_heard_index = WordTokenIndex::new();
        let mut accepted_phrase_index = WordTokenIndex::new();
        let mut spellings: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for p in no_nested {
            let self_overlap = has_self_overlap(&p.heard_words);
            let multi_spelling = spellings
                .get(&p.written_key)
                .is_some_and(|set| set.iter().any(|s| s != &p.written));
            let overlaps_prev = accepted_heard_index.matches_any(&p.heard_words, |_, prev_heard| {
                phrases_overlap(&p.heard_words, prev_heard)
            });
            if self_overlap || overlaps_prev {
                rejected.push(RejectedVocabLine {
                    line: p.heard,
                    reason: VocabRejection::Overlap,
                });
                continue;
            }
            if multi_spelling {
                rejected.push(RejectedVocabLine {
                    line: p.heard,
                    reason: VocabRejection::Conflict,
                });
                continue;
            }
            spellings
                .entry(p.written_key.clone())
                .or_default()
                .insert(p.written.clone());
            accepted_heard_index.insert(p.heard_words.clone());
            accepted_phrase_index.insert(p.heard_words.clone());
            accepted_phrase_index.insert(p.written_words.clone());
            accepted_pairs.push(p);
        }

        let mut kept_terms = Vec::new();
        for t in terms {
            let words = key_words(&t);
            let conflicts = accepted_phrase_index
                .matches_any(&words, |_, other| phrases_overlap(&words, other));
            if conflicts {
                rejected.push(RejectedVocabLine {
                    line: t,
                    reason: VocabRejection::Conflict,
                });
            } else {
                kept_terms.push(t);
            }
        }

        let mut hint_seen = BTreeSet::new();
        let mut hints = Vec::new();
        for cand in kept_terms
            .iter()
            .chain(accepted_pairs.iter().map(|p| &p.written))
        {
            if hints.len() >= VOCAB_MAX_HINTS {
                break;
            }
            let k = norm_key(cand);
            if hint_seen.insert(k) {
                hints.push(cand.clone());
            }
        }

        let mut table: BTreeMap<String, Option<String>> = BTreeMap::new();
        for t in &kept_terms {
            table.insert(norm_key(t), None);
        }
        for p in &accepted_pairs {
            table.insert(p.written_key.clone(), Some(p.written.clone()));
            table.insert(p.heard_key.clone(), Some(p.written.clone()));
        }

        Self {
            terms: kept_terms,
            hints,
            rejected,
            pairs: accepted_pairs,
            table,
        }
    }

    pub fn apply(&self, text: &str) -> String {
        if self.table.is_empty() || text.is_empty() {
            return text.to_string();
        }
        let spans = tokenize_word_spans(text);
        if spans.is_empty() {
            return text.to_string();
        }
        let max_len = self
            .table
            .keys()
            .map(|k| k.split(' ').count())
            .max()
            .unwrap_or(1)
            .min(VOCAB_MAX_WORDS);
        let mut out = String::with_capacity(text.len());
        let mut byte_cursor = 0usize;
        let mut wi = 0usize;
        while wi < spans.len() {
            let mut matched = None;
            let remaining = spans.len() - wi;
            for len in (1..=max_len.min(remaining)).rev() {
                if !spans_contiguous_whitespace(text, &spans[wi..wi + len]) {
                    continue;
                }
                let phrase = spans[wi..wi + len]
                    .iter()
                    .map(|s| s.lower.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if let Some(entry) = self.table.get(&phrase) {
                    matched = Some((len, entry.clone()));
                    break;
                }
            }
            if let Some((len, replacement_opt)) = matched {
                let start = spans[wi].start;
                let end = spans[wi + len - 1].end;
                out.push_str(&text[byte_cursor..start]);
                if let Some(mut rep) = replacement_opt {
                    let orig = &text[start..end];
                    let orig_cap = orig.chars().next().is_some_and(char::is_uppercase);
                    if orig_cap && rep == rep.to_lowercase() && at_sentence_start(&text[..start]) {
                        let mut chars = rep.chars();
                        if let Some(first) = chars.next() {
                            rep = format!("{}{}", first.to_uppercase(), chars.as_str());
                        }
                    }
                    out.push_str(&rep);
                } else {
                    out.push_str(&text[start..end]);
                }
                byte_cursor = end;
                wi += len;
            } else {
                wi += 1;
            }
        }
        out.push_str(&text[byte_cursor..]);
        out
    }

    pub fn format_cleanup_system_prompt(&self, base: &str) -> String {
        if self.hints.is_empty() {
            return base.to_string();
        }
        let mut total = 0usize;
        let mut quoted = Vec::new();
        for h in &self.hints {
            let collapsed = h.split_whitespace().collect::<Vec<_>>().join(" ");
            if collapsed.is_empty() {
                continue;
            }
            if let Ok(q) = serde_json::to_string(&collapsed) {
                if total + q.len() > GLOSSARY_MAX_CHARS {
                    break;
                }
                total += q.len();
                quoted.push(q);
            }
        }
        if quoted.is_empty() {
            return base.to_string();
        }
        format!(
            "{base}\nSpell these terms exactly like this when the transcript has a word that sounds like one of them: {}.",
            quoted.join(", ")
        )
    }
}

pub fn load_vocabulary_file(path: &Path) -> Result<Vec<DictationTerm>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

pub fn save_vocabulary_file(path: &Path, terms: &[DictationTerm]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_vec_pretty(terms).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

struct WordSpan {
    start: usize,
    end: usize,
    lower: String,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn tokenize_word_spans(text: &str) -> Vec<WordSpan> {
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    for (idx, ch) in text.char_indices() {
        if is_word_char(ch) {
            if start.is_none() {
                start = Some(idx);
            }
        } else if let Some(s) = start.take() {
            spans.push(WordSpan {
                start: s,
                end: idx,
                lower: text[s..idx].to_lowercase(),
            });
        }
    }
    if let Some(s) = start {
        spans.push(WordSpan {
            start: s,
            end: text.len(),
            lower: text[s..].to_lowercase(),
        });
    }
    spans
}

fn spans_contiguous_whitespace(text: &str, group: &[WordSpan]) -> bool {
    for pair in group.windows(2) {
        let gap = &text[pair[0].end..pair[1].start];
        if !gap.chars().all(|c| c == ' ' || c == '\t') {
            return false;
        }
    }
    true
}

fn at_sentence_start(prefix: &str) -> bool {
    let trimmed = prefix.trim_end_matches([' ', '\t']);
    trimmed.is_empty() || trimmed.ends_with(['.', '!', '?', '\n'])
}

fn find_arrow(line: &str) -> Option<(usize, usize)> {
    let a = line.find("->").map(|p| (p, 2));
    let b = line.find('\u{2192}').map(|p| (p, '\u{2192}'.len_utf8()));
    match (a, b) {
        (Some(x), Some(y)) => Some(if x.0 <= y.0 { x } else { y }),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn norm_key(s: &str) -> String {
    s.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn key_words(s: &str) -> Vec<String> {
    norm_key(s).split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn contains_word_slice(big: &[String], small: &[String]) -> bool {
    !small.is_empty()
        && small.len() <= big.len()
        && big.windows(small.len()).any(|w| w == small)
}

fn edges_overlap(a: &[String], b: &[String], max_k: usize) -> bool {
    let cap = max_k.min(a.len()).min(b.len());
    if cap == 0 {
        return false;
    }
    (1..=cap).any(|k| a[a.len() - k..] == b[..k] || a[..k] == b[b.len() - k..])
}

fn has_self_overlap(words: &[String]) -> bool {
    words.len() > 1 && edges_overlap(words, words, words.len() - 1)
}

fn phrases_overlap(a: &[String], b: &[String]) -> bool {
    let cap = a.len().min(b.len()).saturating_sub(1);
    edges_overlap(a, b, cap) || (a != b && contains_word_slice(a, b)) || (a != b && contains_word_slice(b, a))
}
