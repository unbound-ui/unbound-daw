use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::algorithmic_polyrhythm_model::AlgorithmicPolyrhythmStudioState;
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::polyrhythm_midi_gen_dsp::{
    FixedEventBlock, MidiEventKind, PolyrhythmMidiGenProcessor, PolyrhythmTelemetryFrame,
    TransportState, render_offline_events,
};
use unbound_daw_dsp::polyrhythm_studio_adapter::compile_dsp_snapshot_from_core_state;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_tempo_map(bpm_milli: u32) -> TempoMap {
    TempoMap::constant(Timebase::new(
        BpmMilli::new(bpm_milli).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    ))
}

#[test]
fn compile_core_state_to_dsp_snapshot_and_zero_alloc_rt_drive() {
    let state = AlgorithmicPolyrhythmStudioState::default();
    let tempo_map = make_tempo_map(124_000);
    let snapshot =
        compile_dsp_snapshot_from_core_state(&state, &tempo_map, 124.0, 1).expect("compile dsp");
    assert_eq!(snapshot.revision, 1);

    let mut processor =
        PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(state.master_seed));
    let mut events = FixedEventBlock::new();

    let (total_note_on, last_telemetry) = assert_no_alloc(|| {
        processor.load_snapshot(snapshot);
        processor.set_transport(
            TransportState {
                is_playing: true,
                bpm: 124.0,
                position_frames: 0,
                loop_enabled: false,
                loop_start_frames: 0,
                loop_end_frames: 0,
            },
            &mut events,
        );

        let mut note_ons = 0usize;
        let mut last = PolyrhythmTelemetryFrame::default();
        for _ in 0..96 {
            last = processor.process_block(BLOCK_FRAMES, &mut events);
            for ev in events.as_slice() {
                if ev.kind == MidiEventKind::NoteOn {
                    note_ons += 1;
                }
            }
        }
        processor.stop_and_flush(&mut events);
        (note_ons, last)
    });

    assert!(total_note_on > 0, "expected real-time note triggers");
    assert!(last_telemetry.total_notes_triggered > 0);
    assert_eq!(processor.active_voice_count(), 0);
}

#[test]
fn realtime_vs_offline_midi_event_parity() {
    let state = AlgorithmicPolyrhythmStudioState::default();
    let tempo_map = make_tempo_map(120_000);
    let snapshot =
        compile_dsp_snapshot_from_core_state(&state, &tempo_map, 120.0, 7).expect("compile dsp");

    let seed = RenderSeed::new(state.master_seed);
    let total_blocks = 64u64;
    let total_frames = total_blocks * (BLOCK_FRAMES as u64);
    let offline = render_offline_events(&snapshot, 48_000.0, seed, total_frames);
    assert!(!offline.is_empty());

    let mut processor = PolyrhythmMidiGenProcessor::new(48_000.0, seed);
    processor.load_snapshot(snapshot);
    let mut events = FixedEventBlock::new();
    processor.set_transport(
        TransportState {
            is_playing: true,
            bpm: 120.0,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut events,
    );

    let mut rt_collected = Vec::new();
    for block_idx in 0..total_blocks {
        let base_frame = block_idx * (BLOCK_FRAMES as u64);
        let _ = processor.process_block(BLOCK_FRAMES, &mut events);
        for ev in events.as_slice() {
            rt_collected.push((
                base_frame + u64::from(ev.sample_offset),
                ev.kind,
                ev.lane_index,
                ev.pitch,
                ev.velocity,
            ));
        }
    }

    let offline_tuples: Vec<_> = offline
        .iter()
        .map(|ev| (ev.abs_frame, ev.kind, ev.lane_index, ev.pitch, ev.velocity))
        .collect();

    assert_eq!(rt_collected.len(), offline_tuples.len());
    assert_eq!(rt_collected, offline_tuples);
}
