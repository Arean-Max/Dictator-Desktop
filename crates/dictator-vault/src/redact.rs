use std::collections::BTreeMap;

pub const MIN_REDACTED_LEN: usize = 6;

#[derive(Debug, Clone)]
pub struct SecretPattern {
    pub name: String,
    pub needles: Vec<String>,
}

pub fn build_patterns(values: &BTreeMap<String, String>) -> Vec<SecretPattern> {
    let mut entries: Vec<_> = values
        .iter()
        .filter(|(_, v)| v.len() >= MIN_REDACTED_LEN)
        .collect();
    entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    entries
        .into_iter()
        .map(|(name, value)| SecretPattern {
            name: name.clone(),
            needles: json_variants(value),
        })
        .collect()
}

pub fn redact_str(patterns: &[SecretPattern], input: &str) -> String {
    let mut out = input.to_string();
    for pat in patterns {
        let label = format!("[secret {}]", pat.name);
        for needle in &pat.needles {
            if out.contains(needle.as_str()) {
                out = out.replace(needle.as_str(), &label);
            }
        }
    }
    out
}

fn json_variants(value: &str) -> Vec<String> {
    let mut out = vec![value.to_string()];
    if let Ok(encoded) = serde_json::to_string(value)
        && encoded.len() >= 2
    {
        let inner = &encoded[1..encoded.len() - 1];
        if !out.iter().any(|existing| existing == inner) {
            out.push(inner.to_string());
        }
    }
    out
}
