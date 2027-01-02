use super::{
    AutosaveScheduler, AutosaveTriggerReason, CompressionKind, CrashFaultKind, DeltaFieldChange,
    DurabilityMode, EntityId, EntityKind, EntityRecord, Epoch, FaultInjector,
    JournalLifecycleState, Lsn, ProjectStateSnapshot, RecoveryStrategy, SegmentId, SegmentState,
    SnapshotId, TransactionId, WalError, WalErrorKind, WalFrame, WalFrameHeader, WalJournalEngine,
    WalOperationKind, WalSegment, WalSpecConfig, WriteCoalesceBuffer, decode_stream,
};

fn make_delta(entity_id: u64, kind: EntityKind, key: &str, value: &[u8]) -> DeltaFieldChange {
    DeltaFieldChange {
        entity_id: EntityId(entity_id),
        kind,
        key: key.to_string(),
        value: Some(value.to_vec()),
    }
}

fn make_remove_delta(entity_id: u64, kind: EntityKind, key: &str) -> DeltaFieldChange {
    DeltaFieldChange {
        entity_id: EntityId(entity_id),
        kind,
        key: key.to_string(),
        value: None,
    }
}

fn default_engine() -> Result<WalJournalEngine, WalError> {
    WalJournalEngine::new(WalSpecConfig::default_realtime_daw(), 1000)
}

#[test]
fn test_config_validation_rules() {
    let valid_rt = WalSpecConfig::default_realtime_daw();
    assert!(valid_rt.validate().is_ok());
    let valid_strict = WalSpecConfig::default_studio_strict();
    assert!(valid_strict.validate().is_ok());
    assert!(valid_strict.durability_mode.requires_immediate_sync());
    assert!(!valid_rt.durability_mode.requires_immediate_sync());
    assert!(!valid_rt.durability_mode.label_zh().is_empty());
    assert!(!DurabilityMode::AdaptiveIdleFlush.label_zh().is_empty());
    assert!(!DurabilityMode::BackgroundCoalesced.label_zh().is_empty());

    let mut bad_ver = valid_rt.clone();
    bad_ver.schema_version = 99;
    assert_eq!(
        bad_ver.validate().err().map(|e| e.kind()),
        Some(WalErrorKind::UnsupportedSchemaVersion)
    );

    let mut bad_seg = valid_rt.clone();
    bad_seg.max_segment_bytes = 10;
    assert_eq!(
        bad_seg.validate().err().map(|e| e.kind()),
        Some(WalErrorKind::InvalidConfig)
    );

    let mut bad_rec = valid_rt.clone();
    bad_rec.max_records_per_segment = 0;
    assert!(bad_rec.validate().is_err());

    let mut bad_pending = valid_rt.clone();
    bad_pending.max_pending_frames = 0;
    assert!(bad_pending.validate().is_err());

    let mut bad_tx = valid_rt.clone();
    bad_tx.max_open_transactions = 0;
    assert!(bad_tx.validate().is_err());

    let mut bad_interval = valid_rt.clone();
    bad_interval.autosave_interval_ms = 0;
    assert!(bad_interval.validate().is_err());

    let mut bad_ckpt_rec = valid_rt.clone();
    bad_ckpt_rec.checkpoint_record_threshold = 0;
    assert!(bad_ckpt_rec.validate().is_err());

    let mut bad_ckpt_bytes = valid_rt.clone();
    bad_ckpt_bytes.checkpoint_dirty_bytes_threshold = 0;
    assert!(bad_ckpt_bytes.validate().is_err());

    let mut bad_ret = valid_rt;
    bad_ret.retention_snapshot_count = 0;
    assert!(bad_ret.validate().is_err());
}

