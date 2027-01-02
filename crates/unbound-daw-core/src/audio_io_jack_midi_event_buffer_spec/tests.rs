use super::*;

fn sample_event(
    port_id: u32,
    frame_offset: u32,
    byte_len: usize,
    raw_status: u8,
    sequence_id: u64,
) -> JackMidiEvent {
    JackMidiEvent {
        port_id,
        frame_offset,
        byte_len,
        raw_status,
        sequence_id,
    }
}

#[test]
fn test_default_spec_and_capacity_estimate() {
    let spec = default_realtime_midi_spec(1, "midi_in_1", JackMidiPortDirection::Input, 128);
    assert!(validate_buffer_spec(&spec).is_ok());
    assert_eq!(estimate_max_3byte_events(300), 100);
    assert_eq!(estimate_max_3byte_events(4096), 1365);
}

#[test]
fn test_compliant_buffer_with_chord_same_frame_offset() {
    let spec = default_realtime_midi_spec(10, "synth_in", JackMidiPortDirection::Input, 128);
    let snapshot = JackMidiBufferSnapshot {
        port_id: 10,
        cycle_index: 42,
        buffer_frames: 128,
        declared_lost_events: 0,
        events: vec![
            sample_event(10, 0, 3, 0x90, 1),
            sample_event(10, 0, 3, 0x90, 2),
            sample_event(10, 64, 3, 0x80, 3),
            sample_event(10, 127, 2, 0xC0, 4),
        ],
    };

    let report = audit_jack_midi_buffer(&spec, &snapshot);
    assert!(report.is_compliant());
    assert_eq!(report.accepted_events, 4);
    assert_eq!(report.accepted_bytes, 11);
    assert_eq!(report.peak_frame_offset, Some(127));
    assert_eq!(report.unique_frame_offsets.len(), 3);
    assert_eq!(report.status_histogram.get(&0x90), Some(&2));
    assert_eq!(report.status_histogram.get(&0x80), Some(&1));
    assert_eq!(report.status_histogram.get(&0xC0), Some(&1));
}

#[test]
fn test_frame_offset_non_monotonic_and_strict_mode() {
    let mut spec = default_realtime_midi_spec(2, "out_a", JackMidiPortDirection::Output, 64);
    let snapshot_regressed = JackMidiBufferSnapshot {
        port_id: 2,
        cycle_index: 1,
        buffer_frames: 64,
        declared_lost_events: 0,
        events: vec![
            sample_event(2, 20, 3, 0x90, 1),
            sample_event(2, 12, 3, 0x80, 2),
        ],
    };
    let report = audit_jack_midi_buffer(&spec, &snapshot_regressed);
    assert!(!report.is_compliant());
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::FrameOffsetNonMonotonic)
    );

    spec.allow_equal_frame_offset = false;
    let snapshot_equal = JackMidiBufferSnapshot {
        port_id: 2,
        cycle_index: 2,
        buffer_frames: 64,
        declared_lost_events: 0,
        events: vec![
            sample_event(2, 10, 3, 0x90, 10),
            sample_event(2, 10, 3, 0x90, 11),
        ],
    };
    let strict_report = audit_jack_midi_buffer(&spec, &snapshot_equal);
    assert!(!strict_report.is_compliant());
    assert!(
        strict_report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::FrameOffsetNotStrictlyIncreasing)
    );
}

#[test]
fn test_frame_offset_out_of_range() {
    let spec = default_realtime_midi_spec(3, "ctrl_in", JackMidiPortDirection::Input, 32);
    let snapshot = JackMidiBufferSnapshot {
        port_id: 3,
        cycle_index: 5,
        buffer_frames: 32,
        declared_lost_events: 0,
        events: vec![sample_event(3, 32, 3, 0xB0, 1)],
    };
    let report = audit_jack_midi_buffer(&spec, &snapshot);
    assert!(!report.is_compliant());
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::FrameOffsetOutOfRange)
    );
}

