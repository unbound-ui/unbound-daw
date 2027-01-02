use std::collections::{BTreeMap, BTreeSet};

use super::{
    ChecksumMode, ChecksumWindow, FeedOutcome, ManufacturerId, PacingConfig, RealtimeByte,
    ReassemblyState, SysexChunkStatus, SysexError, SysexPacketizer, SysexReassembler,
    SysexTransport, UmpSysEx7Word, UmpSysEx8Word, build_pacing_plan_report, compute_progress,
    compute_roland_checksum, verify_roland_checksum,
};

#[test]
fn test_din5_chunk_pacing_and_reassembly_roundtrip() {
    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    cfg.max_chunk_payload_bytes = 8;
    cfg.inter_chunk_delay_us = 15_000;
    let packetizer = SysexPacketizer::new(cfg.clone()).ok();
    assert!(packetizer.is_some());
    let Some(packetizer) = packetizer else {
        return;
    };

    let mut payload = vec![0x41, 0x10, 0x00, 0x00, 0x77, 0x12];
    for i in 0..20u8 {
        payload.push(i & 0x7F);
    }
    let chunks = packetizer.packetize(&payload, 1_000).ok();
    assert!(chunks.is_some());
    let Some(chunks) = chunks else {
        return;
    };
    assert!(chunks.len() >= 3);
    assert!(chunks[1].scheduled_time_us >= chunks[0].scheduled_time_us + 15_000);

    let plan = build_pacing_plan_report(&chunks, &cfg);
    assert_eq!(plan.chunk_count, chunks.len());
    assert!(plan.summary_zh().contains("经典 DIN-5"));

    let mut reassembler = SysexReassembler::new(cfg).ok();
    assert!(reassembler.is_some());
    let Some(ref mut reassembler) = reassembler else {
        return;
    };
    let mut completed = None;
    for chunk in &chunks {
        let outcomes = reassembler.feed_chunk(chunk).ok();
        assert!(outcomes.is_some());
        if let Some(list) = outcomes {
            for item in list {
                if let FeedOutcome::Completed(msg) = item {
                    completed = Some(msg);
                }
            }
        }
    }
    assert_eq!(reassembler.state(), ReassemblyState::Completed);
    let Some(msg) = completed else {
        assert!(false);
        return;
    };
    assert_eq!(msg.manufacturer, ManufacturerId::Single(0x41));
    assert_eq!(msg.manufacturer.vendor_name_zh(), "Roland（罗兰）");
    assert_eq!(msg.raw_payload, payload);
}

#[test]
fn test_din5_realtime_interleave_lossless_passthrough() {
    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    cfg.max_chunk_payload_bytes = 6;
    cfg.allow_realtime_interleave = true;
    let Ok(packetizer) = SysexPacketizer::new(cfg.clone()) else {
        assert!(false);
        return;
    };

    let payload = vec![0x43, 0x10, 0x4C, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06];
    let mut rt_schedule = BTreeMap::new();
    rt_schedule.insert(0, vec![RealtimeByte::Start, RealtimeByte::TimingClock]);
    rt_schedule.insert(1, vec![RealtimeByte::Continue, RealtimeByte::Stop]);

    let Ok(chunks) = packetizer.packetize_with_realtime(&payload, 0, &rt_schedule) else {
        assert!(false);
        return;
    };

    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    let mut rt_seen = Vec::new();
    let mut final_msg = None;
    for chunk in &chunks {
        let Ok(list) = reassembler.feed_chunk(chunk) else {
            assert!(false);
            return;
        };
        for item in list {
            match item {
                FeedOutcome::RealtimePassed(rt) => rt_seen.push(rt),
                FeedOutcome::Completed(msg) => final_msg = Some(msg),
                _ => {}
            }
        }
    }
    assert_eq!(
        rt_seen,
        vec![
            RealtimeByte::Start,
            RealtimeByte::TimingClock,
            RealtimeByte::Continue,
            RealtimeByte::Stop,
        ]
    );
    let Some(msg) = final_msg else {
        assert!(false);
        return;
    };
    assert_eq!(msg.raw_payload, payload);
    assert_eq!(msg.realtime_passed_through, rt_seen);
}

