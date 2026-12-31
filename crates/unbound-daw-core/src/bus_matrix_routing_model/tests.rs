use std::collections::BTreeMap;

use super::{
    BUS_MATRIX_SCHEMA_VERSION_V1, BusKind, BusMatrixError, BusMatrixRoutingGraph, BusNode,
    BusNodeId, MatrixSnapshot, RoutingEdge, RoutingEdgeId, RoutingTapPoint,
};

type TestResult = Result<(), String>;

fn make_node(id: u64, name: &str, kind: BusKind, latency_samples: u32) -> BusNode {
    BusNode {
        id: BusNodeId::new(id),
        name: name.to_string(),
        kind,
        channels: 2,
        latency_samples,
        muted: false,
        solo: false,
        solo_safe: matches!(kind, BusKind::AuxFx | BusKind::Master),
    }
}

fn map_err(err: BusMatrixError) -> String {
    err.to_string()
}

#[test]
fn topological_sort_and_layers_are_deterministic() -> TestResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "底鼓", BusKind::Track, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(2, "军鼓", BusKind::Track, 16))
        .map_err(map_err)?;
    graph
        .add_node(make_node(10, "鼓组总线", BusKind::SubGroup, 64))
        .map_err(map_err)?;
    graph
        .add_node(make_node(20, "混响辅助", BusKind::AuxFx, 128))
        .map_err(map_err)?;
    graph
        .add_node(make_node(100, "主输出", BusKind::Master, 32))
        .map_err(map_err)?;

    graph
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(10),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(2),
            BusNodeId::new(10),
            -1.5,
            0.1,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(10),
            BusNodeId::new(20),
            -6.0,
            0.0,
            RoutingTapPoint::PreFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(10),
            BusNodeId::new(100),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(20),
            BusNodeId::new(100),
            -3.0,
            0.0,
            RoutingTapPoint::PostFx,
            false,
            true,
        )
        .map_err(map_err)?;

    let plan = graph.build_execution_plan().map_err(map_err)?;
    assert_eq!(
        plan.order,
        vec![
            BusNodeId::new(1),
            BusNodeId::new(2),
            BusNodeId::new(10),
            BusNodeId::new(20),
            BusNodeId::new(100),
        ]
    );
    assert_eq!(
        plan.layers,
        vec![
            vec![BusNodeId::new(1), BusNodeId::new(2)],
            vec![BusNodeId::new(10)],
            vec![BusNodeId::new(20)],
            vec![BusNodeId::new(100)],
        ]
    );
    assert_eq!(
        plan.cumulative_latency_samples.get(&BusNodeId::new(10)),
        Some(&80)
    );
    assert_eq!(
        plan.cumulative_latency_samples.get(&BusNodeId::new(20)),
        Some(&208)
    );
    assert_eq!(
        plan.cumulative_latency_samples.get(&BusNodeId::new(100)),
        Some(&240)
    );
    Ok(())
}

#[test]
fn self_loop_and_multi_hop_feedback_cycles_are_blocked() -> TestResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "轨道甲", BusKind::SubGroup, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(2, "轨道乙", BusKind::SubGroup, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(3, "轨道丙", BusKind::AuxFx, 0))
        .map_err(map_err)?;

    let self_err = match graph.add_edge(
        BusNodeId::new(1),
        BusNodeId::new(1),
        0.0,
        0.0,
        RoutingTapPoint::PostFader,
        false,
        true,
    ) {
        Ok(_) => return Err("自环路由应当被拦截".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        self_err,
        BusMatrixError::SelfLoop { node } if node == BusNodeId::new(1)
    ));
    assert!(self_err.to_string().contains("自环"));

    graph
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(2),
            BusNodeId::new(3),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;

    let cycle_err = match graph.add_edge(
        BusNodeId::new(3),
        BusNodeId::new(1),
        0.0,
        0.0,
        RoutingTapPoint::PostFader,
        false,
        true,
    ) {
        Ok(_) => return Err("多跳反馈环路应当被拦截".to_string()),
        Err(err) => err,
    };
    match cycle_err {
        BusMatrixError::FeedbackCycleDetected { path, summary } => {
            assert_eq!(
                path,
                vec![
                    BusNodeId::new(3),
                    BusNodeId::new(1),
                    BusNodeId::new(2),
                    BusNodeId::new(3),
                ]
            );
            assert!(summary.contains("轨道甲"));
            assert!(summary.contains("轨道乙"));
            assert!(summary.contains("轨道丙"));
            assert!(summary.contains("→"));
        }
        other => return Err(format!("错误类型不符合预期：{other}")),
    }

    let disabled_back_edge = graph
        .add_edge(
            BusNodeId::new(3),
            BusNodeId::new(1),
            0.0,
            0.0,
            RoutingTapPoint::PreFader,
            false,
            false,
        )
        .map_err(map_err)?;
    let enable_err = match graph.set_edge_enabled(disabled_back_edge, true) {
        Ok(()) => return Err("重新启用闭环连接应当被拦截".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        enable_err,
        BusMatrixError::FeedbackCycleDetected { .. }
    ));
    Ok(())
}

