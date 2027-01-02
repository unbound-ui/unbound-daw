use super::{
    AntiPopCurve, AntiPopMuteSpec, ClockSwitchPhase, PipeWireClockRateConfig,
    PipeWireClockRateController, PipeWireClockRateError, RateFamily, RateSwitchRequest,
    SwitchPolicy, apply_anti_pop_fade_down, apply_anti_pop_fade_up, evaluate_curve_progress,
    format_allowed_rates_property, ms_to_frames, validate_anti_pop_spec,
    validate_clock_rate_config,
};

#[test]
fn validates_default_config_and_anti_pop_spec() -> Result<(), PipeWireClockRateError> {
    let config = PipeWireClockRateConfig::studio_default();
    let anti_pop = AntiPopMuteSpec::studio_default();
    validate_clock_rate_config(&config)?;
    validate_anti_pop_spec(&anti_pop)?;
    let formatted = format_allowed_rates_property(&config.allowed_rates_hz);
    assert_eq!(formatted, "[ 44100, 48000, 88200, 96000, 192000 ]");
    assert_eq!(RateFamily::classify(44_100), RateFamily::Family44k1);
    assert_eq!(RateFamily::classify(88_200), RateFamily::Family44k1);
    assert_eq!(RateFamily::classify(48_000), RateFamily::Family48k);
    assert_eq!(RateFamily::classify(192_000), RateFamily::Family48k);
    assert_eq!(RateFamily::classify(32_000), RateFamily::Custom);
    Ok(())
}

#[test]
fn rejects_invalid_whitelist_and_hardware_mismatch() {
    let mut config = PipeWireClockRateConfig::studio_default();
    config.allowed_rates_hz.clear();
    assert_eq!(
        validate_clock_rate_config(&config),
        Err(PipeWireClockRateError::EmptyAllowedRates)
    );

    let mut hw_mismatch = PipeWireClockRateConfig::studio_default();
    hw_mismatch.hardware_supported_rates_hz.remove(&192_000);
    assert_eq!(
        validate_clock_rate_config(&hw_mismatch),
        Err(PipeWireClockRateError::RateNotInHardwareCapabilities { rate_hz: 192_000 })
    );

    let mut bad_default = PipeWireClockRateConfig::studio_default();
    bad_default.default_rate_hz = 32_000;
    let err_text = match validate_clock_rate_config(&bad_default) {
        Err(err) => err.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_text.contains("默认采样率"));
}

#[test]
fn enforces_switch_policies_and_client_conflicts() -> Result<(), PipeWireClockRateError> {
    let mut same_family = PipeWireClockRateConfig::studio_default();
    same_family.switch_policy = SwitchPolicy::SameFamilyOnly;
    let controller =
        PipeWireClockRateController::new(same_family, AntiPopMuteSpec::studio_default(), 16)?;
    let cross_req = RateSwitchRequest {
        request_id: 1,
        requested_rate_hz: 44_100,
        active_client_count: 0,
        client_locked_rate_hz: None,
        timestamp_ms: 100,
    };
    assert_eq!(
        controller.plan_rate_switch(&cross_req),
        Err(PipeWireClockRateError::CrossFamilySwitchForbidden {
            from_hz: 48_000,
            to_hz: 44_100,
        })
    );

    let mut locked_cfg = PipeWireClockRateConfig::studio_default();
    locked_cfg.switch_policy = SwitchPolicy::LockedToDefault;
    let locked_ctrl =
        PipeWireClockRateController::new(locked_cfg, AntiPopMuteSpec::studio_default(), 16)?;
    let req_96k = RateSwitchRequest {
        request_id: 2,
        requested_rate_hz: 96_000,
        active_client_count: 0,
        client_locked_rate_hz: None,
        timestamp_ms: 200,
    };
    assert_eq!(
        locked_ctrl.plan_rate_switch(&req_96k),
        Err(PipeWireClockRateError::ClockLockedToDefault {
            default_hz: 48_000,
            requested_hz: 96_000,
        })
    );

    let open_ctrl = PipeWireClockRateController::new(
        PipeWireClockRateConfig::studio_default(),
        AntiPopMuteSpec::studio_default(),
        16,
    )?;
    let conflict_req = RateSwitchRequest {
        request_id: 3,
        requested_rate_hz: 96_000,
        active_client_count: 2,
        client_locked_rate_hz: Some(48_000),
        timestamp_ms: 300,
    };
    assert_eq!(
        open_ctrl.plan_rate_switch(&conflict_req),
        Err(PipeWireClockRateError::ClientRateConflict {
            client_hz: 48_000,
            requested_hz: 96_000,
        })
    );
    Ok(())
}

