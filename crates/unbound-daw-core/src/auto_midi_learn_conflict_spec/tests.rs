use super::*;

fn sample_key(channel: u8, cc: u16) -> MidiBindingKey {
    MidiBindingKey {
        port_id: "usb-ctrl-1".to_owned(),
        channel,
        kind: MidiMessageKind::ControlChange,
        control_number: cc,
    }
}

fn sample_binding(
    id: &str,
    scope: MidiScope,
    target_id: &str,
    param_id: &str,
    boost: u16,
    rev: u64,
    locked: bool,
) -> MidiLearnBinding {
    MidiLearnBinding {
        binding_id: id.to_owned(),
        key: sample_key(1, 7),
        target: TargetParamId {
            target_id: target_id.to_owned(),
            param_id: param_id.to_owned(),
        },
        scope,
        takeover: TakeoverConfig::default_for(TakeoverMode::Pickup),
        locked,
        min_value: 0.0,
        max_value: 1.0,
        priority_boost: boost,
        revision: rev,
    }
}

#[test]
fn scope_priority_order_is_monotonic() {
    let scopes = [
        MidiScope::Global,
        MidiScope::Project,
        MidiScope::Track,
        MidiScope::Channel,
        MidiScope::Device,
        MidiScope::FocusedControl,
        MidiScope::Scene,
    ];
    for pair in scopes.windows(2) {
        assert!(pair[0].priority_rank() < pair[1].priority_rank());
        assert!(!pair[0].label().is_empty());
    }
}

#[test]
fn binding_key_and_value_range_validation_reports_chinese_errors() {
    let err = MidiBindingKey::new("", 1, MidiMessageKind::ControlChange, 7);
    assert!(matches!(err, Err(ConflictSpecError::EmptyPortId)));
    assert!(err.err().is_some_and(|e| e.to_string().contains("端口")));

    let bad_ch = MidiBindingKey::new("p1", 17, MidiMessageKind::ControlChange, 7);
    assert!(matches!(
        bad_ch,
        Err(ConflictSpecError::InvalidMidiChannel { channel: 17 })
    ));

    let bad_cc = MidiBindingKey::new("p1", 1, MidiMessageKind::ControlChange, 128);
    assert!(matches!(
        bad_cc,
        Err(ConflictSpecError::InvalidControlNumber { .. })
    ));

    let mut invalid = sample_binding("b1", MidiScope::Track, "t1", "vol", 0, 1, false);
    invalid.min_value = 0.8;
    invalid.max_value = 0.4;
    let range_err = invalid.validate();
    assert!(matches!(
        range_err,
        Err(ConflictSpecError::InvalidValueRange { .. })
    ));
}

#[test]
fn reject_policy_blocks_conflicting_binding() {
    let mut reg = MidiLearnRegistry::new();
    let first = sample_binding("b1", MidiScope::Track, "track-1", "volume", 0, 1, false);
    let outcome = reg.register(first, ConflictPolicy::Reject);
    assert!(matches!(
        outcome,
        Ok(ArbitrationOutcome::Registered {
            conflict_kind: None,
            ..
        })
    ));

    let second = sample_binding("b2", MidiScope::Track, "track-2", "pan", 0, 2, false);
    let conflict = reg.register(second, ConflictPolicy::Reject);
    assert!(matches!(
        conflict,
        Ok(ArbitrationOutcome::Rejected {
            conflict_kind: ConflictKind::SameScopeDifferentTarget,
            ..
        })
    ));
    assert_eq!(reg.len(), 1);
}

#[test]
fn replace_policy_replaces_existing_and_respects_lock() {
    let mut reg = MidiLearnRegistry::new();
    let first = sample_binding("b1", MidiScope::Project, "master", "gain", 0, 1, false);
    assert!(reg.register(first, ConflictPolicy::Reject).is_ok());

    let second = sample_binding("b2", MidiScope::Track, "track-1", "gain", 0, 2, false);
    let replaced = reg.register(second, ConflictPolicy::Replace);
    assert!(matches!(
        replaced,
        Ok(ArbitrationOutcome::Registered {
            ref replaced_ids,
            conflict_kind: Some(ConflictKind::CrossScopeOverlap),
            ..
        }) if replaced_ids == &vec!["b1".to_owned()]
    ));

    assert!(reg.set_locked("b2", true).is_ok());
    let third = sample_binding("b3", MidiScope::Scene, "scene-1", "gain", 5, 3, false);
    let blocked = reg.register(third, ConflictPolicy::Replace);
    assert!(matches!(
        blocked,
        Ok(ArbitrationOutcome::Rejected {
            conflict_kind: ConflictKind::LockedTargetConflict,
            ..
        })
    ));
    assert!(reg.get("b2").is_some());
}

#[test]
fn stack_policy_and_active_resolution_sort_deterministically() {
    let mut reg = MidiLearnRegistry::new();
    let b_global = sample_binding("b-global", MidiScope::Global, "m", "mute", 0, 1, false);
    let b_device = sample_binding("b-device", MidiScope::Device, "eq", "freq", 1, 2, false);
    let b_scene = sample_binding("b-scene", MidiScope::Scene, "s1", "send", 0, 3, false);

    assert!(reg.register(b_global, ConflictPolicy::Stack).is_ok());
    assert!(reg.register(b_device, ConflictPolicy::Stack).is_ok());
    let stacked = reg.register(b_scene, ConflictPolicy::Stack);
    assert!(matches!(
        stacked,
        Ok(ArbitrationOutcome::Stacked {
            conflict_kind: ConflictKind::CrossScopeOverlap,
            ..
        })
    ));

    let key = sample_key(1, 7);
    let all = reg.resolve_active(&key, None);
    let ids: Vec<&str> = all.iter().map(|b| b.binding_id.as_str()).collect();
    assert_eq!(ids, vec!["b-scene", "b-device", "b-global"]);

    let filtered = reg.resolve_active(&key, Some(MidiScope::Device));
    let filtered_ids: Vec<&str> = filtered.iter().map(|b| b.binding_id.as_str()).collect();
    assert_eq!(filtered_ids, vec!["b-device", "b-global"]);
}

