use core::f64::consts::TAU;

use super::{
    BandIndex, BandUpwardConfig, MultibandUpwardCompressorRmsDsp, MultibandUpwardConfig,
    UpwardCompressorError, db_to_linear, evaluate_band_upward_transfer, linear_to_db,
};

fn abs_diff(a: f64, b: f64) -> f64 {
    let d = a - b;
    if d < 0.0 { -d } else { d }
}

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amplitude: f64) -> f64 {
    let phase = TAU * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = super::sin_cos_f64(phase);
    amplitude * s
}

fn measure_rms_db(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let mut sum_sq = 0.0;
    for &s in samples {
        sum_sq += s * s;
    }
    let rms = super::sqrt_f64(sum_sq / (samples.len() as f64));
    linear_to_db(rms)
}

#[test]
fn core_math_helpers_match_expected_accuracy() {
    assert!(abs_diff(super::sqrt_f64(2.0), 1.414_213_562_373_095_1) < 1.0e-12);
    assert!(abs_diff(super::sqrt_f64(0.25), 0.5) < 1.0e-12);
    assert!(abs_diff(db_to_linear(0.0), 1.0) < 1.0e-12);
    assert!(abs_diff(db_to_linear(-20.0), 0.1) < 1.0e-12);
    assert!(abs_diff(db_to_linear(12.0), 3.981_071_705_534_972_2) < 1.0e-10);
    assert!(abs_diff(linear_to_db(0.1), -20.0) < 1.0e-10);
    assert!(abs_diff(linear_to_db(1.0), 0.0) < 1.0e-10);
    assert_eq!(linear_to_db(0.0), -120.0);

    let (s0, c0) = super::sin_cos_f64(0.0);
    assert!(abs_diff(s0, 0.0) < 1.0e-12);
    assert!(abs_diff(c0, 1.0) < 1.0e-12);

    let (s1, c1) = super::sin_cos_f64(TAU * 0.25);
    assert!(abs_diff(s1, 1.0) < 1.0e-12);
    assert!(abs_diff(c1, 0.0) < 1.0e-12);
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut bad_sr = MultibandUpwardConfig::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_sr).err(),
        Some(UpwardCompressorError::InvalidSampleRate)
    );
    assert!(
        UpwardCompressorError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut bad_xo = MultibandUpwardConfig::default();
    bad_xo.low_mid_hz = 1_000.0;
    bad_xo.mid_high_hz = 1_100.0;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_xo).err(),
        Some(UpwardCompressorError::InvalidCrossoverFrequencies)
    );

    let mut bad_floor = MultibandUpwardConfig::default();
    bad_floor.bands[0].threshold_db = -30.0;
    bad_floor.bands[0].noise_floor_db = -25.0;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_floor).err(),
        Some(UpwardCompressorError::InvalidNoiseFloor)
    );
    assert!(
        UpwardCompressorError::InvalidNoiseFloor
            .message()
            .contains("噪底门限")
    );

    let mut bad_ratio = MultibandUpwardConfig::default();
    bad_ratio.bands[1].ratio = 0.5;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_ratio).err(),
        Some(UpwardCompressorError::InvalidBandRatio)
    );

    let mut bad_boost = MultibandUpwardConfig::default();
    bad_boost.bands[2].max_boost_db = 48.0;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_boost).err(),
        Some(UpwardCompressorError::InvalidMaxBoost)
    );

    let mut bad_knee = MultibandUpwardConfig::default();
    bad_knee.bands[0].knee_db = -1.0;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_knee).err(),
        Some(UpwardCompressorError::InvalidKneeWidth)
    );

    let mut bad_rms = MultibandUpwardConfig::default();
    bad_rms.bands[0].rms_window_ms = 0.2;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_rms).err(),
        Some(UpwardCompressorError::InvalidRmsWindow)
    );

    let mut bad_mix = MultibandUpwardConfig::default();
    bad_mix.master_mix = 1.5;
    assert_eq!(
        MultibandUpwardCompressorRmsDsp::new(bad_mix).err(),
        Some(UpwardCompressorError::InvalidMix)
    );
}

#[test]
fn upward_transfer_hard_knee_ratio_and_max_boost_cap() {
    let cfg = BandUpwardConfig {
        enabled: true,
        threshold_db: -20.0,
        ratio: 2.0,
        max_boost_db: 10.0,
        noise_floor_db: -70.0,
        noise_floor_knee_db: 0.0,
        knee_db: 0.0,
        ..BandUpwardConfig::default()
    };

    let above = evaluate_band_upward_transfer(-10.0, &cfg);
    assert_eq!(above.target_boost_db, 0.0);

    let at_thresh = evaluate_band_upward_transfer(-20.0, &cfg);
    assert_eq!(at_thresh.target_boost_db, 0.0);

    let mid_quiet = evaluate_band_upward_transfer(-30.0, &cfg);
    assert!(abs_diff(mid_quiet.raw_upward_boost_db, 5.0) < 1.0e-12);
    assert!(abs_diff(mid_quiet.target_boost_db, 5.0) < 1.0e-12);
    assert!(!mid_quiet.noise_floor_protected);

    let very_quiet = evaluate_band_upward_transfer(-50.0, &cfg);
    assert!(abs_diff(very_quiet.raw_upward_boost_db, 15.0) < 1.0e-12);
    assert!(abs_diff(very_quiet.capped_boost_db, 10.0) < 1.0e-12);
    assert!(abs_diff(very_quiet.target_boost_db, 10.0) < 1.0e-12);
}

