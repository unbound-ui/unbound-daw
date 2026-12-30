use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::numeric_stability::is_subnormal_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::{
    GRANMORPH_FORMANT_BANDS, GRANMORPH_FRAME_SAMPLES, GRANMORPH_MAX_GRAINS,
    GRANMORPH_WAVETABLE_FRAMES, GrainWindowKind, GranularMorphParamBlock, GranularMorphSynthEngine,
    ModSlotSpec, ModSourceId, ModTargetId, WindowLutBank,
};

fn build_rich_test_wavetable(engine: &mut GranularMorphSynthEngine, formant_center_band: usize) {
    let mut samples = [0.0_f32; GRANMORPH_FRAME_SAMPLES];
    let mut formant_env = [0.05_f32; GRANMORPH_FORMANT_BANDS];
    for (b, slot) in formant_env.iter_mut().enumerate() {
        let dist = (b as f64) - (formant_center_band as f64);
        let peak = (-0.5 * (dist / 1.8).powi(2)).exp();
        *slot = (0.04 + 1.4 * peak) as f32;
    }
    for frame in 0..GRANMORPH_WAVETABLE_FRAMES {
        let morph = (frame as f64) / ((GRANMORPH_WAVETABLE_FRAMES - 1) as f64);
        let mut max_abs = 0.0_f64;
        let mut buf = [0.0_f64; GRANMORPH_FRAME_SAMPLES];
        for (i, dst) in buf.iter_mut().enumerate() {
            let phase = (i as f64) / (GRANMORPH_FRAME_SAMPLES as f64);
            let mut sum = 0.0_f64;
            for h in 1..=24_usize {
                let hf = h as f64;
                let tilt = 1.0 / hf.powf(0.85 - 0.25 * morph);
                sum += tilt * (TAU * hf * phase).sin();
            }
            *dst = sum;
            max_abs = max_abs.max(sum.abs());
        }
        let scale = if max_abs > 1e-6 { 0.92 / max_abs } else { 1.0 };
        for (i, &v) in buf.iter().enumerate() {
            samples[i] = (v * scale) as f32;
        }
        engine.load_wavetable_frame(frame, &samples, &formant_env);
    }
}

fn measure_rms_and_peak(left: &[f32], right: &[f32]) -> (f64, f64) {
    let n = left.len().min(right.len()).max(1);
    let mut sum_sq = 0.0_f64;
    let mut peak = 0.0_f64;
    for i in 0..n {
        let l = f64::from(left[i]);
        let r = f64::from(right[i]);
        sum_sq += 0.5 * (l * l + r * r);
        peak = peak.max(l.abs()).max(r.abs());
    }
    ((sum_sq / (n as f64)).sqrt(), peak)
}

fn spectral_centroid_hz(signal: &[f32], sample_rate: f64) -> f64 {
    let n = signal.len().min(2048);
    if n < 64 {
        return 0.0;
    }
    let mut weighted_freq = 0.0_f64;
    let mut total_mag = 0.0_f64;
    let max_bin = n / 2;
    for k in 1..max_bin {
        let freq = (k as f64) * sample_rate / (n as f64);
        if !(80.0..=10_000.0).contains(&freq) {
            continue;
        }
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (i, &s) in signal[..n].iter().enumerate() {
            let win = 0.5 * (1.0 - (TAU * (i as f64) / ((n - 1) as f64)).cos());
            let angle = TAU * (k as f64) * (i as f64) / (n as f64);
            let x = f64::from(s) * win;
            re += x * angle.cos();
            im -= x * angle.sin();
        }
        let mag = (re * re + im * im).sqrt();
        weighted_freq += freq * mag;
        total_mag += mag;
    }
    if total_mag > 1e-12 {
        weighted_freq / total_mag
    } else {
        0.0
    }
}

