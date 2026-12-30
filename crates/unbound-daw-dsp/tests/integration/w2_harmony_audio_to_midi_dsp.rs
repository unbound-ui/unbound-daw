use std::f32::consts::TAU;

use unbound_daw_dsp::audio_to_harmony::{BENCHMARK_MIN_ACCURACY, run_whitebox_harmony_benchmark};
use unbound_daw_dsp::audio_to_midi::{AudioToMidiConfig, AudioToMidiMode, extract_audio_to_midi};

fn synth_drums_pattern(sample_rate_hz: u32) -> Vec<f32> {
    let len = sample_rate_hz as usize * 2;
    let mut out = vec![0.0_f32; len];
    let step = (sample_rate_hz as usize) / 2;
    for hit in 0..4 {
        let start = hit * step;
        let is_kick = hit % 2 == 0;
        for i in 0..((sample_rate_hz as usize) / 10) {
            if start + i >= len {
                break;
            }
            let t = i as f32 / sample_rate_hz as f32;
            let env = (-t * 28.0).exp();
            let sample = if is_kick {
                let freq = 140.0 * (-t * 20.0).exp() + 52.0;
                (TAU * freq * t).sin() * env * 0.85
            } else {
                let tone = (TAU * 210.0 * t).sin();
                let metallic = (TAU * 1850.0 * t).sin() * 0.45 + (TAU * 3420.0 * t).sin() * 0.35;
                (tone * 0.5 + metallic) * env * 0.75
            };
            out[start + i] += sample;
        }
    }
    out
}

fn synth_melody_phrase(sample_rate_hz: u32) -> Vec<f32> {
    let freqs = [261.63_f32, 293.66, 329.63, 392.00];
    let seg = (sample_rate_hz as usize) / 2;
    let mut out = Vec::with_capacity(seg * freqs.len());
    for f in freqs {
        for i in 0..seg {
            let t = i as f32 / sample_rate_hz as f32;
            let env = (t * 40.0).min(1.0) * ((0.5 - t) * 30.0).clamp(0.0, 1.0);
            out.push(((TAU * f * t).sin() + 0.25 * (TAU * f * 2.0 * t).sin()) * 0.5 * env);
        }
    }
    out
}

fn synth_harmony_progression(sample_rate_hz: u32) -> Vec<f32> {
    let chords: [&[f32]; 2] = [&[261.63, 329.63, 392.00], &[220.00, 261.63, 329.63]];
    let seg = sample_rate_hz as usize;
    let mut out = Vec::with_capacity(seg * chords.len());
    for chord in chords {
        for i in 0..seg {
            let t = i as f32 / sample_rate_hz as f32;
            let env = (t * 25.0).min(1.0) * ((1.0 - t) * 20.0).clamp(0.0, 1.0);
            let mut acc = 0.0_f32;
            for &f in chord {
                acc += (TAU * f * t).sin() + 0.3 * (TAU * f * 2.0 * t).sin();
            }
            out.push((acc / chord.len() as f32) * 0.45 * env);
        }
    }
    out
}

#[test]
fn w2_harmony_cqt_hmm_whitebox_benchmark_meets_92_percent_gate() {
    let report = run_whitebox_harmony_benchmark().expect("whitebox harmony benchmark");
    assert!(
        report.overall_accuracy >= BENCHMARK_MIN_ACCURACY,
        "whitebox harmony benchmark accuracy {:.4} below {:.4}",
        report.overall_accuracy,
        BENCHMARK_MIN_ACCURACY
    );
    assert!(
        report.overall_accuracy >= 0.92,
        "whitebox harmony benchmark accuracy {:.4} below 0.92 hard gate",
        report.overall_accuracy
    );
}

#[test]
fn w2_audio_to_midi_three_modes_are_100_percent_deterministic() {
    let sr = 22_050_u32;
    let cases = [
        (AudioToMidiMode::Drums, synth_drums_pattern(sr)),
        (AudioToMidiMode::Melody, synth_melody_phrase(sr)),
        (AudioToMidiMode::Harmony, synth_harmony_progression(sr)),
    ];

    for (mode, samples) in cases {
        let cfg = AudioToMidiConfig {
            mode,
            target_bpm_milli: 120_000,
            ..AudioToMidiConfig::default()
        };
        let run_a = extract_audio_to_midi(&samples, sr, &cfg).expect("extract run A");
        let run_b = extract_audio_to_midi(&samples, sr, &cfg).expect("extract run B");
        assert_eq!(run_a.clip.notes, run_b.clip.notes);
        assert_eq!(run_a.transients, run_b.transients);
        assert_eq!(run_a.preview, run_b.preview);
        assert!(!run_a.clip.notes.is_empty());
    }
}
