use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::hotplug::{
    AudioDeviceSupervisor, AudioInputFingerprintSpec, BackoffPolicy, FallbackClockMode,
    FallbackReason, HotplugEvent, HotplugOutputDeviceDescriptor, MockHotplugBackend,
    PartialTakeOutcome, ProcessorReturnSlot, ReclaimableProcessor, RecordingHotplugGuard,
    RecordingInterruptionReason, StreamFaultClass, SupervisorState, WatchdogConfig,
    assign_stable_audio_input_ids, convert_f64_to_f32, convert_i32_to_f32,
    push_interleaved_f64_into_tap, push_interleaved_i32_into_tap,
};
use unbound_daw_audio::midi_ports::MidiHotplugDisposition;
use unbound_daw_audio::{
    AudioInputBackend, AudioInputConfig, BridgeConfig, DEFAULT_AUDIO_CAPTURE_RING_FRAMES,
    DEFAULT_VIRTUAL_AUDIO_INPUT_ID, DEFAULT_VIRTUAL_MIDI_PORT_ID, EngineCommand, MidiPortBackend,
    MidiPortWatcher, VariableBlockAdapter, VirtualLoopbackAudioInputBackend,
    VirtualLoopbackMidiBackend, create_audio_bridge, create_audio_capture_ring,
    create_midi_input_queue, handle_midi_port_disconnect,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{SampleRate, Tick};
use unbound_daw_dsp::{
    BlockOutput, CompiledRenderPlan, DspNodeRegistry, RenderSeed, build_demo_project,
};

fn build_demo_bridge(
    sr: SampleRate,
) -> (
    unbound_daw_audio::AudioEngineController,
    unbound_daw_audio::AudioRenderProcessor,
) {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let seed = RenderSeed::new(0x9090_1234);
    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());
    let (mut controller, processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();
    (controller, processor)
}

#[test]
fn reclaimable_processor_is_zero_alloc_on_rt_and_lossless_on_drop() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, processor) = build_demo_bridge(sr);
    let (mut return_slot, return_handle) = ProcessorReturnSlot::pair();
    let mut reclaimable = ReclaimableProcessor::new(processor, return_handle);
    let mut adapter = VariableBlockAdapter::new();
    let callback_sizes: [usize; 7] = [64, 128, 192, 256, 441, 512, 1024];
    let mut scratch = vec![0.0_f32; 1024 * 2];

    assert_no_alloc(|| {
        for &frames in &callback_sizes {
            let slice = &mut scratch[..(frames * 2)];
            if let Some(proc_mut) = reclaimable.processor_mut() {
                adapter.fill_interleaved_stereo_timed(proc_mut, slice);
            }
            for &sample in slice.iter() {
                assert!(sample.is_finite());
            }
        }
    });

    let snap_before_drop = controller.latest_snapshot();
    assert!(snap_before_drop.playhead_frame > 0);
    assert_eq!(snap_before_drop.nan_inf_count, 0);

    drop(reclaimable);
    assert!(return_slot.is_occupied());

    let mut reclaimed = return_slot.take().unwrap();
    assert!(!return_slot.is_occupied());
    assert_eq!(reclaimed.sample_rate(), sr);

    let mut out = BlockOutput::zeroed();
    reclaimed.process_block(&mut out);
    assert!(out.left.iter().all(|s| s.is_finite()));
    assert!(out.right.iter().all(|s| s.is_finite()));
    let snap_after_reclaim = controller.latest_snapshot();
    assert!(snap_after_reclaim.playhead_frame > snap_before_drop.playhead_frame);
    assert_eq!(snap_after_reclaim.nan_inf_count, 0);
}

