use super::*;

fn sine_f64(phase: f64) -> f64 {
    let two_pi = 2.0 * core::f64::consts::PI;
    let turns = (phase / two_pi) as i64;
    let mut x = phase - (turns as f64) * two_pi;
    if x > core::f64::consts::PI {
        x -= two_pi;
    } else if x < -core::f64::consts::PI {
        x += two_pi;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut ax = abs_f64(x);
    if ax > core::f64::consts::FRAC_PI_2 {
        ax = core::f64::consts::PI - ax;
    }
    let x2 = ax * ax;
    let mut term = ax;
    let mut sum = ax;
    let mut n = 1;
    while n <= 9 {
        let f1 = (2 * n) as f64;
        let f2 = (2 * n + 1) as f64;
        term = -term * x2 / (f1 * f2);
        sum += term;
        n += 1;
    }
    sign * sum
}

fn measure_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    for &s in samples {
        acc += s * s;
    }
    sqrt_f64(acc / (samples.len() as f64))
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    let diff = abs_f64(actual - expected);
    assert!(
        diff <= tolerance,
        "actual={} expected={} diff={} tol={}",
        actual,
        expected,
        diff,
        tolerance
    );
}

#[test]
fn pure_core_math_primitives_are_accurate() {
    assert_near(sqrt_f64(0.0), 0.0, 1.0e-12);
    assert_near(sqrt_f64(2.0), 1.414_213_562_373_095_1, 1.0e-12);
    assert_near(sqrt_f64(144.0), 12.0, 1.0e-12);

    assert_near(exp_f64(0.0), 1.0, 1.0e-12);
    assert_near(exp_f64(1.0), core::f64::consts::E, 1.0e-11);
    assert_near(exp_f64(-2.5), 0.082_084_998_623_898_8, 1.0e-11);

    assert_near(ln_f64(1.0), 0.0, 1.0e-12);
    assert_near(ln_f64(core::f64::consts::E), 1.0, 1.0e-11);
    assert_near(ln_f64(10.0), core::f64::consts::LN_10, 1.0e-11);

    assert_near(log10_f64(1000.0), 3.0, 1.0e-11);
    assert_near(pow10_f64(-2.0), 0.01, 1.0e-12);
    assert_near(db_to_linear(-6.020_599_913_279_624), 0.5, 1.0e-10);
    assert_near(linear_to_db(0.5), -6.020_599_913_279_624, 1.0e-9);

    assert_near(tan_f64(0.0), 0.0, 1.0e-12);
    assert_near(tan_f64(core::f64::consts::FRAC_PI_4), 1.0, 1.0e-11);
    assert_near(
        tan_f64(core::f64::consts::PI / 3.0),
        1.732_050_807_568_877_2,
        1.0e-10,
    );
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut cfg = BandConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidSampleRate));
    assert!(!DynamicEqError::InvalidSampleRate.message_zh().is_ascii());

    let mut cfg = BandConfig::default();
    cfg.center_freq_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidCenterFrequency));

    let mut cfg = BandConfig::default();
    cfg.q = 0.01;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidFilterQ));

    let mut cfg = BandConfig::default();
    cfg.curve.threshold_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidThresholdDb));

    let mut cfg = BandConfig::default();
    cfg.curve.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidRatio));

    let mut cfg = BandConfig::default();
    cfg.curve.knee_db = -1.0;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidKneeDb));

    let mut cfg = BandConfig::default();
    cfg.curve.max_range_db = 48.0;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidDynamicRangeDb));

    let mut cfg = BandConfig::default();
    cfg.detector.rms_peak_blend = 1.5;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidDetectorBlend));

    let mut cfg = BandConfig::default();
    cfg.stereo_link_amount = -0.2;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidStereoLinkAmount));

    let mut cfg = BandConfig::default();
    cfg.sidechain.mode = SidechainFilterMode::BandLimited;
    cfg.sidechain.highpass_hz = 2_000.0;
    cfg.sidechain.lowpass_hz = 1_000.0;
    assert_eq!(
        cfg.validate(),
        Err(DynamicEqError::InvalidSidechainBandBounds)
    );
    assert!(
        !DynamicEqError::InvalidSidechainBandBounds
            .message_zh()
            .is_ascii()
    );
}

