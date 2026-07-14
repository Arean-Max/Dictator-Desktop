pub const SAMPLE_RATE: u32 = 16_000;
const WINDOW_SAMPLES: usize = 480;
const VOICED_ABOVE_FLOOR_DB: f32 = 8.0;
const VOICED_MIN_DBFS: f32 = -60.0;

pub fn window_rms_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let n = samples.len() as f64;
    let mean = samples.iter().map(|&s| f64::from(s)).sum::<f64>() / n;
    let var = samples.iter().map(|&s| (f64::from(s) - mean).powi(2)).sum::<f64>() / n;
    20.0 * (var.sqrt().max(1e-6) as f32).log10()
}

pub fn voiced_seconds(samples: &[f32]) -> f64 {
    let mut levels: Vec<f32> = samples
        .chunks_exact(WINDOW_SAMPLES)
        .map(window_rms_dbfs)
        .collect();
    if levels.is_empty() {
        return 0.0;
    }
    let mut sorted = levels.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let floor = sorted[sorted.len() / 5];
    let threshold = (floor + VOICED_ABOVE_FLOOR_DB).max(VOICED_MIN_DBFS);
    levels.retain(|&db| db >= threshold);
    (levels.len() * WINDOW_SAMPLES) as f64 / f64::from(SAMPLE_RATE)
}

pub fn encode_wav_pcm16(samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}