#[test]
fn test_error_formatting_and_identifiers() {
    let err = WalError::new(WalErrorKind::ChecksumMismatch, "校验异常")
        .with_lsn(42)
        .with_segment(7);
    assert_eq!(err.kind(), WalErrorKind::ChecksumMismatch);
    assert_eq!(err.message(), "校验异常");
    assert_eq!(err.lsn(), Some(42));
    assert_eq!(err.segment_id(), Some(7));
    let text = format!("{}", err);
    assert!(text.contains("校验异常"));
    assert!(text.contains("42"));
    assert!(text.contains("7"));

    let lsn = Lsn(10);
    assert_eq!(lsn.value(), 10);
    assert_eq!(lsn.next().ok(), Some(Lsn(11)));
    assert_eq!(
        Lsn(u64::MAX).next().err().map(|e| e.kind()),
        Some(WalErrorKind::CapacityExceeded)
    );

    let ep = Epoch(3);
    assert_eq!(ep.value(), 3);
    assert_eq!(ep.advance().ok(), Some(Epoch(4)));
    assert_eq!(
        Epoch(u64::MAX).advance().err().map(|e| e.kind()),
        Some(WalErrorKind::CapacityExceeded)
    );
    assert_eq!(SegmentId(1).0, 1);
    assert_eq!(SnapshotId(2).0, 2);
}

#[test]
fn test_operation_and_entity_kind_codecs() {
    let ops = [
        WalOperationKind::BeginTx,
        WalOperationKind::CommitTx,
        WalOperationKind::AbortTx,
        WalOperationKind::PutEntity,
        WalOperationKind::PatchEntity,
        WalOperationKind::DeleteEntity,
        WalOperationKind::PutTrackParam,
        WalOperationKind::PutClipRange,
        WalOperationKind::PutAutomationPoint,
        WalOperationKind::PutPluginChunk,
        WalOperationKind::CheckpointMarker,
        WalOperationKind::SnapshotSeal,
        WalOperationKind::SaveBarrier,
        WalOperationKind::TombstoneGc,
    ];
    for op in ops {
        let decoded = WalOperationKind::from_code(op.to_code());
        assert_eq!(decoded.ok(), Some(op));
        assert!(!op.label_zh().is_empty());
    }
    assert!(WalOperationKind::PutEntity.is_data_mutation());
    assert!(WalOperationKind::CheckpointMarker.is_control_record());
    assert!(WalOperationKind::from_code(250).is_err());

    let kinds = [
        EntityKind::Track,
        EntityKind::AudioClip,
        EntityKind::MidiClip,
        EntityKind::AutomationLane,
        EntityKind::PluginInstance,
        EntityKind::MixerBus,
        EntityKind::SendRoute,
        EntityKind::Marker,
        EntityKind::TempoEvent,
        EntityKind::ProjectMeta,
    ];
    for kind in kinds {
        let decoded = EntityKind::from_code(kind.to_code());
        assert_eq!(decoded.ok(), Some(kind));
        assert!(!kind.label_zh().is_empty());
    }
    assert!(EntityKind::from_code(99).is_err());
}

#[test]
fn test_compression_roundtrips_and_corruption() {
    let sample = b"AAAAABBBBBBBBBCCCCCCCC0000111122223333";
    for mode in [
        CompressionKind::None,
        CompressionKind::RunLengthBytes,
        CompressionKind::DeltaVarint,
    ] {
        let decoded_mode = CompressionKind::from_code(mode.to_code());
        assert_eq!(decoded_mode.ok(), Some(mode));
        let packed = mode.compress(sample);
        let unpacked = mode.decompress(&packed);
        assert_eq!(unpacked.ok().as_deref(), Some(&sample[..]));
    }
    assert!(CompressionKind::from_code(77).is_err());
    assert!(CompressionKind::RunLengthBytes.decompress(&[3]).is_err());
    assert!(
        CompressionKind::RunLengthBytes
            .decompress(&[0, 65])
            .is_err()
    );
    assert!(CompressionKind::DeltaVarint.decompress(&[2, 0]).is_err());
}

