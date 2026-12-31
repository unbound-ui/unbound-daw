use super::*;

fn default_test_config(mode: SmootherMode) -> SmootherConfig {
    SmootherConfig {
        mode,
        smoothing_time_ms: 20.0,
        jitter_deadband: 1.0e-4,
        max_slew_per_sec: 120.0,
        jump_ramp_threshold: 0.05,
        min_value: 0.0,
        max_value: 1.0,
    }
}

#[test]
fn rejects_invalid_sample_rates_and_configs() {
    let cfg = SmootherConfig::default();
    assert_eq!(
        AutomationCurveSmoothBank::new(0.0, 1, cfg).err(),
        Some(AutomationCurveError::InvalidSampleRate)
    );
    assert_eq!(
        AutomationCurveSmoothBank::new(f64::NAN, 1, cfg).err(),
        Some(AutomationCurveError::InvalidSampleRate)
    );
    assert_eq!(
        AutomationCurveSmoothBank::new(1_000_000.0, 1, cfg).err(),
        Some(AutomationCurveError::InvalidSampleRate)
    );
    assert_eq!(
        AutomationCurveSmoothBank::new(48_000.0, 0, cfg).err(),
        Some(AutomationCurveError::InvalidLaneCount)
    );
    assert_eq!(
        AutomationCurveSmoothBank::new(48_000.0, MAX_SMOOTHER_LANES + 1, cfg).err(),
        Some(AutomationCurveError::InvalidLaneCount)
    );

    let mut bad_cfg = cfg;
    bad_cfg.min_value = 1.0;
    bad_cfg.max_value = 0.5;
    assert_eq!(
        ParamSmootherLane::new(48_000.0, bad_cfg).err(),
        Some(AutomationCurveError::InvalidRange)
    );
    assert_eq!(
        AutomationCurveError::InvalidSampleRate.to_string(),
        "采样率无效，必须在 8000 至 768000 赫兹范围内且为有限数值"
    );
}

#[test]
fn interpolation_modes_match_analytic_curves() {
    assert_eq!(
        interpolate_curve(InterpolationKind::Step, 0.2, 0.8, 0.5),
        0.2
    );
    assert_eq!(
        interpolate_curve(InterpolationKind::Step, 0.2, 0.8, 1.0),
        0.8
    );
    assert!((interpolate_curve(InterpolationKind::Linear, 0.0, 1.0, 0.25) - 0.25).abs() < 1.0e-12);
    let log_mid = interpolate_curve(InterpolationKind::Logarithmic, 100.0, 10_000.0, 0.5);
    assert!((log_mid - 1_000.0).abs() < 1.0e-9);
    let log_zero_start = interpolate_curve(InterpolationKind::Logarithmic, 0.0, 1.0, 0.5);
    assert!(log_zero_start > 0.5 && log_zero_start < 1.0);
    let s_mid = interpolate_curve(InterpolationKind::SCurve, 0.0, 1.0, 0.5);
    assert!((s_mid - 0.5).abs() < 1.0e-12);
    let s_quarter = interpolate_curve(InterpolationKind::SCurve, 0.0, 1.0, 0.25);
    assert!(s_quarter < 0.25 && s_quarter > 0.0);
}

#[test]
fn rdp_decimation_compresses_dense_linear_stroke() {
    let mut input = [CurvePoint::new(0, 0.0, InterpolationKind::Linear); 200];
    let mut idx = 0usize;
    while idx < input.len() {
        let base = (idx as f64) / 199.0;
        let ripple = if idx == 100 {
            0.0
        } else {
            0.0005 * ((idx as f64) * 0.7).sin()
        };
        input[idx] = CurvePoint::new((idx as u64) * 16, base + ripple, InterpolationKind::Linear);
        idx += 1;
    }
    let mut output = [CurvePoint::new(0, 0.0, InterpolationKind::Linear); MAX_CURVE_POINTS];
    let Ok(stats) = decimate_curve_rdp(&input, 0.005, &mut output) else {
        assert!(false);
        return;
    };
    assert_eq!(stats.input_count, 200);
    assert!(stats.output_count <= 4);
    assert!(stats.compression_ratio >= 0.95);
    assert!(stats.max_vertical_error <= 0.005);
    assert_eq!(output[0].frame, 0);
    assert_eq!(output[stats.output_count - 1].frame, 199 * 16);
}

#[test]
fn rdp_decimation_preserves_sharp_corner_and_rejects_unsorted() {
    let corner = [
        CurvePoint::new(0, 0.0, InterpolationKind::Linear),
        CurvePoint::new(10, 0.0, InterpolationKind::Linear),
        CurvePoint::new(20, 1.0, InterpolationKind::Linear),
        CurvePoint::new(30, 0.0, InterpolationKind::Linear),
        CurvePoint::new(40, 0.0, InterpolationKind::Linear),
    ];
    let mut output = [CurvePoint::new(0, 0.0, InterpolationKind::Linear); MAX_CURVE_POINTS];
    let Ok(stats) = decimate_curve_rdp(&corner, 0.01, &mut output) else {
        assert!(false);
        return;
    };
    assert_eq!(stats.output_count, 5);
    assert_eq!(stats.max_vertical_error, 0.0);

    let unsorted = [
        CurvePoint::new(10, 0.0, InterpolationKind::Linear),
        CurvePoint::new(10, 1.0, InterpolationKind::Linear),
    ];
    assert_eq!(
        decimate_curve_rdp(&unsorted, 0.01, &mut output).err(),
        Some(AutomationCurveError::UnsortedPoints)
    );
}

