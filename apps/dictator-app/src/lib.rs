pub mod agent;
pub mod app;
pub mod desktop_os;
pub mod dot_scope_view;
pub mod engines;
pub mod fonts;
pub mod icons;
pub mod l10n;
pub mod modals;
pub mod pages;
pub mod search;
pub mod section;
pub mod sidebar;
pub mod state;
pub mod status_panel;
pub mod svg_path;
pub mod theme;
pub mod tray;
pub mod widgets;
pub mod workers;

use app::DictatorApp;
use dictator_core::LayoutMetrics;
use eframe::egui;

pub fn run() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--daemon") {
        let _ = tray::run_daemon();
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([LayoutMetrics::WINDOW_WIDTH, LayoutMetrics::WINDOW_HEIGHT])
            .with_min_inner_size([LayoutMetrics::MIN_WINDOW_WIDTH, LayoutMetrics::MIN_WINDOW_HEIGHT])
            .with_icon(std::sync::Arc::new(build_app_icon())),
        ..Default::default()
    };
    let res = eframe::run_native(
        "Dictator",
        options,
        Box::new(|cc| Ok(Box::new(DictatorApp::new(cc)))),
    );
    #[cfg(target_os = "linux")]
    if res.is_err() && std::env::var_os("DICTATOR_GL_FALLBACK").is_none() {
        reexec_software_gl();
    }
    res
}

#[cfg(target_os = "linux")]
fn reexec_software_gl() {
    use std::os::unix::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = std::process::Command::new(exe);
        cmd.args(std::env::args_os().skip(1))
            .env("DICTATOR_GL_FALLBACK", "1")
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env("__GLX_VENDOR_LIBRARY_NAME", "mesa");
        if std::path::Path::new("/usr/share/glvnd/egl_vendor.d/50_mesa.json").exists() {
            cmd.env(
                "__EGL_VENDOR_LIBRARY_FILENAMES",
                "/usr/share/glvnd/egl_vendor.d/50_mesa.json",
            );
        }
        let _ = cmd.exec();
    }
}

pub fn build_app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let radius = 15.0f32;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - s * 0.5).abs() - (s * 0.5 - radius);
            let dy = (fy - s * 0.5).abs() - (s * 0.5 - radius);
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
            let alpha = if dist <= -0.7 {
                255
            } else if dist < 0.7 {
                (((0.7 - dist) / 1.4) * 255.0).round() as u8
            } else {
                0
            };
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = 10;
            rgba[idx + 1] = 10;
            rgba[idx + 2] = 12;
            rgba[idx + 3] = alpha;
        }
    }
    let center = s * 0.5;
    let count = 96usize;
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    for i in 0..count {
        let u = (i as f32 + 0.5) / count as f32;
        let phi = (1.0 - 2.0 * u).acos();
        let theta = golden * i as f32 + 0.4;
        let x3 = phi.sin() * theta.cos();
        let y3 = phi.cos();
        let z3 = phi.sin() * theta.sin();
        let px = center + x3 * 16.5;
        let py = center + y3 * 16.5;
        let dot_r = if z3 > 0.0 { 1.65 } else { 1.15 };
        let lum = if z3 > 0.0 { 255u8 } else { 165u8 };
        for oy in -2i32..=2 {
            for ox in -2i32..=2 {
                let ix = (px.round() as i32 + ox).clamp(0, 63) as u32;
                let iy = (py.round() as i32 + oy).clamp(0, 63) as u32;
                let d = ((ox as f32).hypot(oy as f32)) - dot_r;
                if d <= 0.4 {
                    let idx = ((iy * size + ix) * 4) as usize;
                    rgba[idx] = lum;
                    rgba[idx + 1] = lum;
                    rgba[idx + 2] = lum;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}
