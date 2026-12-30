use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;

use super::tonewheel_bank::{compute_wheel_frequency, foldback_wheel_index};
use super::{
    DspOrganRotaryParams, DspRotaryCabinet, DspRotarySpeed, DspScannerMode, DspTonewheelModel,
    ORGAN_DSP_DRAWBAR_COUNT, ORGAN_DSP_KEY_COUNT, ORGAN_DSP_TONEWHEEL_COUNT, TonewheelRotaryDsp,
};

fn rms(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum: f64 = buf.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum / (buf.len() as f64)).sqrt()
}

fn goertzel_power(buf: &[f32], freq_hz: f64, sample_rate: f64) -> f64 {
    let n = buf.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TAU * freq_hz / sample_rate;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f64;
    let mut s_prev2 = 0.0_f64;
    for (i, &sample) in buf.iter().enumerate() {
        let w = 0.5 * (1.0 - (TAU * (i as f64) / ((n.saturating_sub(1).max(1)) as f64)).cos());
        let s = f64::from(sample) * w + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let power = s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2;
    power.max(0.0) / ((n as f64) * (n as f64))
}

fn full_feature_params() -> DspOrganRotaryParams {
    DspOrganRotaryParams {
        tonewheel_model: DspTonewheelModel::Vintage1958B3,
        upper_drawbars: [8, 8, 8, 4, 3, 2, 0, 2, 4],
        percussion_enabled: true,
        percussion_third: true,
        percussion_fast: true,
        percussion_soft: false,
        scanner_mode: DspScannerMode::Chorus3,
        scanner_enabled: true,
        key_click_level: 0.35,
        tonewheel_leakage: 0.12,
        tube_drive_db: 12.0,
        swell_pedal: 0.9,
        cabinet: DspRotaryCabinet::Classic122Wood,
        rotary_speed: DspRotarySpeed::TremoloFast,
        horn_slow_rpm: 40.0,
        horn_fast_rpm: 408.0,
        drum_slow_rpm: 36.0,
        drum_fast_rpm: 342.0,
        horn_accel_sec: 1.1,
        horn_decel_sec: 1.4,
        drum_accel_sec: 3.8,
        drum_decel_sec: 4.5,
        crossover_hz: 800.0,
        mic_angle_deg: 120.0,
        mic_distance_m: 0.45,
        room_reflection: 0.25,
        wet_mix: 0.92,
        output_trim_db: 0.0,
    }
}

#[test]
fn rt_block_vs_offline_single_pass_max_abs_diff_le_1e6() {
    let sr = 48_000.0_f32;
    let total_frames = 4096_usize;
    let chunk_schedule = [1_usize, 37, 64, 128, 512];

    let params = full_feature_params();
    let mut rt = TonewheelRotaryDsp::new(sr);
    let mut offline = TonewheelRotaryDsp::new(sr);
    rt.update_params(&params);
    offline.update_params(&params);

    rt.note_on(60, 0.9);
    rt.note_on(64, 0.85);
    rt.note_on(67, 0.8);
    offline.note_on(60, 0.9);
    offline.note_on(64, 0.85);
    offline.note_on(67, 0.8);

    let mut ext_l = vec![0.0_f32; total_frames];
    let mut ext_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = (i as f64) / f64::from(sr);
        ext_l[i] = (0.12 * (TAU * 330.0 * t).sin()) as f32;
        ext_r[i] = (0.10 * (TAU * 440.0 * t).sin()) as f32;
    }

    let mut rt_out_l = vec![0.0_f32; total_frames];
    let mut rt_out_r = vec![0.0_f32; total_frames];
    let mut pos = 0_usize;
    let mut sched_idx = 0_usize;
    while pos < total_frames {
        let chunk = chunk_schedule[sched_idx % chunk_schedule.len()].min(total_frames - pos);
        rt.process_block(
            &ext_l[pos..pos + chunk],
            &ext_r[pos..pos + chunk],
            &mut rt_out_l[pos..pos + chunk],
            &mut rt_out_r[pos..pos + chunk],
        );
        pos += chunk;
        sched_idx += 1;
    }

    let mut off_out_l = vec![0.0_f32; total_frames];
    let mut off_out_r = vec![0.0_f32; total_frames];
    offline.process_block(&ext_l, &ext_r, &mut off_out_l, &mut off_out_r);

    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        max_diff = max_diff.max((rt_out_l[i] - off_out_l[i]).abs());
        max_diff = max_diff.max((rt_out_r[i] - off_out_r[i]).abs());
    }
    assert!(
        max_diff <= 1e-6,
        "RT chunked vs offline single pass max_abs_diff={max_diff} > 1e-6"
    );
}