#[test]
fn smoothers_prevent_zipper_noise_and_settle() {
    let modes = [
        SmootherMode::FirstOrderExponential,
        SmootherMode::CriticallyDamped,
    ];
    for mode in modes {
        let Ok(mut lane) = ParamSmootherLane::new(48_000.0, default_test_config(mode)) else {
            assert!(false);
            return;
        };
        lane.reset(0.0);
        lane.set_target(1.0);
        assert!(lane.telemetry().jump_ramp_active);

        let mut buf = [0.0_f64; 24_000];
        lane.process_block(&mut buf);

        let mut max_delta = 0.0_f64;
        let mut prev = 0.0_f64;
        let mut idx = 0usize;
        while idx < buf.len() {
            let s = buf[idx];
            assert!(s.is_finite());
            assert!((0.0..=1.0).contains(&s));
            let delta = (s - prev).abs();
            if delta > max_delta {
                max_delta = delta;
            }
            prev = s;
            idx += 1;
        }
        assert!(max_delta <= 0.004);
        assert!((buf[buf.len() - 1] - 1.0).abs() < 1.0e-6);
        assert!(lane.is_settled());
    }
}

#[test]
fn jitter_deadband_suppresses_micro_fluctuations() {
    let mut cfg = default_test_config(SmootherMode::FirstOrderExponential);
    cfg.jitter_deadband = 0.01;
    let Ok(mut lane) = ParamSmootherLane::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    lane.reset(0.5);
    lane.set_target(0.504);
    lane.set_target(0.496);
    lane.set_target(0.502);
    let t = lane.telemetry();
    assert_eq!(t.jitter_suppressed_count, 3);
    assert_eq!(t.target_value, 0.5);

    lane.set_target(0.52);
    assert_eq!(lane.telemetry().target_value, 0.52);
}

#[test]
fn non_finite_and_denormal_inputs_are_flushed_to_zero() {
    let Ok(mut lane) = ParamSmootherLane::new(
        48_000.0,
        default_test_config(SmootherMode::CriticallyDamped),
    ) else {
        assert!(false);
        return;
    };
    lane.reset(0.4);
    lane.set_target(f64::NAN);
    lane.set_target(f64::INFINITY);
    lane.set_target(f64::NEG_INFINITY);
    let mut block = [0.0_f64; 64];
    lane.process_block(&mut block);
    let mut idx = 0usize;
    while idx < block.len() {
        assert!(block[idx].is_finite());
        assert!((0.0..=1.0).contains(&block[idx]));
        idx += 1;
    }
    assert!(lane.telemetry().sanitized_event_count >= 3);

    lane.reset(1.0e-35);
    lane.set_target(1.0e-35);
    lane.process_block(&mut block);
    idx = 0;
    while idx < block.len() {
        assert_eq!(block[idx], 0.0);
        idx += 1;
    }
    assert_eq!(flush_denormal(1.0e-30), 0.0);
    assert_eq!(flush_denormal(-1.0e-30), 0.0);
    assert_eq!(flush_denormal(f64::NAN), 0.0);
}

#[test]
fn bank_curve_processing_and_multi_rate_digest_are_deterministic() {
    let points = [
        CurvePoint::new(0, 0.0, InterpolationKind::SCurve),
        CurvePoint::new(240, 0.75, InterpolationKind::Logarithmic),
        CurvePoint::new(480, 1.0, InterpolationKind::Step),
    ];
    let cfg = default_test_config(SmootherMode::CriticallyDamped);
    let Ok(mut bank) = AutomationCurveSmoothBank::new(48_000.0, 4, cfg) else {
        assert!(false);
        return;
    };
    let mut out = [0.0_f64; 512];
    assert!(bank.process_curve_block(0, &points, 0, &mut out).is_ok());
    assert!(bank.process_curve_block(4, &points, 0, &mut out).is_err());

    let Ok(report_a) = compute_multi_rate_digest(cfg, &points, 25.0) else {
        assert!(false);
        return;
    };
    let Ok(report_b) = compute_multi_rate_digest(cfg, &points, 25.0) else {
        assert!(false);
        return;
    };
    assert_eq!(report_a, report_b);
    assert_ne!(report_a.rate_44100, report_a.rate_48000);
    assert_ne!(report_a.rate_48000, report_a.rate_96000);
    assert_ne!(report_a.rate_96000, report_a.rate_192000);
    assert_ne!(report_a.rate_48000, FNV1A_OFFSET_BASIS);

    assert!(bank.set_sample_rate(96_000.0).is_ok());
    assert_eq!(bank.sample_rate_hz(), 96_000.0);
    assert_eq!(bank.active_lanes(), 4);
}
