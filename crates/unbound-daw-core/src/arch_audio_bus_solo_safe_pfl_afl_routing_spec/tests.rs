use super::*;

fn setup_standard_console() -> BusRoutingEngine {
    let mut engine = match BusRoutingEngine::new(SoloEngineConfig::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            loop {}
        }
    };
    let ok = engine
        .register_bus(BusNodeId(1), "主输出", BusKind::MasterOut)
        .and_then(|_| engine.register_bus(BusNodeId(2), "控制室", BusKind::ControlRoom))
        .and_then(|_| engine.register_bus(BusNodeId(3), "监听总线", BusKind::ListenBus))
        .and_then(|_| engine.register_bus(BusNodeId(10), "鼓组编组", BusKind::SubgroupBus))
        .and_then(|_| engine.register_bus(BusNodeId(11), "底鼓", BusKind::AudioTrack))
        .and_then(|_| engine.register_bus(BusNodeId(12), "军鼓", BusKind::AudioTrack))
        .and_then(|_| engine.register_bus(BusNodeId(13), "人声", BusKind::AudioTrack))
        .and_then(|_| engine.register_bus(BusNodeId(14), "合成器", BusKind::InstrumentTrack))
        .and_then(|_| engine.register_bus(BusNodeId(20), "混响返回", BusKind::AuxFxReturn))
        .and_then(|_| engine.register_bus(BusNodeId(30), "全鼓VCA", BusKind::VcaMaster));
    assert!(ok.is_ok());

    let routes = engine
        .add_route_edge(
            RouteEdgeId(1),
            BusNodeId(11),
            BusNodeId(10),
            RoutingEdgeKind::SubgroupFeed,
            0,
            0,
        )
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(2),
                BusNodeId(12),
                BusNodeId(10),
                RoutingEdgeKind::SubgroupFeed,
                0,
                0,
            )
        })
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(3),
                BusNodeId(10),
                BusNodeId(1),
                RoutingEdgeKind::MainFeed,
                0,
                0,
            )
        })
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(4),
                BusNodeId(13),
                BusNodeId(1),
                RoutingEdgeKind::MainFeed,
                0,
                0,
            )
        })
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(5),
                BusNodeId(14),
                BusNodeId(1),
                RoutingEdgeKind::MainFeed,
                0,
                0,
            )
        })
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(6),
                BusNodeId(13),
                BusNodeId(20),
                RoutingEdgeKind::AuxSendPostFader,
                -600,
                0,
            )
        })
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(7),
                BusNodeId(20),
                BusNodeId(1),
                RoutingEdgeKind::MainFeed,
                0,
                0,
            )
        })
        .and_then(|_| {
            engine.add_route_edge(
                RouteEdgeId(8),
                BusNodeId(30),
                BusNodeId(11),
                RoutingEdgeKind::VcaControl,
                0,
                0,
            )
        });
    assert!(routes.is_ok());

    let sb = engine.register_solo_bus(
        SoloBusId(1),
        "主独奏监听",
        ListenBusRouteMode::ControlRoomDim,
        Some(BusNodeId(2)),
        Some(BusNodeId(3)),
    );
    assert!(sb.is_ok());
    assert!(
        engine
            .assign_bus_to_solo_bus(BusNodeId(11), Some(SoloBusId(1)))
            .is_ok()
    );
    assert!(
        engine
            .assign_bus_to_solo_bus(BusNodeId(12), Some(SoloBusId(1)))
            .is_ok()
    );
    assert!(
        engine
            .assign_bus_to_solo_bus(BusNodeId(13), Some(SoloBusId(1)))
            .is_ok()
    );
    engine
}

#[test]
fn id_display_and_enum_labels_are_populated() {
    assert_eq!(format!("{}", BusNodeId(7)), "母线#7");
    assert_eq!(format!("{}", SoloBusId(2)), "独奏总线#2");
    assert_eq!(format!("{}", RouteEdgeId(9)), "路由边#9");
    assert_eq!(format!("{}", SnapshotId(4)), "快照#4");
    assert_eq!(AuditEventId(3).0, 3);
    assert_eq!(BusKind::AuxFxReturn.label(), "效果返回母线");
    assert_eq!(SoloMode::Pfl.label(), "推子前监听PFL");
    assert_eq!(SoloSafePolicy::ManualLocked.label(), "手动锁定保护");
    assert_eq!(FaderTapPoint::PostFaderPostPan.label(), "推子后声像后");
    assert_eq!(MuteReason::SoloInPlaceImplicit.label(), "原位独奏隐式静音");
    assert_eq!(ListenBusRouteMode::ControlRoomDim.label(), "控制室衰减叠加");
    assert_eq!(RoutingEdgeKind::PflTap.label(), "PFL推子前抽头");
}