#[test]
fn master_outgoing_and_invalid_params_are_rejected() -> TestResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "主输出", BusKind::Master, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(2, "监听总线", BusKind::SubGroup, 0))
        .map_err(map_err)?;

    let master_err = match graph.add_edge(
        BusNodeId::new(1),
        BusNodeId::new(2),
        0.0,
        0.0,
        RoutingTapPoint::PostFader,
        false,
        true,
    ) {
        Ok(_) => return Err("主输出总线不得向外发送路由".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        master_err,
        BusMatrixError::MasterCannotRouteOut { .. }
    ));
    assert!(master_err.to_string().contains("主输出总线"));

    let gain_err = match graph.add_edge(
        BusNodeId::new(2),
        BusNodeId::new(1),
        36.0,
        0.0,
        RoutingTapPoint::PostFader,
        false,
        true,
    ) {
        Ok(_) => return Err("越界增益应当被拦截".to_string()),
        Err(err) => err,
    };
    assert!(matches!(gain_err, BusMatrixError::InvalidGainDb { .. }));

    let pan_err = match graph.add_edge(
        BusNodeId::new(2),
        BusNodeId::new(1),
        0.0,
        -1.5,
        RoutingTapPoint::PostFader,
        false,
        true,
    ) {
        Ok(_) => return Err("越界声像应当被拦截".to_string()),
        Err(err) => err,
    };
    assert!(matches!(pan_err, BusMatrixError::InvalidPan { .. }));

    let empty_name_err = match graph.add_node(make_node(3, "   ", BusKind::Track, 0)) {
        Ok(()) => return Err("空节点名称应当被拦截".to_string()),
        Err(err) => err,
    };
    assert!(matches!(empty_name_err, BusMatrixError::EmptyNodeName));

    let mut bad_channels = make_node(4, "异常轨道", BusKind::Track, 0);
    bad_channels.channels = 0;
    let channel_err = match graph.add_node(bad_channels) {
        Ok(()) => return Err("零通道节点应当被拦截".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        channel_err,
        BusMatrixError::InvalidChannelCount { .. }
    ));
    Ok(())
}