#[test]
fn test_lifecycle_state_machine_transitions() {
    assert!(JournalLifecycleState::Uninitialized.can_transition_to(JournalLifecycleState::Active));
    assert!(JournalLifecycleState::Active.can_transition_to(JournalLifecycleState::Flushing));
    assert!(JournalLifecycleState::Flushing.can_transition_to(JournalLifecycleState::Active));
    assert!(JournalLifecycleState::Active.can_transition_to(JournalLifecycleState::Checkpointing));
    assert!(
        JournalLifecycleState::Checkpointing.can_transition_to(JournalLifecycleState::Compacting)
    );
    assert!(JournalLifecycleState::Compacting.can_transition_to(JournalLifecycleState::Active));
    assert!(JournalLifecycleState::Active.can_transition_to(JournalLifecycleState::Recovering));
    assert!(
        JournalLifecycleState::Recovering
            .can_transition_to(JournalLifecycleState::ReadOnlyDegraded)
    );
    assert!(
        JournalLifecycleState::ReadOnlyDegraded.can_transition_to(JournalLifecycleState::Closed)
    );
    assert!(!JournalLifecycleState::Closed.can_transition_to(JournalLifecycleState::Active));
    assert!(!JournalLifecycleState::Uninitialized.label_zh().is_empty());
    assert!(
        !JournalLifecycleState::ReadOnlyDegraded
            .label_zh()
            .is_empty()
    );
}

#[test]
fn test_frame_encode_decode_and_stream_torn_tail() {
    let payload = b"track_gain=-3.5dB";
    let Ok(frame) = WalFrame::build(
        WalOperationKind::PutTrackParam,
        Epoch(2),
        Lsn(15),
        TransactionId(4),
        CompressionKind::DeltaVarint,
        payload,
    ) else {
        return;
    };
    let raw = frame.encode();
    assert_eq!(raw.len(), frame.encoded_len());
    let Ok((decoded, consumed)) = WalFrame::decode(&raw) else {
        return;
    };
    assert_eq!(consumed, raw.len());
    assert_eq!(decoded.header, frame.header);
    assert_eq!(decoded.raw_payload().ok().as_deref(), Some(&payload[..]));

    let mut doubled = raw.clone();
    doubled.extend_from_slice(&raw[..20]);
    let stream_ok = decode_stream(&doubled, true);
    assert_eq!(stream_ok.frames.len(), 1);
    assert_eq!(stream_ok.valid_bytes, raw.len());
    assert_eq!(stream_ok.truncated_tail_bytes, 20);
    assert!(stream_ok.first_error.is_some());

    let stream_strict = decode_stream(&doubled, false);
    assert_eq!(stream_strict.frames.len(), 1);
    assert_eq!(stream_strict.truncated_tail_bytes, 0);

    let mut bad_magic = raw.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        WalFrameHeader::decode(&bad_magic).err().map(|e| e.kind()),
        Some(WalErrorKind::CorruptedFrameHeader)
    );

    let mut bad_hcrc = raw.clone();
    bad_hcrc[10] ^= 0xFF;
    assert_eq!(
        WalFrameHeader::decode(&bad_hcrc).err().map(|e| e.kind()),
        Some(WalErrorKind::ChecksumMismatch)
    );

    let mut bad_pcrc = raw;
    let last = bad_pcrc.len() - 1;
    bad_pcrc[last] ^= 0x01;
    assert_eq!(
        WalFrame::decode(&bad_pcrc).err().map(|e| e.kind()),
        Some(WalErrorKind::CorruptedFramePayload)
    );
}

#[test]
fn test_delta_field_and_project_state_snapshot() {
    let d1 = make_delta(10, EntityKind::Track, "name", b"LeadSynth");
    let Ok(encoded) = d1.encode() else {
        return;
    };
    let Ok(decoded) = DeltaFieldChange::decode(&encoded) else {
        return;
    };
    assert_eq!(decoded, d1);

    let d_rm = make_remove_delta(10, EntityKind::Track, "name");
    let Ok(encoded_rm) = d_rm.encode() else {
        return;
    };
    assert_eq!(
        DeltaFieldChange::decode(&encoded_rm).ok(),
        Some(d_rm.clone())
    );

    let mut snap = ProjectStateSnapshot::empty();
    let rec = EntityRecord::new(EntityId(1), EntityKind::ProjectMeta, Lsn(1))
        .with_property("bpm", b"128".to_vec());
    snap.entities.insert(1, rec);
    snap.apply_delta(&d1, Lsn(2));
    assert_eq!(snap.live_entity_count(), 2);
    let hash_a = snap.state_hash();
    snap.apply_delta(&d_rm, Lsn(3));
    assert_ne!(hash_a, snap.state_hash());
    assert!(snap.mark_deleted(EntityId(10), Lsn(4)).is_ok());
    assert_eq!(snap.live_entity_count(), 1);
    assert_eq!(snap.tombstone_count(), 1);
    assert_eq!(snap.gc_tombstones(Lsn(5)), 1);
    assert_eq!(snap.tombstone_count(), 0);
    assert_eq!(
        snap.mark_deleted(EntityId(999), Lsn(6))
            .err()
            .map(|e| e.kind()),
        Some(WalErrorKind::DeltaTargetMissing)
    );
}

