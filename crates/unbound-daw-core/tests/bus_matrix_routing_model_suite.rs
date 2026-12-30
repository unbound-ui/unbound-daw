#[path = "../src/bus_matrix_routing_model/mod.rs"]
mod bus_matrix_routing_model;

use std::collections::BTreeMap;

use bus_matrix_routing_model::{
    BUS_MATRIX_SCHEMA_VERSION_V1, BusKind, BusMatrixError, BusMatrixRoutingGraph, BusNode,
    BusNodeId, ExecutionPlan, MAX_CHANNELS, MAX_PAN, MAX_SEND_GAIN_DB, MIN_PAN, MIN_SEND_GAIN_DB,
    MatrixSnapshot, RoutingEdge, RoutingEdgeId, RoutingTapPoint, fnv1a_64,
};

type SuiteResult = Result<(), String>;

fn map_err(err: BusMatrixError) -> String {
    err.to_string()
}

fn make_node(id: u64, name: &str, kind: BusKind, channels: u16, latency_samples: u32) -> BusNode {
    BusNode {
        id: BusNodeId::new(id),
        name: name.to_string(),
        kind,
        channels,
        latency_samples,
        muted: false,
        solo: false,
        solo_safe: false,
    }
}

fn reference_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn build_standard_mix_graph() -> Result<BusMatrixRoutingGraph, String> {
    let mut graph = BusMatrixRoutingGraph::default();
    let nodes = [
        make_node(50, "主输出", BusKind::Master, 2, 16),
        make_node(30, "混响辅助", BusKind::AuxFx, 2, 256),
        make_node(10, "人声轨", BusKind::Track, 2, 32),
        make_node(20, "鼓组总线", BusKind::SubGroup, 8, 64),
        make_node(40, "侧链总线", BusKind::Sidechain, 1, 12),
        make_node(5, "贝斯轨", BusKind::Track, 1, 24),
    ];
    for node in nodes {
        graph.add_node(node).map_err(map_err)?;
    }
    graph
        .add_edge(
            BusNodeId::new(5),
            BusNodeId::new(20),
            -3.0,
            -0.25,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(10),
            BusNodeId::new(20),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(10),
            BusNodeId::new(30),
            -12.0,
            0.4,
            RoutingTapPoint::PreFader,
            true,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(20),
            BusNodeId::new(30),
            -6.0,
            0.0,
            RoutingTapPoint::PostFx,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(5),
            BusNodeId::new(40),
            -18.0,
            0.0,
            RoutingTapPoint::PreFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(20),
            BusNodeId::new(50),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(30),
            BusNodeId::new(50),
            -8.5,
            0.0,
            RoutingTapPoint::PostFx,
            false,
            true,
        )
        .map_err(map_err)?;
    graph
        .add_edge(
            BusNodeId::new(40),
            BusNodeId::new(50),
            -96.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    Ok(graph)
}

#[test]
fn id_display_and_enum_metadata_cover_all_variants() {
    let node_id = BusNodeId::new(42);
    let edge_id = RoutingEdgeId::new(7);
    assert_eq!(node_id.get(), 42);
    assert_eq!(edge_id.get(), 7);
    assert_eq!(node_id.to_string(), "42");
    assert_eq!(edge_id.to_string(), "7");

    assert_eq!(BusKind::ALL.len(), 5);
    assert_eq!(BusKind::Track.label_zh(), "轨道");
    assert_eq!(BusKind::SubGroup.label_zh(), "编组总线");
    assert_eq!(BusKind::AuxFx.label_zh(), "效果辅助总线");
    assert_eq!(BusKind::Sidechain.label_zh(), "侧链总线");
    assert_eq!(BusKind::Master.label_zh(), "主输出总线");

    assert_eq!(RoutingTapPoint::default(), RoutingTapPoint::PostFader);
    assert_eq!(RoutingTapPoint::ALL.len(), 3);
    assert_eq!(RoutingTapPoint::PreFader.label_zh(), "推子前");
    assert_eq!(RoutingTapPoint::PostFader.label_zh(), "推子后");
    assert_eq!(RoutingTapPoint::PostFx.label_zh(), "效果器后");

    let node = make_node(9, "  主唱  ", BusKind::Track, 2, 0);
    assert_eq!(node.display_label_zh(), "主唱(9)");
}

#[test]
fn node_and_edge_validation_enforce_boundaries() {
    let empty_name = make_node(1, "   ", BusKind::Track, 2, 0);
    assert_eq!(empty_name.validate(), Err(BusMatrixError::EmptyNodeName));

    let zero_channels = make_node(2, "零通道", BusKind::Track, 0, 0);
    assert_eq!(
        zero_channels.validate(),
        Err(BusMatrixError::InvalidChannelCount {
            node: BusNodeId::new(2),
            channels: 0,
        })
    );

    let too_many_channels = make_node(3, "超限通道", BusKind::Track, MAX_CHANNELS + 1, 0);
    assert_eq!(
        too_many_channels.validate(),
        Err(BusMatrixError::InvalidChannelCount {
            node: BusNodeId::new(3),
            channels: MAX_CHANNELS + 1,
        })
    );

    let min_ok = make_node(4, "单声道", BusKind::Track, 1, 0);
    let max_ok = make_node(5, "多声道", BusKind::SubGroup, MAX_CHANNELS, 128);
    assert_eq!(min_ok.validate(), Ok(()));
    assert_eq!(max_ok.validate(), Ok(()));

    let valid_edge = RoutingEdge {
        id: RoutingEdgeId::new(1),
        source: BusNodeId::new(4),
        target: BusNodeId::new(5),
        gain_db: MIN_SEND_GAIN_DB,
        pan: MIN_PAN,
        tap_point: RoutingTapPoint::PreFader,
        phase_invert: false,
        enabled: true,
    };
    assert_eq!(valid_edge.validate(), Ok(()));

    let valid_edge_max = RoutingEdge {
        gain_db: MAX_SEND_GAIN_DB,
        pan: MAX_PAN,
        ..valid_edge.clone()
    };
    assert_eq!(valid_edge_max.validate(), Ok(()));

    for bad_gain in [MIN_SEND_GAIN_DB - 0.1, MAX_SEND_GAIN_DB + 0.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let edge = RoutingEdge {
            gain_db: bad_gain,
            ..valid_edge.clone()
        };
        assert!(matches!(
            edge.validate(),
            Err(BusMatrixError::InvalidGainDb { .. })
        ));
    }

    for bad_pan in [MIN_PAN - 0.01, MAX_PAN + 0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let edge = RoutingEdge {
            pan: bad_pan,
            ..valid_edge.clone()
        };
        assert!(matches!(
            edge.validate(),
            Err(BusMatrixError::InvalidPan { .. })
        ));
    }
}

#[test]
fn kahn_topological_sort_layers_and_latency_are_deterministic() -> SuiteResult {
    let graph = build_standard_mix_graph()?;
    let plan: ExecutionPlan = graph.build_execution_plan().map_err(map_err)?;
    let topo = graph.topological_sort().map_err(map_err)?;

    let expected_order = vec![
        BusNodeId::new(5),
        BusNodeId::new(10),
        BusNodeId::new(20),
        BusNodeId::new(40),
        BusNodeId::new(30),
        BusNodeId::new(50),
    ];
    let expected_layers = vec![
        vec![BusNodeId::new(5), BusNodeId::new(10)],
        vec![BusNodeId::new(20), BusNodeId::new(40)],
        vec![BusNodeId::new(30)],
        vec![BusNodeId::new(50)],
    ];

    assert_eq!(plan.order, expected_order);
    assert_eq!(topo, expected_order);
    assert_eq!(plan.layers, expected_layers);

    assert_eq!(plan.cumulative_latency_samples.get(&BusNodeId::new(5)), Some(&24));
    assert_eq!(plan.cumulative_latency_samples.get(&BusNodeId::new(10)), Some(&32));
    assert_eq!(plan.cumulative_latency_samples.get(&BusNodeId::new(20)), Some(&96));
    assert_eq!(plan.cumulative_latency_samples.get(&BusNodeId::new(40)), Some(&36));
    assert_eq!(plan.cumulative_latency_samples.get(&BusNodeId::new(30)), Some(&352));
    assert_eq!(plan.cumulative_latency_samples.get(&BusNodeId::new(50)), Some(&368));
    Ok(())
}

#[test]
fn kahn_empty_disconnected_and_saturating_latency() -> SuiteResult {
    let empty = BusMatrixRoutingGraph::new();
    let empty_plan = empty.build_execution_plan().map_err(map_err)?;
    assert!(empty_plan.order.is_empty());
    assert!(empty_plan.layers.is_empty());
    assert!(empty_plan.cumulative_latency_samples.is_empty());

    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(30, "独立C", BusKind::Track, 2, u32::MAX - 5))
        .map_err(map_err)?;
    graph
        .add_node(make_node(10, "独立A", BusKind::Track, 2, 100))
        .map_err(map_err)?;
    graph
        .add_node(make_node(20, "独立B", BusKind::SubGroup, 2, 20))
        .map_err(map_err)?;

    let disconnected_plan = graph.build_execution_plan().map_err(map_err)?;
    assert_eq!(
        disconnected_plan.order,
        vec![BusNodeId::new(10), BusNodeId::new(20), BusNodeId::new(30)]
    );
    assert_eq!(
        disconnected_plan.layers,
        vec![vec![BusNodeId::new(10), BusNodeId::new(20), BusNodeId::new(30)]]
    );

    graph
        .add_edge(
            BusNodeId::new(30),
            BusNodeId::new(20),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;
    let sat_plan = graph.build_execution_plan().map_err(map_err)?;
    assert_eq!(
        sat_plan.cumulative_latency_samples.get(&BusNodeId::new(20)),
        Some(&u32::MAX)
    );
    Ok(())
}

#[test]
fn self_loop_and_multi_hop_cycles_are_intercepted() -> SuiteResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "轨道甲", BusKind::Track, 2, 10))
        .map_err(map_err)?;
    graph
        .add_node(make_node(2, "编组乙", BusKind::SubGroup, 2, 20))
        .map_err(map_err)?;
    graph
        .add_node(make_node(3, "辅助丙", BusKind::AuxFx, 2, 30))
        .map_err(map_err)?;
    graph
        .add_node(make_node(4, "侧链丁", BusKind::Sidechain, 1, 40))
        .map_err(map_err)?;

    for enabled in [true, false] {
        let err = graph.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(1),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            enabled,
        );
        assert_eq!(
            err,
            Err(BusMatrixError::SelfLoop {
                node: BusNodeId::new(1),
            })
        );
    }

    let e12 = graph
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
    graph
        .add_edge(
            BusNodeId::new(3),
            BusNodeId::new(4),
            0.0,
            0.0,
            RoutingTapPoint::PostFx,
            false,
            true,
        )
        .map_err(map_err)?;

    match graph.add_edge(
        BusNodeId::new(2),
        BusNodeId::new(1),
        0.0,
        0.0,
        RoutingTapPoint::PreFader,
        false,
        true,
    ) {
        Err(BusMatrixError::FeedbackCycleDetected { path, summary }) => {
            assert_eq!(
                path,
                vec![BusNodeId::new(2), BusNodeId::new(1), BusNodeId::new(2)]
            );
            assert_eq!(summary, "编组乙(2) → 轨道甲(1) → 编组乙(2)");
        }
        other => return Err(format!("预期 2 跳反馈环拦截，实际为 {other:?}")),
    }

    match graph.add_edge(
        BusNodeId::new(4),
        BusNodeId::new(1),
        -6.0,
        0.0,
        RoutingTapPoint::PostFader,
        false,
        true,
    ) {
        Err(BusMatrixError::FeedbackCycleDetected { path, summary }) => {
            assert_eq!(
                path,
                vec![
                    BusNodeId::new(4),
                    BusNodeId::new(1),
                    BusNodeId::new(2),
                    BusNodeId::new(3),
                    BusNodeId::new(4),
                ]
            );
            assert_eq!(
                summary,
                "侧链丁(4) → 轨道甲(1) → 编组乙(2) → 辅助丙(3) → 侧链丁(4)"
            );
        }
        other => return Err(format!("预期 4 跳反馈环拦截，实际为 {other:?}")),
    }

    let disabled_back = graph
        .add_edge(
            BusNodeId::new(4),
            BusNodeId::new(1),
            -6.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            false,
        )
        .map_err(map_err)?;
    assert_eq!(graph.edges().len(), 4);

    match graph.set_edge_enabled(disabled_back, true) {
        Err(BusMatrixError::FeedbackCycleDetected { path, summary }) => {
            assert_eq!(
                path,
                vec![
                    BusNodeId::new(4),
                    BusNodeId::new(1),
                    BusNodeId::new(2),
                    BusNodeId::new(3),
                    BusNodeId::new(4),
                ]
            );
            assert!(summary.contains(" → "));
        }
        other => return Err(format!("预期重新启用回环边被拦截，实际为 {other:?}")),
    }

    graph.set_edge_enabled(e12, false).map_err(map_err)?;
    graph
        .set_edge_enabled(disabled_back, true)
        .map_err(map_err)?;
    let order = graph.topological_sort().map_err(map_err)?;
    assert_eq!(
        order,
        vec![
            BusNodeId::new(2),
            BusNodeId::new(3),
            BusNodeId::new(4),
            BusNodeId::new(1),
        ]
    );

    assert!(matches!(
        graph.set_edge_enabled(e12, true),
        Err(BusMatrixError::FeedbackCycleDetected { .. })
    ));
    Ok(())
}