#[test]
fn svf_static_magnitude_matches_bell_and_shelves() {
    let mut cfg = BandConfig::default();
    cfg.center_freq_hz = 1_000.0;
    cfg.q = 2.0;
    cfg.shape = DynamicEqBandShape::Bell;
    let Ok(proc_bell) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mag_center) = proc_bell.compute_static_magnitude_db(1_000.0, -6.0) else {
        assert!(false);
        return;
    };
    let Ok(mag_far) = proc_bell.compute_static_magnitude_db(50.0, -6.0) else {
        assert!(false);
        return;
    };
    assert_near(mag_center, -6.0, 0.05);
    assert_near(mag_far, 0.0, 0.1);

    cfg.shape = DynamicEqBandShape::LowShelf;
    cfg.center_freq_hz = 250.0;
    cfg.q = 0.707_106_781_186_547_6;
    let Ok(proc_ls) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mag_low) = proc_ls.compute_static_magnitude_db(20.0, 6.0) else {
        assert!(false);
        return;
    };
    let Ok(mag_high) = proc_ls.compute_static_magnitude_db(10_000.0, 6.0) else {
        assert!(false);
        return;
    };
    assert_near(mag_low, 6.0, 0.1);
    assert_near(mag_high, 0.0, 0.05);

    cfg.shape = DynamicEqBandShape::HighShelf;
    cfg.center_freq_hz = 4_000.0;
    let Ok(proc_hs) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mag_hs_low) = proc_hs.compute_static_magnitude_db(40.0, -9.0) else {
        assert!(false);
        return;
    };
    let Ok(mag_hs_high) = proc_hs.compute_static_magnitude_db(18_000.0, -9.0) else {
        assert!(false);
        return;
    };
    assert_near(mag_hs_low, 0.0, 0.05);
    assert_near(mag_hs_high, -9.0, 0.4);
}

#[test]
fn dynamic_gain_computer_covers_all_four_modes_and_soft_knee() {
    let down_comp = DynamicCurveConfig {
        mode: DynamicMode::DownwardCompress,
        threshold_db: -20.0,
        ratio: 4.0,
        knee_db: 0.0,
        max_range_db: 18.0,
        static_gain_db: 0.0,
        invert_polarity: false,
    };
    assert_near(
        compute_dynamic_gain_delta_db(-30.0, &down_comp),
        0.0,
        1.0e-9,
    );
    assert_near(
        compute_dynamic_gain_delta_db(-8.0, &down_comp),
        -9.0,
        1.0e-9,
    );
    assert_near(
        compute_dynamic_gain_delta_db(20.0, &down_comp),
        -18.0,
        1.0e-9,
    );

    let soft_comp = DynamicCurveConfig {
        knee_db: 10.0,
        ..down_comp
    };
    let at_thresh = compute_dynamic_gain_delta_db(-20.0, &soft_comp);
    assert!(at_thresh < -0.5 && at_thresh > -3.0);

    let down_exp = DynamicCurveConfig {
        mode: DynamicMode::DownwardExpand,
        threshold_db: -20.0,
        ratio: 2.0,
        knee_db: 0.0,
        max_range_db: 15.0,
        static_gain_db: 0.0,
        invert_polarity: false,
    };
    assert_near(compute_dynamic_gain_delta_db(-10.0, &down_exp), 0.0, 1.0e-9);
    assert_near(
        compute_dynamic_gain_delta_db(-28.0, &down_exp),
        -8.0,
        1.0e-9,
    );
    assert_near(
        compute_dynamic_gain_delta_db(-50.0, &down_exp),
        -15.0,
        1.0e-9,
    );

    let up_comp = DynamicCurveConfig {
        mode: DynamicMode::UpwardCompress,
        threshold_db: -24.0,
        ratio: 2.0,
        knee_db: 0.0,
        max_range_db: 10.0,
        static_gain_db: 0.0,
        invert_polarity: false,
    };
    assert_near(compute_dynamic_gain_delta_db(-18.0, &up_comp), 0.0, 1.0e-9);
    assert_near(compute_dynamic_gain_delta_db(-36.0, &up_comp), 6.0, 1.0e-9);

    let up_exp = DynamicCurveConfig {
        mode: DynamicMode::UpwardExpand,
        threshold_db: -18.0,
        ratio: 1.5,
        knee_db: 0.0,
        max_range_db: 9.0,
        static_gain_db: 0.0,
        invert_polarity: false,
    };
    assert_near(compute_dynamic_gain_delta_db(-24.0, &up_exp), 0.0, 1.0e-9);
    assert_near(compute_dynamic_gain_delta_db(-6.0, &up_exp), 6.0, 1.0e-9);

    let inverted = DynamicCurveConfig {
        invert_polarity: true,
        ..up_exp
    };
    assert_near(compute_dynamic_gain_delta_db(-6.0, &inverted), -6.0, 1.0e-9);
}