#[test]
fn soft_knee_provides_smooth_monotonic_transition_across_threshold() {
    let cfg = BandUpwardConfig {
        enabled: true,
        threshold_db: -20.0,
        ratio: 4.0,
        max_boost_db: 18.0,
        noise_floor_db: -80.0,
        noise_floor_knee_db: 0.0,
        knee_db: 8.0,
        ..BandUpwardConfig::default()
    };

    let above_knee = evaluate_band_upward_transfer(-16.0, &cfg);
    assert!(abs_diff(above_knee.target_boost_db, 0.0) < 1.0e-12);

    let at_threshold = evaluate_band_upward_transfer(-20.0, &cfg);
    assert!(abs_diff(at_threshold.target_boost_db, 0.75) < 1.0e-12);

    let below_knee = evaluate_band_upward_transfer(-24.0, &cfg);
    assert!(abs_diff(below_knee.target_boost_db, 3.0) < 1.0e-12);

    let mut prev_boost = 0.0;
    let mut step = 0;
    while step <= 40 {
        let level_db = -16.0 - 0.25 * (step as f64);
        let eval = evaluate_band_upward_transfer(level_db, &cfg);
        assert!(eval.target_boost_db >= prev_boost - 1.0e-12);
        prev_boost = eval.target_boost_db;
        step += 1;
    }
}

#[test]
fn noise_floor_cutoff_prevents_floor_lift_and_transitions_smoothly() {
    let cfg = BandUpwardConfig {
        enabled: true,
        threshold_db: -20.0,
        ratio: 3.0,
        max_boost_db: 12.0,
        noise_floor_db: -60.0,
        noise_floor_knee_db: 6.0,
        knee_db: 4.0,
        ..BandUpwardConfig::default()
    };

    let below_floor = evaluate_band_upward_transfer(-64.0, &cfg);
    assert_eq!(below_floor.noise_floor_gate, 0.0);
    assert_eq!(below_floor.target_boost_db, 0.0);
    assert!(below_floor.noise_floor_protected);

    let at_floor = evaluate_band_upward_transfer(-60.0, &cfg);
    assert!(abs_diff(at_floor.noise_floor_gate, 0.5) < 1.0e-12);
    assert!(abs_diff(at_floor.target_boost_db, 6.0) < 1.0e-12);
    assert!(at_floor.noise_floor_protected);

    let above_floor = evaluate_band_upward_transfer(-55.0, &cfg);
    assert_eq!(above_floor.noise_floor_gate, 1.0);
    assert!(abs_diff(above_floor.target_boost_db, 12.0) < 1.0e-12);
    assert!(!above_floor.noise_floor_protected);
}

#[test]
fn three_band_crossover_sums_flat_when_compression_disabled() {
    let mut cfg = MultibandUpwardConfig::default();
    for band in &mut cfg.bands {
        band.enabled = false;
    }
    let Ok(mut dsp) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let test_freqs = [80.0, 200.0, 800.0, 2_500.0, 6_000.0];
    let sr = cfg.sample_rate_hz;
    let total = 4_096;
    let settle = 2_048;

    for &freq in &test_freqs {
        dsp.reset();
        let mut input_tail = [0.0; 2_048];
        let mut output_tail = [0.0; 2_048];
        for i in 0..total {
            let x = sine_sample(freq, sr, i, 0.5);
            let y = dsp.process_sample_mono(x);
            if i >= settle {
                input_tail[i - settle] = x;
                output_tail[i - settle] = y;
            }
        }
        let in_db = measure_rms_db(&input_tail);
        let out_db = measure_rms_db(&output_tail);
        assert!(abs_diff(in_db, out_db) < 0.15);
    }
}

