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
    let total_cols = sim.tuning.columns.max(1);
    let (_pose, cells) = sim.step(dt, loudness);
    let cols = 13usize;
    let rows = 5usize;
    let width = 76.0;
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
    let base_bars: [f32; 13] = [1.0, 2.2, 3.6, 2.4, 4.8, 3.4, 5.0, 3.6, 4.8, 2.8, 3.4, 2.0, 1.0];

    for c in 0..cols {
        let src_c = (c * total_cols) / cols;
        let sim_amp = cells
            .get(src_c)
            .map(|&v| v)
            .unwrap_or(loudness);
        let gain = 0.65 + (sim_amp.max(loudness) * 0.85).min(0.65);
        let span = (base_bars[c] * gain).clamp(1.0, 5.0);
        let half = (span - 1.0) * 0.5;
        for r in 0..rows {
            let dist_y = (r as f32 - cy).abs();
            if dist_y <= half + 0.15 {
                let dx = (c as f32 - cx) * pitch_x;
                let dy = (r as f32 - cy) * pitch_y;
                let pos = egui::pos2(center.x + dx, center.y + dy);
                let alpha = (1.0 - (dist_y / (half + 1.0)) * 0.28).clamp(0.45, 1.0);
                let rad = if dist_y < 0.6 { 1.38 } else { 1.24 };
                ui.painter().circle_filled(pos, rad, tint.linear_multiply(alpha));
            }
        }
    }
}
