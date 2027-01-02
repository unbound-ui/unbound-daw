use super::{
    BusId, BusNode, CascadePolicy, FolderMode, GuardError, MuteOrigin, NestingGuardConfig,
    SoloMode, SoloOrigin, TrackFolderBusGraph, TrackId, TrackKind, TrackNode,
};

fn build_folder(id: u64, name: &str, parent: Option<u64>) -> TrackNode {
    let mut node = TrackNode::new(TrackId(id), name, TrackKind::Folder);
    node.parent_id = parent.map(TrackId);
    node
}

fn build_audio(id: u64, name: &str, parent: Option<u64>) -> TrackNode {
    let mut node = TrackNode::new(TrackId(id), name, TrackKind::Audio);
    node.parent_id = parent.map(TrackId);
    node
}

#[test]
fn config_validation_rejects_invalid_values_with_chinese_errors() {
    let mut cfg = NestingGuardConfig::default();
    cfg.max_nesting_depth = 0;
    let err = TrackFolderBusGraph::new(cfg.clone()).err();
    assert!(matches!(err, Some(GuardError::InvalidMaxDepth(0))));
    if let Some(e) = err {
        assert!(e.to_string().contains("嵌套深度"));
    }

    cfg.max_nesting_depth = 8;
    cfg.max_bus_chain_depth = 0;
    let err = TrackFolderBusGraph::new(cfg.clone()).err();
    assert!(matches!(err, Some(GuardError::InvalidMaxBusChainDepth(0))));

    cfg.max_bus_chain_depth = 4;
    cfg.max_tracks_per_folder = 0;
    let err = TrackFolderBusGraph::new(cfg.clone()).err();
    assert!(matches!(
        err,
        Some(GuardError::InvalidMaxTracksPerFolder(0))
    ));

    cfg.max_tracks_per_folder = 32;
    cfg.solo_dim_db_tenths = -700;
    let err = TrackFolderBusGraph::new(cfg).err();
    assert!(matches!(err, Some(GuardError::InvalidSoloDimDb(-700))));
    if let Some(e) = err {
        assert!(e.to_string().contains("独奏衰减"));
    }
}

#[test]
fn track_nesting_depth_guard_enforces_limits_and_types() {
    let mut cfg = NestingGuardConfig::default();
    cfg.max_nesting_depth = 3;
    let mut graph = match TrackFolderBusGraph::new(cfg) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(
        graph
            .add_track(TrackNode::new(TrackId(1), "主轨", TrackKind::Master))
            .is_ok()
    );
    assert!(graph.add_track(build_folder(10, "根文件夹", None)).is_ok());
    assert!(
        graph
            .add_track(build_folder(11, "二级文件夹", Some(10)))
            .is_ok()
    );
    assert!(
        graph
            .add_track(build_folder(12, "三级文件夹", Some(11)))
            .is_ok()
    );
    assert!(
        graph
            .add_track(build_audio(13, "叶子音轨", Some(12)))
            .is_ok()
    );

    let too_deep = graph.add_track(build_audio(14, "超深音轨", Some(12)));
    assert!(matches!(too_deep, Ok(())));

    assert!(
        graph
            .add_track(build_folder(15, "边界文件夹", Some(12)))
            .is_ok()
    );
    let overflow = graph.add_track(build_audio(16, "越界音轨", Some(15)));
    assert!(matches!(
        overflow,
        Err(GuardError::DepthLimitExceeded {
            track_id: 16,
            computed_depth: 4,
            max_depth: 3
        })
    ));

    let bad_parent = graph.add_track(build_audio(17, "非文件夹子轨", Some(13)));
    assert!(matches!(bad_parent, Err(GuardError::ParentNotFolder(13))));

    let mut master_child = TrackNode::new(TrackId(2), "副主轨", TrackKind::Master);
    master_child.parent_id = Some(TrackId(10));
    assert!(matches!(
        graph.add_track(master_child),
        Err(GuardError::MasterCannotHaveParent(2))
    ));

    let self_parent = build_folder(18, "自引用", Some(18));
    assert!(matches!(
        graph.add_track(self_parent),
        Err(GuardError::SelfParenting(18))
    ));
}

