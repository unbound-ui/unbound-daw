use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::numeric_stability::count_subnormals_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::{
    WAVEGUIDE_MAX_DELAY_SAMPLES, WAVEGUIDE_MAX_VOICES, WaveguideBodyPreset,
    WaveguideControlSnapshot, WaveguideExciterKind, WaveguidePatchDto, WaveguideSynthEngine,
    friedlander_keller_friction, midi_note_to_hz, reed_reflection,
};

fn estimate_fundamental_hz(samples: &[f32], sample_rate: f64, expected_hz: f64) -> f64 {
    let n = samples.len();
    let mut best_freq = expected_hz;
    let mut best_mag = -1.0_f64;

    let min_hz = expected_hz * 0.96;
    let max_hz = expected_hz * 1.04;
    let coarse_steps = 400_usize;
    for step in 0..=coarse_steps {
        let f = min_hz + (max_hz - min_hz) * (step as f64) / (coarse_steps as f64);
        let mag = dft_magnitude_sq(samples, sample_rate, f, n);
        if mag > best_mag {
            best_mag = mag;
            best_freq = f;
        }
    }

    let mut span = (max_hz - min_hz) / (coarse_steps as f64);
    for _ in 0..5 {
        let lo = best_freq - span;
        let hi = best_freq + span;
        let fine_steps = 40_usize;
        for step in 0..=fine_steps {
            let f = lo + (hi - lo) * (step as f64) / (fine_steps as f64);
            let mag = dft_magnitude_sq(samples, sample_rate, f, n);
            if mag > best_mag {
                best_mag = mag;
                best_freq = f;
            }
        }
        span /= 10.0;
    }

    best_freq
}

fn dft_magnitude_sq(samples: &[f32], sample_rate: f64, freq_hz: f64, n: usize) -> f64 {
    let omega = TAU * freq_hz / sample_rate;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let inv_n = 1.0 / (n.max(1) as f64);
    for (i, &s) in samples.iter().enumerate().take(n) {
        let w = 0.5 - 0.5 * (TAU * (i as f64) * inv_n).cos();
        let x = (s as f64) * w;
        let angle = omega * (i as f64);
        re += x * angle.cos();
        im -= x * angle.sin();
    }
    re * re + im * im
}

#[test]
fn zero_alloc_under_16_voice_polyphony_stealing_and_param_changes() {
    let mut engine = WaveguideSynthEngine::new(48_000.0, RenderSeed::new(0x7690_0001));
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let telemetry = assert_no_alloc(|| {
        let _ = engine.process_block(&mut out_l, &mut out_r);
        for i in 0..24_u8 {
            engine.note_on(36 + i * 2, 0.75 + 0.01 * ((i % 10) as f32));
            engine.set_note_expression(36 + i * 2, 0.5, 0.6, ((i % 3) as f32) * 0.25);
            let ctrl = WaveguideControlSnapshot {
                damping: 0.15 + 0.02 * ((i % 10) as f32),
                dispersion: 0.05 + 0.04 * ((i % 8) as f32),
                pickup_position: 0.2 + 0.03 * ((i % 12) as f32),
                stereo_width: 0.65,
                ..WaveguideControlSnapshot::default()
            };
            engine.set_controls(ctrl);
            let _ = engine.process_block(&mut out_l, &mut out_r);
            if i >= 8 {
                engine.note_off(36 + (i - 8) * 2);
            }
        }

        engine.apply_patch(WaveguidePatchDto::bowed_cello());
        engine.note_on(48, 0.85);
        let _ = engine.process_block(&mut out_l, &mut out_r);

        engine.apply_patch(WaveguidePatchDto::bamboo_flute());
        engine.note_on(67, 0.80);
        engine.process_block(&mut out_l, &mut out_r)
    });

    assert!(telemetry.active_voices <= WAVEGUIDE_MAX_VOICES);
    assert!(telemetry.active_voices > 0);
    assert!(telemetry.stolen_voices_total >= 8);
    assert!(telemetry.peak_level.is_finite());
    assert!(telemetry.peak_level > 0.001);
    assert_eq!(count_subnormals_f32(&out_l), 0);
    assert_eq!(count_subnormals_f32(&out_r), 0);
}

