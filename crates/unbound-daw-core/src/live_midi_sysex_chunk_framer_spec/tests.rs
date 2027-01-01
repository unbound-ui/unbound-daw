use super::*;

#[test]
fn test_default_helpers_and_byte_classifiers() {
    assert_eq!(sysex_start_byte(), 0xF0);
    assert_eq!(sysex_end_byte(), 0xF7);
    assert_eq!(default_max_chunk_bytes(), 64);
    assert_eq!(default_max_message_bytes(), 65_536);
    assert_eq!(default_timeout_ms(), 2_000);

    assert!(is_valid_data_byte(0x00));
    assert!(is_valid_data_byte(0x7F));
    assert!(!is_valid_data_byte(0x80));
    assert!(!is_valid_data_byte(0xF0));

    assert!(is_realtime_byte(0xF8));
    assert!(is_realtime_byte(0xFF));
    assert!(!is_realtime_byte(0xF7));

    assert!(is_non_realtime_status_byte(0x80));
    assert!(is_non_realtime_status_byte(0x90));
    assert!(is_non_realtime_status_byte(0xF6));
    assert!(!is_non_realtime_status_byte(0x7F));
    assert!(!is_non_realtime_status_byte(0xF0));
    assert!(!is_non_realtime_status_byte(0xF7));
    assert!(!is_non_realtime_status_byte(0xF8));
}

#[test]
fn test_manufacturer_id_standard_and_extended_parsing() {
    let Ok(roland) = ManufacturerId::standard(0x41) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(roland.encoded_len(), 1);
    assert_eq!(roland.category(), ManufacturerCategory::Commercial);

    let Ok(edu) = ManufacturerId::standard(0x7D) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(edu.category(), ManufacturerCategory::EducationalDevelopment);

    let Ok(unrt) = ManufacturerId::standard(0x7E) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(unrt.category(), ManufacturerCategory::UniversalNonRealtime);

    let Ok(urt) = ManufacturerId::standard(0x7F) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(urt.category(), ManufacturerCategory::UniversalRealtime);

    let Ok(ext) = ManufacturerId::extended(0x01, 0x2A) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(ext.encoded_len(), 3);
    assert_eq!(ext.category(), ManufacturerCategory::Commercial);

    let mut encoded = Vec::new();
    ext.encode_into(&mut encoded);
    assert_eq!(encoded, vec![0x00, 0x01, 0x2A]);

    assert_eq!(
        ManufacturerId::parse(&[0x43, 0x10, 0x20]),
        Ok((ManufacturerId::Standard(0x43), 1))
    );
    assert_eq!(
        ManufacturerId::parse(&[0x00, 0x01, 0x2A, 0x55]),
        Ok((ManufacturerId::Extended(0x01, 0x2A), 3))
    );

    assert_eq!(
        ManufacturerId::standard(0x00),
        Err(SysExFramerError::InvalidStandardManufacturerId { byte: 0x00 })
    );
    assert_eq!(
        ManufacturerId::standard(0x80),
        Err(SysExFramerError::InvalidStandardManufacturerId { byte: 0x80 })
    );
    assert_eq!(
        ManufacturerId::extended(0x00, 0x00),
        Err(SysExFramerError::InvalidExtendedManufacturerId {
            high: 0x00,
            low: 0x00,
        })
    );
    assert_eq!(
        ManufacturerId::extended(0x80, 0x01),
        Err(SysExFramerError::InvalidExtendedManufacturerId {
            high: 0x80,
            low: 0x01,
        })
    );
    assert_eq!(
        ManufacturerId::parse(&[]),
        Err(SysExFramerError::EmptyManufacturerSection)
    );
    assert_eq!(
        ManufacturerId::parse(&[0x00, 0x21]),
        Err(SysExFramerError::TruncatedExtendedManufacturerId { available_bytes: 2 })
    );
}

#[test]
fn test_seven_bit_payload_validation_rejects_high_bit() {
    assert_eq!(validate_seven_bit_payload(&[0x00, 0x3F, 0x7F]), Ok(()));
    let err = validate_seven_bit_payload(&[0x10, 0x20, 0x81, 0x05]);
    assert_eq!(
        err,
        Err(SysExFramerError::InvalidDataByte {
            index: 2,
            byte: 0x81,
        })
    );

    let Ok(mfr) = ManufacturerId::standard(0x41) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(
        SysExMessage::new(mfr, vec![0x01, 0xF0, 0x02]),
        Err(SysExFramerError::InvalidDataByte {
            index: 1,
            byte: 0xF0,
        })
    );
}