#[test]
fn supervisor_unplug_falls_back_to_null_clock_triggers_all_notes_off_and_reconnects() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, processor) = build_demo_bridge(sr);

    let mut mock_host = MockHotplugBackend::new().with_buffer_frames(256);
    let usb_dac = HotplugOutputDeviceDescriptor {
        device_id: "usb:dac-pro".to_owned(),
        display_name: "USB Studio DAC".to_owned(),
        channels: 2,
        supported_sample_rates: vec![44_100, 48_000, 96_000],
        default_sample_rate_hz: 48_000,
        is_default: true,
    };
    mock_host.register_device(usb_dac.clone());

    let mut supervisor = AudioDeviceSupervisor::new(
        mock_host,
        sr,
        WatchdogConfig::default(),
        BackoffPolicy::immediate_for_test(),
        FallbackClockMode::ManualStep,
    );

    let start_events = supervisor.start(
        Some("usb:dac-pro".to_owned()),
        processor,
        1_000,
        Some(&mut controller),
    );
    assert!(matches!(
        start_events.as_slice(),
        [HotplugEvent::DeviceConnected { device_id, sample_rate, .. }]
            if device_id == "usb:dac-pro" && *sample_rate == sr
    ));
    assert!(matches!(
        supervisor.state(),
        SupervisorState::RunningHardware { device_id, .. } if device_id == "usb:dac-pro"
    ));

    let stream_ctrl = supervisor.host().active_stream_controller().unwrap();
    let mut cb_buf = vec![0.0_f32; 512 * 2];
    stream_ctrl.drive_callback(256, &mut cb_buf).unwrap();
    assert!(cb_buf[..512].iter().all(|s| s.is_finite()));
    let frame_before_unplug = controller.latest_snapshot().playhead_frame;
    assert!(frame_before_unplug > 0);

    assert!(supervisor.host_mut().unplug_device("usb:dac-pro"));
    let unplug_events = supervisor.poll(1_050, Some(&mut controller));
    assert!(unplug_events.iter().any(|e| matches!(
        e,
        HotplugEvent::DeviceDisconnected {
            reason: FallbackReason::StreamFault(StreamFaultClass::DeviceDisconnected),
            ..
        }
    )));
    assert!(
        unplug_events
            .iter()
            .any(|e| matches!(e, HotplugEvent::AllNotesOffTriggered))
    );
    assert!(unplug_events.iter().any(|e| matches!(
        e,
        HotplugEvent::FallbackToNullClock {
            reason: FallbackReason::StreamFault(StreamFaultClass::DeviceDisconnected),
        }
    )));
    assert_eq!(supervisor.all_notes_off_count(), 1);
    assert!(supervisor.is_fallback_active());

    let mut fallback_block = BlockOutput::zeroed();
    assert!(supervisor.step_fallback_block(&mut fallback_block).unwrap());
    assert!(fallback_block.left.iter().all(|s| s.is_finite()));
    assert!(fallback_block.right.iter().all(|s| s.is_finite()));
    let frame_during_fallback = controller.latest_snapshot().playhead_frame;
    assert!(frame_during_fallback > frame_before_unplug);

    let failed_reconnect = supervisor.poll(1_100, Some(&mut controller));
    assert!(
        failed_reconnect
            .iter()
            .any(|e| matches!(e, HotplugEvent::ReconnectAttemptFailed { .. }))
    );
    assert!(supervisor.is_fallback_active());

    supervisor.host_mut().register_device(usb_dac);
    let reconnect_events = supervisor.poll(1_150, Some(&mut controller));
    assert!(reconnect_events.iter().any(|e| matches!(
        e,
        HotplugEvent::DeviceReconnected { device_id, sample_rate, .. }
            if device_id == "usb:dac-pro" && *sample_rate == sr
    )));
    assert!(!supervisor.is_fallback_active());
    assert!(matches!(
        supervisor.state(),
        SupervisorState::RunningHardware { device_id, .. } if device_id == "usb:dac-pro"
    ));

    let new_ctrl = supervisor.host().active_stream_controller().unwrap();
    new_ctrl.drive_callback(512, &mut cb_buf).unwrap();
    assert!(cb_buf.iter().all(|s| s.is_finite()));
    let snap_final = controller.latest_snapshot();
    assert!(snap_final.playhead_frame > frame_during_fallback);
    assert_eq!(snap_final.nan_inf_count, 0);

    let reclaimed = supervisor.stop_and_reclaim().unwrap();
    assert_eq!(reclaimed.sample_rate(), sr);
}