#[test]
fn master_output_cannot_send_out_in_graph_or_snapshot() -> SuiteResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "轨道A", BusKind::Track, 2, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(99, "主输出", BusKind::Master, 2, 0))
        .map_err(map_err)?;

    for enabled in [true, false] {
        assert_eq!(
            graph.add_edge(
                BusNodeId::new(99),
                BusNodeId::new(1),
                0.0,
                0.0,
                RoutingTapPoint::PostFader,
                false,
                enabled,
            ),
            Err(BusMatrixError::MasterCannotRouteOut {
                node: BusNodeId::new(99),
            })
        );
    }

    assert_eq!(
        graph.add_edge(
            BusNodeId::new(99),
            BusNodeId::new(99),
            0.0,
            0.0,
            RoutingTapPoint::PreFader,
            false,
            false,
        ),
        Err(BusMatrixError::MasterCannotRouteOut {
            node: BusNodeId::new(99),
        })
    );

    let mut snapshot = graph.to_snapshot();
    snapshot.edges.insert(
        RoutingEdgeId::new(1),
        RoutingEdge {
            id: RoutingEdgeId::new(1),
            source: BusNodeId::new(99),
            target: BusNodeId::new(1),
            gain_db: 0.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );
    snapshot.next_edge_id = 2;

    assert_eq!(
        BusMatrixRoutingGraph::from_snapshot(snapshot),
        Err(BusMatrixError::MasterCannotRouteOut {
            node: BusNodeId::new(99),
        })
    );
    Ok(())
}

