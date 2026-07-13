pub const TELEGRAM_TEXT_LIMIT: usize = 4096;

pub fn split_message(text: &str, limit: usize) -> Vec<String> {
    let cap = limit.max(64);
    let mut parts = Vec::new();
    let mut rest = text.trim();
    while rest.chars().count() > cap {
        let cut = find_cut_byte_index(rest, cap);
        let head = rest[..cut].trim_end();
        if !head.is_empty() {
            parts.push(head.to_string());
        }
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        parts.push(rest.to_string());
    }
    parts
}

fn find_cut_byte_index(text: &str, max_chars: usize) -> usize {
    let mut byte_limit = text.len();
    for (idx, (pos, _)) in text.char_indices().enumerate() {
        if idx == max_chars {
            byte_limit = pos;
            break;
        }
    }
    let slice = &text[..byte_limit];
    for sep in ["\n\n", "\n", " "] {
        if let Some(pos) = slice.rfind(sep)
            && pos > byte_limit / 3
        {
            return pos + sep.len();
        }
    }
    byte_limit
}
