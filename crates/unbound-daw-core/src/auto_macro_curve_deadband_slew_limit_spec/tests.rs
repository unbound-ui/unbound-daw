use super::{
    DeadbandHysteresisConfig, DeadbandHysteresisFilter, LutPoint, MacroAutomationConfig,
    MacroAutomationEngine, MacroSpecError, MacroTargetBinding, MotionDirection, ResponseCurve,
    SlewLimitOutcome, SlewRateConfig, SlewRateLimiter, TargetSafeBounds, TimingConfig,
};

fn assert_approx(actual: f64, target_val: f64, tol: f64) {
    assert!(
        (actual - target_val).abs() <= tol,
        "actual={} target_val={} tol={}",
        actual,
        target_val,
        tol
    );
}

#[test]
fn test_response_curves_and_quantization() {
    let lin = ResponseCurve::Linear;
    let Ok(lin_mid) = lin.evaluate(0.5) else {
        assert!(false);
        return;
    };
    assert_approx(lin_mid, 0.5, 1e-12);

    let exp_curve = ResponseCurve::Exponential { exponent: 2.0 };
    let Ok(exp_mid) = exp_curve.evaluate(0.5) else {
        assert!(false);
        return;
    };
    assert_approx(exp_mid, 0.25, 1e-12);

    let log_curve = ResponseCurve::Logarithmic { steepness: 9.0 };
    let Ok(log_zero) = log_curve.evaluate(0.0) else {
        assert!(false);
        return;
    };
    let Ok(log_mid) = log_curve.evaluate(0.5) else {
        assert!(false);
        return;
    };
    let Ok(log_one) = log_curve.evaluate(1.0) else {
        assert!(false);
        return;
    };
    assert_approx(log_zero, 0.0, 1e-12);
    assert!(log_mid > 0.5 && log_mid < 1.0);
    assert_approx(log_one, 1.0, 1e-12);

    let s_curve = ResponseCurve::SCurve { tension: 3.0 };
    let Ok(s_q1) = s_curve.evaluate(0.25) else {
        assert!(false);
        return;
    };
    let Ok(s_mid) = s_curve.evaluate(0.5) else {
        assert!(false);
        return;
    };
    let Ok(s_q3) = s_curve.evaluate(0.75) else {
        assert!(false);
        return;
    };
    assert_approx(s_mid, 0.5, 1e-12);
    assert!(s_q1 < 0.25);
    assert!(s_q3 > 0.75);
    assert_approx(s_q1 + s_q3, 1.0, 1e-12);

    let lut = ResponseCurve::PiecewiseLinearLut {
        points: vec![
            LutPoint {
                input: 0.0,
                output: 0.0,
            },
            LutPoint {
                input: 0.25,
                output: 0.6,
            },
            LutPoint {
                input: 1.0,
                output: 1.0,
            },
        ],
    };
    let Ok(lut_a) = lut.evaluate(0.125) else {
        assert!(false);
        return;
    };
    let Ok(lut_b) = lut.evaluate(0.625) else {
        assert!(false);
        return;
    };
    assert_approx(lut_a, 0.3, 1e-12);
    assert_approx(lut_b, 0.8, 1e-12);

    let binding = MacroTargetBinding {
        target_id: "filter_cutoff".to_string(),
        min_value: 20.0,
        max_value: 20020.0,
        inverted: true,
        curve: ResponseCurve::Linear,
        quantization_steps: Some(5),
        safe_bounds: None,
        initial_value: None,
        slew_override: None,
    };
    let Ok(mapped) = binding.map_normalized(0.23) else {
        assert!(false);
        return;
    };
    assert_approx(mapped, 15020.0, 1e-9);
}

#[test]
fn test_deadband_and_schmitt_hysteresis_jitter_suppression() {
    let cfg = DeadbandHysteresisConfig {
        deadband_threshold: 0.02,
        hysteresis_band: 0.03,
        edge_snap_epsilon: 0.005,
    };
    let Ok(mut filter) = DeadbandHysteresisFilter::new(cfg) else {
        assert!(false);
        return;
    };
    assert!(filter.stable_value().is_none());
    assert_eq!(filter.direction(), MotionDirection::Idle);

    let Ok(r0) = filter.process(0.50) else {
        assert!(false);
        return;
    };
    assert!(!r0.suppressed);
    assert_approx(r0.output, 0.50, 1e-12);

    let Ok(r1) = filter.process(0.512) else {
        assert!(false);
        return;
    };
    assert!(r1.suppressed);
    assert_approx(r1.output, 0.50, 1e-12);

    let Ok(r2) = filter.process(0.53) else {
        assert!(false);
        return;
    };
    assert!(!r2.suppressed);
    assert_approx(r2.output, 0.53, 1e-12);
    assert_eq!(r2.direction, MotionDirection::Rising);

    let Ok(r3) = filter.process(0.495) else {
        assert!(false);
        return;
    };
    assert!(r3.suppressed);
    assert_approx(r3.output, 0.53, 1e-12);

    let Ok(r4) = filter.process(0.47) else {
        assert!(false);
        return;
    };
    assert!(!r4.suppressed);
    assert_approx(r4.output, 0.47, 1e-12);
    assert_eq!(r4.direction, MotionDirection::Falling);
    assert_eq!(filter.suppressed_points(), 2);

    let Ok(r5) = filter.process(0.003) else {
        assert!(false);
        return;
    };
    assert!(!r5.suppressed);
    assert_approx(r5.output, 0.0, 1e-12);

    filter.reset();
    assert!(filter.stable_value().is_none());
    assert_eq!(filter.suppressed_points(), 0);
}

