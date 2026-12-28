use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    BridgeConfig, DEFAULT_MIDI_RECORD_RING_CAPACITY, DEFAULT_VIRTUAL_MIDI_PORT_ID, EngineCommand,
    MidiBackendKind, MidiChannelFilter, MidiInputRoute, MidiPortBackend, MidiPortWatcher,
    MidiRecorderTap, VirtualLoopbackMidiBackend, assemble_recorded_notes,
    build_commit_recorded_midi_take_command, compute_count_in_schedule, create_audio_bridge,
    create_midi_input_queue, create_midi_record_ring, handle_midi_port_disconnect,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{Actor, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::midi_record::{CountInBars, MidiQuantizeGrid, MidiRecordMode};
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{PPQ, SampleFrame, SampleRate, Tick, TickDuration, TickRange};
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DecodedAudioAsset,
    DspNodeRegistry, NODE_KIND_OUTPUT, RenderSeed, build_demo_project,
};

#[test]
fn virtual_midi_hotplug_watcher_count_in_recording_and_commit_undo_redo() {
    let mut backend = VirtualLoopbackMidiBackend::new();
    assert_eq!(backend.backend_kind(), MidiBackendKind::VirtualLoopback);

    let mut watcher = MidiPortWatcher::new();
    let d1 = watcher.poll_diff(&backend).unwrap();
    assert_eq!(d1.added.len(), 1);
    assert_eq!(d1.added[0].port_id.as_str(), DEFAULT_VIRTUAL_MIDI_PORT_ID);

    let _h2 = backend
        .register_port("virtual:loopback-1", "Virtual MIDI Loopback 2")
        .unwrap();
    let d2 = watcher.poll_diff(&backend).unwrap();
    assert_eq!(d2.added.len(), 1);
    assert_eq!(d2.removed.len(), 0);
    assert_eq!(d2.current.len(), 2);

    assert!(backend.remove_port("virtual:loopback-1"));
    let d3 = watcher.poll_diff(&backend).unwrap();
    assert_eq!(d3.added.len(), 0);
    assert_eq!(d3.removed.len(), 1);
    assert_eq!(d3.current.len(), 1);

    let project_arc = build_demo_project().unwrap();
    let project = (*project_arc).clone();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let target_track = *project.tracks.keys().next().unwrap();

    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let (midi_tx, mut midi_rx) = create_midi_input_queue(64);
    let port = backend
        .open_input_port(DEFAULT_VIRTUAL_MIDI_PORT_ID, midi_tx)
        .unwrap();
    assert!(port.is_connected());
    let inject = backend.default_inject_handle().unwrap();

    let schedule = compute_count_in_schedule(
        &project.timebase,
        sr,
        CountInBars::new(1).unwrap(),
        Tick::ZERO,
    )
    .unwrap();
    assert_eq!(schedule.count_in_ticks, PPQ * 4);
    assert_eq!(schedule.record_start_tick.get(), PPQ * 4);

    let (rec_tx, mut rec_rx) = create_midi_record_ring(DEFAULT_MIDI_RECORD_RING_CAPACITY);
    let route = MidiInputRoute::new(MidiChannelFilter::All, target_track);
    let mut tap = MidiRecorderTap::new(rec_tx, route);
    tap.set_monitor_input(true);
    tap.arm_recording(schedule.record_start_frame);

    assert!(inject.inject_short_bytes([0x90, 60, 100], 8));
    let count_in_stats = tap.process_block(
        &mut midi_rx,
        SampleFrame::ZERO,
        BLOCK_FRAMES as u32,
        &mut controller,
    );
    assert_eq!(count_in_stats.monitored, 1);
    assert_eq!(count_in_stats.gated_count_in, 1);
    assert_eq!(count_in_stats.recorded, 0);

    let rec_start = schedule.record_start_frame;
    assert!(inject.inject_short_bytes([0x90, 64, 110], 0));
    let s1 = tap.process_block(
        &mut midi_rx,
        rec_start,
        BLOCK_FRAMES as u32,
        &mut controller,
    );
    assert_eq!(s1.recorded, 1);

    let note_off_frame = SampleFrame::new(rec_start.get() + 24_000);
    assert!(inject.inject_short_bytes([0x80, 64, 0], 0));
    assert!(inject.inject_short_bytes([0x90, 67, 95], 16));
    let s2 = tap.process_block(
        &mut midi_rx,
        note_off_frame,
        BLOCK_FRAMES as u32,
        &mut controller,
    );
    assert_eq!(s2.recorded, 2);

    assert!(backend.remove_port(DEFAULT_VIRTUAL_MIDI_PORT_ID));
    assert!(!port.is_connected());
    port.close();
    handle_midi_port_disconnect(&mut controller).unwrap();
    let mut block = BlockOutput::zeroed();
    processor.process_block(&mut block);

    let captured = rec_rx.drain_all();
    assert_eq!(captured.len(), 3);
    let take_range = TickRange::new(
        schedule.record_start_tick,
        Tick::new(schedule.record_start_tick.get() + PPQ * 4),
    )
    .unwrap();
    let assembled = assemble_recorded_notes(&captured, &project.timebase, sr, take_range).unwrap();
    assert_eq!(assembled.len(), 2);
    assert_eq!(assembled[0].pitch.get(), 64);
    assert_eq!(assembled[1].pitch.get(), 67);
    assert_eq!(
        assembled[1].abs_start_tick.get() + assembled[1].duration.get(),
        take_range.end().get()
    );

    let mut bus = TransactionBus::new(project, HistoryConfig::new(32).unwrap(), &registry).unwrap();
    let before = bus.snapshot();
    let cmd = build_commit_recorded_midi_take_command(
        &before,
        target_track,
        MidiRecordMode::Overdub,
        MidiQuantizeGrid::Sixteenth,
        take_range,
        assembled,
        NonEmptyString::new("Recorded Take").unwrap(),
    )
    .unwrap();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Agent,
            label: NonEmptyString::new("commit recorded take").unwrap(),
            commands: vec![cmd],
        },
        &registry,
    )
    .unwrap();
    let after = bus.snapshot();
    assert_ne!(
        after.tracks[&target_track].clips,
        before.tracks[&target_track].clips
    );

    bus.undo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&target_track].clips,
        before.tracks[&target_track].clips
    );
    bus.redo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&target_track].clips,
        after.tracks[&target_track].clips
    );
}

