use super::*;

#[test]
fn boundary_policy_validates_and_rejects_forbidden_flags() -> Result<(), SandboxIpcError> {
    let policy = SandboxBoundaryPolicy {
        extension_id: String::from("studio.eq-pro.v1"),
        isolation_tier: ProcessIsolationTier::SubprocessStrict,
        allowed_capabilities: SandboxCapabilityFlags::from_bits(
            SandboxCapabilityFlags::AUDIO_STEREO_IO | SandboxCapabilityFlags::TRANSPORT_READONLY,
        ),
        max_memory_bytes: 64 * 1024 * 1024,
        max_block_frames: 2048,
        allow_ipc_channels: 2,
    };
    policy.validate()?;
    assert!(policy.permits_capability(SandboxCapabilityFlags::AUDIO_STEREO_IO));
    assert!(!policy.permits_capability(SandboxCapabilityFlags::MIDI_EVENTS));
    assert!(!policy.permits_capability(SandboxCapabilityFlags::FORBIDDEN_NETWORK));
    assert_eq!(policy.isolation_tier.label_zh(), "严格子进程隔离");
    assert_eq!(policy.policy_digest_hex().len(), 64);

    let in_proc = SandboxBoundaryPolicy {
        isolation_tier: ProcessIsolationTier::InProcessDenied,
        ..policy.clone()
    };
    assert_eq!(
        in_proc.validate(),
        Err(SandboxIpcError::BoundaryViolation {
            reason: "禁止以进程内模式承载外部扩展",
        })
    );

    let with_fs = SandboxBoundaryPolicy {
        allowed_capabilities: SandboxCapabilityFlags::from_bits(
            SandboxCapabilityFlags::FORBIDDEN_FILESYSTEM,
        ),
        ..policy.clone()
    };
    assert!(matches!(
        with_fs.validate(),
        Err(SandboxIpcError::BoundaryViolation { .. })
    ));

    let with_net = SandboxBoundaryPolicy {
        allowed_capabilities: SandboxCapabilityFlags::from_bits(
            SandboxCapabilityFlags::FORBIDDEN_NETWORK,
        ),
        ..policy.clone()
    };
    assert!(matches!(
        with_net.validate(),
        Err(SandboxIpcError::BoundaryViolation { .. })
    ));

    let with_subproc = SandboxBoundaryPolicy {
        allowed_capabilities: SandboxCapabilityFlags::from_bits(
            SandboxCapabilityFlags::FORBIDDEN_SUBPROCESS,
        ),
        ..policy.clone()
    };
    assert!(matches!(
        with_subproc.validate(),
        Err(SandboxIpcError::BoundaryViolation { .. })
    ));

    let with_dylib = SandboxBoundaryPolicy {
        allowed_capabilities: SandboxCapabilityFlags::from_bits(
            SandboxCapabilityFlags::FORBIDDEN_DYNAMIC_LIB,
        ),
        ..policy.clone()
    };
    assert!(matches!(
        with_dylib.validate(),
        Err(SandboxIpcError::BoundaryViolation { .. })
    ));

    let bad_id = SandboxBoundaryPolicy {
        extension_id: String::from("../escape"),
        ..policy
    };
    assert_eq!(bad_id.validate(), Err(SandboxIpcError::InvalidExtensionId));
    Ok(())
}

#[test]
fn shm_ring_header_roundtrip_and_tamper_rejection() -> Result<(), SandboxIpcError> {
    let header = ShmRingHeader::new(64, 512, 1001, 2002, 9, 0)?;
    assert_eq!(header.slot_index(65), 1);
    let encoded = header.encode();
    let decoded = ShmRingHeader::decode(&encoded)?;
    assert_eq!(decoded, header);

    let mut bad_magic = encoded;
    bad_magic[0] ^= 0xFF;
    assert_eq!(
        ShmRingHeader::decode(&bad_magic),
        Err(SandboxIpcError::InvalidMagic)
    );

    let mut bad_ver = encoded;
    bad_ver[8] = 9;
    assert_eq!(
        ShmRingHeader::decode(&bad_ver),
        Err(SandboxIpcError::UnsupportedVersion {
            actual: 9,
            expected: IPC_PROTOCOL_VERSION,
        })
    );

    let mut bad_crc = encoded;
    bad_crc[20] ^= 0x01;
    assert!(matches!(
        ShmRingHeader::decode(&bad_crc),
        Err(SandboxIpcError::ChecksumMismatch { .. })
    ));

    assert!(matches!(
        ShmRingHeader::new(6, 512, 1, 2, 1, 0),
        Err(SandboxIpcError::InvalidRingCapacity { capacity: 6 })
    ));
    assert!(matches!(
        ShmRingHeader::decode(&encoded[..10]),
        Err(SandboxIpcError::FrameHeaderTruncated {
            actual: 10,
            expected: RING_HEADER_SIZE_BYTES,
        })
    ));
    Ok(())
}