#[test]
fn supervisor_negotiates_sample_rate_48khz_to_44100hz_on_device_switch() {
    let sr_48k = SampleRate::new(48_000).unwrap();
    let sr_44k1 = SampleRate::new(44_100).unwrap();
    let (mut controller, processor) = build_demo_bridge(sr_48k);

    let mut mock_host = MockHotplugBackend::new();
    mock_host.register_device(HotplugOutputDeviceDescriptor {
        device_id: "usb:48k".to_owned(),
        display_name: "USB Interface 48k".to_owned(),
        channels: 2,
        supported_sample_rates: vec![48_000],
        default_sample_rate_hz: 48_000,
        is_default: true,
    });
    mock_host.register_device(HotplugOutputDeviceDescriptor {
        device_id: "bt:headset-44k1".to_owned(),
        display_name: "Bluetooth Headset".to_owned(),
        channels: 2,
        supported_sample_rates: vec![44_100],
        default_sample_rate_hz: 44_100,
        is_default: false,
    });

    let mut supervisor = AudioDeviceSupervisor::new(
        mock_host,
        sr_48k,
        WatchdogConfig::default(),
        BackoffPolicy::immediate_for_test(),
        FallbackClockMode::ManualStep,
    );
    supervisor.start(
        Some("usb:48k".to_owned()),
        processor,
        100,
        Some(&mut controller),
    );

    assert!(supervisor.host_mut().unplug_device("usb:48k"));
    let _ = supervisor.poll(120, Some(&mut controller));
    assert!(supervisor.is_fallback_active());

    let rebind_events = supervisor.poll(140, Some(&mut controller));
    assert!(rebind_events.iter().any(|e| matches!(
        e,
        HotplugEvent::SampleRateChanged { old, new } if *old == sr_48k && *new == sr_44k1
    )));
    assert!(rebind_events.iter().any(|e| matches!(
        e,
        HotplugEvent::DeviceReconnected { device_id, sample_rate, .. }
            if device_id == "bt:headset-44k1" && *sample_rate == sr_44k1
    )));
    assert_eq!(supervisor.active_sample_rate(), sr_44k1);
}

#[test]
fn watchdog_detects_callback_stall_while_transient_xrun_keeps_stream_alive() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, processor) = build_demo_bridge(sr);

    let mut mock_host = MockHotplugBackend::new().with_buffer_frames(256);
    mock_host.register_device(HotplugOutputDeviceDescriptor {
        device_id: "hw:main".to_owned(),
        display_name: "Main Output".to_owned(),
        channels: 2,
        supported_sample_rates: vec![48_000],
        default_sample_rate_hz: 48_000,
        is_default: true,
    });

    let watchdog = WatchdogConfig {
        min_timeout_ms: 500,
        stall_buffer_multiplier: 8,
    };
    assert_eq!(watchdog.effective_timeout_ms(sr, 256), 500);
    assert!(watchdog.effective_timeout_ms(sr, 4096) >= 688);

    let mut supervisor = AudioDeviceSupervisor::new(
        mock_host,
        sr,
        watchdog,
        BackoffPolicy::default(),
        FallbackClockMode::ManualStep,
    );
    supervisor.start(
        Some("hw:main".to_owned()),
        processor,
        1_000,
        Some(&mut controller),
    );

    let stream_ctrl = supervisor.host().active_stream_controller().unwrap();
    stream_ctrl.inject_fault(StreamFaultClass::TransientXrun);
    let mut buf = vec![0.0_f32; 256 * 2];
    stream_ctrl.drive_callback(256, &mut buf).unwrap();

    let xrun_events = supervisor.poll(1_100, Some(&mut controller));
    assert!(xrun_events.is_empty());
    assert!(!supervisor.is_fallback_active());
    assert!(controller.latest_snapshot().xrun_count >= 1);

    let ok_before_timeout = supervisor.poll(1_599, Some(&mut controller));
    assert!(ok_before_timeout.is_empty());
    assert!(!supervisor.is_fallback_active());

    let stall_events = supervisor.poll(1_600, Some(&mut controller));
    assert!(stall_events.iter().any(|e| matches!(
        e,
        HotplugEvent::FallbackToNullClock {
            reason: FallbackReason::WatchdogStalled
        }
    )));
    assert!(supervisor.is_fallback_active());
    assert_eq!(supervisor.all_notes_off_count(), 1);
}

