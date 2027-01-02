use super::{
    AntiPopBudget, ChainEdge, ChainNodeKind, DeclickStrategy, LatencyNode, PdcChainDiffCoordinator,
    PdcChainSnapshot, PdcSpecError, TopologyChangeKind, compute_compensation_map, diff_snapshots,
    format_audit_line, ms_to_samples, plan_declick, samples_to_micros, validate_snapshot,
    verify_alignment,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_node(
    id: &str,
    label: &str,
    kind: ChainNodeKind,
    reported_samples: u64,
    bypassed: bool,
    supports_zero_crossing: bool,
) -> LatencyNode {
    LatencyNode {
        id: id.to_string(),
        label: label.to_string(),
        kind,
        reported_samples,
        bypassed,
        min_step_samples: 1,
        max_reported_samples: 65536,
        supports_zero_crossing,
    }
}

fn make_edge(from_id: &str, to_id: &str, sidechain: bool) -> ChainEdge {
    ChainEdge {
        from_id: from_id.to_string(),
        to_id: to_id.to_string(),
        sidechain,
        send_gain_db_milli: 0,
    }
}

fn default_budget(sample_rate_hz: u32) -> AntiPopBudget {
    AntiPopBudget {
        sample_rate_hz,
        micro_fade_samples: 32,
        standard_fade_samples: 128,
        max_fade_samples: 512,
        transport_stop_delta_samples: 4096,
    }
}

fn base_snapshot() -> PdcChainSnapshot {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "trk_a".to_string(),
        make_node(
            "trk_a",
            "主唱轨",
            ChainNodeKind::TrackSource,
            0,
            false,
            true,
        ),
    );
    nodes.insert(
        "trk_b".to_string(),
        make_node(
            "trk_b",
            "吉他轨",
            ChainNodeKind::TrackSource,
            0,
            false,
            true,
        ),
    );
    nodes.insert(
        "ins_eq".to_string(),
        make_node(
            "ins_eq",
            "线性相位均衡",
            ChainNodeKind::InsertPlugin,
            512,
            false,
            false,
        ),
    );
    nodes.insert(
        "ins_comp".to_string(),
        make_node(
            "ins_comp",
            "总线压缩",
            ChainNodeKind::InsertPlugin,
            128,
            false,
            true,
        ),
    );
    nodes.insert(
        "master".to_string(),
        make_node(
            "master",
            "母带总线",
            ChainNodeKind::MasterBus,
            64,
            false,
            false,
        ),
    );

    let mut edges = BTreeSet::new();
    edges.insert(make_edge("trk_a", "ins_eq", false));
    edges.insert(make_edge("ins_eq", "master", false));
    edges.insert(make_edge("trk_b", "ins_comp", false));
    edges.insert(make_edge("ins_comp", "master", false));

    PdcChainSnapshot {
        revision: 1,
        sample_rate_hz: 48_000,
        max_project_pdc_samples: 131_072,
        click_free_delta_threshold_samples: 256,
        nodes,
        edges,
    }
}

#[test]
fn validate_snapshot_accepts_valid_dag() -> Result<(), PdcSpecError> {
    let snap = base_snapshot();
    let order = validate_snapshot(&snap)?;
    assert_eq!(order.len(), 5);
    assert_eq!(order.last().map(String::as_str), Some("master"));
    Ok(())
}

