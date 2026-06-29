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
