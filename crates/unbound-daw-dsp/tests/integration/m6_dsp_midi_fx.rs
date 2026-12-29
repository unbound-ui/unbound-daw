use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::midi_fx::{
    ArpMode, ArpeggiatorParams, ChordPreset, ChordTriggerParams, MidiFxParams, MidiFxSlot,
    MidiFxSlotId, NoteRepeatParams, PitchClass, ScaleQuantizerParams, ScaleSnapMode, ScaleType,
    StrumDirection, SyncRate, TrackMidiFxRack, VelocityCurveMode, VelocityCurveParams,
};
use unbound_daw_dsp::midi_fx::{
    AbsoluteMidiFxEvent, MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind, MidiFxRackEngine,
    MidiFxTransportContext,
};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn run_realtime_128_loop(
    engine: &mut MidiFxRackEngine,
    total_frames: u64,
    ctx: MidiFxTransportContext,
    input: &[AbsoluteMidiFxEvent],
) -> Vec<AbsoluteMidiFxEvent> {
    let mut sorted = input.to_vec();
    sorted.sort_by_key(|e| (e.frame, e.kind, e.pitch));
    let mut out = Vec::new();
    let mut block_in = MidiFxEventBuffer::new();
    let mut block_out = MidiFxEventBuffer::new();
    let mut cursor = 0;
    let mut start = 0_u64;

    while start < total_frames {
        let block_frames = (total_frames - start).min(BLOCK_FRAMES as u64) as usize;
        let end = start + block_frames as u64;
        block_in.clear();
        while cursor < sorted.len() && sorted[cursor].frame < end {
            let ev = sorted[cursor];
            if ev.frame >= start {
                let _ = block_in.push(MidiFxEvent {
                    frame_offset: (ev.frame - start) as u32,
                    kind: ev.kind,
                    pitch: ev.pitch,
                    velocity: ev.velocity,
                });
            }
            cursor += 1;
        }
        engine.process_block(
            start,
            block_frames,
            ctx,
            block_in.as_slice(),
            &mut block_out,
        );
        for &ev in block_out.as_slice() {
            out.push(AbsoluteMidiFxEvent {
                frame: start + u64::from(ev.frame_offset),
                kind: ev.kind,
                pitch: ev.pitch,
                velocity: ev.velocity,
            });
        }
        start = end;
    }
    out
}

fn assert_zero_hanging_notes(events: &[AbsoluteMidiFxEvent]) {
    let mut active = [0_i32; 128];
    for ev in events {
        let idx = usize::from(ev.pitch);
        match ev.kind {
            MidiFxEventKind::NoteOn => active[idx] += 1,
            MidiFxEventKind::NoteOff => active[idx] -= 1,
        }
        assert!(active[idx] >= 0, "unexpected NoteOff without NoteOn");
    }
    for (pitch, count) in active.iter().enumerate() {
        assert_eq!(*count, 0, "hanging note detected on pitch {pitch}");
    }
}

fn build_full_five_slot_rack() -> TrackMidiFxRack {
    TrackMidiFxRack {
        bypass: false,
        slots: vec![
            MidiFxSlot::new(
                MidiFxSlotId::new(1),
                MidiFxParams::ChordTrigger(ChordTriggerParams {
                    preset: ChordPreset::MajorTriad,
                    custom_offsets: vec![0, 4, 7],
                    inversion: 1,
                    strum_frames: 60,
                    strum_direction: StrumDirection::Alternate,
                    velocity_decay: 0.1,
                }),
            ),
            MidiFxSlot::new(
                MidiFxSlotId::new(2),
                MidiFxParams::Arpeggiator(ArpeggiatorParams {
                    mode: ArpMode::UpDown,
                    octaves: 2,
                    rate: SyncRate::Sixteenth,
                    gate: 0.7,
                    hold: false,
                    swing: 0.12,
                }),
            ),
            MidiFxSlot::new(
                MidiFxSlotId::new(3),
                MidiFxParams::ScaleQuantizer(ScaleQuantizerParams {
                    root: PitchClass::C,
                    scale: ScaleType::Major,
                    snap_mode: ScaleSnapMode::Nearest,
                }),
            ),
            MidiFxSlot::new(
                MidiFxSlotId::new(4),
                MidiFxParams::NoteRepeat(NoteRepeatParams {
                    rate: SyncRate::ThirtySecond,
                    triplet: false,
                    gate: 0.5,
                    velocity_slope: -0.2,
                    max_repeats: 2,
                }),
            ),
            MidiFxSlot::new(
                MidiFxSlotId::new(5),
                MidiFxParams::VelocityCurve(VelocityCurveParams {
                    mode: VelocityCurveMode::SCurve,
                    curve_amount: 0.4,
                    fixed_velocity: 100,
                    in_min: 1,
                    in_max: 127,
                    out_min: 20,
                    out_max: 120,
                    randomize_amount: 0.15,
                }),
            ),
        ],
    }
}

