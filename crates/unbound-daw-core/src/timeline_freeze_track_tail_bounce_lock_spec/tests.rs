use super::{
    EditLockPolicy, FreezeError, FreezeState, LockPolicyPreset, SnapshotPluginState,
    TailBounceConfig, TailPluginDescriptor, TailPluginKind, TrackEditAction, TrackFreezeRegistry,
    compute_snapshot_checksum, compute_tail_duration_plan, ms_to_samples_ceil,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_plugins() -> Vec<TailPluginDescriptor> {
    vec![
        TailPluginDescriptor {
            plugin_id: 101,
            plugin_name: "大厅混响".to_string(),
            kind: TailPluginKind::Reverb,
            rt60_ms: 2_400,
            feedback_delay_ms: 0,
            max_decay_ms: 2_000,
            lookahead_ms: 10,
            bypassed: false,
        },
        TailPluginDescriptor {
            plugin_id: 102,
            plugin_name: "立体声延迟".to_string(),
            kind: TailPluginKind::Delay,
            rt60_ms: 0,
            feedback_delay_ms: 1_800,
            max_decay_ms: 1_500,
            lookahead_ms: 0,
            bypassed: false,
        },
        TailPluginDescriptor {
            plugin_id: 103,
            plugin_name: "已旁通超长混响".to_string(),
            kind: TailPluginKind::Convolution,
            rt60_ms: 20_000,
            feedback_delay_ms: 0,
            max_decay_ms: 20_000,
            lookahead_ms: 50,
            bypassed: true,
        },
    ]
}

fn sample_plugin_states() -> BTreeMap<u64, SnapshotPluginState> {
    let mut map = BTreeMap::new();
    map.insert(
        101,
        SnapshotPluginState {
            plugin_id: 101,
            slot_index: 0,
            bypassed: false,
            params_checksum: 0x1122_3344_5566_7788,
        },
    );
    map.insert(
        102,
        SnapshotPluginState {
            plugin_id: 102,
            slot_index: 1,
            bypassed: false,
            params_checksum: 0x8877_6655_4433_2211,
        },
    );
    map
}

fn sample_clips() -> BTreeSet<u64> {
    let mut set = BTreeSet::new();
    set.insert(1);
    set.insert(2);
    set
}

fn sample_lanes() -> BTreeSet<u64> {
    let mut set = BTreeSet::new();
    set.insert(10);
    set
}

#[test]
fn tail_duration_uses_longest_active_plugin_and_ignores_bypassed() {
    let config = TailBounceConfig::default();
    let plugins = sample_plugins();
    let plan = compute_tail_duration_plan(0, 48_000 * 10, &plugins, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.raw_tail_ms, 3_160);
        assert_eq!(p.tail_extension_ms, 3_160);
        assert!(!p.clamped_to_min);
        assert!(!p.clamped_to_max);
        assert!(p.contributing_plugins.contains(&101));
        assert!(p.contributing_plugins.contains(&102));
        assert!(!p.contributing_plugins.contains(&103));
        assert_eq!(
            p.bounce_end_sample,
            48_000 * 10 + ms_to_samples_ceil(3_160, 48_000).unwrap_or(0)
        );
    }
}

#[test]
fn tail_duration_clamps_to_min_and_max_bounds() {
    let config = TailBounceConfig {
        sample_rate_hz: 44_100,
        min_tail_ms: 500,
        max_tail_ms: 5_000,
        default_tail_ms: 100,
        safety_padding_ms: 50,
        silence_threshold_millidb: -72_000,
        rt60_multiplier_percent: 100,
    };

    let min_plan = compute_tail_duration_plan(100, 10_000, &[], &config);
    assert!(min_plan.is_ok());
    if let Ok(p) = min_plan {
        assert_eq!(p.tail_extension_ms, 500);
        assert!(p.clamped_to_min);
        assert!(!p.clamped_to_max);
    }

    let huge = vec![TailPluginDescriptor {
        plugin_id: 201,
        plugin_name: "无尽混响".to_string(),
        kind: TailPluginKind::Reverb,
        rt60_ms: 12_000,
        feedback_delay_ms: 0,
        max_decay_ms: 12_000,
        lookahead_ms: 20,
        bypassed: false,
    }];
    let max_plan = compute_tail_duration_plan(100, 10_000, &huge, &config);
    assert!(max_plan.is_ok());
    if let Ok(p) = max_plan {
        assert_eq!(p.tail_extension_ms, 5_000);
        assert!(!p.clamped_to_min);
        assert!(p.clamped_to_max);
    }
}

