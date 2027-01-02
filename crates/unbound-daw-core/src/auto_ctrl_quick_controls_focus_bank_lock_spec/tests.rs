use super::*;

fn sample_mapping(
    slot_index: usize,
    target_entity: u64,
    param_id: u64,
    curve: ResponseCurve,
    pickup_mode: PickupMode,
) -> QuickControlSlotMapping {
    QuickControlSlotMapping {
        slot_index,
        target_entity: TargetEntityId(target_entity),
        param_id: ParamId(param_id),
        label: format!("参数{}", slot_index + 1),
        min_value: 0.0,
        max_value: 100.0,
        curve,
        inverted: false,
        bipolar: false,
        relative_sensitivity: 1.0,
        pickup_mode,
    }
}

fn build_spec() -> Result<FocusBankLockSpec, SpecError> {
    let mut spec = FocusBankLockSpec::new(8, FocusFollowPolicy::default())?;
    let mut track_bank = QuickControlBank::new(
        BankId(1),
        "主轨快速控制".to_string(),
        TargetEntityId(10),
        BankScope::Track,
    )?;
    track_bank.slots.insert(
        0,
        sample_mapping(0, 10, 100, ResponseCurve::Linear, PickupMode::CatchUp),
    );
    track_bank.slots.insert(
        1,
        sample_mapping(1, 10, 101, ResponseCurve::Exponential, PickupMode::Scaled),
    );
    spec.register_bank(track_bank)?;

    let mut inst_bank = QuickControlBank::new(
        BankId(2),
        "合成器快速控制".to_string(),
        TargetEntityId(10),
        BankScope::Instrument,
    )?;
    inst_bank.slots.insert(
        0,
        sample_mapping(
            0,
            10,
            200,
            ResponseCurve::Logarithmic,
            PickupMode::Immediate,
        ),
    );
    spec.register_bank(inst_bank)?;

    let mut fx_bank = QuickControlBank::new(
        BankId(3),
        "混响效果控制".to_string(),
        TargetEntityId(20),
        BankScope::EffectSlot(1),
    )?;
    fx_bank.slots.insert(
        0,
        sample_mapping(
            0,
            20,
            300,
            ResponseCurve::Stepped { steps: 5 },
            PickupMode::CatchUp,
        ),
    );
    spec.register_bank(fx_bank)?;

    let mut global_bank = QuickControlBank::new(
        BankId(4),
        "全局控制".to_string(),
        TargetEntityId(99),
        BankScope::Global,
    )?;
    global_bank.slots.insert(
        0,
        sample_mapping(0, 99, 400, ResponseCurve::Linear, PickupMode::Immediate),
    );
    spec.register_bank(global_bank)?;

    let mut focused_bank = QuickControlBank::new(
        BankId(5),
        "焦点插件控制".to_string(),
        TargetEntityId(30),
        BankScope::FocusedPlugin,
    )?;
    focused_bank.slots.insert(
        0,
        sample_mapping(0, 30, 500, ResponseCurve::Linear, PickupMode::Immediate),
    );
    spec.register_bank(focused_bank)?;

    Ok(spec)
}

#[test]
fn focus_follow_switches_banks_and_respects_empty_focus() -> Result<(), SpecError> {
    let mut spec = build_spec()?;
    assert_eq!(spec.bank_size(), 8);
    assert_eq!(spec.active_bank_id(), None);
    assert_eq!(spec.current_focus(), FocusTarget::None);

    let out1 = spec.apply_focus_change(FocusTarget::Track(TargetEntityId(10)));
    assert_eq!(
        out1,
        FocusChangeOutcome::Switched {
            previous_bank: None,
            next_bank: Some(BankId(1)),
        }
    );
    assert_eq!(spec.active_bank().map(|b| b.id), Some(BankId(1)));
    assert!(spec.is_slot_waiting_pickup(0));

    let out2 = spec.apply_focus_change(FocusTarget::None);
    assert_eq!(out2, FocusChangeOutcome::IgnoredByPolicy);
    assert_eq!(spec.active_bank_id(), Some(BankId(1)));

    let out3 = spec.apply_focus_change(FocusTarget::Plugin {
        track_id: TargetEntityId(10),
        plugin_id: TargetEntityId(20),
        scope: BankScope::EffectSlot(1),
    });
    assert_eq!(
        out3,
        FocusChangeOutcome::Switched {
            previous_bank: Some(BankId(1)),
            next_bank: Some(BankId(3)),
        }
    );

    let out4 = spec.apply_focus_change(FocusTarget::Plugin {
        track_id: TargetEntityId(10),
        plugin_id: TargetEntityId(20),
        scope: BankScope::EffectSlot(1),
    });
    assert_eq!(
        out4,
        FocusChangeOutcome::Unchanged {
            active_bank: Some(BankId(3)),
        }
    );
    spec.validate_invariants()?;
    Ok(())
}

