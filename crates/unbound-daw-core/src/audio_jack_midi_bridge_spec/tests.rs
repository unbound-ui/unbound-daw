use super::*;

fn sample_port(
    id: &str,
    direction: PortDirection,
    media: PortMediaKind,
    latency_frames: u32,
) -> ServicePort {
    ServicePort {
        port_id: id.to_string(),
        display_name: id.to_string(),
        direction,
        media,
        channel_index: 0,
        latency_frames,
    }
}

fn sample_clock(audio: u64, midi: u64, drift: f64, jitter: u32, tick: u64) -> ClockSnapshot {
    ClockSnapshot {
        audio_frame_position: audio,
        midi_frame_position: midi,
        measured_drift_ppm: drift,
        measured_jitter_frames: jitter,
        monotonic_tick: tick,
    }
}

fn note_on(abs_frame: u64, offset: u32, note: u8, seq: u64) -> MidiFrameEvent {
    MidiFrameEvent {
        absolute_frame: abs_frame,
        frame_offset: offset,
        data: vec![0x90, note, 100],
        sequence: seq,
    }
}

#[test]
fn config_validation_accepts_default_and_rejects_invalid_values() {
    let valid = BridgeConfig::default_realtime();
    assert!(valid.validate().is_ok());

    let mut bad_rate = valid.clone();
    bad_rate.sample_rate_hz = 1_000;
    assert_eq!(
        bad_rate.validate(),
        Err(BridgeError::InvalidSampleRate { value: 1_000 })
    );

    let mut bad_buf = valid.clone();
    bad_buf.buffer_size_frames = 300;
    assert_eq!(
        bad_buf.validate(),
        Err(BridgeError::InvalidBufferSize { value: 300 })
    );

    let mut bad_drift = valid.clone();
    bad_drift.max_clock_drift_ppm = f64::NAN;
    assert!(bad_drift.validate().is_err());

    let mut bad_cap = valid;
    bad_cap.midi_queue_capacity = 0;
    assert_eq!(
        bad_cap.validate(),
        Err(BridgeError::InvalidQueueCapacity { value: 0 })
    );
}

#[test]
fn port_routing_validates_direction_media_and_latency() {
    let ports = vec![
        sample_port("daw:out_l", PortDirection::Output, PortMediaKind::Audio, 64),
        sample_port("sys:in_l", PortDirection::Input, PortMediaKind::Audio, 128),
        sample_port(
            "daw:midi_out",
            PortDirection::Output,
            PortMediaKind::Midi,
            16,
        ),
        sample_port("dev:midi_in", PortDirection::Input, PortMediaKind::Midi, 8),
    ];
    let routes = vec![
        PortRoute {
            source_port_id: "daw:out_l".to_string(),
            target_port_id: "sys:in_l".to_string(),
            enabled: true,
        },
        PortRoute {
            source_port_id: "daw:midi_out".to_string(),
            target_port_id: "dev:midi_in".to_string(),
            enabled: true,
        },
    ];
    let report = validate_port_routing(&ports, &routes);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.total_ports, 4);
        assert_eq!(r.active_audio_routes, 1);
        assert_eq!(r.active_midi_routes, 1);
        assert_eq!(r.max_path_latency_frames, 192);
        assert_ne!(r.digest_fnv1a64, 0);
    }

    let mismatch = vec![PortRoute {
        source_port_id: "daw:out_l".to_string(),
        target_port_id: "dev:midi_in".to_string(),
        enabled: true,
    }];
    assert!(matches!(
        validate_port_routing(&ports, &mismatch),
        Err(BridgeError::IncompatiblePortMedia { .. })
    ));

    let reversed = vec![PortRoute {
        source_port_id: "sys:in_l".to_string(),
        target_port_id: "daw:out_l".to_string(),
        enabled: true,
    }];
    assert!(matches!(
        validate_port_routing(&ports, &reversed),
        Err(BridgeError::InvalidPortDirection { .. })
    ));
}

#[test]
fn port_routing_rejects_duplicate_ids_and_routes() {
    let dup_ports = vec![
        sample_port("p1", PortDirection::Output, PortMediaKind::Audio, 0),
        sample_port("p1", PortDirection::Input, PortMediaKind::Audio, 0),
    ];
    assert!(matches!(
        validate_port_routing(&dup_ports, &[]),
        Err(BridgeError::DuplicatePortId { .. })
    ));

    let ports = vec![
        sample_port("out", PortDirection::Output, PortMediaKind::Midi, 0),
        sample_port("in", PortDirection::Input, PortMediaKind::Midi, 0),
    ];
    let dup_routes = vec![
        PortRoute {
            source_port_id: "out".to_string(),
            target_port_id: "in".to_string(),
            enabled: true,
        },
        PortRoute {
            source_port_id: "out".to_string(),
            target_port_id: "in".to_string(),
            enabled: false,
        },
    ];
    assert!(matches!(
        validate_port_routing(&ports, &dup_routes),
        Err(BridgeError::DuplicateRoute { .. })
    ));
}

