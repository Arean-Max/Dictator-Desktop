#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod dot_scope_view;
mod icons;
mod l10n;
mod pages;
mod section;
mod sidebar;
mod state;
mod status_panel;
mod theme;
mod tray;
mod widgets;
mod workers;

use app::DictatorApp;
use dictator_core::LayoutMetrics;
use eframe::egui;

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--daemon") {
        let _ = tray::run_daemon();
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([LayoutMetrics::WINDOW_WIDTH, LayoutMetrics::WINDOW_HEIGHT])
            .with_min_inner_size([LayoutMetrics::MIN_WINDOW_WIDTH, LayoutMetrics::MIN_WINDOW_HEIGHT]),
        ..Default::default()
    };
    eframe::run_native(
        "Dictator",
        options,
        Box::new(|cc| Ok(Box::new(DictatorApp::new(cc)))),
    )
}
