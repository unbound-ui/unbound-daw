use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    BridgeConfig, EngineCommand, MidiChannelFilter, MidiDrainStats, MidiInputEvent, MidiInputRoute,
    create_audio_bridge, create_midi_input_queue,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MidiPitch, MidiVelocity};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    BlockOutput, CompiledRenderPlan, DspNodeRegistry, RenderSeed, build_demo_project,
};

#[test]
fn midi_short_bytes_decoding_boundaries_and_note_on_vel_zero_normalization() {
    assert_eq!(
        MidiInputEvent::from_short_bytes([0x92, 60, 100], 12),
        Some(MidiInputEvent::NoteOn {
            channel: 2,
            pitch: MidiPitch::new(60).unwrap(),
            velocity: MidiVelocity::new(100).unwrap(),
            sample_offset: 12,
        })
    );

    assert_eq!(
        MidiInputEvent::from_short_bytes([0x92, 60, 0], 18),
        Some(MidiInputEvent::NoteOff {
            channel: 2,
            pitch: MidiPitch::new(60).unwrap(),
            velocity: 0,
            sample_offset: 18,
        })
    );

    assert_eq!(
        MidiInputEvent::from_short_bytes([0x8F, 127, 64], 0),
        Some(MidiInputEvent::NoteOff {
            channel: 15,
            pitch: MidiPitch::new(127).unwrap(),
            velocity: 64,
            sample_offset: 0,
        })
    );

    assert_eq!(
        MidiInputEvent::from_short_bytes([0xB3, 1, 90], 4),
        Some(MidiInputEvent::ControlChange {
            channel: 3,
            controller: 1,
            value: 90,
            sample_offset: 4,
        })
    );

    assert_eq!(
        MidiInputEvent::from_short_bytes([0xB4, 123, 0], 5),
        Some(MidiInputEvent::AllNotesOff {
            channel: 4,
            sample_offset: 5,
        })
    );

    assert_eq!(
        MidiInputEvent::from_short_bytes([0xB4, 120, 0], 6),
        Some(MidiInputEvent::AllNotesOff {
            channel: 4,
            sample_offset: 6,
        })
    );

    assert_eq!(
        MidiInputEvent::from_short_bytes([0xE0, 0x00, 0x40], 7),
        Some(MidiInputEvent::PitchBend {
            channel: 0,
            value: 0,
            sample_offset: 7,
        })
    );
    assert_eq!(
        MidiInputEvent::from_short_bytes([0xE1, 0x00, 0x00], 8),
        Some(MidiInputEvent::PitchBend {
            channel: 1,
            value: -8192,
            sample_offset: 8,
        })
    );
    assert_eq!(
        MidiInputEvent::from_short_bytes([0xE1, 0x7F, 0x7F], 9),
        Some(MidiInputEvent::PitchBend {
            channel: 1,
            value: 8191,
            sample_offset: 9,
        })
    );

    assert_eq!(MidiInputEvent::from_short_bytes([0x7F, 60, 100], 0), None);
    assert_eq!(MidiInputEvent::from_short_bytes([0xF8, 0, 0], 0), None);
    assert_eq!(MidiInputEvent::from_short_bytes([0x90, 128, 100], 0), None);
    assert_eq!(MidiInputEvent::from_short_bytes([0x90, 60, 128], 0), None);
    assert_eq!(MidiInputEvent::from_short_bytes([0xC0, 10, 0], 0), None);
}

#[test]
fn midi_queue_channel_filter_backpressure_and_slice_drain() {
    let (mut tx, mut rx) = create_midi_input_queue(3);
    let e0 = MidiInputEvent::from_short_bytes([0x90, 60, 100], 0).unwrap();
    let e1 = MidiInputEvent::from_short_bytes([0x91, 64, 90], 1).unwrap();
    let e2 = MidiInputEvent::from_short_bytes([0xB0, 1, 50], 2).unwrap();
    let e3 = MidiInputEvent::from_short_bytes([0x80, 60, 0], 3).unwrap();

    tx.push(e0).unwrap();
    tx.push(e1).unwrap();
    tx.push(e2).unwrap();
    assert!(tx.is_full());
    assert_eq!(tx.push(e3), Err(e3));

    let mut scratch = [e0; 2];
    let drained = rx.drain_into_slice(&mut scratch);
    assert_eq!(drained, 2);
    assert_eq!(scratch[0], e0);
    assert_eq!(scratch[1], e1);
    assert_eq!(rx.pop(), Some(e2));
    assert!(rx.is_empty());

    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, _processor) = create_audio_bridge(sr, BridgeConfig::new(4, 1, 2));
    let route = MidiInputRoute::new(MidiChannelFilter::Channel(0), TrackId::new(1));

    tx.push(e0).unwrap();
    tx.push(e1).unwrap();
    tx.push(e2).unwrap();
    let stats = rx.drain_to_engine_commands(route, &mut controller);
    assert_eq!(
        stats,
        MidiDrainStats {
            popped: 3,
            forwarded: 1,
            filtered_out: 1,
            ignored_unsupported: 1,
            dropped_queue_full: 0,
        }
    );

    tx.push(e0).unwrap();
    tx.push(e3).unwrap();
    let overflow_stats = rx.drain_to_engine_commands(route, &mut controller);
    assert_eq!(overflow_stats.popped, 2);
    assert_eq!(overflow_stats.forwarded, 1);
    assert_eq!(overflow_stats.dropped_queue_full, 1);
}

#[test]
fn midi_input_zero_alloc_over_1024_blocks() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0x00C0_FFEE);
    let target_track = *project.tracks.keys().next().unwrap();

    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let (mut midi_tx, mut midi_rx) = create_midi_input_queue(64);
    let route = MidiInputRoute::new(MidiChannelFilter::All, target_track);
    let mut block = BlockOutput::zeroed();

    let mut total_forwarded = 0_usize;
    let mut total_filtered = 0_usize;

    assert_no_alloc(|| {
        for block_idx in 0_u32..1024 {
            let pitch = 48 + ((block_idx % 24) as u8);
            let channel = (block_idx % 4) as u8;
            let raw_note_on = [0x90 | channel, pitch, 100];
            if let Some(ev) = MidiInputEvent::from_short_bytes(raw_note_on, 0) {
                let _ = midi_tx.push(ev);
            }
            let raw_note_off = [0x90 | channel, pitch, 0];
            if let Some(ev) = MidiInputEvent::from_short_bytes(raw_note_off, 16) {
                let _ = midi_tx.push(ev);
            }
            if block_idx % 64 == 63 {
                let raw_all_off = [0xB0 | channel, 123, 0];
                if let Some(ev) = MidiInputEvent::from_short_bytes(raw_all_off, 32) {
                    let _ = midi_tx.push(ev);
                }
            }

            let stats = midi_rx.drain_to_engine_commands(route, &mut controller);
            total_forwarded += stats.forwarded;
            total_filtered += stats.filtered_out;

            processor.process_block(&mut block);
        }
    });

    assert_eq!(total_filtered, 0);
    assert_eq!(total_forwarded, 1024 * 2 + 16);
    let snap = controller.latest_snapshot();
    assert_eq!(snap.block_counter, 1024);
    assert_eq!(snap.nan_inf_count, 0);
}
