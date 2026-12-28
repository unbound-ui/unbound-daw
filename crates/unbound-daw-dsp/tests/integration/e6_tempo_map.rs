use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::tempo_map::{
    TempoCurve, TempoMap, TempoMapError, TempoPoint, TimeSignaturePoint,
};
use unbound_daw_core::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, PPQ, RoundingMode, SampleFrame, SampleRate, Tick,
    TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_POLY, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderKernel, RenderSeed,
    TempoIntegrator,
};

fn ts(num: u8, unit: BeatUnit) -> TimeSignature {
    TimeSignature::new(num, unit).unwrap()
}

fn bpm(milli: u32) -> BpmMilli {
    BpmMilli::new(milli).unwrap()
}

#[test]
fn tempo_integrator_monotonicity_invertibility_and_constant_parity() {
    let sr = SampleRate::new(48_000).unwrap();
    let tb = Timebase::new(bpm(128_500), ts(4, BeatUnit::Quarter));
    let const_map = TempoMap::constant(tb);
    let const_integrator = TempoIntegrator::compile(const_map, sr).unwrap();
    assert!(const_integrator.is_constant());

    for tick_val in [0_u64, 1, 240, 480, 960, 1920, 3840, 15_360, 76_800] {
        let tick = Tick::new(tick_val);
        for rounding in [
            RoundingMode::Floor,
            RoundingMode::Nearest,
            RoundingMode::Ceil,
        ] {
            let expected = tb.tick_to_sample(tick, sr, rounding).unwrap();
            let actual = const_integrator.tick_to_sample(tick, rounding).unwrap();
            assert_eq!(actual, expected);
        }
    }

    let var_map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: bpm(100_000),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 4),
                bpm_milli: bpm(160_000),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 8),
                bpm_milli: bpm(140_000),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 12),
                bpm_milli: bpm(90_000),
                curve: TempoCurve::Step,
            },
        ],
        vec![TimeSignaturePoint {
            tick: Tick::ZERO,
            time_signature: ts(4, BeatUnit::Quarter),
        }],
    )
    .unwrap();
    let integrator = TempoIntegrator::compile(var_map, sr).unwrap();
    assert!(!integrator.is_constant());

    let mut prev_sample = -1.0_f64;
    for step in 0..=320 {
        let beat = (step as f64) * 0.05;
        let sample = integrator.beat_to_sample(beat);
        assert!(sample > prev_sample);
        prev_sample = sample;

        let recovered_beat = integrator.sample_to_beat(sample);
        assert!((recovered_beat - beat).abs() < 1e-7);
    }

    let mut prev_frame = 0_u64;
    for tick_val in (0..=PPQ * 16).step_by(120) {
        let tick = Tick::new(tick_val);
        let frame = integrator
            .tick_to_sample(tick, RoundingMode::Nearest)
            .unwrap();
        if tick_val > 0 {
            assert!(frame.get() > prev_frame);
        }
        prev_frame = frame.get();
        let back_tick = integrator
            .sample_to_tick(frame, RoundingMode::Nearest)
            .unwrap();
        assert!(back_tick.get().abs_diff(tick_val) <= 1);
    }
}

#[test]
fn multi_time_signature_bar_alignment_and_validation() {
    let sr = SampleRate::new(48_000).unwrap();
    let ts_4_4 = ts(4, BeatUnit::Quarter);
    let ts_3_4 = ts(3, BeatUnit::Quarter);
    let ts_6_8 = ts(6, BeatUnit::Eighth);
    let ts_5_4 = ts(5, BeatUnit::Quarter);

    let bar_3_tick = ts_4_4.ticks_per_bar() * 2;
    let bar_5_tick = bar_3_tick + ts_3_4.ticks_per_bar() * 2;
    let bar_7_tick = bar_5_tick + ts_6_8.ticks_per_bar() * 2;

    let map = TempoMap::new(
        vec![TempoPoint {
            tick: Tick::ZERO,
            bpm_milli: bpm(120_000),
            curve: TempoCurve::Step,
        }],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar_3_tick),
                time_signature: ts_3_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar_5_tick),
                time_signature: ts_6_8,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar_7_tick),
                time_signature: ts_5_4,
            },
        ],
    )
    .unwrap();

    let integrator = TempoIntegrator::compile(map, sr).unwrap();
    for tick_val in [
        0,
        PPQ,
        bar_3_tick,
        bar_3_tick + PPQ * 2,
        bar_5_tick,
        bar_5_tick + 480 * 5,
        bar_7_tick,
        bar_7_tick + PPQ * 4 + 240,
    ] {
        let tick = Tick::new(tick_val);
        let bbt = integrator.tick_to_bar_beat_tick(tick);
        let roundtrip = integrator.bar_beat_tick_to_tick(bbt).unwrap();
        assert_eq!(roundtrip, tick);
    }
    assert_eq!(
        integrator.tick_to_bar_beat_tick(Tick::new(bar_7_tick)),
        BarBeatTick {
            bar: 7,
            beat: 1,
            tick: 0
        }
    );

    let unaligned = TempoMap::new(
        vec![TempoPoint {
            tick: Tick::ZERO,
            bpm_milli: bpm(120_000),
            curve: TempoCurve::Step,
        }],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(PPQ * 3),
                time_signature: ts_3_4,
            },
        ],
    );
    assert!(matches!(
        unaligned,
        Err(TempoMapError::UnalignedTimeSignatureChange(_))
    ));
}

