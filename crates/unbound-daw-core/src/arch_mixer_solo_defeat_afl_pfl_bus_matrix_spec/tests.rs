use super::{
    AuditCode, AuxSendSpec, BusId, ChannelId, ChannelKind, ChannelMuteReason, DimTriggerMode,
    ListenBusDestination, ListenBusTapPoint, MatrixPolicyConfig, MixerChannelSpec,
    MixerSoloMatrixEngine, MixerSoloMatrixError, SendId, SendTapMode, SoloDefeatPolicy,
    SoloGroupId, SoloMode, SoloPriorityMode, constant_power_pan, db_to_linear,
};

fn build_studio_engine() -> Result<MixerSoloMatrixEngine, MixerSoloMatrixError> {
    let mut engine = MixerSoloMatrixEngine::new(MatrixPolicyConfig::studio_sip_default())?;

    engine.add_channel(MixerChannelSpec::new(
        ChannelId(100),
        "主输出总线",
        ChannelKind::MasterBus,
    ))?;
    engine.add_channel(MixerChannelSpec::new(
        ChannelId(101),
        "控制室监听",
        ChannelKind::ControlRoomMonitor,
    ))?;

    let mut drum_bus = MixerChannelSpec::new(ChannelId(20), "鼓组编组", ChannelKind::GroupBus);
    drum_bus.output_bus = Some(ChannelId(100));
    engine.add_channel(drum_bus)?;

    let mut reverb_ret =
        MixerChannelSpec::new(ChannelId(30), "大厅混响返回", ChannelKind::AuxFxReturn);
    reverb_ret.output_bus = Some(ChannelId(100));
    engine.add_channel(reverb_ret)?;

    let mut click_track = MixerChannelSpec::new(ChannelId(40), "节拍器轨", ChannelKind::AudioTrack);
    click_track.output_bus = Some(ChannelId(100));
    click_track.defeat_policy = SoloDefeatPolicy::ExplicitSafe;
    engine.add_channel(click_track)?;

    let mut kick = MixerChannelSpec::new(ChannelId(1), "底鼓", ChannelKind::AudioTrack);
    kick.output_bus = Some(ChannelId(20));
    engine.add_channel(kick)?;

    let mut snare = MixerChannelSpec::new(ChannelId(2), "军鼓", ChannelKind::AudioTrack);
    snare.output_bus = Some(ChannelId(20));
    engine.add_channel(snare)?;

    let mut vocal = MixerChannelSpec::new(ChannelId(3), "主唱", ChannelKind::AudioTrack);
    vocal.output_bus = Some(ChannelId(100));
    vocal.fader_db = -6.0;
    vocal.pan = -0.5;
    engine.add_channel(vocal)?;

    engine.add_send(AuxSendSpec {
        id: SendId(1),
        source: ChannelId(3),
        target: ChannelId(30),
        tap_mode: SendTapMode::PostFader,
        level_db: -3.0,
        enabled: true,
        follow_source_solo_mute: true,
    })?;

    engine.add_listen_bus(ListenBusDestination {
        bus_id: BusId(1),
        name: String::from("主监听总线"),
        accepts_pfl: true,
        accepts_afl: true,
        trim_db: 0.0,
        mono_folddown: false,
        enabled: true,
    })?;

    Ok(engine)
}

#[test]
fn test_sip_solo_defeat_and_fx_return_auto_safe() {
    let mut engine = match build_studio_engine() {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化调音台失败：{}", err);
            return;
        }
    };

    assert!(engine.set_channel_solo(ChannelId(3), true).is_ok());
    let snap = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };

    assert!(snap.control_room.solo_in_place_engaged);
    assert_eq!(snap.control_room.active_sip_count, 1);
    assert!(!snap.control_room.listen_bus_active);

    let vocal = match snap.channels.get(&ChannelId(3)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少主唱求值结果");
            return;
        }
    };
    assert!(vocal.main_mix_audible);
    assert_eq!(vocal.mute_reason, ChannelMuteReason::Audible);

    let reverb = match snap.channels.get(&ChannelId(30)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少混响返回求值结果");
            return;
        }
    };
    assert!(reverb.main_mix_audible);
    assert!(reverb.solo_safe_effective);

    let click = match snap.channels.get(&ChannelId(40)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少节拍器轨求值结果");
            return;
        }
    };
    assert!(click.main_mix_audible);
    assert!(click.solo_safe_effective);

    let kick = match snap.channels.get(&ChannelId(1)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少底鼓求值结果");
            return;
        }
    };
    assert!(!kick.main_mix_audible);
    assert_eq!(kick.mute_reason, ChannelMuteReason::SoloInPlaceMuted);

    let send_eval = match snap.sends.get(&SendId(1)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少发送求值结果");
            return;
        }
    };
    assert!(send_eval.audible);
    assert!(send_eval.effective_gain_linear > 0.0);
    assert!(engine.verify_snapshot(&snap).is_ok());
}