#[test]
fn config_validation_rejects_invalid_limits_and_gains() {
    let mut cfg = SoloEngineConfig::default();
    assert!(cfg.validate().is_ok());
    cfg.control_room_dim_db_hundredths = 100;
    assert_eq!(
        cfg.validate(),
        Err(RoutingSpecError::InvalidDimAttenuationDb(100))
    );
    cfg.control_room_dim_db_hundredths = -1800;
    cfg.max_buses = 0;
    assert_eq!(
        cfg.validate(),
        Err(RoutingSpecError::BusLimitExceeded { limit: 0 })
    );
    cfg.max_buses = 10;
    cfg.max_edges = 0;
    assert_eq!(
        cfg.validate(),
        Err(RoutingSpecError::EdgeLimitExceeded { limit: 0 })
    );
    cfg.max_edges = 10;
    cfg.max_solo_buses = 0;
    assert_eq!(
        cfg.validate(),
        Err(RoutingSpecError::SoloBusLimitExceeded { limit: 0 })
    );
    cfg.max_solo_buses = 2;
    cfg.max_snapshots = 0;
    assert_eq!(
        cfg.validate(),
        Err(RoutingSpecError::SnapshotLimitExceeded { limit: 0 })
    );
    assert!(validate_gain_db(-13000).is_err());
    assert!(validate_pan(120).is_err());
    assert!(validate_trim_db(3000).is_err());
    assert!(validate_safety_ceiling_db(2000).is_err());
    assert!(validate_sample_rate(4000).is_err());
    assert!(validate_block_size(4).is_err());
}

