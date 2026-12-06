pub mod audio;
pub mod capture;
pub mod dot_scope;
pub mod transcribe;

pub use audio::{encode_wav_pcm16, synthesize_tone_wav, voiced_seconds, window_rms_dbfs, DictationTone, SAMPLE_RATE};
pub use capture::{list_input_devices, AudioCapture};
pub use dot_scope::{DotScopePose, DotScopeSimulation, DotScopeStage, DotScopeTuning};
pub use transcribe::{transcribe_local_whisper, transcribe_local_whisper_with_bin};
