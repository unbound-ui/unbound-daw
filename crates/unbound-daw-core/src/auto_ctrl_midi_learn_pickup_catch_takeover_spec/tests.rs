use super::{
    ControlBindingId, ControlChannelState, CrossingDirection, HardwareResolution, PickupPhase,
    TakeoverBank, TakeoverConfig, TakeoverInputOutcome, TakeoverMode, TakeoverSpecError,
};

fn make_binding(channel: u8, cc_number: u16, target_param_id: u32) -> ControlBindingId {
    match ControlBindingId::new(channel, cc_number, target_param_id) {
        Ok(id) => id,
        Err(err) => unreachable_error(err),
    }
}

fn unreachable_error(err: TakeoverSpecError) -> ControlBindingId {
    let _ = err.to_string();
    ControlBindingId {
        channel: 0,
        cc_number: 0,
        target_param_id: 0,
    }
}

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_resolution_normalize_and_quantize_roundtrip() {
    let r7 = HardwareResolution::SevenBit;
    assert_eq!(r7.max_raw(), 127);
    assert_eq!(r7.normalize(0), Ok(0.0));
    assert_eq!(r7.normalize(127), Ok(1.0));
    assert!(r7.normalize(128).is_err());
    assert_eq!(r7.quantize(0.5), Ok(64));

    let r14 = HardwareResolution::FourteenBit;
    assert_eq!(r14.max_raw(), 16_383);
    assert_eq!(r14.normalize(0), Ok(0.0));
    assert_eq!(r14.normalize(16_383), Ok(1.0));
    assert!(r14.normalize(16_384).is_err());
    assert_eq!(r14.quantize(1.0), Ok(16_383));
}

#[test]
fn test_config_validation_rejects_bad_parameters() {
    let mut cfg = TakeoverConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.pickup_tolerance = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(TakeoverSpecError::InvalidTolerance(_))
    ));

    cfg = TakeoverConfig::default();
    cfg.jump_guard_threshold = 1.5;
    assert!(matches!(
        cfg.validate(),
        Err(TakeoverSpecError::InvalidThreshold(_))
    ));

    cfg = TakeoverConfig::default();
    cfg.relative_sensitivity = 5.0;
    assert!(matches!(
        cfg.validate(),
        Err(TakeoverSpecError::InvalidSensitivity(_))
    ));

    cfg = TakeoverConfig::default();
    cfg.deadzone_low = 0.5;
    cfg.deadzone_high = 0.5;
    assert!(matches!(
        cfg.validate(),
        Err(TakeoverSpecError::InvalidDeadzone { .. })
    ));

    assert!(matches!(
        ControlBindingId::new(16, 1, 1),
        Err(TakeoverSpecError::InvalidMidiChannel(16))
    ));
    assert!(matches!(
        ControlBindingId::new(0, 20_000, 1),
        Err(TakeoverSpecError::InvalidCcNumber(20_000))
    ));
}

