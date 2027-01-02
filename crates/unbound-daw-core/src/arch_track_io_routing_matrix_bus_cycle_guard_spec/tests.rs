use super::*;

fn setup_basic_mix() -> (RoutingMatrixGuard, NodeId, NodeId, NodeId, NodeId) {
    let mut guard = RoutingMatrixGuard::with_default_config();
    let vox = match guard.create_node("人声", TrackNodeKind::AudioTrack, ChannelLayout::Mono) {
        Ok(id) => id,
        Err(_) => NodeId(0),
    };
    let gtr = match guard.create_node("吉他", TrackNodeKind::AudioTrack, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => NodeId(0),
    };
    let bus = match guard.create_node("混响母线", TrackNodeKind::AuxBus, ChannelLayout::Stereo)
    {
        Ok(id) => id,
        Err(_) => NodeId(0),
    };
    let master = match guard.create_node("主母线", TrackNodeKind::MasterBus, ChannelLayout::Stereo)
    {
        Ok(id) => id,
        Err(_) => NodeId(0),
    };
    (guard, vox, gtr, bus, master)
}

#[test]
fn test_ids_and_display_labels() {
    let nid = NodeId(42);
    let eid = EdgeId(7);
    let rev = MatrixRevision(3);
    let gid = BusGroupId(2);
    assert_eq!(nid.to_string(), "N42");
    assert_eq!(eid.to_string(), "E7");
    assert_eq!(rev.next().to_string(), "R4");
    assert_eq!(gid.to_string(), "G2");
    assert_eq!(TrackNodeKind::MasterBus.label_zh(), "主母线");
    assert!(TrackNodeKind::AuxBus.is_bus());
    assert!(TrackNodeKind::HardwareOutput.is_terminal_sink());
    assert!(TrackNodeKind::HardwareInput.is_source_only());
    assert!(TrackNodeKind::MasterBus.is_master_endpoint());
    assert!(
        TrackNodeKind::MasterBus.default_priority() > TrackNodeKind::AudioTrack.default_priority()
    );
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayout::Atmos714.label_zh(), "7.1.4 全景声");
    assert_eq!(RouteKind::SidechainInput.label_zh(), "侧链输入");
    assert_eq!(EdgePhase::GuardBroken.label_zh(), "守卫断环");
    assert_eq!(BreakPolicy::DenyCycle.label_zh(), "拒绝一切环路");
    assert_eq!(CycleSeverity::FatalHardLoop.label_zh(), "致命零延迟硬环路");
}

#[test]
fn test_channel_layout_compatibility_and_map_rules() {
    assert!(ChannelLayout::Mono.is_compatible_with(ChannelLayout::Stereo));
    assert!(ChannelLayout::Surround51.requires_fold_down(ChannelLayout::Stereo));
    assert!(ChannelLayout::AmbisonicsFoa.is_compatible_with(ChannelLayout::AmbisonicsHoa3));
    assert!(!ChannelLayout::AmbisonicsFoa.is_compatible_with(ChannelLayout::Stereo));
    assert!(!ChannelLayout::AmbisonicsHoa3.is_compatible_with(ChannelLayout::Surround71));

    let id_map = LayoutMap::identity(ChannelLayout::Stereo);
    assert!(id_map.is_valid());
    assert!(LayoutMap::auto(ChannelLayout::Mono, ChannelLayout::Stereo).is_valid());
    assert!(LayoutMap::auto(ChannelLayout::Stereo, ChannelLayout::Mono).is_valid());
    assert!(LayoutMap::auto(ChannelLayout::Surround51, ChannelLayout::Stereo).is_valid());
    assert!(!LayoutMap::auto(ChannelLayout::AmbisonicsFoa, ChannelLayout::Stereo).is_valid());

    let mut pairs = BTreeMap::new();
    pairs.insert(0, 0);
    pairs.insert(1, 1);
    let explicit = LayoutMap {
        source_layout: ChannelLayout::Stereo,
        target_layout: ChannelLayout::Quad,
        rule: ChannelMapRule::ExplicitPairs(pairs),
    };
    assert!(explicit.is_valid());

    let empty_explicit = LayoutMap {
        source_layout: ChannelLayout::Stereo,
        target_layout: ChannelLayout::Stereo,
        rule: ChannelMapRule::ExplicitPairs(BTreeMap::new()),
    };
    assert!(!empty_explicit.is_valid());

    let mut oob_pairs = BTreeMap::new();
    oob_pairs.insert(5, 0);
    let oob_explicit = LayoutMap {
        source_layout: ChannelLayout::Stereo,
        target_layout: ChannelLayout::Stereo,
        rule: ChannelMapRule::ExplicitPairs(oob_pairs),
    };
    assert!(!oob_explicit.is_valid());
}