#[test]
fn spsc_atomic_ring_reserve_commit_and_corruption_detection() -> Result<(), SandboxIpcError> {
    let ring = SpscAtomicRing::new(4)?;
    assert_eq!(ring.capacity(), 4);
    assert_eq!(ring.available_to_write()?, 4);
    assert_eq!(ring.available_to_read()?, 0);
    assert_eq!(
        ring.try_commit_read(),
        Err(SandboxIpcError::RingBufferEmpty)
    );

    for expected_slot in 0..4usize {
        let (slot, seq) = ring.try_reserve_write()?;
        assert_eq!(slot, expected_slot);
        assert_eq!(seq, (expected_slot + 1) as u64);
    }
    assert_eq!(ring.available_to_write()?, 0);
    assert_eq!(
        ring.try_reserve_write(),
        Err(SandboxIpcError::RingBufferFull {
            used: 4,
            capacity: 4,
        })
    );
    assert_eq!(ring.stats().drop_count, 1);

    for expected_slot in 0..4usize {
        let (slot, idx) = ring.try_commit_read()?;
        assert_eq!(slot, expected_slot);
        assert_eq!(idx, expected_slot as u64);
    }
    assert_eq!(ring.available_to_read()?, 0);

    ring.inject_corrupted_indices(1, 3);
    assert_eq!(
        ring.validate_indices(),
        Err(SandboxIpcError::AtomicIndexCorrupted {
            write_index: 1,
            read_index: 3,
            capacity: 4,
        })
    );

    ring.inject_corrupted_indices(10, 2);
    assert!(matches!(
        ring.validate_indices(),
        Err(SandboxIpcError::AtomicIndexCorrupted { .. })
    ));

    ring.reset();
    assert_eq!(ring.stats().used_slots, 0);
    assert_eq!(ring.stats().drop_count, 0);
    Ok(())
}

#[test]
fn frame_codec_crc32_and_sequence_validation() -> Result<(), SandboxIpcError> {
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let frame = IpcMessageFrame::new(IpcFrameKind::AudioBlock, 7, b"stereo-block".to_vec())?;
    frame.validate_monotonic_sequence(6)?;
    assert_eq!(
        frame.validate_monotonic_sequence(7),
        Err(SandboxIpcError::SequenceRegression {
            previous: 7,
            current: 7,
        })
    );

    let encoded = frame.encode()?;
    let decoded = IpcMessageFrame::decode(&encoded)?;
    assert_eq!(decoded, frame);

    let mut bad_payload = encoded.clone();
    if let Some(last) = bad_payload.last_mut() {
        *last ^= 0xAA;
    }
    assert!(matches!(
        IpcMessageFrame::decode(&bad_payload),
        Err(SandboxIpcError::ChecksumMismatch { .. })
    ));

    let mut bad_kind = encoded.clone();
    bad_kind[10] = 99;
    assert_eq!(
        IpcMessageFrame::decode(&bad_kind),
        Err(SandboxIpcError::UnknownFrameKind { raw: 99 })
    );

    assert!(matches!(
        IpcMessageFrame::decode(&encoded[..encoded.len() - 1]),
        Err(SandboxIpcError::PayloadLengthMismatch { .. })
    ));
    Ok(())
}

#[test]
fn watchdog_timeout_degradation_backoff_and_recovery() -> Result<(), SandboxIpcError> {
    let config = WatchdogConfig {
        heartbeat_interval_ms: 100,
        heartbeat_timeout_ms: 500,
        max_missed_beats: 2,
        initial_backoff_ms: 200,
        max_backoff_ms: 1_000,
        max_restart_attempts: 3,
    };
    let mut wd = HeartbeatWatchdog::new(config, 1_000)?;
    assert_eq!(wd.state(), SandboxHealthState::Healthy);
    assert_eq!(wd.state().label_zh(), "正常运行");
    wd.ensure_data_plane_open()?;
    wd.record_ping(1_100)?;
    assert_eq!(wd.evaluate_tick(1_400)?, WatchdogDecision::Continue);

    assert_eq!(
        wd.evaluate_tick(1_500)?,
        WatchdogDecision::EnterDegraded { missed_beats: 1 }
    );
    assert_eq!(wd.state(), SandboxHealthState::Degraded);
    assert_eq!(wd.state().label_zh(), "降级旁通");

    wd.record_pong(1_550)?;
    assert_eq!(wd.state(), SandboxHealthState::Healthy);
    assert_eq!(wd.missed_beats(), 0);
    assert_eq!(wd.total_recoveries(), 1);

    assert_eq!(
        wd.evaluate_tick(2_050)?,
        WatchdogDecision::EnterDegraded { missed_beats: 1 }
    );
    assert_eq!(
        wd.evaluate_tick(2_100)?,
        WatchdogDecision::ScheduleRestart {
            attempt: 1,
            delay_ms: 200,
        }
    );
    assert_eq!(wd.next_restart_allowed_ms(), 2_300);
    assert_eq!(wd.state(), SandboxHealthState::Restarting);

    assert_eq!(
        wd.evaluate_tick(2_200)?,
        WatchdogDecision::ScheduleRestart {
            attempt: 2,
            delay_ms: 400,
        }
    );
    assert_eq!(
        wd.evaluate_tick(2_300)?,
        WatchdogDecision::ScheduleRestart {
            attempt: 3,
            delay_ms: 800,
        }
    );
    assert_eq!(
        wd.evaluate_tick(2_400)?,
        WatchdogDecision::IsolateFault { attempts: 3 }
    );
    assert_eq!(wd.state(), SandboxHealthState::FaultIsolated);
    assert_eq!(
        wd.ensure_data_plane_open(),
        Err(SandboxIpcError::IsolationStateBlocked)
    );
    assert_eq!(
        wd.mark_restart_attempt(2_500),
        Err(SandboxIpcError::RestartBudgetExhausted {
            attempts: 3,
            max_attempts: 3,
        })
    );

    wd.manual_recover(3_000)?;
    assert_eq!(wd.state(), SandboxHealthState::Healthy);
    assert_eq!(wd.restart_attempts(), 0);
    assert_eq!(wd.total_timeouts(), 6);
    assert!(wd.total_recoveries() >= 2);
    wd.force_isolate(3_100);
    assert_eq!(wd.state(), SandboxHealthState::FaultIsolated);
    Ok(())
}