#[test]
fn test_chunk_framing_and_reassembly_roundtrip() {
    let config = SysExChunkFramerConfig {
        max_chunk_bytes: 4,
        max_message_bytes: 64,
        timeout_ms: 1_000,
        inter_chunk_delay_us: 500,
    };
    let Ok(mfr) = ManufacturerId::extended(0x00, 0x21) else {
        assert_eq!(0, 1);
        return;
    };
    let payload = vec![0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16];
    let Ok(msg) = SysExMessage::new(mfr, payload) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(msg.wire_len(), 12);

    let Ok(chunks) = frame_sysex_message(&msg, &config) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[0].kind, SysExChunkKind::Start);
    assert_eq!(chunks[0].sequence_index, 0);
    assert_eq!(chunks[0].total_chunks, 3);
    assert_eq!(chunks[0].bytes, vec![0xF0, 0x00, 0x00, 0x21]);
    assert_eq!(chunks[1].kind, SysExChunkKind::Continue);
    assert_eq!(chunks[1].bytes, vec![0x10, 0x11, 0x12, 0x13]);
    assert_eq!(chunks[2].kind, SysExChunkKind::End);
    assert_eq!(chunks[2].bytes, vec![0x14, 0x15, 0x16, 0xF7]);

    let Ok(mut reassembler) = SysExReassembler::new(config) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(reassembler.config(), config);
    assert_eq!(reassembler.state(), ReassemblerState::Idle);
    assert_eq!(reassembler.started_at_ms(), None);

    let mut all_events = Vec::new();
    for (idx, chunk) in chunks.iter().enumerate() {
        let evs = reassembler.feed_chunk(chunk, (idx as u64 + 1) * 10);
        all_events.extend(evs);
    }

    assert_eq!(all_events, vec![SysExEvent::Completed(msg)]);
    assert_eq!(reassembler.state(), ReassemblerState::Idle);
    assert_eq!(reassembler.buffered_len(), 0);
    assert_eq!(reassembler.telemetry().completed_messages, 1);
}

#[test]
fn test_single_chunk_framing() {
    let config = SysExChunkFramerConfig::default();
    let Ok(mfr) = ManufacturerId::standard(0x7E) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(msg) = SysExMessage::new(mfr, vec![0x7F, 0x06, 0x01]) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(chunks) = frame_sysex_message(&msg, &config) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].kind, SysExChunkKind::Single);
    assert_eq!(chunks[0].bytes, vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]);
}

#[test]
fn test_realtime_interleaving_does_not_interrupt_sysex_state_machine() {
    let config = SysExChunkFramerConfig::default();
    let Ok(mut reassembler) = SysExReassembler::new(config) else {
        assert_eq!(0, 1);
        return;
    };

    let idle_rt = reassembler.feed_byte(0xF8, 1);
    assert_eq!(
        idle_rt,
        vec![SysExEvent::Realtime(SystemRealtimeMessage::TimingClock)]
    );

    let stream = [
        0xF0, 0x00, 0xF8, 0x01, 0xF9, 0x22, 0xFA, 0x10, 0xFB, 0x20, 0xFC, 0x30, 0xFD, 0x40, 0xFE,
        0x50, 0xFF, 0xF7,
    ];
    let events = reassembler.feed_slice(&stream, 100);

    let target_realtime = [
        SystemRealtimeMessage::TimingClock,
        SystemRealtimeMessage::UndefinedF9,
        SystemRealtimeMessage::Start,
        SystemRealtimeMessage::Continue,
        SystemRealtimeMessage::Stop,
        SystemRealtimeMessage::UndefinedFd,
        SystemRealtimeMessage::ActiveSensing,
        SystemRealtimeMessage::SystemReset,
    ];
    for (idx, rt) in target_realtime.iter().enumerate() {
        assert_eq!(SystemRealtimeMessage::from_byte(rt.to_byte()), Some(*rt));
        assert_eq!(events[idx], SysExEvent::Realtime(*rt));
    }

    let Ok(target_mfr) = ManufacturerId::extended(0x01, 0x22) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(target_msg) = SysExMessage::new(target_mfr, vec![0x10, 0x20, 0x30, 0x40, 0x50]) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(events.len(), 9);
    assert_eq!(events[8], SysExEvent::Completed(target_msg));
    assert_eq!(reassembler.state(), ReassemblerState::Idle);
    assert_eq!(reassembler.telemetry().completed_messages, 1);
    assert_eq!(reassembler.telemetry().realtime_while_idle, 1);
    assert_eq!(reassembler.telemetry().realtime_interleaved_during_sysex, 8);
}

