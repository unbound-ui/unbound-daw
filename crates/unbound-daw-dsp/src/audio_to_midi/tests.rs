use std::collections::BTreeSet;
use std::f64::consts::PI;

use unbound_daw_core::timebase::PPQ;

use crate::{DeterministicRng, RenderSeed};

use super::config::{
    AudioToMidiConfig, AudioToMidiError, AudioToMidiMode, DrumHitKind, GM_DRUM_CLOSED_HIHAT,
    GM_DRUM_KICK, GM_DRUM_OPEN_HIHAT, GM_DRUM_SNARE, QuantizeGrid, RawNoteEvent, ticks_to_seconds,
};
use super::quantize::{postprocess_notes, quantize_tick};
use super::{extract_audio_to_midi, extract_stereo_to_midi};

const TEST_SR: u32 = 44_100;

fn midi_to_hz(midi: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)
}

fn add_kick(buf: &mut [f32], start: usize, sr: f64, amp: f64) {
    let len = (sr * 0.18) as usize;
    let mut phase = 0.0;
    for i in 0..len {
        let idx = start + i;
        if idx >= buf.len() {
            break;
        }
        let t = (i as f64) / sr;
        let freq = 52.0 + 75.0 * (-t / 0.018).exp();
        phase += 2.0 * PI * freq / sr;
        let env = (-t / 0.065).exp() * (1.0 - (-t / 0.0015).exp());
        buf[idx] += (amp * env * phase.sin()) as f32;
    }
}

fn add_snare(buf: &mut [f32], start: usize, sr: f64, amp: f64, rng: &mut DeterministicRng) {
    let len = (sr * 0.16) as usize;
    let mut lp1 = 0.0_f64;
    let mut lp2 = 0.0_f64;
    let mut hp_prev_in = 0.0_f64;
    let mut hp_prev_out = 0.0_f64;
    let alpha_lp = 0.28;
    let alpha_hp = 0.88;

    for i in 0..len {
        let idx = start + i;
        if idx >= buf.len() {
            break;
        }
        let t = (i as f64) / sr;
        let body = (2.0 * PI * 200.0 * t).sin() * (-t / 0.040).exp();
        let white = rng.next_f64_bipolar();
        let hp = alpha_hp * (hp_prev_out + white - hp_prev_in);
        hp_prev_in = white;
        hp_prev_out = hp;
        lp1 += alpha_lp * (hp - lp1);
        lp2 += alpha_lp * (lp1 - lp2);
        let noise = lp2 * 2.2 * (-t / 0.055).exp();
        let env = 1.0 - (-t / 0.001).exp();
        buf[idx] += (amp * env * (0.45 * body + 0.85 * noise)) as f32;
    }
}

fn add_hihat(
    buf: &mut [f32],
    start: usize,
    sr: f64,
    amp: f64,
    decay_sec: f64,
    rng: &mut DeterministicRng,
) {
    let len = (sr * (decay_sec * 4.5)).min(sr * 0.45) as usize;
    let mut prev1_in = 0.0_f64;
    let mut prev1_out = 0.0_f64;
    let mut prev2_in = 0.0_f64;
    let mut prev2_out = 0.0_f64;
    let alpha = 0.32;

    for i in 0..len {
        let idx = start + i;
        if idx >= buf.len() {
            break;
        }
        let t = (i as f64) / sr;
        let white = rng.next_f64_bipolar();
        let h1 = alpha * (prev1_out + white - prev1_in);
        prev1_in = white;
        prev1_out = h1;
        let h2 = alpha * (prev2_out + h1 - prev2_in);
        prev2_in = h1;
        prev2_out = h2;
        let env = (-t / decay_sec).exp() * (1.0 - (-t / 0.001).exp());
        buf[idx] += (amp * env * h2 * 1.8) as f32;
    }
}