#[test]
fn rt_process_block_zero_alloc_full_64_grains() {
    let mut engine = GranularMorphSynthEngine::new(48_000.0, RenderSeed::new(42_809));
    let mut params = GranularMorphParamBlock {
        wavetable_pos: 0.4,
        density_hz: 220.0,
        grain_size_ms: 420.0,
        position_spray: 0.35,
        pitch_semitones: 3.0,
        pitch_spray_cents: 25.0,
        pan_spread: 0.85,
        reverse_prob: 0.25,
        window_kind: GrainWindowKind::Tukey,
        window_shape: 0.45,
        formant_enabled: true,
        formant_shift_semitones: 5.0,
        formant_preserve_strength: 0.9,
        energy_norm_strength: 1.0,
        output_gain: 0.9,
        aftertouch: 0.6,
        lfo_rates_hz: [2.4, 5.1],
        macros: [0.1, 0.25, 0.4, 0.55, 0.7, 0.8, 0.9, 1.0],
        mod_slots: [ModSlotSpec::default(); 16],
    };
    let sources = [
        ModSourceId::Macro1,
        ModSourceId::Macro2,
        ModSourceId::Macro3,
        ModSourceId::Macro4,
        ModSourceId::Macro5,
        ModSourceId::Macro6,
        ModSourceId::Macro7,
        ModSourceId::Macro8,
        ModSourceId::Env1,
        ModSourceId::Env2,
        ModSourceId::Lfo1,
        ModSourceId::Lfo2,
        ModSourceId::Velocity,
        ModSourceId::Aftertouch,
        ModSourceId::RandomDrift,
        ModSourceId::Macro1,
    ];
    let targets = [
        ModTargetId::WavetablePos,
        ModTargetId::GrainDensity,
        ModTargetId::PositionSpray,
        ModTargetId::GrainSize,
        ModTargetId::PitchOffset,
        ModTargetId::WindowShape,
        ModTargetId::FormantShift,
        ModTargetId::PanSpread,
    ];
    for idx in 0..16 {
        params.mod_slots[idx] = ModSlotSpec {
            enabled: true,
            source: sources[idx],
            target: targets[idx % targets.len()],
            depth: if idx % 2 == 0 { 0.25 } else { -0.2 },
        };
    }

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let mut max_active = 0_u8;

    assert_no_alloc(|| {
        for block_idx in 0..1000_usize {
            if block_idx % 125 == 0 {
                engine.note_on(48 + ((block_idx / 125) as u8 * 3), 0.85);
            }
            params.wavetable_pos = ((block_idx as f32) * 0.0037) % 1.0;
            params.formant_shift_semitones = ((block_idx as f32) * 0.05).sin() * 12.0;
            let snap = engine.process_block(&params, &mut out_l, &mut out_r);
            if snap.active_grain_count > max_active {
                max_active = snap.active_grain_count;
            }
        }
    });

    assert_eq!(max_active as usize, GRANMORPH_MAX_GRAINS);
    assert!(engine.voice_steal_count() > 0);
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}