#[test]
fn test_non_realtime_status_and_nested_start_abort_in_progress_sysex() {
    let config = SysExChunkFramerConfig::default();
    let Ok(mut reassembler) = SysExReassembler::new(config) else {
        assert_eq!(0, 1);
        return;
    };

    let ev1 = reassembler.feed_slice(&[0xF0, 0x41, 0x10, 0x90], 10);
    assert_eq!(
        ev1,
        vec![SysExEvent::Aborted(
            SysExAbortReason::InterruptedByStatusByte { status: 0x90 }
        )]
    );
    assert_eq!(reassembler.state(), ReassemblerState::Idle);
    assert_eq!(reassembler.telemetry().aborted_status_interrupt, 1);

    let stray = reassembler.feed_slice(&[0x12, 0xF7, 0xB0], 20);
    assert_eq!(
        stray,
        vec![
            SysExEvent::IgnoredStrayByte(0x12),
            SysExEvent::IgnoredStrayByte(0xF7),
            SysExEvent::IgnoredStrayByte(0xB0),
        ]
    );
    assert_eq!(reassembler.telemetry().ignored_stray_bytes, 3);

    let nested = reassembler.feed_slice(&[0xF0, 0x41, 0x01, 0xF0, 0x43, 0x09, 0xF7], 30);
    assert_eq!(nested.len(), 2);
    assert_eq!(
        nested[0],
        SysExEvent::Aborted(SysExAbortReason::NestedStartOverwroteInProgress)
    );
    let Ok(mfr) = ManufacturerId::standard(0x43) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(target_msg) = SysExMessage::new(mfr, vec![0x09]) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(nested[1], SysExEvent::Completed(target_msg));
    assert_eq!(reassembler.telemetry().aborted_nested_start, 1);
    assert_eq!(reassembler.telemetry().completed_messages, 1);
}

#[test]
fn test_buffer_overflow_protection_and_recovery() {
    let config = SysExChunkFramerConfig {
        max_chunk_bytes: 4,
        max_message_bytes: 6,
        timeout_ms: 500,
        inter_chunk_delay_us: 100,
    };
    let Ok(mfr) = ManufacturerId::standard(0x41) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(too_large) = SysExMessage::new(mfr, vec![0x01, 0x02, 0x03, 0x04]) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(
        frame_sysex_message(&too_large, &config),
        Err(SysExFramerError::MessageExceedsLimit {
            wire_bytes: 7,
            limit_bytes: 6,
        })
    );

    let Ok(mut reassembler) = SysExReassembler::new(config) else {
        assert_eq!(0, 1);
        return;
    };
    let overflow_events = reassembler.feed_slice(&[0xF0, 0x41, 0x01, 0x02, 0x03, 0x04, 0xF7], 50);
    assert_eq!(
        overflow_events,
        vec![
            SysExEvent::Aborted(SysExAbortReason::BufferOverflow { limit_bytes: 6 }),
            SysExEvent::IgnoredStrayByte(0xF7),
        ]
    );
    assert_eq!(reassembler.state(), ReassemblerState::Idle);
    assert_eq!(reassembler.telemetry().aborted_overflow, 1);

    let recovery = reassembler.feed_slice(&[0xF0, 0x41, 0x01, 0x02, 0x03, 0xF7], 60);
    let Ok(valid_msg) = SysExMessage::new(mfr, vec![0x01, 0x02, 0x03]) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(recovery, vec![SysExEvent::Completed(valid_msg)]);
    assert_eq!(reassembler.telemetry().completed_messages, 1);
}