#[test]
fn midi_fx_realtime_zero_heap_alloc_for_all_five_effects_and_full_chain() {
    let ctx = MidiFxTransportContext::new(48_000, 120_000);
    let seed = RenderSeed::new(0x5EED_CAFE_1234);

    let single_racks = [
        TrackMidiFxRack {
            bypass: false,
            slots: vec![MidiFxSlot::new(
                MidiFxSlotId::new(1),
                MidiFxParams::Arpeggiator(ArpeggiatorParams {
                    mode: ArpMode::Random,
                    octaves: 2,
                    rate: SyncRate::Sixteenth,
                    gate: 0.65,
                    hold: false,
                    swing: 0.1,
                }),
            )],
        },
        TrackMidiFxRack {
            bypass: false,
            slots: vec![MidiFxSlot::new(
                MidiFxSlotId::new(2),
                MidiFxParams::ChordTrigger(ChordTriggerParams {
                    preset: ChordPreset::MajorSeventh,
                    custom_offsets: vec![0, 4, 7, 11],
                    inversion: 1,
                    strum_frames: 150,
                    strum_direction: StrumDirection::Up,
                    velocity_decay: 0.15,
                }),
            )],
        },
        TrackMidiFxRack {
            bypass: false,
            slots: vec![MidiFxSlot::new(
                MidiFxSlotId::new(3),
                MidiFxParams::ScaleQuantizer(ScaleQuantizerParams {
                    root: PitchClass::C,
                    scale: ScaleType::Major,
                    snap_mode: ScaleSnapMode::Nearest,
                }),
            )],
        },
        TrackMidiFxRack {
            bypass: false,
            slots: vec![MidiFxSlot::new(
                MidiFxSlotId::new(4),
                MidiFxParams::NoteRepeat(NoteRepeatParams {
                    rate: SyncRate::Sixteenth,
                    triplet: true,
                    gate: 0.6,
                    velocity_slope: -0.25,
                    max_repeats: 4,
                }),
            )],
        },
        TrackMidiFxRack {
            bypass: false,
            slots: vec![MidiFxSlot::new(
                MidiFxSlotId::new(5),
                MidiFxParams::VelocityCurve(VelocityCurveParams {
                    mode: VelocityCurveMode::Exponential,
                    curve_amount: 0.5,
                    fixed_velocity: 96,
                    in_min: 1,
                    in_max: 127,
                    out_min: 15,
                    out_max: 122,
                    randomize_amount: 0.2,
                }),
            )],
        },
        build_full_five_slot_rack(),
    ];

    for rack in &single_racks {
        let mut engine = MidiFxRackEngine::from_rack(rack, seed).unwrap();
        let mut in_buf = MidiFxEventBuffer::new();
        let mut out_buf = MidiFxEventBuffer::new();
        let mut total_note_ons = 0_usize;
        let mut total_note_offs = 0_usize;

        assert_no_alloc(|| {
            for block_idx in 0..160_u64 {
                let start = block_idx * BLOCK_FRAMES as u64;
                in_buf.clear();
                if block_idx == 0 {
                    let _ = in_buf.push(MidiFxEvent::note_on(0, 60, 100));
                    let _ = in_buf.push(MidiFxEvent::note_on(16, 62, 90));
                }
                if block_idx == 100 {
                    let _ = in_buf.push(MidiFxEvent::note_off(0, 60, 0));
                    let _ = in_buf.push(MidiFxEvent::note_off(16, 62, 0));
                }
                engine.process_block(start, BLOCK_FRAMES, ctx, in_buf.as_slice(), &mut out_buf);
                for ev in out_buf.as_slice() {
                    match ev.kind {
                        MidiFxEventKind::NoteOn => total_note_ons += 1,
                        MidiFxEventKind::NoteOff => total_note_offs += 1,
                    }
                }
            }
        });

        assert!(total_note_ons > 0);
        assert_eq!(total_note_ons, total_note_offs);
    }
}