fn add_harmonic_note(
    buf: &mut [f32],
    start: usize,
    len: usize,
    sr: f64,
    midi: u8,
    amp: f64,
    harmonics: &[f64],
) {
    let f0 = midi_to_hz(midi);
    let fade = ((sr * 0.006) as usize).max(1).min(len / 4);
    for i in 0..len {
        let idx = start + i;
        if idx >= buf.len() {
            break;
        }
        let t = (i as f64) / sr;
        let env = if i < fade {
            (i as f64) / (fade as f64)
        } else if i + fade >= len {
            ((len - i) as f64) / (fade as f64)
        } else {
            1.0
        };
        let mut sample = 0.0;
        for (h_idx, &weight) in harmonics.iter().enumerate() {
            let h_num = (h_idx + 1) as f64;
            let freq = f0 * h_num;
            if freq < sr * 0.45 {
                sample += weight * (2.0 * PI * freq * t).sin();
            }
        }
        buf[idx] += (amp * env * sample) as f32;
    }
}

#[test]
fn drums_mode_achieves_high_classification_accuracy_and_gm_mapping() {
    let sr = f64::from(TEST_SR);
    let pattern = [
        DrumHitKind::Kick,
        DrumHitKind::ClosedHiHat,
        DrumHitKind::Snare,
        DrumHitKind::ClosedHiHat,
        DrumHitKind::Kick,
        DrumHitKind::OpenHiHat,
        DrumHitKind::Snare,
        DrumHitKind::ClosedHiHat,
        DrumHitKind::Kick,
        DrumHitKind::ClosedHiHat,
        DrumHitKind::Snare,
        DrumHitKind::OpenHiHat,
        DrumHitKind::Kick,
        DrumHitKind::ClosedHiHat,
        DrumHitKind::Snare,
        DrumHitKind::ClosedHiHat,
        DrumHitKind::Kick,
        DrumHitKind::OpenHiHat,
        DrumHitKind::Snare,
        DrumHitKind::ClosedHiHat,
    ];
    let step_sec = 0.35;
    let lead_in_sec = 0.05;
    let total_sec = lead_in_sec + (pattern.len() as f64) * step_sec + 0.5;
    let mut buf = vec![0.0_f32; (sr * total_sec) as usize];
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(488_001));

    let mut expected: Vec<(f64, u8)> = Vec::with_capacity(pattern.len());
    for (idx, &kind) in pattern.iter().enumerate() {
        let onset_sec = lead_in_sec + (idx as f64) * step_sec;
        let onset_sample = (onset_sec * sr) as usize;
        match kind {
            DrumHitKind::Kick => add_kick(&mut buf, onset_sample, sr, 0.85),
            DrumHitKind::Snare => add_snare(&mut buf, onset_sample, sr, 0.75, &mut rng),
            DrumHitKind::ClosedHiHat => {
                add_hihat(&mut buf, onset_sample, sr, 0.55, 0.022, &mut rng);
            }
            DrumHitKind::OpenHiHat => {
                add_hihat(&mut buf, onset_sample, sr, 0.55, 0.175, &mut rng);
            }
            DrumHitKind::MidTom => {}
        }
        expected.push((onset_sec, kind.gm_midi_pitch()));
    }

    let config = AudioToMidiConfig {
        mode: AudioToMidiMode::Drums,
        sensitivity: 0.60,
        quantize_grid: QuantizeGrid::Off,
        quantize_strength: 0.0,
        min_note_duration_ticks: 60,
        max_polyphony: 4,
        target_bpm_milli: 120_000,
    };

    let result = extract_audio_to_midi(&buf, TEST_SR, &config).expect("drums extraction");
    assert!(result.clip.validate().is_ok());
    assert_eq!(result.clip.notes.len(), result.preview.note_count);

    let extracted: Vec<(f64, u8)> = result
        .clip
        .notes
        .values()
        .map(|n| {
            (
                ticks_to_seconds(n.start_offset.get(), config.target_bpm_milli),
                n.pitch.get(),
            )
        })
        .collect();

    let mut correct = 0usize;
    for &(exp_time, exp_pitch) in &expected {
        let matched = extracted
            .iter()
            .any(|&(t, p)| (t - exp_time).abs() <= 0.030 && p == exp_pitch);
        if matched {
            correct += 1;
        }
    }

    let accuracy = (correct as f64) / (expected.len() as f64);
    assert!(
        accuracy >= 0.95,
        "drum classification accuracy {accuracy:.3} ({correct}/{}) below 0.95; extracted={extracted:?}",
        expected.len()
    );

    let detected_pitches: BTreeSet<u8> = extracted.iter().map(|&(_, p)| p).collect();
    assert!(detected_pitches.contains(&GM_DRUM_KICK));
    assert!(detected_pitches.contains(&GM_DRUM_SNARE));
    assert!(detected_pitches.contains(&GM_DRUM_CLOSED_HIHAT));
    assert!(detected_pitches.contains(&GM_DRUM_OPEN_HIHAT));
}