#[test]
fn dsp_math_helpers_convert_db_pan_and_clamp() {
    assert_eq!(db_hundredths_to_linear(-12000), 0.0);
    assert!((db_hundredths_to_linear(0) - 1.0).abs() < 1.0e-9);
    assert!((db_hundredths_to_linear(-600) - 0.501187).abs() < 1.0e-4);
    assert_eq!(linear_to_db_hundredths(0.0), -12000);
    assert_eq!(linear_to_db_hundredths(1.0), 0);
    assert_eq!(linear_to_db_hundredths(f64::NAN), -12000);

    let (cl, cr) = equal_power_pan_gains(0);
    assert!((cl - cr).abs() < 1.0e-9);
    let (ll, lr) = equal_power_pan_gains(-100);
    assert!((ll - 1.0).abs() < 1.0e-9 && lr.abs() < 1.0e-9);
    let (rl, rr) = equal_power_pan_gains(100);
    assert!(rl.abs() < 1.0e-9 && (rr - 1.0).abs() < 1.0e-9);

    assert_eq!(apply_safety_clamp(2.5, 1.5), (1.5, true));
    assert_eq!(apply_safety_clamp(-2.5, 1.5), (-1.5, true));
    assert_eq!(apply_safety_clamp(0.5, 1.5), (0.5, false));
    assert_eq!(apply_safety_clamp(f64::INFINITY, 1.5), (0.0, true));
    assert_eq!(crossfade_samples_for_ms_tenths(48000, 50), 240);
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = vec![
        RoutingSpecError::EmptyBusName,
        RoutingSpecError::EmptySoloBusName,
        RoutingSpecError::EmptySnapshotLabel,
        RoutingSpecError::DuplicateBusId(1),
        RoutingSpecError::UnknownBusId(2),
        RoutingSpecError::DuplicateRouteEdgeId(3),
        RoutingSpecError::UnknownRouteEdgeId(4),
        RoutingSpecError::DuplicateSoloBusId(5),
        RoutingSpecError::UnknownSoloBusId(6),
        RoutingSpecError::SelfLoopForbidden(7),
        RoutingSpecError::CycleDetected { from: 1, to: 2 },
        RoutingSpecError::BusLimitExceeded { limit: 16 },
        RoutingSpecError::EdgeLimitExceeded { limit: 32 },
        RoutingSpecError::SoloBusLimitExceeded { limit: 4 },
        RoutingSpecError::MasterCannotBeRemoved(1),
        RoutingSpecError::InvalidGainDb(9999),
        RoutingSpecError::InvalidDimAttenuationDb(100),
        RoutingSpecError::InvalidPan(200),
        RoutingSpecError::InvalidTrimDb(9000),
        RoutingSpecError::InvalidSafetyCeilingDb(5000),
        RoutingSpecError::InvalidSampleRate(123),
        RoutingSpecError::InvalidBlockSize(1),
        RoutingSpecError::SnapshotNotFound(9),
        RoutingSpecError::SnapshotLimitExceeded { limit: 2 },
        RoutingSpecError::InvalidTapPointForMode {
            mode_code: 1,
            tap_code: 4,
        },
        RoutingSpecError::SoloSafeConflict {
            bus_id: 1,
            reason: "冲突".to_string(),
        },
        RoutingSpecError::VcaCannotHaveAudioTap(30),
        RoutingSpecError::ControlRoomCannotSolo(2),
        RoutingSpecError::IncompatibleBusKindForSoloBus(11),
        RoutingSpecError::EmptyListenTargets,
        RoutingSpecError::SampleLengthMismatch {
            target_len: 64,
            actual_len: 32,
        },
        RoutingSpecError::NonFiniteSampleDetected {
            bus_id: 11,
            frame: 3,
        },
        RoutingSpecError::RouteAlreadyExists {
            source: 11,
            target: 10,
        },
    ];
    for err in errors {
        let msg = format!("{}", err);
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn register_and_remove_bus_enforces_master_and_cleanup() {
    let mut engine = setup_standard_console();
    assert_eq!(engine.bus_count(), 10);
    assert_eq!(engine.master_bus_id(), Some(BusNodeId(1)));
    assert_eq!(
        engine.register_bus(BusNodeId(11), "重复", BusKind::AudioTrack),
        Err(RoutingSpecError::DuplicateBusId(11))
    );
    assert_eq!(
        engine.remove_bus(BusNodeId(1)),
        Err(RoutingSpecError::MasterCannotBeRemoved(1))
    );
    assert!(engine.remove_bus(BusNodeId(14)).is_ok());
    assert_eq!(engine.bus_count(), 9);
    assert_eq!(engine.edge_count(), 7);
    assert!(engine.bus(BusNodeId(14)).is_none());
}

#[test]
fn route_edge_validation_blocks_self_loop_cycles_and_vca_audio() {
    let mut engine = setup_standard_console();
    assert_eq!(
        engine.add_route_edge(
            RouteEdgeId(90),
            BusNodeId(11),
            BusNodeId(11),
            RoutingEdgeKind::MainFeed,
            0,
            0,
        ),
        Err(RoutingSpecError::SelfLoopForbidden(11))
    );
    assert_eq!(
        engine.add_route_edge(
            RouteEdgeId(91),
            BusNodeId(1),
            BusNodeId(10),
            RoutingEdgeKind::SubgroupFeed,
            0,
            0,
        ),
        Err(RoutingSpecError::CycleDetected { from: 1, to: 10 })
    );
    assert_eq!(
        engine.add_route_edge(
            RouteEdgeId(92),
            BusNodeId(30),
            BusNodeId(1),
            RoutingEdgeKind::MainFeed,
            0,
            0,
        ),
        Err(RoutingSpecError::VcaCannotHaveAudioTap(30))
    );
    assert_eq!(
        engine.add_route_edge(
            RouteEdgeId(93),
            BusNodeId(11),
            BusNodeId(10),
            RoutingEdgeKind::SubgroupFeed,
            0,
            0,
        ),
        Err(RoutingSpecError::RouteAlreadyExists {
            source: 11,
            target: 10
        })
    );
    assert!(engine.set_edge_enabled(RouteEdgeId(5), false).is_ok());
    assert!(engine.set_edge_send_level_db(RouteEdgeId(6), -1200).is_ok());
}

#[test]
fn sip_solo_mutes_non_solo_tracks_and_preserves_safe_fx_return() {
    let mut engine = setup_standard_console();
    let before = engine.compute_effective_decisions();
    assert!(
        engine
            .set_bus_solo(BusNodeId(13), true, Some(SoloMode::Sip))
            .is_ok()
    );
    let after = engine.compute_effective_decisions();

    let vocal = after.get(&BusNodeId(13));
    assert!(vocal.is_some_and(|d| d.is_audible_on_main && !d.implicit_muted_by_sip));

    let kick = after.get(&BusNodeId(11));
    assert!(kick.is_some_and(|d| !d.is_audible_on_main && d.implicit_muted_by_sip));

    let fx_return = after.get(&BusNodeId(20));
    assert!(fx_return.is_some_and(|d| d.is_audible_on_main && d.effective_solo_safe));

    let (newly_muted, released) = engine.diff_implicit_mutes(&before, &after);
    assert!(newly_muted.contains(&BusNodeId(11)));
    assert!(newly_muted.contains(&BusNodeId(12)));
    assert!(released.is_empty());

    assert_eq!(engine.clear_all_solos(), 1);
    let cleared = engine.compute_effective_decisions();
    assert!(
        cleared
            .get(&BusNodeId(11))
            .is_some_and(|d| d.is_audible_on_main)
    );
}

#[test]
fn exclusive_sip_clears_previous_solos_and_protects_control_room() {
    let mut engine = setup_standard_console();
    assert_eq!(
        engine.set_bus_solo(BusNodeId(2), true, Some(SoloMode::Sip)),
        Err(RoutingSpecError::ControlRoomCannotSolo(2))
    );
    assert!(
        engine
            .set_bus_solo(BusNodeId(11), true, Some(SoloMode::Sip))
            .is_ok()
    );
    assert!(
        engine
            .set_bus_solo(BusNodeId(12), true, Some(SoloMode::Sip))
            .is_ok()
    );
    assert_eq!(engine.active_solo_ids().len(), 2);

    assert!(
        engine
            .set_bus_solo(BusNodeId(13), true, Some(SoloMode::ExclusiveSip))
            .is_ok()
    );
    let active = engine.active_solo_ids();
    assert_eq!(active.len(), 1);
    assert!(active.contains(&BusNodeId(13)));
}

#[test]
fn solo_safe_policy_and_master_bypass_conflict() {
    let mut engine = setup_standard_console();
    assert_eq!(
        engine.set_bus_solo_safe(BusNodeId(1), SoloSafePolicy::TemporaryBypass),
        Err(RoutingSpecError::SoloSafeConflict {
            bus_id: 1,
            reason: "主输出母线不允许临时旁路独奏保护".to_string(),
        })
    );
    assert!(
        engine
            .set_bus_solo_safe(BusNodeId(14), SoloSafePolicy::ManualLocked)
            .is_ok()
    );
    assert!(
        engine
            .set_bus_solo(BusNodeId(13), true, Some(SoloMode::Sip))
            .is_ok()
    );
    let decs = engine.compute_effective_decisions();
    assert!(
        decs.get(&BusNodeId(14))
            .is_some_and(|d| d.is_audible_on_main && d.effective_solo_safe)
    );
}

#[test]
fn pfl_and_afl_tap_compatibility_and_global_mode_switch() {
    let mut engine = setup_standard_console();
    engine.set_global_solo_mode(SoloMode::Pfl);
    assert_eq!(engine.global_mode(), SoloMode::Pfl);
    assert_eq!(
        engine.set_bus_tap_override(BusNodeId(11), Some(FaderTapPoint::PostMute)),
        Err(RoutingSpecError::InvalidTapPointForMode {
            mode_code: SoloMode::Pfl.code(),
            tap_code: FaderTapPoint::PostMute.code(),
        })
    );
    assert!(
        engine
            .set_bus_tap_override(BusNodeId(11), Some(FaderTapPoint::PreInsertPreFader))
            .is_ok()
    );
    engine.set_global_solo_mode(SoloMode::Afl);
    assert_eq!(
        engine.bus(BusNodeId(11)).map(|b| b.effective_tap_point()),
        Some(FaderTapPoint::PostFaderPostPan)
    );
}

#[test]
fn pfl_listen_bus_ignores_fader_and_mute_while_dimming_room() {
    let mut engine = setup_standard_console();
    assert!(engine.set_bus_fader_db(BusNodeId(11), -2400).is_ok());
    assert!(engine.set_bus_mute(BusNodeId(11), true).is_ok());
    assert!(engine.set_solo_bus_dim_db(SoloBusId(1), -1200).is_ok());
    assert!(
        engine
            .set_bus_solo(BusNodeId(11), true, Some(SoloMode::Pfl))
            .is_ok()
    );
    assert!(engine.is_control_room_dimmed());

    let mut inputs = BTreeMap::new();
    inputs.insert(BusNodeId(11), StereoBlock::from_constant(64, 0.8, 0.8));
    inputs.insert(BusNodeId(13), StereoBlock::from_constant(64, 0.2, 0.2));

    let out = match engine.evaluate_mix_block(48000, 64, &inputs) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "混音评估失败: {}", err);
            return;
        }
    };
    assert!(out.control_room_dimmed);
    assert!(out.listen_override_active);
    let sb = out.solo_bus_outputs.get(&SoloBusId(1));
    assert!(sb.is_some_and(|b| (b.left[0] - 0.8).abs() < 1.0e-5));
}

