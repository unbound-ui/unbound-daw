use super::*;

#[test]
fn test_config_validation_rejects_invalid_bounds() {
    let mut cfg = SysExTransferManager::default_config();
    assert!(cfg.validate().is_ok());

    cfg.max_chunk_bytes = 4;
    assert!(matches!(
        cfg.validate(),
        Err(SysExError::InvalidConfig { .. })
    ));

    cfg = SysExTransferManager::default_config();
    cfg.inter_chunk_delay_us = 100;
    assert!(matches!(
        cfg.validate(),
        Err(SysExError::InvalidConfig { .. })
    ));

    cfg = SysExTransferManager::default_config();
    cfg.wire_baud_bps = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SysExError::InvalidConfig { .. })
    ));

    cfg = SysExTransferManager::default_config();
    cfg.receiver_buffer_bytes = 32;
    assert!(matches!(
        cfg.validate(),
        Err(SysExError::BufferCapacityExceeded { .. })
    ));
}

#[test]
fn test_checksum_modes_and_frame_verification() -> Result<(), SysExError> {
    let mgr = SysExTransferManager::new();
    let payload: Vec<u8> = vec![0x41, 0x10, 0x16, 0x12, 0x00, 0x01, 0x02, 0x03];

    let roland_sum = compute_checksum(&payload, ChecksumMode::Roland7Bit);
    assert!(roland_sum <= 0x7F);
    let (roland_frame, _) = build_chunk_frame(&payload, ChecksumMode::Roland7Bit, true);
    let decoded = mgr.verify_chunk_frame(&roland_frame, ChecksumMode::Roland7Bit, true)?;
    assert_eq!(decoded, payload);

    let mut corrupted = roland_frame.clone();
    corrupted[2] ^= 0x01;
    assert!(matches!(
        mgr.verify_chunk_frame(&corrupted, ChecksumMode::Roland7Bit, true),
        Err(SysExError::ChecksumMismatch { .. })
    ));

    let (xor_frame, xor_sum) = build_chunk_frame(&payload, ChecksumMode::Xor7Bit, true);
    assert!(xor_sum <= 0x7F);
    let xor_decoded = mgr.verify_chunk_frame(&xor_frame, ChecksumMode::Xor7Bit, true)?;
    assert_eq!(xor_decoded, payload);

    let (raw_frame, _) = build_chunk_frame(&payload, ChecksumMode::None, false);
    let raw_decoded = mgr.verify_chunk_frame(&raw_frame, ChecksumMode::None, false)?;
    assert_eq!(raw_decoded, payload);
    Ok(())
}

#[test]
fn test_chunking_throttle_and_full_reassembly() -> Result<(), SysExError> {
    let mut mgr = SysExTransferManager::new();
    let mut cfg = SysExTransferManager::default_config();
    cfg.max_chunk_bytes = 8;
    cfg.inter_chunk_delay_us = 5_000;
    cfg.receiver_buffer_bytes = 64;
    cfg.policy = ThrottlePolicy::WireTimeAdaptive;

    let payload: Vec<u8> = (0u8..20).collect();
    let sid = mgr.create_session(&payload, cfg.clone(), 1_000)?;
    assert_eq!(mgr.get_session_stats(sid)?.total_chunks, 3);

    let estimated = mgr.estimate_total_duration_us(sid)?;
    assert!(estimated >= 15_000);

    let first = mgr.poll_next_chunk(sid, 1_000)?;
    let Some(ticket0) = first else {
        return Err(SysExError::ChunkNotFound { sequence: 0 });
    };
    assert_eq!(ticket0.sequence, 0);
    assert_eq!(ticket0.attempt, 1);

    assert!(mgr.poll_next_chunk(sid, 1_100)?.is_none());

    let phase0 = mgr.ack_chunk(sid, 0, 2_000)?;
    assert_eq!(phase0, SessionPhase::Streaming);

    assert!(mgr.poll_next_chunk(sid, 2_500)?.is_none());

    let second = mgr.poll_next_chunk(sid, ticket0.next_allowed_after_us)?;
    let Some(ticket1) = second else {
        return Err(SysExError::ChunkNotFound { sequence: 1 });
    };
    assert_eq!(ticket1.sequence, 1);
    mgr.ack_chunk(sid, 1, ticket1.scheduled_at_us + 500)?;

    let third = mgr.poll_next_chunk(sid, ticket1.next_allowed_after_us)?;
    let Some(ticket2) = third else {
        return Err(SysExError::ChunkNotFound { sequence: 2 });
    };
    assert_eq!(ticket2.sequence, 2);
    let final_phase = mgr.ack_chunk(sid, 2, ticket2.scheduled_at_us + 500)?;
    assert_eq!(final_phase, SessionPhase::Completed);

    let reassembled = mgr.reassemble_acked_payload(sid)?;
    assert_eq!(reassembled, payload);
    assert_eq!(mgr.get_session_stats(sid)?.acked_chunks, 3);
    assert_eq!(mgr.get_session_stats(sid)?.retransmissions, 0);
    Ok(())
}

