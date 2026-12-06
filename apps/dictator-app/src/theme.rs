use dictator_core::{AccentColors, MonoPalette, Rgb};
use eframe::egui::{self, Color32, CornerRadius, Stroke};

#[derive(Clone, Copy)]
pub struct MonoTheme {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub card: Color32,
    pub hero_card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub tile_bg: Color32,
    pub hover: Color32,
    pub active_bg: Color32,
    pub active_fg: Color32,
    pub switch_on: Color32,
    pub switch_off: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

impl MonoTheme {
    pub fn from_dark(dark: bool) -> Self {
        let p = if dark { MonoPalette::DARK } else { MonoPalette::LIGHT };
        let ink = rgb(p.text);
        let inv = if dark { Color32::BLACK } else { Color32::WHITE };
        Self {
            dark,
            bg: if dark { Color32::from_rgb(18, 18, 18) } else { Color32::WHITE },
            sidebar_bg: if dark { Color32::from_rgb(20, 20, 22) } else { Color32::from_rgb(243, 243, 245) },
            card: if dark { Color32::from_rgb(28, 28, 30) } else { Color32::WHITE },
            hero_card: if dark { Color32::from_rgb(30, 30, 32) } else { Color32::from_rgb(249, 249, 251) },
            border: if dark { Color32::from_rgb(44, 44, 48) } else { Color32::from_rgb(230, 230, 234) },
            text: ink,
            muted: if dark { Color32::from_rgb(154, 154, 160) } else { Color32::from_rgb(98, 98, 104) },
            tile_bg: if dark { Color32::from_rgb(46, 46, 50) } else { Color32::from_rgb(239, 239, 241) },
            hover: ink.linear_multiply(0.05),
            active_bg: if dark { Color32::WHITE } else { Color32::from_rgb(10, 10, 10) },
            active_fg: inv,
            switch_on: if dark { Color32::WHITE } else { Color32::from_rgb(10, 10, 10) },
            switch_off: if dark { Color32::from_rgb(58, 58, 62) } else { Color32::from_rgb(210, 210, 215) },
            ok: if dark { accent_mint() } else { Color32::from_rgb(13, 112, 82) },
            warn: if dark { accent_amber() } else { Color32::from_rgb(138, 76, 0) },
            danger: if dark { accent_rose() } else { Color32::from_rgb(184, 24, 42) },
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.card;
        visuals.extreme_bg_color = self.tile_bg;
        visuals.faint_bg_color = self.hero_card;
        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.bg_fill = self.tile_bg;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.bg_fill = self.hover;
        visuals.widgets.active.bg_fill = self.tile_bg;
        visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
        visuals.widgets.active.corner_radius = CornerRadius::same(10);
        visuals.selection.bg_fill = self.tile_bg;
        visuals.selection.stroke = Stroke::new(1.0, self.text);
        ctx.set_visuals(visuals);
        ctx.all_styles_mut(|style| {
            style.interaction.selectable_labels = false;
        });
    }
}

pub fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

pub fn accent_mint() -> Color32 { rgb(AccentColors::MINT) }
pub fn accent_amber() -> Color32 { rgb(AccentColors::AMBER) }
pub fn accent_rose() -> Color32 { rgb(AccentColors::ROSE) }

#[cfg(test)]
mod tests {
    use super::*;

    fn channel_lin(c: u8) -> f32 {
        let v = c as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    }

    fn rel_luminance(c: Color32) -> f32 {
        0.2126 * channel_lin(c.r()) + 0.7152 * channel_lin(c.g()) + 0.0722 * channel_lin(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let l1 = rel_luminance(a);
        let l2 = rel_luminance(b);
        (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
    }

    #[test]
    fn themes_meet_wcag_aa_on_cards_and_bg() {
        for dark in [true, false] {
            let t = MonoTheme::from_dark(dark);
            for surface in [t.bg, t.card, t.hero_card, t.sidebar_bg] {
                assert!(contrast(t.text, surface) >= 4.5);
                assert!(contrast(t.muted, surface) >= 4.5);
                assert!(contrast(t.ok, surface) >= 4.5);
                assert!(contrast(t.warn, surface) >= 4.5);
                assert!(contrast(t.danger, surface) >= 4.5);
            }
            assert!(contrast(t.active_fg, t.active_bg) >= 15.0);
        }
    }
}
