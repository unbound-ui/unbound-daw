use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;

use super::adaa_shaper::{AdaaBandShaper, eval_f0, eval_f1, eval_f2};
use super::{
    DSP_BAND_COUNT, DSP_HARMONIC_BINS, DSP_SPECTRUM_BINS, DspAdaaOrder, DspBandParams,
    DspCrossoverMode, DspSaturatorParams, DspTopology, MultibandAdaaSaturatorDsp,
};

fn rms(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum: f64 = buf.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum / (buf.len() as f64)).sqrt()
}

fn full_load_params(mode: DspCrossoverMode) -> DspSaturatorParams {
    DspSaturatorParams {
        split_hz: [160.0, 1200.0, 5600.0],
        crossover_mode: mode,
        bands: [
            DspBandParams {
                topology: DspTopology::Transformer,
                adaa_order: DspAdaaOrder::SecondOrder,
                drive_db: 14.0,
                bias_dc: 0.15,
                dynamics_depth: 0.35,
                env_attack_ms: 8.0,
                env_release_ms: 70.0,
                ms_ratio: -0.35,
                band_mix: 0.85,
                output_trim_db: 0.0,
                solo: false,
                mute: false,
                bypass: false,
            },
            DspBandParams {
                topology: DspTopology::Triode,
                adaa_order: DspAdaaOrder::SecondOrder,
                drive_db: 18.0,
                bias_dc: 0.25,
                dynamics_depth: -0.25,
                env_attack_ms: 12.0,
                env_release_ms: 90.0,
                ms_ratio: 0.0,
                band_mix: 1.0,
                output_trim_db: 0.0,
                solo: false,
                mute: false,
                bypass: false,
            },
            DspBandParams {
                topology: DspTopology::Pentode,
                adaa_order: DspAdaaOrder::SecondOrder,
                drive_db: 16.0,
                bias_dc: -0.15,
                dynamics_depth: 0.45,
                env_attack_ms: 5.0,
                env_release_ms: 60.0,
                ms_ratio: 0.25,
                band_mix: 0.9,
                output_trim_db: 0.0,
                solo: false,
                mute: false,
                bypass: false,
            },
            DspBandParams {
                topology: DspTopology::Wavefolder,
                adaa_order: DspAdaaOrder::SecondOrder,
                drive_db: 12.0,
                bias_dc: 0.1,
                dynamics_depth: 0.3,
                env_attack_ms: 6.0,
                env_release_ms: 50.0,
                ms_ratio: 0.6,
                band_mix: 0.8,
                output_trim_db: 0.0,
                solo: false,
                mute: false,
                bypass: false,
            },
        ],
        auto_level_compensation: true,
        input_trim_db: 0.0,
        output_trim_db: 0.0,
        global_mix: 1.0,
        selected_band: 1,
    }
}

#[test]
fn process_block_zero_heap_alloc() {
    let sr = 48_000.0_f32;
    let mut engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut params = full_load_params(DspCrossoverMode::MinimumPhaseLr4);
    engine.update_params(&params);

    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];

    let snap = assert_no_alloc(|| {
        for blk in 0..512_usize {
            if blk == 256 {
                params.crossover_mode = DspCrossoverMode::LinearPhaseFirLr4;
                params.bands[0].topology = DspTopology::Jfet;
                params.bands[3].topology = DspTopology::Bitcrusher;
                engine.update_params(&params);
            }
            for i in 0..BLOCK_FRAMES {
                let t = ((blk * BLOCK_FRAMES + i) as f64) / f64::from(sr);
                left[i] = (0.35 * (TAU * 110.0 * t).sin() + 0.25 * (TAU * 2400.0 * t).sin()) as f32;
                right[i] =
                    (0.30 * (TAU * 165.0 * t).sin() + 0.20 * (TAU * 3600.0 * t).sin()) as f32;
            }
            engine.process_block(&mut left, &mut right);
        }
        engine.meter_snapshot()
    });

    assert!(snap.total_thd_pct.is_finite());
    assert!(snap.global_auto_gain_db.is_finite());
    assert!(left.iter().all(|x| x.is_finite()));
    assert!(right.iter().all(|x| x.is_finite()));
}

