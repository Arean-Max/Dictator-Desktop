use std::time::{Duration, Instant};

use dictator_core::ThemeMode;
use eframe::egui;

use crate::fonts;
use crate::modals;
use crate::pages;
use crate::sidebar;
use crate::state::AppState;
use crate::status_panel;
use crate::theme::MonoTheme;
use crate::tray;

pub struct DictatorApp {
    pub state: AppState,
    active_dark: bool,
    last_autostart: bool,
}

impl DictatorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::from_state(&cc.egui_ctx, AppState::bootstrap())
    }

    pub fn from_state(ctx: &egui::Context, state: AppState) -> Self {
        fonts::install(ctx);
        *state.ui_ctx.write().unwrap_or_else(|e| e.into_inner()) = Some(ctx.clone());
        let active_dark = resolve_dark(ctx, state.config.theme);
        MonoTheme::from_dark(active_dark).apply(ctx);
        let last_autostart = state.config.launch_at_login;
        Self {
            state,
            active_dark,
            last_autostart,
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        tray::handle_close_behavior(&ctx, &mut self.state);
        self.state.tick();

        if self.state.config.launch_at_login != self.last_autostart {
            self.last_autostart = self.state.config.launch_at_login;
            tray::sync_launch_at_login(self.last_autostart);
        }

        let want_dark = resolve_dark(&ctx, self.state.config.theme);
        if want_dark != self.active_dark {
            self.active_dark = want_dark;
            MonoTheme::from_dark(want_dark).apply(&ctx);
        }

        let theme = MonoTheme::from_dark(self.active_dark);
        sidebar::draw_sidebar(ui, theme, &mut self.state);
        pages::draw_active_page(ui, theme, &mut self.state);
        status_panel::draw_status_panel(&ctx, theme, &mut self.state);
        modals::draw_modals(&ctx, theme, &mut self.state);
        draw_floating_hud(&ctx, &mut self.state);

        self.state.last_frame = Instant::now();
        let orb_anim = self.state.section == crate::section::Section::Home && self.state.agent_running;
        let active_work = self.state.capture.is_some()
            || self.state.hf_download.is_some()
            || self.state.hf_searching
            || self.state.hf_loading_files
            || self.state.chat_busy
            || self.state.sandbox_running;
        if active_work {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if orb_anim {
            ctx.request_repaint_after(Duration::from_millis(45));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
}

impl eframe::App for DictatorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}

fn resolve_dark(ctx: &egui::Context, mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => ctx.theme() == egui::Theme::Dark,
    }
}

fn draw_floating_hud(ctx: &egui::Context, state: &mut AppState) {
    if state.capture.is_none() || state.section == crate::section::Section::Dictation {
        return;
    }
    let dt = Instant::now()
        .duration_since(state.last_frame)
        .as_secs_f32()
        .clamp(0.004, 0.05);
    let loudness = state.capture.as_ref().map_or(0.3, |c| c.loudness());
    let hotkey = state.config.dictation_hotkey.clone();
    let label = crate::l10n::tr(state.config.language, "Слушаю", "Listening").to_string();
    let vp_id = egui::ViewportId::from_hash_of("dictator_floating_hud");
    let builder = egui::ViewportBuilder::default()
        .with_title("Dictator HUD")
        .with_inner_size([228.0, 48.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false);
    ctx.show_viewport_immediate(vp_id, builder, |ui, _class| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ui, |ui| {
                let pill_bg = egui::Color32::from_rgb(15, 15, 17);
                let pill_fg = egui::Color32::WHITE;
                egui::Frame::NONE
                    .fill(pill_bg)
                    .corner_radius(egui::CornerRadius::same(22))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            egui::Frame::NONE
                                .fill(egui::Color32::from_rgb(44, 44, 48))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(7, 3))
                                .show(ui, |ui| {
                                    ui.label(crate::widgets::bold_text(&hotkey, 11.5, pill_fg));
                                });
                            ui.add_space(8.0);
                            crate::dot_scope_view::paint_dot_scope(
                                ui,
                                MonoTheme::from_dark(true),
                                &mut state.dot_scope,
                                dt,
                                loudness,
                            );
                            ui.add_space(8.0);
                            ui.label(crate::widgets::bold_text(&label, 12.5, pill_fg));
                        });
                    });
            });
    });
}
