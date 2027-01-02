use std::collections::BTreeSet;

use super::{
    ControlRoomConfig, ControlRoomError, ControlRoomState, CueBusConfig, DimTrigger, MonitorSource,
    MonoFoldMode, RoutingPriority, SpeakerOutputState, StereoMatrix, TalkbackMode, db_to_linear,
};

fn build_fixture() -> Result<ControlRoomState, ControlRoomError> {
    let mut state = ControlRoomState::new(ControlRoomConfig::default())?;
    state.register_cue_bus(CueBusConfig {
        id: "cue_a".to_string(),
        label: "歌手耳机返送".to_string(),
        talkback_receive_enabled: true,
        talkback_duck_db: -12.0,
    })?;
    state.register_cue_bus(CueBusConfig {
        id: "cue_b".to_string(),
        label: "鼓手耳机返送".to_string(),
        talkback_receive_enabled: false,
        talkback_duck_db: -9.0,
    })?;
    state.register_speaker(SpeakerOutputState {
        id: "main_lr".to_string(),
        label: "主监听箱".to_string(),
        calibrated_trim_db: 0.0,
        muted: false,
        polarity_inverted: false,
        active: true,
    })?;
    state.register_speaker(SpeakerOutputState {
        id: "near_lr".to_string(),
        label: "近场监听箱".to_string(),
        calibrated_trim_db: -2.0,
        muted: false,
        polarity_inverted: true,
        active: true,
    })?;
    Ok(state)
}

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn default_normal_monitor_routing() {
    let state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let decision = match state.resolve_routing() {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "解析路由失败：{e}");
            return;
        }
    };
    assert_eq!(decision.priority, RoutingPriority::NormalMonitor);
    assert!(!decision.effective_dim_active);
    assert!(approx_eq(decision.effective_dim_db, 0.0, 1e-9));
    assert!(approx_eq(decision.effective_monitor_gain_db, -18.0, 1e-9));
    assert_eq!(decision.slate_active, false);
    assert!(decision.warnings.is_empty());
    let main_gain = decision.speaker_gains_linear.get("main_lr").copied();
    assert!(approx_eq(
        main_gain.unwrap_or_default(),
        db_to_linear(-18.0),
        1e-9
    ));
    let near_gain = decision.speaker_gains_linear.get("near_lr").copied();
    assert!(approx_eq(
        near_gain.unwrap_or_default(),
        -db_to_linear(-20.0),
        1e-9
    ));
}

#[test]
fn talkback_auto_dim_and_cue_ducking_priority() {
    let mut state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let mut targets = BTreeSet::new();
    targets.insert("cue_a".to_string());
    targets.insert("cue_b".to_string());
    assert!(state.set_talkback_targets(targets).is_ok());
    state.set_dim_trigger(DimTrigger::Manual, true);
    state.set_talkback_mode(TalkbackMode::Momentary);
    assert!(state.set_talkback_mic_gain_db(3.0).is_ok());

    let decision = match state.resolve_routing() {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "解析路由失败：{e}");
            return;
        }
    };
    assert_eq!(decision.priority, RoutingPriority::TalkbackAutoDim);
    assert!(decision.effective_dim_active);
    assert!(approx_eq(decision.effective_dim_db, -24.0, 1e-9));
    assert!(approx_eq(decision.effective_monitor_gain_db, -42.0, 1e-9));
    assert!(
        decision
            .active_dim_triggers
            .contains(&DimTrigger::TalkbackAuto)
    );
    assert!(decision.active_dim_triggers.contains(&DimTrigger::Manual));

    let route_a = decision.cue_talkback_routes.get("cue_a");
    assert!(route_a.is_some());
    if let Some(a) = route_a {
        assert!(a.talkback_enabled);
        assert!(approx_eq(a.program_duck_db, -12.0, 1e-9));
        assert!(approx_eq(a.talkback_gain_linear, db_to_linear(3.0), 1e-9));
    }

    let route_b = decision.cue_talkback_routes.get("cue_b");
    assert!(route_b.is_some());
    if let Some(b) = route_b {
        assert!(!b.talkback_enabled);
        assert!(approx_eq(b.program_duck_db, 0.0, 1e-9));
        assert!(approx_eq(b.talkback_gain_linear, 0.0, 1e-9));
    }
}

#[test]
fn emergency_mute_overrides_all_dim_and_calibration() {
    let mut state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    state.set_dim_trigger(DimTrigger::CalibrationOverride, true);
    state.set_dim_trigger(DimTrigger::Manual, true);
    state.set_talkback_mode(TalkbackMode::Latching);
    state.set_master_muted(true);

    let decision = match state.resolve_routing() {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "解析路由失败：{e}");
            return;
        }
    };
    assert_eq!(decision.priority, RoutingPriority::EmergencyMute);
    assert!(approx_eq(decision.effective_monitor_linear, 0.0, 1e-12));
    for gain in decision.speaker_gains_linear.values() {
        assert!(approx_eq(*gain, 0.0, 1e-12));
    }
}

