use super::*;

fn sample_target(track_id: u64, plugin_id: u64, param_id: u64, name: &str) -> PluginTarget {
    PluginTarget {
        track_id,
        plugin_id,
        param_id,
        param_name: name.to_string(),
        is_automatable: true,
        is_locked: false,
    }
}

fn sample_binding(
    device: MidiDeviceFilter,
    channel: MidiChannelFilter,
    control: MidiControlKind,
    target: PluginTarget,
    scope: BindingScope,
    priority: u16,
) -> MidiBinding {
    MidiBinding {
        binding_id: 0,
        source: MidiSourceKey {
            device,
            channel,
            control,
        },
        target,
        scope,
        pickup_mode: ValuePickupMode::Jump,
        curve: ResponseCurve::Linear,
        range: BindingRange::full(),
        priority,
        revision: 0,
        enabled: true,
    }
}

#[test]
fn strict_rejects_exact_omni_wildcard_and_14bit_conflicts() {
    let mut reg = match MidiLearnRegistry::new(ArbitrationConfig::strict()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let b1 = sample_binding(
        MidiDeviceFilter::DeviceId("ctrl-a".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(74),
        sample_target(1, 10, 100, "Cutoff"),
        BindingScope::Global,
        10,
    );
    assert!(reg.register_binding(b1).is_ok());

    let b_exact = sample_binding(
        MidiDeviceFilter::DeviceId("ctrl-a".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(74),
        sample_target(1, 10, 101, "Resonance"),
        BindingScope::Global,
        10,
    );
    assert!(matches!(
        reg.register_binding(b_exact),
        Err(MidiLearnError::ConflictRejected { .. })
    ));

    let b_omni = sample_binding(
        MidiDeviceFilter::DeviceId("ctrl-a".to_string()),
        MidiChannelFilter::Omni,
        MidiControlKind::Cc(74),
        sample_target(1, 10, 102, "Drive"),
        BindingScope::Global,
        10,
    );
    let omni_conflicts = reg.detect_conflicts_for(&b_omni);
    assert!(
        omni_conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::OmniChannelOverlap)
    );

    let b_wildcard = sample_binding(
        MidiDeviceFilter::AnyDevice,
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(74),
        sample_target(1, 10, 103, "Mix"),
        BindingScope::Global,
        10,
    );
    let wild_conflicts = reg.detect_conflicts_for(&b_wildcard);
    assert!(
        wild_conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::DeviceWildcardOverlap)
    );

    let b_7bit = sample_binding(
        MidiDeviceFilter::DeviceId("ctrl-a".to_string()),
        MidiChannelFilter::Channel(1),
        MidiControlKind::Cc(1),
        sample_target(1, 10, 104, "ModWheel"),
        BindingScope::Global,
        10,
    );
    assert!(reg.register_binding(b_7bit).is_ok());

    let b_14bit = sample_binding(
        MidiDeviceFilter::DeviceId("ctrl-a".to_string()),
        MidiChannelFilter::Channel(1),
        MidiControlKind::Cc14Bit { msb: 1, lsb: 33 },
        sample_target(1, 10, 105, "ModWheel14"),
        BindingScope::Global,
        10,
    );
    let cc14_conflicts = reg.detect_conflicts_for(&b_14bit);
    assert!(
        cc14_conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::Cc14BitOverlap)
    );
}

#[test]
fn overwrite_and_snapshot_rollback_restore_previous_binding() {
    let cfg = ArbitrationConfig {
        policy: ConflictResolutionPolicy::OverwriteExisting,
        allow_reserved_system_cc: false,
        allow_multi_source_per_target: false,
        max_targets_per_source: 4,
        max_snapshots: 8,
    };
    let mut reg = match MidiLearnRegistry::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let b1 = sample_binding(
        MidiDeviceFilter::DeviceId("pad-1".to_string()),
        MidiChannelFilter::Channel(2),
        MidiControlKind::Cc(20),
        sample_target(1, 20, 200, "Gain"),
        BindingScope::Global,
        5,
    );
    let id1 = match reg.register_binding(b1) {
        Ok(ArbitrationOutcome::Registered { binding_id, .. }) => binding_id,
        other => {
            assert!(false, "预期注册成功：{other:?}");
            return;
        }
    };

    let b2 = sample_binding(
        MidiDeviceFilter::DeviceId("pad-1".to_string()),
        MidiChannelFilter::Channel(2),
        MidiControlKind::Cc(20),
        sample_target(2, 21, 201, "Pan"),
        BindingScope::Global,
        5,
    );
    let displaced = match reg.register_binding(b2) {
        Ok(ArbitrationOutcome::Registered { displaced_ids, .. }) => displaced_ids,
        other => {
            assert!(false, "预期覆盖成功：{other:?}");
            return;
        }
    };
    assert!(displaced.contains(&id1));
    assert!(reg.get_binding(id1).is_none());
    assert_eq!(reg.len(), 1);

    let snap_id = match reg.snapshots().keys().next().copied() {
        Some(id) => id,
        None => {
            assert!(false, "预期已自动创建回滚快照");
            return;
        }
    };
    assert!(reg.restore_snapshot(snap_id).is_ok());
    assert!(reg.get_binding(id1).is_some());
    assert_eq!(reg.len(), 1);
}

