use super::*;

#[test]
fn register_and_reject_duplicate_or_invalid_config() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    let cfg = LaneBypassConfig::default();
    reg.register_lane(1, cfg)?;
    assert_eq!(reg.active_lane_count(), 1);

    let dup = reg.register_lane(1, cfg);
    assert_eq!(dup, Err(LaneBypassError::DuplicateLane { lane_id: 1 }));

    let bad_range = LaneBypassConfig {
        min_value: 2.0,
        max_value: 1.0,
        ..cfg
    };
    assert!(matches!(
        reg.register_lane(2, bad_range),
        Err(LaneBypassError::InvalidRange { .. })
    ));

    let bad_ramp = LaneBypassConfig {
        ramp_duration_samples: 0,
        ..cfg
    };
    assert!(matches!(
        reg.register_lane(3, bad_ramp),
        Err(LaneBypassError::InvalidRampDuration { .. })
    ));

    let bad_thresh = LaneBypassConfig {
        jump_threshold: -0.1,
        ..cfg
    };
    assert!(matches!(
        reg.register_lane(4, bad_thresh),
        Err(LaneBypassError::InvalidJumpThreshold { .. })
    ));

    let bad_nan = LaneBypassConfig {
        default_value: f64::NAN,
        ..cfg
    };
    assert!(matches!(
        reg.register_lane(5, bad_nan),
        Err(LaneBypassError::NonFiniteInput { .. })
    ));
    Ok(())
}

#[test]
fn mute_bypass_holds_last_read_curve_value_and_ignores_curve() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    reg.register_lane(10, LaneBypassConfig::default())?;

    let first = reg.evaluate_sample(10, 0.72, 1)?;
    assert_eq!(first.state, LaneReadState::Active);
    assert!((first.output_value - 0.72).abs() < 1e-12);

    let snap = reg.mute_bypass_lane(10, StaticHoldSource::LastReadCurveValue, None)?;
    assert_eq!(snap.state, LaneReadState::MutedBypass);
    assert_eq!(snap.hold_source, Some(StaticHoldSource::LastReadCurveValue));
    assert!((snap.held_value - 0.72).abs() < 1e-12);
    assert_eq!(snap.bypass_count, 1);
    assert!(reg.bypassed_lanes().contains(&10));
    assert_eq!(reg.active_lane_count(), 0);

    let block = reg.evaluate_block(10, &[0.1, 0.95, 0.0, 1.0])?;
    for out in &block {
        assert_eq!(out.state, LaneReadState::MutedBypass);
        assert!((out.output_value - 0.72).abs() < 1e-12);
        assert!(out.delta_from_previous.abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn manual_override_and_default_hold_sources_work() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    let cfg = LaneBypassConfig {
        default_value: 0.5,
        ..LaneBypassConfig::default()
    };
    reg.register_lane(7, cfg)?;

    let missing = reg.mute_bypass_lane(7, StaticHoldSource::ManualOverride, None);
    assert_eq!(
        missing,
        Err(LaneBypassError::MissingManualValue { lane_id: 7 })
    );

    let out_of_range = reg.mute_bypass_lane(7, StaticHoldSource::ManualOverride, Some(1.5));
    assert!(matches!(
        out_of_range,
        Err(LaneBypassError::ValueOutOfRange { .. })
    ));

    let manual = reg.mute_bypass_lane(7, StaticHoldSource::ManualOverride, Some(0.35))?;
    assert!((manual.held_value - 0.35).abs() < 1e-12);

    let updated = reg.update_static_hold(7, 0.8)?;
    assert!((updated.held_value - 0.8).abs() < 1e-12);

    let eval = reg.evaluate_sample(7, 0.1, 4)?;
    assert!((eval.output_value - 0.8).abs() < 1e-12);

    let def_snap = reg.mute_bypass_lane(7, StaticHoldSource::DefaultParamValue, None)?;
    assert!((def_snap.held_value - 0.5).abs() < 1e-12);
    assert_eq!(
        def_snap.hold_source,
        Some(StaticHoldSource::DefaultParamValue)
    );
    Ok(())
}

#[test]
fn re_enable_smooth_ramp_prevents_jump_and_completes() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    let cfg = LaneBypassConfig {
        ramp_duration_samples: 4,
        jump_threshold: 0.01,
        ramp_curve: RampCurveShape::Linear,
        ..LaneBypassConfig::default()
    };
    reg.register_lane(20, cfg)?;
    reg.mute_bypass_lane(20, StaticHoldSource::ManualOverride, Some(0.2))?;

    let snap = reg.re_enable_lane(20, 1.0)?;
    assert_eq!(snap.state, LaneReadState::ReEnablingRamp);
    assert_eq!(snap.takeover_ramp_count, 1);
    assert!(!reg.bypassed_lanes().contains(&20));

    let outputs = reg.evaluate_block(20, &[1.0, 1.0, 1.0, 1.0])?;
    assert_eq!(outputs.len(), 4);
    assert!((outputs[0].output_value - 0.4).abs() < 1e-12);
    assert!((outputs[1].output_value - 0.6).abs() < 1e-12);
    assert!((outputs[2].output_value - 0.8).abs() < 1e-12);
    assert!((outputs[3].output_value - 1.0).abs() < 1e-12);
    assert!(!outputs[0].completed_takeover);
    assert!(outputs[3].completed_takeover);
    assert_eq!(outputs[3].state, LaneReadState::Active);
    Ok(())
}