#[test]
fn duplicate_edges_crud_and_remove_node_cleanup() -> SuiteResult {
    let mut graph = BusMatrixRoutingGraph::new();
    graph
        .add_node(make_node(1, "源A", BusKind::Track, 2, 0))
        .map_err(map_err)?;
    assert_eq!(
        graph.add_node(make_node(1, "重复A", BusKind::Track, 2, 0)),
        Err(BusMatrixError::DuplicateNode {
            node: BusNodeId::new(1),
        })
    );
    graph
        .add_node(make_node(2, "目标B", BusKind::SubGroup, 2, 0))
        .map_err(map_err)?;
    graph
        .add_node(make_node(3, "主输出", BusKind::Master, 2, 0))
        .map_err(map_err)?;

    assert_eq!(
        graph.add_edge(
            BusNodeId::new(404),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        ),
        Err(BusMatrixError::NodeNotFound {
            node: BusNodeId::new(404),
        })
    );
    assert_eq!(
        graph.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(404),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        ),
        Err(BusMatrixError::NodeNotFound {
            node: BusNodeId::new(404),
        })
    );

    let e_pre = graph
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            -3.0,
            -0.5,
            RoutingTapPoint::PreFader,
            false,
            true,
        )
        .map_err(map_err)?;
    let e_post = graph
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.5,
            RoutingTapPoint::PostFader,
            true,
            true,
        )
        .map_err(map_err)?;
    assert_eq!(
        graph.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PreFader,
            false,
            false,
        ),
        Err(BusMatrixError::DuplicateEdge {
            source_node: BusNodeId::new(1),
            target: BusNodeId::new(2),
            tap_point: "推子前",
        })
    );
    graph
        .add_edge(
            BusNodeId::new(2),
            BusNodeId::new(3),
            0.0,
            0.0,
            RoutingTapPoint::PostFx,
            false,
            true,
        )
        .map_err(map_err)?;

    assert_eq!(graph.outgoing_edges(BusNodeId::new(1)).len(), 2);
    assert_eq!(graph.incoming_edges(BusNodeId::new(2)).len(), 2);
    assert!(graph.node(BusNodeId::new(2)).is_some());
    assert!(graph.edge(e_pre).is_some());

    graph.set_edge_gain_db(e_pre, -0.0).map_err(map_err)?;
    graph.set_edge_pan(e_pre, -0.0).map_err(map_err)?;
    let updated = graph
        .edge(e_pre)
        .ok_or_else(|| "缺少刚更新的路由边".to_string())?;
    assert_eq!(updated.gain_db.to_bits(), 0.0_f64.to_bits());
    assert_eq!(updated.pan.to_bits(), 0.0_f64.to_bits());

    assert!(matches!(
        graph.set_edge_gain_db(RoutingEdgeId::new(999), 0.0),
        Err(BusMatrixError::EdgeNotFound { .. })
    ));
    assert!(matches!(
        graph.set_edge_pan(RoutingEdgeId::new(999), 0.0),
        Err(BusMatrixError::EdgeNotFound { .. })
    ));
    assert!(matches!(
        graph.set_edge_enabled(RoutingEdgeId::new(999), false),
        Err(BusMatrixError::EdgeNotFound { .. })
    ));
    assert!(matches!(
        graph.remove_edge(RoutingEdgeId::new(999)),
        Err(BusMatrixError::EdgeNotFound { .. })
    ));

    let removed_edge = graph.remove_edge(e_post).map_err(map_err)?;
    assert_eq!(removed_edge.id, e_post);
    assert_eq!(graph.outgoing_edges(BusNodeId::new(1)).len(), 1);

    let removed_node = graph.remove_node(BusNodeId::new(2)).map_err(map_err)?;
    assert_eq!(removed_node.id, BusNodeId::new(2));
    assert!(graph.node(BusNodeId::new(2)).is_none());
    assert!(graph.edges().is_empty());
    assert_eq!(
        graph.remove_node(BusNodeId::new(2)),
        Err(BusMatrixError::NodeNotFound {
            node: BusNodeId::new(2),
        })
    );
    Ok(())
}