#[test]
fn keep_higher_priority_and_prefer_specific_scope_policies() {
    let mut reg = MidiLearnRegistry::new();
    let high = sample_binding("b-high", MidiScope::Device, "d1", "drive", 10, 1, false);
    assert!(reg.register(high, ConflictPolicy::Reject).is_ok());

    let low = sample_binding("b-low", MidiScope::Track, "t1", "drive", 1, 2, false);
    let kept = reg.register(low, ConflictPolicy::KeepHigherPriority);
    assert!(matches!(
        kept,
        Ok(ArbitrationOutcome::KeptExisting {
            ref winner_id,
            ..
        }) if winner_id == "b-high"
    ));

    let specific = sample_binding(
        "b-spec",
        MidiScope::FocusedControl,
        "f1",
        "mix",
        0,
        3,
        false,
    );
    let won = reg.register(specific, ConflictPolicy::PreferSpecificScope);
    assert!(matches!(
        won,
        Ok(ArbitrationOutcome::Registered {
            ref binding_id,
            ..
        }) if binding_id == "b-spec"
    ));
    assert_eq!(reg.len(), 1);
}

#[test]
fn takeover_modes_behave_accurately() {
    let jump = TakeoverConfig::default_for(TakeoverMode::Jump);
    let res_jump = evaluate_takeover(&jump, 0.2, 0.8, None, false);
    assert!(matches!(
        res_jump,
        Ok(TakeoverResult {
            next_value,
            engaged: true,
            applied: true,
        }) if (next_value - 0.8).abs() < 1e-6
    ));

    let pickup = TakeoverConfig::default_for(TakeoverMode::Pickup);
    let res_wait = evaluate_takeover(&pickup, 0.5, 0.2, Some(0.1), false);
    assert!(matches!(
        res_wait,
        Ok(TakeoverResult {
            next_value,
            engaged: false,
            applied: false,
        }) if (next_value - 0.5).abs() < 1e-6
    ));
    let res_cross = evaluate_takeover(&pickup, 0.5, 0.6, Some(0.4), false);
    assert!(matches!(
        res_cross,
        Ok(TakeoverResult {
            next_value,
            engaged: true,
            applied: true,
        }) if (next_value - 0.6).abs() < 1e-6
    ));

    let soft = TakeoverConfig::default_for(TakeoverMode::SoftTakeover);
    let res_soft = evaluate_takeover(&soft, 0.0, 1.0, None, false);
    assert!(matches!(
        res_soft,
        Ok(TakeoverResult {
            next_value,
            engaged: false,
            applied: true,
        }) if (next_value - 0.35).abs() < 1e-6
    ));

    let rel_signed = TakeoverConfig::default_for(TakeoverMode::RelativeSignedBit);
    let res_inc = evaluate_takeover(&rel_signed, 0.5, 2.0 / 127.0, None, false);
    assert!(matches!(
        res_inc,
        Ok(TakeoverResult {
            next_value,
            engaged: true,
            applied: true,
        }) if (next_value - (0.5 + 2.0 / 127.0)).abs() < 1e-6
    ));
    let res_dec = evaluate_takeover(&rel_signed, 0.5, 66.0 / 127.0, None, false);
    assert!(matches!(
        res_dec,
        Ok(TakeoverResult {
            next_value,
            engaged: true,
            applied: true,
        }) if (next_value - (0.5 - 2.0 / 127.0)).abs() < 1e-6
    ));

    let rel_twos = TakeoverConfig::default_for(TakeoverMode::RelativeTwosComplement);
    let res_twos_dec = evaluate_takeover(&rel_twos, 0.5, 126.0 / 127.0, None, false);
    assert!(matches!(
        res_twos_dec,
        Ok(TakeoverResult {
            next_value,
            engaged: true,
            applied: true,
        }) if (next_value - (0.5 - 2.0 / 127.0)).abs() < 1e-6
    ));

    let scaling = TakeoverConfig::default_for(TakeoverMode::Scaling);
    let res_scale = evaluate_takeover(&scaling, 0.5, 0.5, Some(0.0), false);
    assert!(matches!(
        res_scale,
        Ok(TakeoverResult {
            next_value,
            applied: true,
            ..
        }) if (next_value - 0.75).abs() < 1e-6
    ));
}

#[test]
fn remove_and_duplicate_binding_id_checks() {
    let mut reg = MidiLearnRegistry::new();
    let b = sample_binding("b1", MidiScope::Channel, "ch-1", "level", 0, 1, false);
    assert!(reg.register(b.clone(), ConflictPolicy::Reject).is_ok());

    let dup = reg.register(b, ConflictPolicy::Reject);
    assert!(matches!(
        dup,
        Err(ConflictSpecError::DuplicateBindingId { .. })
    ));

    assert!(reg.remove("b1").is_ok());
    assert!(reg.is_empty());

    let missing = reg.remove("b1");
    assert!(matches!(
        missing,
        Err(ConflictSpecError::BindingNotFound { .. })
    ));
}
