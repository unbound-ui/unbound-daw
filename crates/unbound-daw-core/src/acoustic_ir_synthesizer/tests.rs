use std::collections::BTreeSet;
use std::f64::consts::PI;

use super::fft::fft_convolve_f64;
use super::{
    AcousticRoomSpec, AcousticSynthError, EnvelopeNode, IrSculptParams, SurfaceAbsorption6Band,
    SweepConfig, TrueStereoIrBuffer, analyze_iso3382_metrics, apply_ir_sculpting,
    compute_sabine_eyring_rt60, deconvolve_sweep_recording, extract_waterfall_slices,
    generate_log_sine_sweep, synthesize_room_ir,
};

#[test]
fn deterministic_room_synthesis_is_bit_identical() {
    let room = AcousticRoomSpec::default();
    let sculpt = IrSculptParams::default();

    let ir_a = synthesize_room_ir(&room, &sculpt, 48_000, 1.0);
    let ir_b = synthesize_room_ir(&room, &sculpt, 48_000, 1.0);
    assert!(ir_a.is_ok());
    assert!(ir_b.is_ok());
    let (Ok(ir_a), Ok(ir_b)) = (ir_a, ir_b) else {
        return;
    };

    assert_eq!(ir_a.frame_count, 48_000);
    assert_eq!(ir_b.frame_count, 48_000);

    let max_diff = max_channel_diff(&ir_a.ll, &ir_b.ll)
        .max(max_channel_diff(&ir_a.lr, &ir_b.lr))
        .max(max_channel_diff(&ir_a.rl, &ir_b.rl))
        .max(max_channel_diff(&ir_a.rr, &ir_b.rr));
    assert_eq!(max_diff, 0.0);

    let mut other_room = room;
    other_room.seed ^= 0x1234_5678;
    let ir_c = synthesize_room_ir(&other_room, &sculpt, 48_000, 1.0);
    assert!(ir_c.is_ok());
    if let Ok(ir_c) = ir_c {
        let diff_seed = max_channel_diff(&ir_a.ll, &ir_c.ll);
        assert!(diff_seed > 1e-4);
    }
}

#[test]
fn sabine_eyring_rt60_responds_monotonically_to_absorption_and_volume() {
    let reflective = AcousticRoomSpec {
        walls: [SurfaceAbsorption6Band::uniform(0.08); 6],
        ..AcousticRoomSpec::default()
    };
    let mut absorptive = reflective.clone();
    absorptive.walls = [SurfaceAbsorption6Band::uniform(0.45); 6];

    let rt_refl = compute_sabine_eyring_rt60(&reflective);
    let rt_abs = compute_sabine_eyring_rt60(&absorptive);
    for b in 0..6 {
        assert!(rt_refl[b] > rt_abs[b]);
        assert!(rt_abs[b] > 0.05);
    }

    let mut larger = reflective.clone();
    larger.length_m *= 1.5;
    larger.width_m *= 1.5;
    larger.height_m *= 1.5;
    let rt_large = compute_sabine_eyring_rt60(&larger);
    for b in 0..6 {
        assert!(rt_large[b] > rt_refl[b]);
    }
}