#[test]
fn rt_chunked_vs_offline_equivalence_le_1e6() {
    let seed = RenderSeed::new(0x1234_5678_9ABC_DEF0);
    let total_frames = 4096_usize;
    let mut params = GranularMorphParamBlock {
        wavetable_pos: 0.35,
        density_hz: 64.0,
        grain_size_ms: 160.0,
        position_spray: 0.2,
        pitch_semitones: 5.0,
        pitch_spray_cents: 18.0,
        pan_spread: 0.7,
        reverse_prob: 0.2,
        window_kind: GrainWindowKind::Gaussian,
        window_shape: 0.6,
        formant_enabled: true,
        formant_shift_semitones: -4.0,
        formant_preserve_strength: 0.8,
        energy_norm_strength: 1.0,
        output_gain: 0.85,
        aftertouch: 0.3,
        lfo_rates_hz: [1.3, 3.7],
        macros: [0.5, 0.2, 0.8, 0.4, 0.1, 0.9, 0.3, 0.6],
        mod_slots: [ModSlotSpec::default(); 16],
    };
    params.mod_slots[0] = ModSlotSpec {
        enabled: true,
        source: ModSourceId::Lfo1,
        target: ModTargetId::WavetablePos,
        depth: 0.3,
    };
    params.mod_slots[1] = ModSlotSpec {
        enabled: true,
        source: ModSourceId::RandomDrift,
        target: ModTargetId::FormantShift,
        depth: 0.25,
    };

    let mut offline_engine = GranularMorphSynthEngine::new(48_000.0, seed);
    offline_engine.note_on(64, 0.9);
    let (ref_l, ref_r) = offline_engine.render_offline_stereo(&params, total_frames);

    for chunk_size in [32_usize, 64, 128, 256, 512] {
        let mut rt_engine = GranularMorphSynthEngine::new(48_000.0, seed);
        rt_engine.note_on(64, 0.9);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut pos = 0_usize;
        while pos < total_frames {
            let end = (pos + chunk_size).min(total_frames);
            let _ = rt_engine.process_block(&params, &mut rt_l[pos..end], &mut rt_r[pos..end]);
            pos = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff
                .max((ref_l[i] - rt_l[i]).abs())
                .max((ref_r[i] - rt_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "chunk_size={chunk_size} max_abs_diff={max_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn nan_inf_denormal_immunity_and_flush() {
    let mut engine = GranularMorphSynthEngine::new(f64::NAN, RenderSeed::new(777));
    let mut bad_frame = [1e-38_f32; GRANMORPH_FRAME_SAMPLES];
    bad_frame[0] = f32::NAN;
    bad_frame[1] = f32::INFINITY;
    bad_frame[2] = f32::NEG_INFINITY;
    bad_frame[3] = -1e-38_f32;
    let mut bad_env = [1e-38_f32; GRANMORPH_FORMANT_BANDS];
    bad_env[0] = f32::NAN;
    bad_env[1] = f32::INFINITY;
    bad_env[2] = f32::NEG_INFINITY;
    engine.load_wavetable_frame(0, &bad_frame, &bad_env);

    let mut params = GranularMorphParamBlock {
        wavetable_pos: f32::NAN,
        density_hz: f32::INFINITY,
        grain_size_ms: f32::NEG_INFINITY,
        position_spray: f32::NAN,
        pitch_semitones: f32::INFINITY,
        pitch_spray_cents: f32::NAN,
        pan_spread: f32::NEG_INFINITY,
        reverse_prob: f32::NAN,
        window_kind: GrainWindowKind::Blackman,
        window_shape: f32::NAN,
        formant_enabled: true,
        formant_shift_semitones: f32::INFINITY,
        formant_preserve_strength: f32::NAN,
        energy_norm_strength: f32::INFINITY,
        output_gain: f32::NAN,
        aftertouch: f32::INFINITY,
        lfo_rates_hz: [f32::NAN, f32::INFINITY],
        macros: [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1e-38,
            -1e-38,
            f32::NAN,
            f32::INFINITY,
            0.5,
        ],
        mod_slots: [ModSlotSpec::default(); 16],
    };
    params.mod_slots[0] = ModSlotSpec {
        enabled: true,
        source: ModSourceId::Macro1,
        target: ModTargetId::WavetablePos,
        depth: f32::NAN,
    };
    params.mod_slots[1] = ModSlotSpec {
        enabled: true,
        source: ModSourceId::Macro4,
        target: ModTargetId::PitchOffset,
        depth: f32::INFINITY,
    };

    engine.note_on(60, f32::NAN);
    engine.note_on(60, 0.8);

    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];
    for _ in 0..8 {
        let snap = engine.process_block(&params, &mut out_l, &mut out_r);
        assert!(snap.norm_gain.is_finite());
        assert!(snap.current_frame_idx.is_finite());
        for &s in out_l.iter().chain(out_r.iter()) {
            assert!(s.is_finite(), "non-finite sample detected: {s}");
            assert!(!is_subnormal_f32(s), "denormal sample leaked: {s}");
        }
    }
}

#[test]
fn equal_power_normalization_and_formant_preservation() {
    let sr = 48_000.0;
    let mut norm_engine = GranularMorphSynthEngine::new(sr, RenderSeed::new(9090));
    build_rich_test_wavetable(&mut norm_engine, 14);
    norm_engine.note_on(60, 0.85);

    let mut params = GranularMorphParamBlock {
        wavetable_pos: 0.5,
        density_hz: 8.0,
        grain_size_ms: 360.0,
        position_spray: 0.25,
        pitch_semitones: 0.0,
        pitch_spray_cents: 12.0,
        pan_spread: 0.4,
        reverse_prob: 0.1,
        window_kind: GrainWindowKind::Hann,
        window_shape: 0.5,
        formant_enabled: false,
        formant_shift_semitones: 0.0,
        formant_preserve_strength: 0.0,
        energy_norm_strength: 1.0,
        output_gain: 0.75,
        ..GranularMorphParamBlock::default()
    };

    let (_, _) = norm_engine.render_offline_stereo(&params, 24_000);
    let (low_l, low_r) = norm_engine.render_offline_stereo(&params, 48_000);
    let (rms_low, peak_low) = measure_rms_and_peak(&low_l, &low_r);

    params.density_hz = 180.0;
    let (_, _) = norm_engine.render_offline_stereo(&params, 24_000);
    let (high_l, high_r) = norm_engine.render_offline_stereo(&params, 48_000);
    let (rms_high, peak_high) = measure_rms_and_peak(&high_l, &high_r);

    assert!(rms_low > 0.05 && rms_high > 0.05);
    let rms_diff_db = 20.0 * (rms_high / rms_low).log10();
    assert!(
        rms_diff_db.abs() <= 1.5,
        "steady RMS drift exceeded 1.5 dB: {rms_diff_db:.3} dB (low={rms_low:.4}, high={rms_high:.4})"
    );
    assert!(
        peak_low <= 1.05 && peak_high <= 1.05,
        "peak exceeded 1.05: low={peak_low:.4}, high={peak_high:.4}"
    );

    let formant_params = GranularMorphParamBlock {
        wavetable_pos: 0.5,
        density_hz: 40.0,
        grain_size_ms: 200.0,
        position_spray: 0.0,
        pitch_semitones: 0.0,
        pitch_spray_cents: 0.0,
        pan_spread: 0.0,
        reverse_prob: 0.0,
        window_kind: GrainWindowKind::Hann,
        window_shape: 0.5,
        formant_enabled: true,
        formant_shift_semitones: 0.0,
        formant_preserve_strength: 1.0,
        energy_norm_strength: 1.0,
        output_gain: 0.85,
        ..GranularMorphParamBlock::default()
    };

    let mut low_pitch_engine = GranularMorphSynthEngine::new(sr, RenderSeed::new(31415));
    build_rich_test_wavetable(&mut low_pitch_engine, 18);
    low_pitch_engine.note_on(48, 0.9);
    let (_, _) = low_pitch_engine.render_offline_stereo(&formant_params, 12_000);
    let (low_note_l, _) = low_pitch_engine.render_offline_stereo(&formant_params, 4096);

    let mut high_pitch_engine = GranularMorphSynthEngine::new(sr, RenderSeed::new(31415));
    build_rich_test_wavetable(&mut high_pitch_engine, 18);
    high_pitch_engine.note_on(72, 0.9);
    let (_, _) = high_pitch_engine.render_offline_stereo(&formant_params, 12_000);
    let (high_note_l, _) = high_pitch_engine.render_offline_stereo(&formant_params, 4096);

    let centroid_low = spectral_centroid_hz(&low_note_l[1024..3072], sr);
    let centroid_high = spectral_centroid_hz(&high_note_l[1024..3072], sr);
    assert!(centroid_low > 200.0 && centroid_high > 200.0);
    let rel_shift = ((centroid_high - centroid_low) / centroid_low).abs();
    assert!(
        rel_shift < 0.08,
        "formant spectral centroid shift across 24 semitones exceeded 8%: {:.2}% (low={centroid_low:.1} Hz, high={centroid_high:.1} Hz)",
        rel_shift * 100.0
    );
}

#[test]
fn window_lut_endpoints_and_soft_voice_stealing() {
    let bank = WindowLutBank::new();
    for (kind, shape) in [
        (GrainWindowKind::Hann, 0.5),
        (GrainWindowKind::Tukey, 0.0),
        (GrainWindowKind::Tukey, 0.5),
        (GrainWindowKind::Tukey, 1.0),
        (GrainWindowKind::Blackman, 0.5),
        (GrainWindowKind::Gaussian, 0.0),
        (GrainWindowKind::Gaussian, 0.5),
        (GrainWindowKind::Gaussian, 1.0),
    ] {
        assert_eq!(bank.evaluate(kind, shape, 0.0), 0.0);
        assert_eq!(bank.evaluate(kind, shape, 1.0), 0.0);
        let mid = bank.evaluate(kind, shape, 0.5);
        assert!(
            (mid - 1.0).abs() <= 1e-6,
            "window {kind:?} shape={shape} midpoint {mid} deviated from 1.0 by {}",
            (mid - 1.0).abs()
        );
    }

    let mut engine = GranularMorphSynthEngine::new(48_000.0, RenderSeed::new(2026));
    let params = GranularMorphParamBlock {
        wavetable_pos: 0.4,
        density_hz: 240.0,
        grain_size_ms: 450.0,
        position_spray: 0.1,
        pitch_semitones: 0.0,
        pitch_spray_cents: 5.0,
        pan_spread: 0.3,
        reverse_prob: 0.0,
        window_kind: GrainWindowKind::Hann,
        window_shape: 0.5,
        formant_enabled: false,
        formant_shift_semitones: 0.0,
        formant_preserve_strength: 0.0,
        energy_norm_strength: 1.0,
        output_gain: 0.85,
        ..GranularMorphParamBlock::default()
    };
    let (left, right) = engine.render_offline_stereo(&params, 48_000);
    assert!(engine.voice_steal_count() > 20);

    let mut max_step = 0.0_f32;
    let mut peak = 0.0_f32;
    for i in 1..left.len() {
        max_step = max_step
            .max((left[i] - left[i - 1]).abs())
            .max((right[i] - right[i - 1]).abs());
        peak = peak.max(left[i].abs()).max(right[i].abs());
    }
    assert!(peak <= 1.05, "soft voice stealing clipped: peak={peak}");
    assert!(
        max_step < 0.35,
        "soft voice stealing discontinuity too large: max_step={max_step}"
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/granular_morph_dsp");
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
        "window_lut.rs",
        "grain_pool.rs",
        "formant_shaper.rs",
        "mod_eval.rs",
        "engine.rs",
        "telemetry.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