#[test]
fn rt_chunked_vs_offline_determinism_within_1e6() {
    let seed = RenderSeed::new(0x7690_0002);
    let total_frames = 4096_usize;
    let patch = WaveguidePatchDto {
        exciter: WaveguideExciterKind::Pluck,
        body_preset: WaveguideBodyPreset::SpruceTop,
        dispersion: 0.22,
        stereo_width: 0.6,
        ..WaveguidePatchDto::acoustic_guitar()
    };

    let mut offline = WaveguideSynthEngine::new(48_000.0, seed);
    offline.apply_patch(patch);
    offline.note_on(57, 0.9);
    offline.note_on(64, 0.75);
    offline.set_note_expression(64, 0.4, 0.7, 0.5);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline.process_block(&mut off_l, &mut off_r);

    let mut rt = WaveguideSynthEngine::new(48_000.0, seed);
    rt.apply_patch(patch);
    rt.note_on(57, 0.9);
    rt.note_on(64, 0.75);
    rt.set_note_expression(64, 0.4, 0.7, 0.5);
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (start + BLOCK_FRAMES).min(total_frames);
        rt.process_block(&mut rt_l[start..end], &mut rt_r[start..end]);
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        let dl = (off_l[i] - rt_l[i]).abs();
        let dr = (off_r[i] - rt_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }

    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );
    let peak = off_l
        .iter()
        .chain(off_r.iter())
        .fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    assert!(peak > 0.02, "expected audible waveguide output, got {peak}");

    let mut mixed = WaveguideSynthEngine::new(48_000.0, seed);
    mixed.apply_patch(patch);
    mixed.note_on(57, 0.9);
    mixed.note_on(64, 0.75);
    mixed.set_note_expression(64, 0.4, 0.7, 0.5);
    let mut mix_l = vec![0.0_f32; total_frames];
    let mut mix_r = vec![0.0_f32; total_frames];
    let chunk_pattern = [17_usize, 64, 33, 128, 7, 251, 96];
    let mut pos = 0_usize;
    let mut step = 0_usize;
    while pos < total_frames {
        let len = chunk_pattern[step % chunk_pattern.len()].min(total_frames - pos);
        mixed.process_block(&mut mix_l[pos..pos + len], &mut mix_r[pos..pos + len]);
        pos += len;
        step += 1;
    }

    let mut mixed_diff = 0.0_f32;
    for i in 0..total_frames {
        mixed_diff = mixed_diff
            .max((off_l[i] - mix_l[i]).abs())
            .max((off_r[i] - mix_r[i]).abs());
    }
    assert!(
        mixed_diff <= 1e-6,
        "mixed chunks vs offline max_abs_diff exceeded 1e-6: {mixed_diff}"
    );
}

#[test]
fn pitch_accuracy_within_2_cents_across_sample_rates_and_registers() {
    let sample_rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32];
    let notes = [33_u8, 69_u8, 96_u8];

    for &sr in &sample_rates {
        for &note in &notes {
            let mut engine = WaveguideSynthEngine::new(sr, RenderSeed::new(0x7690_0003));
            let patch = WaveguidePatchDto {
                exciter: WaveguideExciterKind::Pluck,
                body_preset: WaveguideBodyPreset::Bypass,
                damping: 0.08,
                brightness: 0.92,
                dispersion: 0.0,
                decay_secs: 8.0,
                body_mix: 0.0,
                stereo_width: 0.0,
                pickup_position: 0.5,
                master_gain: 1.0,
                ..WaveguidePatchDto::acoustic_guitar()
            };
            engine.apply_patch(patch);
            engine.note_on(note, 0.95);

            let warmup = ((sr as f64) * 0.04) as usize;
            let analyze = ((sr as f64) * 0.25) as usize;
            let total = warmup + analyze;
            let mut out_l = vec![0.0_f32; total];
            let mut out_r = vec![0.0_f32; total];
            engine.process_block(&mut out_l, &mut out_r);

            let expected_hz = midi_note_to_hz(note, 0.0);
            let measured_hz =
                estimate_fundamental_hz(&out_l[warmup..total], sr as f64, expected_hz);
            let cents_error = 1200.0 * (measured_hz / expected_hz).log2().abs();
            assert!(
                cents_error <= 2.0,
                "pitch error exceeded 2 cents at sr={sr}, note={note}: expected={expected_hz:.3}Hz, measured={measured_hz:.3}Hz, err={cents_error:.3} cents"
            );
        }
    }
}