#[test]
fn variable_tempo_step_and_linear_render_is_deterministic_and_parity_exact() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(99);
    let timebase = Timebase::new(bpm(100_000), ts(4, BeatUnit::Quarter));
    let mut project = Project::new(
        NonEmptyString::new("Variable Tempo MIDI").unwrap(),
        timebase,
    );
    project.tempo_map = Some(
        TempoMap::new(
            vec![
                TempoPoint {
                    tick: Tick::ZERO,
                    bpm_milli: bpm(100_000),
                    curve: TempoCurve::Linear,
                },
                TempoPoint {
                    tick: Tick::new(PPQ * 2),
                    bpm_milli: bpm(150_000),
                    curve: TempoCurve::Step,
                },
                TempoPoint {
                    tick: Tick::new(PPQ * 4),
                    bpm_milli: bpm(90_000),
                    curve: TempoCurve::Step,
                },
            ],
            vec![TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts(4, BeatUnit::Quarter),
            }],
        )
        .unwrap(),
    );

    let synth_id = project.id_allocator.allocate_patch_node().unwrap();
    let out_id = project.id_allocator.allocate_patch_node().unwrap();
    let edge_id = project.id_allocator.allocate_patch_edge().unwrap();
    let mut synth_params = BTreeMap::new();
    synth_params.insert(
        ParamKey::new("gain").unwrap(),
        ParamValue::Float(FiniteF64::new(0.4).unwrap()),
    );
    let mut nodes = BTreeMap::new();
    nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_POLY).unwrap(),
            params: synth_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    nodes.insert(
        out_id,
        PatchNode {
            id: out_id,
            kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut edges = BTreeMap::new();
    edges.insert(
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
    let mut notes = BTreeMap::new();
    for beat in 0..4_u64 {
        let note_id = project.id_allocator.allocate_note().unwrap();
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                pitch: MidiPitch::new(60 + (beat as u8) * 2).unwrap(),
                velocity: MidiVelocity::new(100).unwrap(),
                start_offset: Tick::new(beat * PPQ),
                duration: TickDuration::new(PPQ / 2).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Ramp Notes").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(PPQ * 4).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );
    let track_id = project.id_allocator.allocate_track().unwrap();
    project.tracks.insert(
        track_id,
        Track {
            freeze_state: Default::default(),
            id: track_id,
            name: NonEmptyString::new("Synth").unwrap(),
            color_index: 1,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            mute: false,
            solo: false,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            patch: PatchGraph {
                nodes,
                edges,
                output_node: out_id,
                extra_fields: BTreeMap::new(),
            },
            clips,
            audio_clips: BTreeMap::new(),
            record_arm: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let project = Arc::new(project);
    let total_frames = BLOCK_FRAMES * 128;
    let offline_a = OfflineRenderer::render_buffer(
        &project,
        sr,
        seed,
        SampleFrame::new(0),
        SampleFrame::new(total_frames as u64),
        &registry,
    )
    .unwrap();
    let offline_b = OfflineRenderer::render_buffer(
        &project,
        sr,
        seed,
        SampleFrame::new(0),
        SampleFrame::new(total_frames as u64),
        &registry,
    )
    .unwrap();

    let mut plan = CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::new(0));
    let mut block = BlockOutput::zeroed();
    let mut rt_l = Vec::with_capacity(total_frames);
    let mut rt_r = Vec::with_capacity(total_frames);
    for _ in 0..128 {
        kernel.process_block(&mut plan, true, &[], &mut block);
        rt_l.extend_from_slice(&block.left);
        rt_r.extend_from_slice(&block.right);
    }

    assert!(offline_a.report.peak_dbfs > -40.0);
    for i in 0..total_frames {
        assert_eq!(offline_a.left[i].to_bits(), offline_b.left[i].to_bits());
        assert_eq!(offline_a.right[i].to_bits(), offline_b.right[i].to_bits());
        assert_eq!((offline_a.left[i] - rt_l[i]).abs(), 0.0);
        assert_eq!((offline_a.right[i] - rt_r[i]).abs(), 0.0);
    }
}