#[test]
fn test_sip_group_bus_upstream_and_downstream_escort() {
    let mut engine = match build_studio_engine() {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(engine.set_channel_solo(ChannelId(20), true).is_ok());
    let snap = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };

    assert!(snap.sip_protected_channels.contains(&ChannelId(20)));
    assert!(snap.sip_protected_channels.contains(&ChannelId(1)));
    assert!(snap.sip_protected_channels.contains(&ChannelId(2)));
    assert!(snap.sip_protected_channels.contains(&ChannelId(100)));
    assert!(!snap.sip_protected_channels.contains(&ChannelId(3)));

    let kick_audible = snap.channels.get(&ChannelId(1)).map(|c| c.main_mix_audible);
    let vocal_audible = snap.channels.get(&ChannelId(3)).map(|c| c.main_mix_audible);
    assert_eq!(kick_audible, Some(true));
    assert_eq!(vocal_audible, Some(false));
}

#[test]
fn test_broadcast_pfl_listen_bus_matrix_and_control_room_dim() {
    let mut engine = match MixerSoloMatrixEngine::new(MatrixPolicyConfig::broadcast_pfl_console()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化广播台失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(100),
                "播出主总线",
                ChannelKind::MasterBus,
            ))
            .is_ok()
    );
    let mut mic = MixerChannelSpec::new(ChannelId(1), "主持人话筒", ChannelKind::AudioTrack);
    mic.output_bus = Some(ChannelId(100));
    mic.fader_db = -12.0;
    mic.pan = 0.8;
    assert!(engine.add_channel(mic).is_ok());

    let mut bgm = MixerChannelSpec::new(ChannelId(2), "背景音乐", ChannelKind::AudioTrack);
    bgm.output_bus = Some(ChannelId(100));
    assert!(engine.add_channel(bgm).is_ok());

    assert!(
        engine
            .add_listen_bus(ListenBusDestination {
                bus_id: BusId(10),
                name: String::from("导播耳机监听"),
                accepts_pfl: true,
                accepts_afl: false,
                trim_db: 0.0,
                mono_folddown: false,
                enabled: true,
            })
            .is_ok()
    );

    assert!(engine.set_channel_solo(ChannelId(1), true).is_ok());
    let snap = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };

    assert!(!snap.control_room.solo_in_place_engaged);
    assert!(snap.control_room.listen_bus_active);
    assert_eq!(snap.control_room.active_pfl_count, 1);
    assert!(snap.control_room.main_program_dimmed);
    assert!(!snap.control_room.main_program_replaced);
    assert!((snap.control_room.control_room_dim_db - (-18.0)).abs() < 1.0e-9);

    let bgm_audible = snap.channels.get(&ChannelId(2)).map(|c| c.main_mix_audible);
    assert_eq!(bgm_audible, Some(true));

    assert_eq!(snap.listen_crosspoints.len(), 1);
    let cp = &snap.listen_crosspoints[0];
    assert_eq!(cp.source_channel, ChannelId(1));
    assert_eq!(cp.destination_bus, BusId(10));
    assert_eq!(cp.tap_point, ListenBusTapPoint::PreFaderPrePan);
    assert!(cp.mono_summed);
    assert!((cp.left_gain - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-9);
    assert!((cp.right_gain - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-9);
}

#[test]
fn test_mastering_afl_preserves_fader_pan_and_replaces_main() {
    let mut engine = match MixerSoloMatrixEngine::new(MatrixPolicyConfig::mastering_afl_console()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化母带台失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(100),
                "母带主总线",
                ChannelKind::MasterBus,
            ))
            .is_ok()
    );
    let mut stem = MixerChannelSpec::new(ChannelId(5), "弦乐分轨", ChannelKind::AudioTrack);
    stem.output_bus = Some(ChannelId(100));
    stem.fader_db = -6.0;
    stem.pan = 0.5;
    stem.phase_invert = true;
    assert!(engine.add_channel(stem).is_ok());

    assert!(
        engine
            .add_listen_bus(ListenBusDestination {
                bus_id: BusId(20),
                name: String::from("母带监听总线"),
                accepts_pfl: false,
                accepts_afl: true,
                trim_db: 0.0,
                mono_folddown: false,
                enabled: true,
            })
            .is_ok()
    );

    assert!(engine.set_channel_solo(ChannelId(5), true).is_ok());
    let snap = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };

    assert!(snap.control_room.main_program_replaced);
    assert_eq!(snap.control_room.main_program_gain_linear, 0.0);
    assert_eq!(snap.control_room.active_afl_count, 1);
    assert_eq!(snap.listen_crosspoints.len(), 1);

    let cp = &snap.listen_crosspoints[0];
    let (pl, pr) = constant_power_pan(0.5);
    let want_l = -db_to_linear(-6.0) * pl;
    let want_r = -db_to_linear(-6.0) * pr;
    assert_eq!(cp.tap_point, ListenBusTapPoint::PostFaderPostPan);
    assert!(cp.phase_inverted);
    assert!(!cp.mono_summed);
    assert!((cp.left_gain - want_l).abs() < 1.0e-9);
    assert!((cp.right_gain - want_r).abs() < 1.0e-9);
}

