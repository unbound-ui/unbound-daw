use std::collections::BTreeMap;

use unbound_daw_core::{
    FiniteF64, IdAllocator, NodeKindId, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue,
    PatchEdge, PatchError, PatchGraph, PatchNode, PatchNodeId, PortDirection, PortKind, PortName,
    PortRef, PortSpec, StaticNodeRegistry,
};

fn build_dsp_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();

    let mut osc_params = BTreeMap::new();
    osc_params.insert(
        ParamKey::new("waveform").expect("key"),
        ParamSpec::Enum {
            variants: vec![
                NonEmptyString::new("sine").expect("v"),
                NonEmptyString::new("saw").expect("v"),
            ],
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("osc").expect("kind"),
        ports: vec![
            PortSpec {
                name: PortName::new("pitch").expect("port"),
                kind: PortKind::Control,
                direction: PortDirection::Input,
            },
            PortSpec {
                name: PortName::new("out").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            },
        ],
        params: osc_params,
    });

    let mut filter_params = BTreeMap::new();
    filter_params.insert(
        ParamKey::new("cutoff_hz").expect("key"),
        ParamSpec::Float {
            min: FiniteF64::new(20.0).expect("min"),
            max: FiniteF64::new(20_000.0).expect("max"),
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("filter").expect("kind"),
        ports: vec![
            PortSpec {
                name: PortName::new("in").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Input,
            },
            PortSpec {
                name: PortName::new("out").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            },
        ],
        params: filter_params,
    });

    registry.register(NodeSpec {
        kind: NodeKindId::new("out").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("in").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Input,
        }],
        params: BTreeMap::new(),
    });

    registry
}

fn valid_chain(alloc: &mut IdAllocator) -> (PatchGraph, PatchNodeId, PatchNodeId, PatchNodeId) {
    let osc_id = alloc.allocate_patch_node().expect("osc");
    let filter_id = alloc.allocate_patch_node().expect("filter");
    let out_id = alloc.allocate_patch_node().expect("out");
    let e1 = alloc.allocate_patch_edge().expect("e1");
    let e2 = alloc.allocate_patch_edge().expect("e2");

    let mut osc_params = BTreeMap::new();
    osc_params.insert(
        ParamKey::new("waveform").expect("key"),
        ParamValue::Enum(NonEmptyString::new("saw").expect("v")),
    );
    let mut filter_params = BTreeMap::new();
    filter_params.insert(
        ParamKey::new("cutoff_hz").expect("key"),
        ParamValue::Float(FiniteF64::new(1200.0).expect("v")),
    );

    let mut graph = PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new("out").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        osc_id,
        PatchNode {
            id: osc_id,
            kind: NodeKindId::new("osc").expect("kind"),
            bypass: false,
            params: osc_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        filter_id,
        PatchNode {
            id: filter_id,
            kind: NodeKindId::new("filter").expect("kind"),
            bypass: false,
            params: filter_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        e1,
        PatchEdge {
            id: e1,
            from: PortRef {
                node_id: osc_id,
                port: PortName::new("out").expect("port"),
            },
            to: PortRef {
                node_id: filter_id,
                port: PortName::new("in").expect("port"),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        e2,
        PatchEdge {
            id: e2,
            from: PortRef {
                node_id: filter_id,
                port: PortName::new("out").expect("port"),
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new("in").expect("port"),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    (graph, osc_id, filter_id, out_id)
}

#[test]
fn patch_graph_validates_dag_and_rejects_cycles_mismatches_and_bad_params() {
    let registry = build_dsp_registry();
    let mut alloc = IdAllocator::new();
    let (graph, osc_id, filter_id, _out_id) = valid_chain(&mut alloc);
    assert!(graph.validate(&registry).is_ok());

    let mut missing_out = graph.clone();
    missing_out.output_node = PatchNodeId::new(999);
    assert_eq!(
        missing_out.validate(&registry),
        Err(PatchError::MissingOutputNode(PatchNodeId::new(999)))
    );

    let mut missing_param = graph.clone();
    if let Some(filter) = missing_param.nodes.get_mut(&filter_id) {
        filter.params.clear();
    }
    assert_eq!(
        missing_param.validate(&registry),
        Err(PatchError::MissingRequiredParam {
            node_id: filter_id,
            param: ParamKey::new("cutoff_hz").expect("key"),
        })
    );

    let mut out_of_range = graph.clone();
    if let Some(filter) = out_of_range.nodes.get_mut(&filter_id) {
        filter.params.insert(
            ParamKey::new("cutoff_hz").expect("key"),
            ParamValue::Float(FiniteF64::new(25_000.0).expect("v")),
        );
    }
    assert_eq!(
        out_of_range.validate(&registry),
        Err(PatchError::ParamOutOfRange {
            node_id: filter_id,
            param: ParamKey::new("cutoff_hz").expect("key"),
        })
    );

    let mut port_mismatch = graph.clone();
    let bad_edge = alloc.allocate_patch_edge().expect("edge");
    port_mismatch.edges.insert(
        bad_edge,
        PatchEdge {
            id: bad_edge,
            from: PortRef {
                node_id: filter_id,
                port: PortName::new("out").expect("port"),
            },
            to: PortRef {
                node_id: osc_id,
                port: PortName::new("pitch").expect("port"),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    assert_eq!(
        port_mismatch.validate(&registry),
        Err(PatchError::PortKindMismatch {
            edge_id: bad_edge,
            from: PortKind::Audio,
            to: PortKind::Control,
        })
    );

    let mut cyclic = graph.clone();
    let cycle_edge = alloc.allocate_patch_edge().expect("edge");
    cyclic.edges.insert(
        cycle_edge,
        PatchEdge {
            id: cycle_edge,
            from: PortRef {
                node_id: filter_id,
                port: PortName::new("out").expect("port"),
            },
            to: PortRef {
                node_id: filter_id,
                port: PortName::new("in").expect("port"),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    assert_eq!(cyclic.validate(&registry), Err(PatchError::CycleDetected));

    let mut dangling = graph.clone();
    let dangling_edge = alloc.allocate_patch_edge().expect("edge");
    dangling.edges.insert(
        dangling_edge,
        PatchEdge {
            id: dangling_edge,
            from: PortRef {
                node_id: PatchNodeId::new(777),
                port: PortName::new("out").expect("port"),
            },
            to: PortRef {
                node_id: filter_id,
                port: PortName::new("in").expect("port"),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    assert_eq!(
        dangling.validate(&registry),
        Err(PatchError::DanglingNode {
            edge_id: dangling_edge,
            node_id: PatchNodeId::new(777),
        })
    );
}
