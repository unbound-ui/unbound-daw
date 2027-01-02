use super::*;

fn default_config(mode: TalkbackMode) -> ControlRoomConfig {
    ControlRoomConfig {
        talkback_input_channel_id: "mic_tb_1".to_string(),
        talkback_mode: mode,
        dim_attenuation_db: -20.0,
        dim_fade_ms: 15.0,
        auto_dim_on_talkback: true,
        master_level_db: 0.0,
        allow_shared_speaker_outputs: false,
    }
}

fn default_speakers() -> Vec<SpeakerSetSpec> {
    vec![
        SpeakerSetSpec {
            id: SpeakerSetId::MainA,
            name: "主监听 A".to_string(),
            physical_outputs: vec!["out_1".to_string(), "out_2".to_string()],
            loudness_trim_db: 0.0,
            enabled: true,
            measured_lufs: Some(-18.0),
        },
        SpeakerSetSpec {
            id: SpeakerSetId::NearfieldB,
            name: "近场监听 B".to_string(),
            physical_outputs: vec!["out_3".to_string(), "out_4".to_string()],
            loudness_trim_db: -2.0,
            enabled: true,
            measured_lufs: Some(-16.0),
        },
        SpeakerSetSpec {
            id: SpeakerSetId::SmallCubeC,
            name: "小全频 C".to_string(),
            physical_outputs: vec!["out_5".to_string()],
            loudness_trim_db: 1.5,
            enabled: true,
            measured_lufs: Some(-19.5),
        },
    ]
}

fn default_cue_buses() -> Vec<CueBusConfig> {
    vec![
        CueBusConfig {
            id: "cue_vocal".to_string(),
            name: "歌手耳机".to_string(),
            physical_output_id: "hp_1".to_string(),
            talkback_inject_enabled: true,
            talkback_level_db: -6.0,
            shares_control_room_acoustic_space: false,
            has_open_mic_feed: true,
            feeds_back_to_talkback: false,
        },
        CueBusConfig {
            id: "cue_drum".to_string(),
            name: "鼓手耳机".to_string(),
            physical_output_id: "hp_2".to_string(),
            talkback_inject_enabled: false,
            talkback_level_db: -3.0,
            shares_control_room_acoustic_space: false,
            has_open_mic_feed: false,
            feeds_back_to_talkback: false,
        },
    ]
}

