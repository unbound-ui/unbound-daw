use std::collections::BTreeSet;

use crate::id::{BusId, TrackId};

use super::{
    ParallelBusPresetKind, ParallelBusWizard, SidechainFilterMode, SidechainFilterSpec,
    SidechainNodeId, SidechainRoutingError, SidechainRoutingGraph, SidechainTapPoint,
};

#[test]
fn direct_self_loop_is_rejected_with_chinese_error() {
    let mut graph = SidechainRoutingGraph::new();
    let track = SidechainNodeId::Track(TrackId::new(1));
    let err = graph
        .add_route(
            track,
            track,
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect_err("self loop must fail");
    assert!(matches!(err, SidechainRoutingError::SelfLoop { node } if node == track));
    let msg = err.to_string();
    assert!(msg.contains("自环"));
    assert!(msg.contains("轨道 1"));
}

#[test]
fn multi_hop_cycle_a_b_c_a_is_rejected_with_chinese_path() {
    let mut graph = SidechainRoutingGraph::new();
    let a = SidechainNodeId::Track(TrackId::new(1));
    let b = SidechainNodeId::Track(TrackId::new(2));
    let c = SidechainNodeId::Track(TrackId::new(3));

    graph
        .add_route(
            a,
            b,
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect("a -> b");
    graph
        .add_route(
            b,
            c,
            0,
            SidechainTapPoint::PostFx,
            -2.0,
            SidechainFilterSpec {
                mode: SidechainFilterMode::BandPass,
                cutoff_hz: 1_200.0,
                q: 1.5,
            },
        )
        .expect("b -> c");

    let err = graph
        .add_route(
            c,
            a,
            0,
            SidechainTapPoint::PreFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect_err("c -> a must be blocked");

    match err {
        SidechainRoutingError::CycleDetected { path, summary } => {
            assert!(path.len() >= 4);
            assert!(summary.contains("轨道 1"));
            assert!(summary.contains("轨道 2"));
            assert!(summary.contains("轨道 3"));
            assert!(summary.contains("→"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn parallel_bus_wizard_enables_solo_safe_and_preserves_audibility_on_source_solo() {
    let mut graph = SidechainRoutingGraph::new();
    let kick = TrackId::new(1);
    let snare = TrackId::new(2);
    let vocal = TrackId::new(3);

    let drum_bus = ParallelBusWizard::apply_preset(
        &mut graph,
        ParallelBusPresetKind::DrumParallelCompression,
        vec![kick, snare],
        None,
    )
    .expect("create drum parallel bus");

    assert!(drum_bus.solo_safe);
    assert_eq!(drum_bus.name, "鼓组并行压缩总线");

    let mut soloed_tracks = BTreeSet::new();
    soloed_tracks.insert(kick);
    let muted_tracks = BTreeSet::new();
    let soloed_buses: BTreeSet<BusId> = BTreeSet::new();
    let muted_buses: BTreeSet<BusId> = BTreeSet::new();

    let snap = graph.evaluate_parallel_audibility(
        &soloed_tracks,
        &muted_tracks,
        &soloed_buses,
        &muted_buses,
    );
    assert!(snap.any_solo_active);
    assert_eq!(snap.bus_audible.get(&drum_bus.bus_id), Some(&true));
    assert_eq!(
        snap.active_source_tracks.get(&drum_bus.bus_id),
        Some(&vec![kick])
    );

    graph
        .set_parallel_bus_solo_safe(drum_bus.bus_id, false)
        .expect("disable solo safe");
    let snap_unsafe = graph.evaluate_parallel_audibility(
        &soloed_tracks,
        &muted_tracks,
        &soloed_buses,
        &muted_buses,
    );
    assert_eq!(snap_unsafe.bus_audible.get(&drum_bus.bus_id), Some(&false));

    let vocal_bus = ParallelBusWizard::apply_preset(
        &mut graph,
        ParallelBusPresetKind::VocalParallelExcitement,
        vec![vocal],
        None,
    )
    .expect("create vocal parallel bus");
    let snap_vocal = graph.evaluate_parallel_audibility(
        &soloed_tracks,
        &muted_tracks,
        &soloed_buses,
        &muted_buses,
    );
    assert_eq!(snap_vocal.bus_audible.get(&vocal_bus.bus_id), Some(&false));
}

#[test]
fn key_listen_is_mutually_exclusive_across_routes() {
    let mut graph = SidechainRoutingGraph::new();
    let r1 = graph
        .add_route(
            SidechainNodeId::Track(TrackId::new(1)),
            SidechainNodeId::Track(TrackId::new(2)),
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect("r1");
    let r2 = graph
        .add_route(
            SidechainNodeId::Track(TrackId::new(3)),
            SidechainNodeId::Track(TrackId::new(4)),
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect("r2");

    graph.set_route_key_listen(r1, true).expect("listen r1");
    assert!(graph.route(r1).expect("r1").key_listen);
    assert!(!graph.route(r2).expect("r2").key_listen);

    graph.set_route_key_listen(r2, true).expect("listen r2");
    assert!(!graph.route(r1).expect("r1").key_listen);
    assert!(graph.route(r2).expect("r2").key_listen);
}
