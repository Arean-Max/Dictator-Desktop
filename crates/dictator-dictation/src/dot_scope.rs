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