#[test]
fn stable_audio_input_fingerprints_resist_enumeration_reorder_and_disambiguate_duplicates() {
    let order_a = vec![
        AudioInputFingerprintSpec {
            display_name: "Built-in Mic".to_owned(),
            channels: 1,
            default_sample_rate_hz: 48_000,
        },
        AudioInputFingerprintSpec {
            display_name: "Scarlett 2i2 USB".to_owned(),
            channels: 2,
            default_sample_rate_hz: 48_000,
        },
        AudioInputFingerprintSpec {
            display_name: "Scarlett 2i2 USB".to_owned(),
            channels: 2,
            default_sample_rate_hz: 48_000,
        },
    ];
    let order_b = vec![
        AudioInputFingerprintSpec {
            display_name: "Scarlett 2i2 USB".to_owned(),
            channels: 2,
            default_sample_rate_hz: 48_000,
        },
        AudioInputFingerprintSpec {
            display_name: "USB Webcam Audio".to_owned(),
            channels: 1,
            default_sample_rate_hz: 44_100,
        },
        AudioInputFingerprintSpec {
            display_name: "Built-in Mic".to_owned(),
            channels: 1,
            default_sample_rate_hz: 48_000,
        },
    ];

    let ids_a = assign_stable_audio_input_ids(&order_a);
    let ids_b = assign_stable_audio_input_ids(&order_b);

    assert_eq!(ids_a[0], ids_b[2]);
    assert_eq!(ids_a[1], ids_b[0]);
    assert_ne!(ids_a[1], ids_a[2]);
    assert!(ids_a[1].starts_with("hw:audio-in:"));
    assert!(ids_a[2].ends_with(":1"));
}

#[test]
fn input_i32_and_f64_converters_are_zero_alloc_and_sanitize_non_finite() {
    assert_eq!(convert_i32_to_f32(0), 0.0);
    assert!((convert_i32_to_f32(i32::MAX) - 1.0).abs() < 1e-6);
    assert_eq!(convert_i32_to_f32(i32::MIN), -1.0);
    assert_eq!(convert_f64_to_f32(f64::NAN), 0.0);
    assert_eq!(convert_f64_to_f32(f64::INFINITY), 0.0);
    assert_eq!(convert_f64_to_f32(f64::NEG_INFINITY), 0.0);
    assert_eq!(convert_f64_to_f32(2.5), 1.0);
    assert_eq!(convert_f64_to_f32(-2.5), -1.0);

    let (mut tap, mut consumer) = create_audio_capture_ring(1_024);
    let i32_stereo: [i32; 128] = std::array::from_fn(|i| {
        if i % 2 == 0 {
            i32::MAX / 2
        } else {
            -(i32::MAX / 4)
        }
    });
    let f64_stereo: [f64; 128] = std::array::from_fn(|i| match i % 4 {
        0 => 0.75,
        1 => f64::NAN,
        2 => -0.5,
        _ => f64::INFINITY,
    });

    let (pushed_i32, pushed_f64) = assert_no_alloc(|| {
        let a = push_interleaved_i32_into_tap(&mut tap, &i32_stereo, 2);
        let b = push_interleaved_f64_into_tap(&mut tap, &f64_stereo, 2);
        (a, b)
    });
    assert_eq!(pushed_i32, 64);
    assert_eq!(pushed_f64, 64);

    let mut left = Vec::new();
    let mut right = Vec::new();
    assert_eq!(consumer.drain_stereo(&mut left, &mut right), 128);
    assert!(left.iter().all(|s| s.is_finite()));
    assert!(right.iter().all(|s| s.is_finite()));
    assert!((left[0] - 0.5).abs() < 1e-4);
    assert!((right[0] + 0.25).abs() < 1e-4);
    assert!((left[64] - 0.75).abs() < 1e-6);
    assert_eq!(right[64], 0.0);
}

