use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::CoreError;

use crate::audio::{encode_wav_pcm16, voiced_seconds, wav_byte_count, MAX_WHISPER_WAV_BYTES};
use crate::history::normalize_whisper_lang_code;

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
    transcribe_local_whisper_with_bin(samples, model_path, language, None)
}

pub fn transcribe_local_whisper_with_bin(
    samples: &[f32],
    model_path: &Path,
    language: &str,
    binary: Option<&Path>,
) -> Result<String, CoreError> {
    transcribe_local_whisper_with_hints(samples, model_path, language, &[], &[], binary)
}

pub fn transcribe_local_whisper_with_hints(
    samples: &[f32],
    model_path: &Path,
    language: &str,
    shortlist: &[String],
    hints: &[String],
    binary: Option<&Path>,
) -> Result<String, CoreError> {
    if voiced_seconds(samples) < 0.15 {
        return Ok(String::new());
    }
    if wav_byte_count(samples.len()) > MAX_WHISPER_WAV_BYTES {
        return Err(CoreError::Config("The dictation is too long for Whisper.".into()));
    }
    if !model_path.exists() {
        return Err(CoreError::Config("whisper model file not downloaded".into()));
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let wav_path = std::env::temp_dir().join(format!("dictator-voice-{stamp}.wav"));
    let _guard = TempFileGuard(wav_path.clone());
    std::fs::write(&wav_path, encode_wav_pcm16(samples))?;
    let bin = match binary {
        Some(p) if p.is_file() => p.to_path_buf(),
        _ => find_whisper_binary().ok_or_else(|| CoreError::Config("whisper-cli binary not found in PATH or bin dir".into()))?,
    };
    let effective_lang = {
        let primary = normalize_whisper_lang_code(language);
        if primary == "auto" && shortlist.len() == 1 {
            normalize_whisper_lang_code(&shortlist[0])
        } else {
            primary
        }
    };
    let mut cmd = Command::new(&bin);
    cmd.args([
        "-m",
        &model_path.to_string_lossy(),
        "-f",
        &wav_path.to_string_lossy(),
        "-l",
        &effective_lang,
        "--no-timestamps",
        "-nt",
    ]);
    if !hints.is_empty() {
        let prompt: String = hints.iter().take(40).cloned().collect::<Vec<_>>().join(", ");
        if !prompt.is_empty() {
            cmd.args(["--prompt", &prompt]);
        }
    }
    if let Some(parent) = bin.parent()
        && !parent.as_os_str().is_empty()
    {
        cmd.current_dir(parent);
        cmd.env("LD_LIBRARY_PATH", parent);
        #[cfg(target_os = "windows")]
        if let Some(cur) = std::env::var_os("PATH") {
            let mut paths = vec![parent.to_path_buf()];
            paths.extend(std::env::split_paths(&cur));
            if let Ok(joined) = std::env::join_paths(paths) {
                cmd.env("PATH", joined);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| CoreError::Io(e.to_string()))?;
    if !out.status.success() {
        return Err(CoreError::Io(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn find_whisper_binary() -> Option<PathBuf> {
    ["whisper-cli", "whisper-cpp", "main"].into_iter().find_map(|name| {
        Command::new(name).arg("--help").output().is_ok().then(|| PathBuf::from(name))
    })
}
