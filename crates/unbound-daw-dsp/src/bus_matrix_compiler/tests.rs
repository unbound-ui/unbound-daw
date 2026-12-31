use super::{
    BusMatrixCompiler, BusNodeKind, CompileError, CompilerConfig, EdgeRouteKind, EdgeSpec,
    MAX_BUS_NODES, MAX_ROUTING_EDGES, NodeSpec, TapPoint,
};

fn make_simple_mixer() -> (Vec<NodeSpec>, Vec<EdgeSpec>) {
    let nodes = vec![
        NodeSpec::new(1, BusNodeKind::Track, 2, 128),
        NodeSpec::new(2, BusNodeKind::Track, 2, 512),
        NodeSpec::new(10, BusNodeKind::SubGroup, 2, 64),
        NodeSpec::new(20, BusNodeKind::AuxFx, 2, 256),
        NodeSpec::new(30, BusNodeKind::Sidechain, 2, 0),
        NodeSpec::new(99, BusNodeKind::Master, 2, 32),
    ];
    let edges = vec![
        EdgeSpec::new(101, 1, 10, 0.0, 0.0, TapPoint::PostFx),
        EdgeSpec::new(102, 2, 10, -3.0, 0.0, TapPoint::PostFx),
        EdgeSpec::new(103, 1, 20, -6.0, -0.5, TapPoint::PostFader),
        EdgeSpec::new(104, 2, 30, 0.0, 0.0, TapPoint::PreFader),
        EdgeSpec::new(105, 10, 99, 0.0, 0.0, TapPoint::PostFx),
        EdgeSpec::new(106, 20, 99, -12.0, 0.5, TapPoint::PostFx),
    ];
    (nodes, edges)
}

