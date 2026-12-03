use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HfModelPreset {
    pub id: &'static str,
    pub repo_id: &'static str,
    pub filename: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    pub min_ram_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HfRepoSummary {
    pub id: String,
    pub downloads: u64,
    pub likes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HfModelFile {
    pub rfilename: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

pub fn estimate_ram_mb(file_bytes: u64) -> u64 {
    let base_mb = file_bytes / (1024 * 1024);
    (base_mb * 12) / 10 + 384
}

pub fn curated_presets() -> Vec<HfModelPreset> {
    vec![
        HfModelPreset {
            id: "qwen3-4b",
            repo_id: "Qwen/Qwen3-4B-GGUF",
            filename: "Qwen3-4B-Q4_K_M.gguf",
            label: "Qwen 3 4B (Fast Local)",
            kind: "chat",
            min_ram_mb: 3400,
        },
        HfModelPreset {
            id: "llama3.2-3b",
            repo_id: "bartowski/Llama-3.2-3B-Instruct-GGUF",
            filename: "Llama-3.2-3B-Instruct-Q4_K_M.gguf",
            label: "Llama 3.2 3B Instruct",
            kind: "chat",
            min_ram_mb: 2600,
        },
        HfModelPreset {
            id: "whisper-tiny",
            repo_id: "ggerganov/whisper.cpp",
            filename: "ggml-tiny.bin",
            label: "Whisper Tiny (Voice)",
            kind: "speech",
            min_ram_mb: 220,
        },
    ]
}