#[test]
fn melody_mode_tracks_scale_with_zero_semitone_error_and_tight_segmentation() {
    let sr = f64::from(TEST_SR);
    let scale_notes: [(u8, f64, f64, f64); 8] = [
        (60, 0.10, 0.40, 0.55),
        (62, 0.50, 0.80, 0.60),
        (64, 0.90, 1.20, 0.65),
        (65, 1.30, 1.60, 0.50),
        (67, 1.70, 2.00, 0.70),
        (69, 2.10, 2.40, 0.62),
        (71, 2.50, 2.80, 0.58),
        (72, 2.90, 3.25, 0.75),
    ];
    let total_sec = 3.50;
    let mut buf = vec![0.0_f32; (sr * total_sec) as usize];
    let harmonics = [1.0, 0.35, 0.18, 0.08];

    for &(midi, start_sec, end_sec, amp) in &scale_notes {
        let start = (start_sec * sr).round() as usize;
        let len = ((end_sec - start_sec) * sr).round() as usize;
        add_harmonic_note(&mut buf, start, len, sr, midi, amp * 0.5, &harmonics);
    }

    let config = AudioToMidiConfig {
        mode: AudioToMidiMode::Melody,
        sensitivity: 0.60,
        quantize_grid: QuantizeGrid::Off,
        quantize_strength: 0.0,
        min_note_duration_ticks: 60,
        max_polyphony: 1,
        target_bpm_milli: 120_000,
    };

    let result = extract_audio_to_midi(&buf, TEST_SR, &config).expect("melody extraction");
    assert!(result.clip.validate().is_ok());

    let mut extracted: Vec<(u8, f64, f64, u8)> = result
        .clip
        .notes
        .values()
        .map(|n| {
            let start_s = ticks_to_seconds(n.start_offset.get(), config.target_bpm_milli);
            let end_s = ticks_to_seconds(
                n.start_offset.get() + n.duration.get(),
                config.target_bpm_milli,
            );
            (n.pitch.get(), start_s, end_s, n.velocity.get())
        })
        .collect();
    extracted.sort_by(|a, b| a.1.total_cmp(&b.1));

    assert_eq!(
        extracted.len(),
        scale_notes.len(),
        "expected {} melody notes, got {}: {extracted:?}",
        scale_notes.len(),
        extracted.len()
    );

    for (idx, &(exp_midi, exp_start, exp_end, _)) in scale_notes.iter().enumerate() {
        let (got_midi, got_start, got_end, _) = extracted[idx];
        assert_eq!(
            got_midi, exp_midi,
            "note {idx} pitch mismatch: got {got_midi}, expected {exp_midi}"
        );
        let onset_err_ms = (got_start - exp_start).abs() * 1000.0;
        let offset_err_ms = (got_end - exp_end).abs() * 1000.0;
        assert!(
            onset_err_ms <= 25.0,
            "note {idx} onset error {onset_err_ms:.2} ms > 25 ms"
        );
        assert!(
            offset_err_ms <= 25.0,
            "note {idx} offset error {offset_err_ms:.2} ms > 25 ms"
        );
    }
}

