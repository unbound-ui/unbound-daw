use super::*;

fn approx_eq(actual: f64, expected: f64, eps: f64) -> bool {
    (actual - expected).abs() <= eps
}

#[test]
fn default_config_initializes_first_monitor_active() {
    let sm = MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()).ok();
    assert!(sm.is_some());
    let sm = match sm {
        Some(item) => item,
        None => return,
    };
    let snap = sm.snapshot();
    assert_eq!(snap.active_monitor_ids, vec![1]);
    assert!(!snap.dim_active);
    assert!(!snap.master_mute);
    assert!(!snap.talkback_active);
    assert_eq!(snap.mono_mode, MonoFoldMode::Stereo);
    assert_eq!(snap.monitor_outputs.len(), 2);
    assert_eq!(snap.cue_outputs.len(), 1);
    assert!(approx_eq(
        snap.monitor_outputs[0].effective_linear,
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        snap.monitor_outputs[1].effective_linear,
        0.0,
        1e-9
    ));
}

#[test]
fn validate_rejects_empty_and_duplicate_buses() {
    let mut cfg = MonitorMatrixConfig::default();
    cfg.monitor_buses.clear();
    assert_eq!(
        MonitorMatrixStateMachine::new(cfg).err(),
        Some(MonitorError::EmptyBusList)
    );

    let mut dup_cfg = MonitorMatrixConfig::default();
    dup_cfg.monitor_buses[1].id = 1;
    let err = MonitorMatrixStateMachine::new(dup_cfg).err();
    assert_eq!(err, Some(MonitorError::DuplicateMonitorBus { id: 1 }));
    if let Some(error) = err {
        assert!(error.to_string().contains("重复"));
    }

    let mut dup_cue = MonitorMatrixConfig::default();
    dup_cue.cue_buses.push(CueBusConfig {
        id: 101,
        trim_db: 0.0,
        dim_on_talkback_db: -12.0,
        talkback_inject_db: 0.0,
        mute_independent: false,
    });
    assert_eq!(
        MonitorMatrixStateMachine::new(dup_cue).err(),
        Some(MonitorError::DuplicateCueBus { id: 101 })
    );
}

#[test]
fn exclusive_and_multi_monitor_selection() {
    let mut sm = match MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()) {
        Ok(item) => item,
        Err(_) => return,
    };
    let snap = match sm.apply(MonitorCommand::SelectMonitorBus { bus_id: 2 }) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert_eq!(snap.active_monitor_ids, vec![2]);
    assert!(!snap.monitor_outputs[1].muted);
    assert!(snap.monitor_outputs[0].muted);

    let mut non_exclusive = MonitorMatrixConfig::default();
    non_exclusive.exclusive_monitor_select = false;
    let mut sm2 = match MonitorMatrixStateMachine::new(non_exclusive) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert!(
        sm2.apply(MonitorCommand::SelectMonitorBus { bus_id: 2 })
            .is_ok()
    );
    assert_eq!(sm2.active_monitor_ids(), vec![1, 2]);
    assert!(
        sm2.apply(MonitorCommand::ToggleMonitorBus { bus_id: 1 })
            .is_ok()
    );
    assert_eq!(sm2.active_monitor_ids(), vec![2]);
    assert_eq!(
        sm2.apply(MonitorCommand::ToggleMonitorBus { bus_id: 2 })
            .err(),
        Some(MonitorError::NoActiveMonitorBus)
    );
    assert_eq!(sm2.active_monitor_ids(), vec![2]);
}

#[test]
fn dim_and_mute_gain_math_and_override_precedence() {
    let mut sm = match MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()) {
        Ok(item) => item,
        Err(_) => return,
    };
    let snap = match sm.apply(MonitorCommand::ToggleDim) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert!(snap.dim_active);
    assert!(approx_eq(
        snap.monitor_outputs[0].effective_linear,
        db_to_linear(-20.0),
        1e-9
    ));

    let muted_snap = match sm.apply(MonitorCommand::ToggleMasterMute) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert!(muted_snap.master_mute);
    assert!(muted_snap.monitor_outputs[0].muted);
    assert!(approx_eq(
        muted_snap.monitor_outputs[0].effective_linear,
        0.0,
        1e-12
    ));
    assert!(!muted_snap.cue_outputs[0].muted);

    let cleared = match sm.apply(MonitorCommand::ClearAllOverrides) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert!(!cleared.dim_active);
    assert!(!cleared.master_mute);
    assert!(approx_eq(
        cleared.monitor_outputs[0].effective_linear,
        1.0,
        1e-9
    ));
}

