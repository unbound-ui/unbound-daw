use super::*;

fn make_key(port: u32, channel: u8, cc: u8) -> Result<MidiCcKey, BypassError> {
    MidiCcKey::new(
        DevicePortId(port),
        MidiChannel::new(channel)?,
        MidiCcNumber::new(cc)?,
        false,
    )
}

fn make_event(
    port: u32,
    channel: u8,
    cc: u8,
    value: u8,
    ts_us: u64,
) -> Result<MidiCcEvent, BypassError> {
    MidiCcEvent::new_u7(
        DevicePortId(port),
        MidiChannel::new(channel)?,
        MidiCcNumber::new(cc)?,
        value,
        ts_us,
    )
}

#[test]
fn test_validation_and_chinese_errors() -> Result<(), BypassError> {
    let bad_ch = MidiChannel::new(16);
    assert!(bad_ch.is_err());
    if let Err(err) = bad_ch {
        assert!(err.message_zh().contains("越界"));
    }

    let bad_cc = MidiCcNumber::new(128);
    assert!(bad_cc.is_err());
    if let Err(err) = bad_cc {
        assert!(err.message_zh().contains("合法范围"));
    }

    let bad_hires = MidiCcKey::new(
        DevicePortId(0),
        MidiChannel::new(0)?,
        MidiCcNumber::new(40)?,
        true,
    );
    assert!(bad_hires.is_err());

    let bad_latch = BypassTriggerMode::LatchValueRange {
        enter_min: 40,
        enter_max: 80,
        exit_min: 60,
        exit_max: 100,
    };
    assert!(bad_latch.validate().is_err());

    let mut reg = HostBypassLearnMapRegistry::new(RegistryConfig::default())?;
    let target = BypassTarget::PluginInstance(PluginInstanceId(1));
    reg.register_target(target, BypassState::Active, 0, 1000)?;
    let reserved_spec = CcBypassMappingSpec {
        label: "保留控制".to_string(),
        key: make_key(0, 0, 123)?,
        target,
        scope: BypassScope::Instance,
        trigger_mode: BypassTriggerMode::Momentary {
            active_high: true,
            threshold: 64,
        },
        polarity: BypassPolarity::Normal,
        priority: 10,
        consume_midi: true,
        echo_feedback: true,
        debounce_ms: 0,
    };
    let res = reg.add_mapping(reserved_spec, 1100);
    assert!(matches!(
        res,
        Err(BypassError::ReservedSystemCc { cc: 123 })
    ));
    Ok(())
}

#[test]
fn test_learn_lifecycle_filter_and_commit() -> Result<(), BypassError> {
    let mut reg = HostBypassLearnMapRegistry::new(RegistryConfig::default())?;
    let target = BypassTarget::PluginInstance(PluginInstanceId(42));
    reg.register_target(target, BypassState::Active, 64, 1000)?;

    let req = LearnSessionRequest {
        label: "压缩器旁路".to_string(),
        target,
        scope: BypassScope::Instance,
        mode: LearnMode::SingleShot,
        filter: LearnFilterRules {
            allowed_port: Some(DevicePortId(1)),
            allowed_channel: Some(MidiChannel::new(2)?),
            ignore_all_notes_off_group: true,
            ignore_bank_select: true,
            ignore_data_entry: true,
            min_delta: 20,
            min_events: 2,
        },
        trigger_mode: BypassTriggerMode::Toggle {
            trigger_threshold: 64,
            require_release: true,
            release_threshold: 16,
        },
        polarity: BypassPolarity::Normal,
        timeout_us: 5_000_000,
        priority: 100,
        consume_midi: true,
        echo_feedback: true,
        debounce_ms: 0,
    };
    let sid = reg.begin_learn(req, 1000)?;
    assert_eq!(reg.active_learn_session().map(|s| s.id), Some(sid));

    let wrong_port = reg.dispatch_cc_event(make_event(0, 2, 20, 100, 1200)?)?;
    assert!(!wrong_port.intercepted_by_learn);

    let first_ev = reg.dispatch_cc_event(make_event(1, 2, 20, 10, 1300)?)?;
    assert!(first_ev.intercepted_by_learn);
    assert_eq!(
        first_ev.learn_session_state,
        Some(LearnSessionState::Capturing)
    );

    let second_ev = reg.dispatch_cc_event(make_event(1, 2, 20, 90, 1400)?)?;
    assert!(second_ev.intercepted_by_learn);
    assert_eq!(
        second_ev.learn_session_state,
        Some(LearnSessionState::CandidateReady)
    );

    let mid = reg.commit_learn(1500)?;
    assert!(reg.get_mapping(mid).is_some());
    assert_eq!(reg.find_by_target(target).len(), 1);
    Ok(())
}