#[test]
fn multiband_independent_upward_boost_and_noise_floor_protection_in_realtime_stream() {
    let mut cfg = MultibandUpwardConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.low_mid_hz = 200.0;
    cfg.mid_high_hz = 2_000.0;
    for band in &mut cfg.bands {
        band.threshold_db = -20.0;
        band.ratio = 2.0;
        band.max_boost_db = 10.0;
        band.noise_floor_db = -58.0;
        band.noise_floor_knee_db = 4.0;
        band.knee_db = 0.0;
        band.rms_window_ms = 10.0;
        band.attack_ms = 2.0;
        band.release_ms = 15.0;
    }

    let Ok(mut dsp) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let low_amp = db_to_linear(-34.0) * super::sqrt_f64(2.0);
    let high_amp = db_to_linear(-10.0) * super::sqrt_f64(2.0);
    for i in 0..9_600 {
        let low_sig = sine_sample(80.0, 48_000.0, i, low_amp);
        let high_sig = sine_sample(10_000.0, 48_000.0, i, high_amp);
        let _ = dsp.process_sample_mono(low_sig + high_sig);
    }

    let meter = dsp.meter_snapshot();
    assert!(meter.bands[BandIndex::Low.as_usize()].applied_boost_db > 5.5);
    assert!(meter.bands[BandIndex::Low.as_usize()].applied_boost_db <= 10.0);
    assert!(meter.bands[BandIndex::Mid.as_usize()].noise_floor_protected);
    assert!(meter.bands[BandIndex::Mid.as_usize()].applied_boost_db < 0.25);
    assert!(meter.bands[BandIndex::High.as_usize()].applied_boost_db < 0.15);

    dsp.reset();
    let ultra_quiet = db_to_linear(-75.0) * super::sqrt_f64(2.0);
    for i in 0..4_800 {
        let x = sine_sample(700.0, 48_000.0, i, ultra_quiet);
        let _ = dsp.process_sample_mono(x);
    }
    let quiet_meter = dsp.band_meter(BandIndex::Mid);
    assert!(quiet_meter.noise_floor_protected);
    assert!(quiet_meter.applied_boost_db < 1.0e-6);
}

#[test]
fn stereo_processing_links_gain_and_validates_lengths() {
    let cfg = MultibandUpwardConfig::default();
    let Ok(mut dsp_stereo) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_mono) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut bad_l = [0.0; 4];
    let mut bad_r = [0.0; 3];
    assert_eq!(
        dsp_stereo.process_block_stereo(&mut bad_l, &mut bad_r),
        Err(UpwardCompressorError::BufferLengthMismatch)
    );

    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut mono = [0.0; 512];
    let amp = db_to_linear(-32.0);
    for i in 0..512 {
        let s = sine_sample(900.0, cfg.sample_rate_hz, i, amp);
        left[i] = s;
        right[i] = s;
        mono[i] = s;
    }

    assert_eq!(
        dsp_stereo.process_block_stereo(&mut left, &mut right),
        Ok(())
    );
    dsp_mono.process_block_mono(&mut mono);

    for i in 0..512 {
        assert!(abs_diff(left[i], right[i]) < 1.0e-12);
        assert!(abs_diff(left[i], mono[i]) < 1.0e-12);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let cfg = MultibandUpwardConfig::default();
    let Ok(mut dsp) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let out_nan = dsp.process_sample_mono(f64::NAN);
    let out_inf = dsp.process_sample_mono(f64::INFINITY);
    let out_neg_inf = dsp.process_sample_mono(f64::NEG_INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_neg_inf.is_finite());

    for i in 0..256 {
        let y = dsp.process_sample_mono(sine_sample(500.0, cfg.sample_rate_hz, i, 0.1));
        assert!(y.is_finite());
    }
}

#[test]
fn attack_pulls_boost_down_faster_than_release_raises_boost() {
    let mut cfg = MultibandUpwardConfig::default();
    for band in &mut cfg.bands {
        band.threshold_db = -20.0;
        band.ratio = 2.5;
        band.max_boost_db = 12.0;
        band.noise_floor_db = -65.0;
        band.noise_floor_knee_db = 2.0;
        band.knee_db = 0.0;
        band.rms_window_ms = 5.0;
        band.attack_ms = 2.0;
        band.release_ms = 120.0;
    }

    let Ok(mut dsp) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let quiet_amp = db_to_linear(-36.0) * super::sqrt_f64(2.0);
    for i in 0..16_000 {
        let _ = dsp.process_sample_mono(sine_sample(800.0, 48_000.0, i, quiet_amp));
    }
    let boosted = dsp.band_meter(BandIndex::Mid).applied_boost_db;
    assert!(boosted > 6.0);

    let loud_amp = db_to_linear(-6.0) * super::sqrt_f64(2.0);
    for i in 0..480 {
        let _ = dsp.process_sample_mono(sine_sample(800.0, 48_000.0, i, loud_amp));
    }
    let after_transient = dsp.band_meter(BandIndex::Mid).applied_boost_db;
    assert!(after_transient < boosted * 0.35);
}

#[test]
fn reset_and_update_config_behave_deterministically() {
    let cfg = MultibandUpwardConfig::default();
    let Ok(mut dsp) = MultibandUpwardCompressorRmsDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut run_a = [0.0; 256];
    let mut run_b = [0.0; 256];
    for i in 0..256 {
        let x = sine_sample(600.0, cfg.sample_rate_hz, i, 0.05);
        run_a[i] = dsp.process_sample_mono(x);
    }
    dsp.reset();
    for i in 0..256 {
        let x = sine_sample(600.0, cfg.sample_rate_hz, i, 0.05);
        run_b[i] = dsp.process_sample_mono(x);
    }
    for i in 0..256 {
        assert!(abs_diff(run_a[i], run_b[i]) < 1.0e-12);
    }

    let mut next_cfg = *dsp.config();
    next_cfg.master_mix = 0.0;
    assert_eq!(dsp.update_config(next_cfg), Ok(()));
    let dry_out = dsp.process_sample_mono(0.25);
    assert!(abs_diff(dry_out, 0.25) < 1.0e-12);
}
