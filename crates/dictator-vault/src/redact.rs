use std::collections::{BTreeMap, BTreeSet};

pub const MIN_REDACTED_LEN: usize = 6;
const MIN_EMBEDDED_B64_LEN: usize = 8;

#[derive(Debug, Clone)]
pub struct SecretPattern {
    pub name: String,
    pub raw_bytes: Vec<u8>,
    pub needles: Vec<String>,
}

pub fn build_patterns(values: &BTreeMap<String, String>) -> Vec<SecretPattern> {
    let mut entries: Vec<_> = values
        .iter()
        .filter(|(_, v)| v.len() >= MIN_REDACTED_LEN)
        .collect();
    entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));
    entries
        .into_iter()
        .map(|(name, value)| SecretPattern {
            name: name.clone(),
            raw_bytes: value.as_bytes().to_vec(),
            needles: all_secret_needles(value),
        })
        .collect()
}

pub fn redact_str(patterns: &[SecretPattern], input: &str) -> String {
    if patterns.is_empty() || input.is_empty() {
        return input.to_string();
    }
    let has_percent = input.contains('%');
    let any_needle = patterns
        .iter()
        .any(|p| p.needles.iter().any(|n| input.contains(n.as_str())));
    if !has_percent && !any_needle {
        return input.to_string();
    }

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        let mut best: Option<(usize, &str)> = None;
        let rest = &input[idx..];
        for pat in patterns {
            for needle in &pat.needles {
                if rest.starts_with(needle.as_str()) {
                    let end = idx + needle.len();
                    if best.is_none_or(|(b_end, _)| end > b_end) {
                        best = Some((end, pat.name.as_str()));
                    }
                }
            }
            if has_percent && let Some(end) = match_percent_decoded(bytes, idx, &pat.raw_bytes) {
                if best.is_none_or(|(b_end, _)| end > b_end) {
                    best = Some((end, pat.name.as_str()));
                }
            }
        }
        if let Some((end, name)) = best {
            out.push_str("[secret ");
            out.push_str(name);
            out.push(']');
            idx = end;
        } else {
            let ch = input[idx..].chars().next().unwrap_or('\0');
            out.push(ch);
            idx += ch.len_utf8();
        }
    }
    out
}

fn match_percent_decoded(bytes: &[u8], start: usize, target: &[u8]) -> Option<usize> {
    if target.is_empty() || start >= bytes.len() {
        return None;
    }
    let mut cursor = start;
    for &expected in target {
        if cursor >= bytes.len() {
            return None;
        }
        if bytes[cursor] == b'%' && cursor + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[cursor + 1]), hex_val(bytes[cursor + 2])) {
                if (h << 4) | l == expected {
                    cursor += 3;
                    continue;
                }
                return None;
            }
        }
        if bytes[cursor] == expected || (expected == b' ' && bytes[cursor] == b'+') {
            cursor += 1;
        } else {
            return None;
        }
    }
    Some(cursor)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn all_secret_needles(value: &str) -> Vec<String> {
    let bytes = value.as_bytes();
    let mut set = BTreeSet::new();
    let mut add = |text: String| {
        if !text.is_empty() {
            set.insert(text);
        }
    };

    add(value.to_string());
    if let Ok(encoded) = serde_json::to_string(value)
        && encoded.len() >= 2
    {
        add(encoded[1..encoded.len() - 1].to_string());
    }
    add(value.replace('/', "\\/"));

    add(hex_encode(bytes, false));
    add(hex_encode(bytes, true));

    let std_b64 = base64_encode(bytes, false, true);
    let unpadded = base64_encode(bytes, false, false);
    for text in [std_b64, unpadded] {
        let url_safe = text.replace('+', "-").replace('/', "_");
        add(text);
        add(url_safe);
    }

    for dropped in 0..3 {
        if bytes.len() > dropped {
            let tail = &bytes[dropped..];
            let stable_len = (tail.len() / 3) * 4;
            if stable_len >= MIN_EMBEDDED_B64_LEN {
                let b64 = base64_encode(tail, false, true);
                let stable = &b64[..stable_len];
                add(stable.to_string());
                add(stable.replace('+', "-").replace('/', "_"));
            }
        }
    }

    for mode in [0u8, 1, 2] {
        for upper in [true, false] {
            let enc = percent_encode(bytes, mode, upper);
            let plus = enc.replace("%20", "+");
            add(enc);
            add(plus);
        }
    }

    let mut needles: Vec<String> = set.into_iter().collect();
    needles.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    needles
}

fn hex_encode(bytes: &[u8], upper: bool) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        if upper {
            out.push(hex_char(b >> 4, true));
            out.push(hex_char(b & 0x0f, true));
        } else {
            out.push(hex_char(b >> 4, false));
            out.push(hex_char(b & 0x0f, false));
        }
    }
    out
}

fn hex_char(n: u8, upper: bool) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        _ => ((if upper { b'A' } else { b'a' }) + (n - 10)) as char,
    }
}

fn percent_encode(bytes: &[u8], mode: u8, upper: bool) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        let is_uri_comp = is_unreserved || matches!(b, b'!' | b'*' | b'\'' | b'(' | b')');
        let keep = match mode {
            0 => is_unreserved,
            1 => is_uri_comp,
            _ => false,
        };
        if keep {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_char(b >> 4, upper));
            out.push(hex_char(b & 0x0f, upper));
        }
    }
    out
}

fn base64_encode(bytes: &[u8], url_safe: bool, padded: bool) -> String {
    const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let table = if url_safe { URL } else { STD };
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(table[((triple >> 18) & 0x3f) as usize] as char);
        out.push(table[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(table[((triple >> 6) & 0x3f) as usize] as char);
        } else if padded {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(table[(triple & 0x3f) as usize] as char);
        } else if padded {
            out.push('=');
        }
    }
    out
}