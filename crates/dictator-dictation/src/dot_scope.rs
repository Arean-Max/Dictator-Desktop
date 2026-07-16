use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DotScopeStage {
    Recording,
    Processing,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DotScopeTuning {
    pub columns: usize,
    pub rows: usize,
    pub spacing: f32,
    pub width: f32,
    pub processing_width: f32,
    pub height: f32,
    pub glow: f32,
}

impl Default for DotScopeTuning {
    fn default() -> Self {
        Self {
            columns: 43,
            rows: 9,
            spacing: 2.6,
            width: 112.0,
            processing_width: 76.0,
            height: 26.0,
            glow: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DotScopePose {
    pub width: f32,
    pub height: f32,
    pub glow: f32,
    pub live: f32,
    pub cool: f32,
}

pub struct DotScopeSimulation {
    pub tuning: DotScopeTuning,
    pub stage: DotScopeStage,
    elapsed: f32,
    envelope: f32,
    dots: Vec<f32>,
}

impl DotScopeSimulation {
    pub fn new(tuning: DotScopeTuning) -> Self {
        let count = tuning.columns * tuning.rows;
        Self { tuning, stage: DotScopeStage::Recording, elapsed: 0.0, envelope: 0.0, dots: vec![0.0; count] }
    }

    pub fn step(&mut self, dt: f32, loudness: f32) -> (DotScopePose, &[f32]) {
        let h = dt.clamp(0.001, 0.05);
        self.elapsed += h;
        let rate = if loudness > self.envelope { 24.0 } else { 8.0 };
        self.envelope += (loudness.clamp(0.0, 1.0) - self.envelope) * (1.0 - (-h * rate).exp());
        let cols = self.tuning.columns;
        let rows = self.tuning.rows;
        let mid_r = (rows as f32 - 1.0) * 0.5;
        let mid_c = (cols as f32 - 1.0) * 0.5;
        for r in 0..rows {
            let dy = ((r as f32 - mid_r) / mid_r.max(1.0)).abs();
            for c in 0..cols {
                let nx = (c as f32 - mid_c) / mid_c.max(1.0);
                let wave = match self.stage {
                    DotScopeStage::Recording => {
                        let carrier = (nx * 4.5 - self.elapsed * 5.2).sin().abs();
                        (0.18 + 0.82 * self.envelope) * (1.0 - dy * 0.72) * (0.35 + 0.65 * carrier)
                    }
                    DotScopeStage::Processing => {
                        let sweep = ((nx * 1.4 - (self.elapsed * 1.6) % 2.4 + 1.2) * 3.0).powi(2);
                        (-sweep).exp() * (1.0 - dy * 0.65)
                    }
                    DotScopeStage::Done | DotScopeStage::Failed => 0.08 * (1.0 - dy * 0.8),
                };
                let idx = r * cols + c;
                let prev = self.dots[idx];
                self.dots[idx] = prev + (wave.clamp(0.0, 1.0) - prev) * (1.0 - (-h * 18.0).exp());
            }
        }
        let pose = DotScopePose {
            width: if self.stage == DotScopeStage::Processing { self.tuning.processing_width } else { self.tuning.width },
            height: self.tuning.height,
            glow: (self.tuning.glow * (0.35 + 0.65 * self.envelope)).min(1.15),
            live: if self.stage == DotScopeStage::Recording { 1.0 } else { 0.0 },
            cool: if self.stage == DotScopeStage::Processing { 1.0 } else { 0.0 },
        };
        (pose, &self.dots)
    }
}