#[test]
fn reparent_checks_subtree_height_and_prevents_cycles_atomically() {
    let mut cfg = NestingGuardConfig::default();
    cfg.max_nesting_depth = 3;
    let mut graph = match TrackFolderBusGraph::new(cfg) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(graph.add_track(build_folder(1, "A", None)).is_ok());
    assert!(graph.add_track(build_folder(2, "B", Some(1))).is_ok());
    assert!(graph.add_track(build_folder(3, "C", Some(2))).is_ok());

    assert!(graph.add_track(build_folder(10, "X", None)).is_ok());
    assert!(graph.add_track(build_audio(11, "Y", Some(10))).is_ok());

    let cycle_err = graph.reparent_track(TrackId(1), Some(TrackId(3)));
    assert!(matches!(
        cycle_err,
        Err(GuardError::HierarchyCycleDetected { start_id: 1, .. })
    ));
    assert_eq!(graph.track(TrackId(1)).and_then(|t| t.parent_id), None);

    let depth_err = graph.reparent_track(TrackId(10), Some(TrackId(3)));
    assert!(matches!(
        depth_err,
        Err(GuardError::DepthLimitExceeded {
            track_id: 10,
            computed_depth: 4,
            max_depth: 3
        })
    ));
    assert_eq!(graph.track(TrackId(10)).and_then(|t| t.parent_id), None);

    let ok_move = graph.reparent_track(TrackId(10), Some(TrackId(2)));
    assert_eq!(ok_move, Ok(3));
    assert_eq!(
        graph.track(TrackId(10)).and_then(|t| t.parent_id),
        Some(TrackId(2))
    );
}

#[test]
fn bus_feedback_cycle_and_chain_depth_guards_work() {
    let mut cfg = NestingGuardConfig::default();
    cfg.max_bus_chain_depth = 2;
    let mut graph = match TrackFolderBusGraph::new(cfg) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(graph.add_bus(BusNode::new(BusId(1), "总线一")).is_ok());
    let mut b2 = BusNode::new(BusId(2), "总线二");
    b2.output_bus = Some(BusId(1));
    assert!(graph.add_bus(b2).is_ok());

    let mut b3 = BusNode::new(BusId(3), "总线三");
    b3.output_bus = Some(BusId(2));
    assert!(graph.add_bus(b3).is_ok());

    let mut b4 = BusNode::new(BusId(4), "总线四");
    b4.output_bus = Some(BusId(3));
    let depth_err = graph.add_bus(b4);
    assert!(matches!(
        depth_err,
        Err(GuardError::BusChainDepthExceeded {
            bus_id: 4,
            depth: 3,
            max_depth: 2
        })
    ));

    let feedback = graph.set_bus_output(BusId(1), Some(BusId(3)));
    assert!(matches!(feedback, Err(GuardError::BusFeedbackCycle(_))));
    assert_eq!(graph.bus(BusId(1)).and_then(|b| b.output_bus), None);
}

#[test]
fn solo_and_mute_cascade_standard_daw_semantics() {
    let mut graph = TrackFolderBusGraph::with_default_config();
    assert!(
        graph
            .add_track(TrackNode::new(TrackId(1), "主输出", TrackKind::Master))
            .is_ok()
    );
    assert!(graph.add_track(build_folder(10, "鼓组", None)).is_ok());
    assert!(graph.add_track(build_audio(11, "底鼓", Some(10))).is_ok());
    assert!(graph.add_track(build_audio(12, "军鼓", Some(10))).is_ok());
    assert!(graph.add_track(build_audio(20, "贝斯", None)).is_ok());
    let mut aux = TrackNode::new(TrackId(30), "混响返回", TrackKind::AuxReturn);
    aux.solo_safe = true;
    assert!(graph.add_track(aux).is_ok());

    assert!(graph.set_track_solo(TrackId(11), true).is_ok());
    let states = graph.resolve_effective_states();
    assert_eq!(states.get(&TrackId(11)).map(|s| s.is_audible), Some(true));
    assert_eq!(
        states.get(&TrackId(11)).and_then(|s| s.solo_origin),
        Some(SoloOrigin::Manual)
    );
    assert_eq!(states.get(&TrackId(10)).map(|s| s.is_audible), Some(true));
    assert_eq!(
        states.get(&TrackId(10)).and_then(|s| s.solo_origin),
        Some(SoloOrigin::CascadeFromChild)
    );
    assert_eq!(states.get(&TrackId(12)).map(|s| s.is_audible), Some(false));
    assert_eq!(
        states.get(&TrackId(12)).and_then(|s| s.mute_origin),
        Some(MuteOrigin::SoloDimmed)
    );
    assert_eq!(states.get(&TrackId(20)).map(|s| s.is_audible), Some(false));
    assert_eq!(states.get(&TrackId(30)).map(|s| s.is_audible), Some(true));
    assert_eq!(
        states.get(&TrackId(30)).and_then(|s| s.solo_origin),
        Some(SoloOrigin::SoloSafePinned)
    );
    assert_eq!(states.get(&TrackId(1)).map(|s| s.is_audible), Some(true));

    graph.clear_all_solo();
    assert!(graph.set_track_mute(TrackId(10), true).is_ok());
    let states_muted = graph.resolve_effective_states();
    assert_eq!(
        states_muted.get(&TrackId(11)).map(|s| s.is_audible),
        Some(false)
    );
    assert_eq!(
        states_muted.get(&TrackId(11)).and_then(|s| s.mute_origin),
        Some(MuteOrigin::CascadeFromParent)
    );
}

