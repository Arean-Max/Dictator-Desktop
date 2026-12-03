use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

pub const MAX_OUTPUT_CHARS: usize = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SandboxBackend {
    Bubblewrap,
    Podman,
    Docker,
    Process,
}

#[derive(Debug, Clone)]
pub struct SandboxSpec {
    pub program: String,
    pub args: Vec<String>,
    pub workspace: PathBuf,
    pub internet_access: bool,
    pub memory_mb: u32,
    pub timeout_secs: u64,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

pub fn detect_backend() -> SandboxBackend {
    if cfg!(target_os = "linux") && has_bin("bwrap") {
        return SandboxBackend::Bubblewrap;
    }
    if has_bin("podman") {
        return SandboxBackend::Podman;
    }
    if has_bin("docker") {
        return SandboxBackend::Docker;
    }
    SandboxBackend::Process
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars).collect();
    format!("{prefix}\n[truncated {} chars]", count - max_chars)
}

fn has_bin(name: &str) -> bool {
    Command::new(name).arg("--version").output().is_ok_and(|o| o.status.success())
}
