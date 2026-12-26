use std::collections::BTreeMap;
use std::f64::consts::TAU;

use unbound_daw_core::id::{PatchEdgeId, PatchNodeId};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeRegistry, NonEmptyString, ParamKey, ParamValue, PatchEdge,
    PatchError, PatchGraph, PatchNode, PortName, PortRef,
};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DeterministicRng, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_POLY,
    PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed, SILENCE_DBFS, analyze_interleaved_stereo,
    analyze_stereo_slices,
};

fn node(id: u64, kind: &str, params: BTreeMap<ParamKey, ParamValue>) -> PatchNode {
    PatchNode {
        id: PatchNodeId::new(id),
        kind: NodeKindId::new(kind).unwrap(),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    }
}

fn edge(id: u64, from_node: u64, from_port: &str, to_node: u64, to_port: &str) -> PatchEdge {
    PatchEdge {
        id: PatchEdgeId::new(id),
        from: PortRef {
            node_id: PatchNodeId::new(from_node),
            port: PortName::new(from_port).unwrap(),
        },
        to: PortRef {
            node_id: PatchNodeId::new(to_node),
            port: PortName::new(to_port).unwrap(),
        },
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn registry_freezes_six_node_kinds_and_rejects_unknown_or_out_of_range() {
    assert_eq!(BLOCK_FRAMES, 128);
    let registry = DspNodeRegistry::new();
    assert_eq!(DspNodeRegistry::node_kinds().len(), 6);
    for &kind in DspNodeRegistry::node_kinds() {
        let id = NodeKindId::new(kind).unwrap();
        assert!(registry.contains(&id));
        assert!(registry.lookup(&id).is_some());
    }

    let unknown = NodeKindId::new("fx.reverb_future").unwrap();
    assert!(!registry.contains(&unknown));

    let mut synth_params = BTreeMap::new();
    synth_params.insert(
        ParamKey::new("waveform").unwrap(),
        ParamValue::Enum(NonEmptyString::new("saw").unwrap()),
    );
    synth_params.insert(
        ParamKey::new("attack_ms").unwrap(),
        ParamValue::Float(FiniteF64::new(5.0).unwrap()),
    );

    let mut svf_params = BTreeMap::new();
    svf_params.insert(
        ParamKey::new("cutoff_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(1200.0).unwrap()),
    );
    svf_params.insert(
        ParamKey::new("q").unwrap(),
        ParamValue::Float(FiniteF64::new(1.5).unwrap()),
    );

    let mut graph = PatchGraph::new(node(3, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph.nodes.insert(
        PatchNodeId::new(1),
        node(1, NODE_KIND_SYNTH_POLY, synth_params),
    );
    graph.nodes.insert(
        PatchNodeId::new(2),
        node(2, NODE_KIND_FX_SVF_FILTER, svf_params),
    );
    graph.edges.insert(
        PatchEdgeId::new(10),
        edge(10, 1, PORT_AUDIO_OUT, 2, PORT_AUDIO_IN),
    );
    graph.edges.insert(
        PatchEdgeId::new(11),
        edge(11, 2, PORT_AUDIO_OUT, 3, PORT_AUDIO_IN),
    );
    assert!(graph.validate(&registry).is_ok());

    let mut bad_q = BTreeMap::new();
    bad_q.insert(
        ParamKey::new("q").unwrap(),
        ParamValue::Float(FiniteF64::new(25.0).unwrap()),
    );
    let mut bad_graph = PatchGraph::new(node(2, NODE_KIND_OUTPUT, BTreeMap::new()));
    bad_graph
        .nodes
        .insert(PatchNodeId::new(1), node(1, NODE_KIND_FX_SVF_FILTER, bad_q));
    assert!(matches!(
        bad_graph.validate(&registry),
        Err(PatchError::ParamOutOfRange { .. })
    ));

    let mut unknown_graph = PatchGraph::new(node(2, NODE_KIND_OUTPUT, BTreeMap::new()));
    unknown_graph.nodes.insert(
        PatchNodeId::new(1),
        node(1, "synth.unknown", BTreeMap::new()),
    );
    assert!(matches!(
        unknown_graph.validate(&registry),
        Err(PatchError::UnknownNodeKind { .. })
    ));

    let mut cycle_graph = PatchGraph::new(node(3, NODE_KIND_OUTPUT, BTreeMap::new()));
    cycle_graph.nodes.insert(
        PatchNodeId::new(1),
        node(1, NODE_KIND_FX_SVF_FILTER, BTreeMap::new()),
    );
    cycle_graph.nodes.insert(
        PatchNodeId::new(2),
        node(2, NODE_KIND_FX_SOFT_LIMITER, BTreeMap::new()),
    );
    cycle_graph.edges.insert(
        PatchEdgeId::new(1),
        edge(1, 1, PORT_AUDIO_OUT, 2, PORT_AUDIO_IN),
    );
    cycle_graph.edges.insert(
        PatchEdgeId::new(2),
        edge(2, 2, PORT_AUDIO_OUT, 1, PORT_AUDIO_IN),
    );
    assert!(matches!(
        cycle_graph.validate(&registry),
        Err(PatchError::CycleDetected)
    ));

    for kind in [NODE_KIND_SYNTH_BASS, NODE_KIND_DRUM_KIT] {
        let mut g = PatchGraph::new(node(2, NODE_KIND_OUTPUT, BTreeMap::new()));
        g.nodes
            .insert(PatchNodeId::new(1), node(1, kind, BTreeMap::new()));
        g.edges.insert(
            PatchEdgeId::new(1),
            edge(1, 1, PORT_AUDIO_OUT, 2, PORT_AUDIO_IN),
        );
        assert!(g.validate(&registry).is_ok());
    }
}

#[test]
fn deterministic_rng_reproduces_identical_sequences() {
    let seed = RenderSeed::new(0xDEAD_BEEF_CAFE_BABE);
    assert_eq!(seed.get(), 0xDEAD_BEEF_CAFE_BABE);
    let mut a = DeterministicRng::from_seed(seed);
    let mut b = DeterministicRng::from_seed(seed);
    for _ in 0..64 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
    let mut c = DeterministicRng::derive(seed, 1);
    let mut d = DeterministicRng::derive(seed, 2);
    assert_ne!(c.next_u64(), d.next_u64());
    for _ in 0..64 {
        let v = c.next_f64_bipolar();
        assert!((-1.0..=1.0).contains(&v));
    }
}

#[test]
fn telemetry_measures_silence_sine_bands_dc_clip_and_nan() {
    let sr = SampleRate::new(48_000).unwrap();

    let silence = vec![0.0_f32; 4800 * 2];
    let silent_report = analyze_interleaved_stereo(&silence, sr);
    assert_eq!(silent_report.frame_count, 4800);
    assert_eq!(silent_report.peak_abs, 0.0);
    assert_eq!(silent_report.peak_dbfs, SILENCE_DBFS);
    assert_eq!(silent_report.rms_dbfs, SILENCE_DBFS);
    assert_eq!(silent_report.approx_lufs, SILENCE_DBFS);
    assert_eq!(silent_report.clip_sample_count, 0);
    assert_eq!(silent_report.nan_inf_count, 0);

    let frames = 48_000;
    let mut low_l = Vec::with_capacity(frames);
    let mut mid_l = Vec::with_capacity(frames);
    let mut high_l = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / 48_000.0;
        low_l.push((0.5 * (TAU * 80.0 * t).sin()) as f32);
        mid_l.push((0.5 * (TAU * 1000.0 * t).sin()) as f32);
        high_l.push((0.5 * (TAU * 8000.0 * t).sin()) as f32);
    }

    let low_rep = analyze_stereo_slices(&low_l, &low_l, sr);
    assert!((low_rep.peak_abs - 0.5).abs() < 1e-3);
    assert!((low_rep.rms_abs - (0.5 / std::f64::consts::SQRT_2)).abs() < 1e-3);
    assert!(low_rep.band_energies.low_dbfs > low_rep.band_energies.mid_dbfs + 15.0);
    assert!(low_rep.band_energies.low_dbfs > low_rep.band_energies.high_dbfs + 30.0);
    assert!(low_rep.approx_lufs.is_finite());

    let mid_rep = analyze_stereo_slices(&mid_l, &mid_l, sr);
    assert!(mid_rep.band_energies.mid_dbfs > mid_rep.band_energies.low_dbfs + 15.0);
    assert!(mid_rep.band_energies.mid_dbfs > mid_rep.band_energies.high_dbfs + 15.0);

    let high_rep = analyze_stereo_slices(&high_l, &high_l, sr);
    assert!(high_rep.band_energies.high_dbfs > high_rep.band_energies.mid_dbfs + 10.0);
    assert!(high_rep.band_energies.high_dbfs > high_rep.band_energies.low_dbfs + 30.0);

    let dc_l = vec![0.25_f32; 256];
    let dc_r = vec![-0.125_f32; 256];
    let dc_rep = analyze_stereo_slices(&dc_l, &dc_r, sr);
    assert!((dc_rep.dc_offset_l - 0.25).abs() < 1e-6);
    assert!((dc_rep.dc_offset_r + 0.125).abs() < 1e-6);

    let anom_l = vec![0.0_f32, 1.25, -1.1, f32::NAN, 0.5];
    let anom_r = vec![0.0_f32, 0.5, f32::INFINITY, -0.5, 0.5];
    let anom_rep = analyze_stereo_slices(&anom_l, &anom_r, sr);
    assert_eq!(anom_rep.clip_sample_count, 2);
    assert_eq!(anom_rep.nan_inf_count, 2);
    assert!(anom_rep.max_step_delta >= 2.3);
}