#[test]
fn test_total_bytes_limit_and_overflow_drop_count() {
    let mut spec = default_realtime_midi_spec(4, "sysex_out", JackMidiPortDirection::Output, 128);
    spec.max_total_bytes = 8;
    spec.max_event_bytes = 8;
    spec.max_dropped_events = 0;

    let snapshot = JackMidiBufferSnapshot {
        port_id: 4,
        cycle_index: 9,
        buffer_frames: 128,
        declared_lost_events: 1,
        events: vec![
            sample_event(4, 0, 3, 0x90, 1),
            sample_event(4, 4, 3, 0x90, 2),
            sample_event(4, 8, 3, 0x90, 3),
        ],
    };

    let report = audit_jack_midi_buffer(&spec, &snapshot);
    assert!(!report.is_compliant());
    assert_eq!(report.accepted_events, 2);
    assert_eq!(report.accepted_bytes, 6);
    assert_eq!(report.computed_dropped_events, 1);
    assert_eq!(report.declared_lost_events, 1);
    assert_eq!(report.total_dropped_events, 2);
    assert_eq!(report.byte_utilization_bps, 7500);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::TotalBytesExceeded)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::DroppedEventLimitExceeded)
    );

    assert!(verify_dropped_count_consistency(4, 1, 1).is_ok());
    let mismatch = verify_dropped_count_consistency(4, 2, 1);
    assert!(mismatch.is_err());
    if let Err(err) = mismatch {
        assert_eq!(err.kind, JackMidiViolationKind::DroppedEventCountMismatch);
        assert!(err.to_string().contains("溢出丢弃计数不一致"));
    }
}

#[test]
fn test_event_count_size_status_and_sequence_checks() {
    let mut spec = default_realtime_midi_spec(5, "keys_in", JackMidiPortDirection::Input, 64);
    spec.max_event_count = 2;
    spec.max_event_bytes = 4;

    let snapshot = JackMidiBufferSnapshot {
        port_id: 5,
        cycle_index: 7,
        buffer_frames: 64,
        declared_lost_events: 0,
        events: vec![
            sample_event(5, 0, 3, 0x90, 10),
            sample_event(5, 1, 5, 0xF0, 11),
            sample_event(5, 2, 0, 0x80, 12),
            sample_event(5, 3, 3, 0x7F, 13),
            sample_event(5, 4, 3, 0x80, 10),
            sample_event(5, 5, 3, 0x80, 20),
            sample_event(5, 6, 3, 0x80, 21),
        ],
    };

    let report = audit_jack_midi_buffer(&spec, &snapshot);
    assert!(!report.is_compliant());
    assert_eq!(report.accepted_events, 2);
    assert_eq!(report.computed_dropped_events, 1);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::EventSizeExceeded)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::EmptyEventPayload)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::InvalidStatusByte)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::DuplicateSequenceId)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == JackMidiViolationKind::EventCountExceeded)
    );
}

#[test]
fn test_invalid_spec_rejected() {
    let mut bad_name = default_realtime_midi_spec(1, "   ", JackMidiPortDirection::Input, 64);
    assert!(validate_buffer_spec(&bad_name).is_err());

    bad_name.port_name = String::from("ok");
    bad_name.buffer_frames = 0;
    assert!(validate_buffer_spec(&bad_name).is_err());

    bad_name.buffer_frames = 64;
    bad_name.max_event_bytes = bad_name.max_total_bytes + 1;
    assert!(validate_buffer_spec(&bad_name).is_err());
}

#[test]
fn test_cycle_summary_with_missing_snapshot() {
    let spec_a = default_realtime_midi_spec(1, "port_a", JackMidiPortDirection::Input, 128);
    let spec_b = default_realtime_midi_spec(2, "port_b", JackMidiPortDirection::Output, 128);
    let snap_a = JackMidiBufferSnapshot {
        port_id: 1,
        cycle_index: 3,
        buffer_frames: 128,
        declared_lost_events: 0,
        events: vec![sample_event(1, 0, 3, 0x90, 1)],
    };

    let summary = validate_jack_midi_cycle(&[spec_a, spec_b], &[snap_a]);
    assert!(!summary.is_all_compliant());
    assert_eq!(summary.total_ports, 2);
    assert_eq!(summary.compliant_ports, 1);
    assert_eq!(summary.non_compliant_ports, 1);
    assert_eq!(summary.total_accepted_events, 1);
    assert_eq!(summary.total_accepted_bytes, 3);
    assert_eq!(summary.total_violations, 1);
    assert!(
        summary
            .port_reports
            .get(&2)
            .map(|r| {
                r.violations
                    .iter()
                    .any(|v| v.kind == JackMidiViolationKind::MissingSnapshot)
            })
            .unwrap_or(false)
    );
}
