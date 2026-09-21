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
            .with_min_inner_size([LayoutMetrics::MIN_WINDOW_WIDTH, LayoutMetrics::MIN_WINDOW_HEIGHT]),
        ..Default::default()
    };
    eframe::run_native(
        "Dictator",
        options,
        Box::new(|cc| Ok(Box::new(DictatorApp::new(cc)))),
    )
}
