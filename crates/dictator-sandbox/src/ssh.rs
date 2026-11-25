use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use dictator_core::{CoreError, HarnessConfig, SshMode};
use rand::RngExt;

const MAX_INCLUDE_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshTunnelMode {
    Profile { alias: String, config_file: String },
    Manual { host: String, user: String, port: u16, identity_file: String, jump: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshTunnelTarget {
    pub mode: SshTunnelMode,
}

impl SshTunnelTarget {
    pub fn display_host(&self) -> String {
        match &self.mode {
            SshTunnelMode::Profile { alias, .. } => alias.clone(),
            SshTunnelMode::Manual { host, user, .. } => {
                if user.is_empty() {
                    host.clone()
                } else {
                    format!("{user}@{host}")
                }
            }
        }
    }

    pub fn from_config(cfg: &HarnessConfig) -> Result<Option<Self>, CoreError> {
        HarnessConfig::validate_ssh_destination(&cfg.ssh_profile)?;
        HarnessConfig::validate_ssh_destination(&cfg.ssh_host)?;
        HarnessConfig::validate_ssh_destination(&cfg.ssh_user)?;
        HarnessConfig::validate_ssh_destination(&cfg.ssh_jump)?;
        match cfg.ssh_mode {
            SshMode::Profile => {
                let alias = cfg.ssh_profile.trim();
                if alias.is_empty() {
                    return Ok(None);
                }
                Ok(Some(Self {
                    mode: SshTunnelMode::Profile {
                        alias: alias.to_string(),
                        config_file: cfg.ssh_config_file.trim().to_string(),
                    },
                }))
            }
            SshMode::Manual => {
                let host = cfg.ssh_host.trim();
                if host.is_empty() {
                    return Ok(None);
                }
                Ok(Some(Self {
                    mode: SshTunnelMode::Manual {
                        host: host.to_string(),
                        user: cfg.ssh_user.trim().to_string(),
                        port: cfg.ssh_port.max(1),
                        identity_file: cfg.ssh_identity_file.trim().to_string(),
                        jump: cfg.ssh_jump.trim().to_string(),
                    },
                }))
            }
        }
    }
}

pub fn ssh_tunnel_argv(
    target: &SshTunnelTarget,
    agent_forward: &str,
    remote_agent_port: u16,
    proxy_target: &str,
    remote_bind_port: u16,
) -> Vec<String> {
    let mut args = vec![
        "-N".into(),
        "-o".into(),
        "ExitOnForwardFailure=yes".into(),
        "-o".into(),
        "ServerAliveInterval=15".into(),
        "-o".into(),
        "ServerAliveCountMax=3".into(),
        "-o".into(),
        "ControlMaster=no".into(),
        "-o".into(),
        "ControlPath=none".into(),
        "-o".into(),
        "ForkAfterAuthentication=no".into(),
        "-o".into(),
        "BatchMode=yes".into(),
        "-o".into(),
        "ForwardAgent=no".into(),
        "-o".into(),
        "ForwardX11=no".into(),
        "-o".into(),
        "PermitLocalCommand=no".into(),
        "-o".into(),
        "StreamLocalBindUnlink=yes".into(),
        "-o".into(),
        "StreamLocalBindMask=0177".into(),
        "-L".into(),
        format!("{agent_forward}:127.0.0.1:{remote_agent_port}"),
        "-R".into(),
        format!("127.0.0.1:{remote_bind_port}:{proxy_target}"),
    ];
    let destination = match &target.mode {
        SshTunnelMode::Profile { alias, config_file } => {
            if !config_file.is_empty() {
                args.push("-F".into());
                args.push(config_file.clone());
            }
            alias.clone()
        }
        SshTunnelMode::Manual { host, user, port, identity_file, jump } => {
            args.push("-p".into());
            args.push(port.to_string());
            if !user.is_empty() {
                args.push("-l".into());
                args.push(user.clone());
            }
            if !identity_file.is_empty() {
                args.push("-i".into());
                args.push(identity_file.clone());
            }
            if !jump.is_empty() {
                args.push("-J".into());
                args.push(jump.clone());
            }
            host.clone()
        }
    };
    args.push("--".into());
    args.push(destination);
    args
}

pub fn default_home_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        return PathBuf::from(h);
    }
    if let Some(h) = std::env::var_os("USERPROFILE").filter(|s| !s.is_empty()) {
        return PathBuf::from(h);
    }
    PathBuf::from(".")
}

