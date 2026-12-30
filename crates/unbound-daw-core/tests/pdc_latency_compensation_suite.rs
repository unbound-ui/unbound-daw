#[allow(dead_code)]
#[path = "../src/pdc_latency_compensation/mod.rs"]
mod pdc_latency_compensation;

use pdc_latency_compensation::{
    DEFAULT_MAX_LATENCY_SAMPLES, DEFAULT_SAMPLE_RATE_HZ, MAX_GRAPH_EDGES, MAX_GRAPH_NODES,
    PdcConfig, PdcEdge, PdcEdgeKind, PdcError, PdcGraph, PdcNode, PdcNodeKind, PdcPlan,
    compute_pdc_plan, compute_plan_digest, samples_to_ms, verify_plan_digest,
};

const REF_FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const REF_FNV1A_PRIME: u64 = 0x0100_0000_01b3;

fn ref_fnv1a_update(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(REF_FNV1A_PRIME);
    }
}

fn ref_node_kind_code(kind: PdcNodeKind) -> u8 {
    match kind {
        PdcNodeKind::Source => 1,
        PdcNodeKind::Track => 2,
        PdcNodeKind::Plugin => 3,
        PdcNodeKind::Bus => 4,
        PdcNodeKind::Sidechain => 5,
        PdcNodeKind::Master => 6,
        PdcNodeKind::Output => 7,
    }
}

fn ref_edge_kind_code(kind: PdcEdgeKind) -> u8 {
    match kind {
        PdcEdgeKind::MainAudio => 1,
        PdcEdgeKind::Send => 2,
        PdcEdgeKind::Sidechain => 3,
    }
}

fn independent_plan_digest(plan: &PdcPlan) -> u64 {
    let mut state = REF_FNV1A_OFFSET_BASIS;
    ref_fnv1a_update(&mut state, b"PDC-V1");
    ref_fnv1a_update(&mut state, &plan.sample_rate_hz.to_le_bytes());
    ref_fnv1a_update(&mut state, &plan.global_max_latency_samples.to_le_bytes());

    ref_fnv1a_update(
        &mut state,
        &(plan.topological_order.len() as u64).to_le_bytes(),
    );
    for &node_id in &plan.topological_order {
        ref_fnv1a_update(&mut state, &node_id.to_le_bytes());
    }

    ref_fnv1a_update(
        &mut state,
        &(plan.node_allocations.len() as u64).to_le_bytes(),
    );
    for alloc in plan.node_allocations.values() {
        ref_fnv1a_update(&mut state, &alloc.node_id.to_le_bytes());
        ref_fnv1a_update(&mut state, &[ref_node_kind_code(alloc.kind)]);
        ref_fnv1a_update(&mut state, &alloc.arrival_latency_samples.to_le_bytes());
        ref_fnv1a_update(&mut state, &alloc.effective_latency_samples.to_le_bytes());
        ref_fnv1a_update(&mut state, &alloc.exit_latency_samples.to_le_bytes());
        ref_fnv1a_update(
            &mut state,
            &alloc.input_compensation_max_samples.to_le_bytes(),
        );
        ref_fnv1a_update(
            &mut state,
            &alloc.output_alignment_pad_samples.to_le_bytes(),
        );
        match alloc.critical_predecessor {
            Some(pred) => {
                ref_fnv1a_update(&mut state, &[1]);
                ref_fnv1a_update(&mut state, &pred.to_le_bytes());
            }
            None => {
                ref_fnv1a_update(&mut state, &[0]);
            }
        }
        ref_fnv1a_update(&mut state, &[u8::from(alloc.is_sink)]);
    }

    ref_fnv1a_update(
        &mut state,
        &(plan.edge_compensations.len() as u64).to_le_bytes(),
    );
    for comp in plan.edge_compensations.values() {
        ref_fnv1a_update(&mut state, &comp.edge_id.to_le_bytes());
        ref_fnv1a_update(&mut state, &comp.from_node.to_le_bytes());
        ref_fnv1a_update(&mut state, &comp.to_node.to_le_bytes());
        ref_fnv1a_update(&mut state, &[ref_edge_kind_code(comp.kind)]);
        ref_fnv1a_update(&mut state, &comp.source_exit_latency_samples.to_le_bytes());
        ref_fnv1a_update(&mut state, &comp.additional_latency_samples.to_le_bytes());
        ref_fnv1a_update(&mut state, &comp.arrived_latency_samples.to_le_bytes());
        ref_fnv1a_update(&mut state, &comp.compensation_delay_samples.to_le_bytes());
    }

    ref_fnv1a_update(&mut state, &(plan.critical_path.len() as u64).to_le_bytes());
    for &node_id in &plan.critical_path {
        ref_fnv1a_update(&mut state, &node_id.to_le_bytes());
    }

    state
}

