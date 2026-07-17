use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::CoreError;

use crate::audio::{encode_wav_pcm16, voiced_seconds};

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn transcribe_local_whisper(
    samples: &[f32],
    model_path: &Path,
    language: &str,
) -> Result<String, CoreError> {
    if voiced_seconds(samples) < 0.15 {
        return Ok(String::new());
    }
    if !model_path.exists() {
        return Err(CoreError::Config("whisper model file not downloaded".into()));
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let wav_path = std::env::temp_dir().join(format!("dictator-voice-{stamp}.wav"));
    let _guard = TempFileGuard(wav_path.clone());
    std::fs::write(&wav_path, encode_wav_pcm16(samples))?;
    let bin = find_whisper_binary().ok_or_else(|| CoreError::Config("whisper-cli binary not found in PATH".into()))?;
    let out = Command::new(bin)
        .args(["-m", &model_path.to_string_lossy(), "-f", &wav_path.to_string_lossy(), "-l", language, "--no-timestamps", "-nt"])
        .output()
        .map_err(|e| CoreError::Io(e.to_string()))?;
    if !out.status.success() {
        return Err(CoreError::Io(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn find_whisper_binary() -> Option<&'static str> {
    ["whisper-cli", "whisper-cpp", "main"].into_iter().find(|name| {
        Command::new(name).arg("--help").output().is_ok()
    })
}