#[test]
fn prefer_instrument_and_manual_policy_work() -> Result<(), SpecError> {
    let mut spec = build_spec()?;
    let policy = FocusFollowPolicy {
        mode: FocusFollowMode::FollowTrackSelection,
        ignore_empty_focus: false,
        prefer_instrument_on_track_select: true,
        auto_reset_pickup_on_switch: true,
    };
    let outcome = spec.set_focus_policy(policy);
    assert_eq!(outcome, FocusChangeOutcome::Unchanged { active_bank: None });
    assert_eq!(
        spec.focus_policy().mode,
        FocusFollowMode::FollowTrackSelection
    );

    let out1 = spec.apply_focus_change(FocusTarget::Track(TargetEntityId(10)));
    assert_eq!(
        out1,
        FocusChangeOutcome::Switched {
            previous_bank: None,
            next_bank: Some(BankId(2)),
        }
    );

    let plugin_only = FocusFollowPolicy {
        mode: FocusFollowMode::FollowFocusedPlugin,
        ignore_empty_focus: true,
        prefer_instrument_on_track_select: false,
        auto_reset_pickup_on_switch: true,
    };
    spec.set_focus_policy(plugin_only);
    let out_plugin = spec.apply_focus_change(FocusTarget::Plugin {
        track_id: TargetEntityId(10),
        plugin_id: TargetEntityId(30),
        scope: BankScope::FocusedPlugin,
    });
    assert_eq!(
        out_plugin,
        FocusChangeOutcome::Switched {
            previous_bank: Some(BankId(2)),
            next_bank: Some(BankId(5)),
        }
    );

    let manual = FocusFollowPolicy {
        mode: FocusFollowMode::Manual,
        ignore_empty_focus: true,
        prefer_instrument_on_track_select: false,
        auto_reset_pickup_on_switch: false,
    };
    assert_eq!(
        spec.set_focus_policy(manual),
        FocusChangeOutcome::IgnoredByPolicy
    );
    assert_eq!(spec.active_bank_id(), Some(BankId(5)));
    Ok(())
}

#[test]
fn bank_lock_and_entity_lock_block_focus_changes() -> Result<(), SpecError> {
    let mut spec = build_spec()?;
    assert!(matches!(
        spec.lock_active_bank(),
        Err(SpecError::NoActiveBankToLock)
    ));

    spec.apply_focus_change(FocusTarget::Track(TargetEntityId(10)));
    let locked_id = spec.lock_active_bank()?;
    assert_eq!(locked_id, BankId(1));
    assert_eq!(
        spec.lock_state(),
        BankLockState::LockedToBank {
            bank_id: BankId(1),
            pinned_entity: Some(TargetEntityId(10)),
        }
    );

    let blocked = spec.apply_focus_change(FocusTarget::Plugin {
        track_id: TargetEntityId(10),
        plugin_id: TargetEntityId(20),
        scope: BankScope::EffectSlot(1),
    });
    assert_eq!(
        blocked,
        FocusChangeOutcome::BlockedByLock {
            locked_bank: Some(BankId(1)),
        }
    );
    assert_eq!(spec.active_bank_id(), Some(BankId(1)));

    let unlocked = spec.unlock();
    assert_eq!(
        unlocked,
        FocusChangeOutcome::Switched {
            previous_bank: Some(BankId(1)),
            next_bank: Some(BankId(3)),
        }
    );

    spec.lock_to_bank(BankId(4))?;
    assert_eq!(spec.active_bank_id(), Some(BankId(4)));

    let ent_bank = spec.lock_to_entity(TargetEntityId(10), BankScope::Instrument)?;
    assert_eq!(ent_bank, BankId(2));
    assert_eq!(
        spec.lock_state(),
        BankLockState::LockedToEntity {
            entity_id: TargetEntityId(10),
            scope: BankScope::Instrument,
        }
    );

    let err = spec.lock_to_entity(TargetEntityId(999), BankScope::Track);
    assert!(matches!(err, Err(SpecError::EntityBankNotFound { .. })));
    spec.validate_invariants()?;
    Ok(())
}

