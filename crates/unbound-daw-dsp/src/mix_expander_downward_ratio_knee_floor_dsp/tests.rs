use super::{
    DetectionMode, DownwardExpanderConfig, DownwardExpanderDsp, ExpanderError, KneeCurveMode,
    db_to_linear, effective_slope_at_db, evaluate_transfer, exp_f64, linear_to_db, ln_f64,
    log10_f64, pow10_f64, sqrt_f64,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn math_helpers_accuracy() {
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(exp_f64(1.0), core::f64::consts::E, 1.0e-12));
    assert!(approx_eq(exp_f64(-3.5), 0.030_197_383_422_318_5, 1.0e-11));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_f64(core::f64::consts::E), 1.0, 1.0e-12));
    assert!(approx_eq(log10_f64(1000.0), 3.0, 1.0e-11));
    assert!(approx_eq(pow10_f64(-2.0), 0.01, 1.0e-11));
    assert!(approx_eq(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-12));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1.0e-11));
    assert!(approx_eq(linear_to_db(0.1, -144.0), -20.0, 1.0e-9));
    assert_eq!(linear_to_db(0.0, -144.0), -144.0);
    assert_eq!(linear_to_db(f64::NAN, -144.0), -144.0);
}

#[test]
fn config_validation_and_zh_messages() {
    let valid = DownwardExpanderConfig::default();
    assert!(valid.validate().is_ok());
    assert!(
        DownwardExpanderConfig::gentle_noise_reduction(48_000.0)
            .validate()
            .is_ok()
    );
    assert!(
        DownwardExpanderConfig::drum_bleed_control(44_100.0)
            .validate()
            .is_ok()
    );

    let mut bad = valid;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(ExpanderError::InvalidSampleRate));
    assert!(!ExpanderError::InvalidSampleRate.message_zh().is_empty());

    bad = valid;
    bad.ratio = 0.5;
    assert_eq!(bad.validate(), Err(ExpanderError::InvalidRatio));

    bad = valid;
    bad.knee_width_db = 48.0;
    assert_eq!(bad.validate(), Err(ExpanderError::InvalidKneeWidthDb));

    bad = valid;
    bad.floor_db = 3.0;
    assert_eq!(bad.validate(), Err(ExpanderError::InvalidFloorDb));

    bad = valid;
    bad.sidechain_hpf_hz = 2_000.0;
    bad.sidechain_lpf_hz = 1_000.0;
    assert_eq!(
        bad.validate(),
        Err(ExpanderError::InvalidSidechainCutoffOrder)
    );

    bad = valid;
    bad.lookahead_samples = 8_192;
    assert_eq!(bad.validate(), Err(ExpanderError::InvalidLookaheadSamples));

    assert_eq!(DetectionMode::Peak.label_zh(), "峰值检测");
    assert_eq!(DetectionMode::Rms.label_zh(), "均方根检测");
    assert_eq!(DetectionMode::Hybrid.label_zh(), "混合检测");
    assert_eq!(KneeCurveMode::Hard.label_zh(), "硬拐点");
    assert_eq!(KneeCurveMode::QuadraticSoft.label_zh(), "二次软拐点");
    assert_eq!(KneeCurveMode::CubicSoft.label_zh(), "三次平滑软拐点");
}

#[test]
fn hard_knee_transfer_and_floor_clamp() {
    let cfg = DownwardExpanderConfig {
        threshold_db: -30.0,
        ratio: 3.0,
        knee_width_db: 0.0,
        knee_mode: KneeCurveMode::Hard,
        floor_db: -24.0,
        ..DownwardExpanderConfig::default()
    };

    let above = evaluate_transfer(-20.0, &cfg);
    assert!(approx_eq(above.gain_reduction_db, 0.0, 1.0e-12));
    assert!(!above.floor_engaged);
    assert!(!above.knee_active);

    let mid = evaluate_transfer(-35.0, &cfg);
    assert!(approx_eq(mid.gain_reduction_db, -10.0, 1.0e-12));
    assert!(approx_eq(mid.output_db, -45.0, 1.0e-12));
    assert!(!mid.floor_engaged);

    let floored = evaluate_transfer(-70.0, &cfg);
    assert!(approx_eq(floored.gain_reduction_db, -24.0, 1.0e-12));
    assert!(floored.floor_engaged);
    assert!(approx_eq(floored.output_db, -94.0, 1.0e-12));
}