#[test]
fn hybrid_detector_tracks_peak_rms_and_hold_ballistics() {
    let sr = 48_000.0;
    let peak_cfg = DetectorConfig {
        attack_ms: 0.2,
        release_ms: 50.0,
        hold_ms: 10.0,
        rms_window_ms: 10.0,
        rms_peak_blend: 0.0,
        key_trim_db: 0.0,
    };
    let rms_cfg = DetectorConfig {
        rms_peak_blend: 1.0,
        ..peak_cfg
    };
    let mut peak_det = HybridEnvelopeDetector::new(&peak_cfg, sr);
    let mut rms_det = HybridEnvelopeDetector::new(&rms_cfg, sr);

    let mut peak_db = DETECTOR_FLOOR_DB;
    let mut rms_db = DETECTOR_FLOOR_DB;
    let omega = 2.0 * core::f64::consts::PI * 1_000.0 / sr;
    for n in 0..4800 {
        let s = sine_f64(omega * (n as f64));
        peak_db = peak_det.process_sample(s);
        rms_db = rms_det.process_sample(s);
    }
    assert!(peak_db > rms_db + 1.5);
    assert_near(rms_db, -3.01, 0.35);

    let before_hold = peak_det.peak_envelope();
    for _ in 0..240 {
        let _ = peak_det.process_sample(0.0);
    }
    let during_hold = peak_det.peak_envelope();
    assert_near(during_hold, before_hold, 1.0e-9);

    for _ in 0..4800 {
        let _ = peak_det.process_sample(0.0);
    }
    assert!(peak_det.peak_envelope() < before_hold * 0.25);
}

#[test]
fn sidechain_bandpass_selects_in_band_signal_and_rejects_out_of_band() {
    let mut cfg = BandConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.center_freq_hz = 2_000.0;
    cfg.q = 3.0;
    cfg.curve.mode = DynamicMode::DownwardCompress;
    cfg.curve.threshold_db = -18.0;
    cfg.curve.ratio = 6.0;
    cfg.curve.knee_db = 0.0;
    cfg.curve.max_range_db = 15.0;
    cfg.detector.attack_ms = 2.0;
    cfg.detector.release_ms = 40.0;
    cfg.detector.rms_peak_blend = 0.5;
    cfg.coeff_smoothing_ms = 2.0;

    let Ok(mut proc_in_band) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut proc_out_band) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let sr = cfg.sample_rate_hz;
    let w_in = 2.0 * core::f64::consts::PI * 2_000.0 / sr;
    let w_out = 2.0 * core::f64::consts::PI * 150.0 / sr;
    let mut out_in_band = [0.0_f64; 1024];
    let mut out_out_band = [0.0_f64; 1024];

    for n in 0..6000 {
        let s_in = 0.8 * sine_f64(w_in * (n as f64));
        let s_out = 0.8 * sine_f64(w_out * (n as f64));
        let (y_in, _) = proc_in_band.process_sample(s_in, s_in, None, None);
        let (y_out, _) = proc_out_band.process_sample(s_out, s_out, None, None);
        if n >= 6000 - 1024 {
            let idx = n - (6000 - 1024);
            out_in_band[idx] = y_in;
            out_out_band[idx] = y_out;
        }
    }

    let tele_in = proc_in_band.telemetry();
    let tele_out = proc_out_band.telemetry();
    assert!(tele_in.dynamic_gain_left_db < -6.0);
    assert!(tele_out.dynamic_gain_left_db > -0.5);

    let rms_in = measure_rms(&out_in_band);
    let rms_out = measure_rms(&out_out_band);
    assert!(rms_in < rms_out * 0.55);
}

