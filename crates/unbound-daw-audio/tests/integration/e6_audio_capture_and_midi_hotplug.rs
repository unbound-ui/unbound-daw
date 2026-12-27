use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    AudioCaptureStateMachine, AudioError, AudioInputBackend, AudioInputBackendKind,
    AudioInputConfig, BridgeConfig, DEFAULT_AUDIO_CAPTURE_RING_FRAMES,
    DEFAULT_VIRTUAL_AUDIO_INPUT_ID, DEFAULT_VIRTUAL_MIDI_PORT_ID, MidiPortBackend, MidiPortWatcher,
    VirtualLoopbackAudioInputBackend, VirtualLoopbackMidiBackend, create_audio_bridge,
    create_audio_capture_ring, create_midi_input_queue, handle_midi_port_disconnect,
};
use unbound_daw_core::audio_record::{
    AudioRecordError, AudioRecordState, DEFAULT_AUDIO_CAPTURE_CHANNELS,
    DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ, MidiHotplugEvent,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{SampleRate, Tick};

#[test]
fn audio_recorder_tap_1024_blocks_zero_allocation_and_channel_folding() {
    let (mut tap, mut consumer) = create_audio_capture_ring(DEFAULT_AUDIO_CAPTURE_RING_FRAMES);
    let f32_stereo: [f32; 128] = std::array::from_fn(|i| if i % 2 == 0 { 0.25 } else { -0.5 });
    let i16_mono: [i16; 64] = [16_384; 64];
    let u16_quad: [u16; 256] = [49_152; 256];

    let mut left = Vec::with_capacity(DEFAULT_AUDIO_CAPTURE_RING_FRAMES);
    let mut right = Vec::with_capacity(DEFAULT_AUDIO_CAPTURE_RING_FRAMES);

    for block in 0..1024 {
        let pushed = assert_no_alloc(|| match block % 3 {
            0 => tap.push_interleaved_f32(&f32_stereo, 2),
            1 => tap.push_interleaved_i16(&i16_mono, 1),
            _ => tap.push_interleaved_u16(&u16_quad, 4),
        });
        assert_eq!(pushed, 64);

        if block % 32 == 31 {
            let drained = consumer.drain_stereo(&mut left, &mut right);
            assert!(drained > 0);
            left.clear();
            right.clear();
        }
    }

    let remaining = consumer.drain_stereo(&mut left, &mut right);
    assert!(remaining == 0 || !left.is_empty());
    let telemetry = consumer.telemetry();
    assert_eq!(telemetry.captured_frames, 1024 * 64);
    assert_eq!(telemetry.dropped_frames, 0);
    assert!((telemetry.peak_l - 0.5).abs() < 0.01);
    assert!((telemetry.peak_r - 0.5).abs() < 0.01);
}

#[test]
fn audio_recorder_tap_sanitizes_nan_inf_and_counts_ring_overflow_drops() {
    let (mut tap, mut consumer) = create_audio_capture_ring(64);
    let bad_samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.75];
    let pushed = assert_no_alloc(|| tap.push_interleaved_f32(&bad_samples, 2));
    assert_eq!(pushed, 2);

    let mut left = Vec::new();
    let mut right = Vec::new();
    assert_eq!(consumer.drain_stereo(&mut left, &mut right), 2);
    assert_eq!(left, vec![0.0, 0.0]);
    assert_eq!(right, vec![0.0, 0.75]);

    let overflow_block = [0.2_f32; 200];
    let pushed_overflow = assert_no_alloc(|| tap.push_interleaved_f32(&overflow_block, 2));
    assert_eq!(pushed_overflow, 64);
    assert_eq!(consumer.telemetry().dropped_frames, 36);
}

#[test]
fn virtual_loopback_audio_capture_end_to_end_and_state_machine() {
    let mut backend = VirtualLoopbackAudioInputBackend::new();
    assert_eq!(
        backend.backend_kind(),
        AudioInputBackendKind::VirtualLoopback
    );
    let devices = backend.list_input_devices().unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(
        devices[0].device_id.as_str(),
        DEFAULT_VIRTUAL_AUDIO_INPUT_ID
    );
    assert!(devices[0].is_default);
    assert!(devices[0].is_virtual);

    let (tap, mut consumer) = create_audio_capture_ring(4_096);
    let config = AudioInputConfig {
        device_id: DEFAULT_VIRTUAL_AUDIO_INPUT_ID.to_owned(),
        sample_rate_hz: DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
        channels: DEFAULT_AUDIO_CAPTURE_CHANNELS,
        ring_capacity_frames: 4_096,
    };
    let stream = backend.open_input_stream(&config, tap).unwrap();
    assert!(stream.is_active());
    assert_eq!(stream.sample_rate_hz(), 48_000);
    assert_eq!(stream.channels(), 2);

    let (dup_tap, _dup_consumer) = create_audio_capture_ring(256);
    assert!(matches!(
        backend.open_input_stream(&config, dup_tap),
        Err(AudioError::InputDeviceAlreadyOpen(_))
    ));

    let mut fsm = AudioCaptureStateMachine::new();
    let track_id = TrackId::new(1);
    assert!(fsm.start_recording(Tick::ZERO).is_err());
    fsm.arm(track_id, devices[0].device_id.clone(), true)
        .unwrap();
    fsm.start_recording(Tick::new(960)).unwrap();

    let inject = backend.default_inject_handle().unwrap();
    assert!(inject.is_active());
    let injected = inject.inject_sine_block(440.0, 48_000, 1_024, 0.5, 0);
    assert_eq!(injected, 1_024);

    let mut left = Vec::new();
    let mut right = Vec::new();
    assert_eq!(consumer.drain_stereo(&mut left, &mut right), 1_024);
    assert_eq!(left.len(), 1_024);
    assert_eq!(right.len(), 1_024);

    let telemetry = consumer.telemetry();
    fsm.update_recording_telemetry(telemetry).unwrap();
    assert!(matches!(
        fsm.state(),
        AudioRecordState::Recording {
            captured_frames: 1_024,
            dropped_frames: 0,
            ..
        }
    ));

    fsm.begin_finalizing(telemetry.captured_frames).unwrap();
    let take = fsm
        .build_take(
            Tick::new(960),
            48_000,
            2,
            telemetry,
            NonEmptyString::new("take_01.wav").unwrap(),
            NonEmptyString::new("Vocal Take 1").unwrap(),
        )
        .unwrap();
    assert_eq!(take.frame_count, 1_024);
    assert!(take.peak_linear.get() > 0.45);
    assert!(take.peak_linear.get() <= 0.51);

    stream.stop();
    assert!(!inject.is_active());
    fsm.reset_idle().unwrap();
    assert_eq!(*fsm.state(), AudioRecordState::Idle);

    let empty_telemetry = consumer.telemetry();
    let mut empty_fsm = AudioCaptureStateMachine::new();
    empty_fsm
        .arm(track_id, devices[0].device_id.clone(), false)
        .unwrap();
    empty_fsm.start_recording(Tick::ZERO).unwrap();
    let mut zero_tel = empty_telemetry;
    zero_tel.captured_frames = 0;
    assert_eq!(
        empty_fsm
            .build_take(
                Tick::ZERO,
                48_000,
                2,
                zero_tel,
                NonEmptyString::new("empty.wav").unwrap(),
                NonEmptyString::new("Empty").unwrap(),
            )
            .unwrap_err(),
        AudioRecordError::EmptyCapture
    );
    empty_fsm.mark_failed("device removed").unwrap();
    assert!(matches!(empty_fsm.state(), AudioRecordState::Failed { .. }));
    empty_fsm.reset_idle().unwrap();
}