#[test]
fn recording_hotplug_guard_seals_partial_take_on_mid_recording_disconnect() {
    let mut input_backend = VirtualLoopbackAudioInputBackend::new();
    let (tap, consumer) = create_audio_capture_ring(DEFAULT_AUDIO_CAPTURE_RING_FRAMES);
    let config = AudioInputConfig {
        device_id: DEFAULT_VIRTUAL_AUDIO_INPUT_ID.to_owned(),
        sample_rate_hz: 48_000,
        channels: 2,
        ring_capacity_frames: DEFAULT_AUDIO_CAPTURE_RING_FRAMES,
    };
    let stream = input_backend.open_input_stream(&config, tap).unwrap();
    let inject = input_backend.default_inject_handle().unwrap();
    let interrupted_flag = Arc::new(AtomicBool::new(false));

    let mut guard = RecordingHotplugGuard::new(
        TrackId::new(1),
        Tick::new(960),
        48_000,
        2,
        NonEmptyString::new("partial_take_01.wav").unwrap(),
        NonEmptyString::new("Vocal Partial Take").unwrap(),
        stream,
        consumer,
        Arc::clone(&interrupted_flag),
    );

    assert_eq!(
        inject.inject_sine_block(440.0, 48_000, 1_024, 0.6, 0),
        1_024
    );
    let active_poll = guard.poll(None).unwrap();
    assert_eq!(
        active_poll,
        PartialTakeOutcome::StillRecording {
            drained_frames: 1_024
        }
    );
    assert!(!guard.is_interrupted());

    assert_eq!(
        inject.inject_sine_block(440.0, 48_000, 512, 0.6, 1_024),
        512
    );
    inject.disconnect();

    let sealed_outcome = guard
        .poll(Some(StreamFaultClass::DeviceDisconnected))
        .unwrap();
    let PartialTakeOutcome::Sealed(seal) = sealed_outcome else {
        panic!("expected sealed partial take");
    };
    assert!(seal.is_partial);
    assert_eq!(seal.sealed_frames, 1_536);
    assert_eq!(seal.take.frame_count, 1_536);
    assert_eq!(seal.left.len(), 1_536);
    assert_eq!(seal.right.len(), 1_536);
    assert!(seal.left.iter().all(|s| s.is_finite()));
    assert!(seal.right.iter().all(|s| s.is_finite()));
    assert!(seal.take.peak_linear.get() > 0.55);
    assert_eq!(
        seal.reason,
        RecordingInterruptionReason::StreamError(StreamFaultClass::DeviceDisconnected)
    );
    assert!(guard.is_interrupted());
}

#[test]
fn midi_watcher_recovery_handles_disconnect_all_notes_off_and_reconnect() {
    let mut backend = VirtualLoopbackMidiBackend::new();
    let mut watcher = MidiPortWatcher::new();
    watcher.set_preferred_port(Some(DEFAULT_VIRTUAL_MIDI_PORT_ID.to_owned()));

    let (_, initial_disp) = watcher
        .poll_hotplug_with_recovery(&backend, Some(DEFAULT_VIRTUAL_MIDI_PORT_ID))
        .unwrap();
    assert_eq!(initial_disp, MidiHotplugDisposition::TopologyChanged);

    let (midi_tx, _midi_rx) = create_midi_input_queue(64);
    let active_port = backend
        .open_input_port(DEFAULT_VIRTUAL_MIDI_PORT_ID, midi_tx)
        .unwrap();
    let (mut controller, _processor) =
        create_audio_bridge(SampleRate::new(48_000).unwrap(), BridgeConfig::standard());

    assert!(backend.remove_port(DEFAULT_VIRTUAL_MIDI_PORT_ID));
    let (_, disconnect_disp) = watcher
        .poll_hotplug_with_recovery(&backend, Some(DEFAULT_VIRTUAL_MIDI_PORT_ID))
        .unwrap();
    assert!(matches!(
        disconnect_disp,
        MidiHotplugDisposition::ActiveDisconnectedNeedsAllNotesOff { ref port }
            if port.port_id.as_str() == DEFAULT_VIRTUAL_MIDI_PORT_ID
    ));
    assert!(watcher.is_awaiting_reconnect());
    active_port.close();
    handle_midi_port_disconnect(&mut controller).unwrap();

    backend
        .register_port(DEFAULT_VIRTUAL_MIDI_PORT_ID, "Virtual MIDI Loopback 1")
        .unwrap();
    let (_, reconnect_disp) = watcher.poll_hotplug_with_recovery(&backend, None).unwrap();
    assert!(matches!(
        reconnect_disp,
        MidiHotplugDisposition::PreferredReconnected { ref port }
            if port.port_id.as_str() == DEFAULT_VIRTUAL_MIDI_PORT_ID
    ));
    assert!(!watcher.is_awaiting_reconnect());
}