#[test]
fn catchup_and_scaled_pickup_modes_behave_accurately() -> Result<(), SpecError> {
    let mut spec = build_spec()?;
    spec.set_pickup_tolerance(0.05)?;
    assert!((spec.pickup_tolerance() - 0.05).abs() < 1e-9);
    spec.apply_focus_change(FocusTarget::Track(TargetEntityId(10)));
    spec.sync_parameter_feedback(BankId(1), 0, 50.0)?;
    spec.sync_parameter_feedback(BankId(1), 1, 25.0)?;

    assert_eq!(spec.resolve_knob_absolute(0, 0.2)?, None);
    let caught = spec.resolve_knob_absolute(0, 0.52)?;
    assert!(caught.is_some());
    if let Some(update) = caught {
        assert!(update.pickup_engaged);
        assert_eq!(update.bank_id, BankId(1));
        assert_eq!(update.param_id, ParamId(100));
        assert!((update.param_value - 52.0).abs() < 1e-6);
    }
    assert!(!spec.is_slot_waiting_pickup(0));

    let _ = spec.resolve_knob_absolute(1, 0.1)?;
    let scaled_mid = spec.resolve_knob_absolute(1, 0.3)?;
    assert!(scaled_mid.is_some());
    let scaled_done = spec.resolve_knob_absolute(1, 0.5)?;
    assert!(scaled_done.is_some());

    let rel = spec.resolve_knob_relative(0, 0.1)?;
    assert!(rel.is_some());
    if let Some(update) = rel {
        assert!((update.normalized_value - 0.62).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn response_curves_invert_and_roundtrip() -> Result<(), SpecError> {
    let curves = [
        ResponseCurve::Linear,
        ResponseCurve::Exponential,
        ResponseCurve::Logarithmic,
        ResponseCurve::Stepped { steps: 5 },
    ];
    for curve in curves {
        let mut mapping = sample_mapping(0, 1, 1, curve, PickupMode::Immediate);
        mapping.validate(8)?;
        let val = mapping.normalized_to_param(0.5)?;
        let back = mapping.param_to_normalized(val)?;
        assert!((back - 0.5).abs() < 0.05);

        mapping.inverted = true;
        let inv_low = mapping.normalized_to_param(0.0)?;
        assert!((inv_low - 100.0).abs() < 1e-6);
        let inv_back = mapping.param_to_normalized(inv_low)?;
        assert!(inv_back.abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn slot_management_unregister_and_error_messages_are_chinese() -> Result<(), SpecError> {
    let mut spec = build_spec()?;
    spec.set_slot_mapping(
        BankId(1),
        sample_mapping(2, 10, 102, ResponseCurve::Linear, PickupMode::Immediate),
    )?;
    let cleared = spec.clear_slot_mapping(BankId(1), 2)?;
    assert!(cleared.is_some());

    spec.apply_focus_change(FocusTarget::Track(TargetEntityId(10)));
    spec.lock_active_bank()?;
    let removed = spec.unregister_bank(BankId(1))?;
    assert_eq!(removed.id, BankId(1));
    assert_eq!(spec.active_bank_id(), None);
    assert_eq!(spec.lock_state(), BankLockState::Unlocked);
    assert!(!spec.events().is_empty());

    let errors = [
        SpecError::InvalidBankSize(0),
        SpecError::InvalidSlotIndex {
            slot_index: 9,
            bank_size: 8,
        },
        SpecError::InvalidParamRange {
            min_value: 10.0,
            max_value: 5.0,
        },
        SpecError::InvalidSensitivity(9.0),
        SpecError::InvalidNormalizedInput(1.5),
        SpecError::InvalidPickupTolerance(0.9),
        SpecError::InvalidStepCount(1),
        SpecError::EmptyLabel,
        SpecError::BankNotFound(BankId(77)),
        SpecError::DuplicateBankId(BankId(2)),
        SpecError::NoActiveBankToLock,
        SpecError::EntityBankNotFound {
            entity_id: TargetEntityId(88),
            scope: BankScope::Global,
        },
        SpecError::InvariantViolation("测试异常".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
