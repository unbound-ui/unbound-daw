use super::{
    HysteresisConfig, MidiKnobPickupMode, MidiLearnPickupRegistry, MidiMappingKey,
    PickupApproachSide, PickupMappingSlot, PickupState, PickupValidationError, normalize_cc_7bit,
    normalize_cc_14bit,
};

fn build_key(ch: u8, cc: u8) -> MidiMappingKey {
    match MidiMappingKey::new(ch, cc) {
        Ok(k) => k,
        Err(err) => {
            assert!(false, "预期合法映射键，实际错误：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_key_and_config_validation() {
    assert!(matches!(
        MidiMappingKey::new(16, 1),
        Err(PickupValidationError::InvalidChannel(16))
    ));
    assert!(matches!(
        MidiMappingKey::new(0, 128),
        Err(PickupValidationError::InvalidCcNumber(128))
    ));

    let mut cfg = HysteresisConfig::default_standard();
    assert!(cfg.validate().is_ok());

    cfg.deadzone_low = 0.3;
    cfg.deadzone_high = 0.3;
    assert!(matches!(
        cfg.validate(),
        Err(PickupValidationError::InvalidConfig(_))
    ));

    cfg = HysteresisConfig::default_standard();
    cfg.pickup_tolerance = f64::NAN;
    assert!(matches!(
        cfg.validate(),
        Err(PickupValidationError::NonFiniteValue(_))
    ));
}

#[test]
fn test_deadzone_normalization_7bit_and_14bit() {
    let cfg = HysteresisConfig {
        deadzone_low: 0.02,
        deadzone_high: 0.02,
        ..HysteresisConfig::default_standard()
    };

    let low = normalize_cc_7bit(0, &cfg);
    assert_eq!(low, Ok((0.0, true)));

    let low_edge = normalize_cc_7bit(2, &cfg);
    assert_eq!(low_edge, Ok((0.0, true)));

    let high_edge = normalize_cc_7bit(127, &cfg);
    assert_eq!(high_edge, Ok((1.0, true)));

    let mid = normalize_cc_7bit(64, &cfg);
    assert!(match mid {
        Ok((v, hit)) => !hit && (v - 0.5).abs() < 0.02,
        Err(_) => false,
    });

    assert!(matches!(
        normalize_cc_7bit(128, &cfg),
        Err(PickupValidationError::InvalidCcByte(128))
    ));

    let hi14 = normalize_cc_14bit(127, 127, &cfg);
    assert_eq!(hi14, Ok((1.0, true)));

    let lo14 = normalize_cc_14bit(0, 0, &cfg);
    assert_eq!(lo14, Ok((0.0, true)));
}

#[test]
fn test_pickup_catch_prevents_jump_then_latches_on_crossing() {
    let cfg = HysteresisConfig::default_standard();
    let key = build_key(0, 74);
    let slot_res = PickupMappingSlot::new(
        "filter_cutoff".to_string(),
        key,
        MidiKnobPickupMode::Pickup,
        0.70,
        20.0,
        20000.0,
        false,
    );
    let mut slot = match slot_res {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "创建槽位失败");
            return;
        }
    };

    let s1 = slot.process_normalized(0.20, false, &cfg);
    assert!(match s1 {
        Ok(o) => {
            !o.accepted && (o.emitted_norm - 0.70).abs() < 1e-9 && o.state == PickupState::Unlatched
        }
        Err(_) => false,
    });
    assert_eq!(slot.approach_side, PickupApproachSide::Below);

    let s2 = slot.process_normalized(0.65, false, &cfg);
    assert!(match s2 {
        Ok(o) => {
            !o.accepted && (o.emitted_norm - 0.70).abs() < 1e-9 && o.state == PickupState::Unlatched
        }
        Err(_) => false,
    });

    let s3 = slot.process_normalized(0.71, false, &cfg);
    assert!(match s3 {
        Ok(o) => {
            o.accepted && (o.emitted_norm - 0.71).abs() < 1e-9 && o.state == PickupState::Latched
        }
        Err(_) => false,
    });

    let s4 = slot.process_normalized(0.50, false, &cfg);
    assert!(match s4 {
        Ok(o) => o.accepted && (o.emitted_norm - 0.56).abs() < 1e-9 && o.jump_guard_triggered,
        Err(_) => false,
    });
}

#[test]
fn test_pickup_crossing_over_target_latches() {
    let cfg = HysteresisConfig {
        max_jump_step: 0.25,
        ..HysteresisConfig::default_standard()
    };
    let key = build_key(1, 10);
    let mut slot = match PickupMappingSlot::new(
        "pan_knob".to_string(),
        key,
        MidiKnobPickupMode::Pickup,
        0.50,
        -1.0,
        1.0,
        false,
    ) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "创建槽位失败");
            return;
        }
    };

    assert!(slot.process_normalized(0.80, false, &cfg).is_ok());
    assert_eq!(slot.state, PickupState::Unlatched);
    assert_eq!(slot.approach_side, PickupApproachSide::Above);

    let cross = slot.process_normalized(0.45, false, &cfg);
    assert!(match cross {
        Ok(o) => o.accepted && o.crossed_target && o.state == PickupState::Latched,
        Err(_) => false,
    });
}

