use super::*;

#[test]
fn config_validation_accepts_default_and_rejects_invalid_bounds() {
    let default_cfg = ReturnRampConfig::default();
    assert!(default_cfg.validate().is_ok());

    let bad_sr = ReturnRampConfig {
        sample_rate_hz: 1_000,
        ..default_cfg.clone()
    };
    let err = bad_sr.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_bounds = ReturnRampConfig {
        min_ramp_ms: 500.0,
        max_ramp_ms: 100.0,
        default_ramp_ms: 200.0,
        ..default_cfg.clone()
    };
    assert!(matches!(
        bad_bounds.validate(),
        Err(RampSpecError::InvalidRampBounds { .. })
    ));

    let bad_default = ReturnRampConfig {
        default_ramp_ms: 15_000.0,
        ..default_cfg.clone()
    };
    assert!(matches!(
        bad_default.validate(),
        Err(RampSpecError::RampDurationOutOfRange { .. })
    ));

    let bad_tol = ReturnRampConfig {
        catch_tolerance: 1.5,
        ..default_cfg.clone()
    };
    assert!(matches!(
        bad_tol.validate(),
        Err(RampSpecError::InvalidTolerance { .. })
    ));

    let bad_hist = ReturnRampConfig {
        max_history_events: 0,
        ..default_cfg
    };
    assert!(matches!(
        bad_hist.validate(),
        Err(RampSpecError::InvalidHistoryLimit { .. })
    ));
}

#[test]
fn ramp_curves_preserve_endpoints_and_monotonic_shape() {
    let curves = [
        RampCurve::Linear,
        RampCurve::EqualPower,
        RampCurve::SCurve,
        RampCurve::Exponential,
        RampCurve::Logarithmic,
    ];
    for curve in curves {
        assert!((curve.evaluate(-0.2) - 0.0).abs() < 1e-12);
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-12);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-12);
        assert!((curve.evaluate(1.5) - 1.0).abs() < 1e-12);
        let q1 = curve.evaluate(0.25);
        let mid = curve.evaluate(0.5);
        let q3 = curve.evaluate(0.75);
        assert!(q1 >= 0.0 && q1 <= mid && mid <= q3 && q3 <= 1.0);
    }
    assert!((RampCurve::Instant.evaluate(0.01) - 1.0).abs() < 1e-12);
}

#[test]
fn touch_release_ramps_smoothly_to_underlying_value() {
    let cfg = ReturnRampConfig {
        default_curve: RampCurve::Linear,
        default_ramp_ms: 100.0,
        sample_rate_hz: 48_000,
        catch_policy: CatchPolicy::Immediate,
        ..ReturnRampConfig::default()
    };
    let mut eng = TouchLatchReturnRampEngine::new(cfg).ok();
    assert!(eng.is_some());
    let Some(eng) = eng.as_mut() else {
        return;
    };
    assert!(
        eng.register_lane("vol", AutomationWriteMode::Touch, 0.2)
            .is_ok()
    );
    assert_eq!(
        eng.begin_touch("vol", 0.8, 0).ok(),
        Some(LanePhase::Writing)
    );
    assert_eq!(eng.write_value("vol", 1.0, 480).ok(), Some(1.0));
    assert_eq!(
        eng.release_touch("vol", 0.2, 1_000).ok(),
        Some(LanePhase::Returning)
    );

    let mut target = BTreeMap::new();
    target.insert("vol".to_string(), 0.2);

    let mid = eng.advance_to(3_400, &target).ok();
    assert!(mid.is_some());
    if let Some(m) = mid {
        let val = m.get("vol").copied().unwrap_or(-1.0);
        assert!((val - 0.6).abs() < 1e-6);
    }
    assert_eq!(
        eng.lane_state("vol").map(|s| s.phase),
        Some(LanePhase::Returning)
    );

    let end = eng.advance_to(5_800, &target).ok();
    if let Some(e) = end {
        let val = e.get("vol").copied().unwrap_or(-1.0);
        assert!((val - 0.2).abs() < 1e-6);
    }
    assert_eq!(
        eng.lane_state("vol").map(|s| s.phase),
        Some(LanePhase::Idle)
    );
    assert_eq!(eng.summary().total_completed_ramps, 1);
}