#[test]
fn test_learn_timeout_and_cancel() -> Result<(), BypassError> {
    let mut reg = HostBypassLearnMapRegistry::new(RegistryConfig::default())?;
    let target = BypassTarget::Track(TrackId(7));
    reg.register_target(target, BypassState::Active, 0, 1000)?;

    let req = LearnSessionRequest {
        label: "轨道旁路".to_string(),
        target,
        scope: BypassScope::TrackAllPlugins,
        mode: LearnMode::SingleShot,
        filter: LearnFilterRules::default(),
        trigger_mode: BypassTriggerMode::Momentary {
            active_high: true,
            threshold: 64,
        },
        polarity: BypassPolarity::Normal,
        timeout_us: 1000,
        priority: 1,
        consume_midi: true,
        echo_feedback: false,
        debounce_ms: 0,
    };
    reg.begin_learn(req.clone(), 1000)?;
    let state = reg.tick_learn_timeout(2000);
    assert_eq!(state, Some(LearnSessionState::TimedOut));

    reg.begin_learn(req, 3000)?;
    reg.cancel_learn(3500)?;
    assert_eq!(
        reg.active_learn_session().map(|s| s.state),
        Some(LearnSessionState::Cancelled)
    );
    Ok(())
}

#[test]
fn test_trigger_modes_and_debounce() -> Result<(), BypassError> {
    let mut reg = HostBypassLearnMapRegistry::new(RegistryConfig::default())?;
    let t_mom = BypassTarget::PluginInstance(PluginInstanceId(1));
    let t_tog = BypassTarget::PluginInstance(PluginInstanceId(2));
    let t_lat = BypassTarget::PluginInstance(PluginInstanceId(3));
    let t_rel = BypassTarget::PluginInstance(PluginInstanceId(4));
    reg.register_target(t_mom, BypassState::Active, 0, 0)?;
    reg.register_target(t_tog, BypassState::Active, 0, 0)?;
    reg.register_target(t_lat, BypassState::Active, 0, 0)?;
    reg.register_target(t_rel, BypassState::Active, 0, 0)?;

    reg.add_mapping(
        CcBypassMappingSpec {
            label: "瞬时".to_string(),
            key: make_key(0, 0, 10)?,
            target: t_mom,
            scope: BypassScope::Instance,
            trigger_mode: BypassTriggerMode::Momentary {
                active_high: true,
                threshold: 64,
            },
            polarity: BypassPolarity::Normal,
            priority: 10,
            consume_midi: true,
            echo_feedback: true,
            debounce_ms: 50,
        },
        100,
    )?;
    reg.add_mapping(
        CcBypassMappingSpec {
            label: "切换".to_string(),
            key: make_key(0, 0, 11)?,
            target: t_tog,
            scope: BypassScope::Instance,
            trigger_mode: BypassTriggerMode::Toggle {
                trigger_threshold: 64,
                require_release: true,
                release_threshold: 16,
            },
            polarity: BypassPolarity::Normal,
            priority: 10,
            consume_midi: false,
            echo_feedback: true,
            debounce_ms: 0,
        },
        100,
    )?;
    reg.add_mapping(
        CcBypassMappingSpec {
            label: "锁存".to_string(),
            key: make_key(0, 0, 12)?,
            target: t_lat,
            scope: BypassScope::Instance,
            trigger_mode: BypassTriggerMode::LatchValueRange {
                enter_min: 100,
                enter_max: 127,
                exit_min: 0,
                exit_max: 20,
            },
            polarity: BypassPolarity::Normal,
            priority: 10,
            consume_midi: true,
            echo_feedback: false,
            debounce_ms: 0,
        },
        100,
    )?;
    reg.add_mapping(
        CcBypassMappingSpec {
            label: "编码器".to_string(),
            key: make_key(0, 0, 13)?,
            target: t_rel,
            scope: BypassScope::Instance,
            trigger_mode: BypassTriggerMode::RelativeEncoder {
                positive_bypasses: true,
                deadzone: 1,
            },
            polarity: BypassPolarity::Normal,
            priority: 10,
            consume_midi: true,
            echo_feedback: true,
            debounce_ms: 0,
        },
        100,
    )?;

    let r1 = reg.dispatch_cc_event(make_event(0, 0, 10, 127, 10_000)?)?;
    assert!(!r1.passthrough_midi);
    assert_eq!(
        reg.get_target_state(t_mom).map(|s| s.state),
        Some(BypassState::Bypassed)
    );
    let r1_debounced = reg.dispatch_cc_event(make_event(0, 0, 10, 0, 20_000)?)?;
    assert!(r1_debounced.actions.is_empty());
    assert_eq!(r1_debounced.ignored.len(), 1);
    let r1_after = reg.dispatch_cc_event(make_event(0, 0, 10, 0, 70_000)?)?;
    assert_eq!(r1_after.actions.len(), 1);
    assert_eq!(
        reg.get_target_state(t_mom).map(|s| s.state),
        Some(BypassState::Active)
    );

    let r2 = reg.dispatch_cc_event(make_event(0, 0, 11, 127, 80_000)?)?;
    assert!(r2.passthrough_midi);
    assert_eq!(
        reg.get_target_state(t_tog).map(|s| s.state),
        Some(BypassState::Bypassed)
    );
    let r2_hold = reg.dispatch_cc_event(make_event(0, 0, 11, 127, 81_000)?)?;
    assert!(r2_hold.actions.is_empty());
    let _ = reg.dispatch_cc_event(make_event(0, 0, 11, 0, 82_000)?)?;
    let _ = reg.dispatch_cc_event(make_event(0, 0, 11, 127, 83_000)?)?;
    assert_eq!(
        reg.get_target_state(t_tog).map(|s| s.state),
        Some(BypassState::Active)
    );

    let _ = reg.dispatch_cc_event(make_event(0, 0, 12, 110, 84_000)?)?;
    assert_eq!(
        reg.get_target_state(t_lat).map(|s| s.state),
        Some(BypassState::Bypassed)
    );
    let _ = reg.dispatch_cc_event(make_event(0, 0, 12, 50, 85_000)?)?;
    assert_eq!(
        reg.get_target_state(t_lat).map(|s| s.state),
        Some(BypassState::Bypassed)
    );
    let _ = reg.dispatch_cc_event(make_event(0, 0, 12, 10, 86_000)?)?;
    assert_eq!(
        reg.get_target_state(t_lat).map(|s| s.state),
        Some(BypassState::Active)
    );

    let _ = reg.dispatch_cc_event(make_event(0, 0, 13, 3, 87_000)?)?;
    assert_eq!(
        reg.get_target_state(t_rel).map(|s| s.state),
        Some(BypassState::Bypassed)
    );
    let _ = reg.dispatch_cc_event(make_event(0, 0, 13, 125, 88_000)?)?;
    assert_eq!(
        reg.get_target_state(t_rel).map(|s| s.state),
        Some(BypassState::Active)
    );

    Ok(())
}