#[test]
fn deterministic_json_serialization_and_roundtrip_match() -> TestResult {
    let mut graph_a = BusMatrixRoutingGraph::new();
    graph_a
        .add_node(make_node(3, "主输出", BusKind::Master, 0))
        .map_err(map_err)?;
    graph_a
        .add_node(make_node(1, "人声", BusKind::Track, 0))
        .map_err(map_err)?;
    graph_a
        .add_node(make_node(2, "人声编组", BusKind::SubGroup, 32))
        .map_err(map_err)?;
    graph_a
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            -0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph_a
        .add_edge(
            BusNodeId::new(2),
            BusNodeId::new(3),
            0.0,
            -0.0,
            RoutingTapPoint::PostFader,
            true,
            true,
        )
        .map_err(map_err)?;

    let mut graph_b = BusMatrixRoutingGraph::new();
    graph_b
        .add_node(make_node(1, "人声", BusKind::Track, 0))
        .map_err(map_err)?;
    graph_b
        .add_node(make_node(2, "人声编组", BusKind::SubGroup, 32))
        .map_err(map_err)?;
    graph_b
        .add_node(make_node(3, "主输出", BusKind::Master, 0))
        .map_err(map_err)?;
    graph_b
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph_b
        .add_edge(
            BusNodeId::new(2),
            BusNodeId::new(3),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            true,
            true,
        )
        .map_err(map_err)?;

    let json_a = graph_a.to_json_string().map_err(map_err)?;
    let json_b = graph_b.to_json_string().map_err(map_err)?;
    assert_eq!(json_a, json_b);

    let checksum_a = graph_a.deterministic_checksum_fnv1a64().map_err(map_err)?;
    let checksum_b = graph_b.deterministic_checksum_fnv1a64().map_err(map_err)?;
    assert_eq!(checksum_a, checksum_b);

    let restored = BusMatrixRoutingGraph::from_json_str(&json_a).map_err(map_err)?;
    assert_eq!(restored, graph_a);
    let order = restored.topological_sort().map_err(map_err)?;
    assert_eq!(
        order,
        vec![BusNodeId::new(1), BusNodeId::new(2), BusNodeId::new(3)]
    );
    Ok(())
}

#[test]
fn snapshot_rejects_cyclic_state_and_bad_schema_version() -> TestResult {
    let mut nodes = BTreeMap::new();
    nodes.insert(BusNodeId::new(1), make_node(1, "甲", BusKind::SubGroup, 0));
    nodes.insert(BusNodeId::new(2), make_node(2, "乙", BusKind::SubGroup, 0));

    let mut edges = BTreeMap::new();
    edges.insert(
        RoutingEdgeId::new(1),
        RoutingEdge {
            id: RoutingEdgeId::new(1),
            source: BusNodeId::new(1),
            target: BusNodeId::new(2),
            gain_db: 0.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );
    edges.insert(
        RoutingEdgeId::new(2),
        RoutingEdge {
            id: RoutingEdgeId::new(2),
            source: BusNodeId::new(2),
            target: BusNodeId::new(1),
            gain_db: 0.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );

    let cyclic_snapshot = MatrixSnapshot {
        schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
        nodes: nodes.clone(),
        edges,
        next_edge_id: 3,
    };
    let cycle_err = match BusMatrixRoutingGraph::from_snapshot(cyclic_snapshot) {
        Ok(_) => return Err("含环快照应当被拒绝".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        cycle_err,
        BusMatrixError::FeedbackCycleDetected { .. }
    ));

    let bad_version_snapshot = MatrixSnapshot {
        schema_version: BUS_MATRIX_SCHEMA_VERSION_V1 + 99,
        nodes,
        edges: BTreeMap::new(),
        next_edge_id: 1,
    };
    let version_err = match BusMatrixRoutingGraph::from_snapshot(bad_version_snapshot) {
        Ok(_) => return Err("错误版本快照应当被拒绝".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        version_err,
        BusMatrixError::SchemaVersionMismatch { .. }
    ));
    Ok(())
}

#[test]
fn remove_node_cleans_incident_edges_and_allows_new_route() -> TestResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "吉他", BusKind::Track, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(2, "临时编组", BusKind::SubGroup, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(3, "主输出", BusKind::Master, 0))
        .map_err(map_err)?;

    graph
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(2),
            BusNodeId::new(3),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;

    graph.remove_node(BusNodeId::new(2)).map_err(map_err)?;
    assert!(graph.edges().is_empty());
    assert!(graph.outgoing_edges(BusNodeId::new(1)).is_empty());
    assert!(graph.incoming_edges(BusNodeId::new(3)).is_empty());

    let direct_id = graph
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(3),
            -2.0,
            0.25,
            RoutingTapPoint::PostFx,
            false,
            true,
        )
        .map_err(map_err)?;
    graph.set_edge_gain_db(direct_id, -3.5).map_err(map_err)?;
    graph.set_edge_pan(direct_id, -0.5).map_err(map_err)?;
    let updated = match graph.edge(direct_id) {
        Some(edge) => edge,
        None => return Err("直连路由应当存在".to_string()),
    };
    assert_eq!(updated.gain_db, -3.5);
    assert_eq!(updated.pan, -0.5);
    Ok(())
}
