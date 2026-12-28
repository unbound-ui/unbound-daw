use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, LfoWaveform, ModSourceSpec,
    ModulationRoute, Modulator,
};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, ClipId, ModulationRouteId, ModulatorId, NoteId,
    PatchEdgeId, PatchNodeId, TrackId,
};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{PPQ, RoundingMode, SampleFrame, SampleRate, Tick, TickDuration};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, KernelEvent, LoopRegion,
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_WIND, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT,
    RenderKernel, RenderSeed, build_demo_project, compile_automation_lane_patch,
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

fn add_wind_track(project: &mut Project) -> (TrackId, PatchNodeId) {
    let track_id = TrackId::new(project.tracks.keys().map(|k| k.get()).max().unwrap_or(0) + 10);
    let wind_id = PatchNodeId::new(8001);
    let chorus_id = PatchNodeId::new(8002);
    let out_id = PatchNodeId::new(8003);

    let mut wind_params = BTreeMap::new();
    wind_params.insert(
        ParamKey::new("breath_pressure").unwrap(),
        ParamValue::Float(FiniteF64::new(0.62).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("blow_noise").unwrap(),
        ParamValue::Float(FiniteF64::new(0.14).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("reed_stiffness").unwrap(),
        ParamValue::Float(FiniteF64::new(0.55).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("bore_damping").unwrap(),
        ParamValue::Float(FiniteF64::new(0.32).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("vibrato_rate_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(5.2).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("vibrato_depth_cents").unwrap(),
        ParamValue::Float(FiniteF64::new(12.0).unwrap()),
    );
    wind_params.insert(
        ParamKey::new("gain").unwrap(),
        ParamValue::Float(FiniteF64::new(0.55).unwrap()),
    );

    let mut chorus_params = BTreeMap::new();
    chorus_params.insert(
        ParamKey::new("rate_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(0.9).unwrap()),
    );
    chorus_params.insert(
        ParamKey::new("depth_ms").unwrap(),
        ParamValue::Float(FiniteF64::new(3.5).unwrap()),
    );
    chorus_params.insert(
        ParamKey::new("mix").unwrap(),
        ParamValue::Float(FiniteF64::new(0.35).unwrap()),
    );

    let mut graph = PatchGraph::new(mk_node(out_id.get(), NODE_KIND_OUTPUT, BTreeMap::new()));
    graph.nodes.insert(
        wind_id,
        mk_node(wind_id.get(), NODE_KIND_SYNTH_WIND, wind_params),
    );
    graph.nodes.insert(
        chorus_id,
        mk_node(chorus_id.get(), NODE_KIND_FX_STEREO_CHORUS, chorus_params),
    );
    graph.edges.insert(
        PatchEdgeId::new(8101),
        mk_edge(8101, wind_id.get(), chorus_id.get()),
    );
    graph.edges.insert(
        PatchEdgeId::new(8102),
        mk_edge(8102, chorus_id.get(), out_id.get()),
    );

    let mut notes = BTreeMap::new();
    for (idx, &pitch) in [64_u8, 67, 71, 69].iter().enumerate() {
        let note_id = NoteId::new(9000 + idx as u64);
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new((idx as u64) * PPQ * 2),
                duration: TickDuration::new(PPQ + PPQ / 2).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(92).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let clip_id = ClipId::new(9000);
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Wind Melody").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(PPQ * 8).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Waveguide Wind").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-6.0).unwrap(),
            pan: Pan::new(0.15).unwrap(),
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

    (track_id, wind_id)
}

#[test]
fn automation_curves_and_all_lfo_waveforms_plus_env_and_adsr_mod_are_deterministic() {
    let base = build_demo_project().unwrap();
    let mut project = (*base).clone();
    let registry = DspNodeRegistry::new();
    let (wind_track_id, wind_node_id) = add_wind_track(&mut project);

    let first_track = project.tracks.values().next().unwrap();
    let first_track_id = first_track.id;
    let first_send_id = *first_track.sends.keys().next().unwrap();
    let first_bus = project.buses.values().next().unwrap();
    let first_bus_id = first_bus.id;
    let first_bus_node_id = *first_bus
        .fx_chain
        .nodes
        .iter()
        .find(|(_, n)| n.kind.as_str() == NODE_KIND_FX_PARAMETRIC_EQ)
        .unwrap()
        .0;
    let master_node_id = *project
        .master_fx
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|(_, n)| n.kind.as_str() == NODE_KIND_FX_COMPRESSOR)
        .unwrap()
        .0;
    let master_param_key = ParamKey::new("threshold_db").unwrap();
    let bus_param_key = ParamKey::new("low_gain_db").unwrap();

    let mut lane_points_exp = BTreeMap::new();
    lane_points_exp.insert(
        AutomationPointId::new(1),
        AutomationPoint {
            id: AutomationPointId::new(1),
            tick: Tick::ZERO,
            value: FiniteF64::new(-12.0).unwrap(),
            curve: AutomationCurve::Exponential {
                tension: FiniteF64::new(0.6).unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    lane_points_exp.insert(
        AutomationPointId::new(2),
        AutomationPoint {
            id: AutomationPointId::new(2),
            tick: Tick::new(PPQ * 4),
            value: FiniteF64::new(-3.0).unwrap(),
            curve: AutomationCurve::Exponential {
                tension: FiniteF64::new(-0.6).unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    lane_points_exp.insert(
        AutomationPointId::new(3),
        AutomationPoint {
            id: AutomationPointId::new(3),
            tick: Tick::new(PPQ * 8),
            value: FiniteF64::new(-9.0).unwrap(),
            curve: AutomationCurve::Step,
            extra_fields: BTreeMap::new(),
        },
    );

    let targets: [(u64, AutomationTarget, f64, f64); 8] = [
        (
            1,
            AutomationTarget::TrackGainDb {
                track_id: wind_track_id,
            },
            -10.0,
            -4.0,
        ),
        (
            2,
            AutomationTarget::TrackPan {
                track_id: wind_track_id,
            },
            -0.5,
            0.5,
        ),
        (
            3,
            AutomationTarget::TrackSendGainDb {
                track_id: first_track_id,
                send_id: first_send_id,
            },
            -18.0,
            -6.0,
        ),
        (
            4,
            AutomationTarget::TrackNodeParam {
                track_id: wind_track_id,
                node_id: wind_node_id,
                param_key: ParamKey::new("breath_pressure").unwrap(),
            },
            0.4,
            0.8,
        ),
        (
            5,
            AutomationTarget::BusGainDb {
                bus_id: first_bus_id,
            },
            -6.0,
            0.0,
        ),
        (
            6,
            AutomationTarget::BusPan {
                bus_id: first_bus_id,
            },
            -0.25,
            0.25,
        ),
        (
            7,
            AutomationTarget::BusNodeParam {
                bus_id: first_bus_id,
                node_id: first_bus_node_id,
                param_key: bus_param_key,
            },
            -2.0,
            1.0,
        ),
        (
            8,
            AutomationTarget::MasterNodeParam {
                node_id: master_node_id,
                param_key: master_param_key,
            },
            -2.0,
            0.0,
        ),
    ];

    for (idx, (id, target, v0, v1)) in targets.into_iter().enumerate() {
        let lane_id = AutomationLaneId::new(id);
        let points = if idx == 0 {
            lane_points_exp.clone()
        } else {
            let mut pts = BTreeMap::new();
            pts.insert(
                AutomationPointId::new(id * 10 + 1),
                AutomationPoint {
                    id: AutomationPointId::new(id * 10 + 1),
                    tick: Tick::ZERO,
                    value: FiniteF64::new(v0).unwrap(),
                    curve: if idx % 2 == 0 {
                        AutomationCurve::Linear
                    } else {
                        AutomationCurve::Step
                    },
                    extra_fields: BTreeMap::new(),
                },
            );
            pts.insert(
                AutomationPointId::new(id * 10 + 2),
                AutomationPoint {
                    id: AutomationPointId::new(id * 10 + 2),
                    tick: Tick::new(PPQ * 4),
                    value: FiniteF64::new(v1).unwrap(),
                    curve: AutomationCurve::Linear,
                    extra_fields: BTreeMap::new(),
                },
            );
            pts
        };
        project.automation_lanes.insert(
            lane_id,
            AutomationLane {
                id: lane_id,
                target,
                enabled: true,
                points,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::Square,
        LfoWaveform::SampleAndHold,
    ];
    for (idx, wf) in waveforms.iter().enumerate() {
        let mod_id = ModulatorId::new(100 + idx as u64);
        project.modulators.insert(
            mod_id,
            Modulator {
                id: mod_id,
                name: NonEmptyString::new(format!("LFO {idx}")).unwrap(),
                source: ModSourceSpec::Lfo {
                    waveform: *wf,
                    rate_hz: FiniteF64::new(2.0 + idx as f64 * 0.5).unwrap(),
                    phase_offset: FiniteF64::new(0.1 * idx as f64).unwrap(),
                    sync_bpm: idx % 2 == 0,
                    sync_beats: if idx % 2 == 0 {
                        Some(FiniteF64::new(1.0).unwrap())
                    } else {
                        None
                    },
                    bipolar: idx % 3 != 0,
                },
                enabled: true,
                extra_fields: BTreeMap::new(),
            },
        );
        let route_id = ModulationRouteId::new(200 + idx as u64);
        project.modulation_routes.insert(
            route_id,
            ModulationRoute {
                id: route_id,
                source_id: mod_id,
                target: AutomationTarget::TrackNodeParam {
                    track_id: wind_track_id,
                    node_id: wind_node_id,
                    param_key: ParamKey::new("bore_damping").unwrap(),
                },
                depth: FiniteF64::new(0.05).unwrap(),
                enabled: true,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let env_mod_id = ModulatorId::new(150);
    project.modulators.insert(
        env_mod_id,
        Modulator {
            id: env_mod_id,
            name: NonEmptyString::new("Drum Env").unwrap(),
            source: ModSourceSpec::EnvelopeFollower {
                source_track_id: first_track_id,
                attack_ms: FiniteF64::new(5.0).unwrap(),
                release_ms: FiniteF64::new(120.0).unwrap(),
                gain: FiniteF64::new(1.2).unwrap(),
            },
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    project.modulation_routes.insert(
        ModulationRouteId::new(250),
        ModulationRoute {
            id: ModulationRouteId::new(250),
            source_id: env_mod_id,
            target: AutomationTarget::TrackGainDb {
                track_id: wind_track_id,
            },
            depth: FiniteF64::new(-0.15).unwrap(),
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let adsr_mod_id = ModulatorId::new(151);
    project.modulators.insert(
        adsr_mod_id,
        Modulator {
            id: adsr_mod_id,
            name: NonEmptyString::new("Wind ADSR").unwrap(),
            source: ModSourceSpec::AdsrMod {
                track_id: wind_track_id,
                attack_ms: FiniteF64::new(25.0).unwrap(),
                decay_ms: FiniteF64::new(150.0).unwrap(),
                sustain: FiniteF64::new(0.6).unwrap(),
                release_ms: FiniteF64::new(200.0).unwrap(),
            },
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    project.modulation_routes.insert(
        ModulationRouteId::new(251),
        ModulationRoute {
            id: ModulationRouteId::new(251),
            source_id: adsr_mod_id,
            target: AutomationTarget::TrackNodeParam {
                track_id: wind_track_id,
                node_id: wind_node_id,
                param_key: ParamKey::new("reed_stiffness").unwrap(),
            },
            depth: FiniteF64::new(0.12).unwrap(),
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    project.id_allocator.ensure_above(20_000).unwrap();
    let project = Arc::new(project);
    project.validate(&registry).unwrap();

    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xE3_0073);
    let end_frame = project
        .timebase
        .tick_to_sample(Tick::new(PPQ * 8), sr, RoundingMode::Nearest)
        .unwrap();

    let offline =
        OfflineRenderer::render_buffer(&project, sr, seed, SampleFrame::ZERO, end_frame, &registry)
            .unwrap();

    let mut plan = CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let total_frames = end_frame.get() as usize;
    let mut manual_l = Vec::with_capacity(total_frames);
    let mut manual_r = Vec::with_capacity(total_frames);
    let mut blk = BlockOutput::zeroed();
    while manual_l.len() < total_frames {
        kernel.process_block(&mut plan, true, &[], &mut blk);
        let take = (total_frames - manual_l.len()).min(BLOCK_FRAMES);
        manual_l.extend_from_slice(&blk.left[..take]);
        manual_r.extend_from_slice(&blk.right[..take]);
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(offline.left[i].is_finite() && offline.right[i].is_finite());
        max_abs_diff = max_abs_diff
            .max((offline.left[i] - manual_l[i]).abs())
            .max((offline.right[i] - manual_r[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);

    let loop_region = LoopRegion::new(SampleFrame::ZERO, SampleFrame::new(24_000)).unwrap();
    kernel.process_block(
        &mut plan,
        true,
        &[KernelEvent::SetLoop(Some(loop_region))],
        &mut blk,
    );
    for _ in 0..250 {
        kernel.process_block(&mut plan, true, &[], &mut blk);
        for s in blk.left.iter().chain(blk.right.iter()) {
            assert!(s.is_finite());
        }
    }

    let lane = project
        .automation_lanes
        .get(&AutomationLaneId::new(1))
        .unwrap();
    let mut patch = compile_automation_lane_patch(lane, &project.timebase, sr).unwrap();
    assert!(plan.apply_automation_lane_patch(&mut patch));
}
