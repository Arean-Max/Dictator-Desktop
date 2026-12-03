use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect, Response, Sense, Stroke, Ui, Vec2};

use crate::theme::MonoTheme;

pub fn icon_tile(ui: &mut Ui, theme: MonoTheme, tint: Color32, glyph: &str) {
    let size = Vec2::splat(26.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let bg = if theme.dark { tint.linear_multiply(0.22) } else { theme.tile_bg };
    let fg = if theme.dark { tint } else { theme.text };
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(13.0), fg);
}

pub fn mono_switch(ui: &mut Ui, theme: MonoTheme, on: &mut bool, enabled: bool) -> Response {
    let size = Vec2::new(38.0, 22.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut resp) = ui.allocate_exact_size(size, sense);
    if enabled {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
    } else {
        resp = resp.on_hover_cursor(CursorIcon::NotAllowed);
    }
    let track = if *on { theme.switch_on } else { theme.switch_off };
    let fill = if enabled { track } else { track.linear_multiply(0.5) };
    ui.painter().rect_filled(rect, CornerRadius::same(11), fill);
    let knob_x = if *on { rect.right() - 11.0 } else { rect.left() + 11.0 };
    let knob_color = if theme.dark { Color32::WHITE } else { Color32::WHITE };
    ui.painter().circle_filled(egui::pos2(knob_x, rect.center().y), 8.5, knob_color);
    resp
}

pub fn card_frame(theme: MonoTheme) -> Frame {
    Frame::NONE
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
}

pub fn divider(ui: &mut Ui, theme: MonoTheme) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme.border);
}

pub fn pill_button(ui: &mut Ui, theme: MonoTheme, label: &str, destructive: bool, enabled: bool) -> Response {
    let fg = if destructive { Color32::from_rgb(245, 92, 107) } else { theme.text };
    let fill = if enabled { theme.tile_bg } else { theme.tile_bg.linear_multiply(0.45) };
    let btn = egui::Button::new(egui::RichText::new(label).size(12.5).color(if enabled { fg } else { theme.muted }))
        .fill(fill)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(13))
        .min_size(Vec2::new(0.0, 26.0));
    ui.add_enabled(enabled, btn)
        .on_hover_cursor(if enabled { CursorIcon::PointingHand } else { CursorIcon::NotAllowed })
}
