pub mod audio;
pub mod capture;
pub mod dot_scope;
pub mod history;
pub mod transcribe;
pub mod vocabulary;

pub use audio::{
    encode_wav_pcm16, synthesize_tone_wav, voiced_seconds, wav_byte_count, window_rms_dbfs,
    DictationTone, MAX_WHISPER_WAV_BYTES, SAMPLE_RATE,
};
pub use capture::{list_input_devices, AudioCapture};
pub use dot_scope::{DotScopePose, DotScopeSimulation, DotScopeStage, DotScopeTuning};
pub use history::{
    curated_whisper_languages, curated_whisper_models, dictation_timeout_secs,
    normalize_whisper_lang_code, voice_message_timeout_secs, whisper_timeout_multiplier,
    DictationHistory, DictationHistoryEntry, WhisperLanguageOption, WhisperModelPreset,
};
pub use transcribe::{
    transcribe_local_whisper, transcribe_local_whisper_with_bin, transcribe_local_whisper_with_hints,
    transcribe_local_whisper_with_timeout, transcribe_voice_message_with_bin,
};
pub use vocabulary::{
    accept_cleanup_digit_guard, load_vocabulary_file, save_vocabulary_file, DictationTerm,
    DictationVocabulary, RejectedVocabLine, VocabRejection,
};