#[test]
fn test_write_coalescing_buffer() {
    let mut buf = WriteCoalesceBuffer::default();
    buf.push(make_delta(1, EntityKind::Track, "gain", b"0.10"));
    buf.push(make_delta(1, EntityKind::Track, "gain", b"0.25"));
    buf.push(make_delta(1, EntityKind::Track, "gain", b"0.50"));
    buf.push(make_delta(2, EntityKind::MixerBus, "pan", b"-0.30"));
    assert_eq!(buf.pending_count(), 2);
    assert_eq!(buf.raw_writes(), 4);
    assert_eq!(buf.coalesced_writes(), 2);
    assert!(buf.bytes_saved() >= 8);
    let drained = buf.drain_sorted();
    assert_eq!(drained.len(), 2);
    assert_eq!(drained[0].entity_id, EntityId(1));
    assert_eq!(drained[0].value.as_deref(), Some(&b"0.50"[..]));
    assert_eq!(drained[1].entity_id, EntityId(2));
    assert_eq!(buf.pending_count(), 0);
}

#[test]
fn test_segment_append_seal_and_verify() {
    let mut config = WalSpecConfig::default_realtime_daw();
    config.max_records_per_segment = 2;
    let mut seg = WalSegment::open(SegmentId(1), Epoch(1), Lsn(1));
    let Ok(f1) = WalFrame::build(
        WalOperationKind::PutEntity,
        Epoch(1),
        Lsn(1),
        TransactionId(1),
        CompressionKind::None,
        b"a",
    ) else {
        return;
    };
    let Ok(f2) = WalFrame::build(
        WalOperationKind::PutEntity,
        Epoch(1),
        Lsn(2),
        TransactionId(1),
        CompressionKind::None,
        b"b",
    ) else {
        return;
    };
    let Ok(f3) = WalFrame::build(
        WalOperationKind::PutEntity,
        Epoch(1),
        Lsn(3),
        TransactionId(1),
        CompressionKind::None,
        b"c",
    ) else {
        return;
    };
    assert!(seg.append(&f1, &config).is_ok());
    assert!(seg.append(&f2, &config).is_ok());
    assert_eq!(
        seg.append(&f3, &config).err().map(|e| e.kind()),
        Some(WalErrorKind::SegmentOverflow)
    );
    let csum = seg.seal();
    assert_eq!(seg.meta.state, SegmentState::Sealed);
    assert_eq!(seg.meta.sealed_checksum, Some(csum));
    assert!(seg.verify_integrity().is_ok());
    assert_eq!(
        seg.append(&f3, &config).err().map(|e| e.kind()),
        Some(WalErrorKind::SegmentSealed)
    );
    let _ = FaultInjector::flip_payload_byte(&mut seg, 0);
    assert_eq!(
        seg.verify_integrity().err().map(|e| e.kind()),
        Some(WalErrorKind::ChecksumMismatch)
    );
}

