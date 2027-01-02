use super::{
    AudioEdgeSpec, AudioNodeSpec, EdgeKind, GraphPolicy, GraphTopoError, NodeKind, ThreadAffinity,
    build_execution_plan, detect_cycle, summarize_plan_zh, validate_graph_structure,
    validate_policy, verify_execution_plan,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_node(
    node_id: u32,
    label: &str,
    kind: NodeKind,
    cost_us: u32,
    latency: u32,
    affinity: ThreadAffinity,
) -> AudioNodeSpec {
    AudioNodeSpec {
        node_id,
        label: label.to_string(),
        kind,
        sample_rate_hz: 48_000,
        channel_count: 2,
        latency_samples: latency,
        estimated_cost_us: cost_us,
        thread_affinity: affinity,
        enabled: true,
    }
}

fn make_edge(edge_id: u32, from_node: u32, to_node: u32, kind: EdgeKind) -> AudioEdgeSpec {
    AudioEdgeSpec {
        edge_id,
        from_node,
        to_node,
        kind,
        from_port: 0,
        to_port: 0,
        delay_samples: 0,
        channel_width: 2,
    }
}

#[test]
fn diamond_dag_builds_deterministic_levels_and_critical_path() {
    let nodes = vec![
        make_node(1, "输入", NodeKind::Input, 50, 0, ThreadAffinity::AnyWorker),
        make_node(
            2,
            "支路A",
            NodeKind::Effect,
            300,
            128,
            ThreadAffinity::AnyWorker,
        ),
        make_node(
            3,
            "支路B",
            NodeKind::Effect,
            120,
            64,
            ThreadAffinity::PinnedSerial,
        ),
        make_node(
            4,
            "混音总线",
            NodeKind::Mixer,
            80,
            32,
            ThreadAffinity::AnyWorker,
        ),
        make_node(
            5,
            "主输出",
            NodeKind::Output,
            40,
            16,
            ThreadAffinity::MainAudioThread,
        ),
    ];
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Audio),
        make_edge(11, 1, 3, EdgeKind::Audio),
        make_edge(12, 2, 4, EdgeKind::Audio),
        make_edge(13, 3, 4, EdgeKind::Sidechain),
        make_edge(14, 4, 5, EdgeKind::Audio),
    ];
    let policy = GraphPolicy::default();

    let plan = match build_execution_plan(&nodes, &edges, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };

    assert_eq!(plan.topo_order, vec![1, 2, 3, 4, 5]);
    assert_eq!(plan.levels.len(), 4);
    assert_eq!(plan.levels[1].node_ids, vec![2, 3]);
    assert_eq!(plan.levels[1].parallel_node_ids, vec![2]);
    assert_eq!(plan.levels[1].serial_node_ids, vec![3]);
    assert_eq!(plan.critical_path_nodes, vec![1, 2, 4, 5]);
    assert_eq!(plan.critical_path_cost_us, 470);
    assert_eq!(plan.critical_path_latency_samples, 176);
    assert_eq!(plan.total_cost_us, 590);
    assert!(plan.parallelism_ratio_bps > 10_000);
    assert!(verify_execution_plan(&nodes, &edges, &policy, &plan).is_ok());

    let summary = summarize_plan_zh(&plan);
    assert!(summary.contains("拓扑排序完成"));
    assert!(summary.contains("4 个并行执行层级"));
}

#[test]
fn detects_three_node_cycle_with_chinese_error() {
    let nodes = vec![
        make_node(
            1,
            "轨道1",
            NodeKind::Track,
            10,
            0,
            ThreadAffinity::AnyWorker,
        ),
        make_node(
            2,
            "效果2",
            NodeKind::Effect,
            10,
            0,
            ThreadAffinity::AnyWorker,
        ),
        make_node(3, "总线3", NodeKind::Bus, 10, 0, ThreadAffinity::AnyWorker),
        make_node(
            9,
            "主输出",
            NodeKind::Output,
            10,
            0,
            ThreadAffinity::MainAudioThread,
        ),
    ];
    let edges = vec![
        make_edge(1, 1, 2, EdgeKind::Audio),
        make_edge(2, 2, 3, EdgeKind::Audio),
        make_edge(3, 3, 1, EdgeKind::Audio),
    ];
    let err = build_execution_plan(&nodes, &edges, &GraphPolicy::default()).err();
    match err {
        Some(GraphTopoError::CycleDetected { cycle_nodes }) => {
            assert_eq!(cycle_nodes, vec![1, 2, 3, 1]);
            let msg = GraphTopoError::CycleDetected { cycle_nodes }.message_zh();
            assert!(msg.contains("存在环路"));
            assert!(msg.contains("1 -> 2 -> 3 -> 1"));
        }
        other => {
            assert!(false, "期望 CycleDetected，实际：{other:?}");
        }
    }
}

