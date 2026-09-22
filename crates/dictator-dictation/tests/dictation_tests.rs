use std::f32::consts::TAU;

use dictator_dictation::{
    encode_wav_pcm16, synthesize_tone_wav, voiced_seconds, window_rms_dbfs, DictationTone,
    DotScopeSimulation, DotScopeStage, DotScopeTuning, SAMPLE_RATE,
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