#[test]
fn test_vca_cascade_solo_mute_and_solo_group_link() {
    let mut engine = match MixerSoloMatrixEngine::new(MatrixPolicyConfig::studio_sip_default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(100),
                "主输出",
                ChannelKind::MasterBus,
            ))
            .is_ok()
    );
    let mut vca = MixerChannelSpec::new(ChannelId(50), "人声压控", ChannelKind::VcaMaster);
    vca.fader_db = -3.0;
    assert!(engine.add_channel(vca).is_ok());

    let mut lead = MixerChannelSpec::new(ChannelId(1), "领唱", ChannelKind::AudioTrack);
    lead.output_bus = Some(ChannelId(100));
    lead.vca_master = Some(ChannelId(50));
    lead.solo_group = Some(SoloGroupId(7));
    lead.fader_db = -3.0;
    assert!(engine.add_channel(lead).is_ok());

    let mut harmony = MixerChannelSpec::new(ChannelId(2), "和声", ChannelKind::AudioTrack);
    harmony.output_bus = Some(ChannelId(100));
    harmony.solo_group = Some(SoloGroupId(7));
    assert!(engine.add_channel(harmony).is_ok());

    let mut bass = MixerChannelSpec::new(ChannelId(3), "贝斯", ChannelKind::AudioTrack);
    bass.output_bus = Some(ChannelId(100));
    assert!(engine.add_channel(bass).is_ok());

    assert!(engine.set_channel_solo(ChannelId(50), true).is_ok());
    let snap = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };

    let lead_res = match snap.channels.get(&ChannelId(1)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少领唱结果");
            return;
        }
    };
    assert!(lead_res.effective_solo_active);
    assert!(lead_res.main_mix_audible);
    assert!((lead_res.effective_fader_db - (-6.0)).abs() < 1.0e-9);

    let bass_res = match snap.channels.get(&ChannelId(3)) {
        Some(v) => v,
        None => {
            assert!(false, "缺少贝斯结果");
            return;
        }
    };
    assert!(!bass_res.main_mix_audible);

    assert_eq!(engine.clear_all_solos(), 1);
    assert!(engine.set_channel_mute(ChannelId(50), true).is_ok());
    let snap_muted = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };
    let lead_muted = snap_muted
        .channels
        .get(&ChannelId(1))
        .map(|c| c.mute_reason);
    assert_eq!(lead_muted, Some(ChannelMuteReason::VcaCascadeMute));

    assert!(engine.set_channel_mute(ChannelId(50), false).is_ok());
    assert!(engine.set_channel_solo(ChannelId(1), true).is_ok());
    let snap_group = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };
    let harmony_solo = snap_group
        .channels
        .get(&ChannelId(2))
        .map(|c| c.effective_solo_active);
    assert_eq!(harmony_solo, Some(true));
}

#[test]
fn test_exclusive_and_destructive_solo_behavior() {
    let mut cfg = MatrixPolicyConfig::studio_sip_default();
    cfg.priority_mode = SoloPriorityMode::Exclusive;
    let mut engine = match MixerSoloMatrixEngine::new(cfg) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(1),
                "吉他左",
                ChannelKind::AudioTrack,
            ))
            .is_ok()
    );
    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(2),
                "吉他右",
                ChannelKind::AudioTrack,
            ))
            .is_ok()
    );

    assert!(engine.set_channel_solo(ChannelId(1), true).is_ok());
    assert!(engine.set_channel_solo(ChannelId(2), true).is_ok());
    assert_eq!(
        engine.channel(ChannelId(1)).map(|c| c.solo_active),
        Some(false)
    );
    assert_eq!(
        engine.channel(ChannelId(2)).map(|c| c.solo_active),
        Some(true)
    );
}