#[test]
fn compile_simple_mixer_and_verify_pdc_and_layers() -> Result<(), CompileError> {
    let (nodes, edges) = make_simple_mixer();
    let compiler = BusMatrixCompiler::with_default_config();
    let plan = compiler.compile(&nodes, &edges)?;

    assert_eq!(plan.nodes().len(), 6);
    assert_eq!(plan.edges().len(), 6);
    assert_eq!(plan.layers().len(), 3);
    assert!(plan.verify_digest());
    assert_eq!(plan.digest_hex().len(), 16);

    let l0 = match plan.layer_nodes(0) {
        Some(slice) => slice,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(l0.len(), 2);
    assert_eq!(l0[0].node_id, 1);
    assert_eq!(l0[1].node_id, 2);

    let group_slot = match plan.node_by_id(10) {
        Some(slot) => *slot,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(group_slot.input_arrival_latency_samples, 512);
    assert_eq!(group_slot.output_latency_samples, 576);

    let master_slot = match plan.node_by_id(99) {
        Some(slot) => *slot,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(master_slot.input_arrival_latency_samples, 576);
    assert_eq!(master_slot.output_latency_samples, 608);
    assert_eq!(plan.total_latency_samples, 608);

    let edge_fast = match plan.edge_by_id(101) {
        Some(edge) => *edge,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(edge_fast.compensation_samples, 384);
    assert_eq!(edge_fast.route_kind, EdgeRouteKind::MainRoute);

    let edge_aux_to_master = match plan.edge_by_id(106) {
        Some(edge) => *edge,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(edge_aux_to_master.source_latency_samples, 384);
    assert_eq!(edge_aux_to_master.compensation_samples, 192);

    let edge_sc = match plan.edge_by_id(104) {
        Some(edge) => *edge,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(edge_sc.route_kind, EdgeRouteKind::SidechainKey);
    assert_eq!(edge_sc.source_latency_samples, 0);

    let latency_map = plan.cumulative_latency_map();
    assert_eq!(latency_map.get(&99), Some(&608));
    let comp_map = plan.compensation_delay_map();
    assert_eq!(comp_map.get(&101), Some(&384));
    assert_eq!(plan.max_edge_compensation_samples, 384);
    Ok(())
}

#[test]
fn deterministic_digest_across_input_order() -> Result<(), CompileError> {
    let (nodes, edges) = make_simple_mixer();
    let mut rev_nodes = nodes.clone();
    rev_nodes.reverse();
    let mut rev_edges = edges.clone();
    rev_edges.reverse();

    let compiler = BusMatrixCompiler::with_default_config();
    let plan_a = compiler.compile(&nodes, &edges)?;
    let plan_b = compiler.compile(&rev_nodes, &rev_edges)?;

    assert_eq!(plan_a.digest_fnv1a64, plan_b.digest_fnv1a64);
    assert_eq!(plan_a.nodes(), plan_b.nodes());
    assert_eq!(plan_a.edges(), plan_b.edges());
    assert_eq!(plan_a.layers(), plan_b.layers());
    Ok(())
}

#[test]
fn split_pre_and_post_fader_latency() -> Result<(), CompileError> {
    let nodes = vec![
        NodeSpec::with_split_latency(1, BusNodeKind::Track, 2, 100, 300),
        NodeSpec::new(2, BusNodeKind::AuxFx, 2, 50),
        NodeSpec::new(3, BusNodeKind::SubGroup, 2, 0),
    ];
    let edges = vec![
        EdgeSpec::new(1, 1, 2, 0.0, 0.0, TapPoint::PreFader),
        EdgeSpec::new(2, 1, 3, 0.0, 0.0, TapPoint::PostFader),
        EdgeSpec::new(3, 2, 3, 0.0, 0.0, TapPoint::PostFx),
    ];
    let compiler = BusMatrixCompiler::with_default_config();
    let plan = compiler.compile(&nodes, &edges)?;

    let aux_edge = match plan.edge_by_id(1) {
        Some(edge) => *edge,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(aux_edge.source_latency_samples, 100);

    let aux_node = match plan.node_by_id(2) {
        Some(slot) => *slot,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(aux_node.output_latency_samples, 150);

    let sub_from_aux = match plan.edge_by_id(3) {
        Some(edge) => *edge,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert_eq!(sub_from_aux.compensation_samples, 250);
    Ok(())
}

#[test]
fn intercepts_feedback_cycle_and_self_loop() {
    let compiler = BusMatrixCompiler::with_default_config();
    let nodes = vec![
        NodeSpec::new(1, BusNodeKind::SubGroup, 2, 0),
        NodeSpec::new(2, BusNodeKind::SubGroup, 2, 0),
        NodeSpec::new(3, BusNodeKind::SubGroup, 2, 0),
    ];

    let self_loop = vec![EdgeSpec::new(10, 1, 1, 0.0, 0.0, TapPoint::PostFader)];
    assert!(matches!(
        compiler.compile(&nodes, &self_loop),
        Err(CompileError::SelfLoop {
            edge_id: 10,
            node_id: 1
        })
    ));

    let cycle = vec![
        EdgeSpec::new(1, 1, 2, 0.0, 0.0, TapPoint::PostFader),
        EdgeSpec::new(2, 2, 3, 0.0, 0.0, TapPoint::PostFader),
        EdgeSpec::new(3, 3, 1, 0.0, 0.0, TapPoint::PostFader),
    ];
    let err = compiler.compile(&nodes, &cycle);
    assert!(matches!(
        err,
        Err(CompileError::FeedbackCycleDetected { remaining_nodes: 3 })
    ));
    if let Err(msg) = err {
        let text = msg.to_string();
        assert!(text.contains("反馈环路"));
    }
}

#[test]
fn intercepts_master_route_out_and_duplicate_edges() {
    let compiler = BusMatrixCompiler::with_default_config();
    let nodes = vec![
        NodeSpec::new(1, BusNodeKind::Master, 2, 0),
        NodeSpec::new(2, BusNodeKind::Track, 2, 0),
    ];
    let master_out = vec![EdgeSpec::new(1, 1, 2, 0.0, 0.0, TapPoint::PostFader)];
    assert!(matches!(
        compiler.compile(&nodes, &master_out),
        Err(CompileError::MasterCannotRouteOut {
            edge_id: 1,
            node_id: 1
        })
    ));

    let nodes_dup = vec![
        NodeSpec::new(1, BusNodeKind::Track, 2, 0),
        NodeSpec::new(2, BusNodeKind::SubGroup, 2, 0),
    ];
    let dup_edges = vec![
        EdgeSpec::new(1, 1, 2, 0.0, 0.0, TapPoint::PostFader),
        EdgeSpec::new(2, 1, 2, -6.0, 0.0, TapPoint::PostFader),
    ];
    assert!(matches!(
        compiler.compile(&nodes_dup, &dup_edges),
        Err(CompileError::DuplicateRoute {
            source: 1,
            target: 2,
            ..
        })
    ));
}

#[test]
fn intercepts_non_finite_and_out_of_range_params() {
    let compiler = BusMatrixCompiler::with_default_config();
    let nodes = vec![
        NodeSpec::new(1, BusNodeKind::Track, 2, 0),
        NodeSpec::new(2, BusNodeKind::SubGroup, 2, 0),
    ];

    let nan_gain = vec![EdgeSpec::new(1, 1, 2, f64::NAN, 0.0, TapPoint::PostFader)];
    assert!(matches!(
        compiler.compile(&nodes, &nan_gain),
        Err(CompileError::NonFiniteGain { edge_id: 1 })
    ));

    let inf_gain = vec![EdgeSpec::new(
        2,
        1,
        2,
        f64::INFINITY,
        0.0,
        TapPoint::PostFader,
    )];
    assert!(matches!(
        compiler.compile(&nodes, &inf_gain),
        Err(CompileError::NonFiniteGain { edge_id: 2 })
    ));

    let high_gain = vec![EdgeSpec::new(3, 1, 2, 30.0, 0.0, TapPoint::PostFader)];
    assert!(matches!(
        compiler.compile(&nodes, &high_gain),
        Err(CompileError::GainOutOfRange { edge_id: 3, .. })
    ));

    let nan_pan = vec![EdgeSpec::new(4, 1, 2, 0.0, f64::NAN, TapPoint::PostFader)];
    assert!(matches!(
        compiler.compile(&nodes, &nan_pan),
        Err(CompileError::NonFinitePan { edge_id: 4 })
    ));

    let bad_pan = vec![EdgeSpec::new(5, 1, 2, 0.0, 1.5, TapPoint::PostFader)];
    assert!(matches!(
        compiler.compile(&nodes, &bad_pan),
        Err(CompileError::PanOutOfRange { edge_id: 5, .. })
    ));

    let bad_ch = vec![NodeSpec::new(1, BusNodeKind::Track, 0, 0)];
    assert!(matches!(
        compiler.compile(&bad_ch, &[]),
        Err(CompileError::InvalidChannelCount {
            node_id: 1,
            channels: 0
        })
    ));
}

#[test]
fn intercepts_limits_and_pdc_overflow() {
    let compiler = BusMatrixCompiler::new(CompilerConfig {
        max_pdc_samples: 100,
        allow_master_out: false,
    });
    let nodes = vec![
        NodeSpec::new(1, BusNodeKind::Track, 2, 0),
        NodeSpec::new(2, BusNodeKind::Track, 2, 250),
        NodeSpec::new(3, BusNodeKind::Master, 2, 0),
    ];
    let edges = vec![
        EdgeSpec::new(1, 1, 3, 0.0, 0.0, TapPoint::PostFx),
        EdgeSpec::new(2, 2, 3, 0.0, 0.0, TapPoint::PostFx),
    ];
    assert!(matches!(
        compiler.compile(&nodes, &edges),
        Err(CompileError::PdcLimitExceeded {
            edge_id: 1,
            required: 250,
            limit: 100
        })
    ));

    let mut too_many_nodes = Vec::new();
    for idx in 0..=MAX_BUS_NODES {
        too_many_nodes.push(NodeSpec::new(idx as u64 + 1, BusNodeKind::Track, 2, 0));
    }
    assert!(matches!(
        compiler.compile(&too_many_nodes, &[]),
        Err(CompileError::NodeLimitExceeded { .. })
    ));

    let mut too_many_edges = Vec::new();
    for idx in 0..=MAX_ROUTING_EDGES {
        too_many_edges.push(EdgeSpec::new(
            idx as u64 + 1,
            1,
            2,
            0.0,
            0.0,
            TapPoint::PostFader,
        ));
    }
    assert!(matches!(
        compiler.compile(&nodes, &too_many_edges),
        Err(CompileError::EdgeLimitExceeded { .. })
    ));
}

#[test]
fn phase_invert_pan_and_solo_safe_behavior() -> Result<(), CompileError> {
    let mut track_solo = NodeSpec::new(1, BusNodeKind::Track, 2, 0);
    track_solo.solo = true;
    let track_other = NodeSpec::new(2, BusNodeKind::Track, 2, 0);
    let mut aux_safe = NodeSpec::new(3, BusNodeKind::AuxFx, 2, 0);
    aux_safe.solo_safe = true;
    let nodes = vec![track_solo, track_other, aux_safe];

    let mut edge = EdgeSpec::new(1, 1, 3, 0.0, -1.0, TapPoint::PostFader);
    edge.phase_invert = true;
    let mut disabled = EdgeSpec::new(2, 2, 3, 0.0, 0.0, TapPoint::PostFader);
    disabled.enabled = false;
    let edges = vec![edge, disabled];

    let plan = BusMatrixCompiler::with_default_config().compile(&nodes, &edges)?;
    assert_eq!(plan.edges().len(), 1);
    let op = &plan.edges()[0];
    assert!((op.left_gain + 1.0).abs() < 1e-12);
    assert!(op.right_gain.abs() < 1e-12);

    let s1 = match plan.node_by_id(1) {
        Some(slot) => *slot,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    let s2 = match plan.node_by_id(2) {
        Some(slot) => *slot,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    let s3 = match plan.node_by_id(3) {
        Some(slot) => *slot,
        None => return Err(CompileError::InternalSlotOverflow),
    };
    assert!(s1.solo_active);
    assert!(!s2.solo_active);
    assert!(s3.solo_active);
    Ok(())
}

#[test]
fn labels_are_simplified_chinese() {
    for kind in BusNodeKind::ALL {
        assert!(!kind.label_zh().is_empty());
    }
    for tap in TapPoint::ALL {
        assert!(!tap.label_zh().is_empty());
    }
    let msg = CompileError::LatencyOverflow { node_id: 7 }.to_string();
    assert!(msg.contains("整数溢出"));
}