#[test]
fn momentary_talkback_triggers_dim_and_cue_injection() -> Result<(), ControlRoomError> {
    let mut ctrl = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        default_speakers(),
        default_cue_buses(),
        SpeakerSetId::MainA,
    )?;

    assert!(!ctrl.talkback_active());
    let snap_idle = ctrl.snapshot();
    assert!(!snap_idle.effective_dim_active);
    assert!((snap_idle.total_monitor_gain_linear - 1.0).abs() < 1e-6);

    let active = ctrl.press_talkback()?;
    assert!(active);
    let snap_on = ctrl.snapshot();
    assert!(snap_on.auto_dim_active);
    assert!(snap_on.effective_dim_active);
    assert!((snap_on.effective_dim_db - (-20.0)).abs() < 1e-6);
    assert!((snap_on.total_monitor_gain_linear - 0.1).abs() < 1e-6);

    if let Some(vocal) = snap_on.cue_injections.get("cue_vocal") {
        assert!(vocal.injected);
        assert!((vocal.gain_linear - db_to_linear(-6.0)).abs() < 1e-6);
    } else {
        return Err(ControlRoomError::CueBusNotFound("cue_vocal".to_string()));
    }
    if let Some(drum) = snap_on.cue_injections.get("cue_drum") {
        assert!(!drum.injected);
        assert!((drum.gain_linear - 0.0).abs() < 1e-6);
    } else {
        return Err(ControlRoomError::CueBusNotFound("cue_drum".to_string()));
    }

    assert!(!ctrl.release_talkback());
    let snap_off = ctrl.snapshot();
    assert!(!snap_off.effective_dim_active);
    assert!((snap_off.total_monitor_gain_linear - 1.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn latching_mode_toggles_on_press_and_ignores_release() -> Result<(), ControlRoomError> {
    let mut ctrl = ControlRoomController::new(
        default_config(TalkbackMode::Latching),
        default_speakers(),
        default_cue_buses(),
        SpeakerSetId::MainA,
    )?;

    assert!(ctrl.press_talkback()?);
    assert!(ctrl.release_talkback());
    assert!(ctrl.talkback_active());
    assert!(!ctrl.press_talkback()?);
    assert!(!ctrl.talkback_active());
    Ok(())
}

#[test]
fn auto_off_on_record_deactivates_and_blocks_during_record() -> Result<(), ControlRoomError> {
    let mut ctrl = ControlRoomController::new(
        default_config(TalkbackMode::AutoOffOnRecord),
        default_speakers(),
        default_cue_buses(),
        SpeakerSetId::MainA,
    )?;

    assert!(ctrl.press_talkback()?);
    assert!(ctrl.snapshot().auto_dim_active);

    ctrl.set_recording(true);
    assert!(!ctrl.talkback_active());
    assert!(!ctrl.snapshot().auto_dim_active);
    assert_eq!(
        ctrl.event_log().last().copied(),
        Some(TalkbackEvent::DeactivatedAutoOffOnRecord)
    );

    let err = ctrl.press_talkback();
    assert_eq!(err, Err(ControlRoomError::TalkbackBlockedDuringRecord));
    assert_eq!(
        ctrl.event_log().last().copied(),
        Some(TalkbackEvent::BlockedDuringRecord)
    );

    ctrl.set_recording(false);
    assert!(ctrl.press_talkback()?);
    Ok(())
}

#[test]
fn manual_dim_and_auto_dim_do_not_double_attenuate() -> Result<(), ControlRoomError> {
    let mut ctrl = ControlRoomController::new(
        default_config(TalkbackMode::Latching),
        default_speakers(),
        default_cue_buses(),
        SpeakerSetId::MainA,
    )?;

    ctrl.set_manual_dim(true);
    ctrl.press_talkback()?;
    let snap = ctrl.snapshot();
    assert!(snap.manual_dim_active);
    assert!(snap.auto_dim_active);
    assert!((snap.effective_dim_db - (-20.0)).abs() < 1e-6);
    assert!((snap.total_monitor_gain_db - (-20.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn anti_feedback_loop_checks_reject_unsafe_routes() {
    let mut bad_cue = default_cue_buses();
    bad_cue[0].physical_output_id = "mic_tb_1".to_string();
    let res_same_ch = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        default_speakers(),
        bad_cue,
        SpeakerSetId::MainA,
    );
    assert!(matches!(
        res_same_ch,
        Err(ControlRoomError::FeedbackLoopDetected { .. })
    ));

    let mut loop_cue = default_cue_buses();
    loop_cue[0].feeds_back_to_talkback = true;
    let res_loop = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        default_speakers(),
        loop_cue,
        SpeakerSetId::MainA,
    );
    assert!(matches!(
        res_loop,
        Err(ControlRoomError::FeedbackLoopDetected { .. })
    ));

    let mut acoustic_cue = default_cue_buses();
    acoustic_cue[0].shares_control_room_acoustic_space = true;
    acoustic_cue[0].has_open_mic_feed = true;
    let mut no_dim_cfg = default_config(TalkbackMode::Momentary);
    no_dim_cfg.auto_dim_on_talkback = false;
    let res_acoustic = ControlRoomController::new(
        no_dim_cfg,
        default_speakers(),
        acoustic_cue,
        SpeakerSetId::MainA,
    );
    assert!(matches!(
        res_acoustic,
        Err(ControlRoomError::AcousticFeedbackRisk { .. })
    ));

    let mut bad_speakers = default_speakers();
    bad_speakers[0].physical_outputs = vec!["mic_tb_1".to_string(), "out_2".to_string()];
    let res_direct = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        bad_speakers,
        default_cue_buses(),
        SpeakerSetId::MainA,
    );
    assert!(matches!(
        res_direct,
        Err(ControlRoomError::DirectControlRoomLoopback { .. })
    ));
}

#[test]
fn speaker_switching_and_loudness_alignment() -> Result<(), ControlRoomError> {
    let mut ctrl = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        default_speakers(),
        default_cue_buses(),
        SpeakerSetId::MainA,
    )?;

    ctrl.select_speaker(SpeakerSetId::NearfieldB)?;
    assert_eq!(ctrl.active_speaker(), SpeakerSetId::NearfieldB);
    assert!((ctrl.snapshot().speaker_loudness_trim_db - (-2.0)).abs() < 1e-6);

    let trim = ctrl.align_speaker_loudness_to(SpeakerSetId::SmallCubeC, -21.0, -18.0)?;
    assert!((trim - 3.0).abs() < 1e-6);
    ctrl.select_speaker(SpeakerSetId::SmallCubeC)?;
    assert!((ctrl.snapshot().speaker_loudness_trim_db - 3.0).abs() < 1e-6);

    let out_of_range = ctrl.align_speaker_loudness_to(SpeakerSetId::SmallCubeC, -50.0, -18.0);
    assert_eq!(out_of_range, Err(ControlRoomError::LoudnessTrimOutOfRange));
    Ok(())
}

#[test]
fn monitor_check_modes_and_mute_processing() -> Result<(), ControlRoomError> {
    assert_eq!(
        apply_monitor_check(MonitorCheckMode::Stereo, 0.8, -0.4),
        (0.8, -0.4)
    );
    let (ml, mr) = apply_monitor_check(MonitorCheckMode::Mono, 0.8, -0.4);
    assert!((ml - 0.2).abs() < 1e-6 && (mr - 0.2).abs() < 1e-6);
    let (dl, dr) = apply_monitor_check(MonitorCheckMode::Diff, 0.8, -0.4);
    assert!((dl - 0.6).abs() < 1e-6 && (dr - 0.6).abs() < 1e-6);
    assert_eq!(
        apply_monitor_check(MonitorCheckMode::LeftOnly, 0.8, -0.4),
        (0.8, 0.8)
    );
    assert_eq!(
        apply_monitor_check(MonitorCheckMode::RightOnly, 0.8, -0.4),
        (-0.4, -0.4)
    );

    let mut ctrl = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        default_speakers(),
        default_cue_buses(),
        SpeakerSetId::MainA,
    )?;
    ctrl.set_check_mode(MonitorCheckMode::Mono);
    ctrl.press_talkback()?;
    let (ol, or) = ctrl.process_monitor_sample(0.8, -0.4)?;
    assert!((ol - 0.02).abs() < 1e-6 && (or - 0.02).abs() < 1e-6);

    ctrl.set_master_mute(true);
    assert_eq!(ctrl.process_monitor_sample(0.8, -0.4)?, (0.0, 0.0));
    assert_eq!(
        ctrl.process_monitor_sample(f64::NAN, 0.0),
        Err(ControlRoomError::NonFiniteSample)
    );
    Ok(())
}

#[test]
fn duplicate_speaker_outputs_and_disabled_speaker_rejected() {
    let mut dup_speakers = default_speakers();
    dup_speakers[1].physical_outputs = vec!["out_1".to_string(), "out_4".to_string()];
    let res = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        dup_speakers,
        default_cue_buses(),
        SpeakerSetId::MainA,
    );
    assert!(matches!(
        res,
        Err(ControlRoomError::DuplicateSpeakerOutput { .. })
    ));

    let mut disabled_speakers = default_speakers();
    disabled_speakers[2].enabled = false;
    let ctrl_res = ControlRoomController::new(
        default_config(TalkbackMode::Momentary),
        disabled_speakers,
        default_cue_buses(),
        SpeakerSetId::MainA,
    );
    if let Ok(mut ctrl) = ctrl_res {
        assert_eq!(
            ctrl.select_speaker(SpeakerSetId::SmallCubeC),
            Err(ControlRoomError::SpeakerDisabled(SpeakerSetId::SmallCubeC))
        );
    } else {
        assert!(false);
    }
}

#[test]
fn error_messages_are_chinese_and_descriptive() {
    let msg = ControlRoomError::TalkbackBlockedDuringRecord.to_string();
    assert!(msg.contains("录音"));
    let fb_msg = ControlRoomError::AcousticFeedbackRisk {
        bus_id: "cue_1".to_string(),
    }
    .to_string();
    assert!(fb_msg.contains("Dim"));
}
