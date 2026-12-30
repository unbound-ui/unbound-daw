use std::collections::BTreeMap;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::id::{ClipId, NoteId, PatchEdgeId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, NODE_KIND_DRUM_DESIGNER,
    NODE_KIND_FX_ANALOG_SATURATOR, NODE_KIND_FX_CHORUS_ENSEMBLE, NODE_KIND_FX_LOFI_BITCRUSHER,
    NODE_KIND_FX_MID_SIDE_EQ, NODE_KIND_FX_MULTI_PHASER, NODE_KIND_FX_MULTIBAND_COMP,
    NODE_KIND_FX_PITCH_CORRECT, NODE_KIND_FX_REVERB_SUITE, NODE_KIND_FX_STEREO_FLANGER,
    NODE_KIND_FX_TAPE_DELAY, NODE_KIND_FX_TRANSIENT_SHAPER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_FM4,
    NODE_KIND_SYNTH_GRANULAR, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PHYS_MODEL,
    NODE_KIND_SYNTH_WAVETABLE, NodeProcessor, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT,
    RenderKernel, RenderSeed, analyze_stereo_slices, param_key_hash,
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

fn build_single_track_project(bpm_milli: u32, graph: PatchGraph, pitches: &[u8]) -> Arc<Project> {
    let tb = Timebase::new(
        BpmMilli::new(bpm_milli).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("M7Wave3Test").unwrap(), tb);

    let mut notes = BTreeMap::new();
    for (idx, &pitch) in pitches.iter().enumerate() {
        let nid = NoteId::new((idx as u64) + 1);
        notes.insert(
            nid,
            MidiNote {
                id: nid,
                start_offset: Tick::new((idx as u64) * 240),
                duration: TickDuration::new(960).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(112).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let clip = MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("TestClip").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(960 * 4).unwrap(),
        notes,
        extra_fields: BTreeMap::new(),
    };

    let mut clips = BTreeMap::new();
    clips.insert(clip.id, clip);

    let tid = TrackId::new(1);
    let track = Track {
        id: tid,
        name: NonEmptyString::new("Track1").unwrap(),
        color_index: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        mute: false,
        solo: false,
        record_arm: Default::default(),
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        patch: graph,
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(tid, track);
    project.id_allocator.ensure_above(10_000).unwrap();
    Arc::new(project)
}

fn render_dual_path(project: &Arc<Project>, total_frames: usize) -> (Vec<f32>, Vec<f32>) {
    let sr = SampleRate::new(48_000).unwrap();
    let registry = DspNodeRegistry::new();
    let seed = RenderSeed::new(0x0007_u64.wrapping_add(0x2026_0355));
    let offline_out = OfflineRenderer::render_buffer(
        project,
        sr,
        seed,
        SampleFrame::ZERO,
        SampleFrame::new(total_frames as u64),
        &registry,
    )
    .expect("offline render");

    let mut plan = CompiledRenderPlan::compile(project, sr, seed, &registry).expect("compile plan");
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut block = BlockOutput::zeroed();
    let mut rt_left = Vec::with_capacity(total_frames);
    let mut rt_right = Vec::with_capacity(total_frames);
    let mut rendered = 0_usize;
    while rendered < total_frames {
        kernel.process_block(&mut plan, true, &[], &mut block);
        let take = (total_frames - rendered).min(BLOCK_FRAMES);
        rt_left.extend_from_slice(&block.left[..take]);
        rt_right.extend_from_slice(&block.right[..take]);
        rendered += take;
    }

    assert_eq!(offline_out.left, rt_left);
    assert_eq!(offline_out.right, rt_right);
    (rt_left, rt_right)
}

#[test]
fn m7_wave3_registry_32_nodes_and_boxed_node_processor_size_budget() {
    let registry = DspNodeRegistry::new();
    let registered_count = DspNodeRegistry::node_kinds().len();
    assert!(
        registered_count >= 32,
        "expected at least 32 registered DSP nodes after M7 Wave-3, got {registered_count}"
    );
    assert_eq!(registry.all_descriptors().count(), registered_count);

    let processor_size = std::mem::size_of::<NodeProcessor>();
    assert!(
        processor_size <= 128,
        "NodeProcessor size {} bytes exceeds 128-byte budget",
        processor_size
    );

    let m7_kinds = [
        NODE_KIND_SYNTH_WAVETABLE,
        NODE_KIND_SYNTH_FM4,
        NODE_KIND_SYNTH_GRANULAR,
        NODE_KIND_SYNTH_PHYS_MODEL,
        NODE_KIND_DRUM_DESIGNER,
        NODE_KIND_FX_REVERB_SUITE,
        NODE_KIND_FX_TAPE_DELAY,
        NODE_KIND_FX_CHORUS_ENSEMBLE,
        NODE_KIND_FX_STEREO_FLANGER,
        NODE_KIND_FX_MULTI_PHASER,
        NODE_KIND_FX_PITCH_CORRECT,
        NODE_KIND_FX_MULTIBAND_COMP,
        NODE_KIND_FX_TRANSIENT_SHAPER,
        NODE_KIND_FX_MID_SIDE_EQ,
        NODE_KIND_FX_ANALOG_SATURATOR,
        NODE_KIND_FX_LOFI_BITCRUSHER,
    ];
    for kind in m7_kinds {
        assert!(
            registry.descriptor_by_str(kind).is_some(),
            "missing M7 node kind {kind}"
        );
    }
}

#[test]
fn m7_wave3_all_16_m7_nodes_compile_render_deterministically_and_pass_acoustic_gate() {
    let sr = SampleRate::new(48_000).unwrap();
    let synths = [
        NODE_KIND_SYNTH_WAVETABLE,
        NODE_KIND_SYNTH_FM4,
        NODE_KIND_SYNTH_GRANULAR,
        NODE_KIND_SYNTH_PHYS_MODEL,
        NODE_KIND_DRUM_DESIGNER,
    ];
    for synth_kind in synths {
        let mut graph = PatchGraph::new(mk_node(2, NODE_KIND_OUTPUT, BTreeMap::new()));
        graph
            .nodes
            .insert(PatchNodeId::new(1), mk_node(1, synth_kind, BTreeMap::new()));
        graph.edges.insert(PatchEdgeId::new(1), mk_edge(1, 1, 2));

        let pitches: &[u8] = if synth_kind == NODE_KIND_DRUM_DESIGNER {
            &[36, 38, 42]
        } else {
            &[60, 64, 67]
        };
        let project = build_single_track_project(120_000, graph, pitches);
        let (left, right) = render_dual_path(&project, BLOCK_FRAMES * 64);
        assert!(
            left.iter().all(|s| s.is_finite()),
            "NaN/Inf in {synth_kind}"
        );
        assert!(
            right.iter().all(|s| s.is_finite()),
            "NaN/Inf in {synth_kind}"
        );
        let report = analyze_stereo_slices(&left, &right, sr);
        assert!(
            report.rms_dbfs > -60.0,
            "synth {synth_kind} produced near-silent output: {} dBFS",
            report.rms_dbfs
        );
    }

    let fx_kinds = [
        NODE_KIND_FX_REVERB_SUITE,
        NODE_KIND_FX_TAPE_DELAY,
        NODE_KIND_FX_CHORUS_ENSEMBLE,
        NODE_KIND_FX_STEREO_FLANGER,
        NODE_KIND_FX_MULTI_PHASER,
        NODE_KIND_FX_PITCH_CORRECT,
        NODE_KIND_FX_MULTIBAND_COMP,
        NODE_KIND_FX_TRANSIENT_SHAPER,
        NODE_KIND_FX_MID_SIDE_EQ,
        NODE_KIND_FX_ANALOG_SATURATOR,
        NODE_KIND_FX_LOFI_BITCRUSHER,
    ];
    for fx_kind in fx_kinds {
        let mut graph = PatchGraph::new(mk_node(3, NODE_KIND_OUTPUT, BTreeMap::new()));
        graph.nodes.insert(
            PatchNodeId::new(1),
            mk_node(1, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
        );
        graph
            .nodes
            .insert(PatchNodeId::new(2), mk_node(2, fx_kind, BTreeMap::new()));
        graph.edges.insert(PatchEdgeId::new(1), mk_edge(1, 1, 2));
        graph.edges.insert(PatchEdgeId::new(2), mk_edge(2, 2, 3));

        let project = build_single_track_project(120_000, graph, &[60, 64, 67]);
        let (left, right) = render_dual_path(&project, BLOCK_FRAMES * 64);
        assert!(left.iter().all(|s| s.is_finite()), "NaN/Inf in {fx_kind}");
        assert!(right.iter().all(|s| s.is_finite()), "NaN/Inf in {fx_kind}");
        let report = analyze_stereo_slices(&left, &right, sr);
        assert!(
            report.rms_dbfs > -60.0,
            "fx {fx_kind} produced near-silent output: {} dBFS",
            report.rms_dbfs
        );
    }
}

#[test]
fn m7_wave3_mix_dry_wet_alias_zero_alloc_enum_bpm_sync_and_telemetry_propagation() {
    let sr = SampleRate::new(48_000).unwrap();
    let registry = DspNodeRegistry::new();
    let seed = RenderSeed::new(0x2026_0355);

    let mut graph_mix = PatchGraph::new(mk_node(3, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph_mix.nodes.insert(
        PatchNodeId::new(1),
        mk_node(1, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
    );
    graph_mix.nodes.insert(
        PatchNodeId::new(2),
        mk_node(2, NODE_KIND_FX_REVERB_SUITE, BTreeMap::new()),
    );
    graph_mix
        .edges
        .insert(PatchEdgeId::new(1), mk_edge(1, 1, 2));
    graph_mix
        .edges
        .insert(PatchEdgeId::new(2), mk_edge(2, 2, 3));

    let p_mix = build_single_track_project(120_000, graph_mix, &[60]);
    let mut plan_mix = CompiledRenderPlan::compile(&p_mix, sr, seed, &registry).unwrap();
    let mut plan_alias = CompiledRenderPlan::compile(&p_mix, sr, seed, &registry).unwrap();
    let mix_hash = param_key_hash("mix");
    let dry_wet_hash = param_key_hash("dry_wet");
    let algo_hash = param_key_hash("algorithm");
    assert_no_alloc(|| {
        assert!(plan_mix.set_node_float_param(PatchNodeId::new(2), mix_hash, 0.45));
        assert!(plan_alias.set_node_float_param(PatchNodeId::new(2), dry_wet_hash, 0.45));
    });

    let mut k_mix = RenderKernel::new(SampleFrame::ZERO);
    let mut k_alias = RenderKernel::new(SampleFrame::ZERO);
    let mut b_mix = BlockOutput::zeroed();
    let mut b_alias = BlockOutput::zeroed();
    for _ in 0..16 {
        k_mix.process_block(&mut plan_mix, true, &[], &mut b_mix);
        k_alias.process_block(&mut plan_alias, true, &[], &mut b_alias);
        assert_eq!(b_mix.left, b_alias.left);
        assert_eq!(b_mix.right, b_alias.right);
    }

    assert_no_alloc(|| {
        assert!(plan_mix.set_node_enum_index(PatchNodeId::new(2), algo_hash, 1));
        assert!(plan_mix.set_node_float_param(PatchNodeId::new(2), dry_wet_hash, 0.7));
    });

    let mut delay_params = BTreeMap::new();
    delay_params.insert(
        ParamKey::new("sync_mode").unwrap(),
        ParamValue::Enum(NonEmptyString::new("eighth").unwrap()),
    );
    delay_params.insert(
        ParamKey::new("mix").unwrap(),
        ParamValue::Float(FiniteF64::new(0.8).unwrap()),
    );
    let mut graph_delay = PatchGraph::new(mk_node(3, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph_delay.nodes.insert(
        PatchNodeId::new(1),
        mk_node(1, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
    );
    graph_delay.nodes.insert(
        PatchNodeId::new(2),
        mk_node(2, NODE_KIND_FX_TAPE_DELAY, delay_params),
    );
    graph_delay
        .edges
        .insert(PatchEdgeId::new(1), mk_edge(1, 1, 2));
    graph_delay
        .edges
        .insert(PatchEdgeId::new(2), mk_edge(2, 2, 3));

    let p_slow = build_single_track_project(90_000, graph_delay.clone(), &[60]);
    let p_fast = build_single_track_project(160_000, graph_delay, &[60]);
    let (l_slow, _) = render_dual_path(&p_slow, BLOCK_FRAMES * 120);
    let (l_fast, _) = render_dual_path(&p_fast, BLOCK_FRAMES * 120);
    assert_ne!(l_slow, l_fast);

    let mut sat_params = BTreeMap::new();
    sat_params.insert(
        ParamKey::new("oversampling").unwrap(),
        ParamValue::Enum(NonEmptyString::new("x4").unwrap()),
    );
    let mut mb_params = BTreeMap::new();
    mb_params.insert(
        ParamKey::new("low_threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-40.0).unwrap()),
    );
    mb_params.insert(
        ParamKey::new("mid_threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-40.0).unwrap()),
    );
    mb_params.insert(
        ParamKey::new("high_threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-40.0).unwrap()),
    );

    let mut graph_lat = PatchGraph::new(mk_node(4, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph_lat.nodes.insert(
        PatchNodeId::new(1),
        mk_node(1, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
    );
    graph_lat.nodes.insert(
        PatchNodeId::new(2),
        mk_node(2, NODE_KIND_FX_ANALOG_SATURATOR, sat_params),
    );
    graph_lat.nodes.insert(
        PatchNodeId::new(3),
        mk_node(3, NODE_KIND_FX_MULTIBAND_COMP, mb_params),
    );
    graph_lat
        .edges
        .insert(PatchEdgeId::new(1), mk_edge(1, 1, 2));
    graph_lat
        .edges
        .insert(PatchEdgeId::new(2), mk_edge(2, 2, 3));
    graph_lat
        .edges
        .insert(PatchEdgeId::new(3), mk_edge(3, 3, 4));

    let p_lat = build_single_track_project(120_000, graph_lat, &[48, 60, 72]);
    let mut plan_lat = CompiledRenderPlan::compile(&p_lat, sr, seed, &registry).unwrap();
    assert!(plan_lat.total_latency_samples() > 0);
    assert!(plan_lat.track_latency_samples(TrackId::new(1)).unwrap_or(0) > 0);

    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut block = BlockOutput::zeroed();
    for _ in 0..32 {
        kernel.process_block(&mut plan_lat, true, &[], &mut block);
    }
    let track_gr = plan_lat
        .track_gain_reductions()
        .find(|(tid, _)| *tid == TrackId::new(1))
        .map(|(_, gr)| gr)
        .unwrap_or(0.0);
    assert!(
        track_gr.is_finite() && track_gr < -1.0,
        "unexpected track GR: {track_gr}"
    );
}