#[test]
fn standalone_detect_cycle_handles_acyclic_and_cyclic_graphs() {
    let mut nodes = BTreeSet::new();
    nodes.insert(1);
    nodes.insert(2);
    nodes.insert(3);

    let mut acyclic = BTreeMap::new();
    acyclic.insert(1, vec![2, 3]);
    acyclic.insert(2, vec![3]);
    assert!(detect_cycle(&nodes, &acyclic).is_none());

    let mut cyclic = BTreeMap::new();
    cyclic.insert(1, vec![2]);
    cyclic.insert(2, vec![3]);
    cyclic.insert(3, vec![2]);
    assert_eq!(detect_cycle(&nodes, &cyclic), Some(vec![2, 3, 2]));
}

#[test]
fn rejects_self_loop_and_allows_valid_feedback_delay_edge() {
    let nodes = vec![
        make_node(
            1,
            "延迟器",
            NodeKind::Effect,
            50,
            16,
            ThreadAffinity::AnyWorker,
        ),
        make_node(
            2,
            "输出",
            NodeKind::Output,
            20,
            0,
            ThreadAffinity::MainAudioThread,
        ),
    ];
    let strict_edges = vec![
        make_edge(1, 1, 1, EdgeKind::Audio),
        make_edge(2, 1, 2, EdgeKind::Audio),
    ];
    assert!(matches!(
        validate_graph_structure(&nodes, &strict_edges, &GraphPolicy::default()),
        Err(GraphTopoError::SelfLoopDetected {
            edge_id: 1,
            node_id: 1
        })
    ));

    let mut fb_edge = make_edge(10, 2, 1, EdgeKind::FeedbackDelay);
    fb_edge.delay_samples = 32;
    let fb_edges = vec![make_edge(2, 1, 2, EdgeKind::Audio), fb_edge];
    let policy = GraphPolicy {
        allow_feedback_delay_edges: true,
        min_feedback_delay_samples: 64,
        ..GraphPolicy::default()
    };
    assert!(matches!(
        build_execution_plan(&nodes, &fb_edges, &policy),
        Err(GraphTopoError::InvalidFeedbackDelay {
            edge_id: 10,
            delay_samples: 32,
            min_required: 64
        })
    ));

    let mut valid_fb = make_edge(10, 2, 1, EdgeKind::FeedbackDelay);
    valid_fb.delay_samples = 128;
    let valid_edges = vec![make_edge(2, 1, 2, EdgeKind::Audio), valid_fb];
    let plan = build_execution_plan(&nodes, &valid_edges, &policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.active_edge_count, 1);
        assert_eq!(p.ignored_feedback_edge_count, 1);
    }
}

#[test]
fn rejects_sample_rate_mismatch_and_missing_output_sink() {
    let mut n2 = make_node(
        2,
        "输出",
        NodeKind::Output,
        20,
        0,
        ThreadAffinity::MainAudioThread,
    );
    n2.sample_rate_hz = 44_100;
    let nodes = vec![
        make_node(1, "轨道", NodeKind::Track, 40, 0, ThreadAffinity::AnyWorker),
        n2,
    ];
    let edges = vec![make_edge(1, 1, 2, EdgeKind::Audio)];
    assert!(matches!(
        validate_graph_structure(&nodes, &edges, &GraphPolicy::default()),
        Err(GraphTopoError::SampleRateMismatch {
            edge_id: 1,
            from_node: 1,
            from_rate: 48_000,
            to_node: 2,
            to_rate: 44_100
        })
    ));

    let no_output = vec![make_node(
        1,
        "轨道",
        NodeKind::Track,
        40,
        0,
        ThreadAffinity::AnyWorker,
    )];
    assert!(matches!(
        validate_graph_structure(&no_output, &[], &GraphPolicy::default()),
        Err(GraphTopoError::MissingOutputSink)
    ));
}