#[test]
fn scope_priority_override_and_shared_multi_target_arbitration() {
    let cfg = ArbitrationConfig {
        policy: ConflictResolutionPolicy::ScopePriorityOverride {
            prefer_newest_on_tie: false,
        },
        allow_reserved_system_cc: false,
        allow_multi_source_per_target: false,
        max_targets_per_source: 4,
        max_snapshots: 8,
    };
    let mut reg = match MidiLearnRegistry::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let track_binding = sample_binding(
        MidiDeviceFilter::DeviceId("keys".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(11),
        sample_target(3, 30, 300, "Expression"),
        BindingScope::Track { track_id: 3 },
        10,
    );
    let track_id = match reg.register_binding(track_binding) {
        Ok(ArbitrationOutcome::Registered { binding_id, .. }) => binding_id,
        other => {
            assert!(false, "预期轨道级绑定成功：{other:?}");
            return;
        }
    };

    let global_binding = sample_binding(
        MidiDeviceFilter::DeviceId("keys".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(11),
        sample_target(1, 10, 100, "MasterExpr"),
        BindingScope::Global,
        100,
    );
    assert!(matches!(
        reg.register_binding(global_binding),
        Ok(ArbitrationOutcome::KeptExisting { .. })
    ));
    assert!(reg.get_binding(track_id).is_some());

    let plugin_binding = sample_binding(
        MidiDeviceFilter::DeviceId("keys".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(11),
        sample_target(3, 30, 301, "FilterEnv"),
        BindingScope::PluginInstance { plugin_id: 30 },
        1,
    );
    assert!(matches!(
        reg.register_binding(plugin_binding),
        Ok(ArbitrationOutcome::Registered {
            displaced_ids,
            ..
        }) if displaced_ids.contains(&track_id)
    ));

    let shared_cfg = ArbitrationConfig {
        policy: ConflictResolutionPolicy::AllowSharedMultiTarget,
        allow_reserved_system_cc: false,
        allow_multi_source_per_target: false,
        max_targets_per_source: 2,
        max_snapshots: 4,
    };
    let mut shared_reg = match MidiLearnRegistry::new(shared_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let s1 = sample_binding(
        MidiDeviceFilter::DeviceId("knob".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(7),
        sample_target(1, 1, 1, "VolA"),
        BindingScope::Global,
        1,
    );
    let s2 = sample_binding(
        MidiDeviceFilter::DeviceId("knob".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(7),
        sample_target(1, 2, 2, "VolB"),
        BindingScope::Global,
        1,
    );
    let s3 = sample_binding(
        MidiDeviceFilter::DeviceId("knob".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(7),
        sample_target(1, 3, 3, "VolC"),
        BindingScope::Global,
        1,
    );
    assert!(shared_reg.register_binding(s1).is_ok());
    assert!(matches!(
        shared_reg.register_binding(s2),
        Ok(ArbitrationOutcome::Registered {
            shared_with_ids,
            ..
        }) if shared_with_ids.len() == 1
    ));
    assert!(matches!(
        shared_reg.register_binding(s3),
        Err(MidiLearnError::TargetLimitExceeded { max_targets: 2 })
    ));
}

#[test]
fn learn_session_filters_jitter_handles_timeout_and_commits() {
    let mut session = match MidiLearnSession::new(LearnSessionConfig {
        timeout_ms: 500,
        min_delta: 0.05,
        required_hits: 2,
        continuous_mode: false,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "会话初始化失败：{e}");
            return;
        }
    };
    let mut reg = match MidiLearnRegistry::new(ArbitrationConfig::strict()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "注册表初始化失败：{e}");
            return;
        }
    };
    let target = sample_target(5, 50, 500, "Attack");
    assert!(session.arm(target, 100).is_ok());

    let ev1 = IncomingMidiEvent {
        device_id: "fader-bank".to_string(),
        channel: 4,
        control: MidiControlKind::Cc(16),
        value_norm: 0.20,
        timestamp_ms: 150,
    };
    assert_eq!(session.feed_event(&ev1), Ok(false));

    let ev_jitter = IncomingMidiEvent {
        device_id: "fader-bank".to_string(),
        channel: 4,
        control: MidiControlKind::Cc(16),
        value_norm: 0.22,
        timestamp_ms: 200,
    };
    assert_eq!(session.feed_event(&ev_jitter), Ok(false));

    let ev2 = IncomingMidiEvent {
        device_id: "fader-bank".to_string(),
        channel: 4,
        control: MidiControlKind::Cc(16),
        value_norm: 0.45,
        timestamp_ms: 250,
    };
    assert_eq!(session.feed_event(&ev2), Ok(true));

    assert!(
        session
            .commit_into(
                &mut reg,
                BindingScope::PluginInstance { plugin_id: 50 },
                ValuePickupMode::PickupTakeover,
                ResponseCurve::Exponential,
                BindingRange {
                    min_norm: 0.1,
                    max_norm: 0.9,
                    inverted: false,
                    deadzone: 0.05,
                },
                20,
            )
            .is_ok()
    );
    assert!(matches!(session.state(), LearnSessionState::Idle));

    let eval = reg.evaluate_event(&ev2, Some(5), Some(50));
    match eval {
        Ok(list) => {
            assert_eq!(list.len(), 1);
            assert!(list[0].normalized_value >= 0.1 && list[0].normalized_value <= 0.9);
        }
        Err(e) => assert!(false, "事件评估失败：{e}"),
    }

    assert!(
        session
            .arm(sample_target(6, 60, 600, "Release"), 1000)
            .is_ok()
    );
    assert!(session.poll_timeout(1600));
    assert!(matches!(
        session.state(),
        LearnSessionState::TimedOut { .. }
    ));
}

#[test]
fn validation_reserved_cc_fingerprint_and_chinese_errors() {
    let mut reg = match MidiLearnRegistry::new(ArbitrationConfig::strict()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let reserved = sample_binding(
        MidiDeviceFilter::DeviceId("piano".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(64),
        sample_target(1, 1, 1, "Sustain"),
        BindingScope::Global,
        1,
    );
    let err = reg.register_binding(reserved);
    assert!(matches!(err, Err(MidiLearnError::ReservedSystemCc(64))));
    if let Err(e) = err {
        assert!(e.to_string().contains("系统保留控制器"));
    }

    let locked = PluginTarget {
        is_locked: true,
        ..sample_target(1, 1, 2, "LockedParam")
    };
    assert!(matches!(
        locked.validate(),
        Err(MidiLearnError::LockedTarget(_))
    ));

    let bad_range = BindingRange {
        min_norm: 0.8,
        max_norm: 0.2,
        inverted: false,
        deadzone: 0.0,
    };
    assert!(matches!(
        bad_range.validate(),
        Err(MidiLearnError::InvalidRange { .. })
    ));

    let bad_14bit = MidiControlKind::Cc14Bit { msb: 10, lsb: 40 };
    assert!(matches!(
        bad_14bit.validate(),
        Err(MidiLearnError::InvalidFourteenBitPair { msb: 10, lsb: 40 })
    ));

    let fp1 = reg.fnv1a_fingerprint();
    let ok_binding = sample_binding(
        MidiDeviceFilter::DeviceId("piano".to_string()),
        MidiChannelFilter::Channel(0),
        MidiControlKind::Cc(71),
        sample_target(1, 1, 3, "Timbre"),
        BindingScope::Project,
        10,
    );
    assert!(reg.register_binding(ok_binding).is_ok());
    let fp2 = reg.fnv1a_fingerprint();
    assert!(fp1.starts_with("midi-learn-v1:"));
    assert!(fp2.starts_with("midi-learn-v1:"));
    assert_ne!(fp1, fp2);
}