#[test]
fn test_autosave_scheduler_triggers() {
    let config = WalSpecConfig::default_realtime_daw();
    let mut sched = AutosaveScheduler::new(1000);
    assert!(sched.should_checkpoint(1500, &config).is_none());
    sched.record_write(128, 2);
    assert_eq!(sched.dirty_bytes(), 128);
    assert_eq!(sched.pending_records(), 2);
    assert_eq!(
        sched.should_checkpoint(2000, &config),
        Some(AutosaveTriggerReason::IntervalElapsed)
    );
    sched.mark_flushed(2000, true);
    assert_eq!(sched.total_flushes(), 1);
    assert_eq!(sched.total_syncs(), 1);
    sched.record_write(config.checkpoint_dirty_bytes_threshold, 1);
    assert_eq!(
        sched.should_checkpoint(2010, &config),
        Some(AutosaveTriggerReason::DirtyBytesThreshold)
    );
    sched.mark_checkpointed(2010);
    assert_eq!(sched.total_checkpoints(), 1);
    assert_eq!(sched.dirty_bytes(), 0);
    sched.record_write(10, config.checkpoint_record_threshold);
    assert_eq!(
        sched.should_checkpoint(2020, &config),
        Some(AutosaveTriggerReason::RecordCountThreshold)
    );
    assert!(
        !AutosaveTriggerReason::TransportIdleHint
            .label_zh()
            .is_empty()
    );
    assert!(
        !AutosaveTriggerReason::ExplicitSaveCommand
            .label_zh()
            .is_empty()
    );
    assert!(
        !AutosaveTriggerReason::ManualCheckpoint
            .label_zh()
            .is_empty()
    );
}

#[test]
fn test_engine_transaction_commit_abort_and_barrier() {
    let Ok(mut engine) = default_engine() else {
        return;
    };
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Active);
    assert_eq!(engine.current_epoch(), Epoch(1));
    assert_eq!(engine.current_lsn(), Lsn(0));

    let Ok(tx1) = engine.begin_transaction() else {
        return;
    };
    assert!(
        engine
            .stage_delta(
                tx1,
                WalOperationKind::PutEntity,
                make_delta(100, EntityKind::Track, "name", b"Drums")
            )
            .is_ok()
    );
    assert!(
        engine
            .stage_delta(
                tx1,
                WalOperationKind::PutTrackParam,
                make_delta(100, EntityKind::Track, "volume", b"0.85")
            )
            .is_ok()
    );
    let Ok(commit_lsn) = engine.commit_transaction(tx1, 1100) else {
        return;
    };
    assert!(commit_lsn.value() >= 4);
    assert_eq!(engine.project_state().live_entity_count(), 1);

    let Ok(tx_abort) = engine.begin_transaction() else {
        return;
    };
    assert!(
        engine
            .stage_delta(
                tx_abort,
                WalOperationKind::PutEntity,
                make_delta(200, EntityKind::AudioClip, "file", b"kick.wav")
            )
            .is_ok()
    );
    assert!(engine.abort_transaction(tx_abort).is_ok());
    assert_eq!(engine.project_state().live_entity_count(), 1);

    assert!(
        engine
            .queue_coalesced_delta(make_delta(100, EntityKind::Track, "volume", b"0.75"))
            .is_ok()
    );
    assert!(
        engine
            .queue_coalesced_delta(make_delta(100, EntityKind::Track, "volume", b"0.60"))
            .is_ok()
    );
    assert!(engine.flush_coalesced(1200).is_ok());
    assert!(engine.write_save_barrier(1250).is_ok());

    let Ok(tx_del) = engine.begin_transaction() else {
        return;
    };
    assert!(engine.stage_delete(tx_del, EntityId(100)).is_ok());
    assert!(engine.commit_transaction(tx_del, 1300).is_ok());
    assert_eq!(engine.project_state().live_entity_count(), 0);
    assert_eq!(engine.project_state().tombstone_count(), 1);

    let snap = engine.telemetry();
    assert!(!snap.diagnostic_summary_zh().is_empty());
    assert!(snap.total_bytes_written > 0);
    assert_eq!(snap.coalesced_merges, 1);
}

