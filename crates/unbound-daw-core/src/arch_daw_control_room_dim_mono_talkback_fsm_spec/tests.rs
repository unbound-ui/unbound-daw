use super::*;

fn setup_default_fsm() -> Result<ControlRoomFsm, ControlRoomError> {
    let mut fsm = ControlRoomFsm::new(ControlRoomConfig::default())?;
    let main = SpeakerGroupConfig::new("main", "主监听", SpeakerGroupRole::Main);
    let near = SpeakerGroupConfig::new("near", "近场监听", SpeakerGroupRole::Nearfield);
    let cube = SpeakerGroupConfig::new("cube", "单声道小音箱", SpeakerGroupRole::Cube);
    fsm.register_speaker_group(main)?;
    fsm.register_speaker_group(near)?;
    fsm.register_speaker_group(cube)?;
    Ok(fsm)
}

#[test]
fn test_config_and_group_validation() -> Result<(), ControlRoomError> {
    let mut bad_cfg = ControlRoomConfig::default();
    bad_cfg.master_gain_db = 20.0;
    assert_eq!(
        ControlRoomFsm::new(bad_cfg),
        Err(ControlRoomError::InvalidMasterGainDb { value_db: 20.0 })
    );

    let mut bad_ref = ControlRoomConfig::default();
    bad_ref.reference_level_db = 1.0;
    assert!(matches!(
        ControlRoomFsm::new(bad_ref),
        Err(ControlRoomError::InvalidReferenceLevelDb { .. })
    ));

    let mut bad_dim = ControlRoomConfig::default();
    bad_dim.dim_attenuation_db = -1.0;
    assert!(matches!(
        ControlRoomFsm::new(bad_dim),
        Err(ControlRoomError::InvalidDimAttenuationDb { .. })
    ));

    let mut bad_tb = ControlRoomConfig::default();
    bad_tb.talkback_dim_db = -2.0;
    assert!(matches!(
        ControlRoomFsm::new(bad_tb),
        Err(ControlRoomError::InvalidTalkbackDimDb { .. })
    ));

    let mut bad_fade = ControlRoomConfig::default();
    bad_fade.fade_ms = 600;
    assert!(matches!(
        ControlRoomFsm::new(bad_fade),
        Err(ControlRoomError::InvalidFadeMs { value_ms: 600 })
    ));

    let mut fsm = setup_default_fsm()?;
    let empty_id = SpeakerGroupConfig::new("  ", "空白", SpeakerGroupRole::Midfield);
    assert_eq!(
        fsm.register_speaker_group(empty_id),
        Err(ControlRoomError::EmptySpeakerGroupId)
    );

    let empty_label = SpeakerGroupConfig::new("mid", " ", SpeakerGroupRole::Midfield);
    assert_eq!(
        fsm.register_speaker_group(empty_label),
        Err(ControlRoomError::EmptyGroupLabel)
    );

    let mut bad_trim = SpeakerGroupConfig::new("mid", "中场", SpeakerGroupRole::Midfield);
    bad_trim.trim_db = 30.0;
    assert!(matches!(
        fsm.register_speaker_group(bad_trim),
        Err(ControlRoomError::InvalidTrimDb { .. })
    ));

    let dup = SpeakerGroupConfig::new("main", "重复主监听", SpeakerGroupRole::Main);
    assert_eq!(
        fsm.register_speaker_group(dup),
        Err(ControlRoomError::DuplicateSpeakerGroup {
            group_id: "main".to_string()
        })
    );
    Ok(())
}