#[test]
fn rt_vs_offline_max_abs_diff_le_1e6() {
    let sr = 48_000.0_f32;
    let total_frames = 4096_usize;
    let chunk_schedule = [17_usize, 64, 128, 256];

    for mode in [
        DspCrossoverMode::MinimumPhaseLr4,
        DspCrossoverMode::LinearPhaseFirLr4,
    ] {
        let params = full_load_params(mode);
        let mut rt = MultibandAdaaSaturatorDsp::new(sr);
        let mut offline = MultibandAdaaSaturatorDsp::new(sr);
        rt.update_params(&params);
        offline.update_params(&params);

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        for i in 0..total_frames {
            let t = (i as f64) / f64::from(sr);
            rt_l[i] = (0.4 * (TAU * 220.0 * t).sin() + 0.25 * (TAU * 3100.0 * t).sin()) as f32;
            rt_r[i] = (0.35 * (TAU * 330.0 * t).sin() - 0.2 * (TAU * 4700.0 * t).sin()) as f32;
        }
        let mut off_l = rt_l.clone();
        let mut off_r = rt_r.clone();

        let mut pos = 0_usize;
        let mut sched_idx = 0_usize;
        while pos < total_frames {
            let chunk = chunk_schedule[sched_idx % chunk_schedule.len()].min(total_frames - pos);
            rt.process_block(&mut rt_l[pos..pos + chunk], &mut rt_r[pos..pos + chunk]);
            pos += chunk;
            sched_idx += 1;
        }

        for i in 0..total_frames {
            offline.process_block(&mut off_l[i..i + 1], &mut off_r[i..i + 1]);
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff.max((rt_l[i] - off_l[i]).abs());
            max_diff = max_diff.max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "mode={mode:?} max_abs_diff={max_diff} exceeded 1e-6"
        );
    }
}

fn measure_aliasing_energy_db(topology: DspTopology, order: DspAdaaOrder, drive_db: f64) -> f64 {
    let sr = 48_000.0_f64;
    let freq = 9500.0_f64;
    let warmup = 2048_usize;
    let n = 4096_usize;
    let drive_lin = 10.0_f64.powf(drive_db * 0.05);
    let mut shaper = AdaaBandShaper::new(sr);

    for i in 0..warmup {
        let x = 0.85 * (TAU * freq * (i as f64) / sr).sin();
        let _ = shaper.process_sample(x, topology, order, drive_lin, 0.0);
    }

    let mut samples = vec![0.0_f64; n];
    for (i, slot) in samples.iter_mut().enumerate() {
        let t = ((warmup + i) as f64) / sr;
        let x = 0.85 * (TAU * freq * t).sin();
        *slot = shaper.process_sample(x, topology, order, drive_lin, 0.0);
    }

    let mut alias_energy = 0.0_f64;
    let mut fund_energy = 0.0_f64;
    let bin_hz = sr / (n as f64);
    let fundamental_bin = (freq / bin_hz).round() as usize;
    let second_harm_bin = ((2.0 * freq) / bin_hz).round() as usize;

    for bin in 4..(n / 2) {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (i, &s) in samples.iter().enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / ((n - 1) as f64)).cos());
            let angle = TAU * ((bin * i) as f64) / (n as f64);
            re += s * w * angle.cos();
            im -= s * w * angle.sin();
        }
        let p = re * re + im * im;
        if bin.abs_diff(fundamental_bin) <= 3 {
            fund_energy += p;
        } else if bin.abs_diff(second_harm_bin) <= 3 {
            continue;
        } else {
            alias_energy += p;
        }
    }

    10.0 * ((alias_energy + 1e-24) / (fund_energy + 1e-24)).log10()
}

#[test]
fn adaa_suppresses_high_freq_aliasing() {
    for (topology, drive_db) in [
        (DspTopology::Pentode, 24.0),
        (DspTopology::Wavefolder, 18.0),
    ] {
        let off_db = measure_aliasing_energy_db(topology, DspAdaaOrder::Off, drive_db);
        let adaa2_db = measure_aliasing_energy_db(topology, DspAdaaOrder::SecondOrder, drive_db);
        let reduction_db = off_db - adaa2_db;
        assert!(
            reduction_db >= 24.0,
            "topology={topology:?} off={off_db:.2} dB adaa2={adaa2_db:.2} dB reduction={reduction_db:.2} dB < 24 dB"
        );
    }
}

