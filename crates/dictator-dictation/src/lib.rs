pub mod audio;
pub mod capture;
pub mod dot_scope;
pub mod transcribe;

pub use audio::{encode_wav_pcm16, voiced_seconds, window_rms_dbfs, SAMPLE_RATE};
pub use capture::AudioCapture;
pub use dot_scope::{DotScopePose, DotScopeSimulation, DotScopeStage, DotScopeTuning};
pub use transcribe::{transcribe_local_whisper, transcribe_local_whisper_with_bin};