#[test]
fn harmony_mode_recovers_triads_and_sevenths_without_octave_false_positives() {
    let sr = f64::from(TEST_SR);
    let chords: [(&[u8], f64, f64); 5] = [
        (&[60, 64, 67], 0.10, 0.75),
        (&[57, 60, 64], 0.90, 1.55),
        (&[53, 57, 60, 64], 1.70, 2.35),
        (&[55, 59, 62, 65], 2.50, 3.15),
        (&[50, 53, 57, 60], 3.30, 3.95),
    ];
    let total_sec = 4.20;
    let mut buf = vec![0.0_f32; (sr * total_sec) as usize];
    let piano_like_harmonics = [1.0, 0.42, 0.22, 0.12];

    for &(pitches, start_sec, end_sec) in &chords {
        let start = (start_sec * sr).round() as usize;
        let len = ((end_sec - start_sec) * sr).round() as usize;
        let per_voice_amp = 0.22;
        for &midi in pitches {
            add_harmonic_note(
                &mut buf,
                start,
                len,
                sr,
                midi,
                per_voice_amp,
                &piano_like_harmonics,
            );
        }
    }

    let config = AudioToMidiConfig {
        mode: AudioToMidiMode::Harmony,
        sensitivity: 0.55,
        quantize_grid: QuantizeGrid::Off,
        quantize_strength: 0.0,
        min_note_duration_ticks: 120,
        max_polyphony: 4,
        target_bpm_milli: 120_000,
    };

    let result = extract_audio_to_midi(&buf, TEST_SR, &config).expect("harmony extraction");
    assert!(result.clip.validate().is_ok());

    let mut total_expected = 0usize;
    let mut total_recalled = 0usize;
    let mut octave_false_positives = 0usize;

    for &(exp_pitches, start_sec, end_sec) in &chords {
        let mid_sec = 0.5 * (start_sec + end_sec);
        let active_pitches: BTreeSet<u8> = result
            .clip
            .notes
            .values()
            .filter(|n| {
                let s = ticks_to_seconds(n.start_offset.get(), config.target_bpm_milli);
                let e = ticks_to_seconds(
                    n.start_offset.get() + n.duration.get(),
                    config.target_bpm_milli,
                );
                s <= mid_sec && e >= mid_sec
            })
            .map(|n| n.pitch.get())
            .collect();

        let exp_set: BTreeSet<u8> = exp_pitches.iter().copied().collect();
        for &p in exp_pitches {
            total_expected += 1;
            if active_pitches.contains(&p) {
                total_recalled += 1;
            }
        }
        for &p in &active_pitches {
            if !exp_set.contains(&p)
                && exp_pitches
                    .iter()
                    .any(|&base| p == base + 12 || p == base + 19 || p == base + 24)
            {
                octave_false_positives += 1;
            }
        }
    }

    let recall = (total_recalled as f64) / (total_expected as f64);
    assert!(
        recall >= 0.90,
        "polyphonic recall {recall:.3} ({total_recalled}/{total_expected}) below 0.90"
    );
    assert_eq!(
        octave_false_positives, 0,
        "unexpected harmonic/octave false positives: {octave_false_positives}"
    );
}