#[test]
fn stereo_link_modes_behave_distinctly() {
    let mut base_cfg = BandConfig::default();
    base_cfg.center_freq_hz = 1_000.0;
    base_cfg.curve.threshold_db = -20.0;
    base_cfg.curve.ratio = 8.0;
    base_cfg.curve.knee_db = 0.0;
    base_cfg.curve.max_range_db = 18.0;
    base_cfg.detector.attack_ms = 1.0;
    base_cfg.detector.release_ms = 50.0;
    base_cfg.coeff_smoothing_ms = 1.0;

    let mut dual_cfg = base_cfg;
    dual_cfg.stereo_link_mode = StereoLinkMode::DualMono;
    let Ok(mut dual) = DynamicEqBandProcessor::new(dual_cfg) else {
        assert!(false);
        return;
    };

    let mut max_cfg = base_cfg;
    max_cfg.stereo_link_mode = StereoLinkMode::MaxLink;
    max_cfg.stereo_link_amount = 1.0;
    let Ok(mut max_linked) = DynamicEqBandProcessor::new(max_cfg) else {
        assert!(false);
        return;
    };

    let mut mid_only_cfg = base_cfg;
    mid_only_cfg.stereo_link_mode = StereoLinkMode::MidOnly;
    let Ok(mut mid_only) = DynamicEqBandProcessor::new(mid_only_cfg) else {
        assert!(false);
        return;
    };

    let w = 2.0 * core::f64::consts::PI * 1_000.0 / 48_000.0;
    for n in 0..4000 {
        let loud = 0.9 * sine_f64(w * (n as f64));
        let quiet = 0.01 * sine_f64(w * (n as f64));
        let _ = dual.process_sample(loud, quiet, None, None);
        let _ = max_linked.process_sample(loud, quiet, None, None);
        let _ = mid_only.process_sample(loud, -loud, None, None);
    }

    let t_dual = dual.telemetry();
    assert!(t_dual.dynamic_gain_left_db < -8.0);
    assert_near(t_dual.dynamic_gain_right_db, 0.0, 0.1);

    let t_max = max_linked.telemetry();
    assert_near(
        t_max.dynamic_gain_left_db,
        t_max.dynamic_gain_right_db,
        0.05,
    );
    assert!(t_max.dynamic_gain_right_db < -8.0);

    let t_mid = mid_only.telemetry();
    assert_near(t_mid.dynamic_gain_left_db, 0.0, 0.1);
    assert_near(t_mid.dynamic_gain_right_db, 0.0, 1.0e-9);
}