#[test]
fn numerical_stability_nan_inf_denormal_and_extreme_params() {
    let mut engine = WaveguideSynthEngine::new(f32::NAN, RenderSeed::new(0x7690_0004));
    let poison_patch = WaveguidePatchDto {
        exciter: WaveguideExciterKind::Bow,
        body_preset: WaveguideBodyPreset::AcousticWood,
        damping: f32::NAN,
        brightness: f32::INFINITY,
        dispersion: f32::NEG_INFINITY,
        decay_secs: f32::NAN,
        release_secs: -10.0,
        exciter_position: f32::INFINITY,
        exciter_hardness: f32::NAN,
        bow_pressure: 999.0,
        bow_velocity: f32::NEG_INFINITY,
        breath_pressure: f32::NAN,
        breath_noise: f32::INFINITY,
        pickup_position: -5.0,
        stereo_width: 42.0,
        body_mix: f32::NAN,
        body_size: 0.0,
        master_gain: 100.0,
    };
    engine.apply_patch(poison_patch);
    engine.set_sample_rate(f32::INFINITY);

    for i in 0..32_u8 {
        engine.note_on(24 + i * 2, if i % 4 == 0 { f32::NAN } else { 1.5 });
        engine.set_note_expression(24 + i * 2, f32::INFINITY, f32::NEG_INFINITY, f32::NAN);
    }

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..24 {
        let tel = engine.process_block(&mut out_l, &mut out_r);
        assert!(tel.peak_level.is_finite());
        assert!(tel.peak_level <= 1.001);
        assert!(tel.excitation_energy.is_finite());
        assert_eq!(count_subnormals_f32(&out_l), 0);
        assert_eq!(count_subnormals_f32(&out_r), 0);
        for (&l, &r) in out_l.iter().zip(out_r.iter()) {
            assert!(l.is_finite() && l.abs() <= 1.001);
            assert!(r.is_finite() && r.abs() <= 1.001);
        }
    }

    engine.reset();
    let tel_after_reset = engine.process_block(&mut out_l, &mut out_r);
    assert_eq!(tel_after_reset.active_voices, 0);
    assert_eq!(tel_after_reset.peak_level, 0.0);
}

#[test]
fn exciters_stereo_pickups_and_body_presets_behave_physically() {
    assert!(friedlander_keller_friction(0.0) > friedlander_keller_friction(1.0));
    assert!(reed_reflection(-10.0, 0.5, 0.5) >= -1.0);
    assert!(reed_reflection(10.0, 0.5, 0.5) <= 1.0);
    assert_eq!(WAVEGUIDE_MAX_DELAY_SAMPLES, 8192);
    assert_eq!(WAVEGUIDE_MAX_VOICES, 16);

    let mut bow_engine = WaveguideSynthEngine::new(48_000.0, RenderSeed::new(0x7690_0005));
    bow_engine.apply_patch(WaveguidePatchDto::bowed_cello());
    bow_engine.note_on(48, 0.9);
    let mut buf_l = vec![0.0_f32; 4800];
    let mut buf_r = vec![0.0_f32; 4800];
    let tel_bow = bow_engine.process_block(&mut buf_l, &mut buf_r);
    assert!(tel_bow.peak_level > 0.01);
    let stereo_diff = buf_l
        .iter()
        .zip(buf_r.iter())
        .fold(0.0_f32, |acc, (&l, &r)| acc.max((l - r).abs()));
    assert!(
        stereo_diff > 1e-4,
        "dual pickup stereo width should differ L vs R"
    );

    let mut reed_engine = WaveguideSynthEngine::new(48_000.0, RenderSeed::new(0x7690_0006));
    reed_engine.apply_patch(WaveguidePatchDto::bamboo_flute());
    reed_engine.note_on(69, 0.88);
    let tel_reed = reed_engine.process_block(&mut buf_l, &mut buf_r);
    assert!(tel_reed.peak_level > 0.01);
    assert!(tel_reed.excitation_energy > 0.0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/waveguide_string_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let universal_forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        for forbidden in universal_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token {forbidden} found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for expected in [
        "mod.rs",
        "delay_line.rs",
        "loop_filters.rs",
        "exciters.rs",
        "body_filter.rs",
        "voice.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
