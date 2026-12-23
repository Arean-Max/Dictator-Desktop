use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dictator_core::CoreError;

use crate::audio::{encode_wav_pcm16, voiced_seconds, wav_byte_count, MAX_WHISPER_WAV_BYTES};
use crate::history::{
    dictation_timeout_secs, normalize_whisper_lang_code, voice_message_timeout_secs,
};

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
    let timeout_secs = dictation_timeout_secs(samples.len(), &model_path.to_string_lossy());
    transcribe_local_whisper_with_timeout(
        samples,
        model_path,
        language,
        shortlist,
        hints,
        binary,
        timeout_secs,
    )
}

pub fn transcribe_voice_message_with_bin(
    samples: &[f32],
    model_path: &Path,
    language: &str,
    binary: Option<&Path>,
) -> Result<String, CoreError> {
    let timeout_secs = voice_message_timeout_secs(&model_path.to_string_lossy());
    transcribe_local_whisper_with_timeout(
        samples,
        model_path,
        language,
        &[],
        &[],
        binary,
        timeout_secs,
    )
}

pub fn transcribe_local_whisper_with_timeout(
    samples: &[f32],
    model_path: &Path,
    language: &str,
    shortlist: &[String],
    hints: &[String],
    binary: Option<&Path>,
    timeout_secs: u64,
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
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| CoreError::Io(e.to_string()))?;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(5));
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return Err(CoreError::Io(format!(
                        "whisper transcription timed out after {timeout_secs}s"
                    )));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CoreError::Io(err.to_string()));
            }
        }
    };
    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();
    if !status.success() {
        return Err(CoreError::Io(
            String::from_utf8_lossy(&stderr_bytes).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&stdout_bytes).trim().to_string())
}

fn find_whisper_binary() -> Option<PathBuf> {
    ["whisper-cli", "whisper-cpp", "main"].into_iter().find_map(|name| {
        Command::new(name).arg("--help").output().is_ok().then(|| PathBuf::from(name))
    })
}