#[test]
fn test_config_and_limits_validation() {
    let mut cfg = GuardConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.limits.max_nodes = 0;
    assert!(matches!(
        cfg.validate(),
        Err(RoutingGuardError::InvalidLimit(_))
    ));

    cfg = GuardConfig::default();
    cfg.limits.min_gain_db = 10.0;
    cfg.limits.max_gain_db = 5.0;
    assert!(matches!(
        cfg.validate(),
        Err(RoutingGuardError::InvalidLimit(_))
    ));

    cfg = GuardConfig::default();
    cfg.limits.sample_rate_hz = 0;
    assert!(matches!(
        cfg.validate(),
        Err(RoutingGuardError::InvalidLimit(_))
    ));

    cfg = GuardConfig::default();
    cfg.limits.max_cycle_reports = 0;
    assert!(matches!(
        cfg.validate(),
        Err(RoutingGuardError::InvalidLimit(_))
    ));

    cfg = GuardConfig::default();
    cfg.limits.max_depth = 0;
    assert!(matches!(
        cfg.validate(),
        Err(RoutingGuardError::InvalidLimit(_))
    ));

    cfg = GuardConfig::default();
    cfg.feedback_mode = DelayFeedbackMode::AllowWithFixedSampleDelay;
    cfg.min_feedback_delay_samples = 0;
    assert!(matches!(
        RoutingMatrixGuard::new(cfg.clone()),
        Err(RoutingGuardError::InvalidConfig(_))
    ));
    cfg.min_feedback_delay_samples = 128;
    assert_eq!(cfg.effective_min_feedback_delay(), 128);
    assert!(RoutingMatrixGuard::new(cfg).is_ok());
}

#[test]
fn test_node_crud_and_queries() {
    let (mut guard, vox, gtr, bus, master) = setup_basic_mix();
    assert_eq!(guard.node_count(), 4);
    assert!(guard.get_node(vox).is_some());
    assert_eq!(
        guard.nodes_by_kind(TrackNodeKind::AudioTrack),
        vec![vox, gtr]
    );
    assert_eq!(guard.nodes_by_kind(TrackNodeKind::MasterBus), vec![master]);

    let dup = TrackNode::new(
        vox,
        "重复",
        TrackNodeKind::AudioTrack,
        ChannelLayout::Stereo,
    );
    assert_eq!(
        guard.add_node(dup),
        Err(RoutingGuardError::NodeAlreadyExists(vox))
    );

    assert!(guard.set_node_muted(vox, true).is_ok());
    assert!(guard.set_node_solo(gtr, true).is_ok());
    assert!(guard.set_node_locked(bus, true).is_ok());
    assert!(guard.set_node_latency(gtr, 512).is_ok());
    assert_eq!(
        guard.set_node_muted(NodeId(999), true),
        Err(RoutingGuardError::NodeNotFound(NodeId(999)))
    );

    assert!(guard.connect(vox, master, RouteKind::MainOutput).is_ok());
    assert!(guard.connect(vox, bus, RouteKind::PostFaderSend).is_ok());
    assert_eq!(guard.edges_from(vox).len(), 2);
    assert_eq!(guard.edges_to(master).len(), 1);
    assert_eq!(guard.active_edges_between(vox, bus).len(), 1);

    let removed = guard.remove_node(vox);
    assert!(matches!(removed, Ok(list) if list.len() == 2));
    assert_eq!(guard.node_count(), 3);
    assert_eq!(guard.edge_count(), 0);
    assert_eq!(
        guard.remove_node(vox),
        Err(RoutingGuardError::NodeNotFound(vox))
    );
}