#[test]
fn test_slew_rate_limiter_independent_rise_and_fall() {
    let Ok(slew_cfg) = SlewRateConfig::new(10.0, 4.0) else {
        assert!(false);
        return;
    };
    let timing = TimingConfig::FrameIntervalSeconds(0.1);
    let Ok(mut limiter) = SlewRateLimiter::with_initial_value(slew_cfg, timing, 0.0) else {
        assert!(false);
        return;
    };
    assert_approx(limiter.dt_seconds(), 0.1, 1e-12);

    let Ok(s1) = limiter.step(5.0) else {
        assert!(false);
        return;
    };
    assert_eq!(s1.outcome, SlewLimitOutcome::RiseLimited);
    assert_approx(s1.value, 1.0, 1e-12);

    let Ok(s2) = limiter.step(1.5) else {
        assert!(false);
        return;
    };
    assert_eq!(s2.outcome, SlewLimitOutcome::PassedThrough);
    assert_approx(s2.value, 1.5, 1e-12);

    let Ok(s3) = limiter.step(0.0) else {
        assert!(false);
        return;
    };
    assert_eq!(s3.outcome, SlewLimitOutcome::FallLimited);
    assert_approx(s3.value, 1.1, 1e-12);

    assert_eq!(limiter.rise_limit_triggers(), 1);
    assert_eq!(limiter.fall_limit_triggers(), 1);
    assert_eq!(limiter.total_limit_triggers(), 2);

    let block_timing = TimingConfig::BlockTiming {
        sample_rate_hz: 48_000.0,
        frames_per_block: 480,
    };
    let Ok(mut uninit_limiter) = SlewRateLimiter::new(slew_cfg, block_timing) else {
        assert!(false);
        return;
    };
    assert!(uninit_limiter.current_value().is_none());
    assert_approx(uninit_limiter.dt_seconds(), 0.01, 1e-12);
    let Ok(first) = uninit_limiter.step(2.5) else {
        assert!(false);
        return;
    };
    assert_eq!(first.outcome, SlewLimitOutcome::PassedThrough);
    assert_approx(first.value, 2.5, 1e-12);
}