#[test]
fn quantize_strength_min_duration_overlap_and_sensitivity_behave_deterministically() {
    assert_eq!(quantize_tick(100, QuantizeGrid::Off, 1.0), 100);
    assert_eq!(quantize_tick(100, QuantizeGrid::Sixteenth, 0.0), 100);
    assert_eq!(quantize_tick(100, QuantizeGrid::Sixteenth, 0.5), 50);
    assert_eq!(quantize_tick(100, QuantizeGrid::Sixteenth, 1.0), 0);
    assert_eq!(quantize_tick(200, QuantizeGrid::Sixteenth, 1.0), 240);
    assert_eq!(quantize_tick(200, QuantizeGrid::Sixteenth, 0.5), 220);
    assert_eq!(quantize_tick(400, QuantizeGrid::Quarter, 1.0), 0);
    assert_eq!(quantize_tick(600, QuantizeGrid::Quarter, 1.0), PPQ);
    assert_eq!(quantize_tick(300, QuantizeGrid::EighthTriplet, 1.0), 320);

    let raw = vec![
        RawNoteEvent {
            start_tick: 10,
            duration_ticks: 40,
            pitch: 60,
            velocity: 90,
        },
        RawNoteEvent {
            start_tick: 100,
            duration_ticks: 300,
            pitch: 60,
            velocity: 100,
        },
        RawNoteEvent {
            start_tick: 230,
            duration_ticks: 200,
            pitch: 60,
            velocity: 110,
        },
        RawNoteEvent {
            start_tick: 235,
            duration_ticks: 180,
            pitch: 60,
            velocity: 80,
        },
    ];
    let config = AudioToMidiConfig {
        mode: AudioToMidiMode::Melody,
        sensitivity: 0.55,
        quantize_grid: QuantizeGrid::Sixteenth,
        quantize_strength: 1.0,
        min_note_duration_ticks: 60,
        max_polyphony: 4,
        target_bpm_milli: 120_000,
    };

    let processed = postprocess_notes(raw, &config);
    assert_eq!(processed.len(), 2);
    assert_eq!(processed[0].start_tick, 0);
    assert_eq!(processed[0].duration_ticks, 240);
    assert_eq!(processed[1].start_tick, 240);
    assert_eq!(processed[1].velocity, 110);

    let sr = f64::from(TEST_SR);
    let mut buf = vec![0.0_f32; (sr * 1.5) as usize];
    add_harmonic_note(
        &mut buf,
        (sr * 0.1) as usize,
        (sr * 0.35) as usize,
        sr,
        60,
        0.40,
        &[1.0],
    );
    add_harmonic_note(
        &mut buf,
        (sr * 0.7) as usize,
        (sr * 0.35) as usize,
        sr,
        67,
        0.018,
        &[1.0],
    );

    let low_sens = AudioToMidiConfig {
        mode: AudioToMidiMode::Melody,
        sensitivity: 0.15,
        quantize_grid: QuantizeGrid::Off,
        quantize_strength: 0.0,
        min_note_duration_ticks: 60,
        max_polyphony: 1,
        target_bpm_milli: 120_000,
    };
    let high_sens = AudioToMidiConfig {
        sensitivity: 0.90,
        ..low_sens.clone()
    };

    let low_res = extract_audio_to_midi(&buf, TEST_SR, &low_sens).expect("low sensitivity");
    let high_res = extract_audio_to_midi(&buf, TEST_SR, &high_sens).expect("high sensitivity");
    assert_eq!(low_res.clip.notes.len(), 1);
    assert_eq!(high_res.clip.notes.len(), 2);

    let high_res_repeat =
        extract_audio_to_midi(&buf, TEST_SR, &high_sens).expect("deterministic repeat");
    assert_eq!(high_res, high_res_repeat);
}

#[test]
fn validation_and_stereo_and_non_finite_sanitization_work() {
    let cfg = AudioToMidiConfig::default();
    assert_eq!(
        extract_audio_to_midi(&[], TEST_SR, &cfg),
        Err(AudioToMidiError::EmptyAudio)
    );
    assert_eq!(
        extract_audio_to_midi(&[0.0; 1024], 4_000, &cfg),
        Err(AudioToMidiError::InvalidSampleRate(4_000))
    );

    let bad_sens = AudioToMidiConfig {
        sensitivity: f64::NAN,
        ..cfg.clone()
    };
    assert!(matches!(
        extract_audio_to_midi(&[0.0; 1024], TEST_SR, &bad_sens),
        Err(AudioToMidiError::InvalidSensitivity(_))
    ));

    let bad_poly = AudioToMidiConfig {
        max_polyphony: 7,
        ..cfg.clone()
    };
    assert_eq!(
        extract_audio_to_midi(&[0.0; 1024], TEST_SR, &bad_poly),
        Err(AudioToMidiError::InvalidMaxPolyphony(7))
    );

    assert_eq!(
        extract_stereo_to_midi(&[0.0; 100], &[0.0; 200], TEST_SR, &cfg),
        Err(AudioToMidiError::StereoLengthMismatch {
            left: 100,
            right: 200,
        })
    );

    let sr = f64::from(TEST_SR);
    let mut left = vec![0.0_f32; (sr * 0.6) as usize];
    add_harmonic_note(
        &mut left,
        (sr * 0.1) as usize,
        (sr * 0.35) as usize,
        sr,
        69,
        0.5,
        &[1.0],
    );
    left[10] = f32::NAN;
    left[11] = f32::INFINITY;
    let right = left.clone();
    let stereo_res =
        extract_stereo_to_midi(&left, &right, TEST_SR, &cfg).expect("stereo extraction");
    assert!(stereo_res.clip.validate().is_ok());
    assert_eq!(stereo_res.clip.notes.len(), 1);
    assert_eq!(stereo_res.preview.min_pitch, Some(69));
    assert_eq!(stereo_res.preview.max_pitch, Some(69));
}

