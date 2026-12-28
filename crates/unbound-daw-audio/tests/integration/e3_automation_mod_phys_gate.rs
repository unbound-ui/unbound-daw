use std::collections::BTreeMap;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    AudioBackend, BridgeConfig, EngineCommand, NullClockBackend, NullClockMode,
    VariableBlockAdapter, create_audio_bridge,
};
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, LfoWaveform, ModSourceSpec,
    ModulationRoute, Modulator,
};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, ClipId, ModulationRouteId, ModulatorId, NoteId,
    PatchEdgeId, PatchNodeId, ProjectRevision, SendId, TrackId,
};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{PPQ, SampleFrame, SampleRate, Tick, TickDuration};
use unbound_daw_dsp::{
    AcousticGatePolicy, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, LoopRegion,
    NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_WIND, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT,
    RenderSeed, build_demo_project, compile_automation_lane_patch, param_key_hash,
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

fn mk_edge(id: u64, from_node: u64, to_node: u64) -> PatchEdge {
    PatchEdge {
        id: PatchEdgeId::new(id),
        from: PortRef {
            node_id: PatchNodeId::new(from_node),
            port: PortName::new(PORT_AUDIO_OUT).unwrap(),
        },
        to: PortRef {
            node_id: PatchNodeId::new(to_node),
            port: PortName::new(PORT_AUDIO_IN).unwrap(),
        },
        extra_fields: BTreeMap::new(),
    }
}

struct E3Fixture {
    project: Arc<Project>,
    first_track_id: TrackId,
    first_send_id: SendId,
    wind_track_id: TrackId,
    wind_node_id: PatchNodeId,
    lane_id: AutomationLaneId,
    lfo_mod_id: ModulatorId,
    lfo_route_id: ModulationRouteId,
}

fn build_e3_full_matrix_project() -> E3Fixture {
    let base = build_demo_project().unwrap();
    let mut project = (*base).clone();

    for track in project.tracks.values_mut() {
        for node in track.patch.nodes.values_mut() {
            if node.kind.as_str() == NODE_KIND_SYNTH_PLUCK {
                node.params.insert(
                    ParamKey::new("body_resonance").unwrap(),
                    ParamValue::Float(FiniteF64::new(0.4).unwrap()),
                );
                node.params.insert(
                    ParamKey::new("inharmonicity").unwrap(),
                    ParamValue::Float(FiniteF64::new(0.25).unwrap()),
                );
                node.params.insert(
                    ParamKey::new("mute_amount").unwrap(),
                    ParamValue::Float(FiniteF64::new(0.15).unwrap()),
                );
                node.params.insert(
                    ParamKey::new("stereo_spread").unwrap(),
                    ParamValue::Float(FiniteF64::new(0.65).unwrap()),
                );
            }
        }
    }

    let first_track = project.tracks.values().next().unwrap();
    let first_track_id = first_track.id;
    let first_send_id = *first_track.sends.keys().next().unwrap();

    let wind_track_id =
        TrackId::new(project.tracks.keys().map(|k| k.get()).max().unwrap_or(0) + 10);
    let wind_node_id = PatchNodeId::new(9101);
    let chorus_node_id = PatchNodeId::new(9102);
    let imager_node_id = PatchNodeId::new(9103);
    let out_node_id = PatchNodeId::new(9104);

    let mut wind_params = BTreeMap::new();
    wind_params.insert(
        ParamKey::new("breath_pressure").unwrap(),
        ParamValue::Float(FiniteF64::new(0.6).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("blow_noise").unwrap(),
        ParamValue::Float(FiniteF64::new(0.12).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("gain").unwrap(),
        ParamValue::Float(FiniteF64::new(0.45).unwrap()),
    );

    let mut chorus_params = BTreeMap::new();
    chorus_params.insert(
        ParamKey::new("rate_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(0.8).unwrap()),
    );
    chorus_params.insert(
        ParamKey::new("depth_ms").unwrap(),
        ParamValue::Float(FiniteF64::new(3.0).unwrap()),
    );
    chorus_params.insert(
        ParamKey::new("mix").unwrap(),
        ParamValue::Float(FiniteF64::new(0.3).unwrap()),
    );

    let mut imager_params = BTreeMap::new();
    imager_params.insert(
        ParamKey::new("width").unwrap(),
        ParamValue::Float(FiniteF64::new(1.15).unwrap()),
    );
    imager_params.insert(
        ParamKey::new("mono_bass_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(120.0).unwrap()),
    );

    let mut graph = PatchGraph::new(mk_node(
        out_node_id.get(),
        NODE_KIND_OUTPUT,
        BTreeMap::new(),
    ));
    graph.nodes.insert(
        wind_node_id,
        mk_node(wind_node_id.get(), NODE_KIND_SYNTH_WIND, wind_params),
    );
    graph.nodes.insert(
        chorus_node_id,
        mk_node(
            chorus_node_id.get(),
            NODE_KIND_FX_STEREO_CHORUS,
            chorus_params,
        ),
    );
    graph.nodes.insert(
        imager_node_id,
        mk_node(
            imager_node_id.get(),
            NODE_KIND_FX_STEREO_IMAGER,
            imager_params,
        ),
    );
    graph.edges.insert(
        PatchEdgeId::new(9201),
        mk_edge(9201, wind_node_id.get(), chorus_node_id.get()),
    );
    graph.edges.insert(
        PatchEdgeId::new(9202),
        mk_edge(9202, chorus_node_id.get(), imager_node_id.get()),
    );
    graph.edges.insert(
        PatchEdgeId::new(9203),
        mk_edge(9203, imager_node_id.get(), out_node_id.get()),
    );

    let mut notes = BTreeMap::new();
    for (idx, &pitch) in [64_u8, 67, 71, 69, 64, 67, 72, 71].iter().enumerate() {
        let nid = NoteId::new(9300 + idx as u64);
        notes.insert(
            nid,
            MidiNote {
                id: nid,
                start_offset: Tick::new((idx as u64) * PPQ * 2),
                duration: TickDuration::new(PPQ + PPQ / 2).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(88).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let cid = ClipId::new(9300);
    let mut clips = BTreeMap::new();
    clips.insert(
        cid,
        MidiClip {
            id: cid,
            name: NonEmptyString::new("E3 Wind").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(PPQ * 16).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        wind_track_id,
        Track {
            id: wind_track_id,
            name: NonEmptyString::new("E3 Wind Track").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-8.0).unwrap(),
            pan: Pan::new(0.1).unwrap(),
            color_index: 5,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: graph,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let lane_id = AutomationLaneId::new(9401);
    let mut pts = BTreeMap::new();
    pts.insert(
        AutomationPointId::new(9401),
        AutomationPoint {
            id: AutomationPointId::new(9401),
            tick: Tick::ZERO,
            value: FiniteF64::new(-10.0).unwrap(),
            curve: AutomationCurve::Exponential {
                tension: FiniteF64::new(0.45).unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    pts.insert(
        AutomationPointId::new(9402),
        AutomationPoint {
            id: AutomationPointId::new(9402),
            tick: Tick::new(PPQ * 8),
            value: FiniteF64::new(-5.0).unwrap(),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb {
                track_id: wind_track_id,
            },
            enabled: true,
            points: pts,
            extra_fields: BTreeMap::new(),
        },
    );

    let lfo_mod_id = ModulatorId::new(9501);
    project.modulators.insert(
        lfo_mod_id,
        Modulator {
            id: lfo_mod_id,
            name: NonEmptyString::new("E3 LFO").unwrap(),
            source: ModSourceSpec::Lfo {
                waveform: LfoWaveform::Sine,
                rate_hz: FiniteF64::new(2.0).unwrap(),
                phase_offset: FiniteF64::ZERO,
                sync_bpm: true,
                sync_beats: Some(FiniteF64::new(1.0).unwrap()),
                bipolar: true,
            },
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    let lfo_route_id = ModulationRouteId::new(9601);
    project.modulation_routes.insert(
        lfo_route_id,
        ModulationRoute {
            id: lfo_route_id,
            source_id: lfo_mod_id,
            target: AutomationTarget::TrackNodeParam {
                track_id: wind_track_id,
                node_id: wind_node_id,
                param_key: ParamKey::new("bore_damping").unwrap(),
            },
            depth: FiniteF64::new(0.15).unwrap(),
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let env_mod_id = ModulatorId::new(9502);
    project.modulators.insert(
        env_mod_id,
        Modulator {
            id: env_mod_id,
            name: NonEmptyString::new("E3 EnvFollower").unwrap(),
            source: ModSourceSpec::EnvelopeFollower {
                source_track_id: first_track_id,
                attack_ms: FiniteF64::new(8.0).unwrap(),
                release_ms: FiniteF64::new(140.0).unwrap(),
                gain: FiniteF64::new(1.0).unwrap(),
            },
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    project.modulation_routes.insert(
        ModulationRouteId::new(9602),
        ModulationRoute {
            id: ModulationRouteId::new(9602),
            source_id: env_mod_id,
            target: AutomationTarget::TrackPan {
                track_id: wind_track_id,
            },
            depth: FiniteF64::new(0.2).unwrap(),
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let adsr_mod_id = ModulatorId::new(9503);
    project.modulators.insert(
        adsr_mod_id,
        Modulator {
            id: adsr_mod_id,
            name: NonEmptyString::new("E3 Adsr").unwrap(),
            source: ModSourceSpec::AdsrMod {
                track_id: wind_track_id,
                attack_ms: FiniteF64::new(20.0).unwrap(),
                decay_ms: FiniteF64::new(120.0).unwrap(),
                sustain: FiniteF64::new(0.55).unwrap(),
                release_ms: FiniteF64::new(180.0).unwrap(),
            },
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    project.modulation_routes.insert(
        ModulationRouteId::new(9603),
        ModulationRoute {
            id: ModulationRouteId::new(9603),
            source_id: adsr_mod_id,
            target: AutomationTarget::TrackNodeParam {
                track_id: wind_track_id,
                node_id: wind_node_id,
                param_key: ParamKey::new("reed_stiffness").unwrap(),
            },
            depth: FiniteF64::new(0.1).unwrap(),
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    project.id_allocator.ensure_above(20_000).unwrap();
    let registry = DspNodeRegistry::new();
    project.validate(&registry).unwrap();

    E3Fixture {
        project: Arc::new(project),
        first_track_id,
        first_send_id,
        wind_track_id,
        wind_node_id,
        lane_id,
        lfo_mod_id,
        lfo_route_id,
    }
}

#[test]
fn e3_full_matrix_zero_alloc_1024_blocks_and_incremental_lane_patch() {
    let fixture = build_e3_full_matrix_project();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xE3_8001);

    let plan1 =
        Box::new(CompiledRenderPlan::compile(&fixture.project, sr, seed, &registry).unwrap());
    let mut rev2_proj = (*fixture.project).clone();
    rev2_proj.revision = ProjectRevision::new(2);
    let plan2 =
        Box::new(CompiledRenderPlan::compile(&Arc::new(rev2_proj), sr, seed, &registry).unwrap());

    let mut precompiled_patches = Vec::with_capacity(4);
    for step in 0..4_u64 {
        let mut lane = fixture
            .project
            .automation_lanes
            .get(&fixture.lane_id)
            .unwrap()
            .clone();
        if let Some(pt) = lane.points.get_mut(&AutomationPointId::new(9402)) {
            pt.value = FiniteF64::new(-6.0 + step as f64 * 0.5).unwrap();
        }
        precompiled_patches.push(Box::new(
            compile_automation_lane_patch(&lane, &fixture.project.timebase, sr).unwrap(),
        ));
    }

    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan_without_drain(plan1).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut opt_plan2 = Some(plan2);
    let mut patch_iter = precompiled_patches.into_iter();
    let mut p0 = patch_iter.next();
    let mut p1 = patch_iter.next();
    let mut p2 = patch_iter.next();
    let mut p3 = patch_iter.next();

    let mut block = BlockOutput::zeroed();
    let mut adapter = VariableBlockAdapter::new();
    let mut host_interleaved = [0.0_f32; 512];
    let jitter_sizes = [53_usize, 97, 128, 192, 256];
    let loop_region = LoopRegion::new(SampleFrame::ZERO, SampleFrame::new(48_000)).unwrap();
    let pitch = MidiPitch::new(67).unwrap();
    let velocity = MidiVelocity::new(96).unwrap();
    let vibrato_hash = param_key_hash("vibrato_depth_cents");

    assert_no_alloc(|| {
        for idx in 0..1024_u32 {
            if idx == 128
                && let Some(patch) = p0.take()
            {
                let _ = controller.push_automation_patch_without_drain(patch);
            }
            if idx == 256
                && let Some(patch) = p1.take()
            {
                let _ = controller.push_automation_patch_without_drain(patch);
            }
            if idx == 384
                && let Some(plan) = opt_plan2.take()
            {
                let _ = controller.push_plan_without_drain(plan);
            }
            if idx == 512
                && let Some(patch) = p2.take()
            {
                let _ = controller.push_automation_patch_without_drain(patch);
            }
            if idx == 768
                && let Some(patch) = p3.take()
            {
                let _ = controller.push_automation_patch_without_drain(patch);
            }
            if idx == 64 {
                let _ = controller.send_command(EngineCommand::SetTrackSendGain {
                    track_id: fixture.first_track_id,
                    send_id: fixture.first_send_id,
                    gain_db: -6.0,
                    enabled: true,
                });
                let _ = controller.send_command(EngineCommand::SetModulatorRate {
                    modulator_id: fixture.lfo_mod_id,
                    rate_hz: 3.5,
                    enabled: true,
                });
                let _ = controller.send_command(EngineCommand::SetModulationRouteDepth {
                    route_id: fixture.lfo_route_id,
                    depth: 0.22,
                    enabled: true,
                });
                let _ = controller.send_command(EngineCommand::SetAutomationLaneEnabled {
                    lane_id: fixture.lane_id,
                    enabled: true,
                });
                let _ = controller.send_command(EngineCommand::SetNodeFloatParam {
                    node_id: fixture.wind_node_id,
                    param_hash: vibrato_hash,
                    value: 15.0,
                });
            }
            if idx == 200 {
                let _ = controller.send_command(EngineCommand::SetLoop(Some(loop_region)));
            }
            if idx == 450 {
                let _ = controller.send_command(EngineCommand::LiveNoteOn {
                    track_id: fixture.wind_track_id,
                    pitch,
                    velocity,
                });
            }
            if idx == 500 {
                let _ = controller.send_command(EngineCommand::LiveNoteOff {
                    track_id: fixture.wind_track_id,
                    pitch,
                });
            }
            if idx == 640 {
                let _ = controller.send_command(EngineCommand::SeekFrame(SampleFrame::new(12_000)));
            }

            if idx < 960 {
                processor.process_block(&mut block);
            } else {
                let frames = jitter_sizes[(idx as usize) % jitter_sizes.len()];
                adapter
                    .fill_interleaved_stereo(&mut processor, &mut host_interleaved[..frames * 2]);
            }
        }
    });

    let drained_patches = controller.drain_retired_automation_patches();
    let drained_plans = controller.drain_retired_plans();
    assert!(drained_patches >= 4);
    assert!(drained_plans >= 1);

    let snap = controller.latest_snapshot();
    assert_eq!(snap.nan_inf_count, 0);
    assert_eq!(snap.active_revision, 2);
}

#[test]
fn e3_dual_path_offline_vs_null_clock_manual_step_zero_diff_and_clean_mix_gate() {
    let fixture = build_e3_full_matrix_project();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xE3_8002);
    let end_frame = SampleFrame::new(96_000);

    let offline = OfflineRenderer::render_buffer_detailed(
        &fixture.project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
    )
    .unwrap();

    let plan =
        Box::new(CompiledRenderPlan::compile(&fixture.project, sr, seed, &registry).unwrap());
    let (mut controller, processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let mut backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
    backend.start().unwrap();
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let total_frames = end_frame.get() as usize;
    let mut rt_left = Vec::with_capacity(total_frames);
    let mut rt_right = Vec::with_capacity(total_frames);
    let mut block = BlockOutput::zeroed();
    while rt_left.len() < total_frames {
        backend.step_block(&mut block).unwrap();
        let take = (total_frames - rt_left.len()).min(BLOCK_FRAMES);
        rt_left.extend_from_slice(&block.left[..take]);
        rt_right.extend_from_slice(&block.right[..take]);
    }
    backend.stop().unwrap();

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        max_abs_diff = max_abs_diff
            .max((rt_left[i] - offline.left[i]).abs())
            .max((rt_right[i] - offline.right[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);

    assert!(offline.report.acoustic_features.is_some());
    let verdict = AcousticGatePolicy::clean_mix().evaluate(&offline.report);
    assert!(
        verdict.passed(),
        "clean_mix findings: {:?}",
        verdict.findings
    );
}
