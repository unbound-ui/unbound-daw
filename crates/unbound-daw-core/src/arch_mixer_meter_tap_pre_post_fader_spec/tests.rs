use super::{
    ClipHoldPolicy, MeterSampleFrame, MeterTapPoint, MeterTapRegistry, MeterTapSwitchError,
};

fn build_registry(policy: ClipHoldPolicy) -> Result<MeterTapRegistry, MeterTapSwitchError> {
    MeterTapRegistry::new(MeterTapPoint::PostFader, 0.0, policy)
}

#[test]
fn tap_point_ordering_and_scope_flags() {
    let all = MeterTapPoint::all();
    assert_eq!(all.len(), 5);
    assert_eq!(all[0], MeterTapPoint::Input);
    assert_eq!(all[1], MeterTapPoint::PreFx);
    assert_eq!(all[2], MeterTapPoint::PreFader);
    assert_eq!(all[3], MeterTapPoint::PostFader);
    assert_eq!(all[4], MeterTapPoint::PostPan);

    for index in 0..all.len() {
        assert_eq!(all[index].stage_order() as usize, index);
        assert!(!all[index].label_zh().is_empty());
    }

    assert!(!MeterTapPoint::Input.is_fx_affected());
    assert!(!MeterTapPoint::PreFx.is_fx_affected());
    assert!(MeterTapPoint::PreFader.is_fx_affected());
    assert!(MeterTapPoint::PostFader.is_fx_affected());
    assert!(MeterTapPoint::PostPan.is_fx_affected());

    assert!(!MeterTapPoint::PreFader.is_fader_affected());
    assert!(MeterTapPoint::PostFader.is_fader_affected());
    assert!(MeterTapPoint::PostPan.is_fader_affected());

    assert!(!MeterTapPoint::PostFader.is_pan_affected());
    assert!(MeterTapPoint::PostPan.is_pan_affected());
}

#[test]
fn registry_validation_rejects_invalid_params_with_chinese_messages() {
    let err_nan = MeterTapRegistry::new(MeterTapPoint::Input, f64::NAN, ClipHoldPolicy::ManualOnly);
    assert_eq!(err_nan.err(), Some(MeterTapSwitchError::InvalidThresholdDb));
    assert_eq!(
        MeterTapSwitchError::InvalidThresholdDb.message_zh(),
        "削波阈值无效，须为有限数值且介于 -60.0 与 24.0 分贝之间"
    );

    let err_hold = MeterTapRegistry::new(
        MeterTapPoint::Input,
        0.0,
        ClipHoldPolicy::AutoDecay { hold_ms: 50 },
    );
    assert_eq!(
        err_hold.err(),
        Some(MeterTapSwitchError::InvalidHoldDurationMs)
    );
    assert_eq!(
        MeterTapSwitchError::InvalidHoldDurationMs.message_zh(),
        "削波保持时长无效，须介于 100 与 60000 毫秒之间"
    );
}

#[test]
fn switch_tap_resets_clip_when_configured() -> Result<(), MeterTapSwitchError> {
    let mut reg = build_registry(ClipHoldPolicy::ManualOnly)?;
    reg.register_channel("ch_vocal", Some(MeterTapPoint::PreFader), true)?;

    let clip = reg.ingest_sample(
        "ch_vocal",
        MeterSampleFrame {
            left_db: 0.5,
            right_db: -3.2,
            elapsed_ms: 10,
        },
    )?;
    assert!(clip.latched_left);
    assert!(!clip.latched_right);
    assert_eq!(clip.clip_count_left, 1);
    assert_eq!(reg.clipped_channels().len(), 1);

    let report = reg.switch_tap("ch_vocal", MeterTapPoint::PostPan)?;
    assert_eq!(report.from_tap, MeterTapPoint::PreFader);
    assert_eq!(report.to_tap, MeterTapPoint::PostPan);
    assert!(report.clip_was_reset);
    assert!(!report.fx_scope_changed);
    assert!(report.fader_scope_changed);
    assert!(report.pan_scope_changed);

    assert!(reg.clipped_channels().is_empty());
    let state = reg.channel("ch_vocal");
    assert!(state.is_some());
    if let Some(ch) = state {
        assert_eq!(ch.active_tap, MeterTapPoint::PostPan);
        assert_eq!(ch.previous_tap, Some(MeterTapPoint::PreFader));
        assert_eq!(ch.switch_count, 1);
        assert_eq!(ch.total_reset_count, 1);
        assert!(!ch.clip_state.is_any_latched());
    }
    reg.audit_invariants()?;
    Ok(())
}

#[test]
fn switch_tap_preserves_clip_when_reset_disabled() -> Result<(), MeterTapSwitchError> {
    let mut reg = build_registry(ClipHoldPolicy::ManualOnly)?;
    reg.register_channel("ch_bass", Some(MeterTapPoint::Input), false)?;
    reg.ingest_sample(
        "ch_bass",
        MeterSampleFrame {
            left_db: -1.0,
            right_db: 1.2,
            elapsed_ms: 5,
        },
    )?;

    let report = reg.switch_tap("ch_bass", MeterTapPoint::PreFx)?;
    assert!(!report.clip_was_reset);
    assert!(!report.fx_scope_changed);
    assert!(!report.fader_scope_changed);
    assert!(!report.pan_scope_changed);
    assert!(reg.clipped_channels().contains("ch_bass"));

    reg.reset_channel_clip("ch_bass")?;
    assert!(reg.clipped_channels().is_empty());
    Ok(())
}

