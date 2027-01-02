use super::*;

#[test]
fn test_cc_address_and_resolution_validation() -> Result<(), CcSlewError> {
    let addr = CcAddress::new(0, 74)?;
    assert_eq!(addr.channel(), 0);
    assert_eq!(addr.cc(), 74);

    assert_eq!(
        CcAddress::new(16, 1),
        Err(CcSlewError::InvalidMidiChannel { channel: 16 })
    );
    assert_eq!(
        CcAddress::new(0, 128),
        Err(CcSlewError::InvalidCcNumber { cc: 128 })
    );

    let norm7 = CcResolution::normalize_u8(127)?;
    assert!((norm7 - 1.0).abs() < 1.0e-12);
    assert_eq!(CcResolution::quantize_7bit(0.5)?, 64);

    let norm14 = CcResolution::normalize_u16(16_383)?;
    assert!((norm14 - 1.0).abs() < 1.0e-12);
    assert_eq!(CcResolution::quantize_14bit(0.0)?, 0);

    assert_eq!(
        CcResolution::normalize_u8(200),
        Err(CcSlewError::InvalidCcValue { value: 200 })
    );
    assert_eq!(
        CcResolution::normalize_u16(20_000),
        Err(CcSlewError::InvalidCc14Value { value: 20_000 })
    );
    Ok(())
}

#[test]
fn test_config_presets_and_error_messages_zh() -> Result<(), CcSlewError> {
    let rt = CcSlewConfig::default_realtime(48_000.0)?;
    let tight = CcSlewConfig::percussive_tight(48_000.0)?;
    let pad = CcSlewConfig::pad_ultra_smooth(48_000.0)?;

    assert!(tight.max_rise_per_sec > rt.max_rise_per_sec);
    assert!(pad.max_rise_per_sec < rt.max_rise_per_sec);

    let err = CcSlewConfig::default_realtime(1000.0);
    assert!(matches!(err, Err(CcSlewError::InvalidSampleRate)));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("采样率无效"));
    }

    let bad_norm = validate_normalized(1.5);
    assert!(bad_norm.is_err());
    if let Err(e) = bad_norm {
        assert!(e.to_string().contains("归一化控制器值无效"));
    }
    Ok(())
}

#[test]
fn test_curve_endpoints_and_monotonicity() {
    let curves = [
        SmoothingCurve::Linear,
        SmoothingCurve::ExponentialOnePole,
        SmoothingCurve::CosineHalf,
        SmoothingCurve::SmoothStepCubic,
        SmoothingCurve::CriticallyDamped,
    ];
    for curve in curves {
        assert!(evaluate_curve(curve, 0.0).abs() < 1.0e-9);
        assert!((evaluate_curve(curve, 1.0) - 1.0).abs() < 1.0e-9);
        let mut prev = 0.0;
        for step in 1..=20 {
            let t = step as f64 / 20.0;
            let val = evaluate_curve(curve, t);
            assert!(val >= prev - 1.0e-12);
            prev = val;
        }
    }
}

#[test]
fn test_slew_rate_limiter_clamps_large_step() -> Result<(), CcSlewError> {
    let addr = CcAddress::new(0, 7)?;
    let cfg = CcSlewConfig::default_realtime(48_000.0)?;
    let max_up = cfg.max_rise_per_sample();
    let mut lane = CcLaneState::new(addr, 0.0, cfg)?;

    let audit = lane.set_target(0, 1.0, Some(SmoothingCurve::Linear))?;
    assert!(audit.is_some());
    if let Some(entry) = audit {
        assert_eq!(entry.risk_level, ZipperRiskLevel::Critical);
        assert!(entry.planned_ramp_samples >= 400);
        assert!(entry.summary_zh.contains("步阶跳变"));
    }

    let block = lane.process_block(0, 5000)?;
    assert_eq!(block.len(), 5000);
    for pair in block.windows(2) {
        let delta = pair[1] - pair[0];
        assert!(delta >= -1.0e-12);
        assert!(delta <= max_up + 1.0e-12);
    }
    assert!(lane.is_settled());
    assert!((lane.current_value() - 1.0).abs() < 1.0e-9);
    let report = lane.report();
    assert_eq!(report.zipper_violations, 0);
    assert!(report.converged);
    Ok(())
}

#[test]
fn test_one_pole_exponential_smoothing_converges() -> Result<(), CcSlewError> {
    let addr = CcAddress::new(1, 11)?;
    let cfg = CcSlewConfig {
        default_curve: SmoothingCurve::ExponentialOnePole,
        one_pole_tau_ms: 4.0,
        max_rise_per_sec: 500.0,
        max_fall_per_sec: 500.0,
        zipper_delta_budget: 0.01,
        ..CcSlewConfig::default_realtime(48_000.0)?
    };
    let mut lane = CcLaneState::new(addr, 0.0, cfg)?;
    let _ = lane.set_target(0, 0.8, None)?;

    let block = lane.process_block(0, 3000)?;
    assert_eq!(block.len(), 3000);
    assert!(block[0] > 0.0 && block[0] < 0.05);
    assert!((block[2999] - 0.8).abs() < 0.001);
    Ok(())
}

