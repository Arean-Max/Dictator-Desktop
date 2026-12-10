use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dictator_guard::ssrf::validate_public_url;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::state::{AppEvent, AppState, AppUpdateInfo, CustomMcpServer};

impl AppState {
    pub fn binary_available(&self, name: &str) -> bool {
        let names: &[&str] = if name == "whisper-cli" {
            &["whisper-cli", "whisper-cpp", "main"]
        } else {
            &[name]
        };
        self.paths.find_binary(names).is_some()
    }

    pub fn check_github_updates(&mut self) {
        if self.app_update_checking {
            return;
        }
        self.app_update_checking = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let res = fetch_latest_app_release().await;
            let _ = tx.send(AppEvent::UpdateChecked(res));
        });
    }

    pub fn install_runtime_engine(&mut self, engine: &str) {
        if self.config.is_remote_backend() {
            self.error = Some("Local runtime installs are unavailable when running in Remote SSH mode".into());
            return;
        }
        let engine_name = engine.to_string();
        let cache_dir = self.paths.cache_dir.clone();
        let bin_dir = self.paths.bin_dir();
        let tx = self.tx.clone();
        self.update_window.open();
        self.notice = Some(format!("Downloading {engine_name}..."));
        self.runtime.spawn(async move {
            let result = install_engine_asset(&engine_name, &cache_dir, &bin_dir).await;
            let _ = tx.send(AppEvent::EngineInstalled {
                engine: engine_name,
                result,
            });
        });
    }

    pub fn probe_mcp_server(&mut self, server: &CustomMcpServer) {
        let srv = server.clone();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let tools = list_mcp_tools(&srv).await;
            let _ = tx.send(AppEvent::McpProbed {
                server_name: srv.name,
                tools,
            });
        });
    }
}

async fn fetch_latest_app_release() -> Result<AppUpdateInfo, String> {
    let cur = env!("CARGO_PKG_VERSION");
    let client = http_client()?;
    let resp = client
        .get("https://api.github.com/repos/Arean-Max/Dictator-Desktop/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(AppUpdateInfo {
            latest_tag: format!("v{cur}"),
            release_url: "https://github.com/Arean-Max/Dictator-Desktop/releases".into(),
            notes: "No published GitHub releases yet.".into(),
            update_available: false,
        });
    }
    if !status.is_success() {
        return Err(format!("GitHub API HTTP {status}"));
    }
    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let fallback_tag = format!("v{cur}");
    let tag = json["tag_name"].as_str().unwrap_or(&fallback_tag).to_string();
    let html_url = json["html_url"]
        .as_str()
        .unwrap_or("https://github.com/Arean-Max/Dictator-Desktop/releases")
        .to_string();
    let notes = json["body"].as_str().unwrap_or("").to_string();
    let clean = tag.trim_start_matches('v');
    let update_available = !clean.is_empty() && clean != cur;
    Ok(AppUpdateInfo {
        latest_tag: tag,
        release_url: html_url,
        notes,
        update_available,
    })
}

