use std::io::{BufRead, Write};

use dictator_core::{AppPaths, HarnessConfig};
use dictator_ipc::{handle_mcp_request, send_ipc, IpcRequest};
use dictator_models::{curated_presets, scan_local_models, HfClient, ModelProvider};
use dictator_sandbox::{
    build_remote_credentials_script, detect_backend, generate_hex_secret_64, host_memory_stats,
};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(args).await {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("error: {err}");
            1
        }
    };
    std::process::exit(code);
}

async fn run(args: Vec<String>) -> Result<(), String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let cfg = HarnessConfig::load(&paths.config_file()).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("doctor") => print_doctor(&paths, &cfg),
        Some("status") => send_command(&paths, &IpcRequest::Status).await,
        Some("start") => send_command(&paths, &IpcRequest::StartAgent).await,
        Some("stop") => send_command(&paths, &IpcRequest::StopAgent).await,
        Some("dictate") => send_command(&paths, &IpcRequest::ToggleDictation).await,
        Some("show") => {
            let section = args.get(1).cloned().unwrap_or_else(|| "home".into());
            send_command(&paths, &IpcRequest::ShowSection { section }).await
        }
        Some("use") => {
            let provider = args.get(1).ok_or("usage: dictator use <provider> [model]")?.clone();
            let model = args.get(2).cloned().unwrap_or_default();
            send_command(&paths, &IpcRequest::SelectModel { provider, model }).await
        }
        Some("models") => print_models(&paths, &cfg),
        Some("hf") => run_hf(&args[1..], &paths).await,
        Some("mcp") => run_mcp(&paths, &cfg),
        Some("config") => run_config(&args[1..], &paths),
        Some("remote-credentials") => run_remote_credentials(&args[1..], &cfg),
        _ => {
            println!("usage: dictator <doctor|status|start|stop|dictate|show [section]|use <provider> [model]|models|hf search|hf pull|mcp|config set <k> <v>|remote-credentials --script>");
            Ok(())
        }
    }
}

fn run_config(args: &[String], paths: &AppPaths) -> Result<(), String> {
    let mut cfg = HarnessConfig::load(&paths.config_file()).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("set") => {
            let key = args.get(1).ok_or("usage: dictator config set <key> <value>")?;
            let val = args.get(2).ok_or("usage: dictator config set <key> <value>")?;
            cfg.set_kv(key, val).map_err(|e| e.to_string())?;
            cfg.save(&paths.config_file()).map_err(|e| e.to_string())?;
            println!("updated {key}");
            Ok(())
        }
        Some("get") => {
            let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        _ => Err("usage: dictator config <get | set <key> <value>>".into()),
    }
}

fn run_remote_credentials(args: &[String], cfg: &HarnessConfig) -> Result<(), String> {
    if args.iter().any(|a| a == "--script") {
        let agent_key = generate_hex_secret_64();
        let proxy_token = generate_hex_secret_64();
        let script = build_remote_credentials_script(
            &agent_key,
            &proxy_token,
            cfg.remote_agent_port,
            cfg.remote_proxy_port,
        );
        print!("{script}");
        Ok(())
    } else {
        Err("usage: dictator remote-credentials --script".into())
    }
}

fn print_doctor(paths: &AppPaths, cfg: &HarnessConfig) -> Result<(), String> {
    let ram = host_memory_stats();
    let report = serde_json::json!({
        "provider": cfg.provider,
        "model": cfg.model,
        "sandbox": format!("{:?}", detect_backend()),
        "internet_access": cfg.internet_access,
        "lockdown": cfg.lockdown,
        "telemetry": false,
        "host_ram_mb": ram.total_mb,
        "avail_ram_mb": ram.available_mb,
        "models_dir": paths.models_dir,
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    Ok(())
}

async fn send_command(paths: &AppPaths, req: &IpcRequest) -> Result<(), String> {
    match send_ipc(&paths.ipc_endpoint(), req).await {
        Ok(resp) => {
            println!("{}", serde_json::to_string_pretty(&resp).unwrap());
            Ok(())
        }
        Err(_) => {
            println!("daemon not running");
            Ok(())
        }
    }
}

fn print_models(paths: &AppPaths, cfg: &HarnessConfig) -> Result<(), String> {
    println!("active: {} / {}", cfg.provider, if cfg.model.is_empty() { "(none)" } else { &cfg.model });
    for p in ModelProvider::builtin() {
        println!("provider {:<12} {}", p.id, p.base_url);
    }
    for preset in curated_presets() {
        println!("preset  {:<12} {:<36} (~{} MB RAM)", preset.id, preset.repo_id, preset.min_ram_mb);
    }
    for local in scan_local_models(&paths.models_dir).unwrap_or_default() {
        println!("local   {:<24} {} MB", local.id, local.estimated_ram_mb);
    }
    Ok(())
}

async fn run_hf(args: &[String], paths: &AppPaths) -> Result<(), String> {
    let client = HfClient::new().map_err(|e| e.to_string())?;
    match args.first().map(String::as_str) {
        Some("search") => {
            let query = args.get(1).map(String::as_str).unwrap_or("qwen3");
            for repo in client.search_gguf(query, 8, None).await.map_err(|e| e.to_string())? {
                println!("{:<45} downloads={}", repo.id, repo.downloads);
            }
            Ok(())
        }
        Some("pull") => {
            let repo = args.get(1).ok_or("missing repo id")?;
            let file = args.get(2).ok_or("missing filename")?;
            paths.ensure_dirs().map_err(|e| e.to_string())?;
            let out = client
                .download_file(repo, file, &paths.models_dir, None, None, |done, total| {
                    if let Some(t) = total {
                        eprint!("\r{done}/{t} bytes");
                    }
                })
                .await
                .map_err(|e| e.to_string())?;
            eprintln!();
            println!("saved {}", out.display());
            Ok(())
        }
        _ => Err("usage: dictator hf <search <query> | pull <repo> <filename>>".into()),
    }
}

fn run_mcp(paths: &AppPaths, cfg: &HarnessConfig) -> Result<(), String> {
    let summary = serde_json::json!({
        "provider": cfg.provider,
        "model": cfg.model,
        "sandbox": format!("{:?}", detect_backend()),
        "models_dir": paths.models_dir,
        "telemetry": false,
    });
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(req) = serde_json::from_str::<serde_json::Value>(&line)
            && let Some(resp) = handle_mcp_request(&req, &summary)
        {
            let _ = writeln!(stdout, "{resp}");
            let _ = stdout.flush();
        }
    }
    Ok(())
}