#[test]
fn auto_decay_policy_holds_and_resets_clip_after_duration() -> Result<(), MeterTapSwitchError> {
    let mut reg = build_registry(ClipHoldPolicy::AutoDecay { hold_ms: 1500 })?;
    reg.register_channel("ch_drum", Some(MeterTapPoint::PostFader), true)?;

    let s1 = reg.ingest_sample(
        "ch_drum",
        MeterSampleFrame {
            left_db: 0.2,
            right_db: 0.4,
            elapsed_ms: 20,
        },
    )?;
    assert!(s1.is_any_latched());
    assert_eq!(s1.hold_remaining_ms, 1500);

    let s2 = reg.ingest_sample(
        "ch_drum",
        MeterSampleFrame {
            left_db: -6.0,
            right_db: -8.0,
            elapsed_ms: 600,
        },
    )?;
    assert!(s2.is_any_latched());
    assert_eq!(s2.hold_remaining_ms, 900);

    let s3 = reg.ingest_sample(
        "ch_drum",
        MeterSampleFrame {
            left_db: -12.0,
            right_db: -12.0,
            elapsed_ms: 900,
        },
    )?;
    assert!(!s3.is_any_latched());
    assert_eq!(s3.hold_remaining_ms, 0);
    reg.audit_invariants()?;
    Ok(())
}

#[test]
fn transport_play_resets_only_matching_policy_channels() -> Result<(), MeterTapSwitchError> {
    let mut reg = build_registry(ClipHoldPolicy::TransportPlayReset)?;
    reg.register_channel("ch_auto", None, true)?;
    reg.register_channel("ch_manual", None, true)?;
    reg.set_hold_policy("ch_manual", ClipHoldPolicy::ManualOnly)?;

    let hot = MeterSampleFrame {
        left_db: 0.1,
        right_db: -2.0,
        elapsed_ms: 5,
    };
    reg.ingest_sample("ch_auto", hot)?;
    reg.ingest_sample("ch_manual", hot)?;

    assert_eq!(reg.notify_transport_play(), 1);
    assert!(!reg.clipped_channels().contains("ch_auto"));
    assert!(reg.clipped_channels().contains("ch_manual"));

    assert_eq!(reg.reset_all_clips(), 2);
    assert!(reg.clipped_channels().is_empty());
    Ok(())
}

#[test]
fn calibration_lock_and_batch_switch_report() -> Result<(), MeterTapSwitchError> {
    let mut reg = build_registry(ClipHoldPolicy::ManualOnly)?;
    reg.register_channel("ch_1", Some(MeterTapPoint::Input), true)?;
    reg.register_channel("ch_2", Some(MeterTapPoint::PreFader), true)?;
    reg.register_channel("ch_3", Some(MeterTapPoint::PreFx), true)?;
    reg.set_calibration_lock("ch_2", true)?;

    let locked_err = reg.switch_tap("ch_2", MeterTapPoint::PostPan);
    assert_eq!(
        locked_err.err(),
        Some(MeterTapSwitchError::TapLockedDuringCalibration)
    );

    let batch = reg.switch_all_taps(MeterTapPoint::PreFx);
    assert_eq!(batch.switched.len(), 1);
    assert!(batch.skipped_same_tap.contains("ch_3"));
    assert!(batch.blocked_locked.contains("ch_2"));

    let dist = reg.tap_distribution();
    assert_eq!(dist.get(&MeterTapPoint::PreFx), Some(&2));
    assert_eq!(dist.get(&MeterTapPoint::PreFader), Some(&1));
    assert_eq!(reg.channels_at_tap(MeterTapPoint::PreFx).len(), 2);

    reg.set_calibration_lock("ch_2", false)?;
    reg.switch_tap("ch_2", MeterTapPoint::PostPan)?;
    reg.audit_invariants()?;
    Ok(())
}

#[test]
fn invalid_channel_and_sample_errors() -> Result<(), MeterTapSwitchError> {
    let mut reg = build_registry(ClipHoldPolicy::ManualOnly)?;
    assert_eq!(
        reg.register_channel("   ", None, true).err(),
        Some(MeterTapSwitchError::EmptyChannelId)
    );
    reg.register_channel("ch_main", None, true)?;
    assert_eq!(
        reg.register_channel("ch_main", None, true).err(),
        Some(MeterTapSwitchError::DuplicateChannelId)
    );
    assert_eq!(
        reg.switch_tap("ch_main", MeterTapPoint::PostFader).err(),
        Some(MeterTapSwitchError::SameTapPoint)
    );
    assert_eq!(
        reg.switch_tap("ch_missing", MeterTapPoint::Input).err(),
        Some(MeterTapSwitchError::ChannelNotFound)
    );
    assert_eq!(
        reg.ingest_sample(
            "ch_main",
            MeterSampleFrame {
                left_db: -200.0,
                right_db: -10.0,
                elapsed_ms: 1,
            },
        )
        .err(),
        Some(MeterTapSwitchError::InvalidSampleLevelDb)
    );
    assert_eq!(
        reg.set_clip_threshold("ch_main", 30.0).err(),
        Some(MeterTapSwitchError::InvalidThresholdDb)
    );
    Ok(())
}
