use std::path::{Path, PathBuf};
use std::time::Duration;

use dictator_core::CoreError;
use dictator_guard::sanitize::resolve_under;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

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

#[derive(Deserialize)]
struct ApiRepo {
    id: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    likes: u64,
    #[serde(default)]
    siblings: Vec<ApiSibling>,
}

#[derive(Deserialize)]
struct ApiSibling {
    rfilename: String,
    size: Option<u64>,
    lfs: Option<ApiLfs>,
}

#[derive(Deserialize)]
struct ApiLfs {
    sha256: Option<String>,
    size: Option<u64>,
}

pub struct HfClient {
    http: reqwest::Client,
}

impl HfClient {
    pub fn new() -> Result<Self, CoreError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(Self { http })
    }

    pub async fn search_gguf(&self, query: &str, limit: usize, token: Option<&str>) -> Result<Vec<HfRepoSummary>, CoreError> {
        let mut req = self.http.get("https://huggingface.co/api/models").query(&[
            ("search", query),
            ("filter", "gguf"),
            ("sort", "downloads"),
            ("direction", "-1"),
            ("limit", &limit.clamp(1, 25).to_string()),
        ]);
        if let Some(t) = token.filter(|s| !s.is_empty()) {
            req = req.bearer_auth(t);
        }
        let repos: Vec<ApiRepo> = req
            .send()
            .await
            .map_err(|e| CoreError::Io(e.to_string()))?
            .error_for_status()
            .map_err(|e| CoreError::Io(e.to_string()))?
            .json()
            .await
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(repos
            .into_iter()
            .map(|r| HfRepoSummary { id: r.id, downloads: r.downloads, likes: r.likes })
            .collect())
    }

    pub async fn list_gguf_files(&self, repo_id: &str, token: Option<&str>) -> Result<Vec<HfModelFile>, CoreError> {
        validate_repo_id(repo_id)?;
        let url = format!("https://huggingface.co/api/models/{repo_id}?blobs=true");
        let mut req = self.http.get(url);
        if let Some(t) = token.filter(|s| !s.is_empty()) {
            req = req.bearer_auth(t);
        }
        let repo: ApiRepo = req
            .send()
            .await
            .map_err(|e| CoreError::Io(e.to_string()))?
            .error_for_status()
            .map_err(|e| CoreError::Io(e.to_string()))?
            .json()
            .await
            .map_err(|e| CoreError::Io(e.to_string()))?;
        Ok(repo
            .siblings
            .into_iter()
            .filter(|s| s.rfilename.ends_with(".gguf") || s.rfilename.ends_with(".bin"))
            .map(|s| HfModelFile {
                rfilename: s.rfilename,
                size: s.lfs.as_ref().and_then(|l| l.size).or(s.size),
                sha256: s.lfs.and_then(|l| l.sha256),
            })
            .collect())
    }

    pub async fn download_file<F>(
        &self,
        repo_id: &str,
        filename: &str,
        dest_dir: &Path,
        expected_sha256: Option<&str>,
        token: Option<&str>,
        mut on_progress: F,
    ) -> Result<PathBuf, CoreError>
    where
        F: FnMut(u64, Option<u64>),
    {
        validate_repo_id(repo_id)?;
        let safe_target = resolve_under(dest_dir, filename)?;
        if let Some(parent) = safe_target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let url = format!("https://huggingface.co/{repo_id}/resolve/main/{filename}?download=true");
        let mut req = self.http.get(url);
        if let Some(t) = token.filter(|s| !s.is_empty()) {
            req = req.bearer_auth(t);
        }
        let mut resp = req
            .send()
            .await
            .map_err(|e| CoreError::Io(e.to_string()))?
            .error_for_status()
            .map_err(|e| CoreError::Io(e.to_string()))?;
        let total = resp.content_length();
        let part_path = safe_target.with_extension("part");
        let mut file = tokio::fs::File::create(&part_path).await?;
        let mut hasher = Sha256::new();
        let mut downloaded = 0u64;
        while let Some(chunk) = resp.chunk().await.map_err(|e| CoreError::Io(e.to_string()))? {
            file.write_all(&chunk).await?;
            hasher.update(&chunk);
            downloaded += chunk.len() as u64;
            on_progress(downloaded, total);
        }
        file.flush().await?;
        drop(file);
        if let Some(expected) = expected_sha256 {
            let actual = hex_lower(&hasher.finalize());
            if !actual.eq_ignore_ascii_case(expected) {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(CoreError::Permission("sha256 mismatch on downloaded model".into()));
            }
        }
        tokio::fs::rename(&part_path, &safe_target).await?;
        Ok(safe_target)
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn validate_repo_id(repo_id: &str) -> Result<(), CoreError> {
    let Some((owner, name)) = repo_id.split_once('/') else {
        return Err(CoreError::InvalidInput("repo id must be owner/model".into()));
    };
    let valid_part = |p: &str| {
        !p.is_empty()
            && !p.contains("..")
            && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    if !valid_part(owner) || !valid_part(name) {
        return Err(CoreError::InvalidInput("invalid Hugging Face repo id".into()));
    }
    Ok(())
}