#[test]
fn afl_listen_bus_respects_fader_and_pan_with_mono_folddown() {
    let mut engine = setup_standard_console();
    assert!(engine.set_bus_fader_db(BusNodeId(13), -600).is_ok());
    assert!(engine.set_bus_pan(BusNodeId(13), -100).is_ok());
    assert!(engine.set_solo_bus_trim_db(SoloBusId(1), 0).is_ok());
    assert!(
        engine
            .set_solo_bus_mono_folddown(SoloBusId(1), true)
            .is_ok()
    );
    assert!(
        engine
            .set_bus_solo(BusNodeId(13), true, Some(SoloMode::Afl))
            .is_ok()
    );

    let mut inputs = BTreeMap::new();
    inputs.insert(BusNodeId(13), StereoBlock::from_constant(64, 1.0, 0.0));
    let out = match engine.evaluate_mix_block(48000, 64, &inputs) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "混音评估失败: {}", err);
            return;
        }
    };
    let sb = out.solo_bus_outputs.get(&SoloBusId(1));
    assert!(sb.is_some_and(|b| (b.left[0] - b.right[0]).abs() < 1.0e-9 && b.left[0] > 0.2));
}

#[test]
fn mix_block_rejects_bad_length_and_non_finite_samples() {
    let mut engine = setup_standard_console();
    let mut bad_len = BTreeMap::new();
    bad_len.insert(BusNodeId(11), StereoBlock::silence(32));
    assert_eq!(
        engine.evaluate_mix_block(48000, 64, &bad_len),
        Err(RoutingSpecError::SampleLengthMismatch {
            target_len: 64,
            actual_len: 32
        })
    );

    let mut bad_num = BTreeMap::new();
    let mut block = StereoBlock::silence(64);
    block.left[5] = f64::NAN;
    bad_num.insert(BusNodeId(11), block);
    assert_eq!(
        engine.evaluate_mix_block(48000, 64, &bad_num),
        Err(RoutingSpecError::NonFiniteSampleDetected {
            bus_id: 11,
            frame: 5
        })
    );
}

