use std::collections::BTreeMap;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    AudioBackend, BridgeConfig, EngineCommand, NullClockBackend, NullClockMode, create_audio_bridge,
};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::{AudioAssetId, PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode, PortName,
    PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_core::{NonEmptyString, TrackRecordArm};
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry,
    FreezeRenderConfig, NODE_KIND_FX_REVERB, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_LEAD,
    OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed, decode_audio_asset_wav_bytes,
    render_track_freeze,
};

fn ne(value: &str) -> NonEmptyString {
    NonEmptyString::new(value).unwrap()
}

fn pkey(value: &str) -> ParamKey {
    ParamKey::new(value).unwrap()
}

fn pfloat(value: f64) -> ParamValue {
    ParamValue::Float(FiniteF64::new(value).unwrap())
}

fn port_ref(node_id: PatchNodeId, port: &str) -> PortRef {
    PortRef {
        node_id,
        port: PortName::new(port).unwrap(),
    }
}

fn build_single_track_reverb_project() -> (Arc<Project>, TrackId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(ne("RealtimeFreezeBypass"), timebase);
    let track_id = project.id_allocator.allocate_track().unwrap();
    let synth_id = project.id_allocator.allocate_patch_node().unwrap();
    let rev_id = project.id_allocator.allocate_patch_node().unwrap();
    let out_id = project.id_allocator.allocate_patch_node().unwrap();
    let e1 = project.id_allocator.allocate_patch_edge().unwrap();
    let e2 = project.id_allocator.allocate_patch_edge().unwrap();

    let mut nodes = BTreeMap::new();
    let mut synth_params = BTreeMap::new();
    synth_params.insert(pkey("release_ms"), pfloat(60.0));
    nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_LEAD).unwrap(),
            params: synth_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut rev_params = BTreeMap::new();
    rev_params.insert(pkey("room_size"), pfloat(0.7));
    rev_params.insert(pkey("damping"), pfloat(0.35));
    nodes.insert(
        rev_id,
        PatchNode {
            id: rev_id,
            kind: NodeKindId::new(NODE_KIND_FX_REVERB).unwrap(),
            params: rev_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut out_params = BTreeMap::new();
    out_params.insert(pkey("gain_db"), pfloat(-6.0));
    nodes.insert(
        out_id,
        PatchNode {
            id: out_id,
            kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
            params: out_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut edges = BTreeMap::new();
    edges.insert(
        e1,
        PatchEdge {
            id: e1,
            from: port_ref(synth_id, PORT_AUDIO_OUT),
            to: port_ref(rev_id, PORT_AUDIO_IN),
            extra_fields: BTreeMap::new(),
        },
    );
    edges.insert(
        e2,
        PatchEdge {
            id: e2,
            from: port_ref(rev_id, PORT_AUDIO_OUT),
            to: port_ref(out_id, PORT_AUDIO_IN),
            extra_fields: BTreeMap::new(),
        },
    );

    let note_id = project.id_allocator.allocate_note().unwrap();
    let clip_id = project.id_allocator.allocate_clip().unwrap();
    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(960).unwrap(),
            pitch: MidiPitch::new(62).unwrap(),
            velocity: MidiVelocity::new(104).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: ne("LeadClip"),
            start: Tick::new(0),
            duration: TickDuration::new(960).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: ne("Lead"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-3.0).unwrap(),
            pan: Pan::new(0.2).unwrap(),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            freeze_state: TrackFreezeState::Unfrozen,
            patch: PatchGraph {
                nodes,
                edges,
                output_node: out_id,
                extra_fields: BTreeMap::new(),
            },
            clips,
            audio_clips: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );

    (Arc::new(project), track_id)
}

#[test]
fn realtime_callback_consumes_frozen_plan_zero_alloc_and_skips_dsp_nodes() {
    let (project, track_id) = build_single_track_reverb_project();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xA1B2_C3D4);

    let mut assets = AudioAssetStore::new();
    let mut freeze_cfg = FreezeRenderConfig::new(AudioAssetId::new(8101));
    freeze_cfg.sample_rate = sr;
    freeze_cfg.seed = seed;
    freeze_cfg.tail_seconds = 1.0;

    let rendered =
        render_track_freeze(&project, track_id, &freeze_cfg, &registry, &assets).unwrap();
    let decoded =
        decode_audio_asset_wav_bytes(rendered.asset_meta.asset_id, &rendered.wav_bytes).unwrap();
    assets.insert(Arc::new(decoded));

    let mut frozen_proj = (*project).clone();
    frozen_proj.revision = ProjectRevision::new(2);
    frozen_proj.tracks.get_mut(&track_id).unwrap().freeze_state =
        TrackFreezeState::Frozen(rendered.asset_meta.clone());
    let frozen_project = Arc::new(frozen_proj);

    let total_frames = (BLOCK_FRAMES * 128).min(rendered.asset_meta.frame_count as usize);
    let end_frame = SampleFrame::new(total_frames as u64);

    let offline_unfrozen = OfflineRenderer::render_buffer_with_assets(
        &project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();
    let offline_frozen = OfflineRenderer::render_buffer_with_assets(
        &frozen_project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();

    let frozen_plan = Box::new(
        CompiledRenderPlan::compile_with_assets(&frozen_project, sr, seed, &registry, &assets)
            .unwrap(),
    );
    assert_eq!(frozen_plan.track_is_frozen_bypass(track_id), Some(true));
    assert_eq!(frozen_plan.track_active_dsp_nodes(track_id), Some(0));
    assert_eq!(frozen_plan.track_compiled_node_count(track_id), Some(0));
    assert_eq!(frozen_plan.frozen_bypass_track_count(), 1);
    assert_eq!(frozen_plan.total_active_track_dsp_nodes(), 0);

    let (mut controller, processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let mut backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
    backend.start().unwrap();
    controller.push_plan(frozen_plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut rt_left = vec![0.0_f32; total_frames];
    let mut rt_right = vec![0.0_f32; total_frames];
    let mut block = BlockOutput::zeroed();
    let blocks = total_frames / BLOCK_FRAMES;

    assert_no_alloc(|| {
        for blk in 0..blocks {
            backend.step_block(&mut block).unwrap();
            let base = blk * BLOCK_FRAMES;
            rt_left[base..base + BLOCK_FRAMES].copy_from_slice(&block.left);
            rt_right[base..base + BLOCK_FRAMES].copy_from_slice(&block.right);
            let _ = controller.latest_snapshot();
        }
    });

    let snap = controller.latest_snapshot();
    assert!(snap.is_playing);
    assert_eq!(snap.active_revision, 2);
    assert_eq!(snap.frozen_bypass_track_count, 1);
    assert_eq!(snap.active_track_dsp_nodes, 0);
    assert_eq!(snap.nan_inf_count, 0);
    assert_eq!(snap.clip_count, 0);
    assert_eq!(snap.track_meter_count, 1);

    let mut diff_vs_offline_frozen = 0.0_f32;
    let mut diff_vs_offline_unfrozen = 0.0_f32;
    let mut peak = 0.0_f32;
    for i in 0..total_frames {
        peak = peak.max(rt_left[i].abs()).max(rt_right[i].abs());
        diff_vs_offline_frozen = diff_vs_offline_frozen
            .max((rt_left[i] - offline_frozen.left[i]).abs())
            .max((rt_right[i] - offline_frozen.right[i]).abs());
        diff_vs_offline_unfrozen = diff_vs_offline_unfrozen
            .max((rt_left[i] - offline_unfrozen.left[i]).abs())
            .max((rt_right[i] - offline_unfrozen.right[i]).abs());
    }
    assert!(peak > 0.01);
    assert_eq!(diff_vs_offline_frozen, 0.0);
    assert!(
        diff_vs_offline_unfrozen <= 1e-6,
        "realtime frozen vs unfrozen diff={diff_vs_offline_unfrozen}"
    );

    let mut unfrozen_rev3 = (*project).clone();
    unfrozen_rev3.revision = ProjectRevision::new(3);
    let unfrozen_plan = Box::new(
        CompiledRenderPlan::compile_with_assets(
            &Arc::new(unfrozen_rev3),
            sr,
            seed,
            &registry,
            &assets,
        )
        .unwrap(),
    );
    let mut opt_unfrozen = Some(unfrozen_plan);

    assert_no_alloc(|| {
        let _ = controller.send_command(EngineCommand::SetTrackGainPan {
            track_id,
            gain_db: -6.0,
            pan: -0.4,
        });
        for blk in 0..16_u32 {
            if blk == 4
                && let Some(plan) = opt_unfrozen.take()
            {
                let _ = controller.push_plan_without_drain(plan);
            }
            backend.step_block(&mut block).unwrap();
        }
    });

    let snap_after_unfreeze = controller.latest_snapshot();
    assert_eq!(snap_after_unfreeze.active_revision, 3);
    assert_eq!(snap_after_unfreeze.frozen_bypass_track_count, 0);
    assert_eq!(snap_after_unfreeze.active_track_dsp_nodes, 2);
    assert_eq!(snap_after_unfreeze.nan_inf_count, 0);

    let drained = controller.drain_retired_plans();
    assert_eq!(drained, 1);
    backend.stop().unwrap();
}
