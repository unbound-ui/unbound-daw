use std::collections::BTreeMap;
use std::env;
use std::f64::consts::TAU;
use std::fs;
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
    AcousticGatePolicy, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DeterministicRng,
    DspNodeRegistry, KernelEvent, LoopRegion, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_WIND, NoteSource, OfflineRenderConfig, OfflineRenderer, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, RenderKernel, RenderSeed,
    Reverb, ReverbParams, StereoChorus, StereoChorusParams, StereoImager, StereoImagerParams,
    SynthPluck, SynthPluckParams, SynthWind, SynthWindParams, WavFormat,
    analyze_stereo_slices_detailed, build_demo_project, compile_automation_lane_patch,
    param_key_hash, read_wav_stereo,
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
            patch: graph,
            clips,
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
        .find(|(_, n)| n.kind.as_str() != NODE_KIND_OUTPUT)
        .unwrap()
        .0;
    let master_node_id = *project
        .master_fx
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|(_, n)| n.kind.as_str() != NODE_KIND_OUTPUT)
        .unwrap()
        .0;
    let master_param_key = project
        .master_fx
        .as_ref()
        .unwrap()
        .nodes
        .get(&master_node_id)
        .unwrap()
        .params
        .keys()
        .next()
        .unwrap()
        .clone();
    let bus_param_key = first_bus
        .fx_chain
        .nodes
        .get(&first_bus_node_id)
        .unwrap()
        .params
        .keys()
        .next()
        .unwrap()
        .clone();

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

