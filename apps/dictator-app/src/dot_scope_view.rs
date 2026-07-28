use dictator_dictation::{DotScopeSimulation, DotScopeStage};
use eframe::egui::{self, Color32, CornerRadius, Sense, Stroke, Vec2};

use crate::theme::{accent_blue, accent_rose, MonoTheme};

pub fn paint_dot_scope(ui: &mut egui::Ui, theme: MonoTheme, sim: &mut DotScopeSimulation, dt: f32, loudness: f32) {
    let stage = sim.stage;
    let cols = sim.tuning.columns;
    let rows = sim.tuning.rows;
    let pitch = sim.tuning.spacing;
    let (pose, dots) = sim.step(dt, loudness);
    let width = (pose.width * 1.45).max(112.0);
    let height = (pose.height * 1.35).max(34.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let radius = CornerRadius::same((height * 0.5).round() as u8);
    let plate = if theme.dark { Color32::from_rgb(16, 16, 18) } else { Color32::from_rgb(245, 245, 248) };
    let rim = if theme.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 26) } else { theme.border };
    ui.painter().rect(rect, radius, plate, Stroke::new(1.0, rim), egui::StrokeKind::Inside);

    let tint = match stage {
        DotScopeStage::Processing => accent_blue(),
        DotScopeStage::Failed => accent_rose(),
        _ => theme.text,
    };
    let center = rect.center();
    let cx = (cols as f32 - 1.0) * 0.5;
    let cy = (rows as f32 - 1.0) * 0.5;
    for r in 0..rows {
        for c in 0..cols {
            let power = dots[r * cols + c];
            let dx = (c as f32 - cx) * pitch * 1.15;
            let dy = (r as f32 - cy) * pitch * 1.15;
            let pos = egui::pos2(center.x + dx, center.y + dy);
            let alpha = (0.08 + 0.92 * power.powf(0.85)).clamp(0.0, 1.0);
            let dot_r = (0.65 + 0.55 * power.powf(0.6)) * 1.1;
            if power > 0.12 {
                ui.painter().circle_filled(pos, dot_r * 1.85, tint.linear_multiply(0.14 * power * pose.glow));
            }
            ui.painter().circle_filled(pos, dot_r, tint.linear_multiply(alpha));
        }
    }
}