#[test]
fn test_scale_mode_smooth_convergence() {
    let cfg = HysteresisConfig {
        max_jump_step: 0.25,
        ..HysteresisConfig::default_standard()
    };
    let key = build_key(2, 7);
    let mut slot = match PickupMappingSlot::new(
        "track_gain".to_string(),
        key,
        MidiKnobPickupMode::Scale,
        0.80,
        0.0,
        1.0,
        false,
    ) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "创建槽位失败");
            return;
        }
    };

    let init = slot.process_normalized(0.10, false, &cfg);
    assert!(match init {
        Ok(o) => {
            !o.accepted && (o.emitted_norm - 0.80).abs() < 1e-9 && o.state == PickupState::Unlatched
        }
        Err(_) => false,
    });

    let step = slot.process_normalized(0.55, false, &cfg);
    assert!(match step {
        Ok(o) => {
            o.accepted
                && o.emitted_norm > 0.80
                && o.emitted_norm < 0.95
                && o.state == PickupState::Unlatched
        }
        Err(_) => false,
    });

    let top = slot.process_normalized(1.0, true, &cfg);
    assert!(match top {
        Ok(o) => {
            o.accepted && (o.emitted_norm - 1.0).abs() < 1e-9 && o.state == PickupState::Latched
        }
        Err(_) => false,
    });
}

#[test]
fn test_external_change_detaches_with_hysteresis_margin() {
    let cfg = HysteresisConfig::default_standard();
    let key = build_key(0, 1);
    let mut slot = match PickupMappingSlot::new(
        "mod_wheel".to_string(),
        key,
        MidiKnobPickupMode::Jump,
        0.50,
        0.0,
        100.0,
        false,
    ) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "创建槽位失败");
            return;
        }
    };

    slot.mode = MidiKnobPickupMode::Pickup;
    let _ = slot.process_normalized(0.50, false, &cfg);
    assert_eq!(slot.state, PickupState::Latched);

    assert!(slot.set_param_externally(0.52, &cfg).is_ok());
    assert_eq!(slot.state, PickupState::Latched);

    assert!(slot.set_param_externally(0.90, &cfg).is_ok());
    assert_eq!(slot.state, PickupState::Unlatched);
    assert_eq!(slot.approach_side, PickupApproachSide::Below);
}

#[test]
fn test_registry_relative_and_audit_cap() {
    let cfg = HysteresisConfig {
        max_audit_entries: 3,
        ..HysteresisConfig::default_standard()
    };
    let mut reg = match MidiLearnPickupRegistry::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "创建注册表失败");
            return;
        }
    };

    let key = build_key(3, 20);
    let slot = match PickupMappingSlot::new(
        "encoder_a".to_string(),
        key,
        MidiKnobPickupMode::Relative,
        0.50,
        0.0,
        10.0,
        false,
    ) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "创建槽位失败");
            return;
        }
    };
    assert!(reg.register_slot(slot).is_ok());
    assert_eq!(reg.slot_count(), 1);
    assert_eq!(reg.latched_count(), 1);

    for _ in 0..5 {
        assert!(reg.process_relative_cc(&key, 2, 0.01).is_ok());
    }
    assert_eq!(reg.audit_log().len(), 3);
    assert!(reg.validate_all().is_ok());

    let dup = PickupMappingSlot::new(
        "encoder_a".to_string(),
        build_key(3, 21),
        MidiKnobPickupMode::Jump,
        0.2,
        0.0,
        1.0,
        false,
    );
    if let Ok(dup_slot) = dup {
        assert!(matches!(
            reg.register_slot(dup_slot),
            Err(PickupValidationError::DuplicateMappingId(_))
        ));
    }

    assert!(reg.unregister_slot(&key).is_some());
    assert_eq!(reg.slot_count(), 0);
}