async fn install_engine_asset(engine: &str, cache_dir: &Path, bin_dir: &Path) -> Result<String, String> {
    let repo = match engine {
        "llama-server" => "ggml-org/llama.cpp",
        "whisper-cli" => "ggml-org/whisper.cpp",
        _ => return Err("unknown engine".into()),
    };
    let client = http_client()?;
    let api_url = format!("https://api.github.com/repos/{repo}/releases?per_page=10");
    let releases: Vec<serde_json::Value> = client
        .get(api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let asset = releases
        .iter()
        .filter(|rel| !rel["draft"].as_bool().unwrap_or(false))
        .filter_map(|rel| rel["assets"].as_array())
        .find_map(|assets| select_platform_asset(assets, engine, cfg!(windows)))
        .ok_or_else(|| format!("no prebuilt {engine} binary archive in recent GitHub releases for this OS"))?;
    let dl_url = asset["browser_download_url"]
        .as_str()
        .ok_or("missing download URL")?;
    let filename = asset["name"].as_str().unwrap_or("archive.bin");
    validate_public_url(dl_url).map_err(|e| e.to_string())?;

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
    let archive_path = cache_dir.join(format!("dl-{stamp}-{filename}"));
    let extract_dir = cache_dir.join(format!("ex-{stamp}"));
    std::fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;

    let bytes = client
        .get(dl_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    std::fs::write(&archive_path, &bytes).map_err(|e| e.to_string())?;

    let unpacked = unpack_archive(&archive_path, &extract_dir).await;
    let _ = std::fs::remove_file(&archive_path);
    if let Err(err) = unpacked {
        let _ = std::fs::remove_dir_all(&extract_dir);
        return Err(err);
    }

    std::fs::create_dir_all(bin_dir).map_err(|e| e.to_string())?;
    let copied = collect_runtime_binaries(&extract_dir, bin_dir, engine).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&extract_dir);
    if !copied {
        return Err(format!("{engine} binary was not found inside downloaded archive"));
    }
    Ok(format!("installed {engine}"))
}

async fn unpack_archive(archive_path: &Path, extract_dir: &Path) -> Result<(), String> {
    let mut tar_cmd = Command::new("tar");
    tar_cmd.arg("-xf").arg(archive_path).arg("-C").arg(extract_dir);
    #[cfg(target_os = "windows")]
    {
        tar_cmd.creation_flags(0x0800_0000);
    }
    if tar_cmd.status().await.is_ok_and(|s| s.success()) {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    if archive_path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let src = archive_path.to_string_lossy().replace('\'', "''");
        let dst = extract_dir.to_string_lossy().replace('\'', "''");
        let mut ps = Command::new("powershell");
        ps.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("Expand-Archive -LiteralPath '{src}' -DestinationPath '{dst}' -Force"),
        ]);
        ps.creation_flags(0x0800_0000);
        if ps.status().await.is_ok_and(|s| s.success()) {
            return Ok(());
        }
    }
    Err("failed to unpack runtime archive".into())
}

pub fn select_platform_asset<'a>(
    assets: &'a [serde_json::Value],
    _engine: &str,
    windows: bool,
) -> Option<&'a serde_json::Value> {
    let score = |name: &str| -> i32 {
        let lower = name.to_ascii_lowercase();
        if lower.contains("cudart-")
            || lower.contains("xcframework")
            || lower.contains("android")
            || lower.contains("macos")
            || lower.contains("s390x")
            || lower.contains("win32")
            || lower.contains("arm64")
            || lower.ends_with("-ui.tar.gz")
        {
            return -1;
        }
        let valid_arch = lower.contains("x64") || lower.contains("x86_64") || lower.contains("amd64");
        if !valid_arch {
            return -1;
        }
        if windows {
            if !lower.ends_with(".zip") {
                return -1;
            }
            if lower.contains("ubuntu") || lower.contains("linux") {
                return -1;
            }
        } else {
            let valid_ext = lower.ends_with(".tar.gz") || lower.ends_with(".tgz");
            if !valid_ext || !(lower.contains("ubuntu") || lower.contains("linux")) {
                return -1;
            }
        }
        let mut s = 10;
        if windows && lower.contains("win") {
            s += 4;
        }
        if lower.contains("-cpu-") {
            s += 6;
        }
        if !lower.contains("cuda")
            && !lower.contains("vulkan")
            && !lower.contains("sycl")
            && !lower.contains("rocm")
            && !lower.contains("openvino")
            && !lower.contains("opencl")
        {
            s += 8;
        }
        if !lower.contains("blas") {
            s += 2;
        }
        if lower.contains("bin") {
            s += 4;
        }
        s
    };
    assets
        .iter()
        .filter_map(|a| {
            let sc = score(a["name"].as_str().unwrap_or(""));
            (sc > 0).then_some((sc, a))
        })
        .max_by_key(|x| x.0)
        .map(|x| x.1)
}