#[test]
fn physical_modeling_pluck_wind_and_spatial_mastering_fx_pass_gate() {
    let sr_hz = 48_000.0;
    let sr = SampleRate::new(48_000).unwrap();

    let mut pluck_dry = SynthPluck::new(
        SynthPluckParams {
            damping: 0.25,
            brightness: 0.75,
            decay_factor: 0.992,
            pick_position: 0.3,
            body_resonance: 0.0,
            inharmonicity: 0.0,
            mute_amount: 0.0,
            stereo_spread: 0.5,
            gain: 0.8,
        },
        sr_hz,
        RenderSeed::new(7701),
        1,
    );
    let mut pluck_muted = SynthPluck::new(
        SynthPluckParams {
            damping: 0.25,
            brightness: 0.75,
            decay_factor: 0.992,
            pick_position: 0.3,
            body_resonance: 0.7,
            inharmonicity: 0.6,
            mute_amount: 0.85,
            stereo_spread: 0.9,
            gain: 0.8,
        },
        sr_hz,
        RenderSeed::new(7701),
        1,
    );
    pluck_dry.note_on(60, 110, NoteSource::Sequence);
    pluck_muted.note_on(60, 110, NoteSource::Sequence);
    let mut dry_tail = 0.0_f64;
    let mut muted_tail = 0.0_f64;
    let mut out_l_a = [0.0_f64; BLOCK_FRAMES];
    let mut out_r_a = [0.0_f64; BLOCK_FRAMES];
    let mut out_l_b = [0.0_f64; BLOCK_FRAMES];
    let mut out_r_b = [0.0_f64; BLOCK_FRAMES];
    for blk in 0..200 {
        pluck_dry.render_range(&mut out_l_a, &mut out_r_a, 0, BLOCK_FRAMES);
        pluck_muted.render_range(&mut out_l_b, &mut out_r_b, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            assert!(out_l_a[i].is_finite() && out_r_a[i].is_finite());
            assert!(out_l_b[i].is_finite() && out_r_b[i].is_finite());
            if blk >= 80 {
                dry_tail += out_l_a[i] * out_l_a[i] + out_r_a[i] * out_r_a[i];
                muted_tail += out_l_b[i] * out_l_b[i] + out_r_b[i] * out_r_b[i];
            }
        }
    }
    assert!(dry_tail > muted_tail * 2.0);

    let mut wind = SynthWind::new(
        SynthWindParams {
            breath_pressure: 0.65,
            blow_noise: 0.12,
            reed_stiffness: 0.55,
            bore_damping: 0.3,
            vibrato_rate_hz: 5.0,
            vibrato_depth_cents: 12.0,
            attack_ms: 25.0,
            release_ms: 120.0,
            gain: 0.7,
        },
        sr_hz,
        RenderSeed::new(7702),
        2,
    );
    wind.note_on(69, 100, NoteSource::Sequence);
    let mut wind_energy = 0.0_f64;
    let mut wind_tail_peak = 0.0_f64;
    for blk in 0..250 {
        if blk == 100 {
            wind.note_off(69, NoteSource::Sequence);
        }
        wind.render_range(&mut out_l_a, &mut out_r_a, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            assert!(out_l_a[i].is_finite() && out_r_a[i].is_finite());
            if (20..95).contains(&blk) {
                wind_energy += out_l_a[i] * out_l_a[i] + out_r_a[i] * out_r_a[i];
            }
            if blk >= 230 {
                wind_tail_peak = wind_tail_peak.max(out_l_a[i].abs()).max(out_r_a[i].abs());
            }
        }
    }
    assert!(wind_energy > 1.0);
    assert!(wind_tail_peak < 1e-2);

    let mut chorus = StereoChorus::new(
        StereoChorusParams {
            rate_hz: 1.2,
            depth_ms: 4.0,
            delay_ms: 10.0,
            feedback: 0.25,
            stereo_width: 1.0,
            mix: 0.5,
        },
        sr_hz,
    );
    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    let mut lr_diff = 0.0_f64;
    for blk in 0..100 {
        for i in 0..BLOCK_FRAMES {
            let t = (blk * BLOCK_FRAMES + i) as f64 / sr_hz;
            let s = 0.4 * (TAU * 440.0 * t).sin();
            in_l[i] = s;
            in_r[i] = s;
        }
        chorus.process_range(&in_l, &in_r, &mut out_l_a, &mut out_r_a, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            assert!(out_l_a[i].is_finite() && out_r_a[i].is_finite());
            if blk > 20 {
                lr_diff = lr_diff.max((out_l_a[i] - out_r_a[i]).abs());
            }
        }
    }
    assert!(lr_diff > 0.02);

    let mut imager_mono = StereoImager::new(
        StereoImagerParams {
            width: 0.0,
            mono_bass_hz: 120.0,
            balance: 0.0,
            output_gain_db: 0.0,
        },
        sr_hz,
    );
    let mut side_err = 0.0_f64;
    for blk in 0..40 {
        for i in 0..BLOCK_FRAMES {
            let t = (blk * BLOCK_FRAMES + i) as f64 / sr_hz;
            in_l[i] = 0.4 * (TAU * 500.0 * t).sin();
            in_r[i] = -0.2 * (TAU * 500.0 * t).sin();
        }
        imager_mono.process_range(&in_l, &in_r, &mut out_l_a, &mut out_r_a, 0, BLOCK_FRAMES);
        if blk > 10 {
            for i in 0..BLOCK_FRAMES {
                side_err = side_err.max((out_l_a[i] - out_r_a[i]).abs());
            }
        }
    }
    assert!(side_err < 1e-4);

    let mut rev_low = Reverb::new(
        ReverbParams {
            room_size: 0.65,
            damping: 0.35,
            pre_delay_ms: 5.0,
            low_cut_hz: 20.0,
            width: 0.8,
            mix: 1.0,
        },
        sr_hz,
    );
    let mut rev_cut = Reverb::new(
        ReverbParams {
            room_size: 0.65,
            damping: 0.35,
            pre_delay_ms: 5.0,
            low_cut_hz: 400.0,
            width: 0.8,
            mix: 1.0,
        },
        sr_hz,
    );
    let mut rev_low_e = 0.0_f64;
    let mut rev_cut_e = 0.0_f64;
    for blk in 0..120 {
        for i in 0..BLOCK_FRAMES {
            let t = (blk * BLOCK_FRAMES + i) as f64 / sr_hz;
            let s = 0.4 * (TAU * 70.0 * t).sin();
            in_l[i] = s;
            in_r[i] = s;
        }
        rev_low.process_range(&in_l, &in_r, &mut out_l_a, &mut out_r_a, 0, BLOCK_FRAMES);
        rev_cut.process_range(&in_l, &in_r, &mut out_l_b, &mut out_r_b, 0, BLOCK_FRAMES);
        if blk >= 20 {
            for i in 0..BLOCK_FRAMES {
                rev_low_e += out_l_a[i] * out_l_a[i] + out_r_a[i] * out_r_a[i];
                rev_cut_e += out_l_b[i] * out_l_b[i] + out_r_b[i] * out_r_b[i];
            }
        }
    }
    assert!(rev_low_e > rev_cut_e * 2.5);

    let base = build_demo_project().unwrap();
    let mut project = (*base).clone();
    let _ = add_wind_track(&mut project);
    let registry = DspNodeRegistry::new();
    let project = Arc::new(project);
    let end_frame = SampleFrame::new(96_000);
    let seed = RenderSeed::new(0x77_0001);
    let detailed = OfflineRenderer::render_buffer_detailed(
        &project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
    )
    .unwrap();
    let verdict = AcousticGatePolicy::clean_mix().evaluate(&detailed.report);
    assert!(verdict.passed(), "findings: {:?}", verdict.findings);

    let mut plan = CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap();
    let first_track = project.tracks.values().next().unwrap();
    let first_send_id = *first_track.sends.keys().next().unwrap();
    assert!(plan.set_track_send_gain(first_track.id, first_send_id, -3.0, true));
    assert!(plan.set_node_float_param(
        PatchNodeId::new(8001),
        param_key_hash("vibrato_depth_cents"),
        18.0
    ));
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut blk = BlockOutput::zeroed();
    for _ in 0..16 {
        kernel.process_block(&mut plan, true, &[], &mut blk);
        for s in blk.left.iter().chain(blk.right.iter()) {
            assert!(s.is_finite());
        }
    }
}

