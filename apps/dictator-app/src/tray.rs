use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;

use crate::state::AppState;

pub fn sync_launch_at_login(enabled: bool) {
    let Some(path) = autostart_entry_path() else {
        return;
    };
    if !enabled {
        let _ = std::fs::remove_file(path);
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = format_autostart_entry(&exe);
    if !content.is_empty() {
        let _ = std::fs::write(path, content);
    }
}

pub fn format_autostart_entry(exe: &std::path::Path) -> String {
    #[cfg(target_os = "linux")]
    {
        format!(
            "[Desktop Entry]\nType=Application\nName=Dictator\nExec={} --daemon\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        )
    }
    #[cfg(target_os = "windows")]
    {
        format!("@echo off\r\nstart \"\" \"{}\" --daemon\r\n", exe.display())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = exe;
        String::new()
    }
}

fn autostart_entry_path() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("autostart").join("dictator-desktop.desktop"))
    }
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var_os("APPDATA")?;
        Some(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Startup")
                .join("DictatorDesktop.cmd"),
        )
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    None
}

pub fn handle_close_behavior(ctx: &egui::Context, state: &mut AppState) {
    if state.pending_restore_window {
        state.pending_restore_window = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    if state.pending_quit {
        state.pending_quit = false;
        state.hide_to_tray = true;
        state.stop_telegram_bot();
        state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return;
    }
    if ctx.input(|i| i.viewport().close_requested())
        && state.config.tray_only_on_close
        && !state.hide_to_tray
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if state.tray_active {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        state.notice = Some("Running in background. Open Status -> Quit Dictator to exit.".into());
    }
}

pub fn run_daemon() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = AppState::bootstrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag = std::sync::Arc::clone(&stop);
    state.runtime.spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        stop_flag.store(true, std::sync::atomic::Ordering::Release);
    });
    while !stop.load(std::sync::atomic::Ordering::Acquire) {
        state.tick();
        std::thread::sleep(Duration::from_millis(250));
    }
    state.stop_telegram_bot();
    state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
    Ok(())
}