#[test]
fn test_timeout_abort_ignores_realtime_keepalive_and_recovers() {
    let config = SysExChunkFramerConfig {
        max_chunk_bytes: 8,
        max_message_bytes: 32,
        timeout_ms: 250,
        inter_chunk_delay_us: 100,
    };
    let Ok(mut reassembler) = SysExReassembler::new(config) else {
        assert_eq!(0, 1);
        return;
    };

    assert!(
        reassembler
            .feed_slice(&[0xF0, 0x41, 0x10], 1_000)
            .is_empty()
    );
    assert_eq!(reassembler.state(), ReassemblerState::Receiving);
    assert_eq!(reassembler.started_at_ms(), Some(1_000));
    assert_eq!(reassembler.buffered_len(), 3);

    let rt_ev = reassembler.feed_byte(0xF8, 1_200);
    assert_eq!(
        rt_ev,
        vec![SysExEvent::Realtime(SystemRealtimeMessage::TimingClock)]
    );
    assert_eq!(reassembler.check_timeout(1_249), None);

    let timeout_ev = reassembler.check_timeout(1_250);
    assert_eq!(
        timeout_ev,
        Some(SysExEvent::Aborted(SysExAbortReason::Timeout {
            elapsed_ms: 250,
            limit_ms: 250,
        }))
    );
    assert_eq!(reassembler.state(), ReassemblerState::Idle);
    assert_eq!(reassembler.telemetry().aborted_timeout, 1);

    assert!(
        reassembler
            .feed_slice(&[0xF0, 0x41, 0x20], 2_000)
            .is_empty()
    );
    let late_frame = reassembler.feed_slice(&[0xF0, 0x7F, 0x01, 0xF7], 2_500);
    let Ok(urt) = ManufacturerId::standard(0x7F) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(target_msg) = SysExMessage::new(urt, vec![0x01]) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(
        late_frame,
        vec![
            SysExEvent::Aborted(SysExAbortReason::Timeout {
                elapsed_ms: 500,
                limit_ms: 250,
            }),
            SysExEvent::Completed(target_msg),
        ]
    );
    assert_eq!(reassembler.telemetry().aborted_timeout, 2);
    assert_eq!(reassembler.telemetry().completed_messages, 1);
}

#[test]
fn test_malformed_frames_and_chinese_error_messages() {
    let config = SysExChunkFramerConfig::default();
    let Ok(mut reassembler) = SysExReassembler::new(config) else {
        assert_eq!(0, 1);
        return;
    };

    let empty_frame = reassembler.feed_slice(&[0xF0, 0xF7], 10);
    assert_eq!(
        empty_frame,
        vec![SysExEvent::Aborted(SysExAbortReason::MalformedFrame {
            reason: SysExFramerError::EmptyManufacturerSection,
        })]
    );

    let short_ext = reassembler.feed_slice(&[0xF0, 0x00, 0x12, 0xF7], 20);
    assert_eq!(
        short_ext,
        vec![SysExEvent::Aborted(SysExAbortReason::MalformedFrame {
            reason: SysExFramerError::TruncatedExtendedManufacturerId { available_bytes: 2 },
        })]
    );
    assert_eq!(reassembler.telemetry().aborted_malformed, 2);

    let invalid_configs = [
        SysExChunkFramerConfig {
            max_chunk_bytes: 2,
            ..config
        },
        SysExChunkFramerConfig {
            max_message_bytes: 2,
            ..config
        },
        SysExChunkFramerConfig {
            max_chunk_bytes: 64,
            max_message_bytes: 32,
            ..config
        },
        SysExChunkFramerConfig {
            timeout_ms: 0,
            ..config
        },
    ];
    for cfg in invalid_configs {
        let Err(err) = SysExReassembler::new(cfg) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(!err.to_string().is_empty());
        assert!(
            err.to_string()
                .chars()
                .any(|c| c >= '\u{4E00}' && c <= '\u{9FFF}')
        );
    }

    let sample_errors = [
        SysExFramerError::InvalidDataByte {
            index: 0,
            byte: 0x99,
        },
        SysExFramerError::InvalidStandardManufacturerId { byte: 0x00 },
        SysExFramerError::InvalidExtendedManufacturerId {
            high: 0x00,
            low: 0x00,
        },
        SysExFramerError::EmptyManufacturerSection,
        SysExFramerError::TruncatedExtendedManufacturerId { available_bytes: 1 },
        SysExFramerError::MessageExceedsLimit {
            wire_bytes: 100,
            limit_bytes: 64,
        },
    ];
    for err in sample_errors {
        let text = err.to_string();
        assert_eq!(text, err.message_zh());
        assert!(text.chars().any(|c| c >= '\u{4E00}' && c <= '\u{9FFF}'));
    }
}