#[test]
fn clock_sync_classifies_locked_drifting_unlocked_and_discontinuity() {
    let cfg = BridgeConfig::default_realtime();
    let prev = sample_clock(1024, 1024, 10.0, 1, 10);

    let locked = sample_clock(1280, 1282, 20.0, 2, 11);
    assert_eq!(
        evaluate_clock_sync(&cfg, Some(&prev), &locked),
        Ok((ClockSyncState::Locked, 2))
    );

    let drifting = sample_clock(1536, 1530, 75.0, 3, 12);
    assert_eq!(
        evaluate_clock_sync(&cfg, Some(&prev), &drifting),
        Ok((ClockSyncState::Drifting, -6))
    );

    let unlocked = sample_clock(1792, 1792, 150.0, 2, 13);
    assert_eq!(
        evaluate_clock_sync(&cfg, Some(&prev), &unlocked),
        Ok((ClockSyncState::Unlocked, 0))
    );

    let discontinuity = sample_clock(900, 900, 0.0, 0, 14);
    assert_eq!(
        evaluate_clock_sync(&cfg, Some(&prev), &discontinuity),
        Ok((ClockSyncState::Discontinuity, 0))
    );
}

#[test]
fn midi_event_validation_handles_channel_and_sysex() {
    let cfg = BridgeConfig::default_realtime();
    assert!(validate_midi_event(&cfg, &note_on(0, 12, 60, 1)).is_ok());

    let sysex = MidiFrameEvent {
        absolute_frame: 0,
        frame_offset: 32,
        data: vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7],
        sequence: 2,
    };
    assert!(validate_midi_event(&cfg, &sysex).is_ok());

    let out_of_range = note_on(0, 256, 60, 3);
    assert!(matches!(
        validate_midi_event(&cfg, &out_of_range),
        Err(BridgeError::FrameTimestampOutOfRange { .. })
    ));

    let bad_status = MidiFrameEvent {
        absolute_frame: 0,
        frame_offset: 1,
        data: vec![0x40, 60, 100],
        sequence: 4,
    };
    assert!(matches!(
        validate_midi_event(&cfg, &bad_status),
        Err(BridgeError::InvalidMidiStatus { .. })
    ));
}

#[test]
fn bridge_midi_block_applies_drop_policies_and_underrun() {
    let mut cfg = BridgeConfig::default_realtime();
    cfg.midi_queue_capacity = 2;
    cfg.drop_policy = DropPolicy::DropOldest;
    let clock = sample_clock(512, 512, 5.0, 1, 20);
    let events = vec![
        note_on(512, 0, 60, 1),
        note_on(520, 8, 62, 2),
        note_on(530, 18, 64, 3),
    ];

    let oldest = bridge_midi_block(&cfg, &events, 256, None, &clock);
    assert!(oldest.is_ok());
    if let Ok(r) = oldest {
        assert_eq!(r.dropped_count, 1);
        assert_eq!(r.accepted_events.len(), 2);
        assert_eq!(r.accepted_events[0].sequence, 2);
        assert!(!r.underrun_detected);
    }

    cfg.drop_policy = DropPolicy::DropNewest;
    let newest = bridge_midi_block(&cfg, &events, 256, None, &clock);
    assert!(newest.is_ok());
    if let Ok(r) = newest {
        assert_eq!(r.dropped_count, 1);
        assert_eq!(r.accepted_events.len(), 2);
        assert_eq!(r.accepted_events[1].sequence, 2);
    }

    cfg.drop_policy = DropPolicy::RejectAllOnUnderrun;
    let underrun = bridge_midi_block(&cfg, &events, 128, None, &clock);
    assert!(underrun.is_ok());
    if let Ok(r) = underrun {
        assert!(r.underrun_detected);
        assert_eq!(r.dropped_count, 3);
        assert!(r.accepted_events.is_empty());
    }
}

#[test]
fn bridge_midi_block_rejects_timestamp_regression() {
    let cfg = BridgeConfig::default_realtime();
    let clock = sample_clock(100, 100, 0.0, 0, 1);
    let events = vec![note_on(120, 20, 60, 1), note_on(110, 10, 64, 2)];
    assert!(matches!(
        bridge_midi_block(&cfg, &events, 256, None, &clock),
        Err(BridgeError::FrameTimestampRegression {
            previous_frame: 120,
            current_frame: 110,
        })
    ));
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = BridgeError::ClockSyncLost {
        state: ClockSyncState::Unlocked,
        drift_ppm: 180.5,
        jitter_frames: 12,
    };
    let text = err.to_string();
    assert!(text.contains("时钟同步异常"));
    assert!(text.contains("已失锁"));
}