#[test]
fn test_error_display_messages_in_chinese() {
    let errors = [
        ControlRoomError::EmptySpeakerGroupId,
        ControlRoomError::DuplicateSpeakerGroup {
            group_id: "a".to_string(),
        },
        ControlRoomError::SpeakerGroupNotFound {
            group_id: "b".to_string(),
        },
        ControlRoomError::EmptyGroupLabel,
        ControlRoomError::InvalidTrimDb { value_db: 99.0 },
        ControlRoomError::InvalidDimAttenuationDb { value_db: 0.0 },
        ControlRoomError::InvalidTalkbackDimDb { value_db: 0.0 },
        ControlRoomError::InvalidMasterGainDb { value_db: 99.0 },
        ControlRoomError::InvalidReferenceLevelDb { value_db: 5.0 },
        ControlRoomError::GroupDisabled {
            group_id: "c".to_string(),
        },
        ControlRoomError::SpeakerGroupCapExceeded { limit: 8 },
        ControlRoomError::DualCompareLimitExceeded,
        ControlRoomError::NoActiveSpeakerGroup,
        ControlRoomError::TalkbackAlreadyActive,
        ControlRoomError::TalkbackNotActive,
        ControlRoomError::TalkbackBlockedByMute,
        ControlRoomError::CueSendNotFound {
            cue_id: "q".to_string(),
        },
        ControlRoomError::DuplicateCueSend {
            cue_id: "q".to_string(),
        },
        ControlRoomError::EmptyCueId,
        ControlRoomError::InvalidFadeMs { value_ms: 999 },
        ControlRoomError::InvalidSnapshotId,
        ControlRoomError::SnapshotNotFound {
            snapshot_id: "s".to_string(),
        },
        ControlRoomError::RevisionConflict {
            expected: 1,
            actual: 2,
        },
        ControlRoomError::HistoryEmpty,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_speaker_group_interlock_and_previous_toggle() -> Result<(), ControlRoomError> {
    let mut fsm = setup_default_fsm()?;
    assert!(fsm.active_group_ids().contains("main"));
    assert_eq!(fsm.previous_group_id(), None);

    fsm.switch_speaker_group("near")?;
    assert_eq!(fsm.active_group_ids().len(), 1);
    assert!(fsm.active_group_ids().contains("near"));
    assert_eq!(fsm.previous_group_id(), Some("main"));

    let prev = fsm.toggle_previous_group();
    assert_eq!(prev, Ok("main".to_string()));
    assert!(fsm.active_group_ids().contains("main"));
    assert_eq!(fsm.previous_group_id(), Some("near"));

    fsm.set_group_enabled("near", false)?;
    assert_eq!(
        fsm.switch_speaker_group("near"),
        Err(ControlRoomError::GroupDisabled {
            group_id: "near".to_string()
        })
    );
    assert_eq!(
        fsm.switch_speaker_group("unknown"),
        Err(ControlRoomError::SpeakerGroupNotFound {
            group_id: "unknown".to_string()
        })
    );
    Ok(())
}

#[test]
fn test_dual_compare_policy_limits() -> Result<(), ControlRoomError> {
    let mut fsm = setup_default_fsm()?;
    fsm.set_interlock_policy(InterlockPolicy::AllowDualCompare);
    fsm.toggle_group_for_compare("near")?;
    assert_eq!(fsm.active_group_ids().len(), 2);

    assert_eq!(
        fsm.toggle_group_for_compare("cube"),
        Err(ControlRoomError::DualCompareLimitExceeded)
    );
    fsm.toggle_group_for_compare("main")?;
    assert_eq!(fsm.active_group_ids().len(), 1);
    assert_eq!(
        fsm.toggle_group_for_compare("near"),
        Err(ControlRoomError::NoActiveSpeakerGroup)
    );

    fsm.toggle_group_for_compare("cube")?;
    assert_eq!(fsm.active_group_ids().len(), 2);
    fsm.set_interlock_policy(InterlockPolicy::ExclusiveSingle);
    assert_eq!(fsm.active_group_ids().len(), 1);
    Ok(())
}

#[test]
fn test_dim_talkback_and_cue_routing() -> Result<(), ControlRoomError> {
    let mut fsm = setup_default_fsm()?;
    let cue1 = CueSendRoute::new("cue_a", "歌手返听");
    let mut cue2 = CueSendRoute::new("cue_b", "鼓手返听");
    cue2.talkback_enabled = false;
    fsm.register_cue_send(cue1)?;
    fsm.register_cue_send(cue2)?;
    assert_eq!(
        fsm.register_cue_send(CueSendRoute::new(" ", "无效")),
        Err(ControlRoomError::EmptyCueId)
    );
    assert_eq!(
        fsm.register_cue_send(CueSendRoute::new("cue_a", "重复")),
        Err(ControlRoomError::DuplicateCueSend {
            cue_id: "cue_a".to_string()
        })
    );

    fsm.press_momentary_talkback()?;
    assert!(fsm.is_talkback_engaged());
    assert_eq!(fsm.effective_dim_db(), -18.0);
    let mat = fsm.effective_gain_matrix();
    assert_eq!(mat.output_state, MonitorOutputState::Dimmed);
    assert!(mat.talkback_engaged);
    assert!(mat.talkback_routed_cues.contains("cue_a"));
    assert!(!mat.talkback_routed_cues.contains("cue_b"));

    assert_eq!(
        fsm.press_momentary_talkback(),
        Err(ControlRoomError::TalkbackAlreadyActive)
    );
    assert!(fsm.toggle_dim());
    assert_eq!(fsm.effective_dim_db(), -20.0);

    fsm.release_momentary_talkback()?;
    assert_eq!(
        fsm.release_momentary_talkback(),
        Err(ControlRoomError::TalkbackNotActive)
    );
    fsm.set_cue_talkback_enabled("cue_b", true)?;
    assert_eq!(
        fsm.set_cue_talkback_enabled("missing", true),
        Err(ControlRoomError::CueSendNotFound {
            cue_id: "missing".to_string()
        })
    );

    fsm.set_talkback_mode(TalkbackMode::AutoStop)?;
    assert!(fsm.is_talkback_engaged());
    fsm.set_transport_playing(true);
    assert!(fsm.is_transport_playing());
    assert!(!fsm.is_talkback_engaged());
    Ok(())
}

#[test]
fn test_talkback_blocked_when_muted_and_disallowed() -> Result<(), ControlRoomError> {
    let mut cfg = ControlRoomConfig::default();
    cfg.allow_talkback_while_muted = false;
    let mut fsm = ControlRoomFsm::new(cfg)?;
    let main = SpeakerGroupConfig::new("main", "主监听", SpeakerGroupRole::Main);
    fsm.register_speaker_group(main)?;
    fsm.set_mute(true);
    assert!(fsm.is_muted());
    assert_eq!(
        fsm.press_momentary_talkback(),
        Err(ControlRoomError::TalkbackBlockedByMute)
    );
    assert_eq!(
        fsm.set_talkback_mode(TalkbackMode::Latched),
        Err(ControlRoomError::TalkbackBlockedByMute)
    );
    let mat = fsm.effective_gain_matrix();
    assert_eq!(mat.output_state, MonitorOutputState::Muted);
    assert!(!mat.is_audible);
    Ok(())
}

#[test]
fn test_mono_fold_polarity_swap_and_solo_matrix() -> Result<(), ControlRoomError> {
    let mut fsm = setup_default_fsm()?;
    fsm.set_master_gain_db(0.0)?;
    fsm.set_mono_mode(MonoFoldMode::MonoSum);
    fsm.set_mono_law(MonoSumLaw::Minus6Db);
    let mat = fsm.effective_gain_matrix();
    let (l, r) = mat.process_stereo_frame(1.0, 0.0);
    assert!((l - 0.5).abs() < 1e-5);
    assert!((r - 0.5).abs() < 1e-5);

    fsm.set_mono_mode(MonoFoldMode::SideOnly);
    let side_mat = fsm.effective_gain_matrix();
    let (sl, sr) = side_mat.process_stereo_frame(1.0, -1.0);
    assert!((sl - 1.0).abs() < 1e-5);
    assert!((sr + 1.0).abs() < 1e-5);

    fsm.set_mono_mode(MonoFoldMode::Stereo);
    assert_eq!(fsm.toggle_left_polarity(), ChannelPolarity::Inverted);
    assert_eq!(fsm.toggle_right_polarity(), ChannelPolarity::Inverted);
    let inv_mat = fsm.effective_gain_matrix();
    let (il, ir) = inv_mat.process_stereo_frame(0.5, -0.25);
    assert!((il + 0.5).abs() < 1e-5);
    assert!((ir - 0.25).abs() < 1e-5);

    assert_eq!(fsm.toggle_left_polarity(), ChannelPolarity::Normal);
    assert_eq!(fsm.toggle_right_polarity(), ChannelPolarity::Normal);
    fsm.set_swap_left_right(true);
    let swap_mat = fsm.effective_gain_matrix();
    let (wl, wr) = swap_mat.process_stereo_frame(0.8, 0.2);
    assert!((wl - 0.2).abs() < 1e-5);
    assert!((wr - 0.8).abs() < 1e-5);

    fsm.set_swap_left_right(false);
    fsm.set_solo_channels(true, false);
    let solo_mat = fsm.effective_gain_matrix();
    let (ol, or) = solo_mat.process_stereo_frame(0.6, 0.4);
    assert!((ol - 0.6).abs() < 1e-5);
    assert!((or - 0.0).abs() < 1e-5);
    Ok(())
}

#[test]
fn test_snapshots_rollback_subwoofer_and_reference_level() -> Result<(), ControlRoomError> {
    let mut fsm = setup_default_fsm()?;
    let sub = SpeakerGroupConfig::new("sub", "主监听加低音炮", SpeakerGroupRole::SubwooferPaired);
    fsm.register_speaker_group(sub)?;
    fsm.switch_speaker_group("sub")?;
    assert!(fsm.effective_gain_matrix().subwoofer_active);

    fsm.set_subwoofer_bypass(true);
    assert!(fsm.is_subwoofer_bypassed());
    assert!(!fsm.effective_gain_matrix().subwoofer_active);

    fsm.set_reference_level_active(true);
    assert!(fsm.is_reference_active());
    assert_eq!(fsm.effective_gain_matrix().effective_db, -18.0);

    assert_eq!(
        fsm.save_snapshot("   "),
        Err(ControlRoomError::InvalidSnapshotId)
    );
    let _snap = fsm.save_snapshot("mix_ref")?;
    let saved_rev = fsm.revision();

    fsm.set_dim(true);
    assert!(fsm.is_dim_latched());
    assert_eq!(
        fsm.recall_snapshot("mix_ref", saved_rev),
        Err(ControlRoomError::RevisionConflict {
            expected: saved_rev,
            actual: fsm.revision(),
        })
    );
    assert_eq!(
        fsm.recall_snapshot("missing", fsm.revision()),
        Err(ControlRoomError::SnapshotNotFound {
            snapshot_id: "missing".to_string()
        })
    );
    fsm.recall_snapshot("mix_ref", fsm.revision())?;
    assert!(!fsm.is_dim_latched());

    let before_rev = fsm.revision();
    let _rolled = fsm.rollback_last()?;
    assert!(fsm.revision() > before_rev);
    assert!(fsm.is_dim_latched());
    Ok(())
}
