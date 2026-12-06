use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Rect, Response,
    RichText, Sense, Stroke, Ui, Vec2,
};

use crate::icons::{draw_icon, IconKind};
use crate::theme::MonoTheme;

pub fn bold_text(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name("bold".into())))
        .color(color)
}

pub fn reg_text(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Proportional))
        .color(color)
}

pub fn icon_tile(ui: &mut Ui, theme: MonoTheme, kind: IconKind) {
    let size = Vec2::splat(26.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(7), theme.active_bg);
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    draw_icon(ui.painter(), inner, kind, theme.active_fg);
}

pub fn hero_icon_tile(ui: &mut Ui, theme: MonoTheme, kind: IconKind) {
    let size = Vec2::splat(42.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(10), theme.active_bg);
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(24.0));
    draw_icon(ui.painter(), inner, kind, theme.active_fg);
}

pub fn check_circle(ui: &mut Ui, theme: MonoTheme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 10.0, theme.active_bg);
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
    draw_icon(ui.painter(), inner, IconKind::Check, theme.active_fg);
}

pub fn mono_switch(ui: &mut Ui, theme: MonoTheme, on: &mut bool, enabled: bool) -> Response {
    let size = Vec2::new(34.0, 19.0);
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
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    let knob_x = if *on { rect.right() - 9.5 } else { rect.left() + 9.5 };
    let knob_center = egui::pos2(knob_x, rect.center().y);
    let knob_fill = if theme.dark && *on {
        Color32::from_rgb(14, 14, 16)
    } else {
        Color32::WHITE
    };
    ui.painter().circle_filled(knob_center, 7.5, knob_fill);
    if !*on && !theme.dark {
        ui.painter().circle_stroke(knob_center, 7.5, Stroke::new(0.4, Color32::from_black_alpha(24)));
    }
    resp
}

pub fn card_frame(theme: MonoTheme) -> Frame {
    Frame::NONE
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(14, 10))
}

pub fn card(ui: &mut Ui, theme: MonoTheme, body: impl FnOnce(&mut Ui)) {
    let w = (ui.available_width() - 28.0).max(160.0);
    card_frame(theme).show(ui, |ui| {
        ui.set_min_width(w);
        ui.set_max_width(w);
        body(ui);
    });
}

pub fn inset_divider(ui: &mut Ui, theme: MonoTheme, left_indent: f32) {
    ui.add_space(3.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    let inset_rect = Rect::from_min_max(
        egui::pos2((rect.left() + left_indent).min(rect.right()), rect.top()),
        rect.max,
    );
    ui.painter().rect_filled(inset_rect, CornerRadius::ZERO, theme.border);
    ui.add_space(3.0);
}

pub fn divider(ui: &mut Ui, theme: MonoTheme) {
    inset_divider(ui, theme, 0.0);
}

pub fn pill_button(ui: &mut Ui, theme: MonoTheme, label: &str, destructive: bool, enabled: bool) -> Response {
    let fg = if destructive { theme.danger } else { theme.text };
    let fill = if enabled { theme.tile_bg } else { theme.tile_bg.linear_multiply(0.45) };
    let txt = bold_text(label, 12.0, if enabled { fg } else { theme.muted });
    let btn = egui::Button::new(txt)
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(14))
        .min_size(Vec2::new(0.0, 28.0));
    ui.add_enabled(enabled, btn)
        .on_hover_cursor(if enabled { CursorIcon::PointingHand } else { CursorIcon::NotAllowed })
}

pub fn primary_pill_button(ui: &mut Ui, theme: MonoTheme, label: &str, enabled: bool) -> Response {
    let fill = if enabled { theme.active_bg } else { theme.tile_bg };
    let fg = if enabled { theme.active_fg } else { theme.muted };
    let btn = egui::Button::new(bold_text(label, 12.0, fg))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(14))
        .min_size(Vec2::new(0.0, 28.0));
    ui.add_enabled(enabled, btn)
        .on_hover_cursor(if enabled { CursorIcon::PointingHand } else { CursorIcon::NotAllowed })
}

pub fn page_column(ui: &mut Ui, width_cap: f32, body: impl FnOnce(&mut Ui)) {
    let avail = ui.available_width();
    let w = avail.min(width_cap);
    let pad = ((avail - w) * 0.5).floor().max(24.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width((avail - pad * 2.0).max(200.0));
            body(ui);
        });
    });
}

pub fn page_header(ui: &mut Ui, theme: MonoTheme, kind: IconKind, title: &str, subtitle: &str) {
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        hero_icon_tile(ui, theme, kind);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(bold_text(title, 22.0, theme.text));
            ui.label(reg_text(subtitle, 12.5, theme.muted));
        });
    });
    ui.add_space(14.0);
}

pub fn caption(ui: &mut Ui, theme: MonoTheme, text: &str) {
    ui.add_space(12.0);
    if !text.is_empty() {
        ui.label(bold_text(text, 12.0, theme.muted));
    }
    ui.add_space(5.0);
}

pub fn note(ui: &mut Ui, theme: MonoTheme, text: &str) {
    ui.add_space(5.0);
    ui.label(reg_text(text, 11.5, theme.muted));
}

