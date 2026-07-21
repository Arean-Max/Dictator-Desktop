use std::path::Path;
use std::process::Command;

use dictator_core::CoreError;
use dictator_guard::sanitize::resolve_under;
use dictator_guard::ssrf::validate_public_url;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostStats {
    pub total_mb: u64,
    pub available_mb: u64,
}

pub fn open_https_url(url: &str) -> Result<(), CoreError> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control()) {
        return Err(CoreError::Permission("only clean https URLs may be opened".into()));
    }
    validate_public_url(url)?;
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open").arg(url).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn()?;
    }
    Ok(())
}

pub fn list_workspace_dir(root: &Path, relative: &str) -> Result<Vec<String>, CoreError> {
    let target = resolve_under(root, relative)?;
    let mut names = Vec::new();
    for entry in std::fs::read_dir(target)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            names.push(name.to_string());
        }
    }
    names.sort();
    Ok(names)
}

pub fn host_memory_stats() -> HostStats {
    #[cfg(target_os = "linux")]
    {
        if let Ok(raw) = std::fs::read_to_string("/proc/meminfo") {
            let mut total_kb = 0u64;
            let mut avail_kb = 0u64;
            for line in raw.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total_kb = parse_kb(rest);
                } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    avail_kb = parse_kb(rest);
                }
            }
            return HostStats { total_mb: total_kb / 1024, available_mb: avail_kb / 1024 };
        }
    }
    HostStats { total_mb: 0, available_mb: 0 }
}

#[cfg(target_os = "linux")]
fn parse_kb(rest: &str) -> u64 {
    rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0)
}
