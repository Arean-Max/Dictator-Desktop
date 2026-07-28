use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Response, RichText, Sense, Stroke, Ui, Vec2};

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

pub fn page_column(ui: &mut Ui, width_cap: f32, body: impl FnOnce(&mut Ui)) {
    let avail = ui.available_width();
    let w = avail.min(width_cap);
    let pad = ((avail - w) * 0.5).floor().max(20.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width((avail - pad * 2.0).max(200.0));
            body(ui);
        });
    });
}

pub fn page_header(ui: &mut Ui, theme: MonoTheme, tint: Color32, glyph: &str, title: &str, subtitle: &str) {
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        let bg = if theme.dark { tint.linear_multiply(0.22) } else { theme.tile_bg };
        ui.painter().rect_filled(rect, CornerRadius::same(13), bg);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(22.0), if theme.dark { tint } else { theme.text });
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(20.0).strong().color(theme.text));
        ui.label(RichText::new(subtitle).size(12.5).color(theme.muted));
    });
    ui.add_space(14.0);
}

pub fn caption(ui: &mut Ui, theme: MonoTheme, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).size(11.5).strong().color(theme.muted));
    ui.add_space(4.0);
}

pub fn note(ui: &mut Ui, theme: MonoTheme, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(11.5).color(theme.muted));
}

pub fn setting_row(
    ui: &mut Ui,
    theme: MonoTheme,
    icon: Option<(Color32, &str)>,
    title: &str,
    subtitle: Option<&str>,
    right: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        if let Some((tint, glyph)) = icon {
            icon_tile(ui, theme, tint, glyph);
            ui.add_space(8.0);
        }
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.0).color(theme.text));
            if let Some(sub) = subtitle {
                ui.label(RichText::new(sub).size(11.5).color(theme.muted));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

pub fn segmented_tabs(ui: &mut Ui, theme: MonoTheme, labels: &[&str], selected: &mut usize) -> bool {
    let mut changed = false;
    Frame::NONE
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (idx, label) in labels.iter().enumerate() {
                    let active = *selected == idx;
                    let fill = if active { theme.active_row } else { Color32::TRANSPARENT };
                    let color = if active { theme.text } else { theme.muted };
                    let btn = egui::Button::new(RichText::new(*label).size(12.0).color(color))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(10));
                    if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        *selected = idx;
                        changed = true;
                    }
                }
            });
        });
    changed
}