#[test]
fn quadratic_soft_knee_c1_continuity_and_monotonicity() {
    let cfg = DownwardExpanderConfig {
        threshold_db: -36.0,
        ratio: 4.0,
        knee_width_db: 12.0,
        knee_mode: KneeCurveMode::QuadraticSoft,
        floor_db: -48.0,
        ..DownwardExpanderConfig::default()
    };

    let upper = cfg.threshold_db + 0.5 * cfg.knee_width_db;
    let lower = cfg.threshold_db - 0.5 * cfg.knee_width_db;
    assert!(approx_eq(
        evaluate_transfer(upper, &cfg).gain_reduction_db,
        0.0,
        1.0e-12
    ));
    assert!(approx_eq(
        evaluate_transfer(lower, &cfg).gain_reduction_db,
        (cfg.ratio - 1.0) * (lower - cfg.threshold_db),
        1.0e-12
    ));

    let mid = evaluate_transfer(cfg.threshold_db, &cfg);
    assert!(mid.knee_active);
    assert!(mid.gain_reduction_db < 0.0);

    let slope_at_upper = effective_slope_at_db(upper + 0.01, &cfg);
    let slope_inside_upper = effective_slope_at_db(upper - 0.05, &cfg);
    assert!(approx_eq(slope_at_upper, 1.0, 0.01));
    assert!(slope_inside_upper > 1.0 && slope_inside_upper < 1.1);

    let slope_below_lower = effective_slope_at_db(lower - 0.1, &cfg);
    assert!(approx_eq(slope_below_lower, cfg.ratio, 0.05));

    let mut prev_gr = -100.0;
    let mut level = -70.0;
    while level <= 0.0 {
        let eval = evaluate_transfer(level, &cfg);
        assert!(eval.gain_reduction_db >= prev_gr - 1.0e-9);
        assert!(eval.gain_reduction_db >= cfg.floor_db - 1.0e-12);
        assert!(eval.gain_reduction_db <= 0.0);
        prev_gr = eval.gain_reduction_db;
        level += 0.5;
    }
}

#[test]
fn cubic_soft_knee_monotonic_and_smooth_entry() {
    let cfg = DownwardExpanderConfig {
        threshold_db: -32.0,
        ratio: 3.0,
        knee_width_db: 10.0,
        knee_mode: KneeCurveMode::CubicSoft,
        floor_db: -30.0,
        ..DownwardExpanderConfig::default()
    };

    let upper = cfg.threshold_db + 0.5 * cfg.knee_width_db;
    assert!(approx_eq(
        evaluate_transfer(upper, &cfg).gain_reduction_db,
        0.0,
        1.0e-12
    ));
    let just_in = evaluate_transfer(upper - 0.5, &cfg);
    assert!(just_in.knee_active);
    assert!(just_in.gain_reduction_db <= 0.0 && just_in.gain_reduction_db > -0.1);

    let mut prev_gr = -100.0;
    let mut level = -60.0;
    while level <= -10.0 {
        let gr = evaluate_transfer(level, &cfg).gain_reduction_db;
        assert!(gr >= prev_gr - 1.0e-9);
        prev_gr = gr;
        level += 0.5;
    }
}

#[test]
fn sidechain_envelope_smoothing_hold_and_attenuation() {
    let cfg = DownwardExpanderConfig {
        sample_rate_hz: 48_000.0,
        threshold_db: -20.0,
        ratio: 4.0,
        knee_width_db: 4.0,
        knee_mode: KneeCurveMode::QuadraticSoft,
        floor_db: -24.0,
        attack_ms: 1.0,
        release_ms: 20.0,
        hold_ms: 5.0,
        rms_window_ms: 2.0,
        detection_mode: DetectionMode::Peak,
        sidechain_hpf_hz: 0.0,
        sidechain_lpf_hz: 0.0,
        stereo_link: 1.0,
        makeup_gain_db: 0.0,
        mix: 1.0,
        lookahead_samples: 0,
        bypass: false,
    };

    let dsp_res = DownwardExpanderDsp::new(cfg);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let mut idx = 0;
    while idx < 480 {
        let _ = dsp.process_sample_mono(0.5, Some(0.5));
        idx += 1;
    }
    assert!(dsp.telemetry().smoothed_gr_db > -0.5);

    let mut hold_seen = false;
    let mut step = 0;
    while step < 3_000 {
        let _ = dsp.process_sample_mono(0.01, Some(0.01));
        if dsp.telemetry().hold_active {
            hold_seen = true;
        }
        step += 1;
    }
    assert!(hold_seen);

    let mut tail = 0;
    while tail < 8_000 {
        let _ = dsp.process_sample_mono(0.01, Some(0.01));
        tail += 1;
    }
    let tele = dsp.telemetry();
    assert!(tele.smoothed_gr_db <= -18.0);
    assert!(tele.smoothed_gr_db >= cfg.floor_db - 1.0e-9);
    assert!(tele.max_gr_db <= tele.smoothed_gr_db + 1.0e-9);
}