#[test]
fn crash_isolation_snapshot_and_audit_ledger_integrity() -> Result<(), SandboxIpcError> {
    let mut ledger = SandboxAuditLedger::new();
    assert!(ledger.is_empty());
    let first_seq = ledger.record(1_000, AuditEventKind::SessionStarted, 1);
    assert_eq!(first_seq, 1);
    ledger.record(1_100, AuditEventKind::BoundaryChecked, 0);
    ledger.record(1_500, AuditEventKind::HeartbeatTimeout, 4);
    ledger.record(1_900, AuditEventKind::CrashIsolated, 7);
    assert_eq!(ledger.len(), 4);
    assert_eq!(ledger.ledger_digest_hex().len(), 64);

    let ring = SpscAtomicRing::new(8)?;
    let _ = ring.try_reserve_write()?;
    let stats = ring.stats();
    let recent = ledger.recent(4);
    let mut snapshot = CrashIsolationSnapshot::new(
        String::from("studio.compressor.v2"),
        1_900,
        SandboxHealthState::FaultIsolated,
        42,
        stats,
        3,
        5,
        String::from("心跳持续超时，已隔离扩展进程"),
        recent,
    )?;
    assert!(snapshot.verify_integrity());
    snapshot.missed_beats = 99;
    assert!(!snapshot.verify_integrity());

    let mut overflow_events = Vec::new();
    let mut i = 0u64;
    while i <= MAX_CRASH_SNAPSHOT_EVENTS as u64 {
        overflow_events.push(AuditLogEntry {
            event_seq: i + 1,
            timestamp_ms: 2_000 + i,
            kind: AuditEventKind::FrameRejected,
            detail_code: 2,
        });
        i += 1;
    }
    assert!(matches!(
        CrashIsolationSnapshot::new(
            String::from("studio.compressor.v2"),
            2_100,
            SandboxHealthState::FaultIsolated,
            43,
            stats,
            3,
            5,
            String::from("事件数量超限"),
            overflow_events,
        ),
        Err(SandboxIpcError::SnapshotEventOverflow { .. })
    ));
    Ok(())
}

#[test]
fn error_display_messages_are_pure_chinese() {
    let errors = [
        SandboxIpcError::InvalidMagic,
        SandboxIpcError::UnsupportedVersion {
            actual: 2,
            expected: 1,
        },
        SandboxIpcError::InvalidRingCapacity { capacity: 3 },
        SandboxIpcError::RingBufferFull {
            used: 4,
            capacity: 4,
        },
        SandboxIpcError::RingBufferEmpty,
        SandboxIpcError::AtomicIndexCorrupted {
            write_index: 1,
            read_index: 2,
            capacity: 4,
        },
        SandboxIpcError::FrameHeaderTruncated {
            actual: 4,
            expected: 28,
        },
        SandboxIpcError::PayloadTooLarge {
            size: 70_000,
            limit: 65_536,
        },
        SandboxIpcError::PayloadLengthMismatch {
            declared: 10,
            actual: 9,
        },
        SandboxIpcError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        SandboxIpcError::UnknownFrameKind { raw: 99 },
        SandboxIpcError::SequenceRegression {
            previous: 5,
            current: 4,
        },
        SandboxIpcError::InvalidWatchdogConfig,
        SandboxIpcError::InvalidBackoffConfig,
        SandboxIpcError::HeartbeatTimeRegression {
            last_ms: 10,
            now_ms: 5,
        },
        SandboxIpcError::BoundaryViolation {
            reason: "越权访问"
        },
        SandboxIpcError::InvalidExtensionId,
        SandboxIpcError::RestartBudgetExhausted {
            attempts: 5,
            max_attempts: 5,
        },
        SandboxIpcError::IsolationStateBlocked,
        SandboxIpcError::SnapshotEventOverflow {
            count: 33,
            limit: 32,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.bytes().any(|b| b.is_ascii_alphabetic()));
    }
}