#[test]
fn mono_fold_modes_produce_expected_frame_outputs() {
    let mut sm = match MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()) {
        Ok(item) => item,
        Err(_) => return,
    };
    let cases = [
        (MonoFoldMode::Stereo, (1.0, 0.2)),
        (MonoFoldMode::MonoSum, (0.6, 0.6)),
        (MonoFoldMode::LeftOnly, (1.0, 1.0)),
        (MonoFoldMode::RightOnly, (0.2, 0.2)),
        (MonoFoldMode::MidOnly, (0.6, 0.6)),
        (MonoFoldMode::SideOnly, (0.4, -0.4)),
        (MonoFoldMode::PolarityInvertRight, (1.0, -0.2)),
    ];
    for (mode, (exp_l, exp_r)) in cases {
        assert!(sm.apply(MonitorCommand::SetMonoMode { mode }).is_ok());
        let (out_l, out_r) = match sm.evaluate_monitor_frame(1, 1.0, 0.2, 0.0) {
            Ok(pair) => pair,
            Err(_) => return,
        };
        assert!(approx_eq(out_l, exp_l, 1e-9));
        assert!(approx_eq(out_r, exp_r, 1e-9));
    }

    assert!(
        sm.apply(MonitorCommand::SetMonoMode {
            mode: MonoFoldMode::Stereo
        })
        .is_ok()
    );
    assert!(sm.apply(MonitorCommand::CycleMonoMode).is_ok());
    assert_eq!(sm.mono_mode(), MonoFoldMode::MonoSum);
}

#[test]
fn talkback_momentary_latched_and_auto_on_stop_behavior() {
    let mut sm = match MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()) {
        Ok(item) => item,
        Err(_) => return,
    };

    assert!(
        sm.apply(MonitorCommand::SetTalkbackMode {
            mode: TalkbackMode::Momentary
        })
        .is_ok()
    );
    assert!(!sm.is_talkback_active());
    assert!(
        sm.apply(MonitorCommand::SetTalkbackPressed { pressed: true })
            .is_ok()
    );
    assert!(sm.is_talkback_active());
    assert!(sm.is_dim_active());

    let (cue_l, cue_r) = match sm.evaluate_cue_frame(101, 1.0, 1.0, 0.5) {
        Ok(pair) => pair,
        Err(_) => return,
    };
    let expected_cue = db_to_linear(-15.0) + 0.5;
    assert!(approx_eq(cue_l, expected_cue, 1e-9));
    assert!(approx_eq(cue_r, expected_cue, 1e-9));

    assert!(
        sm.apply(MonitorCommand::SetTalkbackPressed { pressed: false })
            .is_ok()
    );
    assert!(!sm.is_talkback_active());

    assert!(
        sm.apply(MonitorCommand::SetTalkbackMode {
            mode: TalkbackMode::AutoOnStop
        })
        .is_ok()
    );
    assert!(sm.is_talkback_active());
    assert!(
        sm.apply(MonitorCommand::UpdateTransport {
            activity: TransportActivity::Recording
        })
        .is_ok()
    );
    assert!(!sm.is_talkback_active());
    assert!(
        sm.apply(MonitorCommand::UpdateTransport {
            activity: TransportActivity::Stopped
        })
        .is_ok()
    );
    assert!(sm.is_talkback_active());

    assert!(
        sm.apply(MonitorCommand::SetTalkbackMode {
            mode: TalkbackMode::Latched
        })
        .is_ok()
    );
    assert!(
        sm.apply(MonitorCommand::UpdateTransport {
            activity: TransportActivity::Playing
        })
        .is_ok()
    );
    assert!(sm.is_talkback_active());
}

#[test]
fn emergency_mute_and_talkback_target_validation() {
    let mut sm = match MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert_eq!(
        sm.apply(MonitorCommand::SetTalkbackTargets {
            targets: vec![TalkbackTarget::CueBus(999)]
        })
        .err(),
        Some(MonitorError::UnknownCueBus { id: 999 })
    );
    assert!(
        sm.apply(MonitorCommand::SetTalkbackMode {
            mode: TalkbackMode::Latched
        })
        .is_ok()
    );
    assert_eq!(
        sm.apply(MonitorCommand::SetTalkbackTargets { targets: vec![] })
            .err(),
        Some(MonitorError::InvalidTalkbackTarget)
    );

    let emergency = match sm.apply(MonitorCommand::EmergencyMuteAll) {
        Ok(item) => item,
        Err(_) => return,
    };
    assert!(emergency.master_mute);
    assert!(!emergency.talkback_active);
    assert!(emergency.monitor_outputs.iter().all(|item| item.muted));
    assert!(emergency.cue_outputs.iter().all(|item| item.muted));

    sm.reset();
    let reset_snap = sm.snapshot();
    assert!(!reset_snap.master_mute);
    assert_eq!(reset_snap.transition_count, 0);
    assert!(!reset_snap.cue_outputs[0].muted);
}

#[test]
fn error_messages_and_gain_bounds_use_chinese() {
    let mut sm = match MonitorMatrixStateMachine::new(MonitorMatrixConfig::default()) {
        Ok(item) => item,
        Err(_) => return,
    };
    let err = sm
        .apply(MonitorCommand::SetMasterLevelDb { level_db: 24.0 })
        .err();
    assert!(err.is_some());
    if let Some(error) = err {
        let msg = error.to_string();
        assert!(msg.contains("主监听电平"));
        assert!(msg.contains("超出允许范围"));
    }

    let dim_err = MonitorMatrixConfig {
        default_dim_db: f64::NAN,
        ..MonitorMatrixConfig::default()
    }
    .validate()
    .err();
    assert!(dim_err.is_some());
    if let Some(error) = dim_err {
        assert!(error.to_string().contains("衰减分贝值"));
    }
}