#[test]
fn ir_sculpting_applies_stretch_reverse_predelay_envelope_and_width() {
    let sr = 16_000_u32;
    let n = 1600usize;
    let mut ll = vec![0.0_f32; n];
    let mut lr = vec![0.0_f32; n];
    let mut rl = vec![0.0_f32; n];
    let mut rr = vec![0.0_f32; n];
    for i in 0..n {
        let t = (i as f64) / (sr as f64);
        let env = (-6.0 * t).exp() as f32;
        ll[i] = env;
        lr[i] = 0.25 * env;
        rl[i] = -0.25 * env;
        rr[i] = 0.8 * env;
    }
    let raw = TrueStereoIrBuffer {
        sample_rate: sr,
        frame_count: n,
        ll,
        lr,
        rl,
        rr,
    };

    let mut sculpt = IrSculptParams {
        pre_delay_ms: 25.0,
        time_stretch_ratio: 1.5,
        reverse: true,
        stereo_width_pct: 0.0,
        amp_envelope: vec![
            EnvelopeNode {
                time_norm: 0.0,
                value_norm: 0.0,
                curve: 0.0,
            },
            EnvelopeNode {
                time_norm: 1.0,
                value_norm: 1.0,
                curve: 0.0,
            },
        ],
        ..IrSculptParams::default()
    };
    sculpt.early_gain_db = -3.0;
    sculpt.late_gain_db = 0.0;

    let res = apply_ir_sculpting(&raw, &sculpt);
    assert!(res.is_ok());
    let Ok(out) = res else {
        return;
    };

    let expected_predelay = (0.025 * (sr as f64)).round() as usize;
    let expected_stretched = ((n as f64) * 1.5).round() as usize;
    assert_eq!(out.frame_count, expected_predelay + expected_stretched);

    for i in 0..expected_predelay {
        assert_eq!(out.ll[i], 0.0);
        assert_eq!(out.rr[i], 0.0);
    }

    for i in expected_predelay..out.frame_count {
        assert!((out.ll[i] - out.lr[i]).abs() <= 1e-6);
        assert!((out.rl[i] - out.rr[i]).abs() <= 1e-6);
    }

    let first_active = out.ll[expected_predelay].abs();
    let tail_active = out.ll[out.frame_count - 1].abs();
    assert!(tail_active > first_active);
}

#[test]
fn log_sine_sweep_deconvolution_matches_reference_ir() {
    let sr = 48_000_u32;
    let cfg = SweepConfig {
        sample_rate: sr,
        duration_s: 1.0,
        start_hz: 20.0,
        end_hz: 22_000.0,
        fade_ms: 10.0,
    };

    let generated = generate_log_sine_sweep(&cfg);
    assert!(generated.is_ok());
    let Ok((sweep, inv_filter)) = generated else {
        return;
    };
    assert_eq!(sweep.len(), 48_000);
    assert_eq!(inv_filter.len(), 48_000);

    let ir_len = 2048usize;
    let mut ref_ir = vec![0.0_f64; ir_len];
    let peak_idx = 128usize;
    let fc = 8000.0_f64 / (sr as f64);
    for (i, slot) in ref_ir.iter_mut().enumerate() {
        let mut val = 0.0_f64;
        for &(center, amp) in &[(peak_idx, 1.0), (260, 0.45), (512, -0.28), (900, 0.16)] {
            let x = (i as f64) - (center as f64);
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                let arg = 2.0 * PI * fc * x;
                arg.sin() / arg
            };
            let win = (-0.002 * x * x).exp();
            val += amp * sinc * win;
        }
        *slot = val;
    }

    let sweep_f64: Vec<f64> = sweep.iter().map(|&v| v as f64).collect();
    let recorded_f64 = fft_convolve_f64(&sweep_f64, &ref_ir);
    let recorded_f32: Vec<f32> = recorded_f64.into_iter().map(|v| v as f32).collect();

    let recovered = deconvolve_sweep_recording(&recorded_f32, &inv_filter, ir_len);
    assert!(recovered.is_ok());
    let Ok(rec_ir) = recovered else {
        return;
    };
    assert_eq!(rec_ir.len(), ir_len);

    let ref_peak = argmax_abs(&ref_ir);
    let rec_f64: Vec<f64> = rec_ir.iter().map(|&v| v as f64).collect();
    let rec_peak = argmax_abs(&rec_f64);
    assert_eq!(ref_peak, peak_idx);
    assert_eq!(rec_peak, ref_peak);

    let corr = normalized_correlation(&ref_ir, &rec_f64);
    assert!(corr >= 0.999, "expected correlation >= 0.999, got {corr}");
}