#[test]
fn validate_snapshot_rejects_cycle() {
    let mut snap = base_snapshot();
    snap.edges.insert(make_edge("master", "trk_a", false));
    let err = validate_snapshot(&snap);
    assert!(matches!(err, Err(PdcSpecError::CycleDetected { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("环路"));
    }
}

#[test]
fn validate_snapshot_rejects_self_loop_and_dangling_edges() {
    let mut self_loop = base_snapshot();
    self_loop.edges.insert(make_edge("trk_a", "trk_a", false));
    assert!(matches!(
        validate_snapshot(&self_loop),
        Err(PdcSpecError::SelfLoopEdge { .. })
    ));

    let mut dangling_src = base_snapshot();
    dangling_src
        .edges
        .insert(make_edge("missing_src", "master", false));
    assert!(matches!(
        validate_snapshot(&dangling_src),
        Err(PdcSpecError::DanglingEdgeSource { .. })
    ));

    let mut dangling_dst = base_snapshot();
    dangling_dst
        .edges
        .insert(make_edge("trk_a", "missing_dst", false));
    assert!(matches!(
        validate_snapshot(&dangling_dst),
        Err(PdcSpecError::DanglingEdgeTarget { .. })
    ));
}

#[test]
fn validate_snapshot_rejects_invalid_fields() {
    let mut bad_rate = base_snapshot();
    bad_rate.sample_rate_hz = 0;
    assert!(matches!(
        validate_snapshot(&bad_rate),
        Err(PdcSpecError::InvalidSampleRate { .. })
    ));

    let mut bad_bounds = base_snapshot();
    if let Some(node) = bad_bounds.nodes.get_mut("ins_eq") {
        node.reported_samples = 900;
        node.max_reported_samples = 512;
    }
    assert!(matches!(
        validate_snapshot(&bad_bounds),
        Err(PdcSpecError::InvalidLatencyBounds { .. })
    ));

    let mut empty_label = base_snapshot();
    if let Some(node) = empty_label.nodes.get_mut("trk_a") {
        node.label = "   ".to_string();
    }
    assert!(matches!(
        validate_snapshot(&empty_label),
        Err(PdcSpecError::EmptyNodeLabel { .. })
    ));
}

#[test]
fn compensation_aligns_parallel_branches() -> Result<(), PdcSpecError> {
    let snap = base_snapshot();
    let (critical, map) = compute_compensation_map(&snap)?;
    assert_eq!(critical, 576);
    assert_eq!(map.get("ins_eq").map(|c| c.compensation_samples), Some(64));
    assert_eq!(
        map.get("ins_comp").map(|c| c.compensation_samples),
        Some(448)
    );
    assert_eq!(map.get("master").map(|c| c.compensation_samples), Some(0));
    Ok(())
}

#[test]
fn bypassed_plugin_contributes_zero_latency() -> Result<(), PdcSpecError> {
    let mut snap = base_snapshot();
    if let Some(node) = snap.nodes.get_mut("ins_eq") {
        node.bypassed = true;
    }
    let (critical, map) = compute_compensation_map(&snap)?;
    assert_eq!(critical, 192);
    assert_eq!(map.get("ins_eq").map(|c| c.path_latency_samples), Some(0));
    assert_eq!(
        map.get("ins_comp").map(|c| c.compensation_samples),
        Some(64)
    );
    Ok(())
}

#[test]
fn diff_detects_latency_change_and_escalates_declick() -> Result<(), PdcSpecError> {
    let before = base_snapshot();
    let mut after = base_snapshot();
    after.revision = 2;
    if let Some(node) = after.nodes.get_mut("ins_eq") {
        node.reported_samples = 1024;
    }
    let report = diff_snapshots(&before, &after, &default_budget(48_000), 10)?;
    verify_alignment(&report)?;
    assert_eq!(report.before_critical_samples, 576);
    assert_eq!(report.after_critical_samples, 1088);
    assert_eq!(report.critical_delta_samples, 512);
    assert_eq!(report.max_single_jump_samples, 512);
    assert_eq!(
        report.declick_plan.strategy,
        DeclickStrategy::EqualPowerCrossfade
    );
    assert!(!report.declick_plan.requires_transport_stop);
    assert_eq!(report.events.len(), 1);
    assert_eq!(report.events[0].sequence, 10);
    assert_eq!(
        report.events[0].change_kind,
        TopologyChangeKind::LatencyChanged
    );
    let line = format_audit_line(&report.events[0]);
    assert!(line.contains("延迟变化"));
    Ok(())
}

#[test]
fn diff_detects_added_removed_nodes_and_edges() -> Result<(), PdcSpecError> {
    let before = base_snapshot();
    let mut after = base_snapshot();
    after.revision = 2;
    after.nodes.remove("trk_b");
    after.edges.remove(&make_edge("trk_b", "ins_comp", false));
    after.nodes.insert(
        "ins_lim".to_string(),
        make_node(
            "ins_lim",
            "母带限制器",
            ChainNodeKind::InsertPlugin,
            64,
            false,
            true,
        ),
    );
    after.edges.insert(make_edge("ins_lim", "master", false));

    let report = diff_snapshots(&before, &after, &default_budget(48_000), 1)?;
    assert_eq!(report.added_edges.len(), 1);
    assert_eq!(report.removed_edges.len(), 1);
    assert!(
        report
            .node_diffs
            .iter()
            .any(|d| d.change_kind == TopologyChangeKind::NodeAdded)
    );
    assert!(
        report
            .node_diffs
            .iter()
            .any(|d| d.change_kind == TopologyChangeKind::NodeRemoved)
    );
    Ok(())
}

#[test]
fn diff_rejects_revision_regression_and_sample_rate_mismatch() {
    let before = base_snapshot();
    let mut regressed = base_snapshot();
    regressed.revision = 0;
    assert!(matches!(
        diff_snapshots(&before, &regressed, &default_budget(48_000), 1),
        Err(PdcSpecError::RevisionRegression { .. })
    ));

    let mut next_sr = base_snapshot();
    next_sr.revision = 2;
    next_sr.sample_rate_hz = 96_000;
    assert!(matches!(
        diff_snapshots(&before, &next_sr, &default_budget(48_000), 1),
        Err(PdcSpecError::BudgetSampleRateMismatch { .. })
    ));
}

#[test]
fn declick_strategy_matrix() {
    let budget = default_budget(48_000);
    let immediate = plan_declick(0, 0, false, 256, true, &budget);
    assert_eq!(immediate.strategy, DeclickStrategy::Immediate);

    let zc = plan_declick(16, 16, false, 256, true, &budget);
    assert_eq!(zc.strategy, DeclickStrategy::ZeroCrossingWait);

    let linear = plan_declick(100, 100, false, 256, false, &budget);
    assert_eq!(linear.strategy, DeclickStrategy::LinearCrossfade);

    let eqp = plan_declick(512, 512, false, 256, false, &budget);
    assert_eq!(eqp.strategy, DeclickStrategy::EqualPowerCrossfade);

    let huge = plan_declick(8192, 8192, false, 256, false, &budget);
    assert_eq!(huge.strategy, DeclickStrategy::SilenceRampMute);
    assert!(huge.requires_transport_stop);

    let sr_change = plan_declick(0, 0, true, 256, true, &budget);
    assert_eq!(sr_change.strategy, DeclickStrategy::SilenceRampMute);
    assert!(sr_change.requires_transport_stop);
}

#[test]
fn coordinator_tracks_revision_and_audit_log() -> Result<(), PdcSpecError> {
    let mut coord = PdcChainDiffCoordinator::new(base_snapshot(), default_budget(48_000))?;
    let mut rev2 = base_snapshot();
    rev2.revision = 2;
    if let Some(node) = rev2.nodes.get_mut("ins_comp") {
        node.bypassed = true;
    }
    let report = coord.apply_snapshot(rev2)?;
    assert_eq!(report.from_revision, 1);
    assert_eq!(report.to_revision, 2);
    assert_eq!(coord.active_snapshot().revision, 2);
    assert_eq!(coord.audit_log().len(), 1);
    assert_eq!(coord.audit_log()[0].sequence, 1);
    Ok(())
}

#[test]
fn time_unit_conversions_work_and_reject_zero_rate() -> Result<(), PdcSpecError> {
    assert_eq!(ms_to_samples(48_000, 10)?, 480);
    assert_eq!(samples_to_micros(48_000, 480)?, 10_000);
    assert!(matches!(
        ms_to_samples(0, 10),
        Err(PdcSpecError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        samples_to_micros(0, 480),
        Err(PdcSpecError::InvalidSampleRate { .. })
    ));
    Ok(())
}
