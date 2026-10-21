use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use dictator_core::CoreError;
use serde::{Deserialize, Serialize};
use tokio::process::Command as AsyncCommand;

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
    if cfg!(target_os = "linux") && bwrap_usable() {
        return SandboxBackend::Bubblewrap;
    }
    if podman_usable() {
        return SandboxBackend::Podman;
    }
    if docker_usable() {
        return SandboxBackend::Docker;
    }
    SandboxBackend::Process
}

fn probe_command(program: &str, args: &[&str]) -> Option<std::process::Output> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output().ok()
}

fn bwrap_usable() -> bool {
    let shell = if PathBuf::from("/usr/bin/sh").exists() {
        "/usr/bin/sh"
    } else {
        "/bin/sh"
    };
    probe_command(
        "bwrap",
        &[
            "--ro-bind",
            "/usr",
            "/usr",
            "--ro-bind-try",
            "/lib",
            "/lib",
            "--ro-bind-try",
            "/lib64",
            "/lib64",
            "--ro-bind-try",
            "/bin",
            "/bin",
            "--",
            shell,
            "-c",
            "true",
        ],
    )
    .is_some_and(|o| o.status.success())
}

fn podman_usable() -> bool {
    probe_command("podman", &["info"]).is_some_and(|o| o.status.success())
}

fn docker_usable() -> bool {
    probe_command("docker", &["info", "--format", "{{.OSType}}"])
        .is_some_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("linux"))
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars).collect();
    format!("{prefix}\n[truncated {} chars]", count - max_chars)
}

pub async fn run_sandboxed(backend: SandboxBackend, spec: &SandboxSpec) -> Result<SandboxOutput, CoreError> {
    let mut cmd = build_async_command(backend, spec);
    cmd.kill_on_drop(true);
    let wait = tokio::time::timeout(Duration::from_secs(spec.timeout_secs.max(1)), cmd.output()).await;
    match wait {
        Ok(Ok(out)) => Ok(SandboxOutput {
            exit_code: out.status.code().unwrap_or(-1),
            stdout: truncate_chars(&String::from_utf8_lossy(&out.stdout), MAX_OUTPUT_CHARS),
            stderr: truncate_chars(&String::from_utf8_lossy(&out.stderr), MAX_OUTPUT_CHARS),
            timed_out: false,
        }),
        Ok(Err(e)) => Err(CoreError::Io(e.to_string())),
        Err(_) => Ok(SandboxOutput { exit_code: -1, stdout: String::new(), stderr: "sandbox timeout".into(), timed_out: true }),
    }
}

fn build_async_command(backend: SandboxBackend, spec: &SandboxSpec) -> AsyncCommand {
    let ws = spec.workspace.to_string_lossy().into_owned();
    let mut cmd = match backend {
        SandboxBackend::Bubblewrap => {
            let mut c = AsyncCommand::new("bwrap");
            c.args([
                "--ro-bind",
                "/usr",
                "/usr",
                "--ro-bind-try",
                "/lib",
                "/lib",
                "--ro-bind-try",
                "/lib64",
                "/lib64",
                "--ro-bind-try",
                "/bin",
                "/bin",
                "--proc",
                "/proc",
                "--dev",
                "/dev",
                "--tmpfs",
                "/tmp",
                "--bind",
                &ws,
                "/work",
                "--chdir",
                "/work",
                "--die-with-parent",
            ]);
            if spec.internet_access {
                c.args([
                    "--ro-bind-try",
                    "/etc/ssl",
                    "/etc/ssl",
                    "--ro-bind-try",
                    "/etc/ca-certificates",
                    "/etc/ca-certificates",
                    "--ro-bind-try",
                    "/etc/resolv.conf",
                    "/etc/resolv.conf",
                ]);
            } else {
                c.arg("--unshare-net");
            }
            c.arg("--").arg(&spec.program).args(&spec.args);
            c
        }
        SandboxBackend::Podman | SandboxBackend::Docker => {
            let bin = if backend == SandboxBackend::Podman { "podman" } else { "docker" };
            let mut c = AsyncCommand::new(bin);
            c.args(["run", "--rm", "--pids-limit", "64", "--memory", &format!("{}m", spec.memory_mb), "-v", &format!("{ws}:/work:rw"), "-w", "/work"]);
            if !spec.internet_access {
                c.args(["--network", "none"]);
            }
            for (k, v) in &spec.env {
                c.args(["-e", &format!("{k}={v}")]);
            }
            c.args(["debian:bookworm-slim", &spec.program]).args(&spec.args);
            c
        }
        SandboxBackend::Process => {
            let mut c = AsyncCommand::new(&spec.program);
            c.args(&spec.args).current_dir(&spec.workspace);
            c
        }
    };
    cmd.env_clear();
    if let Ok(path) = std::env::var("PATH") {
        cmd.env("PATH", path);
    }
    if backend == SandboxBackend::Bubblewrap {
        cmd.env("HOME", "/work");
        cmd.env("TMPDIR", "/tmp");
    }
    #[cfg(target_os = "windows")]
    {
        for key in ["SYSTEMROOT", "WINDIR", "COMSPEC", "TEMP", "TMP", "PATHEXT"] {
            if let Ok(val) = std::env::var(key) {
                cmd.env(key, val);
            }
        }
        cmd.creation_flags(0x0800_0000);
    }
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    cmd
}