#[test]
fn test_pickup_suppresses_until_crossing_then_locks() {
    let id = make_binding(0, 7, 100);
    let cfg = TakeoverConfig {
        mode: TakeoverMode::Pickup,
        pickup_tolerance: 0.015,
        ..TakeoverConfig::default()
    };
    let mut state = match ControlChannelState::new(cfg, 0.7) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let r1 = state.process_normalized(id, 0.2, 10);
    assert!(r1.is_ok());
    if let Ok(rep) = r1 {
        assert_eq!(rep.phase, PickupPhase::Disengaged);
        assert_eq!(rep.outcome, TakeoverInputOutcome::SuppressedWaitingPickup);
        assert_eq!(rep.crossing_hint, CrossingDirection::BelowTarget);
        assert!(approx_eq(rep.output_param_value, 0.7, 1e-9));
        assert!(approx_eq(rep.delta_applied, 0.0, 1e-9));
    }

    let r2 = state.process_normalized(id, 0.5, 20);
    assert!(r2.is_ok());
    if let Ok(rep) = r2 {
        assert_eq!(rep.phase, PickupPhase::Disengaged);
        assert!(approx_eq(rep.output_param_value, 0.7, 1e-9));
    }

    let r3 = state.process_normalized(id, 0.75, 30);
    assert!(r3.is_ok());
    if let Ok(rep) = r3 {
        assert_eq!(rep.phase, PickupPhase::Locked);
        assert_eq!(rep.outcome, TakeoverInputOutcome::Applied);
        assert_eq!(rep.crossing_hint, CrossingDirection::Matched);
        assert!(approx_eq(rep.output_param_value, 0.75, 1e-9));
    }

    let r4 = state.process_normalized(id, 0.4, 40);
    assert!(r4.is_ok());
    if let Ok(rep) = r4 {
        assert_eq!(rep.phase, PickupPhase::Locked);
        assert!(approx_eq(rep.output_param_value, 0.4, 1e-9));
    }

    let snap = state.snapshot();
    assert_eq!(snap.suppressed_events, 2);
    assert_eq!(snap.pickup_catch_events, 1);
    assert_eq!(snap.locked_events, 2);
}

#[test]
fn test_value_scaling_converges_smoothly_and_monotonically() {
    let id = make_binding(1, 10, 200);
    let cfg = TakeoverConfig {
        mode: TakeoverMode::ValueScaling,
        pickup_tolerance: 0.015,
        ..TakeoverConfig::default()
    };
    let mut state = match ControlChannelState::new(cfg, 0.8) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let r1 = state.process_normalized(id, 0.2, 10);
    assert!(r1.is_ok());
    if let Ok(rep) = r1 {
        assert_eq!(rep.phase, PickupPhase::Scaling);
        assert!(approx_eq(rep.output_param_value, 0.8, 1e-9));
    }

    let r2 = state.process_normalized(id, 0.6, 20);
    assert!(r2.is_ok());
    if let Ok(rep) = r2 {
        assert_eq!(rep.outcome, TakeoverInputOutcome::AppliedScaled);
        assert!(rep.output_param_value > 0.8);
        assert!(rep.output_param_value < 1.0);
        assert!(approx_eq(rep.output_param_value, 0.9, 1e-9));
    }

    let r3 = state.process_normalized(id, 1.0, 30);
    assert!(r3.is_ok());
    if let Ok(rep) = r3 {
        assert_eq!(rep.phase, PickupPhase::Locked);
        assert!(approx_eq(rep.output_param_value, 1.0, 1e-9));
    }
}

#[test]
fn test_immediate_jump_anti_jump_slew_guard() {
    let id = make_binding(2, 74, 300);
    let cfg = TakeoverConfig {
        mode: TakeoverMode::ImmediateJump,
        jump_guard_threshold: 0.15,
        max_jump_step: 0.1,
        ..TakeoverConfig::default()
    };
    let mut state = match ControlChannelState::new(cfg, 0.2) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let r1 = state.process_normalized(id, 0.9, 10);
    assert!(r1.is_ok());
    if let Ok(rep) = r1 {
        assert_eq!(rep.phase, PickupPhase::SlewLimiting);
        assert_eq!(rep.outcome, TakeoverInputOutcome::AppliedSlewLimited);
        assert!(rep.jump_guarded);
        assert!(approx_eq(rep.output_param_value, 0.3, 1e-9));
    }

    let r2 = state.process_normalized(id, 0.9, 20);
    assert!(r2.is_ok());
    if let Ok(rep) = r2 {
        assert!(rep.jump_guarded);
        assert!(approx_eq(rep.output_param_value, 0.4, 1e-9));
    }

    let r3 = state.process_normalized(id, 0.45, 30);
    assert!(r3.is_ok());
    if let Ok(rep) = r3 {
        assert_eq!(rep.phase, PickupPhase::Locked);
        assert!(!rep.jump_guarded);
        assert!(approx_eq(rep.output_param_value, 0.45, 1e-9));
    }
}