#[test]
fn tail_config_and_range_validation_errors_are_chinese() {
    let bad_sr = TailBounceConfig {
        sample_rate_hz: 0,
        ..TailBounceConfig::default()
    };
    let err = compute_tail_duration_plan(0, 100, &[], &bad_sr);
    assert!(matches!(err, Err(FreezeError::InvalidSampleRate { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let bad_range = compute_tail_duration_plan(500, 500, &[], &TailBounceConfig::default());
    assert!(matches!(
        bad_range,
        Err(FreezeError::InvalidContentRange { .. })
    ));
    if let Err(e) = bad_range {
        assert!(e.to_string().contains("区间无效"));
    }

    let bad_bounds = TailBounceConfig {
        min_tail_ms: 4_000,
        max_tail_ms: 1_000,
        ..TailBounceConfig::default()
    };
    assert!(matches!(
        bad_bounds.validate(),
        Err(FreezeError::InvalidTailBounds { .. })
    ));

    let bad_thresh = TailBounceConfig {
        silence_threshold_millidb: 0,
        ..TailBounceConfig::default()
    };
    assert!(matches!(
        bad_thresh.validate(),
        Err(FreezeError::InvalidSilenceThreshold { .. })
    ));
}

#[test]
fn ms_to_samples_ceil_rounds_up_accurately() {
    assert_eq!(ms_to_samples_ceil(1, 44_100), Ok(45));
    assert_eq!(ms_to_samples_ceil(1000, 48_000), Ok(48_000));
    assert_eq!(ms_to_samples_ceil(0, 96_000), Ok(0));
}

#[test]
fn full_freeze_lock_and_unfreeze_restore_lifecycle() {
    let mut registry = TrackFreezeRegistry::new();
    let clips = sample_clips();
    let lanes = sample_lanes();
    let plugins = sample_plugins();
    let plugin_states = sample_plugin_states();

    assert_eq!(
        registry.register_track(
            7,
            clips.clone(),
            lanes.clone(),
            plugins,
            plugin_states.clone()
        ),
        Ok(())
    );
    assert_eq!(
        registry.check_edit_allowed(7, TrackEditAction::SplitClip),
        Ok(())
    );

    let plan = registry.begin_freeze(
        7,
        0,
        48_000 * 4,
        &TailBounceConfig::default(),
        EditLockPolicy::from_preset(LockPolicyPreset::MixReady),
    );
    assert!(plan.is_ok());
    let bounce_end = match plan {
        Ok(p) => p.bounce_end_sample,
        Err(_) => 0,
    };

    assert!(matches!(
        registry.check_edit_allowed(7, TrackEditAction::AdjustFader),
        Err(FreezeError::EditBlockedByFreezeLock {
            state: FreezeState::BouncePending,
            ..
        })
    ));

    let snap = registry.commit_freeze(7, 9001, 0xdead_beef, bounce_end);
    assert!(snap.is_ok());
    assert_eq!(
        registry.track(7).map(|e| e.state),
        Some(FreezeState::FrozenLocked)
    );

    assert_eq!(
        registry.check_edit_allowed(7, TrackEditAction::AdjustFader),
        Ok(())
    );
    assert_eq!(
        registry.check_edit_allowed(7, TrackEditAction::ToggleMute),
        Ok(())
    );
    assert!(matches!(
        registry.check_edit_allowed(7, TrackEditAction::MoveClip),
        Err(FreezeError::EditBlockedByFreezeLock {
            state: FreezeState::FrozenLocked,
            action: TrackEditAction::MoveClip,
            ..
        })
    ));
    assert!(matches!(
        registry.check_edit_allowed(7, TrackEditAction::ModifyPluginChain),
        Err(FreezeError::EditBlockedByFreezeLock { .. })
    ));
    assert!(matches!(
        registry.check_edit_allowed(7, TrackEditAction::AdjustPostFreezeSend),
        Err(FreezeError::EditBlockedByFreezeLock { .. })
    ));

    assert!(matches!(
        registry.begin_unfreeze(7, 0xbad0),
        Err(FreezeError::StemChecksumMismatch { .. })
    ));

    let begin_ok = registry.begin_unfreeze(7, 0xdead_beef);
    assert!(begin_ok.is_ok());
    assert_eq!(
        registry.track(7).map(|e| e.state),
        Some(FreezeState::Unfreezing)
    );

    let mut wrong_clips = clips.clone();
    wrong_clips.insert(99);
    assert!(matches!(
        registry.commit_unfreeze(7, &plugin_states, &wrong_clips, &lanes),
        Err(FreezeError::UnfreezeRestoreMismatch { .. })
    ));

    assert_eq!(
        registry.commit_unfreeze(7, &plugin_states, &clips, &lanes),
        Ok(())
    );
    assert_eq!(
        registry.track(7).map(|e| e.state),
        Some(FreezeState::Unfrozen)
    );
    assert_eq!(
        registry.check_edit_allowed(7, TrackEditAction::ModifyPluginChain),
        Ok(())
    );
    assert_eq!(registry.audit_log().len(), 4);
}

#[test]
fn strict_and_post_freeze_trim_lock_policies() {
    let strict = EditLockPolicy::from_preset(LockPolicyPreset::StrictReadOnly);
    assert!(!strict.allows(TrackEditAction::AdjustFader));
    assert!(!strict.allows(TrackEditAction::ToggleMute));
    assert!(!strict.allows(TrackEditAction::RenameTrack));
    assert!(!strict.allows(TrackEditAction::AdjustPostFreezeSend));

    let trim = EditLockPolicy::from_preset(LockPolicyPreset::PostFreezeTrim);
    assert!(trim.allows(TrackEditAction::AdjustFader));
    assert!(trim.allows(TrackEditAction::AdjustPostFreezeSend));
    assert!(!trim.allows(TrackEditAction::EditAutomation));
    assert!(!trim.allows(TrackEditAction::ChangeRouting));
}

#[test]
fn freeze_failure_rollback_and_short_bounce_rejection() {
    let mut registry = TrackFreezeRegistry::new();
    assert_eq!(
        registry.register_track(
            3,
            sample_clips(),
            sample_lanes(),
            sample_plugins(),
            sample_plugin_states(),
        ),
        Ok(())
    );
    let plan = registry.begin_freeze(
        3,
        0,
        96_000,
        &TailBounceConfig::default(),
        EditLockPolicy::default(),
    );
    assert!(plan.is_ok());

    let short_res = registry.commit_freeze(3, 500, 0x1234, 96_001);
    assert!(matches!(
        short_res,
        Err(FreezeError::BounceRangeTooShort { .. })
    ));

    let rolled = registry.fail_freeze_and_rollback(3, "离线渲染取消");
    assert_eq!(rolled, Ok(FreezeState::Unfrozen));
    assert_eq!(
        registry.track(3).map(|e| e.state),
        Some(FreezeState::Unfrozen)
    );
    assert_eq!(
        registry.check_edit_allowed(3, TrackEditAction::InsertClip),
        Ok(())
    );
}

#[test]
fn abort_unfreeze_keeps_lock_and_fault_recovery_restores_safe_state() {
    let mut registry = TrackFreezeRegistry::new();
    assert_eq!(
        registry.register_track(
            9,
            sample_clips(),
            sample_lanes(),
            sample_plugins(),
            sample_plugin_states(),
        ),
        Ok(())
    );
    let plan = registry.begin_freeze(
        9,
        0,
        48_000,
        &TailBounceConfig::default(),
        EditLockPolicy::default(),
    );
    assert!(plan.is_ok());
    let end_sample = match plan {
        Ok(p) => p.bounce_end_sample,
        Err(_) => 0,
    };
    assert!(registry.commit_freeze(9, 700, 0xaaaa, end_sample).is_ok());
    assert!(registry.begin_unfreeze(9, 0xaaaa).is_ok());

    let aborted = registry.abort_unfreeze_to_locked(9, "用户取消解冻");
    assert_eq!(aborted, Ok(FreezeState::FrozenLocked));
    assert!(matches!(
        registry.check_edit_allowed(9, TrackEditAction::DeleteClip),
        Err(FreezeError::EditBlockedByFreezeLock { .. })
    ));

    assert_eq!(registry.mark_faulted(9, "磁盘瞬时错误"), Ok(()));
    assert_eq!(
        registry.track(9).map(|e| e.state),
        Some(FreezeState::Faulted)
    );
    assert_eq!(
        registry.recover_from_fault(9),
        Ok(FreezeState::FrozenLocked)
    );
}

#[test]
fn snapshot_checksum_is_deterministic_and_sensitive_to_changes() {
    let states = sample_plugin_states();
    let clips = sample_clips();
    let lanes = sample_lanes();
    let h1 = compute_snapshot_checksum(&states, &clips, &lanes);
    let h2 = compute_snapshot_checksum(&states, &clips, &lanes);
    assert_eq!(h1, h2);

    let mut modified_states = states.clone();
    if let Some(st) = modified_states.get_mut(&101) {
        st.bypassed = true;
    }
    let h3 = compute_snapshot_checksum(&modified_states, &clips, &lanes);
    assert_ne!(h1, h3);
}