#[test]
fn deterministic_json_and_fnv1a64_checksum_verification() -> SuiteResult {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(
        fnv1a_64(b"unbound-daw-bus-matrix"),
        reference_fnv1a_64(b"unbound-daw-bus-matrix")
    );

    let mut graph_a = BusMatrixRoutingGraph::new();
    graph_a
        .add_node(make_node(20, "编组", BusKind::SubGroup, 2, 64))
        .map_err(map_err)?;
    graph_a
        .add_node(make_node(10, "轨道", BusKind::Track, 2, 32))
        .map_err(map_err)?;
    graph_a
        .add_edge(
            BusNodeId::new(10),
            BusNodeId::new(20),
            -0.0,
            -0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;

    let mut graph_b = BusMatrixRoutingGraph::new();
    graph_b
        .add_node(make_node(10, "轨道", BusKind::Track, 2, 32))
        .map_err(map_err)?;
    graph_b
        .add_node(make_node(20, "编组", BusKind::SubGroup, 2, 64))
        .map_err(map_err)?;
    graph_b
        .add_edge(
            BusNodeId::new(10),
            BusNodeId::new(20),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )
        .map_err(map_err)?;

    let json_a = graph_a.to_json_string().map_err(map_err)?;
    let json_b = graph_b.to_json_string().map_err(map_err)?;
    let pretty_a = graph_a.to_json_pretty().map_err(map_err)?;

    assert_eq!(json_a, json_b);
    assert!(!json_a.contains("-0.0"));
    assert!(pretty_a.contains('\n'));
    assert_eq!(
        graph_a.deterministic_checksum_fnv1a64().map_err(map_err)?,
        reference_fnv1a_64(json_a.as_bytes())
    );
    assert_eq!(
        graph_a.deterministic_checksum_fnv1a64().map_err(map_err)?,
        graph_b.deterministic_checksum_fnv1a64().map_err(map_err)?
    );

    let restored = BusMatrixRoutingGraph::from_json_str(&json_a).map_err(map_err)?;
    assert_eq!(restored, graph_a);
    let restored_pretty = BusMatrixRoutingGraph::from_json_str(&pretty_a).map_err(map_err)?;
    assert_eq!(restored_pretty, graph_a);

    graph_b
        .set_edge_gain_db(RoutingEdgeId::new(1), -1.5)
        .map_err(map_err)?;
    assert_ne!(
        graph_a.deterministic_checksum_fnv1a64().map_err(map_err)?,
        graph_b.deterministic_checksum_fnv1a64().map_err(map_err)?
    );
    Ok(())
}

#[test]
fn snapshot_deserialization_rejects_corrupt_and_invalid_states() -> SuiteResult {
    assert!(matches!(
        BusMatrixRoutingGraph::from_json_str("{not-json"),
        Err(BusMatrixError::DeserializationFailed { .. })
    ));

    let bad_version = MatrixSnapshot {
        schema_version: BUS_MATRIX_SCHEMA_VERSION_V1 + 1,
        nodes: BTreeMap::new(),
        edges: BTreeMap::new(),
        next_edge_id: 1,
    };
    assert_eq!(
        BusMatrixRoutingGraph::from_snapshot(bad_version),
        Err(BusMatrixError::SchemaVersionMismatch {
            found: BUS_MATRIX_SCHEMA_VERSION_V1 + 1,
            required_version: BUS_MATRIX_SCHEMA_VERSION_V1,
        })
    );

    let mut nodes = BTreeMap::new();
    nodes.insert(BusNodeId::new(1), make_node(1, "甲", BusKind::Track, 2, 0));
    nodes.insert(BusNodeId::new(2), make_node(2, "乙", BusKind::SubGroup, 2, 0));

    let mut self_loop_edges = BTreeMap::new();
    self_loop_edges.insert(
        RoutingEdgeId::new(1),
        RoutingEdge {
            id: RoutingEdgeId::new(1),
            source: BusNodeId::new(1),
            target: BusNodeId::new(1),
            gain_db: 0.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );
    assert_eq!(
        BusMatrixRoutingGraph::from_snapshot(MatrixSnapshot {
            schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
            nodes: nodes.clone(),
            edges: self_loop_edges,
            next_edge_id: 2,
        }),
        Err(BusMatrixError::SelfLoop {
            node: BusNodeId::new(1),
        })
    );

    let mut cycle_edges = BTreeMap::new();
    cycle_edges.insert(
        RoutingEdgeId::new(1),
        RoutingEdge {
            id: RoutingEdgeId::new(1),
            source: BusNodeId::new(1),
            target: BusNodeId::new(2),
            gain_db: -0.0,
            pan: -0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );
    cycle_edges.insert(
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
    match BusMatrixRoutingGraph::from_snapshot(MatrixSnapshot {
        schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
        nodes: nodes.clone(),
        edges: cycle_edges,
        next_edge_id: 1,
    }) {
        Err(BusMatrixError::FeedbackCycleDetected { path, summary }) => {
            assert_eq!(
                path,
                vec![BusNodeId::new(1), BusNodeId::new(2), BusNodeId::new(1)]
            );
            assert_eq!(summary, "甲(1) → 乙(2) → 甲(1)");
        }
        other => return Err(format!("预期快照环路检测失败，实际为 {other:?}")),
    }

    let mut duplicate_edges = BTreeMap::new();
    duplicate_edges.insert(
        RoutingEdgeId::new(1),
        RoutingEdge {
            id: RoutingEdgeId::new(1),
            source: BusNodeId::new(1),
            target: BusNodeId::new(2),
            gain_db: 0.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFx,
            phase_invert: false,
            enabled: true,
        },
    );
    duplicate_edges.insert(
        RoutingEdgeId::new(2),
        RoutingEdge {
            id: RoutingEdgeId::new(2),
            source: BusNodeId::new(1),
            target: BusNodeId::new(2),
            gain_db: -3.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFx,
            phase_invert: false,
            enabled: false,
        },
    );
    assert_eq!(
        BusMatrixRoutingGraph::from_snapshot(MatrixSnapshot {
            schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
            nodes: nodes.clone(),
            edges: duplicate_edges,
            next_edge_id: 3,
        }),
        Err(BusMatrixError::DuplicateEdge {
            source_node: BusNodeId::new(1),
            target: BusNodeId::new(2),
            tap_point: "效果器后",
        })
    );

    let mut repair_edges = BTreeMap::new();
    repair_edges.insert(
        RoutingEdgeId::new(5),
        RoutingEdge {
            id: RoutingEdgeId::new(5),
            source: BusNodeId::new(1),
            target: BusNodeId::new(2),
            gain_db: -0.0,
            pan: -0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );
    let mut repaired = BusMatrixRoutingGraph::from_snapshot(MatrixSnapshot {
        schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
        nodes: nodes.clone(),
        edges: repair_edges,
        next_edge_id: 1,
    })
    .map_err(map_err)?;
    let repaired_edge = repaired
        .edge(RoutingEdgeId::new(5))
        .ok_or_else(|| "缺少修复后的路由边".to_string())?;
    assert_eq!(repaired_edge.gain_db.to_bits(), 0.0_f64.to_bits());
    assert_eq!(repaired_edge.pan.to_bits(), 0.0_f64.to_bits());
    let next_id = repaired
        .add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PreFader,
            false,
            true,
        )
        .map_err(map_err)?;
    assert_eq!(next_id, RoutingEdgeId::new(6));

    let mut overflow_edges = BTreeMap::new();
    overflow_edges.insert(
        RoutingEdgeId::new(u64::MAX),
        RoutingEdge {
            id: RoutingEdgeId::new(u64::MAX),
            source: BusNodeId::new(1),
            target: BusNodeId::new(2),
            gain_db: 0.0,
            pan: 0.0,
            tap_point: RoutingTapPoint::PostFader,
            phase_invert: false,
            enabled: true,
        },
    );
    assert_eq!(
        BusMatrixRoutingGraph::from_snapshot(MatrixSnapshot {
            schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
            nodes,
            edges: overflow_edges,
            next_edge_id: 0,
        }),
        Err(BusMatrixError::EdgeIdOverflow)
    );
    Ok(())
}