#[test]
fn test_engine_multi_target_snapshot_and_zh_cn_report() {
    let Ok(safe_gain) = TargetSafeBounds::new(-60.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(default_slew) = SlewRateConfig::new(50.0, 20.0) else {
        assert!(false);
        return;
    };
    let Ok(fast_slew) = SlewRateConfig::new(200.0, 100.0) else {
        assert!(false);
        return;
    };
    let cfg = MacroAutomationConfig {
        deadband: DeadbandHysteresisConfig {
            deadband_threshold: 0.02,
            hysteresis_band: 0.02,
            edge_snap_epsilon: 0.005,
        },
        default_slew,
        timing: TimingConfig::SampleRateHz(10.0),
        targets: vec![
            MacroTargetBinding {
                target_id: "track_gain_db".to_string(),
                min_value: -60.0,
                max_value: 6.0,
                inverted: false,
                curve: ResponseCurve::Linear,
                quantization_steps: None,
                safe_bounds: Some(safe_gain),
                initial_value: Some(-60.0),
                slew_override: None,
            },
            MacroTargetBinding {
                target_id: "reverb_mix".to_string(),
                min_value: 0.0,
                max_value: 100.0,
                inverted: true,
                curve: ResponseCurve::SCurve { tension: 2.0 },
                quantization_steps: Some(11),
                safe_bounds: None,
                initial_value: Some(100.0),
                slew_override: Some(fast_slew),
            },
        ],
    };

    let Ok(mut engine_a) = MacroAutomationEngine::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    let Ok(mut engine_b) = MacroAutomationEngine::new(cfg) else {
        assert!(false);
        return;
    };

    let sequence = [0.0, 0.01, 0.5, 0.505, 1.0, 0.2];
    let Ok(frames_a) = engine_a.process_sequence(&sequence) else {
        assert!(false);
        return;
    };
    let Ok(frames_b) = engine_b.process_sequence(&sequence) else {
        assert!(false);
        return;
    };
    assert_eq!(frames_a.len(), sequence.len());
    assert_eq!(frames_a, frames_b);
    assert!(frames_a[1].deadband_suppressed);
    assert!(frames_a[3].deadband_suppressed);

    let Some(gain_at_one) = frames_a[4].target_reports.get("track_gain_db") else {
        assert!(false);
        return;
    };
    assert!(gain_at_one.rejected_out_of_range);

    let snap_a = engine_a.snapshot();
    let snap_b = engine_b.snapshot();
    assert_eq!(snap_a, snap_b);
    assert!(snap_a.verify_fingerprint());
    assert_eq!(snap_a.processed_frames, 6);
    assert_eq!(snap_a.deadband_suppressed_points, 2);
    assert_eq!(snap_a.out_of_range_rejections, 1);
    assert!(snap_a.slew_rise_triggers > 0);
    assert!(snap_a.slew_fall_triggers > 0);

    let Ok(gain_out) = engine_a.target_output("track_gain_db") else {
        assert!(false);
        return;
    };
    assert!(gain_out <= 0.0);

    let report = engine_a.diagnostic_report();
    let rendered = report.render_zh_cn();
    assert!(rendered.contains("宏参数自动化诊断报告"));
    assert!(rendered.contains("压摆率限幅触发总次数："));
    assert!(rendered.contains("死区与迟滞抑制点数：2"));
    assert!(rendered.contains("越界目标参数拒绝总次数：1"));
    assert!(rendered.contains("track_gain_db=1次"));
    assert!(rendered.contains("确定性快照指纹（FNV-1a 64 位）：0x"));

    let mut tampered = snap_a;
    tampered.processed_frames += 1;
    assert!(!tampered.verify_fingerprint());
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let cases: Vec<MacroSpecError> = vec![
        MacroSpecError::InvalidMacroInput(1.5),
        MacroSpecError::EmptyTargetId,
        MacroSpecError::DuplicateTargetId("dup".to_string()),
        MacroSpecError::InvalidTargetRange {
            target_id: "t1".to_string(),
            min_value: 10.0,
            max_value: 5.0,
        },
        MacroSpecError::InvalidSafeBounds {
            target_id: "t2".to_string(),
            safe_min: 1.0,
            safe_max: 0.0,
        },
        MacroSpecError::InvalidCurveParameter("参数小于等于零".to_string()),
        MacroSpecError::InvalidLut("点数不足".to_string()),
        MacroSpecError::InvalidQuantizationSteps(1),
        MacroSpecError::InvalidDeadbandConfig("阈值越界".to_string()),
        MacroSpecError::InvalidSlewRateConfig("速率无效".to_string()),
        MacroSpecError::InvalidTimingConfig("采样率无效".to_string()),
        MacroSpecError::EmptyTargetBindings,
        MacroSpecError::TargetNotFound("missing".to_string()),
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    assert!(
        ResponseCurve::Exponential { exponent: 0.0 }
            .validate()
            .is_err()
    );
    assert!(
        ResponseCurve::Logarithmic { steepness: -1.0 }
            .validate()
            .is_err()
    );
    assert!(
        ResponseCurve::SCurve { tension: f64::NAN }
            .validate()
            .is_err()
    );
    assert!(
        ResponseCurve::PiecewiseLinearLut {
            points: vec![LutPoint {
                input: 0.0,
                output: 0.0,
            }]
        }
        .validate()
        .is_err()
    );
    assert!(TargetSafeBounds::new(5.0, 2.0).is_err());
    assert!(SlewRateConfig::new(0.0, 1.0).is_err());
    assert!(TimingConfig::SampleRateHz(0.0).validate().is_err());
    assert!(
        TimingConfig::BlockTiming {
            sample_rate_hz: 48_000.0,
            frames_per_block: 0,
        }
        .validate()
        .is_err()
    );

    let cfg = MacroAutomationConfig {
        deadband: DeadbandHysteresisConfig {
            deadband_threshold: 0.01,
            hysteresis_band: 0.01,
            edge_snap_epsilon: 0.0,
        },
        default_slew: SlewRateConfig {
            max_rise_per_sec: 10.0,
            max_fall_per_sec: 10.0,
        },
        timing: TimingConfig::FrameIntervalSeconds(0.05),
        targets: vec![],
    };
    assert!(MacroAutomationEngine::new(cfg).is_err());
}