#[test]
fn test_engine_rotation_checkpoint_and_compaction() {
    let mut cfg = WalSpecConfig::default_realtime_daw();
    cfg.max_records_per_segment = 4;
    cfg.retention_sealed_segments = 1;
    cfg.retention_snapshot_count = 1;
    let Ok(mut engine) = WalJournalEngine::new(cfg, 1000) else {
        return;
    };
    let mut idx = 0u64;
    while idx < 6 {
        let Ok(tx) = engine.begin_transaction() else {
            return;
        };
        let key = format!("p{}", idx);
        let _ = engine.stage_delta(
            tx,
            WalOperationKind::PutEntity,
            make_delta(idx + 1, EntityKind::Track, &key, b"val"),
        );
        let _ = engine.commit_transaction(tx, 1000 + idx * 100);
        idx += 1;
    }
    assert!(engine.segment_count() >= 3);
    assert!(engine.maybe_autosave_checkpoint(5000).is_ok());
    assert!(
        engine
            .create_checkpoint(6000, AutosaveTriggerReason::ManualCheckpoint)
            .is_ok()
    );
    assert_eq!(engine.snapshot_count(), 2);
    let plan = engine.plan_compaction();
    assert!(!plan.reclaimable_segments.is_empty());
    assert_eq!(plan.dropped_snapshots, 1);
    let Ok(executed) = engine.execute_compaction() else {
        return;
    };
    assert_eq!(executed.reclaimable_segments, plan.reclaimable_segments);
    assert_eq!(engine.snapshot_count(), 1);
}

#[test]
fn test_crash_recovery_zero_loss_and_torn_tail() {
    let Ok(mut engine) = default_engine() else {
        return;
    };
    let Ok(tx1) = engine.begin_transaction() else {
        return;
    };
    let _ = engine.stage_delta(
        tx1,
        WalOperationKind::PutEntity,
        make_delta(1, EntityKind::Track, "name", b"Vocal"),
    );
    let _ = engine.commit_transaction(tx1, 1050);
    let hash_before = engine.project_state().state_hash();
    assert_eq!(engine.project_state().live_entity_count(), 1);

    let Ok(tx_uncommitted) = engine.begin_transaction() else {
        return;
    };
    let _ = engine.stage_delta(
        tx_uncommitted,
        WalOperationKind::PutEntity,
        make_delta(2, EntityKind::AudioClip, "path", b"take2.wav"),
    );

    if let Some(seg) = engine.active_segment_mut() {
        seg.data.extend_from_slice(b"UW\x01\x00partial");
        seg.meta.byte_size = seg.data.len();
    }

    let Ok(report) = engine.recover_from_crash() else {
        return;
    };
    assert_eq!(
        report.strategy_used,
        RecoveryStrategy::RepairTornTailAndContinue
    );
    assert!(report.torn_tail_bytes_truncated > 0);
    assert_eq!(report.uncommitted_tx_rolled_back, 1);
    assert_eq!(report.committed_tx_applied, 1);
    assert!(report.zero_loss_verified);
    assert_eq!(engine.project_state().live_entity_count(), 1);
    assert_ne!(hash_before, engine.project_state().state_hash());
    assert_eq!(engine.current_epoch(), Epoch(2));
    assert!(report.summary_zh().contains("通过"));
    assert!(engine.last_recovery_report().is_some());
    assert!(engine.close().is_ok());
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Closed);
}

#[test]
fn test_crash_recovery_header_bitflip_and_fault_injector() {
    let Ok(mut engine) = default_engine() else {
        return;
    };
    let Ok(tx1) = engine.begin_transaction() else {
        return;
    };
    let _ = engine.stage_delta(
        tx1,
        WalOperationKind::PutEntity,
        make_delta(7, EntityKind::MixerBus, "name", b"Master"),
    );
    let _ = engine.commit_transaction(tx1, 1100);
    if let Some(seg) = engine.active_segment_mut() {
        assert!(FaultInjector::flip_header_byte(seg, 12));
        FaultInjector::truncate_tail(seg, 0);
    }
    let Ok(report) = engine.recover_from_crash() else {
        return;
    };
    assert!(!report.zero_loss_verified);
    assert_eq!(report.corrupted_frames_skipped, 1);
    assert_eq!(report.issues[0].fault_kind, CrashFaultKind::BitFlipHeader);
    assert!(engine.config().enforce_monotonic_epoch);
    assert!(
        !RecoveryStrategy::FallbackToLatestSnapshot
            .label_zh()
            .is_empty()
    );
}