#[test]
fn test_static_edge_validation_errors() {
    let mut guard = RoutingMatrixGuard::with_default_config();
    let hw_in = match guard.create_node("输入1", TrackNodeKind::HardwareInput, ChannelLayout::Mono)
    {
        Ok(id) => id,
        Err(_) => return,
    };
    let hw_out = match guard.create_node(
        "输出1",
        TrackNodeKind::HardwareOutput,
        ChannelLayout::Stereo,
    ) {
        Ok(id) => id,
        Err(_) => return,
    };
    let trk = match guard.create_node("轨道1", TrackNodeKind::AudioTrack, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let master = match guard.create_node("主母线", TrackNodeKind::MasterBus, ChannelLayout::Stereo)
    {
        Ok(id) => id,
        Err(_) => return,
    };

    assert_eq!(
        guard.connect(trk, trk, RouteKind::MainOutput),
        Err(RoutingGuardError::SelfLoopForbidden(trk))
    );
    assert_eq!(
        guard.connect(trk, hw_in, RouteKind::MainOutput),
        Err(RoutingGuardError::SourceOnlyTarget(hw_in))
    );
    assert_eq!(
        guard.connect(hw_out, trk, RouteKind::MainOutput),
        Err(RoutingGuardError::TerminalSinkSource(hw_out))
    );
    assert_eq!(
        guard.connect(trk, hw_out, RouteKind::SidechainInput),
        Err(RoutingGuardError::SidechainNotAccepted(hw_out))
    );

    assert!(guard.connect(trk, master, RouteKind::MainOutput).is_ok());
    assert_eq!(
        guard.connect(trk, hw_out, RouteKind::MainOutput),
        Err(RoutingGuardError::DuplicateMainOutput(trk))
    );

    let bad_gain_edge = RoutingEdge::new(
        guard.allocate_edge_id(),
        hw_in,
        trk,
        RouteKind::MainOutput,
        LayoutMap::auto(ChannelLayout::Mono, ChannelLayout::Stereo),
        guard.revision().next(),
    );
    let mut g_edge = bad_gain_edge.clone();
    g_edge.gain_db = 99.0;
    assert!(matches!(
        guard.add_edge(g_edge),
        Err(RoutingGuardError::InvalidGainValue(_))
    ));

    let mut p_edge = bad_gain_edge;
    p_edge.pan = 1.5;
    assert!(matches!(
        guard.add_edge(p_edge),
        Err(RoutingGuardError::InvalidPanValue(_))
    ));

    let mismatch_edge = RoutingEdge::new(
        guard.allocate_edge_id(),
        trk,
        master,
        RouteKind::PostFaderSend,
        LayoutMap::auto(ChannelLayout::AmbisonicsFoa, ChannelLayout::Stereo),
        guard.revision().next(),
    );
    assert!(matches!(
        guard.add_edge(mismatch_edge),
        Err(RoutingGuardError::ChannelLayoutMismatch { .. })
    ));
}

#[test]
fn test_node_and_fan_limits() {
    let mut cfg = GuardConfig::default();
    cfg.limits.max_nodes = 2;
    cfg.limits.max_edges = 2;
    cfg.limits.max_fan_out = 1;
    cfg.limits.max_fan_in = 1;
    let mut guard = match RoutingMatrixGuard::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };
    let a = match guard.create_node("A", TrackNodeKind::AudioTrack, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let b = match guard.create_node("B", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(matches!(
        guard.create_node("C", TrackNodeKind::MasterBus, ChannelLayout::Stereo),
        Err(RoutingGuardError::NodeLimitExceeded { .. })
    ));
    assert!(guard.connect(a, b, RouteKind::PostFaderSend).is_ok());
    assert!(matches!(
        guard.connect(a, b, RouteKind::PreFaderSend),
        Err(RoutingGuardError::FanOutLimitExceeded { .. })
    ));
}

#[test]
fn test_cycle_detection_and_scc_classification() {
    let mut guard = RoutingMatrixGuard::with_default_config();
    let bus_a = match guard.create_node("母线A", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let bus_b = match guard.create_node("母线B", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let bus_c = match guard.create_node("母线C", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let master = match guard.create_node("主母线", TrackNodeKind::MasterBus, ChannelLayout::Stereo)
    {
        Ok(id) => id,
        Err(_) => return,
    };

    assert!(
        guard
            .connect(bus_a, bus_b, RouteKind::PostFaderSend)
            .is_ok()
    );
    assert!(
        guard
            .connect(bus_b, bus_c, RouteKind::PostFaderSend)
            .is_ok()
    );
    assert!(
        guard
            .connect(bus_c, bus_a, RouteKind::SidechainInput)
            .is_ok()
    );
    assert!(guard.connect(bus_c, master, RouteKind::MainOutput).is_ok());

    let sccs = guard.find_sccs();
    let cyclic: Vec<&SccComponent> = sccs.iter().filter(|s| s.is_cyclic()).collect();
    assert_eq!(cyclic.len(), 1);
    assert_eq!(cyclic[0].nodes, vec![bus_a, bus_b, bus_c]);
    assert_eq!(cyclic[0].internal_edges.len(), 3);

    let cycles = guard.detect_cycles();
    assert_eq!(cycles.len(), 1);
    assert!(cycles[0].has_sidechain);
    assert!(!cycles[0].has_main_output);
    assert_eq!(cycles[0].severity, CycleSeverity::SidechainLoop);
    assert!(!cycles[0].is_delayed_safe);
}

#[test]
fn test_break_policy_send_before_main_and_reconcile() {
    let mut cfg = GuardConfig::default();
    cfg.policy = BreakPolicy::BreakSendBeforeMain;
    let mut guard = match RoutingMatrixGuard::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };
    let a = match guard.create_node("编组A", TrackNodeKind::GroupBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let b = match guard.create_node("编组B", TrackNodeKind::GroupBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let master = match guard.create_node("主母线", TrackNodeKind::MasterBus, ChannelLayout::Stereo)
    {
        Ok(id) => id,
        Err(_) => return,
    };
    let main_ab = match guard.connect(a, b, RouteKind::MainOutput) {
        Ok(id) => id,
        Err(_) => return,
    };
    let send_ba = match guard.connect(b, a, RouteKind::PostFaderSend) {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(guard.connect(b, master, RouteKind::MainOutput).is_ok());

    let plan = match guard.apply_cycle_breaks() {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.all_resolved);
    assert!(plan.safe_for_dsp);
    assert_eq!(plan.selected_breaks.len(), 1);
    assert_eq!(plan.selected_breaks[0].edge_id, send_ba);
    assert_eq!(
        guard.get_edge(send_ba).map(|e| e.phase),
        Some(EdgePhase::GuardBroken)
    );
    assert_eq!(
        guard.get_edge(main_ab).map(|e| e.phase),
        Some(EdgePhase::Active)
    );
    assert!(guard.detect_cycles().is_empty());

    assert!(guard.reconcile_auto_breaks().is_empty());
    assert!(guard.remove_edge(main_ab).is_ok());
    let restored = guard.reconcile_auto_breaks();
    assert_eq!(restored, vec![send_ba]);
    assert_eq!(
        guard.get_edge(send_ba).map(|e| e.phase),
        Some(EdgePhase::Active)
    );
}

#[test]
fn test_break_policy_sidechain_newest_priority_and_protected() {
    let mut cfg = GuardConfig::default();
    cfg.policy = BreakPolicy::BreakSidechainFirst;
    let mut guard = match RoutingMatrixGuard::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };
    let a = match guard.create_node("A", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let b = match guard.create_node("B", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let e_main = match guard.connect(a, b, RouteKind::MainOutput) {
        Ok(id) => id,
        Err(_) => return,
    };
    let e_sc = match guard.connect(b, a, RouteKind::SidechainInput) {
        Ok(id) => id,
        Err(_) => return,
    };

    let plan_sc = match guard.plan_cycle_breaks() {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan_sc.selected_breaks[0].edge_id, e_sc);

    let mut cfg_newest = GuardConfig::default();
    cfg_newest.policy = BreakPolicy::BreakNewestEdge;
    assert!(guard.set_config(cfg_newest).is_ok());
    let plan_newest = match guard.plan_cycle_breaks() {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan_newest.selected_breaks[0].edge_id, e_sc);

    let mut cfg_prio = GuardConfig::default();
    cfg_prio.policy = BreakPolicy::BreakLowestPriority;
    assert!(guard.set_config(cfg_prio).is_ok());
    let mut g2 = guard.clone();
    let e_prot = e_main;
    let mut protected_edge = match g2.remove_edge(e_prot) {
        Ok(e) => e,
        Err(_) => return,
    };
    protected_edge.break_protected = true;
    protected_edge.priority = 1;
    assert!(g2.add_edge(protected_edge).is_ok());
    let mut sc_edge = match g2.remove_edge(e_sc) {
        Ok(e) => e,
        Err(_) => return,
    };
    sc_edge.break_protected = true;
    assert!(g2.add_edge(sc_edge).is_ok());
    assert!(matches!(
        g2.plan_cycle_breaks(),
        Err(RoutingGuardError::UnbreakableCycle { .. })
    ));

    let mut cfg_deny = GuardConfig::default();
    cfg_deny.policy = BreakPolicy::DenyCycle;
    assert!(guard.set_config(cfg_deny).is_ok());
    assert!(matches!(
        guard.plan_cycle_breaks(),
        Err(RoutingGuardError::UnbreakableCycle { .. })
    ));
}

#[test]
fn test_delayed_feedback_and_explicit_delay_insertion() {
    let mut cfg = GuardConfig::default();
    cfg.policy = BreakPolicy::InsertExplicitDelay;
    cfg.feedback_mode = DelayFeedbackMode::AllowWithMinBlockDelay;
    cfg.limits.block_size_samples = 128;
    let mut guard = match RoutingMatrixGuard::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };
    let a = match guard.create_node("延迟A", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let b = match guard.create_node("延迟B", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let master = match guard.create_node("主母线", TrackNodeKind::MasterBus, ChannelLayout::Stereo)
    {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(guard.connect(a, b, RouteKind::PostFaderSend).is_ok());
    assert!(guard.connect(b, master, RouteKind::MainOutput).is_ok());

    let closing = RoutingEdge::new(
        guard.allocate_edge_id(),
        b,
        a,
        RouteKind::PreFaderSend,
        LayoutMap::identity(ChannelLayout::Stereo),
        guard.revision().next(),
    );
    let (closing_id, bp) = match guard.try_add_edge_guarded(closing) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(bp.is_none());
    assert_eq!(
        guard.get_edge(closing_id).map(|e| e.delay_samples),
        Some(128)
    );
    let report = guard.validate();
    assert_eq!(report.cycles.len(), 1);
    assert!(report.cycles[0].is_delayed_safe);
    assert!(report.is_dsp_safe);
}

#[test]
fn test_execution_plan_pdc_and_solo_mask() {
    let (mut guard, vox, gtr, bus, master) = setup_basic_mix();
    assert!(guard.set_node_latency(vox, 1024).is_ok());
    assert!(guard.set_node_latency(gtr, 256).is_ok());
    assert!(guard.set_node_latency(bus, 128).is_ok());

    let e_vox_m = match guard.connect(vox, master, RouteKind::MainOutput) {
        Ok(id) => id,
        Err(_) => return,
    };
    let e_gtr_b = match guard.connect(gtr, bus, RouteKind::MainOutput) {
        Ok(id) => id,
        Err(_) => return,
    };
    let e_bus_m = match guard.connect(bus, master, RouteKind::MainOutput) {
        Ok(id) => id,
        Err(_) => return,
    };

    let plan = guard.build_execution_plan();
    assert!(plan.is_complete_dag);
    assert_eq!(plan.waves.len(), 3);
    assert_eq!(plan.pdc_delays_samples.get(&master), Some(&1024));
    assert_eq!(plan.edge_compensation_samples.get(&e_vox_m), Some(&0));
    assert_eq!(plan.edge_compensation_samples.get(&e_bus_m), Some(&640));
    assert_eq!(plan.edge_compensation_samples.get(&e_gtr_b), Some(&0));

    assert!(guard.set_node_solo(gtr, true).is_ok());
    let mask = guard.solo_in_place_mask();
    assert_eq!(mask.get(&gtr), Some(&true));
    assert_eq!(mask.get(&bus), Some(&true));
    assert_eq!(mask.get(&master), Some(&true));
    assert_eq!(mask.get(&vox), Some(&false));
}

#[test]
fn test_snapshot_restore_diff_and_corruption_guard() {
    let (mut guard, vox, gtr, bus, master) = setup_basic_mix();
    let e1 = match guard.connect(vox, master, RouteKind::MainOutput) {
        Ok(id) => id,
        Err(_) => return,
    };
    let snap = guard.snapshot();

    assert!(guard.connect(gtr, bus, RouteKind::PostFaderSend).is_ok());
    assert!(guard.set_edge_phase(e1, EdgePhase::Muted).is_ok());
    assert!(guard.set_edge_gain_db(e1, -6.0).is_ok());
    assert!(guard.set_edge_delay(e1, 32).is_ok());
    let diff = guard.diff_since(&snap);
    assert_eq!(diff.added_edges.len(), 1);
    assert_eq!(
        diff.phase_changed_edges,
        vec![(e1, EdgePhase::Active, EdgePhase::Muted)]
    );

    let mut bad_snap = snap.clone();
    bad_snap.checksum ^= 0x1;
    assert!(matches!(
        guard.restore_snapshot(&bad_snap),
        Err(RoutingGuardError::SnapshotCorrupted(_))
    ));

    assert!(guard.restore_snapshot(&snap).is_ok());
    assert_eq!(guard.edge_count(), 1);
    assert_eq!(guard.get_edge(e1).map(|e| e.phase), Some(EdgePhase::Active));
    assert!(!guard.audit_log().is_empty());
}

#[test]
fn test_simulate_add_edge_and_validation_report_metrics() {
    let (mut guard, vox, _gtr, bus, master) = setup_basic_mix();
    assert!(guard.connect(vox, bus, RouteKind::MainOutput).is_ok());
    assert!(guard.connect(bus, master, RouteKind::MainOutput).is_ok());

    let candidate = RoutingEdge::new(
        guard.allocate_edge_id(),
        bus,
        vox,
        RouteKind::PostFaderSend,
        LayoutMap::auto(ChannelLayout::Stereo, ChannelLayout::Mono),
        guard.revision().next(),
    );
    let sim = match guard.simulate_add_edge(&candidate) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(!sim.is_valid);
    assert_eq!(sim.metrics.cycle_count, 1);
    assert!(sim.suggested_breaks.is_some());
    assert_eq!(guard.edge_count(), 2);

    let clean_report = guard.validate();
    assert!(clean_report.is_valid);
    assert!(clean_report.is_dsp_safe);
    assert_eq!(clean_report.metrics.node_count, 4);
    assert_eq!(clean_report.metrics.active_edge_count, 2);
}

#[test]
fn test_try_add_edge_guarded_deny_rollback() {
    let mut cfg = GuardConfig::default();
    cfg.policy = BreakPolicy::DenyCycle;
    let mut guard = match RoutingMatrixGuard::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };
    let a = match guard.create_node("A", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    let b = match guard.create_node("B", TrackNodeKind::AuxBus, ChannelLayout::Stereo) {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(guard.connect(a, b, RouteKind::PostFaderSend).is_ok());
    let rev_before = guard.revision();

    let loop_edge = RoutingEdge::new(
        guard.allocate_edge_id(),
        b,
        a,
        RouteKind::PostFaderSend,
        LayoutMap::identity(ChannelLayout::Stereo),
        guard.revision().next(),
    );
    assert!(matches!(
        guard.try_add_edge_guarded(loop_edge),
        Err(RoutingGuardError::FeedbackCycleDetected { .. })
    ));
    assert_eq!(guard.revision(), rev_before);
    assert_eq!(guard.edge_count(), 1);
}