#[test]
fn re_enable_below_threshold_switches_directly_without_ramp() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    let cfg = LaneBypassConfig {
        jump_threshold: 0.05,
        ..LaneBypassConfig::default()
    };
    reg.register_lane(30, cfg)?;
    reg.mute_bypass_lane(30, StaticHoldSource::ManualOverride, Some(0.5))?;

    let snap = reg.re_enable_lane(30, 0.53)?;
    assert_eq!(snap.state, LaneReadState::Active);
    assert_eq!(snap.takeover_ramp_count, 0);
    assert!((snap.last_output_value - 0.53).abs() < 1e-12);
    Ok(())
}

#[test]
fn re_mute_during_ramp_captures_intermediate_output() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    let cfg = LaneBypassConfig {
        ramp_duration_samples: 4,
        ramp_curve: RampCurveShape::Linear,
        ..LaneBypassConfig::default()
    };
    reg.register_lane(40, cfg)?;
    reg.mute_bypass_lane(40, StaticHoldSource::ManualOverride, Some(0.0))?;
    reg.re_enable_lane(40, 1.0)?;

    let mid = reg.evaluate_sample(40, 1.0, 2)?;
    assert_eq!(mid.state, LaneReadState::ReEnablingRamp);
    assert!((mid.output_value - 0.5).abs() < 1e-12);

    let re_muted = reg.mute_bypass_lane(40, StaticHoldSource::LastReadCurveValue, None)?;
    assert_eq!(re_muted.state, LaneReadState::MutedBypass);
    assert!((re_muted.held_value - 0.5).abs() < 1e-12);
    assert_eq!(re_muted.bypass_count, 2);
    Ok(())
}

#[test]
fn ramp_curves_are_monotonic_and_bounded() {
    let shapes = [
        RampCurveShape::Linear,
        RampCurveShape::SmoothStep,
        RampCurveShape::EqualPower,
    ];
    for shape in shapes {
        let mut prev = 0.0;
        for step in 0..=16 {
            let val = shape_ramp_progress(step, 16, shape);
            assert!(val >= 0.0 && val <= 1.0);
            assert!(val + 1e-12 >= prev);
            prev = val;
        }
        assert!((shape_ramp_progress(0, 16, shape) - 0.0).abs() < 1e-12);
        assert!((shape_ramp_progress(16, 16, shape) - 1.0).abs() < 1e-12);
    }
}

#[test]
fn bulk_mute_re_enable_and_reset_work() -> Result<(), LaneBypassError> {
    let mut reg = AutomationMuteBypassRegistry::new();
    let cfg = LaneBypassConfig {
        ramp_duration_samples: 8,
        default_value: 0.25,
        ..LaneBypassConfig::default()
    };
    reg.register_lane(1, cfg)?;
    reg.register_lane(2, cfg)?;
    reg.evaluate_sample(1, 0.6, 1)?;
    reg.evaluate_sample(2, 0.9, 1)?;

    assert_eq!(reg.mute_all_lanes(StaticHoldSource::LastReadCurveValue)?, 2);
    assert_eq!(reg.bypassed_lanes().len(), 2);

    let mut targets = BTreeMap::new();
    targets.insert(1, 0.1);
    targets.insert(2, 0.9);
    assert_eq!(reg.re_enable_all_lanes(&targets)?, 2);
    assert_eq!(reg.snapshot(1)?.state, LaneReadState::ReEnablingRamp);
    assert_eq!(reg.snapshot(2)?.state, LaneReadState::Active);

    let reset = reg.reset_lane_to_default(1)?;
    assert_eq!(reset.state, LaneReadState::Active);
    assert!((reset.last_output_value - 0.25).abs() < 1e-12);

    let removed = reg.unregister_lane(2)?;
    assert_eq!(removed.lane_id, 2);
    assert_eq!(
        reg.snapshot(2),
        Err(LaneBypassError::LaneNotFound { lane_id: 2 })
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = LaneBypassError::LaneNotFound { lane_id: 99 };
    let msg = err.to_string();
    assert!(msg.contains("自动化轨"));
    assert!(msg.contains("99"));

    let err2 = LaneBypassError::InvalidSampleStep { step: 0 };
    assert!(err2.to_string().contains("采样步进"));
}
