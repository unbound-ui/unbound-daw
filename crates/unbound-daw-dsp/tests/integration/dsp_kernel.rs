use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{
    GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspError, DspNodeRegistry, KernelEvent,
    LoopRegion, NODE_KIND_DRUM_KIT, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_POLY, NoteSource, POLY_MAX_VOICES,
    PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderKernel, RenderSeed, SvfFilter, SvfMode, SvfParams,
    SynthPoly, SynthPolyParams, Waveform, analyze_stereo_slices, equal_power_pan_gains,
};

fn build_single_synth_project(
    gain_db: f64,
    pan: f64,
    mute: bool,
    solo: bool,
    notes: &[(u64, u64, u8, u8)],
) -> (Arc<Project>, TrackId) {
    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("Kernel Test").unwrap(), tb);
    let track_id = project.id_allocator.allocate_track().unwrap();
    let synth_id = project.id_allocator.allocate_patch_node().unwrap();
    let out_id = project.id_allocator.allocate_patch_node().unwrap();
    let edge_id = project.id_allocator.allocate_patch_edge().unwrap();

    let mut graph = PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_POLY).unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_id,
        PatchEdge {
            id: edge_id,
            from: PortRef {
                node_id: synth_id,
                port: PortName::new(PORT_AUDIO_OUT).unwrap(),
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new(PORT_AUDIO_IN).unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let clip_id = project.id_allocator.allocate_clip().unwrap();
    let mut note_map: BTreeMap<NoteId, MidiNote> = BTreeMap::new();
    for &(start, dur, pitch, vel) in notes {
        let note_id = project.id_allocator.allocate_note().unwrap();
        note_map.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(start),
                duration: TickDuration::new(dur).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(vel).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let mut clips: BTreeMap<ClipId, MidiClip> = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Clip 1").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(3840).unwrap(),
            notes: note_map,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Synth").unwrap(),
            mute,
            solo,
            gain_db: GainDb::new(gain_db).unwrap(),
            pan: Pan::new(pan).unwrap(),
            color_index: 0,
            output_target: unbound_daw_core::model::BusTarget::Master,
            sends: std::collections::BTreeMap::new(),
            record_arm: Default::default(),
            patch: graph,
            clips,
            audio_clips: std::collections::BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    (Arc::new(project), track_id)
}

#[test]
fn synth_poly_voice_stealing_is_deterministic_and_bounded() {
    let mut synth = SynthPoly::new(
        SynthPolyParams {
            waveform: Waveform::Saw,
            attack_ms: 2.0,
            decay_ms: 50.0,
            sustain: 0.7,
            release_ms: 120.0,
            detune_cents: 6.0,
            gain: 1.0,
        },
        48_000.0,
    );
    for pitch in 48..(48 + POLY_MAX_VOICES as u8) {
        synth.note_on(pitch, 100, NoteSource::Sequence);
    }
    assert_eq!(synth.active_voice_count(), POLY_MAX_VOICES);

    synth.note_off(50, NoteSource::Sequence);
    synth.note_on(80, 110, NoteSource::Sequence);
    assert_eq!(synth.active_voice_count(), POLY_MAX_VOICES);

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(out_l.iter().any(|s| s.abs() > 1e-4));
}

#[test]
fn svf_filter_sweep_and_extreme_q_remain_finite() {
    let mut svf = SvfFilter::new(
        SvfParams {
            mode: SvfMode::Lowpass,
            cutoff_hz: 20.0,
            q: 18.0,
            mix: 1.0,
        },
        48_000.0,
    );
    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        in_l[i] = if i % 2 == 0 { 0.8 } else { -0.8 };
        in_r[i] = in_l[i];
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    for step in 0..200 {
        let cutoff = 20.0 + (step as f64) * 150.0;
        let q = if step % 2 == 0 { 18.0 } else { 0.1 };
        svf.set_cutoff_and_q(cutoff, q);
        svf.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));
    }
}