#[test]
fn kahn_topological_order_is_deterministic_across_insertion_orders() -> Result<(), PdcError> {
    let mut g_asc = PdcGraph::new();
    for (id, name, kind, lat) in [
        (1, "源甲", PdcNodeKind::Source, 10),
        (2, "源乙", PdcNodeKind::Source, 20),
        (3, "孤立音轨", PdcNodeKind::Track, 5),
        (4, "插件甲", PdcNodeKind::Plugin, 30),
        (5, "母线", PdcNodeKind::Bus, 15),
        (6, "主输出", PdcNodeKind::Output, 0),
    ] {
        g_asc.add_node(PdcNode::new(id, name, kind, lat))?;
    }
    for (id, from, to, kind, add) in [
        (10, 2, 4, PdcEdgeKind::MainAudio, 0),
        (11, 1, 5, PdcEdgeKind::Send, 5),
        (12, 4, 5, PdcEdgeKind::MainAudio, 0),
        (13, 5, 6, PdcEdgeKind::MainAudio, 0),
    ] {
        g_asc.add_edge(PdcEdge::new(id, from, to, kind, add))?;
    }

    let mut g_rev = PdcGraph::new();
    for (id, name, kind, lat) in [
        (6, "主输出", PdcNodeKind::Output, 0),
        (4, "插件甲", PdcNodeKind::Plugin, 30),
        (3, "孤立音轨", PdcNodeKind::Track, 5),
        (5, "母线", PdcNodeKind::Bus, 15),
        (1, "源甲", PdcNodeKind::Source, 10),
        (2, "源乙", PdcNodeKind::Source, 20),
    ] {
        g_rev.add_node(PdcNode::new(id, name, kind, lat))?;
    }
    for (id, from, to, kind, add) in [
        (13, 5, 6, PdcEdgeKind::MainAudio, 0),
        (12, 4, 5, PdcEdgeKind::MainAudio, 0),
        (11, 1, 5, PdcEdgeKind::Send, 5),
        (10, 2, 4, PdcEdgeKind::MainAudio, 0),
    ] {
        g_rev.add_edge(PdcEdge::new(id, from, to, kind, add))?;
    }

    let cfg = PdcConfig::default();
    let plan_asc = compute_pdc_plan(&g_asc, &cfg)?;
    let plan_rev = compute_pdc_plan(&g_rev, &cfg)?;

    assert_eq!(plan_asc.topological_order, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(plan_asc.topological_order, plan_rev.topological_order);
    assert_eq!(plan_asc.digest_fnv1a64, plan_rev.digest_fnv1a64);
    assert_eq!(plan_asc.digest_hex, plan_rev.digest_hex);
    assert_eq!(g_asc.nodes().len(), 6);
    assert_eq!(g_asc.edges().len(), 4);
    assert_eq!(g_asc.node(3).map(|n| n.name.as_str()), Some("孤立音轨"));
    assert_eq!(
        g_asc.edge(11).map(|e| e.additional_latency_samples),
        Some(5)
    );
    assert_eq!(
        plan_asc.node_allocations.get(&3).map(|a| a.is_sink),
        Some(true)
    );
    assert_eq!(
        plan_asc
            .node_allocations
            .get(&3)
            .map(|a| a.output_alignment_pad_samples),
        Some(60)
    );
    assert_eq!(plan_asc.global_max_latency_samples, 65);
    assert_eq!(plan_asc.critical_path, vec![2, 4, 5, 6]);
    assert!(verify_plan_digest(&plan_asc));
    Ok(())
}

#[test]
fn kahn_cycle_detection_reports_only_remaining_nodes() -> Result<(), PdcError> {
    let mut g = PdcGraph::new();
    g.add_node(PdcNode::new(1, "上游源", PdcNodeKind::Source, 10))?;
    g.add_node(PdcNode::new(2, "环节点甲", PdcNodeKind::Bus, 16))?;
    g.add_node(PdcNode::new(3, "环节点乙", PdcNodeKind::Bus, 16))?;
    g.add_node(PdcNode::new(4, "环下游输出", PdcNodeKind::Output, 0))?;
    g.add_edge(PdcEdge::new(10, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(11, 2, 3, PdcEdgeKind::Send, 0))?;
    g.add_edge(PdcEdge::new(12, 3, 2, PdcEdgeKind::Send, 0))?;
    g.add_edge(PdcEdge::new(13, 3, 4, PdcEdgeKind::MainAudio, 0))?;

    let err = compute_pdc_plan(&g, &PdcConfig::default());
    assert_eq!(
        err,
        Err(PdcError::CycleDetected {
            involved_nodes: vec![2, 3, 4],
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("拓扑环路"));
    }
    Ok(())
}

#[test]
fn critical_path_tie_breaking_and_multi_sink_alignment() -> Result<(), PdcError> {
    let mut g = PdcGraph::new();
    g.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, 10))?;
    g.add_node(PdcNode::new(10, "慢支路十", PdcNodeKind::Plugin, 90))?;
    g.add_node(PdcNode::new(20, "慢支路二十", PdcNodeKind::Plugin, 100))?;
    g.add_node(PdcNode::new(30, "快支路三十", PdcNodeKind::Plugin, 20))?;
    g.add_node(PdcNode::new(40, "汇合母线", PdcNodeKind::Bus, 50))?;
    g.add_node(PdcNode::new(50, "输出五十", PdcNodeKind::Output, 10))?;
    g.add_node(PdcNode::new(60, "输出六十", PdcNodeKind::Output, 10))?;
    g.add_node(PdcNode::new(70, "短输出七十", PdcNodeKind::Output, 5))?;

    g.add_edge(PdcEdge::new(1, 1, 10, PdcEdgeKind::MainAudio, 10))?;
    g.add_edge(PdcEdge::new(2, 1, 20, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(3, 1, 30, PdcEdgeKind::Send, 5))?;
    g.add_edge(PdcEdge::new(4, 10, 40, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(5, 20, 40, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(6, 30, 40, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(7, 40, 50, PdcEdgeKind::MainAudio, 20))?;
    g.add_edge(PdcEdge::new(8, 40, 60, PdcEdgeKind::MainAudio, 20))?;
    g.add_edge(PdcEdge::new(9, 40, 70, PdcEdgeKind::Send, 0))?;

    let plan = compute_pdc_plan(&g, &PdcConfig::default())?;
    assert_eq!(plan.global_max_latency_samples, 190);
    assert_eq!(plan.critical_path, vec![1, 10, 40, 50]);

    let bus_alloc = plan.node_allocations.get(&40);
    assert_eq!(bus_alloc.map(|a| a.arrival_latency_samples), Some(110));
    assert_eq!(bus_alloc.map(|a| a.effective_latency_samples), Some(50));
    assert_eq!(bus_alloc.map(|a| a.exit_latency_samples), Some(160));
    assert_eq!(bus_alloc.map(|a| a.critical_predecessor), Some(Some(10)));
    assert_eq!(
        bus_alloc.map(|a| a.input_compensation_max_samples),
        Some(75)
    );
    assert_eq!(bus_alloc.map(|a| a.is_sink), Some(false));
    assert_eq!(bus_alloc.map(|a| a.output_alignment_pad_samples), Some(0));

    assert_eq!(
        plan.edge_compensations
            .get(&4)
            .map(|c| c.compensation_delay_samples),
        Some(0)
    );
    assert_eq!(
        plan.edge_compensations
            .get(&5)
            .map(|c| c.compensation_delay_samples),
        Some(0)
    );
    assert_eq!(
        plan.edge_compensations
            .get(&6)
            .map(|c| c.compensation_delay_samples),
        Some(75)
    );
    assert_eq!(
        plan.node_allocations
            .get(&50)
            .map(|a| a.output_alignment_pad_samples),
        Some(0)
    );
    assert_eq!(
        plan.node_allocations
            .get(&60)
            .map(|a| a.output_alignment_pad_samples),
        Some(0)
    );
    assert_eq!(
        plan.node_allocations
            .get(&70)
            .map(|a| a.output_alignment_pad_samples),
        Some(25)
    );
    assert!(verify_plan_digest(&plan));
    Ok(())
}

#[test]
fn bypass_policy_switches_critical_path_and_compensation() -> Result<(), PdcError> {
    let mut g = PdcGraph::new();
    g.add_node(PdcNode::new(1, "音源", PdcNodeKind::Source, 0))?;
    g.add_node(PdcNode::new(2, "旁路重型插件", PdcNodeKind::Plugin, 800).with_bypassed(true))?;
    g.add_node(PdcNode::new(3, "活跃轻量插件", PdcNodeKind::Plugin, 120))?;
    g.add_node(PdcNode::new(4, "混音母线", PdcNodeKind::Bus, 30))?;
    g.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(2, 1, 3, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(3, 2, 4, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(4, 3, 4, PdcEdgeKind::MainAudio, 0))?;

    let bypass_node = g.node(2);
    assert_eq!(bypass_node.map(|n| n.effective_latency(false)), Some(0));
    assert_eq!(bypass_node.map(|n| n.effective_latency(true)), Some(800));

    let skip_plan = compute_pdc_plan(
        &g,
        &PdcConfig {
            compensate_bypassed: false,
            ..PdcConfig::default()
        },
    )?;
    assert_eq!(skip_plan.global_max_latency_samples, 150);
    assert_eq!(skip_plan.critical_path, vec![1, 3, 4]);
    assert_eq!(
        skip_plan
            .edge_compensations
            .get(&3)
            .map(|c| c.compensation_delay_samples),
        Some(120)
    );
    assert_eq!(
        skip_plan
            .edge_compensations
            .get(&4)
            .map(|c| c.compensation_delay_samples),
        Some(0)
    );

    let keep_plan = compute_pdc_plan(
        &g,
        &PdcConfig {
            compensate_bypassed: true,
            ..PdcConfig::default()
        },
    )?;
    assert_eq!(keep_plan.global_max_latency_samples, 830);
    assert_eq!(keep_plan.critical_path, vec![1, 2, 4]);
    assert_eq!(
        keep_plan
            .edge_compensations
            .get(&3)
            .map(|c| c.compensation_delay_samples),
        Some(0)
    );
    assert_eq!(
        keep_plan
            .edge_compensations
            .get(&4)
            .map(|c| c.compensation_delay_samples),
        Some(680)
    );
    assert_ne!(skip_plan.digest_fnv1a64, keep_plan.digest_fnv1a64);
    assert!(verify_plan_digest(&skip_plan));
    assert!(verify_plan_digest(&keep_plan));
    Ok(())
}

#[test]
fn sidechain_and_inactive_edges_control_cycles_and_alignment() -> Result<(), PdcError> {
    let mut g = PdcGraph::new();
    g.add_node(PdcNode::new(1, "贝斯", PdcNodeKind::Track, 50))?;
    g.add_node(PdcNode::new(2, "侧链压缩", PdcNodeKind::Plugin, 200))?;
    g.add_node(PdcNode::new(3, "监听输出", PdcNodeKind::Output, 10))?;
    g.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    g.add_edge(PdcEdge::new(2, 2, 1, PdcEdgeKind::Sidechain, 0))?;
    g.add_edge(PdcEdge::new(3, 2, 3, PdcEdgeKind::MainAudio, 0))?;

    let err_with_sc = compute_pdc_plan(
        &g,
        &PdcConfig {
            compensate_sidechain: true,
            ..PdcConfig::default()
        },
    );
    assert_eq!(
        err_with_sc,
        Err(PdcError::CycleDetected {
            involved_nodes: vec![1, 2, 3],
        })
    );

    let plan_without_sc = compute_pdc_plan(
        &g,
        &PdcConfig {
            compensate_sidechain: false,
            ..PdcConfig::default()
        },
    )?;
    assert_eq!(plan_without_sc.topological_order, vec![1, 2, 3]);
    assert_eq!(plan_without_sc.global_max_latency_samples, 260);
    assert!(!plan_without_sc.edge_compensations.contains_key(&2));
    assert_eq!(plan_without_sc.edge_compensations.len(), 2);
    assert!(verify_plan_digest(&plan_without_sc));

    let mut g_inactive = PdcGraph::new();
    g_inactive.add_node(PdcNode::new(1, "轨甲", PdcNodeKind::Track, 40))?;
    g_inactive.add_node(PdcNode::new(2, "轨乙", PdcNodeKind::Track, 80))?;
    g_inactive.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 10).with_active(true))?;
    g_inactive.add_edge(PdcEdge::new(2, 2, 1, PdcEdgeKind::MainAudio, 100).with_active(false))?;
    let plan_inactive = compute_pdc_plan(&g_inactive, &PdcConfig::default())?;
    assert_eq!(plan_inactive.global_max_latency_samples, 130);
    assert_eq!(plan_inactive.edge_compensations.len(), 1);
    assert!(verify_plan_digest(&plan_inactive));
    Ok(())
}

#[test]
fn fnv1a_digest_matches_independent_implementation_and_detects_tampering() -> Result<(), PdcError> {
    let mut g = PdcGraph::new();
    g.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, 12))?;
    g.add_node(PdcNode::new(2, "插件", PdcNodeKind::Plugin, 240))?;
    g.add_node(PdcNode::new(3, "母线", PdcNodeKind::Master, 48))?;
    g.add_node(PdcNode::new(4, "输出", PdcNodeKind::Output, 0))?;
    g.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 8))?;
    g.add_edge(PdcEdge::new(2, 2, 3, PdcEdgeKind::Send, 4))?;
    g.add_edge(PdcEdge::new(3, 1, 3, PdcEdgeKind::Sidechain, 0))?;
    g.add_edge(PdcEdge::new(4, 3, 4, PdcEdgeKind::MainAudio, 0))?;

    let cfg = PdcConfig {
        sample_rate_hz: 96_000,
        max_latency_samples: DEFAULT_MAX_LATENCY_SAMPLES,
        compensate_bypassed: false,
        compensate_sidechain: true,
    };
    let plan = compute_pdc_plan(&g, &cfg)?;
    let expected = independent_plan_digest(&plan);
    assert_eq!(compute_plan_digest(&plan), expected);
    assert_eq!(plan.digest_fnv1a64, expected);
    assert_eq!(plan.digest_hex, format!("{expected:016x}"));
    assert_eq!(plan.digest_hex.len(), 16);
    assert!(verify_plan_digest(&plan));

    let mut tamper_sr = plan.clone();
    tamper_sr.sample_rate_hz = DEFAULT_SAMPLE_RATE_HZ;
    assert!(!verify_plan_digest(&tamper_sr));

    let mut tamper_max = plan.clone();
    tamper_max.global_max_latency_samples += 1;
    assert!(!verify_plan_digest(&tamper_max));

    let mut tamper_order = plan.clone();
    tamper_order.topological_order.swap(0, 1);
    assert!(!verify_plan_digest(&tamper_order));

    let mut tamper_node = plan.clone();
    if let Some(alloc) = tamper_node.node_allocations.get_mut(&2) {
        alloc.effective_latency_samples += 1;
    }
    assert!(!verify_plan_digest(&tamper_node));

    let mut tamper_edge = plan.clone();
    if let Some(comp) = tamper_edge.edge_compensations.get_mut(&3) {
        comp.compensation_delay_samples += 1;
    }
    assert!(!verify_plan_digest(&tamper_edge));

    let mut tamper_path = plan.clone();
    tamper_path.critical_path.pop();
    assert!(!verify_plan_digest(&tamper_path));

    let mut tamper_hex = plan.clone();
    tamper_hex.digest_hex = plan.digest_hex.to_uppercase();
    assert!(!verify_plan_digest(&tamper_hex));

    let mut tamper_u64 = plan.clone();
    tamper_u64.digest_fnv1a64 ^= 1;
    assert!(!verify_plan_digest(&tamper_u64));

    assert!((plan.total_latency_ms() - samples_to_ms(312, 96_000)).abs() < 1e-12);
    assert_eq!(samples_to_ms(312, 0), 0.0);
    let summary = plan.format_summary_zh();
    assert!(summary.contains("节点数：4"));
    assert!(summary.contains("补偿连线数：4"));
    assert!(summary.contains(&plan.digest_hex));
    Ok(())
}