#[test]
fn realtime_zero_alloc_gate_for_audio_clips_and_midi_recorder_tap_over_1024_blocks() {
    let demo = build_demo_project().unwrap();
    let mut project = (*demo).clone();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xE5_0102);

    let asset_id = project.id_allocator.allocate_audio_asset().unwrap();
    let mut left = Vec::with_capacity(48_000);
    let mut right = Vec::with_capacity(48_000);
    for i in 0..48_000 {
        let t = (i as f64) / 48_000.0;
        left.push(((TAU * 220.0 * t).sin() * 0.25) as f32);
        right.push(((TAU * 330.0 * t).sin() * 0.25) as f32);
    }
    let decoded = Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        48_000,
        2,
        left,
        right,
        0x1234_5678,
    ));
    let mut store = AudioAssetStore::new();
    store.insert(Arc::clone(&decoded));

    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("Pad Stem").unwrap(),
            relative_path: "audio/pad.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000,
            content_fnv1a_64: 0x1234_5678,
            extra_fields: BTreeMap::new(),
        },
    );

    let audio_track_id = project.id_allocator.allocate_track().unwrap();
    let out_node_id = project.id_allocator.allocate_patch_node().unwrap();
    let clip_id = project.id_allocator.allocate_audio_clip().unwrap();
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("Audio Stem").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 4).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(-3.0).unwrap(),
            fade_in_ticks: 240,
            fade_out_ticks: 240,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        audio_track_id,
        Track {
            id: audio_track_id,
            name: NonEmptyString::new("Audio Track").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 2,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(PatchNode {
                id: out_node_id,
                kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips,
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let midi_track_id = *project.tracks.keys().next().unwrap();
    let project_arc = Arc::new(project);
    let plan = Box::new(
        CompiledRenderPlan::compile_with_assets(&project_arc, sr, seed, &registry, &store).unwrap(),
    );

    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let (mut midi_tx, mut midi_rx) = create_midi_input_queue(64);
    let (rec_tx, mut rec_rx) = create_midi_record_ring(DEFAULT_MIDI_RECORD_RING_CAPACITY);
    let mut tap = MidiRecorderTap::new(
        rec_tx,
        MidiInputRoute::new(MidiChannelFilter::All, midi_track_id),
    );
    tap.set_monitor_input(true);
    tap.arm_recording(SampleFrame::new(BLOCK_FRAMES as u64 * 16));

    let mut block = BlockOutput::zeroed();
    let mut total_recorded = 0usize;
    let mut total_gated = 0usize;

    assert_no_alloc(|| {
        for block_idx in 0_u64..1024 {
            let block_frame = SampleFrame::new(block_idx * (BLOCK_FRAMES as u64));
            let pitch = 48 + ((block_idx % 24) as u8);
            if let Some(on_ev) =
                unbound_daw_audio::MidiInputEvent::from_short_bytes([0x90, pitch, 100], 0)
            {
                let _ = midi_tx.push(on_ev);
            }
            if let Some(off_ev) =
                unbound_daw_audio::MidiInputEvent::from_short_bytes([0x80, pitch, 0], 32)
            {
                let _ = midi_tx.push(off_ev);
            }
            let stats = tap.process_block(
                &mut midi_rx,
                block_frame,
                BLOCK_FRAMES as u32,
                &mut controller,
            );
            total_recorded += stats.recorded;
            total_gated += stats.gated_count_in;
            processor.process_block(&mut block);
            while rec_rx.pop().is_some() {}
        }
    });

    assert_eq!(total_gated, 32);
    assert_eq!(total_recorded, (1024 - 16) * 2);
    let snap = controller.latest_snapshot();
    assert_eq!(snap.block_counter, 1024);
    assert_eq!(snap.nan_inf_count, 0);
}