#[test]
fn melody_velocity_and_harmony_max_polyphony_and_full_determinism() {
    let sr = f64::from(TEST_SR);
    let mut mel_buf = vec![0.0_f32; (sr * 1.4) as usize];
    add_harmonic_note(
        &mut mel_buf,
        (sr * 0.10) as usize,
        (sr * 0.35) as usize,
        sr,
        64,
        0.12,
        &[1.0, 0.3],
    );
    add_harmonic_note(
        &mut mel_buf,
        (sr * 0.65) as usize,
        (sr * 0.35) as usize,
        sr,
        64,
        0.65,
        &[1.0, 0.3],
    );
    let mel_cfg = AudioToMidiConfig {
        mode: AudioToMidiMode::Melody,
        sensitivity: 0.70,
        quantize_grid: QuantizeGrid::Off,
        quantize_strength: 0.0,
        min_note_duration_ticks: 60,
        max_polyphony: 1,
        target_bpm_milli: 120_000,
    };
    let mel_res = extract_audio_to_midi(&mel_buf, TEST_SR, &mel_cfg).expect("melody velocity");
    let mut vels: Vec<(u64, u8)> = mel_res
        .clip
        .notes
        .values()
        .map(|n| (n.start_offset.get(), n.velocity.get()))
        .collect();
    vels.sort_by_key(|&(t, _)| t);
    assert_eq!(vels.len(), 2);
    assert!(vels[1].1 > vels[0].1);

    let mut harm_buf = vec![0.0_f32; (sr * 1.0) as usize];
    for &midi in &[53_u8, 57, 60, 64] {
        add_harmonic_note(
            &mut harm_buf,
            (sr * 0.10) as usize,
            (sr * 0.70) as usize,
            sr,
            midi,
            0.22,
            &[1.0, 0.35, 0.15],
        );
    }
    let capped_cfg = AudioToMidiConfig {
        mode: AudioToMidiMode::Harmony,
        sensitivity: 0.55,
        quantize_grid: QuantizeGrid::Off,
        quantize_strength: 0.0,
        min_note_duration_ticks: 120,
        max_polyphony: 2,
        target_bpm_milli: 120_000,
    };
    let h1 = extract_audio_to_midi(&harm_buf, TEST_SR, &capped_cfg).expect("harmony run 1");
    let h2 = extract_audio_to_midi(&harm_buf, TEST_SR, &capped_cfg).expect("harmony run 2");
    assert_eq!(h1, h2);
    let mid_tick = 720_u64;
    let simultaneous_at_mid = h1
        .clip
        .notes
        .values()
        .filter(|n| {
            let s = n.start_offset.get();
            let e = s + n.duration.get();
            s <= mid_tick && e > mid_tick
        })
        .count();
    assert!(
        (1..=2).contains(&simultaneous_at_mid),
        "simultaneous_at_mid={simultaneous_at_mid}, notes={:?}",
        h1.preview.notes
    );
}