#[test]
fn midi_fx_realtime_128_and_offline_full_span_are_100_percent_identical() {
    let ctx = MidiFxTransportContext::new(48_000, 128_000);
    let seed = RenderSeed::new(0xA1B2_C3D4_E5F6_0718);
    let rack = build_full_five_slot_rack();
    let total_frames = 36_000_u64;

    let input = vec![
        AbsoluteMidiFxEvent::note_on(0, 60, 100),
        AbsoluteMidiFxEvent::note_on(400, 63, 88),
        AbsoluteMidiFxEvent::note_off(18_000, 60, 0),
        AbsoluteMidiFxEvent::note_off(19_200, 63, 0),
    ];

    let mut rt_engine = MidiFxRackEngine::from_rack(&rack, seed).unwrap();
    let rt_events = run_realtime_128_loop(&mut rt_engine, total_frames, ctx, &input);

    let mut offline_engine = MidiFxRackEngine::from_rack(&rack, seed).unwrap();
    let offline_events = offline_engine
        .process_offline(total_frames, ctx, &input)
        .unwrap();

    assert!(!rt_events.is_empty());
    assert_eq!(rt_events, offline_events);
    assert_zero_hanging_notes(&rt_events);
}

#[test]
fn midi_fx_scale_quantizer_drop_and_snap_preserve_clean_note_off_pairing() {
    let ctx = MidiFxTransportContext::new(48_000, 120_000);
    let seed = RenderSeed::new(42);
    let input = vec![
        AbsoluteMidiFxEvent::note_on(0, 60, 100),
        AbsoluteMidiFxEvent::note_on(10, 61, 100),
        AbsoluteMidiFxEvent::note_off(500, 60, 0),
        AbsoluteMidiFxEvent::note_off(600, 61, 0),
    ];

    let drop_rack = TrackMidiFxRack {
        bypass: false,
        slots: vec![MidiFxSlot::new(
            MidiFxSlotId::new(1),
            MidiFxParams::ScaleQuantizer(ScaleQuantizerParams {
                root: PitchClass::C,
                scale: ScaleType::Major,
                snap_mode: ScaleSnapMode::DropOutOfScale,
            }),
        )],
    };
    let mut drop_engine = MidiFxRackEngine::from_rack(&drop_rack, seed).unwrap();
    let dropped = drop_engine.process_offline(2_000, ctx, &input).unwrap();
    assert_eq!(dropped.len(), 2);
    assert_eq!(dropped[0].pitch, 60);
    assert_eq!(dropped[1].pitch, 60);
    assert_zero_hanging_notes(&dropped);

    let snap_rack = TrackMidiFxRack {
        bypass: false,
        slots: vec![MidiFxSlot::new(
            MidiFxSlotId::new(1),
            MidiFxParams::ScaleQuantizer(ScaleQuantizerParams {
                root: PitchClass::C,
                scale: ScaleType::Major,
                snap_mode: ScaleSnapMode::SnapDown,
            }),
        )],
    };
    let mut snap_engine = MidiFxRackEngine::from_rack(&snap_rack, seed).unwrap();
    let snapped = snap_engine.process_offline(2_000, ctx, &input).unwrap();
    assert!(snapped.iter().all(|e| e.pitch == 60));
    let on_count = snapped
        .iter()
        .filter(|e| e.kind == MidiFxEventKind::NoteOn)
        .count();
    let off_count = snapped
        .iter()
        .filter(|e| e.kind == MidiFxEventKind::NoteOff)
        .count();
    assert_eq!(on_count, 2);
    assert_eq!(off_count, 1);
}

#[test]
fn midi_fx_rack_bypass_passes_input_through_unchanged() {
    let ctx = MidiFxTransportContext::new(48_000, 120_000);
    let seed = RenderSeed::new(7);
    let mut rack = build_full_five_slot_rack();
    rack.bypass = true;

    let input = vec![
        AbsoluteMidiFxEvent::note_on(12, 61, 80),
        AbsoluteMidiFxEvent::note_off(240, 61, 0),
    ];
    let mut engine = MidiFxRackEngine::from_rack(&rack, seed).unwrap();
    let output = engine.process_offline(1_024, ctx, &input).unwrap();
    assert_eq!(output, input);
}