#[test]
fn process_block_zero_heap_allocations_under_assert_no_alloc() {
    let sr = 48_000.0_f32;
    let mut engine = TonewheelRotaryDsp::new(sr);
    let mut params = full_feature_params();
    engine.update_params(&params);

    let ext_l = [0.05_f32; BLOCK_FRAMES];
    let ext_r = [-0.05_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let snap = assert_no_alloc(|| {
        engine.note_on(60, 0.9);
        engine.note_on(64, 0.85);
        engine.note_on(67, 0.8);
        for blk in 0..256_usize {
            if blk == 64 {
                engine.set_rotary_speed(DspRotarySpeed::ChoraleSlow);
                engine.set_swell_pedal(0.65);
            }
            if blk == 128 {
                params.scanner_mode = DspScannerMode::Vibrato2;
                params.cabinet = DspRotaryCabinet::Studio147Bright;
                engine.update_params(&params);
                engine.note_off(64);
                engine.note_on(72, 0.95);
            }
            engine.process_block(&ext_l, &ext_r, &mut out_l, &mut out_r);
        }
        engine.meter_snapshot()
    });

    assert!(snap.horn_rpm.is_finite());
    assert!(snap.drum_rpm.is_finite());
    assert!(snap.tube_saturation_ratio.is_finite());
    assert_eq!(snap.active_keys, 3);
    assert!(out_l.iter().all(|x| x.is_finite()));
    assert!(out_r.iter().all(|x| x.is_finite()));
}

#[test]
fn tonewheel_chord_produces_expected_harmonic_energy_and_single_trigger_percussion() {
    let sr = 48_000.0_f32;
    let mut engine = TonewheelRotaryDsp::new(sr);
    let params = DspOrganRotaryParams {
        tonewheel_model: DspTonewheelModel::StudioModernEqual,
        upper_drawbars: [0, 0, 8, 0, 0, 0, 0, 0, 0],
        percussion_enabled: true,
        percussion_third: false,
        percussion_fast: true,
        percussion_soft: false,
        scanner_enabled: false,
        scanner_mode: DspScannerMode::Off,
        key_click_level: 0.0,
        tonewheel_leakage: 0.0,
        tube_drive_db: 0.0,
        swell_pedal: 1.0,
        cabinet: DspRotaryCabinet::DirectLineBypass,
        wet_mix: 0.0,
        ..Default::default()
    };
    engine.update_params(&params);
    engine.reset();

    engine.note_on(69, 1.0);
    let empty: [f32; 0] = [];
    let mut first_l = vec![0.0_f32; 4096];
    let mut first_r = vec![0.0_f32; 4096];
    engine.process_block(&empty, &empty, &mut first_l, &mut first_r);

    let p440 = goertzel_power(&first_l, 440.0, f64::from(sr));
    let p880_first = goertzel_power(&first_l, 880.0, f64::from(sr));
    assert!(
        p440 > 1e-4,
        "expected strong 440 Hz fundamental energy, got {p440}"
    );
    assert!(
        p880_first > 1e-4,
        "expected strong 880 Hz 2nd harmonic percussion on first key, got {p880_first}"
    );

    let mut settle_l = vec![0.0_f32; 24_000];
    let mut settle_r = vec![0.0_f32; 24_000];
    engine.process_block(&empty, &empty, &mut settle_l, &mut settle_r);

    engine.note_on(72, 1.0);
    let mut legato_l = vec![0.0_f32; 4096];
    let mut legato_r = vec![0.0_f32; 4096];
    engine.process_block(&empty, &empty, &mut legato_l, &mut legato_r);
    let c5_hz = 440.0 * 2.0_f64.powf(3.0 / 12.0);
    let c6_hz = c5_hz * 2.0;
    let p_c6_legato = goertzel_power(&legato_l, c6_hz, f64::from(sr));

    engine.note_off(69);
    engine.note_off(72);
    let mut release_l = vec![0.0_f32; 4096];
    let mut release_r = vec![0.0_f32; 4096];
    engine.process_block(&empty, &empty, &mut release_l, &mut release_r);

    engine.note_on(72, 1.0);
    let mut retrigger_l = vec![0.0_f32; 4096];
    let mut retrigger_r = vec![0.0_f32; 4096];
    engine.process_block(&empty, &empty, &mut retrigger_l, &mut retrigger_r);
    let p_c6_retrigger = goertzel_power(&retrigger_l, c6_hz, f64::from(sr));

    assert!(
        p_c6_retrigger > p_c6_legato * 4.0,
        "single-trigger percussion failed: legato={p_c6_legato}, retrigger={p_c6_retrigger}"
    );

    let snap = engine.meter_snapshot();
    assert!(snap.harmonic_bar_levels[2] > 0.05);
    assert_eq!(snap.active_keys, 1);
}

#[test]
fn rotary_speed_switch_accelerates_horn_faster_than_drum_with_stereo_doppler() {
    let sr = 48_000.0_f32;
    let mut engine = TonewheelRotaryDsp::new(sr);
    let params = DspOrganRotaryParams {
        upper_drawbars: [8, 8, 8, 8, 0, 0, 0, 0, 0],
        cabinet: DspRotaryCabinet::Classic122Wood,
        rotary_speed: DspRotarySpeed::ChoraleSlow,
        horn_slow_rpm: 40.0,
        horn_fast_rpm: 408.0,
        drum_slow_rpm: 36.0,
        drum_fast_rpm: 342.0,
        horn_accel_sec: 1.0,
        drum_accel_sec: 4.0,
        wet_mix: 1.0,
        ..Default::default()
    };
    engine.update_params(&params);
    engine.reset();
    engine.note_on(60, 0.9);
    engine.note_on(67, 0.9);

    let snap_slow = engine.meter_snapshot();
    assert!((snap_slow.horn_rpm - 40.0).abs() < 1.0);
    assert!((snap_slow.drum_rpm - 36.0).abs() < 1.0);

    engine.set_rotary_speed(DspRotarySpeed::TremoloFast);
    let empty: [f32; 0] = [];
    let mut out_l = vec![0.0_f32; 48_000];
    let mut out_r = vec![0.0_f32; 48_000];
    engine.process_block(&empty, &empty, &mut out_l, &mut out_r);

    let snap_1s = engine.meter_snapshot();
    let horn_progress = (snap_1s.horn_rpm - 40.0) / (408.0 - 40.0);
    let drum_progress = (snap_1s.drum_rpm - 36.0) / (342.0 - 36.0);
    assert!(
        horn_progress > drum_progress + 0.25,
        "horn should accelerate faster than drum: horn_progress={horn_progress:.3}, drum_progress={drum_progress:.3}"
    );
    assert!(snap_1s.horn_rpm > 240.0);
    assert!(snap_1s.drum_rpm > 80.0 && snap_1s.drum_rpm < 220.0);

    let mut diff_energy = 0.0_f64;
    for i in 12_000..48_000 {
        let d = f64::from(out_l[i] - out_r[i]);
        diff_energy += d * d;
    }
    let stereo_diff_rms = (diff_energy / 36_000.0).sqrt();
    assert!(
        stereo_diff_rms > 0.01,
        "expected measurable stereo Doppler difference L-R, got {stereo_diff_rms}"
    );
}

#[test]
fn scanner_chorus_and_tube_drive_add_measurable_modulation_and_harmonics() {
    let sr = 48_000.0_f32;
    let total = 24_000_usize;
    let empty: [f32; 0] = [];

    let mut clean_engine = TonewheelRotaryDsp::new(sr);
    let clean_params = DspOrganRotaryParams {
        tonewheel_model: DspTonewheelModel::StudioModernEqual,
        upper_drawbars: [0, 0, 8, 0, 0, 0, 0, 0, 0],
        scanner_enabled: false,
        scanner_mode: DspScannerMode::Off,
        key_click_level: 0.0,
        tonewheel_leakage: 0.0,
        tube_drive_db: 0.0,
        cabinet: DspRotaryCabinet::DirectLineBypass,
        wet_mix: 0.0,
        ..Default::default()
    };
    clean_engine.update_params(&clean_params);
    clean_engine.reset();
    clean_engine.note_on(69, 1.0);
    let mut clean_l = vec![0.0_f32; total];
    let mut clean_r = vec![0.0_f32; total];
    clean_engine.process_block(&empty, &empty, &mut clean_l, &mut clean_r);

    let mut chorus_engine = TonewheelRotaryDsp::new(sr);
    let chorus_params = DspOrganRotaryParams {
        scanner_enabled: true,
        scanner_mode: DspScannerMode::Chorus3,
        ..clean_params
    };
    chorus_engine.update_params(&chorus_params);
    chorus_engine.reset();
    chorus_engine.note_on(69, 1.0);
    let mut chorus_l = vec![0.0_f32; total];
    let mut chorus_r = vec![0.0_f32; total];
    chorus_engine.process_block(&empty, &empty, &mut chorus_l, &mut chorus_r);

    let mut mod_diff = 0.0_f64;
    for i in 4096..total {
        let d = f64::from(chorus_l[i] - clean_l[i]);
        mod_diff += d * d;
    }
    let chorus_delta_rms = (mod_diff / ((total - 4096) as f64)).sqrt();
    assert!(
        chorus_delta_rms > 0.015,
        "scanner chorus C3 delta rms={chorus_delta_rms} too small"
    );

    let mut driven_engine = TonewheelRotaryDsp::new(sr);
    let driven_params = DspOrganRotaryParams {
        tube_drive_db: 20.0,
        ..clean_params
    };
    driven_engine.update_params(&driven_params);
    driven_engine.reset();
    driven_engine.note_on(69, 1.0);
    let mut driven_l = vec![0.0_f32; total];
    let mut driven_r = vec![0.0_f32; total];
    driven_engine.process_block(&empty, &empty, &mut driven_l, &mut driven_r);

    let clean_harm = goertzel_power(&clean_l[8192..], 880.0, f64::from(sr))
        + goertzel_power(&clean_l[8192..], 1320.0, f64::from(sr));
    let driven_harm = goertzel_power(&driven_l[8192..], 880.0, f64::from(sr))
        + goertzel_power(&driven_l[8192..], 1320.0, f64::from(sr));
    assert!(
        driven_harm > clean_harm * 10.0 && driven_harm > 1e-5,
        "tube drive should add measurable 2nd/3rd harmonics: clean={clean_harm}, driven={driven_harm}"
    );
    assert!(driven_engine.meter_snapshot().tube_saturation_ratio > 0.1);
}

#[test]
fn nan_inf_and_denormal_external_inputs_produce_100_percent_finite_output() {
    let sr = 48_000.0_f32;
    let mut engine = TonewheelRotaryDsp::new(sr);
    let mut params = full_feature_params();
    params.tube_drive_db = f32::NAN;
    params.crossover_hz = f32::INFINITY;
    params.mic_angle_deg = f32::NEG_INFINITY;
    engine.update_params(&params);

    let mut ext_l = vec![0.0_f32; 512];
    let mut ext_r = vec![0.0_f32; 512];
    ext_l[0] = f32::NAN;
    ext_r[0] = f32::INFINITY;
    ext_l[1] = f32::NEG_INFINITY;
    ext_r[1] = f32::NAN;
    for i in 2..64 {
        ext_l[i] = 1e-38_f32;
        ext_r[i] = -1e-38_f32;
    }

    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];
    engine.process_block(&ext_l, &ext_r, &mut out_l, &mut out_r);
    assert!(out_l.iter().all(|x| x.is_finite() && !x.is_subnormal()));
    assert!(out_r.iter().all(|x| x.is_finite() && !x.is_subnormal()));

    let mut rec_in_l = vec![0.0_f32; 2048];
    let mut rec_in_r = vec![0.0_f32; 2048];
    for i in 0..2048 {
        let s = (0.35 * (TAU * 520.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        rec_in_l[i] = s;
        rec_in_r[i] = s;
    }
    let mut rec_out_l = vec![0.0_f32; 2048];
    let mut rec_out_r = vec![0.0_f32; 2048];
    engine.process_block(&rec_in_l, &rec_in_r, &mut rec_out_l, &mut rec_out_r);
    assert!(rec_out_l.iter().all(|x| x.is_finite() && !x.is_subnormal()));
    assert!(rec_out_r.iter().all(|x| x.is_finite() && !x.is_subnormal()));
    assert!(rms(&rec_out_l[1024..]) > 0.02);
}

#[test]
fn reset_restores_bit_exact_deterministic_output() {
    let sr = 48_000.0_f32;
    let total = 2048_usize;
    let mut engine = TonewheelRotaryDsp::new(sr);
    let params = full_feature_params();
    engine.update_params(&params);

    let ext_l = vec![0.0_f32; total];
    let ext_r = vec![0.0_f32; total];

    engine.reset();
    engine.note_on(60, 0.9);
    engine.note_on(64, 0.8);
    let mut run1_l = vec![0.0_f32; total];
    let mut run1_r = vec![0.0_f32; total];
    engine.process_block(&ext_l, &ext_r, &mut run1_l, &mut run1_r);

    engine.reset();
    engine.note_on(60, 0.9);
    engine.note_on(64, 0.8);
    let mut run2_l = vec![0.0_f32; total];
    let mut run2_r = vec![0.0_f32; total];
    engine.process_block(&ext_l, &ext_r, &mut run2_l, &mut run2_r);

    for i in 0..total {
        assert_eq!(run1_l[i].to_bits(), run2_l[i].to_bits());
        assert_eq!(run1_r[i].to_bits(), run2_r[i].to_bits());
    }
}

#[test]
fn foldback_mapping_and_wheel_frequencies_stay_in_bounds() {
    for key_idx in 0..ORGAN_DSP_KEY_COUNT {
        for db_idx in 0..ORGAN_DSP_DRAWBAR_COUNT {
            let wheel = foldback_wheel_index(key_idx, db_idx);
            assert!(wheel < ORGAN_DSP_TONEWHEEL_COUNT);
        }
    }
    let vintage_a4 = compute_wheel_frequency(45, DspTonewheelModel::Vintage1958B3);
    let equal_a4 = compute_wheel_frequency(45, DspTonewheelModel::StudioModernEqual);
    assert!((vintage_a4 - 440.0).abs() < 1e-6);
    assert!((equal_a4 - 440.0).abs() < 1e-6);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tonewheel_rotary_dsp");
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
        "tonewheel_bank.rs",
        "scanner_vibrato.rs",
        "tube_preamp.rs",
        "rotary_cabinet.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