#[test]
fn equal_power_pan_and_solo_mute_and_minus_96db_floor() {
    let (center_l, center_r) = equal_power_pan_gains(0.0);
    let half_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
    assert!((center_l - half_sqrt2).abs() < 1e-12);
    assert!((center_r - half_sqrt2).abs() < 1e-12);

    let (hard_l_l, hard_l_r) = equal_power_pan_gains(-1.0);
    assert!((hard_l_l - 1.0).abs() < 1e-12);
    assert!(hard_l_r.abs() < 1e-12);

    let (hard_r_l, hard_r_r) = equal_power_pan_gains(1.0);
    assert!(hard_r_l.abs() < 1e-12);
    assert!((hard_r_r - 1.0).abs() < 1e-12);

    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(42);

    let (silent_proj, _) =
        build_single_synth_project(-96.0, 0.0, false, false, &[(0, 960, 60, 120)]);
    let mut silent_plan = CompiledRenderPlan::compile(&silent_proj, sr, seed, &registry).unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut out = BlockOutput::zeroed();
    for _ in 0..8 {
        kernel.process_block(&mut silent_plan, true, &[], &mut out);
        assert!(out.left.iter().all(|&s| s == 0.0));
        assert!(out.right.iter().all(|&s| s == 0.0));
    }

    let (muted_proj, muted_tid) =
        build_single_synth_project(0.0, 0.0, true, true, &[(0, 960, 60, 120)]);
    let muted_plan = CompiledRenderPlan::compile(&muted_proj, sr, seed, &registry).unwrap();
    assert_eq!(muted_plan.track_audible(muted_tid), Some(false));
}

#[test]
fn loop_wrap_releases_sequence_notes_but_preserves_live_notes_and_rejects_invalid_range() {
    assert!(matches!(
        LoopRegion::new(SampleFrame::new(256), SampleFrame::new(256)),
        Err(DspError::InvalidLoopRange { .. })
    ));
    assert!(matches!(
        LoopRegion::new(SampleFrame::new(512), SampleFrame::new(128)),
        Err(DspError::InvalidLoopRange { .. })
    ));

    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(77);

    let (proj, tid) = build_single_synth_project(0.0, 0.0, false, false, &[(0, 1920, 60, 100)]);
    let mut plan = CompiledRenderPlan::compile(&proj, sr, seed, &registry).unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let loop_region = LoopRegion::new(SampleFrame::new(0), SampleFrame::new(300)).unwrap();
    kernel.set_loop_region(Some(loop_region));

    let mut out = BlockOutput::zeroed();
    let live_on = [KernelEvent::LiveNoteOn {
        track_id: tid,
        pitch: MidiPitch::new(72).unwrap(),
        velocity: MidiVelocity::new(110).unwrap(),
    }];
    kernel.process_block(&mut plan, true, &live_on, &mut out);
    assert_eq!(kernel.playhead(), SampleFrame::new(128));

    kernel.process_block(&mut plan, true, &[], &mut out);
    assert_eq!(kernel.playhead(), SampleFrame::new(256));

    kernel.process_block(&mut plan, true, &[], &mut out);
    assert_eq!(kernel.playhead(), SampleFrame::new(84));

    let seek_events = [
        KernelEvent::SeekFrame(SampleFrame::new(1000)),
        KernelEvent::SeekFrame(SampleFrame::new(500)),
    ];
    kernel.set_loop_region(None);
    kernel.process_block(&mut plan, true, &seek_events, &mut out);
    assert_eq!(kernel.playhead(), SampleFrame::new(628));
    assert!(out.left.iter().all(|s| s.is_finite()));
    assert!(out.right.iter().all(|s| s.is_finite()));
}

