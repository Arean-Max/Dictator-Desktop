use std::path::{Path, PathBuf};

use dictator_core::CoreError;
use serde::{Deserialize, Serialize};

use crate::hf::estimate_ram_mb;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModelFile {
    pub id: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub estimated_ram_mb: u64,
    pub is_speech: bool,
}

pub fn scan_local_models(root: &Path) -> Result<Vec<LocalModelFile>, CoreError> {
    let mut found = Vec::new();
    if !root.exists() {
        return Ok(found);
    }
    collect_recursive(root, &mut found)?;
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

fn collect_recursive(dir: &Path, out: &mut Vec<LocalModelFile>) -> Result<(), CoreError> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_recursive(&path, out)?;
            continue;
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        let is_gguf = ext.eq_ignore_ascii_case("gguf");
        let is_speech = ext.eq_ignore_ascii_case("bin")
            && path.file_name().and_then(|s| s.to_str()).is_some_and(|n| n.contains("ggml"));
        if !is_gguf && !is_speech {
            continue;
        }
        let size_bytes = entry.metadata()?.len();
        let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model").to_string();
        out.push(LocalModelFile {
            id,
            path,
            size_bytes,
            estimated_ram_mb: estimate_ram_mb(size_bytes),
            is_speech,
        });
    }
    Ok(())
}
