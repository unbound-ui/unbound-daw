use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::diff::{GhostChangeKind, build_diff_overlay_snapshot};
use unbound_daw_core::id::{BusId, PatchNodeId, PreviewSessionId, SendId, TrackId, TransactionId};
use unbound_daw_core::model::{BusKind, BusSend, BusTarget, GainDb, Pan, Project, SendTap};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{minimal_output_patch, test_registry};

#[test]
fn diff_overlay_snapshot_covers_multitrack_automix_changes() {
    let registry = test_registry();
    let project = Project::new(
        NonEmptyString::new("AutoMix Diff Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let bus_id = BusId::new(100);
    let bus_out = PatchNodeId::new(101);
    let track1 = TrackId::new(10);
    let eq_node = PatchNodeId::new(11);
    let track1_out = PatchNodeId::new(12);
    let send_id = SendId::new(13);
    let master_lim = PatchNodeId::new(200);
    let master_out = PatchNodeId::new(201);

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_gain_db").unwrap(),
        ParamValue::Float(FiniteF64::new(0.0).unwrap()),
    );
    let mut track1_nodes = BTreeMap::new();
    track1_nodes.insert(
        eq_node,
        PatchNode {
            id: eq_node,
            kind: NodeKindId::new("fx.parametric_eq").unwrap(),
            params: eq_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    track1_nodes.insert(
        track1_out,
        PatchNode {
            id: track1_out,
            kind: NodeKindId::new("io.audio_out").unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut track1_edges = BTreeMap::new();
    track1_edges.insert(
        unbound_daw_core::id::PatchEdgeId::new(14),
        PatchEdge {
            id: unbound_daw_core::id::PatchEdgeId::new(14),
            from: PortRef {
                node_id: eq_node,
                port: PortName::new("out").unwrap(),
            },
            to: PortRef {
                node_id: track1_out,
                port: PortName::new("in").unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    let track1_patch = PatchGraph {
        nodes: track1_nodes,
        edges: track1_edges,
        output_node: track1_out,
        extra_fields: BTreeMap::new(),
    };

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-1.0).unwrap()),
    );
    let mut master_nodes = BTreeMap::new();
    master_nodes.insert(
        master_lim,
        PatchNode {
            id: master_lim,
            kind: NodeKindId::new("fx.soft_limiter").unwrap(),
            params: lim_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    master_nodes.insert(
        master_out,
        PatchNode {
            id: master_out,
            kind: NodeKindId::new("io.audio_out").unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut master_edges = BTreeMap::new();
    master_edges.insert(
        unbound_daw_core::id::PatchEdgeId::new(202),
        PatchEdge {
            id: unbound_daw_core::id::PatchEdgeId::new(202),
            from: PortRef {
                node_id: master_lim,
                port: PortName::new("out").unwrap(),
            },
            to: PortRef {
                node_id: master_out,
                port: PortName::new("in").unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    let master_fx = PatchGraph {
        nodes: master_nodes,
        edges: master_edges,
        output_node: master_out,
        extra_fields: BTreeMap::new(),
    };

    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: NonEmptyString::new("setup mix").unwrap(),
            commands: vec![
                Command::AddBus {
                    bus_id,
                    name: NonEmptyString::new("Reverb Return").unwrap(),
                    kind: BusKind::Return,
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    output_target: BusTarget::Master,
                    fx_chain: minimal_output_patch(bus_out),
                },
                Command::AddTrack {
                    track_id: track1,
                    name: NonEmptyString::new("Lead").unwrap(),
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    patch: track1_patch,
                },
                Command::UpsertTrackSend {
                    track_id: track1,
                    send: BusSend {
                        id: send_id,
                        target_bus: bus_id,
                        gain_db: GainDb::new(-6.0).unwrap(),
                        tap: SendTap::PostFader,
                        enabled: true,
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::ReplaceMasterFx {
                    master_fx: Some(master_fx),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let before = bus.snapshot();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(2),
            actor: Actor::Agent,
            label: NonEmptyString::new("automix candidate").unwrap(),
            commands: vec![
                Command::SetTrackParams {
                    track_id: track1,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(-2.5).unwrap()),
                    pan: None,
                },
                Command::SetPatchNodeParam {
                    track_id: track1,
                    node_id: eq_node,
                    key: ParamKey::new("low_gain_db").unwrap(),
                    value: ParamValue::Float(FiniteF64::new(-3.0).unwrap()),
                },
                Command::UpsertTrackSend {
                    track_id: track1,
                    send: BusSend {
                        id: send_id,
                        target_bus: bus_id,
                        gain_db: GainDb::new(-9.0).unwrap(),
                        tap: SendTap::PostFader,
                        enabled: true,
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::SetMasterFxParam {
                    node_id: master_lim,
                    key: ParamKey::new("threshold_db").unwrap(),
                    value: ParamValue::Float(FiniteF64::new(-2.0).unwrap()),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let after = bus.snapshot();
    let overlay = build_diff_overlay_snapshot(
        &before,
        &after,
        Some(PreviewSessionId::new(300)),
        Some(PreviewSlot::CandidateB),
    );
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "track" && p.path == "gain_db" && p.change == GhostChangeKind::Modified
    }));
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "track_patch"
            && p.node_id == Some(eq_node)
            && p.path == "low_gain_db"
            && p.change == GhostChangeKind::Modified
    }));
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "send" && p.path == "gain_db" && p.change == GhostChangeKind::Modified
    }));
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "master_fx"
            && p.node_id == Some(master_lim)
            && p.path == "threshold_db"
            && p.change == GhostChangeKind::Modified
    }));
}