pub fn parse_ssh_config_aliases(config_file: Option<&Path>, home: &Path) -> Vec<String> {
    let default_cfg = home.join(".ssh").join("config");
    let root = config_file.filter(|p| !p.as_os_str().is_empty()).unwrap_or(&default_cfg);
    let mut visited = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut aliases = Vec::new();
    parse_ssh_file(root, home, 0, &mut visited, &mut seen, &mut aliases);
    aliases
}

fn parse_ssh_file(
    path: &Path,
    home: &Path,
    depth: usize,
    visited: &mut BTreeSet<PathBuf>,
    seen: &mut BTreeSet<String>,
    aliases: &mut Vec<String>,
) {
    if depth >= MAX_INCLUDE_DEPTH {
        return;
    }
    let identity = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !visited.insert(identity) {
        return;
    }
    let Ok(source) = std::fs::read_to_string(path) else {
        return;
    };
    for raw in source.lines() {
        let tokens = tokenize_ssh_line(raw);
        let Some(keyword) = tokens.first().map(|s| s.to_ascii_lowercase()) else {
            continue;
        };
        match keyword.as_str() {
            "host" => {
                for pat in tokens.iter().skip(1) {
                    if !pat.starts_with('!')
                        && !pat.contains('*')
                        && !pat.contains('?')
                        && seen.insert(pat.clone())
                    {
                        aliases.push(pat.clone());
                    }
                }
            }
            "include" => {
                let base_dir = path.parent();
                for pat in tokens.iter().skip(1) {
                    for inc in expand_ssh_include(pat, home, base_dir) {
                        parse_ssh_file(&inc, home, depth + 1, visited, seen, aliases);
                    }
                }
            }
            _ => {}
        }
    }
}

fn tokenize_ssh_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
            started = true;
        } else if ch == '#' {
            break;
        } else if ch == ' ' || ch == '\t' || (ch == '=' && (tokens.is_empty() || (tokens.len() == 1 && !started))) {
            if started {
                tokens.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(ch);
            started = true;
        }
    }
    if started {
        tokens.push(current);
    }
    tokens
}

fn expand_ssh_include(pattern: &str, home: &Path, base_dir: Option<&Path>) -> Vec<PathBuf> {
    let expanded = if let Some(rest) = pattern.strip_prefix("~/") {
        home.join(rest)
    } else if pattern == "~" {
        home.to_path_buf()
    } else {
        let p = Path::new(pattern);
        if p.is_absolute() {
            p.to_path_buf()
        } else if let Some(dir) = base_dir {
            let rel = dir.join(pattern);
            let exists = rel.parent().is_some_and(|parent| parent.exists());
            if exists {
                rel
            } else {
                home.join(".ssh").join(pattern)
            }
        } else {
            home.join(".ssh").join(pattern)
        }
    };
    let name = expanded
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if !name.contains('*') && !name.contains('?') {
        return if expanded.is_file() { vec![expanded] } else { Vec::new() };
    }
    let Some(dir) = expanded.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut matches = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        let fname = entry.file_name();
        let fstr = fname.to_string_lossy();
        if !fstr.starts_with('.') && p.is_file() && glob_match(name, &fstr) {
            matches.push(p);
        }
    }
    matches.sort();
    matches
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    fn inner(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => inner(&p[1..], t) || (!t.is_empty() && inner(p, &t[1..])),
            (Some('?'), Some(_)) => inner(&p[1..], &t[1..]),
            (Some(a), Some(b)) if a == b => inner(&p[1..], &t[1..]),
            _ => false,
        }
    }
    inner(&p, &t)
}

