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
    #[cfg(target_os = "windows")]
    {
        return windows_memory_stats();
    }
    #[cfg(not(target_os = "windows"))]
    HostStats { total_mb: 0, available_mb: 0 }
}

#[cfg(target_os = "windows")]
fn windows_memory_stats() -> HostStats {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buf: *mut MemoryStatusEx) -> i32;
    }
    let mut st = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0, total_phys: 0, avail_phys: 0, total_page_file: 0,
        avail_page_file: 0, total_virtual: 0, avail_virtual: 0, avail_extended_virtual: 0,
    };
    if unsafe { GlobalMemoryStatusEx(&mut st) } != 0 {
        return HostStats { total_mb: st.total_phys / (1024 * 1024), available_mb: st.avail_phys / (1024 * 1024) };
    }
    HostStats { total_mb: 0, available_mb: 0 }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemMetrics {
    pub cpu_cores: usize,
    pub cpu_percent: u8,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub mem_percent: u8,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_percent: u8,
}

pub fn host_system_metrics(workspace: &Path) -> SystemMetrics {
    let mem = host_memory_stats();
    let mem_total_gb = mem.total_mb as f32 / 1024.0;
    let mem_used_mb = mem.total_mb.saturating_sub(mem.available_mb);
    let mem_used_gb = mem_used_mb as f32 / 1024.0;
    let mem_percent = if mem.total_mb > 0 {
        ((mem_used_mb * 100) / mem.total_mb).min(100) as u8
    } else {
        0
    };
    let cpu_cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let cpu_percent = sample_cpu_percent(cpu_cores);
    let (disk_used_gb, disk_total_gb, disk_percent) = sample_disk_usage(workspace);
    SystemMetrics {
        cpu_cores,
        cpu_percent,
        mem_used_gb,
        mem_total_gb,
        mem_percent,
        disk_used_gb,
        disk_total_gb,
        disk_percent,
    }
}

fn sample_cpu_percent(cores: usize) -> u8 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(raw) = std::fs::read_to_string("/proc/loadavg")
            && let Some(load1) = raw.split_whitespace().next().and_then(|s| s.parse::<f32>().ok())
        {
            return ((load1 / cores.max(1) as f32) * 100.0).clamp(1.0, 100.0).round() as u8;
        }
    }
    let _ = cores;
    12
}

fn sample_disk_usage(path: &Path) -> (f32, f32, u8) {
    #[cfg(target_os = "linux")]
    {
        let target = if path.exists() { path } else { Path::new("/") };
        if let Ok(out) = Command::new("df").args(["-k", &target.to_string_lossy()]).output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().nth(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 4
                    && let (Ok(total_kb), Ok(used_kb)) = (cols[1].parse::<u64>(), cols[2].parse::<u64>())
                {
                    let total_gb = total_kb as f32 / (1024.0 * 1024.0);
                    let used_gb = used_kb as f32 / (1024.0 * 1024.0);
                    let pct = if total_kb > 0 { ((used_kb * 100) / total_kb).min(100) as u8 } else { 0 };
                    return (used_gb, total_gb, pct);
                }
            }
        }
    }
    let _ = path;
    (0.0, 0.0, 0)
}

#[cfg(target_os = "linux")]
fn parse_kb(rest: &str) -> u64 {
    rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0)
}