#[test]
fn slate_blocked_during_playback_unless_allowed() {
    let mut state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    state.set_talkback_mode(TalkbackMode::Momentary);
    state.set_slate_enabled(true);
    state.set_transport_state(true, false);

    let blocked = match state.resolve_routing() {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "解析路由失败：{e}");
            return;
        }
    };
    assert!(!blocked.slate_active);
    assert!(blocked.warnings.iter().any(|w| w.contains("Slate")));

    state.config.allow_slate_during_playback = true;
    state.set_transport_state(true, true);
    let allowed = match state.resolve_routing() {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "解析路由失败：{e}");
            return;
        }
    };
    assert!(allowed.slate_active);
    assert!(allowed.warnings.iter().any(|w| w.contains("录音期间")));
}

#[test]
fn mono_fold_matrices_and_frame_processing() {
    let sum = StereoMatrix::for_mode(MonoFoldMode::SumMono, -3.0);
    let (sl, sr) = sum.apply(1.0, 0.0);
    assert!(approx_eq(sl, sr, 1e-12));
    assert!(approx_eq(sl, db_to_linear(-3.0), 1e-9));

    let side = StereoMatrix::for_mode(MonoFoldMode::SideOnly, -3.0);
    let (sdl, sdr) = side.apply(0.8, 0.8);
    assert!(approx_eq(sdl, 0.0, 1e-12));
    assert!(approx_eq(sdr, 0.0, 1e-12));

    let mid = StereoMatrix::for_mode(MonoFoldMode::MidOnly, -3.0);
    let (ml, mr) = mid.apply(0.8, 0.4);
    assert!(approx_eq(ml, 0.6, 1e-12));
    assert!(approx_eq(mr, 0.6, 1e-12));

    let inv = StereoMatrix::for_mode(MonoFoldMode::PhaseInvertRight, -3.0);
    let (il, ir) = inv.apply(0.5, 0.5);
    assert!(approx_eq(il, 0.5, 1e-12));
    assert!(approx_eq(ir, -0.5, 1e-12));

    let mut state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(state.set_master_volume_db(0.0).is_ok());
    state.set_mono_mode(MonoFoldMode::LeftOnly);
    let frame = match state.apply_monitor_frame(0.75, -0.25) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "处理监听帧失败：{e}");
            return;
        }
    };
    assert!(approx_eq(frame.0, 0.75, 1e-9));
    assert!(approx_eq(frame.1, 0.75, 1e-9));

    let bad = state.apply_monitor_frame(f64::NAN, 0.0);
    assert!(matches!(bad, Err(ControlRoomError::NonFiniteValue { .. })));
}

#[test]
fn validation_rejects_invalid_configs_and_unknown_ids() {
    let mut bad_cfg = ControlRoomConfig::default();
    bad_cfg.default_dim_attenuation_db = 1.0;
    assert!(matches!(
        ControlRoomState::new(bad_cfg),
        Err(ControlRoomError::OutOfRangeDb { .. })
    ));

    let mut zero_targets = ControlRoomConfig::default();
    zero_targets.max_cue_targets = 0;
    assert!(matches!(
        ControlRoomState::new(zero_targets),
        Err(ControlRoomError::ZeroMaxCueTargets)
    ));

    let mut state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let dup = state.register_cue_bus(CueBusConfig {
        id: "cue_a".to_string(),
        label: "重复总线".to_string(),
        talkback_receive_enabled: true,
        talkback_duck_db: -6.0,
    });
    assert!(matches!(
        dup,
        Err(ControlRoomError::DuplicateIdentifier { .. })
    ));

    assert!(matches!(
        state.set_active_source(MonitorSource::CueMonitor("missing".to_string())),
        Err(ControlRoomError::UnknownCueBus { .. })
    ));

    let mut bad_targets = BTreeSet::new();
    bad_targets.insert("unknown_bus".to_string());
    assert!(matches!(
        state.set_talkback_targets(bad_targets),
        Err(ControlRoomError::UnknownCueBus { .. })
    ));

    assert!(matches!(
        state.set_speaker_muted("no_speaker", true),
        Err(ControlRoomError::UnknownSpeaker { .. })
    ));

    assert!(matches!(
        state.set_master_volume_db(50.0),
        Err(ControlRoomError::OutOfRangeDb { .. })
    ));
}

#[test]
fn speaker_gain_ceiling_and_deactivation() {
    let mut state = match build_fixture() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    state.config.max_output_gain_db = 6.0;
    assert!(state.set_master_volume_db(4.0).is_ok());
    assert!(
        state
            .register_speaker(SpeakerOutputState {
                id: "hot_out".to_string(),
                label: "高增益输出".to_string(),
                calibrated_trim_db: 5.0,
                muted: false,
                polarity_inverted: false,
                active: true,
            })
            .is_ok()
    );
    assert!(matches!(
        state.resolve_routing(),
        Err(ControlRoomError::GainExceedsCeiling { .. })
    ));

    assert!(state.set_speaker_active("hot_out", false).is_ok());
    let ok_decision = match state.resolve_routing() {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "关闭超限输出后应可通过校验：{e}");
            return;
        }
    };
    assert!(approx_eq(
        ok_decision
            .speaker_gains_linear
            .get("hot_out")
            .copied()
            .unwrap_or(1.0),
        0.0,
        1e-12
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err = ControlRoomError::UnknownCueBus {
        id: "cue_z".to_string(),
    };
    let text = err.to_string();
    assert!(text.contains("未注册的监听返送总线"));
    assert!(text.contains("cue_z"));
}