pub fn generate_hex_secret_64() -> String {
    let mut rng = rand::rng();
    let bytes: [u8; 32] = rng.random();
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn is_hex_secret_64(secret: &str) -> bool {
    secret.len() == 64 && secret.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn shell_quoted(value: &str) -> String {
    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
}

pub fn build_remote_credentials_script(
    agent_key: &str,
    proxy_token: &str,
    agent_port: u16,
    proxy_port: u16,
) -> String {
    let remote_profile = "dictator";
    let proxy_url = format!("http://127.0.0.1:{proxy_port}/llm/v1");
    let token_ref = shell_quoted("${DICTATOR_PROXY_TOKEN}");
    let lines = vec![
        "set -e".to_string(),
        "umask 077".to_string(),
        "{".to_string(),
        format!("hermes profile create {remote_profile} || true"),
        format!("dictator_env=\"$(hermes -p {remote_profile} config env-path | tail -n 1)\""),
        ": >> \"$dictator_env\"".to_string(),
        "grep -Ev '^[[:space:]]*(export[[:space:]]+)?(API_SERVER_KEY|DICTATOR_PROXY_TOKEN)[[:space:]]*=' \"$dictator_env\" > \"$dictator_env.tmp\" || [ $? -eq 1 ]".to_string(),
        format!(
            "printf 'API_SERVER_KEY=%s\\nDICTATOR_PROXY_TOKEN=%s\\n' {} {} >> \"$dictator_env.tmp\"",
            shell_quoted(agent_key),
            shell_quoted(proxy_token)
        ),
        "mv \"$dictator_env.tmp\" \"$dictator_env\"".to_string(),
        "chmod 600 \"$dictator_env\"".to_string(),
        format!("hermes -p {remote_profile} config set API_SERVER_HOST 127.0.0.1"),
        format!("hermes -p {remote_profile} config set API_SERVER_PORT {agent_port}"),
        format!("hermes -p {remote_profile} config set gateway.standalone true"),
        format!("hermes -p {remote_profile} config set kanban.dispatch_in_gateway false"),
        format!("hermes -p {remote_profile} config set approvals.mode manual"),
        format!("hermes -p {remote_profile} config set approvals.unattended_mode deny"),
        format!("hermes -p {remote_profile} config set approvals.timeout 15"),
        format!("hermes -p {remote_profile} config set model.provider custom"),
        format!("hermes -p {remote_profile} config set model.default {remote_profile}"),
        format!("hermes -p {remote_profile} config set model.base_url {proxy_url}"),
        format!("hermes -p {remote_profile} config set model.api_key {token_ref}"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.main.model main"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.main.provider custom"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.main.base_url {proxy_url}"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.main.api_key {token_ref}"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.fast.model fast"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.fast.provider custom"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.fast.base_url {proxy_url}"),
        format!("hermes -p {remote_profile} config set platforms.api_server.extra.model_routes.fast.api_key {token_ref}"),
        format!("chmod 600 \"$(hermes -p {remote_profile} config path | tail -n 1)\""),
        format!(
            "hermes -p {remote_profile} gateway restart --interrupt --detach || {{ nohup hermes -p {remote_profile} gateway run --replace </dev/null >/dev/null 2>&1 & }}"
        ),
        "} </dev/null".to_string(),
    ];
    lines.join("\n") + "\n"
}

pub fn ensure_workspace_opencode_config(workspace: &Path) -> Result<PathBuf, CoreError> {
    std::fs::create_dir_all(workspace)?;
    let canonical = std::fs::canonicalize(workspace).unwrap_or_else(|_| workspace.to_path_buf());
    let work_str = canonical.to_string_lossy().replace('\\', "/");
    let cfg_path = workspace.join("opencode.json");
    let sub = format!("{}/{}", work_str.trim_end_matches('/'), '*');
    let doc = serde_json::json!({
        "$schema": "https://opencode.ai/config.json",
        "permission": {
            "external_directory": {
                "*": "deny",
                work_str: "allow",
                sub: "allow"
            }
        }
    });
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| CoreError::Config(e.to_string()))?;
    std::fs::write(&cfg_path, bytes)?;
    Ok(cfg_path)
}