#[test]
fn test_usb_midi1_cin_framing_and_realtime_passthrough() {
    let cfg = PacingConfig::default_for_transport(SysexTransport::UsbMidi1);
    let Ok(packetizer) = SysexPacketizer::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    let payload = vec![0x7E, 0x7F, 0x06, 0x01, 0x02, 0x03];
    let mut rt_schedule = BTreeMap::new();
    rt_schedule.insert(1, vec![RealtimeByte::TimingClock]);

    let Ok(chunks) = packetizer.packetize_with_realtime(&payload, 500, &rt_schedule) else {
        assert!(false);
        return;
    };
    assert!(chunks.iter().all(|c| c.wire_bytes.len() % 4 == 0));

    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    let mut got_rt = false;
    let mut got_msg = None;
    for chunk in &chunks {
        let Ok(list) = reassembler.feed_chunk(chunk) else {
            assert!(false);
            return;
        };
        for item in list {
            match item {
                FeedOutcome::RealtimePassed(RealtimeByte::TimingClock) => got_rt = true,
                FeedOutcome::Completed(msg) => got_msg = Some(msg),
                _ => {}
            }
        }
    }
    assert!(got_rt);
    let Some(msg) = got_msg else {
        assert!(false);
        return;
    };
    assert!(msg.manufacturer.is_universal_non_realtime());
    assert_eq!(msg.raw_payload, payload);
}

#[test]
fn test_midi2_ump_sysex7_roundtrip() {
    let cfg = PacingConfig::default_for_transport(SysexTransport::Midi2UmpSysEx7);
    let Ok(packetizer) = SysexPacketizer::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    let payload = vec![0x00, 0x20, 0x29, 0x02, 0x0D, 0x0E, 0x10, 0x11, 0x12, 0x13];
    let Ok(chunks) = packetizer.packetize(&payload, 100) else {
        assert!(false);
        return;
    };
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].status, SysexChunkStatus::Start);
    assert_eq!(chunks[1].status, SysexChunkStatus::End);

    let Ok(word) = UmpSysEx7Word::from_bytes(&chunks[0].wire_bytes) else {
        assert!(false);
        return;
    };
    let Ok((grp, st, data)) = word.decode() else {
        assert!(false);
        return;
    };
    assert_eq!(grp, 0);
    assert_eq!(st, SysexChunkStatus::Start);
    assert_eq!(data.len(), 6);

    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    let mut final_msg = None;
    for chunk in &chunks {
        let Ok(list) = reassembler.feed_chunk(chunk) else {
            assert!(false);
            return;
        };
        for item in list {
            if let FeedOutcome::Completed(msg) = item {
                final_msg = Some(msg);
            }
        }
    }
    let Some(msg) = final_msg else {
        assert!(false);
        return;
    };
    assert_eq!(msg.manufacturer, ManufacturerId::Extended(0x00, 0x20, 0x29));
    assert_eq!(msg.manufacturer.vendor_name_zh(), "Novation");
    assert_eq!(msg.raw_payload, payload);
}