#[test]
fn exclusive_solo_and_pfl_dimming_policies() {
    let mut cfg = NestingGuardConfig::default();
    cfg.solo_mode = SoloMode::Exclusive;
    cfg.cascade_policy = CascadePolicy::ParentOverridesChildren;
    let mut graph = match TrackFolderBusGraph::new(cfg) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(graph.add_track(build_audio(1, "轨道甲", None)).is_ok());
    assert!(graph.add_track(build_audio(2, "轨道乙", None)).is_ok());
    assert!(graph.set_track_solo(TrackId(1), true).is_ok());
    assert!(graph.set_track_solo(TrackId(2), true).is_ok());
    assert_eq!(graph.track(TrackId(1)).map(|t| t.manual_solo), Some(false));
    assert_eq!(graph.track(TrackId(2)).map(|t| t.manual_solo), Some(true));

    let mut pfl_cfg = NestingGuardConfig::default();
    pfl_cfg.solo_mode = SoloMode::PreFaderListen;
    pfl_cfg.solo_dim_db_tenths = -240;
    let mut pfl_graph = match TrackFolderBusGraph::new(pfl_cfg) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(pfl_graph.add_track(build_audio(1, "主唱", None)).is_ok());
    assert!(pfl_graph.add_track(build_audio(2, "吉他", None)).is_ok());
    assert!(pfl_graph.set_track_solo(TrackId(1), true).is_ok());
    let st = pfl_graph.resolve_effective_states();
    assert_eq!(st.get(&TrackId(2)).map(|s| s.effective_muted), Some(false));
    assert_eq!(st.get(&TrackId(2)).map(|s| s.effective_dimmed), Some(true));
    assert_eq!(
        st.get(&TrackId(2)).map(|s| s.gain_attenuation_db_tenths),
        Some(-240)
    );
}

#[test]
fn diff_report_snapshot_checksum_and_audit_summary() {
    let mut graph = TrackFolderBusGraph::with_default_config();
    assert!(graph.add_bus(BusNode::new(BusId(100), "鼓组总线")).is_ok());
    let mut folder = build_folder(10, "鼓组", None);
    folder.folder_mode = FolderMode::SummingBus(BusId(100));
    assert!(graph.add_track(folder).is_ok());
    assert!(graph.add_track(build_audio(11, "底鼓", Some(10))).is_ok());
    assert!(graph.add_track(build_audio(20, "钢琴", None)).is_ok());

    let diff = match graph.evaluate_solo_change_diff(TrackId(11), true) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "计算差异失败: {}", e);
            return;
        }
    };
    assert_eq!(diff.audible_before, 3);
    assert_eq!(diff.audible_after, 2);
    assert_eq!(diff.muted_delta, 1);
    assert!(!diff.transitions.is_empty());

    assert!(graph.set_track_solo(TrackId(11), true).is_ok());
    let bus_states = graph.resolve_effective_bus_states();
    assert_eq!(
        bus_states.get(&BusId(100)).map(|b| b.effective_soloed),
        Some(true)
    );
    assert_eq!(
        bus_states.get(&BusId(100)).map(|b| b.is_audible),
        Some(true)
    );

    let snap = graph.snapshot();
    assert!(graph.verify_snapshot(&snap).is_ok());
    let mut tampered = snap.clone();
    tampered.revision = tampered.revision.saturating_add(9);
    assert!(matches!(
        graph.verify_snapshot(&tampered),
        Err(GuardError::SnapshotChecksumMismatch { .. })
    ));

    let audit = graph.audit();
    assert_eq!(audit.total_tracks, 3);
    assert_eq!(audit.total_folders, 1);
    assert_eq!(audit.total_buses, 1);
    assert_eq!(audit.compliance_bps, 10000);
    assert!(audit.violations.is_empty());
    assert!(audit.summary_zh.contains("合规率 10000 bps"));

    assert!(graph.remove_track(TrackId(10), false).is_err());
    let removed = graph.remove_track(TrackId(10), true);
    assert_eq!(removed, Ok(vec![TrackId(11), TrackId(10)]));
    assert!(graph.restore_snapshot(&snap).is_ok());
    assert_eq!(graph.track_count(), 3);
}