#[test]
fn sidechain_hpf_filters_low_frequency_trigger() {
    let cfg = DownwardExpanderConfig {
        sample_rate_hz: 48_000.0,
        threshold_db: -18.0,
        ratio: 4.0,
        knee_width_db: 0.0,
        knee_mode: KneeCurveMode::Hard,
        floor_db: -30.0,
        attack_ms: 0.5,
        release_ms: 15.0,
        hold_ms: 0.0,
        rms_window_ms: 5.0,
        detection_mode: DetectionMode::Peak,
        sidechain_hpf_hz: 500.0,
        sidechain_lpf_hz: 0.0,
        stereo_link: 1.0,
        makeup_gain_db: 0.0,
        mix: 1.0,
        lookahead_samples: 0,
        bypass: false,
    };

    let Ok(mut dsp) = DownwardExpanderDsp::new(cfg) else {
        panic_free_fail();
        return;
    };

    let freq_hz = 30.0;
    let mut i = 0;
    while i < 8_000 {
        let phase = core::f64::consts::TAU * freq_hz * (i as f64) / 48_000.0;
        let low = approx_sin(phase) as f32 * 0.5;
        let _ = dsp.process_sample_mono(0.5, Some(low));
        i += 1;
    }
    let low_gr = dsp.telemetry().smoothed_gr_db;
    assert!(low_gr < -10.0);

    dsp.reset();
    let high_freq = 2_000.0;
    let mut j = 0;
    while j < 8_000 {
        let phase = core::f64::consts::TAU * high_freq * (j as f64) / 48_000.0;
        let high = approx_sin(phase) as f32 * 0.5;
        let _ = dsp.process_sample_mono(0.5, Some(high));
        j += 1;
    }
    let high_gr = dsp.telemetry().smoothed_gr_db;
    assert!(high_gr > low_gr + 8.0);
}

fn approx_sin(rad: f64) -> f64 {
    let wrapped = rad - ((rad / core::f64::consts::TAU) as i64 as f64) * core::f64::consts::TAU;
    let x = if wrapped > core::f64::consts::PI {
        wrapped - core::f64::consts::TAU
    } else if wrapped < -core::f64::consts::PI {
        wrapped + core::f64::consts::TAU
    } else {
        wrapped
    };
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 + x2 * x2 / 120.0 - x2 * x2 * x2 / 5_040.0)
}

fn panic_free_fail() {
    assert!(false);
}

#[test]
fn stereo_block_lookahead_bypass_and_nan_safety() {
    let cfg = DownwardExpanderConfig {
        lookahead_samples: 8,
        mix: 1.0,
        bypass: true,
        ..DownwardExpanderConfig::default()
    };
    let Ok(mut dsp) = DownwardExpanderDsp::new(cfg) else {
        panic_free_fail();
        return;
    };
    assert_eq!(dsp.latency_samples(), 8);

    let mut left = [0.0f32; 16];
    let mut right = [0.0f32; 16];
    left[0] = 0.75;
    right[0] = -0.5;
    let mut short = [0.0f32; 4];
    assert_eq!(
        dsp.process_block_stereo(&mut left, &mut short, None, None),
        Err(ExpanderError::InvalidBlockLength)
    );
    assert!(
        dsp.process_block_stereo(&mut left, &mut right, None, None)
            .is_ok()
    );
    assert!((left[8] - 0.75).abs() < 1.0e-6);
    assert!((right[8] + 0.5).abs() < 1.0e-6);

    let mut nan_cfg = cfg;
    nan_cfg.bypass = false;
    assert!(dsp.update_config(nan_cfg).is_ok());
    let (out_l, out_r) =
        dsp.process_sample_stereo(f32::NAN, f32::INFINITY, Some(f32::NEG_INFINITY), None);
    assert!(out_l.is_finite());
    assert!(out_r.is_finite());
}