fn collect_runtime_binaries(src: &Path, dst: &Path, engine: &str) -> std::io::Result<bool> {
    let canon_src = std::fs::canonicalize(src)?;
    let mut found_main = false;
    let mut stack = vec![src.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path)?;
            if meta.file_type().is_symlink() {
                let Ok(resolved) = std::fs::canonicalize(&path) else {
                    continue;
                };
                if !resolved.starts_with(&canon_src) || !resolved.is_file() {
                    continue;
                }
                let Some(fname) = entry.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if is_runtime_artifact(&fname, engine) {
                    copy_runtime_file(&resolved, &dst.join(&fname), fname == engine)?;
                    if fname == engine || fname == format!("{engine}.exe") {
                        found_main = true;
                    }
                }
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            let Some(fname) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if is_runtime_artifact(&fname, engine) {
                let is_bin = fname == engine || fname == format!("{engine}.exe");
                copy_runtime_file(&path, &dst.join(&fname), is_bin)?;
                if is_bin {
                    found_main = true;
                }
            }
        }
    }
    Ok(found_main)
}

fn is_runtime_artifact(fname: &str, engine: &str) -> bool {
    let is_lib = fname.ends_with(".dll") || fname.ends_with(".so") || fname.contains(".so.");
    let is_bin = fname == engine || fname == format!("{engine}.exe");
    is_bin || is_lib
}

fn copy_runtime_file(src: &Path, target: &Path, executable: bool) -> std::io::Result<()> {
    std::fs::copy(src, target)?;
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(target, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = executable;
    Ok(())
}

pub async fn list_mcp_tools(srv: &CustomMcpServer) -> Result<Vec<String>, String> {
    let resp = send_mcp_jsonrpc(srv, "tools/list", serde_json::json!({})).await?;
    let mut names = Vec::new();
    if let Some(arr) = resp["result"]["tools"].as_array() {
        for item in arr {
            if let Some(n) = item["name"].as_str() {
                names.push(n.to_string());
            }
        }
    }
    Ok(names)
}

pub async fn invoke_mcp_tool(
    srv: &CustomMcpServer,
    tool: &str,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let resp = send_mcp_jsonrpc(
        srv,
        "tools/call",
        serde_json::json!({ "name": tool, "arguments": arguments }),
    )
    .await?;
    Ok(resp["result"].clone())
}

async fn send_mcp_jsonrpc(
    srv: &CustomMcpServer,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    if srv.command.is_empty() {
        return Err("http mcp runtime call requires local stdio command".into());
    }
    let env_pairs: Vec<(String, String)> = srv
        .env
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    dictator_guard::validate_mcp_env(&env_pairs, &srv.secrets)?;
    let mut child_cmd = Command::new(&srv.command);
    child_cmd
        .args(&srv.args)
        .envs(srv.env.iter())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        child_cmd.creation_flags(0x0800_0000);
    }
    let mut child = child_cmd
        .spawn()
        .map_err(|e| format!("failed to spawn {}: {e}", srv.command))?;

    let mut stdin = child.stdin.take().ok_or("missing child stdin")?;
    let stdout = child.stdout.take().ok_or("missing child stdout")?;

    let init = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "dictator", "version": env!("CARGO_PKG_VERSION") }
        }
    });
    let ready = serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let call = serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params });

    for msg in [init, ready, call] {
        let mut line = serde_json::to_string(&msg).map_err(|e| e.to_string())?;
        line.push('\n');
        stdin.write_all(line.as_bytes()).await.map_err(|e| e.to_string())?;
    }
    stdin.flush().await.map_err(|e| e.to_string())?;

    let mut reader = BufReader::new(stdout);
    let wait = tokio::time::timeout(Duration::from_secs(12), async {
        let mut line = String::new();
        while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim())
                && val.get("id").and_then(|v| v.as_i64()) == Some(2)
            {
                return Ok(val);
            }
            line.clear();
        }
        Err("mcp server closed stdout without replying".to_string())
    })
    .await;
    let _ = child.kill().await;
    match wait {
        Ok(res) => res,
        Err(_) => Err("mcp request timed out".into()),
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("DictatorDesktop/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())
}
