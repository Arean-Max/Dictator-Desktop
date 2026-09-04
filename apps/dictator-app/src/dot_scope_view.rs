use dictator_dictation::{DotScopeSimulation, DotScopeStage};
use eframe::egui::{self, Sense, Vec2};

use crate::theme::MonoTheme;

pub fn paint_dot_scope(
    ui: &mut egui::Ui,
    theme: MonoTheme,
    sim: &mut DotScopeSimulation,
    dt: f32,
    loudness: f32,
) {
    let stage = sim.stage;
    let raw_cols = sim.tuning.columns.max(1);
    let _ = sim.step(dt, loudness);
    let cols = 11usize;
    let rows = 5usize;
    let width = 72.0;
    let height = 20.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    let tint = match stage {
        DotScopeStage::Processing => theme.muted,
        DotScopeStage::Failed => theme.danger,
        _ => theme.text,
    };
    let center = rect.center();
    let cx = (cols as f32 - 1.0) * 0.5;
    let cy = (rows as f32 - 1.0) * 0.5;
    let pitch_x = (width - 8.0) / (cols as f32 - 1.0);
    let pitch_y = (height - 4.0) / (rows as f32 - 1.0);
    let bar_heights: [usize; 11] = [1, 3, 2, 5, 3, 5, 4, 5, 2, 3, 1];
    let pulse = if loudness > 0.18 { 1.0 } else { 0.94 };
    let _ = raw_cols;

    for (c, &span) in bar_heights.iter().enumerate() {
        let half = (span as f32 - 1.0) * 0.5 * pulse;
        for r in 0..rows {
            let dist_y = (r as f32 - cy).abs();
            if dist_y <= half + 0.05 {
                let dx = (c as f32 - cx) * pitch_x;
                let dy = (r as f32 - cy) * pitch_y;
                let pos = egui::pos2(center.x + dx, center.y + dy);
                let alpha = if span >= 3 { 1.0 } else { 0.85 };
                ui.painter().circle_filled(pos, 1.30, tint.linear_multiply(alpha));
            }
        }
    }
}
