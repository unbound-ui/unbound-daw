use super::{
    CueBusId, CueSendRoute, DimReason, MatrixError, MonitorMode, SpeakerSet, TalkbackDimMatrix,
    TalkbackMode, TalkbackState, TalkbackTrigger, TransportState, db_to_linear,
};

#[test]
fn default_studio_matrix_is_valid_and_initializes_four_cues() {
    let matrix = match TalkbackDimMatrix::default_studio() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化默认矩阵失败: {}", err);
            return;
        }
    };
    let snap = match matrix.evaluate_snapshot() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "快照评估失败: {}", err);
            return;
        }
    };
    assert_eq!(snap.talkback_state, TalkbackState::Idle);
    assert_eq!(snap.control_room_dim_reason, DimReason::None);
    assert!(!snap.control_room_dim_active);
    assert_eq!(snap.control_room_gain_db, 0.0);
    assert_eq!(snap.cue_outputs.len(), 4);
    for cue in CueBusId::all() {
        let out = snap.cue_outputs.get(&cue);
        assert!(out.is_some());
        if let Some(item) = out {
            assert!(item.active);
            assert!(!item.talkback_fed);
            assert!(!item.dimmed);
            assert_eq!(item.program_gain_db, 0.0);
        }
    }
}

#[test]
fn momentary_talkback_press_and_release_cycle() {
    let mut matrix = TalkbackDimMatrix::default_studio().ok().into_iter().next();
    assert!(matrix.is_some());
    if let Some(ref mut m) = matrix {
        let pressed = m.apply_talkback_trigger(TalkbackTrigger::Press, 0);
        assert_eq!(pressed, Ok(TalkbackState::MomentaryActive));
        let snap = m.evaluate_snapshot();
        assert!(snap.is_ok());
        if let Ok(s) = snap {
            assert!(s.control_room_dim_active);
            assert_eq!(s.control_room_dim_reason, DimReason::TalkbackActive);
            assert_eq!(s.control_room_gain_db, -20.0);
            for cue in CueBusId::all() {
                if let Some(out) = s.cue_outputs.get(&cue) {
                    assert!(out.talkback_fed);
                    assert!(out.dimmed);
                    assert_eq!(out.program_gain_db, -12.0);
                }
            }
        }
        let released = m.apply_talkback_trigger(TalkbackTrigger::Release, 0);
        assert_eq!(released, Ok(TalkbackState::Idle));
    }
}

#[test]
fn latching_talkback_distinguishes_short_tap_and_long_hold() {
    let mut m = match TalkbackDimMatrix::default_studio() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    m.set_talkback_mode(TalkbackMode::Latching);
    let first = m.apply_talkback_trigger(TalkbackTrigger::Press, 120);
    assert_eq!(first, Ok(TalkbackState::LatchedActive));
    let after_release = m.apply_talkback_trigger(TalkbackTrigger::Release, 120);
    assert_eq!(after_release, Ok(TalkbackState::LatchedActive));
    let second_tap = m.apply_talkback_trigger(TalkbackTrigger::Press, 100);
    assert_eq!(second_tap, Ok(TalkbackState::Idle));

    let long_press = m.apply_talkback_trigger(TalkbackTrigger::Press, 400);
    assert_eq!(long_press, Ok(TalkbackState::MomentaryActive));
    let release_long = m.apply_talkback_trigger(TalkbackTrigger::Release, 400);
    assert_eq!(release_long, Ok(TalkbackState::Idle));
}

#[test]
fn record_transport_auto_mutes_active_talkback_and_blocks_reactivation() {
    let mut m = match TalkbackDimMatrix::default_studio() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    m.set_talkback_mode(TalkbackMode::Latching);
    assert_eq!(
        m.apply_talkback_trigger(TalkbackTrigger::ToggleLatch, 0),
        Ok(TalkbackState::LatchedActive)
    );
    m.set_transport(TransportState::Recording);
    assert_eq!(m.talkback_state, TalkbackState::RecordAutoMuted);
    assert!(m.is_record_interlock_engaged());

    let blocked = m.apply_talkback_trigger(TalkbackTrigger::Press, 0);
    assert!(matches!(
        blocked,
        Err(MatrixError::TalkbackBlockedByRecordInterlock { .. })
    ));

    m.set_transport(TransportState::Stopped);
    assert_eq!(m.talkback_state, TalkbackState::Idle);
    assert!(!m.is_record_interlock_engaged());
}