#[test]
fn test_conflict_policies_lock_and_rollback() -> Result<(), BypassError> {
    let mut reg = HostBypassLearnMapRegistry::new(RegistryConfig {
        conflict_policy: BypassConflictPolicy::PriorityOverride,
        ..RegistryConfig::default()
    })?;
    let t1 = BypassTarget::PluginInstance(PluginInstanceId(10));
    let t2 = BypassTarget::PluginInstance(PluginInstanceId(20));
    reg.register_target(t1, BypassState::Active, 0, 0)?;
    reg.register_target(t2, BypassState::Active, 0, 0)?;

    let key = make_key(0, 0, 21)?;
    let m1 = reg.add_mapping(
        CcBypassMappingSpec {
            label: "低优".to_string(),
            key,
            target: t1,
            scope: BypassScope::Instance,
            trigger_mode: BypassTriggerMode::Momentary {
                active_high: true,
                threshold: 64,
            },
            polarity: BypassPolarity::Normal,
            priority: 10,
            consume_midi: true,
            echo_feedback: true,
            debounce_ms: 0,
        },
        10,
    )?;
    let _m2 = reg.add_mapping(
        CcBypassMappingSpec {
            label: "高优".to_string(),
            key,
            target: t2,
            scope: BypassScope::Instance,
            trigger_mode: BypassTriggerMode::Momentary {
                active_high: true,
                threshold: 64,
            },
            polarity: BypassPolarity::Normal,
            priority: 50,
            consume_midi: true,
            echo_feedback: true,
            debounce_ms: 0,
        },
        20,
    )?;

    let res = reg.dispatch_cc_event(make_event(0, 0, 21, 127, 1000)?)?;
    assert_eq!(res.actions.len(), 1);
    assert_eq!(res.actions[0].target, t2);
    assert_eq!(
        reg.get_target_state(t1).map(|s| s.state),
        Some(BypassState::Active)
    );
    assert_eq!(
        reg.get_target_state(t2).map(|s| s.state),
        Some(BypassState::Bypassed)
    );

    reg.set_mapping_locked(m1, true, 1100)?;
    assert!(matches!(
        reg.remove_mapping(m1, 1200),
        Err(BypassError::MappingLocked { id }) if id == m1
    ));

    reg.rollback_last_mapping_change(1300)?;
    assert_eq!(reg.list_mappings().len(), 1);
    Ok(())
}