#[test]
fn validation_limits_overflow_and_labels_are_enforced() -> Result<(), PdcError> {
    assert_eq!(PdcNodeKind::Source.label_zh(), "信号源");
    assert_eq!(PdcNodeKind::Track.label_zh(), "音轨");
    assert_eq!(PdcNodeKind::Plugin.label_zh(), "插件");
    assert_eq!(PdcNodeKind::Bus.label_zh(), "母线");
    assert_eq!(PdcNodeKind::Sidechain.label_zh(), "侧链");
    assert_eq!(PdcNodeKind::Master.label_zh(), "主母线");
    assert_eq!(PdcNodeKind::Output.label_zh(), "输出");

    assert_eq!(PdcEdgeKind::MainAudio.label_zh(), "主音频");
    assert_eq!(PdcEdgeKind::Send.label_zh(), "发送");
    assert_eq!(PdcEdgeKind::Sidechain.label_zh(), "侧链");

    let zero_max_cfg = PdcConfig {
        max_latency_samples: 0,
        ..PdcConfig::default()
    };
    assert_eq!(zero_max_cfg.validate(), Err(PdcError::ZeroMaxLatency));

    let zero_sr_cfg = PdcConfig {
        sample_rate_hz: 0,
        ..PdcConfig::default()
    };
    assert_eq!(
        zero_sr_cfg.validate(),
        Err(PdcError::InvalidSampleRate { sample_rate_hz: 0 })
    );

    let mut g = PdcGraph::new();
    assert_eq!(g.validate(&PdcConfig::default()), Err(PdcError::EmptyGraph));
    assert_eq!(
        g.add_node(PdcNode::new(1, " \t ", PdcNodeKind::Source, 0)),
        Err(PdcError::EmptyNodeName { node_id: 1 })
    );
    g.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, 0))?;
    g.add_node(PdcNode::new(2, "宿", PdcNodeKind::Output, 0))?;
    assert_eq!(
        g.add_node(PdcNode::new(1, "重复", PdcNodeKind::Source, 0)),
        Err(PdcError::DuplicateNodeId { node_id: 1 })
    );
    assert_eq!(
        g.add_edge(PdcEdge::new(5, 1, 1, PdcEdgeKind::MainAudio, 0)),
        Err(PdcError::SelfLoop {
            edge_id: 5,
            node_id: 1,
        })
    );
    assert_eq!(
        g.add_edge(PdcEdge::new(5, 99, 2, PdcEdgeKind::MainAudio, 0)),
        Err(PdcError::MissingEndpoint {
            edge_id: 5,
            endpoint_id: 99,
            role: "源",
        })
    );
    assert_eq!(
        g.add_edge(PdcEdge::new(5, 1, 99, PdcEdgeKind::MainAudio, 0)),
        Err(PdcError::MissingEndpoint {
            edge_id: 5,
            endpoint_id: 99,
            role: "目标",
        })
    );
    g.add_edge(PdcEdge::new(5, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    assert_eq!(
        g.add_edge(PdcEdge::new(5, 1, 2, PdcEdgeKind::Send, 0)),
        Err(PdcError::DuplicateEdgeId { edge_id: 5 })
    );

    let mut edge_overflow = PdcGraph::new();
    edge_overflow.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, u64::MAX))?;
    edge_overflow.add_node(PdcNode::new(2, "宿", PdcNodeKind::Output, 0))?;
    edge_overflow.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 1))?;
    let edge_ov_err = compute_pdc_plan(
        &edge_overflow,
        &PdcConfig {
            max_latency_samples: u64::MAX,
            ..PdcConfig::default()
        },
    );
    assert_eq!(
        edge_ov_err,
        Err(PdcError::LatencyOverflow {
            context: "连线输入延迟",
            node_id: 2,
        })
    );

    let mut node_overflow = PdcGraph::new();
    node_overflow.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, u64::MAX))?;
    node_overflow.add_node(PdcNode::new(2, "宿", PdcNodeKind::Output, 1))?;
    node_overflow.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    let node_ov_err = compute_pdc_plan(
        &node_overflow,
        &PdcConfig {
            max_latency_samples: u64::MAX,
            ..PdcConfig::default()
        },
    );
    assert_eq!(
        node_ov_err,
        Err(PdcError::LatencyOverflow {
            context: "节点输出延迟",
            node_id: 2,
        })
    );

    let mut max_err_graph = PdcGraph::new();
    max_err_graph.add_node(PdcNode::new(7, "超限", PdcNodeKind::Plugin, 501))?;
    assert_eq!(
        compute_pdc_plan(
            &max_err_graph,
            &PdcConfig {
                max_latency_samples: 500,
                ..PdcConfig::default()
            },
        ),
        Err(PdcError::MaxLatencyExceeded {
            node_id: 7,
            latency_samples: 501,
            max_latency_samples: 500,
        })
    );

    let mut too_many_nodes = PdcGraph::new();
    for id in 0..MAX_GRAPH_NODES {
        too_many_nodes.add_node(PdcNode::new(id as u64, "节点", PdcNodeKind::Track, 0))?;
    }
    assert_eq!(
        too_many_nodes.add_node(PdcNode::new(
            MAX_GRAPH_NODES as u64,
            "超限节点",
            PdcNodeKind::Track,
            0
        )),
        Err(PdcError::GraphNodeLimitExceeded {
            count: MAX_GRAPH_NODES + 1,
            limit: MAX_GRAPH_NODES,
        })
    );

    let mut too_many_edges = PdcGraph::new();
    too_many_edges.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, 0))?;
    too_many_edges.add_node(PdcNode::new(2, "宿", PdcNodeKind::Output, 0))?;
    for id in 0..MAX_GRAPH_EDGES {
        too_many_edges.add_edge(PdcEdge::new(id as u64, 1, 2, PdcEdgeKind::Send, 0))?;
    }
    assert_eq!(
        too_many_edges.add_edge(PdcEdge::new(
            MAX_GRAPH_EDGES as u64,
            1,
            2,
            PdcEdgeKind::Send,
            0
        )),
        Err(PdcError::GraphEdgeLimitExceeded {
            count: MAX_GRAPH_EDGES + 1,
            limit: MAX_GRAPH_EDGES,
        })
    );
    Ok(())
}