#[test]
fn midi_port_watcher_emits_hotplug_events_and_prevents_hanging_notes() {
    let mut backend = VirtualLoopbackMidiBackend::new();
    let mut watcher = MidiPortWatcher::new();

    let initial = watcher.poll_hotplug_events(&backend, None).unwrap();
    assert_eq!(initial.len(), 1);
    assert!(matches!(
        &initial[0],
        MidiHotplugEvent::Connected { port } if port.port_id.as_str() == DEFAULT_VIRTUAL_MIDI_PORT_ID
    ));

    let empty_poll = watcher
        .poll_hotplug_events(&backend, Some(DEFAULT_VIRTUAL_MIDI_PORT_ID))
        .unwrap();
    assert!(empty_poll.is_empty());

    let _aux_handle = backend
        .register_port("virtual:aux-1", "Virtual Aux Controller")
        .unwrap();
    let added = watcher
        .poll_hotplug_events(&backend, Some(DEFAULT_VIRTUAL_MIDI_PORT_ID))
        .unwrap();
    assert_eq!(added.len(), 1);
    assert!(matches!(
        &added[0],
        MidiHotplugEvent::Connected { port } if port.port_id.as_str() == "virtual:aux-1"
    ));

    let (midi_tx, _midi_rx) = create_midi_input_queue(64);
    let mut active_port = Some(
        backend
            .open_input_port(DEFAULT_VIRTUAL_MIDI_PORT_ID, midi_tx)
            .unwrap(),
    );
    let (mut controller, _processor) =
        create_audio_bridge(SampleRate::new(48_000).unwrap(), BridgeConfig::standard());

    assert!(backend.remove_port(DEFAULT_VIRTUAL_MIDI_PORT_ID));
    let _new_handle = backend
        .register_port("virtual:usb-2", "Virtual USB Keyboard")
        .unwrap();

    let hotplug_events = watcher
        .poll_hotplug_events(&backend, Some(DEFAULT_VIRTUAL_MIDI_PORT_ID))
        .unwrap();
    assert_eq!(hotplug_events.len(), 2);
    assert!(matches!(
        &hotplug_events[0],
        MidiHotplugEvent::Disconnected { port, was_active: true }
            if port.port_id.as_str() == DEFAULT_VIRTUAL_MIDI_PORT_ID
    ));
    assert!(matches!(
        &hotplug_events[1],
        MidiHotplugEvent::Connected { port } if port.port_id.as_str() == "virtual:usb-2"
    ));

    if let Some(port) = active_port.take() {
        port.close();
    }
    handle_midi_port_disconnect(&mut controller).unwrap();
    assert!(active_port.is_none());

    assert!(backend.remove_port("virtual:aux-1"));
    let inactive_remove = watcher
        .poll_hotplug_events(&backend, Some("virtual:usb-2"))
        .unwrap();
    assert_eq!(inactive_remove.len(), 1);
    assert!(matches!(
        &inactive_remove[0],
        MidiHotplugEvent::Disconnected { port, was_active: false }
            if port.port_id.as_str() == "virtual:aux-1"
    ));
}

#[cfg(feature = "cpal-backend")]
#[test]
fn cpal_audio_input_backend_enumerates_without_panic() {
    use unbound_daw_audio::CpalAudioInputBackend;
    let backend = CpalAudioInputBackend::new();
    assert_eq!(
        backend.backend_kind(),
        AudioInputBackendKind::NativeHardware
    );
    let _ = backend.list_input_devices();
}

#[cfg(feature = "midi-hardware")]
#[test]
fn midir_backend_hotplug_watcher_enumerates_without_panic() {
    use unbound_daw_audio::MidirBackend;
    let backend = MidirBackend::new();
    let mut watcher = MidiPortWatcher::new();
    let _ = watcher.poll_hotplug_events(&backend, None);
}