#[test]
fn external_sidechain_and_audition_work_as_expected() {
    let mut cfg = BandConfig::default();
    cfg.center_freq_hz = 1_000.0;
    cfg.sidechain.source = SidechainSource::External;
    cfg.sidechain.mode = SidechainFilterMode::BandPass;
    cfg.sidechain.frequency_hz = 1_000.0;
    cfg.curve.threshold_db = -24.0;
    cfg.curve.ratio = 5.0;
    cfg.curve.knee_db = 0.0;
    cfg.curve.max_range_db = 16.0;
    cfg.detector.attack_ms = 1.0;
    cfg.coeff_smoothing_ms = 1.0;

    let Ok(mut proc) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let w = 2.0 * core::f64::consts::PI * 1_000.0 / 48_000.0;
    let mut left_buf = [0.0_f64; 512];
    let mut right_buf = [0.0_f64; 512];
    let mut ext_buf = [0.0_f64; 512];
    for i in 0..512 {
        let s = sine_f64(w * (i as f64));
        left_buf[i] = 0.05 * s;
        right_buf[i] = 0.05 * s;
        ext_buf[i] = 0.8 * s;
    }

    for _ in 0..6 {
        let mut l = left_buf;
        let mut r = right_buf;
        let res = proc.process_block(&mut l, &mut r, Some(&ext_buf), Some(&ext_buf));
        assert!(res.is_ok());
    }
    assert!(proc.telemetry().dynamic_gain_left_db < -8.0);

    cfg.sidechain_audition = true;
    assert!(proc.update_config(cfg).is_ok());
    let mut audition_l = [0.0_f64; 512];
    let mut audition_r = [0.0_f64; 512];
    assert!(
        proc.process_block(
            &mut audition_l,
            &mut audition_r,
            Some(&ext_buf),
            Some(&ext_buf)
        )
        .is_ok()
    );
    assert!(measure_rms(&audition_l) > 0.35);
}

#[test]
fn coefficient_smoothing_prevents_zipper_steps_and_handles_non_finite_inputs() {
    let mut cfg = BandConfig::default();
    cfg.center_freq_hz = 400.0;
    cfg.coeff_smoothing_ms = 20.0;
    let Ok(mut proc) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    cfg.center_freq_hz = 4_000.0;
    assert!(proc.update_config(cfg).is_ok());

    let mut prev_freq = proc.telemetry().smoothed_freq_hz;
    let mut max_step = 0.0;
    for _ in 0..2000 {
        let (l, r) = proc.process_sample(0.25, -0.25, None, None);
        assert!(l.is_finite() && r.is_finite());
        let cur_freq = proc.telemetry().smoothed_freq_hz;
        let step = abs_f64(cur_freq - prev_freq);
        if step > max_step {
            max_step = step;
        }
        assert!(cur_freq >= prev_freq - 1.0e-9);
        prev_freq = cur_freq;
    }
    assert!(max_step < 10.0);
    assert!(prev_freq > 3_500.0);

    let (nan_l, nan_r) =
        proc.process_sample(f64::NAN, f64::INFINITY, Some(f64::NEG_INFINITY), None);
    assert!(nan_l.is_finite() && nan_r.is_finite());

    let mut l32 = [0.2_f32; 64];
    let mut r32 = [0.2_f32; 32];
    assert_eq!(
        proc.process_block_f32(&mut l32, &mut r32, None, None),
        Err(DynamicEqError::ChannelBufferLengthMismatch)
    );
}

#[test]
fn bypass_crossfade_and_reset_restore_clean_state() {
    let mut cfg = BandConfig::default();
    cfg.curve.static_gain_db = -12.0;
    cfg.bypass = true;
    let Ok(mut proc) = DynamicEqBandProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (out_l, out_r) = proc.process_sample(0.5, -0.5, None, None);
    assert_near(out_l, 0.5, 1.0e-9);
    assert_near(out_r, -0.5, 1.0e-9);

    cfg.bypass = false;
    assert!(proc.update_config(cfg).is_ok());
    for _ in 0..1000 {
        let _ = proc.process_sample(0.6, 0.6, None, None);
    }
    proc.reset();
    let tele = proc.telemetry();
    assert_near(tele.detector_left_db, DETECTOR_FLOOR_DB, 1.0e-9);
    assert_near(tele.dynamic_gain_left_db, 0.0, 1.0e-9);
    assert_near(tele.applied_gain_left_db, -12.0, 1.0e-9);
}