#[test]
fn test_snapshot_roundtrip_tamper_and_audit() -> Result<(), BypassError> {
    let mut reg = HostBypassLearnMapRegistry::new(RegistryConfig::default())?;
    let target = BypassTarget::GlobalHost;
    reg.register_target(target, BypassState::Active, 128, 100)?;
    reg.add_mapping(
        CcBypassMappingSpec {
            label: "全局旁路".to_string(),
            key: make_key(2, 1, 70)?,
            target,
            scope: BypassScope::GlobalHostBypass,
            trigger_mode: BypassTriggerMode::Momentary {
                active_high: true,
                threshold: 64,
            },
            polarity: BypassPolarity::Normal,
            priority: 99,
            consume_midi: true,
            echo_feedback: true,
            debounce_ms: 10,
        },
        200,
    )?;
    let _ = reg.dispatch_cc_event(make_event(2, 1, 70, 127, 1000)?)?;

    let frames = reg.build_feedback_frames();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].value, 127);

    let report = reg.audit();
    assert_eq!(report.total_mappings, 1);
    assert_eq!(report.bypassed_targets, 1);
    assert_eq!(report.health_score_bps, 10_000);
    assert!(report.summary_zh.contains("健康度"));

    let snap = reg.export_snapshot();
    let mut tampered = snap.clone();
    tampered.checksum ^= 1;
    let mut reg2 = HostBypassLearnMapRegistry::new(RegistryConfig::default())?;
    assert!(matches!(
        reg2.import_snapshot(tampered, 2000),
        Err(BypassError::SnapshotChecksumMismatch { .. })
    ));

    reg2.import_snapshot(snap, 2100)?;
    assert_eq!(
        reg2.get_target_state(target).map(|s| s.state),
        Some(BypassState::Bypassed)
    );
    assert_eq!(reg2.audit().checksum, report.checksum);
    Ok(())
}