#[test]
fn test_cycle_detection_and_validation_errors_in_chinese() {
    let mut engine = match MixerSoloMatrixEngine::new(MatrixPolicyConfig::studio_sip_default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(10),
                "编组甲",
                ChannelKind::GroupBus,
            ))
            .is_ok()
    );
    let mut bus_b = MixerChannelSpec::new(ChannelId(11), "编组乙", ChannelKind::GroupBus);
    bus_b.output_bus = Some(ChannelId(10));
    assert!(engine.add_channel(bus_b).is_ok());

    let cycle_err = engine.add_send(AuxSendSpec {
        id: SendId(99),
        source: ChannelId(10),
        target: ChannelId(11),
        tap_mode: SendTapMode::PostFader,
        level_db: 0.0,
        enabled: true,
        follow_source_solo_mute: true,
    });
    match cycle_err {
        Err(MixerSoloMatrixError::RoutingCycleDetected { path }) => {
            assert!(path.len() >= 3);
            let msg = MixerSoloMatrixError::RoutingCycleDetected { path }.message_zh();
            assert!(msg.contains("闭环"));
        }
        other => {
            assert!(false, "应当拦截路由闭环，实际返回：{:?}", other);
        }
    }

    let mut bad_cfg = MatrixPolicyConfig::studio_sip_default();
    bad_cfg.listen_dim_attenuation_db = 5.0;
    let cfg_err = MixerSoloMatrixEngine::new(bad_cfg);
    match cfg_err {
        Err(err) => assert!(err.message_zh().contains("监听衰减量")),
        Ok(_) => assert!(false, "应当拒绝正值衰减配置"),
    }

    assert!(
        engine
            .add_channel(MixerChannelSpec::new(
                ChannelId(101),
                "控制室",
                ChannelKind::ControlRoomMonitor,
            ))
            .is_ok()
    );
    let cr_err = engine.set_channel_solo(ChannelId(101), true);
    match cr_err {
        Err(MixerSoloMatrixError::SoloOperationDenied { .. }) => {}
        other => assert!(false, "应当禁止控制室独奏，实际返回：{:?}", other),
    }
}

#[test]
fn test_mixed_mode_audit_and_snapshot_tamper_detection() {
    let mut engine = match build_studio_engine() {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .set_channel_solo_mode_override(ChannelId(1), Some(SoloMode::Pfl))
            .is_ok()
    );
    assert!(engine.set_channel_solo(ChannelId(1), true).is_ok());
    assert!(engine.set_channel_solo(ChannelId(3), true).is_ok());
    assert!(engine.set_channel_mute(ChannelId(3), true).is_ok());

    let snap = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };

    assert!(
        snap.audit_findings
            .iter()
            .any(|f| f.code == AuditCode::MixedSipAndListenBusModes)
    );
    assert!(
        snap.audit_findings
            .iter()
            .any(|f| f.code == AuditCode::SoloActiveOnMutedChannel)
    );

    let mut tampered = snap.clone();
    tampered.fingerprint ^= 0x55aa;
    match engine.verify_snapshot(&tampered) {
        Err(MixerSoloMatrixError::SnapshotMismatch { .. }) => {}
        other => assert!(false, "应当检测到快照指纹篡改，实际返回：{:?}", other),
    }

    assert!(engine.remove_listen_bus(BusId(1)).is_ok());
    let snap_no_dest = match engine.evaluate() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "求值失败：{}", err);
            return;
        }
    };
    assert!(
        snap_no_dest
            .audit_findings
            .iter()
            .any(|f| f.code == AuditCode::ListenBusWithoutDestination)
    );

    let mut cfg = engine.config().clone();
    cfg.listen_dim_mode = DimTriggerMode::Never;
    assert!(engine.update_config(cfg).is_ok());
    assert!(
        engine
            .set_solo_defeat(ChannelId(2), SoloDefeatPolicy::ExplicitSafe)
            .is_ok()
    );
    assert!(
        engine
            .set_channel_fader_pan(ChannelId(2), -3.0, 0.25)
            .is_ok()
    );
    assert!(engine.remove_send(SendId(1)).is_ok());
    assert!(engine.remove_channel(ChannelId(40)).is_ok());
    assert_eq!(engine.send_count(), 0);
    assert_eq!(engine.listen_bus_count(), 0);
}
