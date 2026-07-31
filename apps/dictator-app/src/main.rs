mod dot_scope_view;
mod pages;
mod section;
mod sidebar;
mod state;
mod status_panel;
mod theme;
mod widgets;
mod workers;

use dictator_core::LayoutMetrics;
use eframe::egui;
use theme::MonoTheme;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([LayoutMetrics::WINDOW_WIDTH, LayoutMetrics::WINDOW_HEIGHT])
            .with_min_inner_size([LayoutMetrics::MIN_WINDOW_WIDTH, LayoutMetrics::MIN_WINDOW_HEIGHT]),
        ..Default::default()
    };
    eframe::run_native(
        "Dictator",
        options,
        Box::new(|cc| {
            MonoTheme::from_dark(true).apply(&cc.egui_ctx);
            Ok(Box::new(StubApp))
        }),
    )
}

struct StubApp;

impl eframe::App for StubApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label("Dictator");
        });
    }
}