pub fn setting_row(
    ui: &mut Ui,
    theme: MonoTheme,
    icon: Option<IconKind>,
    title: &str,
    subtitle: Option<&str>,
    right: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        ui.set_width(ui.available_width());
        if let Some(kind) = icon {
            icon_tile(ui, theme, kind);
            ui.add_space(10.0);
        }
        ui.vertical(|ui| {
            ui.label(bold_text(title, 13.0, theme.text));
            if let Some(sub) = subtitle {
                ui.label(reg_text(sub, 11.5, theme.muted));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

pub fn nav_row(
    ui: &mut Ui,
    theme: MonoTheme,
    icon: IconKind,
    title: &str,
    value: &str,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 36.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), theme.hover);
    }
    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(2.0, 4.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    icon_tile(&mut row_ui, theme, icon);
    row_ui.add_space(10.0);
    row_ui.label(bold_text(title, 13.0, theme.text));
    row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let (chev_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
        draw_icon(ui.painter(), chev_rect, IconKind::Chevron, theme.muted);
        ui.add_space(4.0);
        ui.label(reg_text(value, 12.5, theme.muted));
    });
    resp.clicked()
}

pub fn segmented_tabs(ui: &mut Ui, theme: MonoTheme, labels: &[&str], selected: &mut usize) -> bool {
    let mut changed = false;
    let outer_fill = if theme.dark { theme.card } else { theme.bg };
    let rtl = ui.layout().prefer_right_to_left();
    Frame::NONE
        .fill(outer_fill)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut draw_one = |idx: usize, label: &str| {
                    let active = *selected == idx;
                    let fill = if active { theme.active_bg } else { Color32::TRANSPARENT };
                    let txt = if active {
                        bold_text(label, 12.5, theme.active_fg)
                    } else {
                        bold_text(label, 12.5, theme.text)
                    };
                    let btn = egui::Button::new(txt)
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(15))
                        .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        *selected = idx;
                        changed = true;
                    }
                };
                if rtl {
                    for (idx, label) in labels.iter().enumerate().rev() {
                        draw_one(idx, label);
                    }
                } else {
                    for (idx, label) in labels.iter().enumerate() {
                        draw_one(idx, label);
                    }
                }
            });
        });
    changed
}

pub fn choice_tabs(ui: &mut Ui, theme: MonoTheme, labels: &[&str], selected: &mut usize) -> bool {
    let mut changed = false;
    let active_pill = if theme.dark {
        Color32::from_rgb(56, 56, 60)
    } else {
        Color32::WHITE
    };
    let rtl = ui.layout().prefer_right_to_left();
    Frame::NONE
        .fill(theme.tile_bg)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut draw_one = |idx: usize, label: &str| {
                    let active = *selected == idx;
                    let fill = if active { active_pill } else { Color32::TRANSPARENT };
                    let stroke = if active { Stroke::new(0.5, theme.border) } else { Stroke::NONE };
                    let text = if active {
                        bold_text(label, 12.0, theme.text)
                    } else {
                        bold_text(label, 12.0, theme.muted)
                    };
                    let btn = egui::Button::new(text)
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(11))
                        .min_size(Vec2::new(0.0, 22.0));
                    if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        *selected = idx;
                        changed = true;
                    }
                };
                if rtl {
                    for (idx, label) in labels.iter().enumerate().rev() {
                        draw_one(idx, label);
                    }
                } else {
                    for (idx, label) in labels.iter().enumerate() {
                        draw_one(idx, label);
                    }
                }
            });
        });
    changed
}

pub fn selectable_row(
    ui: &mut Ui,
    theme: MonoTheme,
    icon: Option<IconKind>,
    title: &str,
    subtitle: Option<&str>,
    selected: bool,
    right_chevron: bool,
) -> bool {
    let min_h = if subtitle.is_some() { 42.0 } else { 34.0 };
    let desired = Vec2::new(ui.available_width(), min_h);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(8), theme.hover);
    }
    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(2.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if let Some(kind) = icon {
        icon_tile(&mut row_ui, theme, kind);
        row_ui.add_space(10.0);
    }
    row_ui.vertical(|ui| {
        ui.label(bold_text(title, 13.0, theme.text));
        if let Some(sub) = subtitle {
            ui.label(reg_text(sub, 11.5, theme.muted));
        }
    });
    row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if selected {
            check_circle(ui, theme);
        } else if right_chevron {
            let (chev_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            draw_icon(ui.painter(), chev_rect, IconKind::Chevron, theme.muted);
        }
    });
    resp.clicked()
}

pub fn keycap_badge(ui: &mut Ui, theme: MonoTheme, text: &str) {
    Frame::NONE
        .fill(theme.tile_bg)
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(bold_text(text, 12.0, theme.text));
        });
}

pub fn progress_meter(ui: &mut Ui, theme: MonoTheme, fraction: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), theme.tile_bg);
    let fill_w = (rect.width() * fraction.clamp(0.0, 1.0)).max(if fraction > 0.0 { 4.0 } else { 0.0 });
    let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
    ui.painter().rect_filled(fill_rect, CornerRadius::same(3), theme.active_bg);
}
