use std::time::{Duration, Instant};

use dictator_core::ThemeMode;
use eframe::egui;

use crate::fonts;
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
        fonts::install(&cc.egui_ctx);
        let state = AppState::bootstrap();
        let active_dark = resolve_dark(&cc.egui_ctx, state.config.theme);
        MonoTheme::from_dark(active_dark).apply(&cc.egui_ctx);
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