#[test]
fn test_relative_signed_deadzone_and_polarity() {
    let id = make_binding(0, 1, 400);
    let cfg = TakeoverConfig {
        mode: TakeoverMode::RelativeSigned,
        relative_sensitivity: 2.0,
        ..TakeoverConfig::default()
    };
    let mut state = match ControlChannelState::new(cfg, 0.5) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let _ = state.process_normalized(id, 0.5, 1);
    let r2 = state.process_normalized(id, 0.6, 2);
    assert!(r2.is_ok());
    if let Ok(rep) = r2 {
        assert!(approx_eq(rep.output_param_value, 0.7, 1e-9));
    }

    let dead_cfg = TakeoverConfig {
        deadzone_low: 0.1,
        deadzone_high: 0.1,
        invert_polarity: true,
        ..TakeoverConfig::default()
    };
    let dead_state = match ControlChannelState::new(dead_cfg, 0.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(approx_eq(dead_state.map_hardware_value(0.05), 1.0, 1e-9));
    assert!(approx_eq(dead_state.map_hardware_value(0.95), 0.0, 1e-9));
    assert!(approx_eq(dead_state.map_hardware_value(0.5), 0.5, 1e-9));
}

#[test]
fn test_external_update_unlocks_and_bank_audit_summary() {
    let b1 = make_binding(0, 7, 1);
    let b2 = make_binding(0, 8, 2);
    let mut bank = TakeoverBank::new(4);

    let cfg = TakeoverConfig {
        mode: TakeoverMode::Pickup,
        resolution: HardwareResolution::SevenBit,
        pickup_tolerance: 0.02,
        unlock_drift: 0.05,
        ..TakeoverConfig::default()
    };

    assert!(bank.register(b1, cfg, 0.5).is_ok());
    assert!(bank.register(b2, cfg, 0.2).is_ok());
    assert!(matches!(
        bank.register(b1, cfg, 0.5),
        Err(TakeoverSpecError::DuplicateBinding(_))
    ));

    let batch = bank.process_batch_raw(&[(b1, 64, 10), (b2, 100, 20)]);
    assert!(batch.is_ok());
    assert!(bank.locked_bindings().contains(&b1));
    assert!(!bank.locked_bindings().contains(&b2));

    let unlocked = bank.notify_external_param_change(b1, 0.9, 30);
    assert_eq!(unlocked, Ok(true));
    assert!(!bank.locked_bindings().contains(&b1));

    let summary = bank.summary();
    assert_eq!(summary.total_bindings, 2);
    assert_eq!(summary.disengaged_count, 2);
    assert_eq!(summary.total_suppressed_events, 1);
    assert_eq!(summary.total_pickup_catch_events, 1);
    assert_eq!(bank.audit_log().len(), 2);

    assert!(bank.remove(b2).is_ok());
    assert!(matches!(
        bank.remove(b2),
        Err(TakeoverSpecError::UnknownBinding(_))
    ));
}

#[test]
fn test_timestamp_monotonic_and_error_messages_chinese() {
    let id = make_binding(0, 1, 99);
    let mut state = match ControlChannelState::new(TakeoverConfig::default(), 0.5) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(state.process_normalized(id, 0.5, 100).is_ok());
    let bad = state.process_normalized(id, 0.5, 50);
    assert!(matches!(
        bad,
        Err(TakeoverSpecError::InvalidTimestamp { .. })
    ));
    if let Err(err) = bad {
        let msg = err.to_string();
        assert!(msg.contains("时间戳"));
    }

    let bad_norm = state.process_normalized(id, f64::NAN, 120);
    assert!(matches!(
        bad_norm,
        Err(TakeoverSpecError::InvalidNormalizedValue(_))
    ));
    if let Err(err) = bad_norm {
        let msg = err.to_string();
        assert!(msg.contains("归一化"));
    }
}
