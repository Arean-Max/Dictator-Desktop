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

pub fn strip_media_lines(input: &str) -> (String, Vec<String>) {
    let mut kept_lines = Vec::new();
    let mut paths = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        let inner = trimmed
            .strip_prefix('`')
            .and_then(|s| s.strip_suffix('`'))
            .unwrap_or(trimmed)
            .trim();
        if let Some(after) = inner.strip_prefix("MEDIA:") {
            let val = after.trim();
            if val.starts_with('/') || val.starts_with("~/") || val.starts_with("~\\") {
                paths.push(val.to_string());
                continue;
            }
        }
        kept_lines.push(line);
    }
    (kept_lines.join("\n").trim().to_string(), paths)
}

pub fn write_unique_file(dir: &Path, raw_name: &str, bytes: &[u8]) -> Result<PathBuf, CoreError> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let clean = sanitize_filename(raw_name);
    let p = Path::new(&clean);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("attachment");

    for counter in 0u32..10_000 {
        let suffix = if counter == 0 {
            String::new()
        } else {
            format!("-{counter}")
        };
        let tail = format!("{suffix}{ext}");
        let max_stem_bytes = 180usize.saturating_sub(tail.len());
        let short_stem: String = {
            let mut end = stem.len().min(max_stem_bytes);
            while !stem.is_char_boundary(end) {
                end -= 1;
            }
            if end == 0 {
                "file".into()
            } else {
                stem[..end].to_string()
            }
        };
        let candidate = dir.join(format!("{short_stem}{tail}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(candidate);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(CoreError::Io(err.to_string())),
        }
    }
    Err(CoreError::Io("unable to allocate unique attachment filename".into()))
}