#[test]
fn multi_track_all_nodes_reproducible_bit_for_bit() {
    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("Multi Node").unwrap(), tb);

    let add_track = |project: &mut Project,
                     name: &str,
                     src_kind: &str,
                     with_fx: bool,
                     notes: &[(u64, u64, u8, u8)]| {
        let tid = project.id_allocator.allocate_track().unwrap();
        let src_id = project.id_allocator.allocate_patch_node().unwrap();
        let out_id = project.id_allocator.allocate_patch_node().unwrap();
        let mut graph = PatchGraph::new(PatchNode {
            id: out_id,
            kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        graph.nodes.insert(
            src_id,
            PatchNode {
                id: src_id,
                kind: NodeKindId::new(src_kind).unwrap(),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            },
        );
        if with_fx {
            let svf_id = project.id_allocator.allocate_patch_node().unwrap();
            let lim_id = project.id_allocator.allocate_patch_node().unwrap();
            let mut svf_params = BTreeMap::new();
            svf_params.insert(
                ParamKey::new("cutoff_hz").unwrap(),
                ParamValue::Float(FiniteF64::new(2_400.0).unwrap()),
            );
            graph.nodes.insert(
                svf_id,
                PatchNode {
                    id: svf_id,
                    kind: NodeKindId::new(NODE_KIND_FX_SVF_FILTER).unwrap(),
                    bypass: false,
                    params: svf_params,
                    extra_fields: BTreeMap::new(),
                },
            );
            graph.nodes.insert(
                lim_id,
                PatchNode {
                    id: lim_id,
                    kind: NodeKindId::new(NODE_KIND_FX_SOFT_LIMITER).unwrap(),
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
            for (from, to) in [(src_id, svf_id), (svf_id, lim_id), (lim_id, out_id)] {
                let eid = project.id_allocator.allocate_patch_edge().unwrap();
                graph.edges.insert(
                    eid,
                    PatchEdge {
                        id: eid,
                        from: PortRef {
                            node_id: from,
                            port: PortName::new(PORT_AUDIO_OUT).unwrap(),
                        },
                        to: PortRef {
                            node_id: to,
                            port: PortName::new(PORT_AUDIO_IN).unwrap(),
                        },
                        extra_fields: BTreeMap::new(),
                    },
                );
            }
        } else {
            let eid = project.id_allocator.allocate_patch_edge().unwrap();
            graph.edges.insert(
                eid,
                PatchEdge {
                    id: eid,
                    from: PortRef {
                        node_id: src_id,
                        port: PortName::new(PORT_AUDIO_OUT).unwrap(),
                    },
                    to: PortRef {
                        node_id: out_id,
                        port: PortName::new(PORT_AUDIO_IN).unwrap(),
                    },
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        let cid = project.id_allocator.allocate_clip().unwrap();
        let mut note_map = BTreeMap::new();
        for &(s, d, p, v) in notes {
            let nid = project.id_allocator.allocate_note().unwrap();
            note_map.insert(
                nid,
                MidiNote {
                    id: nid,
                    start_offset: Tick::new(s),
                    duration: TickDuration::new(d).unwrap(),
                    pitch: MidiPitch::new(p).unwrap(),
                    velocity: MidiVelocity::new(v).unwrap(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        let mut clips = BTreeMap::new();
        clips.insert(
            cid,
            MidiClip {
                id: cid,
                name: NonEmptyString::new(name).unwrap(),
                start: Tick::ZERO,
                duration: TickDuration::new(3840).unwrap(),
                notes: note_map,
                extra_fields: BTreeMap::new(),
            },
        );
        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: NonEmptyString::new(name).unwrap(),
                mute: false,
                solo: false,
                gain_db: GainDb::new(-3.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                color_index: 0,
                output_target: unbound_daw_core::model::BusTarget::Master,
                sends: std::collections::BTreeMap::new(),
                record_arm: Default::default(),
                patch: graph,
                clips,
                audio_clips: std::collections::BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
    };

    add_track(
        &mut project,
        "Drums",
        NODE_KIND_DRUM_KIT,
        false,
        &[(0, 240, 36, 120), (480, 240, 42, 95), (960, 240, 38, 115)],
    );
    add_track(
        &mut project,
        "Bass",
        NODE_KIND_SYNTH_BASS,
        false,
        &[(0, 960, 36, 110), (960, 960, 43, 105)],
    );
    add_track(
        &mut project,
        "Poly",
        NODE_KIND_SYNTH_POLY,
        true,
        &[(0, 1920, 60, 100), (0, 1920, 64, 95), (0, 1920, 67, 95)],
    );

    let project = Arc::new(project);
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(2026);

    let render = || -> (Vec<f32>, Vec<f32>) {
        let mut plan = CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap();
        let mut kernel = RenderKernel::new(SampleFrame::ZERO);
        let mut out = BlockOutput::zeroed();
        let mut l = Vec::new();
        let mut r = Vec::new();
        for _ in 0..400 {
            kernel.process_block(&mut plan, true, &[], &mut out);
            l.extend_from_slice(&out.left);
            r.extend_from_slice(&out.right);
        }
        (l, r)
    };

    let (l1, r1) = render();
    let (l2, r2) = render();
    assert_eq!(l1.len(), l2.len());
    for i in 0..l1.len() {
        assert_eq!(l1[i].to_bits(), l2[i].to_bits());
        assert_eq!(r1[i].to_bits(), r2[i].to_bits());
    }

    let report = analyze_stereo_slices(&l1, &r1, sr);
    assert_eq!(report.nan_inf_count, 0);
    assert_eq!(report.clip_sample_count, 0);
    assert!(report.rms_dbfs > -36.0 && report.rms_dbfs < -6.0);
}
