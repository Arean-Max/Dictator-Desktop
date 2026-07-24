use dictator_core::{AccentColors, MonoPalette, Rgb};
use eframe::egui::{self, Color32, CornerRadius, Stroke};

#[derive(Clone, Copy)]
pub struct MonoTheme {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub tile_bg: Color32,
    pub hover: Color32,
    pub active_row: Color32,
    pub switch_on: Color32,
    pub switch_off: Color32,
}

impl MonoTheme {
    pub fn from_dark(dark: bool) -> Self {
        let p = if dark { MonoPalette::DARK } else { MonoPalette::LIGHT };
        let ink = rgb(p.text);
        Self {
            dark,
            bg: rgb(p.background),
            sidebar_bg: rgb(p.list_background),
            card: rgb(p.card),
            border: rgb(p.border),
            text: ink,
            muted: if dark { rgb(p.gray_text) } else { Color32::from_rgb(0x59, 0x59, 0x59) },
            tile_bg: ink.linear_multiply(0.10),
            hover: ink.linear_multiply(0.08),
            active_row: ink.linear_multiply(0.11),
            switch_on: rgb(p.switch_on),
            switch_off: rgb(p.switch_off),
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.card;
        visuals.extreme_bg_color = self.sidebar_bg;
        visuals.faint_bg_color = self.card;
        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.bg_fill = self.tile_bg;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.bg_fill = self.hover;
        visuals.widgets.active.bg_fill = self.active_row;
        visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
        visuals.widgets.active.corner_radius = CornerRadius::same(10);
        visuals.selection.bg_fill = self.active_row;
        visuals.selection.stroke = Stroke::new(1.0, self.text);
        ctx.set_visuals(visuals);
    }
}

pub fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

pub fn accent_blue() -> Color32 { rgb(AccentColors::ACCENT) }
pub fn accent_violet() -> Color32 { rgb(AccentColors::VIOLET) }
pub fn accent_mint() -> Color32 { rgb(AccentColors::MINT) }
pub fn accent_amber() -> Color32 { rgb(AccentColors::AMBER) }
pub fn accent_rose() -> Color32 { rgb(AccentColors::ROSE) }