#[test]
fn vca_mute_and_parent_subgroup_mute_propagate_to_members() {
    let mut engine = setup_standard_console();
    assert!(engine.set_bus_mute(BusNodeId(30), true).is_ok());
    let decs = engine.compute_effective_decisions();
    assert!(
        decs.get(&BusNodeId(11))
            .is_some_and(|d| d.mute_reasons.contains(&MuteReason::VcaMuted))
    );

    assert!(engine.set_bus_mute(BusNodeId(30), false).is_ok());
    assert!(engine.set_bus_mute(BusNodeId(10), true).is_ok());
    let decs2 = engine.compute_effective_decisions();
    assert!(
        decs2
            .get(&BusNodeId(12))
            .is_some_and(|d| d.mute_reasons.contains(&MuteReason::ParentBusMuted))
    );
}

#[test]
fn snapshot_save_restore_delete_and_topology_summary() {
    let mut engine = setup_standard_console();
    engine.advance_tick(12);
    assert_eq!(engine.current_tick(), 12);
    let snap_id = match engine.save_snapshot("初始混音") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "保存快照失败: {}", err);
            return;
        }
    };
    assert_eq!(engine.snapshot_count(), 1);
    assert!(
        engine
            .set_bus_solo(BusNodeId(13), true, Some(SoloMode::Sip))
            .is_ok()
    );
    assert!(engine.set_bus_trim_db(BusNodeId(13), 300).is_ok());

    assert!(engine.restore_snapshot(snap_id).is_ok());
    assert!(engine.active_solo_ids().is_empty());
    assert_eq!(
        engine.bus(BusNodeId(13)).map(|b| b.trim_db_hundredths),
        Some(0)
    );

    let diag = engine.validate_topology();
    assert!(!diag.cycles_detected);
    assert_eq!(diag.total_buses, 10);
    assert!(!diag.topological_order.is_empty());
    assert!(diag.solo_safe_protected_buses >= 3);

    let summary = engine.export_routing_summary();
    assert_eq!(summary.len(), 10);
    engine.reset_all_meters();
    assert!(engine.delete_snapshot(snap_id).is_ok());
    assert_eq!(engine.snapshot_count(), 0);
}