#[test]
fn executes_full_hot_switch_lifecycle_with_anti_pop() -> Result<(), PipeWireClockRateError> {
    let mut ctrl = PipeWireClockRateController::new(
        PipeWireClockRateConfig::studio_default(),
        AntiPopMuteSpec::studio_default(),
        8,
    )?;
    let req = RateSwitchRequest {
        request_id: 10,
        requested_rate_hz: 96_000,
        active_client_count: 1,
        client_locked_rate_hz: None,
        timestamp_ms: 1_000,
    };
    let plan = ctrl.begin_rate_switch(&req)?;
    assert_eq!(plan.ramp_down_frames, ms_to_frames(48_000, 8)?);
    assert_eq!(plan.silent_hold_frames, ms_to_frames(96_000, 25)?);
    assert_eq!(plan.ramp_up_frames, ms_to_frames(96_000, 12)?);
    assert_eq!(ctrl.phase(), ClockSwitchPhase::MuteRampDown);
    assert!(!plan.cross_family);

    ctrl.advance_to_silent_hold(10, 1_010)?;
    assert_eq!(ctrl.phase(), ClockSwitchPhase::HoldSilentSwitch);

    ctrl.advance_to_driver_confirm(10, 1_040)?;
    assert_eq!(ctrl.phase(), ClockSwitchPhase::AwaitDriverConfirm);

    assert_eq!(
        ctrl.confirm_driver_rate(10, 44_100, 1_050),
        Err(PipeWireClockRateError::DriverRateMismatch {
            expected_hz: 96_000,
            confirmed_hz: 44_100,
        })
    );

    ctrl.confirm_driver_rate(10, 96_000, 1_060)?;
    assert_eq!(ctrl.phase(), ClockSwitchPhase::MuteRampUp);
    assert_eq!(ctrl.current_rate_hz(), 96_000);

    let final_rate = ctrl.complete_ramp_up(10, 1_080)?;
    assert_eq!(final_rate, 96_000);
    assert_eq!(ctrl.phase(), ClockSwitchPhase::Idle);
    assert_eq!(ctrl.rate_usage_counts().get(&96_000).copied(), Some(1));
    ctrl.verify_invariants()?;
    Ok(())
}

#[test]
fn handles_timeout_rollback_and_fault_reset() -> Result<(), PipeWireClockRateError> {
    let mut ctrl = PipeWireClockRateController::new(
        PipeWireClockRateConfig::studio_default(),
        AntiPopMuteSpec::studio_default(),
        4,
    )?;
    let req = RateSwitchRequest {
        request_id: 42,
        requested_rate_hz: 192_000,
        active_client_count: 0,
        client_locked_rate_hz: None,
        timestamp_ms: 5_000,
    };
    ctrl.begin_rate_switch(&req)?;
    assert_eq!(
        ctrl.advance_to_silent_hold(42, 8_000),
        Err(PipeWireClockRateError::SwitchTimedOut {
            elapsed_ms: 3_000,
            timeout_ms: 2_000,
        })
    );
    let restored = ctrl.rollback_switch(42, "切换超时触发安全回滚", 8_001)?;
    assert_eq!(restored, 48_000);
    assert_eq!(ctrl.phase(), ClockSwitchPhase::FaultRolledBack);
    ctrl.verify_invariants()?;
    ctrl.reset_fault()?;
    assert_eq!(ctrl.phase(), ClockSwitchPhase::Idle);
    assert!(ctrl.audit_log().len() <= 4);
    Ok(())
}

#[test]
fn anti_pop_envelopes_fade_smoothly_and_sanitize_non_finite() {
    assert!((evaluate_curve_progress(AntiPopCurve::Linear, 0.5) - 0.5).abs() < 1e-5);
    assert!((evaluate_curve_progress(AntiPopCurve::RaisedCosine, 0.0)).abs() < 1e-5);
    assert!((evaluate_curve_progress(AntiPopCurve::RaisedCosine, 1.0) - 1.0).abs() < 1e-5);
    assert!(evaluate_curve_progress(AntiPopCurve::Exponential, 0.5) > 0.5);

    let mut down = [1.0, 0.8, f32::NAN, 0.5, 0.4, 0.3];
    assert!(apply_anti_pop_fade_down(
        &mut down,
        AntiPopCurve::RaisedCosine,
        0.0005
    ));
    assert_eq!(down[2], 0.0);
    assert!(down[5].abs() <= 0.0005);

    let mut up = [0.5, 0.5, f32::INFINITY, 0.5];
    let tail_gain = apply_anti_pop_fade_up(&mut up, AntiPopCurve::Linear);
    assert!((tail_gain - 1.0).abs() < 1e-5);
    assert_eq!(up[2], 0.0);
    assert!(up[0] < up[1]);
}