#[test]
fn test_nack_retry_backoff_and_exhaustion() -> Result<(), SysExError> {
    let mut mgr = SysExTransferManager::new();
    let mut cfg = SysExTransferManager::default_config();
    cfg.max_chunk_bytes = 8;
    cfg.inter_chunk_delay_us = 1_000;
    cfg.max_retries = 2;
    cfg.backoff_multiplier = 2;
    cfg.policy = ThrottlePolicy::FixedDelay;
    cfg.receiver_buffer_bytes = 64;

    let sid = mgr.create_session(&[1, 2, 3, 4, 5, 6, 7, 8], cfg, 0)?;

    let Some(t1) = mgr.poll_next_chunk(sid, 0)? else {
        return Err(SysExError::ChunkNotFound { sequence: 0 });
    };
    assert_eq!(t1.attempt, 1);

    let st1 = mgr.nack_chunk(sid, 0, NackReason::ChecksumMismatch, 100)?;
    assert_eq!(st1, ChunkState::Retrying);

    assert!(mgr.poll_next_chunk(sid, 1_500)?.is_none());

    let Some(t2) = mgr.poll_next_chunk(sid, 2_500)? else {
        return Err(SysExError::ChunkNotFound { sequence: 0 });
    };
    assert_eq!(t2.attempt, 2);
    assert_eq!(mgr.get_session_stats(sid)?.retransmissions, 1);
    assert_eq!(mgr.get_session_stats(sid)?.checksum_failures, 1);

    let st2 = mgr.nack_chunk(sid, 0, NackReason::BufferOverflow, 2_600)?;
    assert_eq!(st2, ChunkState::Retrying);

    let Some(t3) = mgr.poll_next_chunk(sid, 10_000)? else {
        return Err(SysExError::ChunkNotFound { sequence: 0 });
    };
    assert_eq!(t3.attempt, 3);

    let err = mgr.nack_chunk(sid, 0, NackReason::Timeout, 10_500);
    assert!(matches!(
        err,
        Err(SysExError::RetryExhausted {
            sequence: 0,
            max_retries: 2
        })
    ));
    assert_eq!(mgr.get_session_phase(sid)?, SessionPhase::Aborted);
    Ok(())
}

#[test]
fn test_timeout_scan_and_pause_resume() -> Result<(), SysExError> {
    let mut mgr = SysExTransferManager::new();
    let mut cfg = SysExTransferManager::default_config();
    cfg.max_chunk_bytes = 8;
    cfg.inter_chunk_delay_us = 1_000;
    cfg.ack_timeout_us = 5_000;
    cfg.max_retries = 1;
    cfg.policy = ThrottlePolicy::FixedDelay;
    cfg.receiver_buffer_bytes = 64;

    let framed = vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7];
    let sid = mgr.create_session_from_framed(&framed, cfg, 0)?;

    let Some(t1) = mgr.poll_next_chunk(sid, 0)? else {
        return Err(SysExError::ChunkNotFound { sequence: 0 });
    };
    assert_eq!(t1.ack_deadline_us, 5_000);

    let empty = mgr.scan_timeouts(sid, 4_000)?;
    assert!(empty.is_empty());

    let timed = mgr.scan_timeouts(sid, 6_000)?;
    assert_eq!(timed, vec![0]);
    assert_eq!(mgr.get_session_stats(sid)?.timeout_events, 1);

    mgr.pause_session(sid)?;
    assert!(matches!(
        mgr.poll_next_chunk(sid, 20_000),
        Err(SysExError::InvalidPhase {
            phase: SessionPhase::Paused,
            ..
        })
    ));

    mgr.resume_session(sid, 20_000)?;
    let Some(t2) = mgr.poll_next_chunk(sid, 20_000)? else {
        return Err(SysExError::ChunkNotFound { sequence: 0 });
    };
    assert_eq!(t2.attempt, 2);
    assert_eq!(mgr.ack_chunk(sid, 0, 21_000)?, SessionPhase::Completed);

    assert!(mgr.active_session_ids().is_empty());
    let stats = mgr.remove_session(sid)?;
    assert_eq!(stats.acked_chunks, 1);
    assert_eq!(stats.retransmissions, 1);
    Ok(())
}

#[test]
fn test_rejects_invalid_7bit_and_framing() {
    let mut mgr = SysExTransferManager::new();
    let cfg = SysExTransferManager::default_config();

    assert!(matches!(
        mgr.create_session(&[], cfg.clone(), 0),
        Err(SysExError::EmptyPayload)
    ));
    assert!(matches!(
        mgr.create_session(&[0x01, 0x80, 0x02], cfg.clone(), 0),
        Err(SysExError::InvalidDataByte {
            index: 1,
            byte: 0x80
        })
    ));
    assert!(matches!(
        mgr.create_session_from_framed(&[0xF1, 0x01, 0xF7], cfg, 0),
        Err(SysExError::InvalidFraming)
    ));
}