#[test]
fn test_midi2_ump_sysex8_eight_bit_payload_and_stream_id() {
    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Midi2UmpSysEx8);
    cfg.stream_id = 7;
    let Ok(packetizer) = SysexPacketizer::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    let mut payload = vec![0x7F, 0x01, 0x02];
    payload.extend_from_slice(&[0x80, 0x95, 0xAB, 0xCD, 0xEF, 0xFF, 0x00, 0x42]);
    payload.extend_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);

    let Ok(chunks) = packetizer.packetize(&payload, 0) else {
        assert!(false);
        return;
    };
    assert_eq!(chunks.len(), 2);
    let Ok(word) = UmpSysEx8Word::from_bytes(&chunks[0].wire_bytes) else {
        assert!(false);
        return;
    };
    let Ok((_grp, stream_id, _st, _data)) = word.decode() else {
        assert!(false);
        return;
    };
    assert_eq!(stream_id, 7);

    let Ok(mut reassembler) = SysexReassembler::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    reassembler.set_expected_stream_id(Some(7));
    let mut completed = None;
    for chunk in &chunks {
        let Ok(list) = reassembler.feed_chunk(chunk) else {
            assert!(false);
            return;
        };
        for item in list {
            if let FeedOutcome::Completed(msg) = item {
                completed = Some(msg);
            }
        }
    }
    let Some(msg) = completed else {
        assert!(false);
        return;
    };
    assert!(msg.manufacturer.is_universal_realtime());
    assert_eq!(msg.raw_payload, payload);

    let Ok(mut bad_reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    bad_reassembler.set_expected_stream_id(Some(9));
    let err = bad_reassembler.feed_chunk(&chunks[0]).err();
    assert!(matches!(
        err,
        Some(SysexError::InvalidStreamId {
            expected: 9,
            actual: 7
        })
    ));
}

#[test]
fn test_roland_7bit_checksum_pass_and_fail() {
    let body = [0x12, 0x00, 0x00, 0x40, 0x01];
    let Ok(chk) = compute_roland_checksum(&body) else {
        assert!(false);
        return;
    };
    assert_eq!(verify_roland_checksum(&body, chk), Ok(()));
    let bad_err = verify_roland_checksum(&body, chk ^ 0x01).err();
    assert!(matches!(bad_err, Some(SysexError::ChecksumMismatch { .. })));

    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    cfg.checksum_mode = ChecksumMode::Roland7Bit;
    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    reassembler.set_checksum_window(Some(ChecksumWindow {
        start_offset: 1,
        end_offset: 6,
    }));

    let mut frame = vec![0xF0, 0x41];
    frame.extend_from_slice(&body);
    frame.push(chk);
    frame.push(0xF7);

    let Ok(outcomes) = reassembler.feed_stream(&frame, 100) else {
        assert!(false);
        return;
    };
    assert_eq!(outcomes.len(), 1);
    if let FeedOutcome::Completed(msg) = &outcomes[0] {
        assert!(msg.checksum_verified);
        assert_eq!(msg.checksum_value, Some(chk));
    } else {
        assert!(false);
    }

    frame[6] = chk ^ 0x0F;
    let err = reassembler.feed_stream(&frame, 200).err();
    assert!(matches!(err, Some(SysexError::ChecksumMismatch { .. })));
    let report = reassembler.audit_report(250);
    assert_eq!(report.checksum_pass_count, 1);
    assert_eq!(report.checksum_fail_count, 1);
}

#[test]
fn test_manufacturer_id_validation_and_allowlist() {
    assert!(ManufacturerId::Single(0x00).validate().is_err());
    assert!(
        ManufacturerId::Extended(0x00, 0x00, 0x00)
            .validate()
            .is_err()
    );
    assert!(
        ManufacturerId::Extended(0x00, 0x80, 0x01)
            .validate()
            .is_err()
    );
    assert_eq!(ManufacturerId::Extended(0x00, 0x21, 0x09).byte_len(), 3);

    let cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    let mut allowed = BTreeSet::new();
    allowed.insert(ManufacturerId::Single(0x41));
    reassembler.set_allowed_manufacturers(allowed);

    let denied_frame = [0xF0, 0x43, 0x10, 0x01, 0xF7];
    let err = reassembler.feed_stream(&denied_frame, 10).err();
    assert!(matches!(
        err,
        Some(SysexError::DisallowedManufacturer {
            id: ManufacturerId::Single(0x43)
        })
    ));
}