#[test]
fn latch_holds_until_transport_stop() {
    let cfg = ReturnRampConfig {
        catch_policy: CatchPolicy::Immediate,
        ..ReturnRampConfig::default()
    };
    let Some(mut eng) = TouchLatchReturnRampEngine::new(cfg).ok() else {
        return;
    };
    assert!(
        eng.register_lane("pan", AutomationWriteMode::Latch, 0.5)
            .is_ok()
    );
    assert!(eng.begin_touch("pan", 0.9, 10).is_ok());
    assert_eq!(
        eng.release_touch("pan", 0.3, 100).ok(),
        Some(LanePhase::LatchedHold)
    );

    let mut target = BTreeMap::new();
    target.insert("pan".to_string(), 0.3);
    let advanced = eng.advance_to(10_000, &target).ok();
    assert_eq!(advanced.and_then(|m| m.get("pan").copied()), Some(0.9));
    assert_eq!(eng.summary().latched_count, 1);

    assert!(eng.stop_transport(12_000, &target).is_ok());
    assert_eq!(
        eng.lane_state("pan").map(|s| (s.phase, s.current_value)),
        Some((LanePhase::Idle, 0.3))
    );
}

#[test]
fn cross_value_catch_policy_waits_until_crossed() {
    let cfg = ReturnRampConfig {
        catch_policy: CatchPolicy::CrossValue,
        catch_tolerance: 0.02,
        ..ReturnRampConfig::default()
    };
    let Some(mut eng) = TouchLatchReturnRampEngine::new(cfg).ok() else {
        return;
    };
    assert!(
        eng.register_lane("cutoff", AutomationWriteMode::Touch, 0.5)
            .is_ok()
    );

    assert_eq!(
        eng.begin_touch("cutoff", 0.2, 0).ok(),
        Some(LanePhase::CatchPending)
    );
    let err = eng.write_value("cutoff", 0.4, 50);
    assert!(matches!(err, Err(RampSpecError::CatchNotSatisfied { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("未满足捕获条件"));
    }

    let ok_val = eng.write_value("cutoff", 0.6, 100);
    assert_eq!(ok_val.ok(), Some(0.6));
    assert_eq!(
        eng.lane_state("cutoff").map(|s| s.phase),
        Some(LanePhase::Writing)
    );
}

#[test]
fn retouch_interrupts_active_ramp_when_allowed_and_errors_when_blocked() {
    let cfg_allow = ReturnRampConfig {
        default_ramp_ms: 200.0,
        catch_policy: CatchPolicy::Immediate,
        allow_retouch_interrupt: true,
        ..ReturnRampConfig::default()
    };
    let Some(mut eng) = TouchLatchReturnRampEngine::new(cfg_allow).ok() else {
        return;
    };
    assert!(
        eng.register_lane("send", AutomationWriteMode::Touch, 0.1)
            .is_ok()
    );
    assert!(eng.begin_touch("send", 0.8, 0).is_ok());
    assert_eq!(
        eng.release_touch("send", 0.1, 100).ok(),
        Some(LanePhase::Returning)
    );
    assert_eq!(
        eng.begin_touch("send", 0.7, 500).ok(),
        Some(LanePhase::Writing)
    );
    assert_eq!(eng.summary().total_retouches, 1);

    let cfg_block = ReturnRampConfig {
        default_ramp_ms: 200.0,
        catch_policy: CatchPolicy::Immediate,
        allow_retouch_interrupt: false,
        ..ReturnRampConfig::default()
    };
    let Some(mut blocked) = TouchLatchReturnRampEngine::new(cfg_block).ok() else {
        return;
    };
    assert!(
        blocked
            .register_lane("send", AutomationWriteMode::Touch, 0.1)
            .is_ok()
    );
    assert!(blocked.begin_touch("send", 0.8, 0).is_ok());
    assert!(blocked.release_touch("send", 0.1, 100).is_ok());
    let err = blocked.begin_touch("send", 0.7, 500);
    assert!(matches!(err, Err(RampSpecError::RetouchDisallowed { .. })));
}

#[test]
fn lane_lock_and_read_mode_block_writes_and_digest_is_deterministic() {
    let cfg = ReturnRampConfig::default();
    let Some(mut a) = TouchLatchReturnRampEngine::new(cfg.clone()).ok() else {
        return;
    };
    let Some(mut b) = TouchLatchReturnRampEngine::new(cfg).ok() else {
        return;
    };
    for eng in [&mut a, &mut b] {
        assert!(
            eng.register_lane("gain", AutomationWriteMode::Read, 0.4)
                .is_ok()
        );
        assert!(
            eng.register_lane("mix", AutomationWriteMode::TrimTouch, 0.6)
                .is_ok()
        );
        assert!(eng.set_locked("mix", true, 10).is_ok());
    }
    assert!(matches!(
        a.begin_touch("gain", 0.4, 20),
        Err(RampSpecError::ModeDisallowsWrite { .. })
    ));
    assert!(matches!(
        a.begin_touch("mix", 0.6, 20),
        Err(RampSpecError::LaneLocked { .. })
    ));
    assert_eq!(a.summary().digest_hex, b.summary().digest_hex);
    assert_eq!(a.locked_lane_ids().len(), 1);
}