#[test]
fn test_bank_sample_accurate_events_and_audit_bound() -> Result<(), CcSlewError> {
    let mut bank = CcSlewBank::new(2)?;
    let addr = CcAddress::new(0, 1)?;
    let cfg = CcSlewConfig::default_realtime(48_000.0)?;
    bank.register_lane(addr, 0.0, cfg)?;

    let e1 = CcEvent::from_cc7(16, addr, 100)?;
    let e2 = CcEvent::from_cc7(64, addr, 10)?;
    let e3 = CcEvent::from_cc7(128, addr, 127)?;
    let out = bank.render_block_with_events(addr, 0, 256, &[e1, e2, e3])?;
    assert_eq!(out.len(), 256);
    assert_eq!(out[0], 0.0);
    assert_eq!(out[15], 0.0);
    assert!(out[30] > 0.0);
    assert_eq!(bank.audit_log().len(), 2);
    assert!(bank.active_lanes().contains(&addr));

    let digest = bank.format_policy_digest();
    assert!(digest.contains("MIDI CC 压摆率限制器"));
    let report = bank.global_report();
    assert_eq!(report.processed_samples, 256);
    assert_eq!(report.step_events_detected, 3);
    Ok(())
}

#[test]
fn test_non_monotonic_timestamp_and_unregistered_channel_rejected() -> Result<(), CcSlewError> {
    let mut bank = CcSlewBank::new(8)?;
    let addr = CcAddress::new(2, 74)?;
    let ev = CcEvent::from_cc7(10, addr, 64)?;
    assert_eq!(
        bank.submit_event(&ev),
        Err(CcSlewError::ChannelNotRegistered { channel: 2, cc: 74 })
    );

    bank.register_lane(addr, 0.5, CcSlewConfig::default_realtime(48_000.0)?)?;
    let first = CcEvent::from_cc7(100, addr, 90)?;
    let second = CcEvent::from_cc7(50, addr, 40)?;
    bank.submit_event(&first)?;
    assert_eq!(
        bank.submit_event(&second),
        Err(CcSlewError::NonMonotonicTimestamp {
            previous: 100,
            current: 50
        })
    );
    Ok(())
}

#[test]
fn test_deadband_suppresses_tiny_jitter() -> Result<(), CcSlewError> {
    let addr = CcAddress::new(0, 10)?;
    let cfg = CcSlewConfig::default_realtime(48_000.0)?;
    let mut lane = CcLaneState::new(addr, 0.5, cfg)?;
    let audit = lane.set_target(0, 0.5002, None)?;
    assert!(audit.is_none());
    assert_eq!(lane.target_value(), 0.5);
    assert!(lane.is_settled());
    Ok(())
}

#[test]
fn test_evaluate_zipper_guard_detects_step_jump() -> Result<(), CcSlewError> {
    let empty: [f64; 0] = [];
    assert_eq!(
        evaluate_zipper_guard(&empty, 0.01),
        Err(CcSlewError::EmptyInput)
    );

    let smooth = [0.0, 0.001, 0.002, 0.003, 0.004];
    let ok_report = evaluate_zipper_guard(&smooth, 0.002)?;
    assert_eq!(ok_report.zipper_violations, 0);
    assert_eq!(ok_report.max_risk, ZipperRiskLevel::Safe);

    let stepped = [0.0, 0.001, 0.5, 0.501];
    let bad_report = evaluate_zipper_guard(&stepped, 0.002)?;
    assert_eq!(bad_report.zipper_violations, 1);
    assert_eq!(bad_report.max_risk, ZipperRiskLevel::Critical);
    assert!(bad_report.verdict_zh.contains("超预算跳变"));
    Ok(())
}

#[test]
fn test_reset_and_snap_and_unregister() -> Result<(), CcSlewError> {
    let mut bank = CcSlewBank::new(16)?;
    let addr = CcAddress::new(3, 7)?;
    let cfg = CcSlewConfig::default_realtime(44_100.0)?;
    bank.register_lane(addr, 0.2, cfg)?;
    let ev = CcEvent::from_cc14(0, addr, 15_000)?;
    bank.submit_event(&ev)?;
    let _ = bank.render_lane_block(addr, 0, 32)?;
    assert!(bank.active_lanes().contains(&addr));

    let mut lane = CcLaneState::new(addr, 0.2, CcSlewConfig::default_realtime(44_100.0)?)?;
    lane.set_target(0, 0.9, None)?;
    lane.snap_to_target();
    assert!(lane.is_settled());
    assert!((lane.current_value() - 0.9).abs() < 1.0e-12);
    lane.reset(0.0)?;
    assert_eq!(lane.current_value(), 0.0);
    assert_eq!(lane.report().processed_samples, 0);

    assert!(bank.unregister_lane(addr));
    assert!(!bank.unregister_lane(addr));
    assert_eq!(bank.lane_count(), 0);
    Ok(())
}
