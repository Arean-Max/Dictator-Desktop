use std::f32::consts::TAU;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_dictation::{
    accept_cleanup_digit_guard, curated_whisper_languages, curated_whisper_models,
    dictation_timeout_secs, encode_wav_pcm16, load_vocabulary_file, normalize_whisper_lang_code,
    save_vocabulary_file, synthesize_tone_wav, transcribe_local_whisper_with_hints,
    voice_message_timeout_secs, voiced_seconds, window_rms_dbfs, DictationHistory,
    DictationTone, DictationVocabulary, DotScopeSimulation, DotScopeStage, DotScopeTuning,
    MAX_WHISPER_WAV_BYTES, SAMPLE_RATE,
};

#[test]
fn audio_vad_wav_and_dot_scope_step() {
    let silence = vec![0.0f32; SAMPLE_RATE as usize];
    assert!(window_rms_dbfs(&silence) < -90.0);
    assert_eq!(voiced_seconds(&silence), 0.0);

    let mut speech = vec![0.0f32; SAMPLE_RATE as usize];
    for (i, s) in speech.iter_mut().enumerate().skip(4000).take(8000) {
        *s = 0.25 * (TAU * 440.0 * i as f32 / SAMPLE_RATE as f32).sin();
    }
    assert!(voiced_seconds(&speech) >= 0.3);

    let wav = encode_wav_pcm16(&speech[..160]);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(wav.len(), 44 + 320);

    let tone_wav = synthesize_tone_wav(DictationTone::Start, 60);
    assert_eq!(&tone_wav[0..4], b"RIFF");
    assert!(tone_wav.len() > 200);

    let mut sim = DotScopeSimulation::new(DotScopeTuning::default());
    let (pose, dots) = sim.step(0.016, 0.8);
    assert_eq!(dots.len(), 43 * 9);
    assert_eq!(pose.width, 112.0);
    sim.stage = DotScopeStage::Processing;
    let (proc_pose, _) = sim.step(0.016, 0.0);
    assert_eq!(proc_pose.width, 76.0);
}

#[test]
fn vocabulary_history_shortlist_and_wav_limit() {
    let raw = "whisp -> whisper ai\nwhisper -> local\nDictator\nbad -> one -> two\n";
    let (terms, pre_rej) = DictationVocabulary::parse_lines(raw, 100);
    assert_eq!(pre_rej.len(), 1);
    let vocab = DictationVocabulary::compile(&terms, pre_rej);
    assert!(!vocab.rejected.is_empty());

    let (clean_terms, clean_rej) = DictationVocabulary::parse_lines("whisp -> whisper\nAIMLAPI\n", 100);
    let clean_vocab = DictationVocabulary::compile(&clean_terms, clean_rej);
    assert!(clean_vocab.rejected.is_empty());
    assert_eq!(clean_vocab.apply("Whisp rocks. whispering stays."), "Whisper rocks. whispering stays.");
    assert!(clean_vocab.format_cleanup_system_prompt("Clean.").contains("AIMLAPI"));

    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dictator-vocab-test-{ts}"));
    let file = dir.join("vocabulary.json");
    save_vocabulary_file(&file, &clean_terms).unwrap();
    let loaded = load_vocabulary_file(&file).unwrap();
    assert_eq!(loaded.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);

    let mut hist = DictationHistory::new(2);
    hist.record("one", 1);
    hist.record("two", 2);
    hist.record("three", 3);
    assert_eq!(hist.latest(), Some("three"));
    assert_eq!(hist.entries().len(), 2);
    hist.set_limit(0);
    assert!(hist.entries().is_empty());

    assert_eq!(normalize_whisper_lang_code("auto"), "auto");
    assert_eq!(normalize_whisper_lang_code("ru-RU"), "ru");
    assert!(curated_whisper_models().len() >= 3);
    assert!(curated_whisper_languages().iter().any(|l| l.code == "ru"));

    let too_many_samples = (MAX_WHISPER_WAV_BYTES / 2) + 512;
    let oversized: Vec<f32> = (0..too_many_samples)
        .map(|i| {
            if i < too_many_samples / 3 {
                0.0
            } else if (i / 20) % 2 == 0 {
                0.25
            } else {
                -0.25
            }
        })
        .collect();
    let model_dummy = std::env::temp_dir().join("nonexistent-whisper.bin");
    let err = transcribe_local_whisper_with_hints(&oversized, &model_dummy, "auto", &[], &[], None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("too long"));

    assert_eq!(voice_message_timeout_secs("ggml-tiny.bin"), 180);
    assert_eq!(voice_message_timeout_secs("ggml-small.bin"), 360);
    assert_eq!(voice_message_timeout_secs("ggml-large-v3.bin"), 540);
    assert!(dictation_timeout_secs(16_000, "ggml-large-v3.bin") >= 120);

    assert_eq!(
        accept_cleanup_digit_guard("Call 415 555 0199 now", "Call 415 555 0100 now."),
        "Call 415 555 0199 now"
    );
    assert_eq!(
        accept_cleanup_digit_guard("Call 415 555 0199 now", "Call 415-555-0199 now."),
        "Call 415-555-0199 now."
    );
}