#[test]
fn lr4_crossover_flat_sum_response() {
    let sr = 48_000.0_f32;
    let test_freqs = [
        25.0_f64, 60.0, 160.0, 420.0, 1200.0, 2800.0, 5600.0, 11_000.0, 18_500.0,
    ];

    for (mode, expected_latency) in [
        (DspCrossoverMode::MinimumPhaseLr4, 0_usize),
        (DspCrossoverMode::LinearPhaseFirLr4, 63_usize),
    ] {
        let mut engine = MultibandAdaaSaturatorDsp::new(sr);
        let mut params = DspSaturatorParams {
            crossover_mode: mode,
            ..Default::default()
        };
        for b in &mut params.bands {
            b.bypass = true;
        }
        engine.update_params(&params);
        assert_eq!(engine.latency_samples(), expected_latency);

        for &freq in &test_freqs {
            engine.reset();
            let warmup = 4096_usize;
            let cycles = (freq * 0.15).round().max(4.0);
            let measure_len = ((cycles * f64::from(sr)) / freq).round() as usize;
            let total = warmup + measure_len;
            let mut left = vec![0.0_f32; total];
            let mut right = vec![0.0_f32; total];
            for i in 0..total {
                let s = (0.5 * (TAU * freq * (i as f64) / f64::from(sr)).sin()) as f32;
                left[i] = s;
                right[i] = s;
            }
            let in_rms = rms(&left[warmup..]);
            engine.process_block(&mut left, &mut right);
            let out_rms = rms(&left[warmup..]);
            let err_db = (20.0 * (out_rms / in_rms).log10()).abs();
            assert!(
                err_db <= 0.1,
                "mode={mode:?} freq={freq} Hz flatness error={err_db:.4} dB > 0.1 dB"
            );
        }
    }
}