#[test]
fn enforces_disconnected_nodes_level_width_and_cost_budgets() {
    let nodes = vec![
        make_node(1, "源A", NodeKind::Input, 100, 0, ThreadAffinity::AnyWorker),
        make_node(2, "源B", NodeKind::Input, 150, 0, ThreadAffinity::AnyWorker),
        make_node(3, "孤立", NodeKind::Track, 50, 0, ThreadAffinity::AnyWorker),
        make_node(
            4,
            "输出",
            NodeKind::Output,
            30,
            0,
            ThreadAffinity::MainAudioThread,
        ),
    ];
    let edges = vec![
        make_edge(1, 1, 4, EdgeKind::Audio),
        make_edge(2, 2, 4, EdgeKind::Audio),
    ];
    let strict_conn = GraphPolicy {
        allow_disconnected_nodes: false,
        ..GraphPolicy::default()
    };
    assert!(matches!(
        validate_graph_structure(&nodes, &edges, &strict_conn),
        Err(GraphTopoError::DisconnectedNodes { node_ids }) if node_ids == vec![3]
    ));

    let narrow_level = GraphPolicy {
        max_nodes_per_level: 2,
        ..GraphPolicy::default()
    };
    assert!(matches!(
        build_execution_plan(&nodes, &edges, &narrow_level),
        Err(GraphTopoError::LevelWidthExceeded {
            level_index: 0,
            actual: 3,
            max: 2
        })
    ));

    let tight_cost = GraphPolicy {
        max_cost_per_level_us: 200,
        ..GraphPolicy::default()
    };
    assert!(matches!(
        build_execution_plan(&nodes, &edges, &tight_cost),
        Err(GraphTopoError::LevelCostExceeded {
            level_index: 0,
            actual_us: 300,
            max_us: 200
        })
    ));
}

#[test]
fn validates_policy_and_detects_tampered_plan_postcondition() {
    let bad_policy = GraphPolicy {
        allow_feedback_delay_edges: true,
        min_feedback_delay_samples: 0,
        ..GraphPolicy::default()
    };
    assert!(matches!(
        validate_policy(&bad_policy),
        Err(GraphTopoError::InvalidPolicy { .. })
    ));

    let nodes = vec![
        make_node(1, "轨道", NodeKind::Track, 40, 0, ThreadAffinity::AnyWorker),
        make_node(
            2,
            "输出",
            NodeKind::Output,
            20,
            0,
            ThreadAffinity::MainAudioThread,
        ),
    ];
    let edges = vec![make_edge(1, 1, 2, EdgeKind::Audio)];
    let policy = GraphPolicy::default();
    let plan = build_execution_plan(&nodes, &edges, &policy);
    assert!(plan.is_ok());
    if let Ok(mut tampered) = plan {
        tampered.topo_order.reverse();
        assert!(matches!(
            verify_execution_plan(&nodes, &edges, &policy, &tampered),
            Err(GraphTopoError::PlanMismatch { .. })
        ));
    }
}

#[test]
fn disabled_nodes_excluded_from_cost_and_latency_budget() {
    let mut fx = make_node(
        2,
        "旁路效果器",
        NodeKind::Effect,
        900,
        512,
        ThreadAffinity::AnyWorker,
    );
    fx.enabled = false;
    let nodes = vec![
        make_node(1, "输入", NodeKind::Input, 30, 0, ThreadAffinity::AnyWorker),
        fx,
        make_node(
            3,
            "输出",
            NodeKind::Output,
            20,
            16,
            ThreadAffinity::MainAudioThread,
        ),
    ];
    let edges = vec![
        make_edge(1, 1, 2, EdgeKind::Audio),
        make_edge(2, 2, 3, EdgeKind::Audio),
    ];
    let policy = GraphPolicy {
        max_cost_per_level_us: 100,
        ..GraphPolicy::default()
    };
    let plan = build_execution_plan(&nodes, &edges, &policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.disabled_node_count, 1);
        assert_eq!(p.total_cost_us, 50);
        assert_eq!(p.critical_path_cost_us, 50);
        assert_eq!(p.critical_path_latency_samples, 16);
    }
}