#[test]
fn extended_acoustic_features_yin_spectral_envelope_and_detailed_offline_render() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = 48_000.0;
    let frames = 48_000;

    let make_sine = |freq: f64| -> Vec<f32> {
        (0..frames)
            .map(|i| (0.45 * (TAU * freq * (i as f64) / sr_hz).sin()) as f32)
            .collect()
    };

    let s150 = make_sine(150.0);
    let s440 = make_sine(440.0);
    let s880 = make_sine(880.0);
    let s6000 = make_sine(6000.0);

    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x79_0001));
    let noise: Vec<f32> = (0..frames)
        .map(|_| (0.3 * rng.next_f64_bipolar()) as f32)
        .collect();

    let rep_150 = analyze_stereo_slices_detailed(&s150, &s150, sr);
    let rep_440 = analyze_stereo_slices_detailed(&s440, &s440, sr);
    let rep_880 = analyze_stereo_slices_detailed(&s880, &s880, sr);
    let rep_6000 = analyze_stereo_slices_detailed(&s6000, &s6000, sr);
    let rep_noise = analyze_stereo_slices_detailed(&noise, &noise, sr);

    let f150 = rep_150.acoustic_features.unwrap();
    let f440 = rep_440.acoustic_features.unwrap();
    let f880 = rep_880.acoustic_features.unwrap();
    let f6000 = rep_6000.acoustic_features.unwrap();
    let fnoise = rep_noise.acoustic_features.unwrap();

    let pitch_440 = f440.pitch_estimate.fundamental_hz.unwrap();
    let pitch_880 = f880.pitch_estimate.fundamental_hz.unwrap();
    assert!(
        (pitch_440 - 440.0).abs() / 440.0 < 0.01,
        "440 Hz YIN pitch error: {pitch_440}"
    );
    assert!(
        (pitch_880 - 880.0).abs() / 880.0 < 0.01,
        "880 Hz YIN pitch error: {pitch_880}"
    );
    assert!(f440.pitch_estimate.confidence > 0.7);
    assert!(f440.pitch_estimate.voiced_ratio > 0.7);

    assert!(f150.spectral_centroid_hz < f440.spectral_centroid_hz);
    assert!(f440.spectral_centroid_hz < f880.spectral_centroid_hz);
    assert!(f880.spectral_centroid_hz < f6000.spectral_centroid_hz);
    assert!(f150.spectral_rolloff_85_hz < f6000.spectral_rolloff_85_hz);
    assert!(f440.spectral_rolloff_85_hz <= f440.spectral_rolloff_95_hz + 1e-6);
    assert!(fnoise.spectral_flatness > f440.spectral_flatness + 0.3);

    let mut percussive = vec![0.0_f32; frames];
    let mut slow_pad = vec![0.0_f32; frames];
    for i in 0..frames {
        let t = (i as f64) / sr_hz;
        let osc = (TAU * 330.0 * t).sin();
        let env_perc = (-t / 0.04).exp();
        let env_pad = (t / 0.4).min(1.0);
        percussive[i] = (0.8 * env_perc * osc) as f32;
        slow_pad[i] = (0.4 * env_pad * osc) as f32;
    }
    let f_perc = analyze_stereo_slices_detailed(&percussive, &percussive, sr)
        .acoustic_features
        .unwrap();
    let f_pad = analyze_stereo_slices_detailed(&slow_pad, &slow_pad, sr)
        .acoustic_features
        .unwrap();
    assert!(f_perc.envelope_profile.attack_time_ms < f_pad.envelope_profile.attack_time_ms);
    assert!(f_perc.envelope_profile.crest_factor_db > f_pad.envelope_profile.crest_factor_db);
    for &v in &f_perc.envelope_profile.envelope_rms_curve {
        assert!(v.is_finite() && (0.0..=1.0001).contains(&v));
    }

    let rep_440_repeat = analyze_stereo_slices_detailed(&s440, &s440, sr);
    assert_eq!(rep_440, rep_440_repeat);

    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let tmp_dir = env::temp_dir().join(format!("unbound_daw_e3_tel_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();
    let wav_path = tmp_dir.join("e3_detailed.wav");

    let wav_report = OfflineRenderer::render_to_wav_detailed(
        &project,
        OfflineRenderConfig {
            sample_rate: sr,
            seed: RenderSeed::new(0x79_0002),
            start: SampleFrame::ZERO,
            end: SampleFrame::new(48_000),
            format: WavFormat::Float32,
        },
        &wav_path,
        &registry,
    )
    .unwrap();
    assert!(wav_report.acoustic_features.is_some());
    assert_eq!(wav_report.sample_rate_hz, 48_000);

    let (read_sr, rl, rr) = read_wav_stereo(&wav_path).unwrap();
    assert_eq!(read_sr, sr);
    let disk_report = analyze_stereo_slices_detailed(&rl, &rr, sr);
    assert_eq!(wav_report, disk_report);

    let _ = fs::remove_dir_all(&tmp_dir);
}
