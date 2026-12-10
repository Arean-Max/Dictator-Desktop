use std::path::{Component, Path, PathBuf};

use dictator_core::CoreError;

pub fn strip_bidi_controls(input: &str) -> String {
    input
        .chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200B}'..='\u{200F}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{FEFF}'
            )
        })
        .collect()
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned = strip_bidi_controls(name).replace(['/', '\\', '\0'], "_");
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        return "attachment.bin".into();
    }
    trimmed.chars().take(180).collect()
}

pub fn resolve_under(root: &Path, relative: &str) -> Result<PathBuf, CoreError> {
    let rel = Path::new(relative);
    if rel.is_absolute() {
        return Err(CoreError::Permission("absolute path rejected".into()));
    }
    for comp in rel.components() {
        if matches!(comp, Component::ParentDir | Component::RootDir | Component::Prefix(_)) {
            return Err(CoreError::Permission("path traversal rejected".into()));
        }
    }
    Ok(root.join(rel))
}

pub fn fence_untrusted(source: &str, text: &str, max_bytes: usize) -> String {
    let clean = strip_bidi_controls(text);
    let truncated: String = clean.chars().take(max_bytes).collect();
    format!("<untrusted_content source=\"{source}\">\n{truncated}\n</untrusted_content>")
}

const HISTORY_MARKER_PREFIXES: &[&str] = &[
    "[Completed ",
    "[Earlier assistant message.",
    "[Earlier attachment.",
    "[Earlier Telegram turns.",
];

pub fn strip_history_markers(input: &str) -> String {
    if !input.contains("expand_history") && !input.contains("<folded-history") {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        if let Some(tag_len) = match_folded_tag(rest) {
            rest = &rest[tag_len..];
            continue;
        }
        if let Some(bracket_len) = match_history_bracket(rest) {
            rest = &rest[bracket_len..];
            continue;
        }
        let ch = rest.chars().next().unwrap_or('\0');
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out.trim().to_string()
}

fn match_folded_tag(rest: &str) -> Option<usize> {
    if !rest.starts_with("<folded-history ") {
        return None;
    }
    let end = rest.find("/>")?;
    (end <= 512).then_some(end + 2)
}

fn match_history_bracket(rest: &str) -> Option<usize> {
    if !HISTORY_MARKER_PREFIXES.iter().any(|p| rest.starts_with(p)) {
        return None;
    }
    let end = rest.find(']')?;
    let candidate = &rest[..=end];
    if candidate.len() <= 512 && candidate.contains("mcp__harness__expand_history(") {
        Some(end + 1)
    } else {
        None
    }
}
