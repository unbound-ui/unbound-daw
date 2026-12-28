use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::id::{BusId, ClipId, NoteId, PatchEdgeId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus,
    Pan, Project, SendTap, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    CompiledRenderPlan, DspNodeRegistry, NODE_KIND_FX_REVERB, NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_LEAD, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed,
    analyze_stereo_slices,
};

fn mk_node(id: u64, kind: &str, params: BTreeMap<ParamKey, ParamValue>) -> PatchNode {
    PatchNode {
        id: PatchNodeId::new(id),
        kind: NodeKindId::new(kind).unwrap(),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    }
}

fn mk_edge(id: u64, from: u64, to: u64) -> PatchEdge {
    PatchEdge {
        id: PatchEdgeId::new(id),
        from: PortRef {
            node_id: PatchNodeId::new(from),
            port: PortName::new(PORT_AUDIO_OUT).unwrap(),
        },
        to: PortRef {
            node_id: PatchNodeId::new(to),
            port: PortName::new(PORT_AUDIO_IN).unwrap(),
        },
        extra_fields: BTreeMap::new(),
    }
}

fn synth_track(id: u64, pitch: u8, gain_db: f64, target: BusTarget) -> Track {
    let base = id * 10;
    let mut graph = PatchGraph::new(mk_node(base + 2, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph.nodes.insert(
        PatchNodeId::new(base + 1),
        mk_node(base + 1, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
    );
    graph
        .edges
        .insert(PatchEdgeId::new(1), mk_edge(1, base + 1, base + 2));

    let mut notes = BTreeMap::new();
    notes.insert(
        NoteId::new(id),
        MidiNote {
            id: NoteId::new(id),
            start_offset: Tick::ZERO,
            duration: TickDuration::new(960 * 2).unwrap(),
            pitch: MidiPitch::new(pitch).unwrap(),
            velocity: MidiVelocity::new(110).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    let clip = MidiClip {
        id: ClipId::new(id),
        name: NonEmptyString::new("Clip").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(960 * 4).unwrap(),
        notes,
        extra_fields: BTreeMap::new(),
    };

    let mut clips = BTreeMap::new();
    clips.insert(clip.id, clip);

    Track {
        id: TrackId::new(id),
        name: NonEmptyString::new(format!("Track {id}")).unwrap(),
        color_index: 0,
        mute: false,
        solo: false,
        gain_db: GainDb::new(gain_db).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        output_target: target,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        clips,
        audio_clips: BTreeMap::new(),
        patch: graph,
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    }
}

fn reverb_bus(id: u64, kind: BusKind, target: BusTarget) -> MixerBus {
    let base = 1000 + id * 10;
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("mix").unwrap(),
        ParamValue::Float(FiniteF64::new(1.0).unwrap()),
    );
    let mut fx = PatchGraph::new(mk_node(base + 2, NODE_KIND_OUTPUT, BTreeMap::new()));
    fx.nodes.insert(
        PatchNodeId::new(base + 1),
        mk_node(base + 1, NODE_KIND_FX_REVERB, params),
    );
    fx.edges
        .insert(PatchEdgeId::new(1), mk_edge(1, base + 1, base + 2));
    MixerBus {
        id: BusId::new(id),
        name: NonEmptyString::new(format!("Bus {id}")).unwrap(),
        kind,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        mute: false,
        solo: false,
        output_target: target,
        fx_chain: fx,
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn prefader_and_postfader_send_behavior() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(100);
    let end = SampleFrame::new(48_000);

    let mut pre_proj = Project::new(
        NonEmptyString::new("PreFader").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    pre_proj.buses.insert(
        BusId::new(1),
        reverb_bus(1, BusKind::Return, BusTarget::Master),
    );
    let mut tr_pre = synth_track(1, 64, -96.0, BusTarget::Master);
    tr_pre.sends.insert(
        SendId::new(1),
        BusSend {
            id: SendId::new(1),
            target_bus: BusId::new(1),
            gain_db: GainDb::new(0.0).unwrap(),
            tap: SendTap::PreFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    pre_proj.tracks.insert(TrackId::new(1), tr_pre);
    pre_proj.id_allocator.ensure_above(10_000).unwrap();
    let pre_buf = OfflineRenderer::render_buffer(
        &Arc::new(pre_proj),
        sr,
        seed,
        SampleFrame::ZERO,
        end,
        &registry,
    )
    .unwrap();
    let pre_rep = analyze_stereo_slices(&pre_buf.left, &pre_buf.right, sr);
    assert!(
        pre_rep.peak_abs > 0.01,
        "PreFader send must feed return bus even at -96 dB fader: {}",
        pre_rep.peak_abs
    );

    let mut post_proj = Project::new(
        NonEmptyString::new("PostFader").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    post_proj.buses.insert(
        BusId::new(1),
        reverb_bus(1, BusKind::Return, BusTarget::Master),
    );
    let mut tr_post = synth_track(1, 64, -96.0, BusTarget::Master);
    tr_post.sends.insert(
        SendId::new(1),
        BusSend {
            id: SendId::new(1),
            target_bus: BusId::new(1),
            gain_db: GainDb::new(0.0).unwrap(),
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    post_proj.tracks.insert(TrackId::new(1), tr_post);
    post_proj.id_allocator.ensure_above(10_000).unwrap();
    let post_buf = OfflineRenderer::render_buffer(
        &Arc::new(post_proj),
        sr,
        seed,
        SampleFrame::ZERO,
        end,
        &registry,
    )
    .unwrap();
    let post_rep = analyze_stereo_slices(&post_buf.left, &post_buf.right, sr);
    assert!(
        post_rep.peak_abs < 1e-4,
        "PostFader send must be silent at -96 dB fader: {}",
        post_rep.peak_abs
    );
}

#[test]
fn group_bus_topo_routing_and_solo_penetration() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(200);
    let end = SampleFrame::new(24_000);

    let mut proj = Project::new(
        NonEmptyString::new("MultiHop Group").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    proj.buses.insert(
        BusId::new(1),
        reverb_bus(1, BusKind::Group, BusTarget::Bus(BusId::new(2))),
    );
    proj.buses.insert(
        BusId::new(2),
        reverb_bus(2, BusKind::Group, BusTarget::Master),
    );
    proj.buses.insert(
        BusId::new(3),
        reverb_bus(3, BusKind::Return, BusTarget::Master),
    );

    let mut t1 = synth_track(1, 60, -6.0, BusTarget::Bus(BusId::new(1)));
    t1.solo = true;
    t1.sends.insert(
        SendId::new(1),
        BusSend {
            id: SendId::new(1),
            target_bus: BusId::new(3),
            gain_db: GainDb::new(-6.0).unwrap(),
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    let t2 = synth_track(2, 72, -6.0, BusTarget::Master);
    proj.tracks.insert(TrackId::new(1), t1);
    proj.tracks.insert(TrackId::new(2), t2);
    proj.id_allocator.ensure_above(10_000).unwrap();

    let arc = Arc::new(proj);
    let plan = CompiledRenderPlan::compile(&arc, sr, seed, &registry).unwrap();
    assert_eq!(plan.track_audible(TrackId::new(1)), Some(true));
    assert_eq!(plan.track_audible(TrackId::new(2)), Some(false));
    assert_eq!(plan.bus_audible(BusId::new(1)), Some(true));
    assert_eq!(plan.bus_audible(BusId::new(2)), Some(true));
    assert_eq!(plan.bus_audible(BusId::new(3)), Some(true));

    let buf =
        OfflineRenderer::render_buffer(&arc, sr, seed, SampleFrame::ZERO, end, &registry).unwrap();
    let rep = analyze_stereo_slices(&buf.left, &buf.right, sr);
    assert_eq!(rep.nan_inf_count, 0);
    assert!(rep.peak_abs > 0.01);
}

#[test]
fn mixer_bus_cycle_is_rejected_at_compile() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();

    let mut proj = Project::new(
        NonEmptyString::new("Cyclic Bus").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    proj.buses.insert(
        BusId::new(1),
        reverb_bus(1, BusKind::Group, BusTarget::Bus(BusId::new(2))),
    );
    proj.buses.insert(
        BusId::new(2),
        reverb_bus(2, BusKind::Group, BusTarget::Bus(BusId::new(1))),
    );
    let arc = Arc::new(proj);
    assert!(CompiledRenderPlan::compile(&arc, sr, RenderSeed::new(1), &registry).is_err());
}