#[test]
fn dim_reason_priority_talkback_over_slate_over_manual() {
    let mut m = match TalkbackDimMatrix::default_studio() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    m.set_manual_dim(true);
    assert_eq!(m.active_dim_reason(), DimReason::ManualDim);
    m.set_slate_active(true);
    assert_eq!(m.active_dim_reason(), DimReason::RecordSlateDim);
    assert_eq!(
        m.apply_talkback_trigger(TalkbackTrigger::Press, 0),
        Ok(TalkbackState::MomentaryActive)
    );
    assert_eq!(m.active_dim_reason(), DimReason::TalkbackActive);
}

#[test]
fn cue_send_gain_and_target_routing_matrix_updates() {
    let mut m = match TalkbackDimMatrix::default_studio() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(m.set_cue_send_gain(CueBusId::B, -6.0).is_ok());
    assert!(m.set_cue_talkback_receive(CueBusId::C, false).is_ok());
    assert!(m.set_cue_enabled(CueBusId::D, false).is_ok());
    assert!(m.add_cue_target(CueBusId::A, "Booth-Vocal-HP").is_ok());
    assert!(matches!(
        m.add_cue_target(CueBusId::A, "Booth-Vocal-HP"),
        Err(MatrixError::DuplicateTargetBus { .. })
    ));
    assert!(m.remove_cue_target(CueBusId::A, "Booth-Vocal-HP").is_ok());
    assert!(matches!(
        m.remove_cue_target(CueBusId::A, "Missing-Bus"),
        Err(MatrixError::TargetBusNotFound { .. })
    ));
    assert!(matches!(
        m.set_cue_send_gain(CueBusId::A, 24.0),
        Err(MatrixError::InvalidGainDb { .. })
    ));

    let _ = m.apply_talkback_trigger(TalkbackTrigger::Press, 0);
    let snap = match m.evaluate_snapshot() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    if let Some(cue_b) = snap.cue_outputs.get(&CueBusId::B) {
        assert_eq!(cue_b.program_gain_db, -18.0);
        assert!(cue_b.talkback_fed);
    }
    if let Some(cue_c) = snap.cue_outputs.get(&CueBusId::C) {
        assert!(!cue_c.talkback_fed);
        assert!(!cue_c.dimmed);
        assert_eq!(cue_c.program_gain_db, 0.0);
    }
    if let Some(cue_d) = snap.cue_outputs.get(&CueBusId::D) {
        assert!(!cue_d.active);
        assert_eq!(cue_d.program_gain_linear, 0.0);
    }
    let table = m.routing_table();
    assert!(!table.contains_key(&CueBusId::D));
    assert_eq!(table.len(), 3);
}

#[test]
fn speaker_switching_and_mono_fold_mutual_exclusion() {
    let mut m = match TalkbackDimMatrix::default_studio() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(m.switch_speaker(SpeakerSet::AltB).is_ok());
    assert!(matches!(
        m.switch_speaker(SpeakerSet::AltB),
        Err(MatrixError::SpeakerSwitchConflict { .. })
    ));
    assert!(matches!(
        m.set_monitor_mode(MonitorMode::MonoSum),
        Err(MatrixError::MonoFoldConflict { .. })
    ));
    assert!(m.switch_speaker(SpeakerSet::MainA).is_ok());
    assert!(m.set_monitor_mode(MonitorMode::MonoSum).is_ok());
    assert!(matches!(
        m.switch_speaker(SpeakerSet::AltB),
        Err(MatrixError::MonoFoldConflict { .. })
    ));
    assert!(m.switch_speaker(SpeakerSet::MonoReference).is_ok());
    assert_eq!(m.speakers.monitor_mode, MonitorMode::MonoSum);
    assert!(matches!(
        m.set_monitor_mode(MonitorMode::StereoNormal),
        Err(MatrixError::MonoFoldConflict { .. })
    ));
    assert!(m.switch_speaker(SpeakerSet::MainA).is_ok());
    assert_eq!(m.speakers.monitor_mode, MonitorMode::StereoNormal);
}

#[test]
fn validation_rejects_nan_and_empty_targets_in_chinese() {
    let empty_res = CueSendRoute::new(CueBusId::A, "   ");
    assert!(matches!(
        empty_res,
        Err(MatrixError::EmptyTargetBusName { .. })
    ));
    if let Err(err) = empty_res {
        assert!(err.to_string().contains("目标输出总线名称不能为空"));
    }

    let mut m = match TalkbackDimMatrix::default_studio() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let nan_res = m.set_cue_send_gain(CueBusId::A, f64::NAN);
    assert!(matches!(nan_res, Err(MatrixError::NonFiniteFloat { .. })));
    assert_eq!(db_to_linear(-96.0), 0.0);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
    assert!((db_to_linear(-6.0) - 0.501_187_233_627_272_2).abs() < 1e-9);
}