#[test]
fn dc_blocker_removes_asymmetric_bias_offset() {
    let sr = 48_000.0_f32;
    let mut engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut params = DspSaturatorParams::default();
    for b in &mut params.bands {
        b.topology = DspTopology::Triode;
        b.adaa_order = DspAdaaOrder::SecondOrder;
        b.drive_db = 18.0;
        b.bias_dc = 0.8;
    }
    engine.update_params(&params);

    let total = 48_000_usize;
    let mut left = vec![0.0_f32; total];
    let mut right = vec![0.0_f32; total];
    for i in 0..total {
        let s = (0.25 * (TAU * 440.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }
    engine.process_block(&mut left, &mut right);

    let tail = &left[36_000..];
    let dc_mean = (tail.iter().map(|&x| f64::from(x)).sum::<f64>() / (tail.len() as f64)).abs();
    assert!(dc_mean <= 1e-3, "dc_mean={dc_mean} exceeded 1e-3");
}

#[test]
fn nan_inf_denormal_immunity() {
    let sr = 48_000.0_f32;
    let mut engine = MultibandAdaaSaturatorDsp::new(sr);
    let params = full_load_params(DspCrossoverMode::MinimumPhaseLr4);
    engine.update_params(&params);

    let mut left = vec![0.0_f32; 512];
    let mut right = vec![0.0_f32; 512];
    left[0] = f32::NAN;
    right[0] = f32::INFINITY;
    left[1] = f32::NEG_INFINITY;
    right[1] = f32::NAN;
    for i in 2..64 {
        left[i] = 1e-38_f32;
        right[i] = -1e-38_f32;
    }
    engine.process_block(&mut left, &mut right);
    assert!(left.iter().all(|x| x.is_finite() && !x.is_subnormal()));
    assert!(right.iter().all(|x| x.is_finite() && !x.is_subnormal()));

    let mut silent_l = vec![0.0_f32; 2048];
    let mut silent_r = vec![0.0_f32; 2048];
    engine.process_block(&mut silent_l, &mut silent_r);
    assert!(silent_l.iter().all(|x| x.is_finite() && !x.is_subnormal()));
    assert!(silent_r.iter().all(|x| x.is_finite() && !x.is_subnormal()));

    let mut recovery_l = vec![0.0_f32; 2048];
    let mut recovery_r = vec![0.0_f32; 2048];
    for i in 0..2048 {
        let s = (0.3 * (TAU * 500.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        recovery_l[i] = s;
        recovery_r[i] = s;
    }
    engine.process_block(&mut recovery_l, &mut recovery_r);
    assert!(recovery_l.iter().all(|x| x.is_finite()));
    assert!(rms(&recovery_l[1024..]) > 0.05);
}

#[test]
fn auto_rms_compensation_and_ms_matrix() {
    let sr = 48_000.0_f32;
    let total = 32_768_usize;

    let mut engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut params = DspSaturatorParams {
        auto_level_compensation: true,
        ..Default::default()
    };
    for b in &mut params.bands {
        b.topology = DspTopology::Triode;
        b.adaa_order = DspAdaaOrder::SecondOrder;
        b.drive_db = 24.0;
    }
    engine.update_params(&params);

    let mut left = vec![0.0_f32; total];
    let mut right = vec![0.0_f32; total];
    for i in 0..total {
        let t = (i as f64) / f64::from(sr);
        let s = (0.25 * (TAU * 440.0 * t).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }
    let in_rms = rms(&left[16_384..]);
    engine.process_block(&mut left, &mut right);
    let out_rms = rms(&left[16_384..]);
    let delta_db = (20.0 * (out_rms / in_rms).log10()).abs();
    assert!(
        delta_db <= 1.5,
        "auto RMS compensation delta={delta_db:.3} dB > 1.5 dB"
    );

    let mut mid_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut mid_params = DspSaturatorParams::default();
    for b in &mut mid_params.bands {
        b.topology = DspTopology::Pentode;
        b.drive_db = 20.0;
        b.ms_ratio = -1.0;
    }
    mid_engine.update_params(&mid_params);

    let mut side_only_l = vec![0.0_f32; 4096];
    let mut side_only_r = vec![0.0_f32; 4096];
    for i in 0..4096 {
        let s = (0.4 * (TAU * 600.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        side_only_l[i] = s;
        side_only_r[i] = -s;
    }
    let mut side_ref_l = side_only_l.clone();
    let mut side_ref_r = side_only_r.clone();
    let mut bypass_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut bypass_params = DspSaturatorParams::default();
    for b in &mut bypass_params.bands {
        b.bypass = true;
    }
    bypass_engine.update_params(&bypass_params);
    bypass_engine.process_block(&mut side_ref_l, &mut side_ref_r);
    mid_engine.process_block(&mut side_only_l, &mut side_only_r);

    let max_side_err = side_only_l
        .iter()
        .zip(side_ref_l.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_side_err < 1e-5,
        "pure Mid mode altered pure Side signal by {max_side_err}"
    );

    let mut side_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut side_params = DspSaturatorParams::default();
    for b in &mut side_params.bands {
        b.topology = DspTopology::Pentode;
        b.drive_db = 20.0;
        b.ms_ratio = 1.0;
    }
    side_engine.update_params(&side_params);

    let mut mid_only_l = vec![0.0_f32; 4096];
    let mut mid_only_r = vec![0.0_f32; 4096];
    for i in 0..4096 {
        let s = (0.4 * (TAU * 600.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        mid_only_l[i] = s;
        mid_only_r[i] = s;
    }
    let mut mid_ref_l = mid_only_l.clone();
    let mut mid_ref_r = mid_only_r.clone();
    bypass_engine.reset();
    bypass_engine.process_block(&mut mid_ref_l, &mut mid_ref_r);
    side_engine.process_block(&mut mid_only_l, &mut mid_only_r);

    let max_mid_err = mid_only_l
        .iter()
        .zip(mid_ref_l.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_mid_err < 1e-5,
        "pure Side mode altered pure Mid signal by {max_mid_err}"
    );
}

#[test]
fn band_solo_mute_bypass_and_dynamics_modulation() {
    let sr = 48_000.0_f32;
    let total = 8192_usize;

    let mut mute_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut mute_params = DspSaturatorParams::default();
    for b in &mut mute_params.bands {
        b.mute = true;
    }
    mute_engine.update_params(&mute_params);
    let mut l = vec![0.4_f32; total];
    let mut r = vec![0.4_f32; total];
    mute_engine.process_block(&mut l, &mut r);
    assert!(rms(&l[1024..]) < 1e-6);

    let mut solo_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut solo_params = DspSaturatorParams::default();
    solo_params.bands[0].solo = true;
    solo_engine.update_params(&solo_params);
    let mut hi_l = vec![0.0_f32; total];
    let mut hi_r = vec![0.0_f32; total];
    for i in 0..total {
        let s = (0.5 * (TAU * 10_000.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        hi_l[i] = s;
        hi_r[i] = s;
    }
    solo_engine.process_block(&mut hi_l, &mut hi_r);
    assert!(rms(&hi_l[2048..]) < 1e-3);

    let mut pos_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut neg_engine = MultibandAdaaSaturatorDsp::new(sr);
    let mut pos_params = DspSaturatorParams::default();
    let mut neg_params = DspSaturatorParams::default();
    for b in &mut pos_params.bands {
        b.topology = DspTopology::Triode;
        b.drive_db = 12.0;
        b.dynamics_depth = 0.8;
    }
    for b in &mut neg_params.bands {
        b.topology = DspTopology::Triode;
        b.drive_db = 12.0;
        b.dynamics_depth = -0.8;
    }
    pos_engine.update_params(&pos_params);
    neg_engine.update_params(&neg_params);

    let mut pos_l = vec![0.0_f32; total];
    let mut pos_r = vec![0.0_f32; total];
    for i in 0..total {
        let s = (0.4 * (TAU * 500.0 * (i as f64) / f64::from(sr)).sin()) as f32;
        pos_l[i] = s;
        pos_r[i] = s;
    }
    let mut neg_l = pos_l.clone();
    let mut neg_r = pos_r.clone();
    pos_engine.process_block(&mut pos_l, &mut pos_r);
    neg_engine.process_block(&mut neg_l, &mut neg_r);

    assert!(rms(&pos_l[4096..]) > rms(&neg_l[4096..]));
    let pos_snap = pos_engine.meter_snapshot();
    let neg_snap = neg_engine.meter_snapshot();
    assert!(pos_snap.band_env_mod[1] > 0.0);
    assert!(neg_snap.band_env_mod[1] < 0.0);
}

#[test]
fn meter_snapshot_finite_and_live_telemetry() {
    let sr = 48_000.0_f32;
    let mut engine = MultibandAdaaSaturatorDsp::new(sr);
    let params = full_load_params(DspCrossoverMode::MinimumPhaseLr4);
    engine.update_params(&params);

    let total = 4096_usize;
    let mut left = vec![0.0_f32; total];
    let mut right = vec![0.0_f32; total];
    for i in 0..total {
        let t = (i as f64) / f64::from(sr);
        let s = (0.3 * (TAU * 80.0 * t).sin()
            + 0.3 * (TAU * 500.0 * t).sin()
            + 0.25 * (TAU * 2500.0 * t).sin()
            + 0.2 * (TAU * 9000.0 * t).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }
    engine.process_block(&mut left, &mut right);

    let snap = engine.meter_snapshot();
    for b in 0..DSP_BAND_COUNT {
        assert!(snap.band_in_db[b].is_finite() && snap.band_in_db[b] > -60.0);
        assert!(snap.band_out_db[b].is_finite() && snap.band_out_db[b] > -60.0);
        assert!(snap.band_env_mod[b].is_finite());
        assert!(snap.band_auto_gain_db[b].is_finite());
    }
    for bin in 0..DSP_SPECTRUM_BINS {
        assert!(snap.pre_spectrum_db[bin].is_finite());
        assert!(snap.post_spectrum_db[bin].is_finite());
    }
    assert_eq!(snap.harmonic_thd_db.len(), DSP_HARMONIC_BINS);
    for &val in &snap.harmonic_thd_db {
        assert!(val.is_finite());
    }
    assert!(snap.total_thd_pct.is_finite() && snap.total_thd_pct > 0.1);
    assert!(snap.active_point_in.is_finite());
    assert!(snap.active_point_out.is_finite());
    assert!(snap.global_auto_gain_db.is_finite());
}

#[test]
fn adaa_antiderivatives_match_numerical_derivatives() {
    let h = 1e-6_f64;
    let topologies = [
        DspTopology::Triode,
        DspTopology::Pentode,
        DspTopology::Jfet,
        DspTopology::Transformer,
        DspTopology::Wavefolder,
        DspTopology::Bitcrusher,
    ];
    for topology in topologies {
        for step in -40..=40 {
            let x = (step as f64) * 0.1;
            let num_f0 = (eval_f1(topology, x + h) - eval_f1(topology, x - h)) / (2.0 * h);
            let num_f1 = (eval_f2(topology, x + h) - eval_f2(topology, x - h)) / (2.0 * h);
            let err0 = (num_f0 - eval_f0(topology, x)).abs();
            let err1 = (num_f1 - eval_f1(topology, x)).abs();
            assert!(
                err0 <= 1e-6,
                "topology={topology:?} x={x} F1' mismatch err={err0}"
            );
            assert!(
                err1 <= 1e-6,
                "topology={topology:?} x={x} F2' mismatch err={err1}"
            );
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/multiband_adaa_saturator_dsp");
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
        "params.rs",
        "crossover.rs",
        "adaa_shaper.rs",
        "envelope_autogain.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