#[test]
fn test_reassembly_timeout_and_buffer_overflow_protection() {
    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    cfg.reassembly_timeout_us = 10_000;
    cfg.max_frame_bytes = 6;
    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };

    assert!(reassembler.feed_byte(0xF0, 1_000).is_ok());
    assert!(reassembler.feed_byte(0x41, 2_000).is_ok());
    let timeout_err = reassembler.check_timeout(20_000).err();
    assert!(matches!(
        timeout_err,
        Some(SysexError::ReassemblyTimeout { .. })
    ));
    assert_eq!(reassembler.state(), ReassemblyState::Aborted);

    reassembler.reset();
    assert_eq!(reassembler.state(), ReassemblyState::Idle);
    assert!(reassembler.feed_byte(0xF0, 0).is_ok());
    for i in 0..6u8 {
        assert!(reassembler.feed_byte(0x41 + i, 10).is_ok());
    }
    let overflow_err = reassembler.feed_byte(0x01, 20).err();
    assert!(matches!(
        overflow_err,
        Some(SysexError::BufferOverflow {
            limit: 6,
            attempted: 7
        })
    ));
    let report = reassembler.audit_report(30);
    assert_eq!(report.dropped_frames, 2);
}

#[test]
fn test_packetize_framed_and_sequence_mismatch_detection() {
    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Midi2UmpSysEx7);
    cfg.max_chunk_payload_bytes = 4;
    let Ok(packetizer) = SysexPacketizer::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    let full = [0xF0, 0x41, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0xF7];
    let Ok(chunks) = packetizer.packetize_framed(&full, 0) else {
        assert!(false);
        return;
    };
    assert_eq!(chunks.len(), 2);

    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    assert!(reassembler.feed_chunk(&chunks[0]).is_ok());
    let mut bad_chunk = chunks[1].clone();
    bad_chunk.sequence = 5;
    let err = reassembler.feed_chunk(&bad_chunk).err();
    assert!(matches!(
        err,
        Some(SysexError::SequenceMismatch {
            expected: 1,
            actual: 5
        })
    ));
}

#[test]
fn test_unexpected_eox_ignored_noise_and_chinese_diagnostics() {
    let cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    let Ok(mut reassembler) = SysexReassembler::new(cfg) else {
        assert!(false);
        return;
    };
    let noise = reassembler.feed_byte(0x22, 0).ok();
    assert_eq!(noise, Some(FeedOutcome::IgnoredNoise(0x22)));

    let err = reassembler.feed_byte(0xF7, 10).err();
    assert!(matches!(err, Some(SysexError::UnexpectedEndOfFrame)));
    if let Some(e) = err {
        assert!(e.to_string().contains("意外的 SysEx 终帧标记 0xF7"));
    }

    let progress = compute_progress(50, 100, 2, 4, 20_000);
    assert!((progress.percent_complete - 50.0).abs() < 0.001);
    assert_eq!(progress.estimated_remaining_us, 20_000);
    assert!(progress.summary_zh().contains("传输进度"));

    let report = reassembler.audit_report(100_000);
    assert!(report.summary_zh().contains("审计报告"));
}

#[test]
fn test_disallowed_realtime_and_config_validation_errors() {
    let mut cfg = PacingConfig::default_for_transport(SysexTransport::Din5);
    cfg.allow_realtime_interleave = false;
    let Ok(packetizer) = SysexPacketizer::new(cfg.clone()) else {
        assert!(false);
        return;
    };
    let mut rt_schedule = BTreeMap::new();
    rt_schedule.insert(0, vec![RealtimeByte::TimingClock]);
    let err = packetizer
        .packetize_with_realtime(&[0x41, 0x01, 0x02], 0, &rt_schedule)
        .err();
    assert!(matches!(
        err,
        Some(SysexError::RealtimeInterleaveDisallowed { byte: 0xF8 })
    ));

    cfg.max_chunk_payload_bytes = 0;
    assert!(matches!(
        SysexPacketizer::new(cfg).err(),
        Some(SysexError::InvalidConfig { .. })
    ));

    let mut bad_ump7 = PacingConfig::default_for_transport(SysexTransport::Midi2UmpSysEx7);
    bad_ump7.max_chunk_payload_bytes = 7;
    assert!(matches!(
        bad_ump7.validate().err(),
        Some(SysexError::InvalidConfig { .. })
    ));
}
