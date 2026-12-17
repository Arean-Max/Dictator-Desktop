use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dictator_guard::ssrf::{is_local_ai_endpoint, validate_public_url};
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
    let asset = fetch_release_asset(&client, repo, engine).await?;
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

    if let Err(err) = download_file_resumable(dl_url, &archive_path).await {
        let _ = std::fs::remove_file(&archive_path);
        let _ = std::fs::remove_dir_all(&extract_dir);
        return Err(err);
    }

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

pub fn select_pinned_engine_tag(engine: &str) -> Option<&'static str> {
    match engine {
        "llama-server" => Some("b5100"),
        "whisper-cli" => Some("v1.7.4"),
        _ => None,
    }
}

async fn fetch_release_asset(
    client: &reqwest::Client,
    repo: &str,
    engine: &str,
) -> Result<serde_json::Value, String> {
    let api_url = format!("https://api.github.com/repos/{repo}/releases?per_page=10");
    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    if status.is_success() {
        let releases: Vec<serde_json::Value> = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(found) = releases
            .iter()
            .filter(|rel| !rel["draft"].as_bool().unwrap_or(false))
            .filter_map(|rel| rel["assets"].as_array())
            .find_map(|assets| select_platform_asset(assets, engine, cfg!(windows)))
        {
            return Ok(found.clone());
        }
    } else if status.as_u16() != 404 {
        return Err(format!("GitHub releases API returned HTTP {status} for {repo}"));
    }

    if let Some(tag) = select_pinned_engine_tag(engine) {
        let tag_url = format!("https://api.github.com/repos/{repo}/releases/tags/{tag}");
        let tag_resp = client
            .get(&tag_url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if tag_resp.status().is_success() {
            let rel: serde_json::Value = tag_resp.json().await.map_err(|e| e.to_string())?;
            if let Some(assets) = rel["assets"].as_array()
                && let Some(found) = select_platform_asset(assets, engine, cfg!(windows))
            {
                return Ok(found.clone());
            }
        }
    }

    Err(format!(
        "no prebuilt {engine} binary archive in GitHub releases for this OS (HTTP {status})"
    ))
}

async fn download_file_resumable(url: &str, dest: &Path) -> Result<(), String> {
    let dl_client = reqwest::Client::builder()
        .user_agent(concat!("DictatorDesktop/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let mut last_err = String::new();
    for attempt in 0..4u32 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(300 * (1u64 << (attempt - 1)))).await;
        }
        let existing_len = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
        let mut req = dl_client.get(url);
        if existing_len > 0 {
            req = req.header("Range", format!("bytes={existing_len}-"));
        }
        let mut resp = match req.send().await {
            Ok(r) => r,
            Err(err) => {
                last_err = err.to_string();
                continue;
            }
        };
        let status = resp.status();
        if status.as_u16() == 404 {
            return Err("runtime archive URL returned HTTP 404".into());
        }
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && existing_len > 0 {
            let _ = std::fs::remove_file(dest);
            last_err = format!("server rejected byte range at {existing_len}; restarting");
            continue;
        }
        let append = status == reqwest::StatusCode::PARTIAL_CONTENT && existing_len > 0;
        if !append && !status.is_success() {
            last_err = format!("download returned HTTP {status}");
            continue;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(dest)
            .map_err(|e| e.to_string())?;

        let mut stream_err = None;
        loop {
            match resp.chunk().await {
                Ok(Some(chunk)) => {
                    if let Err(err) = file.write_all(&chunk) {
                        return Err(err.to_string());
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    stream_err = Some(err.to_string());
                    break;
                }
            }
        }
        let _ = file.flush();
        if let Some(err) = stream_err {
            last_err = err;
            continue;
        }
        return Ok(());
    }
    Err(if last_err.is_empty() {
        "failed to download runtime archive after retries".into()
    } else {
        format!("download failed after retries: {last_err}")
    })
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

pub fn parse_mcp_sse_reply(
    req_id: i64,
    content_type: &str,
    body: &str,
) -> Result<serde_json::Value, String> {
    if content_type.to_ascii_lowercase().contains("text/event-stream") {
        let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
        for block in normalized.split("\n\n") {
            let mut data_lines = Vec::new();
            for line in block.lines() {
                if let Some(rest) = line.strip_prefix("data:") {
                    data_lines.push(rest.strip_prefix(' ').unwrap_or(rest));
                }
            }
            if data_lines.is_empty() {
                continue;
            }
            let payload = data_lines.join("\n");
            let trimmed = payload.trim();
            if trimmed.is_empty() || trimmed == "[DONE]" {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
                && val.get("id").and_then(|v| v.as_i64()) == Some(req_id)
                && val.get("method").is_none()
                && (val.get("result").is_some() || val.get("error").is_some())
            {
                if let Some(err) = val.get("error").filter(|v| !v.is_null()) {
                    return Err(format!("mcp error: {err}"));
                }
                return Ok(val);
            }
        }
        return Err("mcp sse stream did not yield matching response".into());
    }

    let val: serde_json::Value =
        serde_json::from_str(body.trim()).map_err(|e| format!("invalid mcp json reply: {e}"))?;
    if let Some(err) = val.get("error").filter(|v| !v.is_null()) {
        return Err(format!("mcp error: {err}"));
    }
    Ok(val)
}

async fn send_http_mcp_jsonrpc(
    srv: &CustomMcpServer,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let url = srv.url.trim();
    if url.is_empty() {
        return Err("mcp server requires local stdio command or url".into());
    }
    let allowed = is_local_ai_endpoint(url)
        || (url.starts_with("https://") && validate_public_url(url).is_ok());
    if !allowed {
        return Err("mcp url must be localhost HTTP or public HTTPS".into());
    }

    let client = http_client()?;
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
    let init_resp = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .json(&init)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let session_id = init_resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let ready = serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let mut ready_req = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .json(&ready);
    if let Some(sid) = session_id.as_deref() {
        ready_req = ready_req.header("mcp-session-id", sid);
    }
    let _ = ready_req.send().await;

    let call = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": method,
        "params": params
    });
    let mut call_req = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .json(&call);
    if let Some(sid) = session_id.as_deref() {
        call_req = call_req.header("mcp-session-id", sid);
    }
    let mut resp = call_req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("mcp http returned HTTP {status}"));
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json")
        .to_string();

    if content_type.to_ascii_lowercase().contains("text/event-stream") {
        let mut buf = String::new();
        let deadline = tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
                buf.push_str(&String::from_utf8_lossy(&chunk));
                let probe = format!("{buf}\n\n");
                if let Ok(found) = parse_mcp_sse_reply(2, &content_type, &probe) {
                    return Ok(found);
                }
            }
            parse_mcp_sse_reply(2, &content_type, &buf)
        })
        .await;
        return match deadline {
            Ok(res) => res,
            Err(_) => Err("mcp sse request timed out".into()),
        };
    }

    let body = resp.text().await.map_err(|e| e.to_string())?;
    parse_mcp_sse_reply(2, &content_type, &body)
}

async fn send_mcp_jsonrpc(
    srv: &CustomMcpServer,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    if srv.command.is_empty() {
        return send_http_mcp_jsonrpc(srv, method, params).await;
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