#[test]
fn iso3382_measures_theoretical_2s_exponential_decay_accurately() {
    let sr = 24_000_u32;
    let target_rt60 = 2.0_f64;
    let duration_s = 4.0_f64;
    let frames = (duration_s * (sr as f64)).round() as usize;
    let decay_rate = 6.907_755_278_982_137 / target_rt60;

    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / (sr as f64);
        mono.push((-decay_rate * t).exp() as f32);
    }

    let ir = TrueStereoIrBuffer::from_mono(sr, mono);
    assert!(ir.is_ok());
    let Ok(ir) = ir else {
        return;
    };

    let metrics = analyze_iso3382_metrics(&ir);
    assert!(metrics.is_ok());
    let Ok(m) = metrics else {
        return;
    };

    assert!(
        (m.rt60_t30_s - target_rt60).abs() <= 0.02,
        "rt60_t30_s={} vs target={}",
        m.rt60_t30_s,
        target_rt60
    );
    assert!(
        (m.rt60_t20_s - target_rt60).abs() <= 0.02,
        "rt60_t20_s={} vs target={}",
        m.rt60_t20_s,
        target_rt60
    );
    assert!(
        (m.edt_s - target_rt60).abs() <= 0.02,
        "edt_s={} vs target={}",
        m.edt_s,
        target_rt60
    );
    assert!(m.definition_d50_pct > 0.0 && m.definition_d50_pct < 100.0);
    assert!(m.center_time_ts_ms > 50.0 && m.center_time_ts_ms < 400.0);
    assert!(m.clarity_c80_db.is_finite());
}

#[test]
fn waterfall_slices_capture_32_band_temporal_decay() {
    let room = AcousticRoomSpec::default();
    let sculpt = IrSculptParams::default();
    let ir = synthesize_room_ir(&room, &sculpt, 48_000, 1.0);
    assert!(ir.is_ok());
    let Ok(ir) = ir else {
        return;
    };

    let slices = extract_waterfall_slices(&ir, 16);
    assert_eq!(slices.len(), 16);
    for pair in slices.windows(2) {
        assert!(pair[1].time_ms > pair[0].time_ms);
    }

    let early_mean: f32 = slices[1].band_db.iter().sum::<f32>() / 32.0;
    let late_mean: f32 = slices[15].band_db.iter().sum::<f32>() / 32.0;
    assert!(early_mean > late_mean);

    for slice in &slices {
        for &db in &slice.band_db {
            assert!(db.is_finite());
            assert!((-96.0..=0.0).contains(&db));
        }
    }

    assert!(extract_waterfall_slices(&ir, 0).is_empty());
}

#[test]
fn validation_rejects_invalid_inputs() {
    let room = AcousticRoomSpec::default();
    let sculpt = IrSculptParams::default();
    assert_eq!(
        synthesize_room_ir(&room, &sculpt, 1000, 1.0),
        Err(AcousticSynthError::InvalidSampleRate(1000))
    );

    let silent = TrueStereoIrBuffer::from_mono(48_000, vec![0.0_f32; 512]);
    assert!(silent.is_ok());
    if let Ok(silent) = silent {
        assert_eq!(
            analyze_iso3382_metrics(&silent),
            Err(AcousticSynthError::SilentImpulseResponse)
        );
    }

    let bad_sweep = SweepConfig {
        sample_rate: 48_000,
        duration_s: 1.0,
        start_hz: 500.0,
        end_hz: 100.0,
        fade_ms: 10.0,
    };
    assert!(generate_log_sine_sweep(&bad_sweep).is_err());
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("acoustic_ir_synthesizer");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else {
        return;
    };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        checked.insert(name.to_owned());
        let is_tests = name == "tests.rs";
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked.len() >= 10);
}

fn max_channel_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .fold(0.0_f32, |acc, (&x, &y)| acc.max((x - y).abs()))
}

fn argmax_abs(buf: &[f64]) -> usize {
    let mut best_idx = 0usize;
    let mut best_val = -1.0_f64;
    for (i, &v) in buf.iter().enumerate() {
        let a = v.abs();
        if a > best_val {
            best_val = a;
            best_idx = i;
        }
    }
    best_idx
}

fn normalized_correlation(a: &[f64], b: &[f64]) -> f64 {
    let mut dot = 0.0_f64;
    let mut na = 0.0_f64;
    let mut nb = 0.0_f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = (na * nb).sqrt();
    if denom <= 1e-18 { 0.0 } else { dot / denom }
}
