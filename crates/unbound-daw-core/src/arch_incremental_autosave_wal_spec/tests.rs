use std::collections::BTreeSet;

use super::{
    AutosaveDecision, AutosaveScheduler, AutosaveThrottlePolicy, AutosaveWalEngine,
    AutosaveWalError, CheckpointSnapshot, ChunkDomain, FrameDecodeOutcome, RecoveryPolicy,
    TornWriteReason, TransportActivity, TriggerReason, WalOperation, WalRecordEnvelope,
    compute_crc32, compute_fnv1a64, compute_state_digest, recover_from_wal, replay_idempotently,
    scan_wal_stream,
};

#[test]
fn test_wal_envelope_codec_lsn_monotonicity_and_crc_verification() -> Result<(), String> {
    assert_eq!(compute_crc32(b"123456789"), 0xcbf4_3926);
    assert_ne!(compute_fnv1a64(b"alpha"), compute_fnv1a64(b"beta"));

    for tag in 1u8..=8u8 {
        let domain = ChunkDomain::from_u8(tag).map_err(|e| e.to_string())?;
        assert_eq!(domain.as_u8(), tag);
        assert!(!domain.label().is_empty());
    }
    let bad_domain = ChunkDomain::from_u8(99);
    match bad_domain {
        Err(ref err @ AutosaveWalError::UnknownDomainTag { raw: 99 }) => {
            assert_eq!(err.error_code(), 6014);
            assert!(err.to_string().contains("未知的数据块所属领域标识"));
        }
        other => return Err(format!("未命中未知领域错误：{:?}", other)),
    }

    let policy = AutosaveThrottlePolicy::default_daw_policy();
    let mut engine = AutosaveWalEngine::new(policy, 1, 1_000).map_err(|e| e.to_string())?;

    let env1 = WalRecordEnvelope::build(
        1,
        0,
        1,
        1_100,
        0xcbf2_9ce4_8422_2325,
        WalOperation::TxBegin { tx_id: 10 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    let encoded = env1.encode_frame().map_err(|e| e.to_string())?;
    let (decoded, consumed) =
        WalRecordEnvelope::decode_frame(&encoded, 4096).map_err(|e| e.to_string())?;
    assert_eq!(consumed, encoded.len());
    assert_eq!(decoded, env1);
    decoded
        .verify_integrity(0xcbf2_9ce4_8422_2325)
        .map_err(|e| e.to_string())?;

    engine
        .append_external_envelope(env1.clone())
        .map_err(|e| e.to_string())?;

    let non_monotonic = WalRecordEnvelope::build(
        3,
        1,
        1,
        1_200,
        env1.chain_hash,
        WalOperation::TxAbort { tx_id: 10 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    match engine.append_external_envelope(non_monotonic) {
        Err(
            ref err @ AutosaveWalError::NonMonotonicLsn {
                previous_lsn: 1,
                received_lsn: 3,
            },
        ) => {
            assert_eq!(err.error_code(), 6002);
            assert!(err.to_string().contains("非严格单调递增"));
        }
        other => return Err(format!("未拦截跳号 LSN：{:?}", other)),
    }

    let wrong_prev = WalRecordEnvelope::build(
        2,
        0,
        1,
        1_200,
        env1.chain_hash,
        WalOperation::TxAbort { tx_id: 10 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    match engine.append_external_envelope(wrong_prev) {
        Err(
            ref err @ AutosaveWalError::PrevLsnMismatch {
                required_prev_lsn: 1,
                received_prev_lsn: 0,
            },
        ) => {
            assert_eq!(err.error_code(), 6003);
            assert!(err.to_string().contains("前驱序列号不匹配"));
        }
        other => return Err(format!("未拦截前驱 LSN 错误：{:?}", other)),
    }

    let mut tampered = WalRecordEnvelope::build(
        2,
        1,
        1,
        1_200,
        env1.chain_hash,
        WalOperation::TxAbort { tx_id: 10 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    tampered.crc32 ^= 0x00ff_00ff;
    match engine.append_external_envelope(tampered) {
        Err(ref err @ AutosaveWalError::ChecksumMismatch { lsn: 2, .. }) => {
            assert_eq!(err.error_code(), 6006);
            assert!(err.to_string().contains("校验和校验失败"));
        }
        other => return Err(format!("未拦截 CRC 篡改：{:?}", other)),
    }

    let mut bad_chain = WalRecordEnvelope::build(
        2,
        1,
        1,
        1_200,
        env1.chain_hash,
        WalOperation::TxAbort { tx_id: 10 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    bad_chain.chain_hash ^= 0x1;
    match engine.append_external_envelope(bad_chain) {
        Err(ref err @ AutosaveWalError::ChainHashMismatch { lsn: 2, .. }) => {
            assert_eq!(err.error_code(), 6007);
            assert!(err.to_string().contains("链式哈希校验失败"));
        }
        other => return Err(format!("未拦截链式哈希篡改：{:?}", other)),
    }

    let epoch_regressed = WalRecordEnvelope::build(
        2,
        1,
        0,
        1_200,
        env1.chain_hash,
        WalOperation::TxAbort { tx_id: 10 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    match engine.append_external_envelope(epoch_regressed) {
        Err(
            ref err @ AutosaveWalError::EpochRegression {
                current_epoch: 1,
                received_epoch: 0,
            },
        ) => {
            assert_eq!(err.error_code(), 6004);
            assert!(err.to_string().contains("纪元号发生回退"));
        }
        other => return Err(format!("未拦截纪元回退：{:?}", other)),
    }

    Ok(())
}

#[test]
fn test_dirty_chunk_tracking_noop_dedup_and_checkpoint_truncation() -> Result<(), String> {
    let policy = AutosaveThrottlePolicy::default_daw_policy();
    let mut engine = AutosaveWalEngine::new(policy, 1, 10_000).map_err(|e| e.to_string())?;

    let dirty1 = engine
        .mark_chunk_write(101, ChunkDomain::TrackGraph, b"track-v1".to_vec(), 11_000)
        .map_err(|e| e.to_string())?;
    assert!(dirty1);
    let dirty2 = engine
        .mark_chunk_write(102, ChunkDomain::MidiPattern, b"midi-v1".to_vec(), 11_500)
        .map_err(|e| e.to_string())?;
    assert!(dirty2);
    assert_eq!(engine.dirty_chunks().len(), 2);

    let batch1 = engine
        .flush_dirty_incremental(16_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(batch1.tx_id, 1);
    assert_eq!(batch1.first_lsn, 1);
    assert_eq!(batch1.last_lsn, 4);
    assert_eq!(batch1.written_records, 4);
    assert!(batch1.written_bytes > 0);
    assert_eq!(engine.dirty_chunks().len(), 0);
    assert_eq!(engine.committed_chunks().len(), 2);

    let noop = engine
        .mark_chunk_write(101, ChunkDomain::TrackGraph, b"track-v1".to_vec(), 17_000)
        .map_err(|e| e.to_string())?;
    assert!(!noop);
    assert_eq!(engine.dirty_chunks().len(), 0);

    let updated = engine
        .mark_chunk_write(101, ChunkDomain::TrackGraph, b"track-v2".to_vec(), 18_000)
        .map_err(|e| e.to_string())?;
    assert!(updated);
    let deleted = engine
        .mark_chunk_delete(102, 18_200)
        .map_err(|e| e.to_string())?;
    assert!(deleted);

    match engine.create_checkpoint_and_truncate(19_000) {
        Err(ref err @ AutosaveWalError::CheckpointConsistencyError { .. }) => {
            assert_eq!(err.error_code(), 6012);
            assert!(err.to_string().contains("未刷盘的脏数据块"));
        }
        other => return Err(format!("存在脏块时应阻止检查点：{:?}", other)),
    }

    let batch2 = engine
        .flush_dirty_incremental(22_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(batch2.flushed_chunk_ids.len(), 2);
    assert_eq!(engine.committed_chunks().len(), 1);
    assert_eq!(
        engine
            .committed_chunks()
            .get(&101)
            .map(|c| c.payload.as_slice()),
        Some(b"track-v2".as_slice())
    );

    let wal_len_before = engine.raw_wal_bytes().len();
    let trunc = engine
        .create_checkpoint_and_truncate(23_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(trunc.checkpoint_id, 1);
    assert_eq!(trunc.removed_record_count, 8);
    assert_eq!(trunc.retained_record_count, 1);
    assert!(trunc.remaining_wal_bytes < wal_len_before);
    assert!(trunc.reclaimed_bytes > 0);
    assert_eq!(engine.latest_checkpoint().chunks.len(), 1);
    assert_eq!(engine.wal_records().len(), 1);

    let audit = engine.audit_integrity().map_err(|e| e.to_string())?;
    assert_eq!(audit.committed_chunk_count, 1);
    assert_eq!(audit.dirty_chunk_count, 0);
    assert!(audit.summary_zh.contains("完整性审计通过"));

    Ok(())
}

#[test]
fn test_torn_write_tail_rollback_and_midstream_corruption_rejection() -> Result<(), String> {
    let policy = AutosaveThrottlePolicy::default_daw_policy();
    let mut engine = AutosaveWalEngine::new(policy, 1, 1_000).map_err(|e| e.to_string())?;
    engine
        .mark_chunk_write(1, ChunkDomain::ProjectMeta, b"meta-01".to_vec(), 1_100)
        .map_err(|e| e.to_string())?;
    engine
        .flush_dirty_incremental(6_500)
        .map_err(|e| e.to_string())?;

    let valid_wal = engine.raw_wal_bytes().to_vec();
    let target_digest = compute_state_digest(engine.committed_chunks());

    let mut torn_truncated_header = valid_wal.clone();
    torn_truncated_header.extend_from_slice(b"UDW");
    let rec_resilient = RecoveryPolicy::resilient();
    let report1 = recover_from_wal(None, &torn_truncated_header, &rec_resilient)
        .map_err(|e| e.to_string())?;
    assert_eq!(report1.recovered_state_digest, target_digest);
    assert_eq!(report1.recovered_lsn, 3);
    assert_eq!(
        report1.torn_write_outcome,
        FrameDecodeOutcome::TornTailRolledBack {
            valid_byte_offset: valid_wal.len(),
            discarded_tail_bytes: 3,
            reason: TornWriteReason::TruncatedHeader,
        }
    );
    assert!(report1.summary_zh.contains("尾部帧头截断"));

    let extra_env = WalRecordEnvelope::build(
        4,
        3,
        1,
        7_000,
        report1.chain_tip_hash,
        WalOperation::TxBegin { tx_id: 2 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    let extra_frame = extra_env.encode_frame().map_err(|e| e.to_string())?;
    let mut torn_payload = valid_wal.clone();
    torn_payload.extend_from_slice(&extra_frame[..extra_frame.len() - 3]);
    let report2 =
        recover_from_wal(None, &torn_payload, &rec_resilient).map_err(|e| e.to_string())?;
    assert_eq!(report2.recovered_state_digest, target_digest);
    assert_eq!(
        report2.torn_write_outcome,
        FrameDecodeOutcome::TornTailRolledBack {
            valid_byte_offset: valid_wal.len(),
            discarded_tail_bytes: extra_frame.len() - 3,
            reason: TornWriteReason::TruncatedPayload,
        }
    );

    let mut torn_bad_crc = valid_wal.clone();
    let mut bad_tail = extra_frame.clone();
    let payload_idx = bad_tail.len() - 5;
    bad_tail[payload_idx] ^= 0xff;
    torn_bad_crc.extend_from_slice(&bad_tail);
    let report3 =
        recover_from_wal(None, &torn_bad_crc, &rec_resilient).map_err(|e| e.to_string())?;
    assert_eq!(
        report3.torn_write_outcome,
        FrameDecodeOutcome::TornTailRolledBack {
            valid_byte_offset: valid_wal.len(),
            discarded_tail_bytes: bad_tail.len(),
            reason: TornWriteReason::ChecksumMismatch,
        }
    );

    let rec_strict = RecoveryPolicy::strict();
    match scan_wal_stream(&torn_bad_crc, &rec_strict) {
        Err(
            ref err @ AutosaveWalError::MidStreamCorruption {
                reason: TornWriteReason::ChecksumMismatch,
                ..
            },
        ) => {
            assert_eq!(err.error_code(), 6013);
            assert!(err.to_string().contains("不可恢复损坏"));
        }
        other => return Err(format!("严格模式应拒绝损坏尾部帧：{:?}", other)),
    }

    let mut mid_corrupted = valid_wal.clone();
    mid_corrupted[55] ^= 0xaa;
    match scan_wal_stream(&mid_corrupted, &rec_resilient) {
        Err(ref err @ AutosaveWalError::MidStreamCorruption { .. }) => {
            assert_eq!(err.error_code(), 6013);
            assert!(err.to_string().contains("不可恢复损坏"));
        }
        other => return Err(format!("中段帧损坏不应被静默忽略：{:?}", other)),
    }

    Ok(())
}

#[test]
fn test_idempotent_crash_replay_and_uncommitted_tx_rollback() -> Result<(), String> {
    let policy = AutosaveThrottlePolicy::default_daw_policy();
    let mut engine = AutosaveWalEngine::new(policy.clone(), 1, 1_000).map_err(|e| e.to_string())?;

    engine
        .mark_chunk_write(10, ChunkDomain::ClipTimeline, b"clip-a".to_vec(), 1_200)
        .map_err(|e| e.to_string())?;
    engine
        .flush_dirty_incremental(6_500)
        .map_err(|e| e.to_string())?;
    engine
        .create_checkpoint_and_truncate(7_000)
        .map_err(|e| e.to_string())?;
    let checkpoint: CheckpointSnapshot = engine.latest_checkpoint().clone();

    engine
        .mark_chunk_write(20, ChunkDomain::AutomationLane, b"auto-v1".to_vec(), 8_000)
        .map_err(|e| e.to_string())?;
    engine
        .flush_dirty_incremental(13_000)
        .map_err(|e| e.to_string())?;

    let mut wal_with_crash = engine.raw_wal_bytes().to_vec();
    let last_env = match engine.wal_records().last() {
        Some(v) => v.clone(),
        None => return Err("预期存在至少一条日志记录".to_string()),
    };

    let partial_begin = WalRecordEnvelope::build(
        last_env.lsn + 1,
        last_env.lsn,
        1,
        14_000,
        last_env.chain_hash,
        WalOperation::TxBegin { tx_id: 99 },
        4096,
    )
    .map_err(|e| e.to_string())?;
    let partial_write = WalRecordEnvelope::build(
        last_env.lsn + 2,
        last_env.lsn + 1,
        1,
        14_050,
        partial_begin.chain_hash,
        WalOperation::WriteChunk {
            chunk_id: 30,
            domain: ChunkDomain::PluginState,
            base_version: 0,
            new_version: 1,
            tx_id: 99,
            payload: b"uncommitted-plugin-blob".to_vec(),
        },
        4096,
    )
    .map_err(|e| e.to_string())?;
    wal_with_crash.extend_from_slice(&partial_begin.encode_frame().map_err(|e| e.to_string())?);
    wal_with_crash.extend_from_slice(&partial_write.encode_frame().map_err(|e| e.to_string())?);

    let rec_policy = RecoveryPolicy::resilient();
    let first_recovery = recover_from_wal(Some(&checkpoint), &wal_with_crash, &rec_policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(first_recovery.base_checkpoint_lsn, checkpoint.snapshot_lsn);
    assert_eq!(first_recovery.recovered_chunks.len(), 2);
    assert!(first_recovery.recovered_chunks.contains_key(&10));
    assert!(first_recovery.recovered_chunks.contains_key(&20));
    assert!(!first_recovery.recovered_chunks.contains_key(&30));
    assert!(first_recovery.rolled_back_tx_ids.contains(&99));
    assert_eq!(first_recovery.skipped_idempotent_records, 1);

    let second_recovery = replay_idempotently(&first_recovery, &wal_with_crash, &rec_policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        second_recovery.recovered_state_digest,
        first_recovery.recovered_state_digest
    );
    assert_eq!(
        second_recovery.recovered_chunks,
        first_recovery.recovered_chunks
    );
    assert_eq!(second_recovery.replayed_records, 0);
    assert!(second_recovery.skipped_idempotent_records >= 5);

    let resumed = AutosaveWalEngine::from_recovery(policy, &second_recovery, 20_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(resumed.committed_chunks().len(), 2);
    assert_eq!(resumed.latest_checkpoint().epoch, 2);

    Ok(())
}

#[test]
fn test_autosave_throttle_policy_transport_deferral_and_backoff() -> Result<(), String> {
    let mut bad_policy = AutosaveThrottlePolicy::default_daw_policy();
    bad_policy.min_interval_ms = 0;
    match AutosaveScheduler::new(bad_policy, 0) {
        Err(ref err @ AutosaveWalError::InvalidPolicy { .. }) => {
            assert_eq!(err.error_code(), 6001);
            assert!(err.to_string().contains("最小自动保存间隔"));
        }
        other => return Err(format!("非法策略应被拒绝：{:?}", other)),
    }

    let policy = AutosaveThrottlePolicy {
        min_interval_ms: 5_000,
        debounce_quiet_ms: 1_500,
        max_wait_ms: 20_000,
        dirty_chunk_threshold: 4,
        dirty_bytes_threshold: 1_024,
        defer_during_playback: true,
        defer_during_recording: true,
        checkpoint_every_n_flushes: 2,
        wal_checkpoint_bytes_threshold: 4_096,
        initial_backoff_ms: 2_000,
        max_backoff_ms: 16_000,
        max_frame_payload_bytes: 64 * 1024,
    };
    let mut engine = AutosaveWalEngine::new(policy, 1, 10_000).map_err(|e| e.to_string())?;

    assert_eq!(
        engine
            .evaluate_autosave(11_000, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::SkipClean
    );

    engine
        .mark_chunk_write(1, ChunkDomain::MixerRouting, b"mix-1".to_vec(), 12_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .evaluate_autosave(13_000, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::DeferredByCooldown {
            remaining_ms: 2_000
        }
    );

    assert_eq!(
        engine
            .evaluate_autosave(16_000, TransportActivity::Recording, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::DeferredByTransport {
            activity: TransportActivity::Recording
        }
    );
    assert_eq!(TransportActivity::Recording.label(), "实时录音中");

    assert_eq!(
        engine
            .evaluate_autosave(32_500, TransportActivity::Recording, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::TriggerIncrementalFlush {
            reason: TriggerReason::MaxWaitExceeded
        }
    );

    engine
        .mark_chunk_write(1, ChunkDomain::MixerRouting, b"mix-2".to_vec(), 15_500)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .evaluate_autosave(16_000, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::DeferredByDebounce {
            remaining_ms: 1_000
        }
    );
    assert_eq!(
        engine
            .evaluate_autosave(17_500, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::TriggerIncrementalFlush {
            reason: TriggerReason::QuietDebounceElapsed
        }
    );

    engine
        .mark_chunk_write(2, ChunkDomain::MarkerTempoMap, vec![7u8; 1_100], 17_600)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .evaluate_autosave(17_700, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::TriggerIncrementalFlush {
            reason: TriggerReason::DirtyBytesThresholdReached
        }
    );

    engine.record_io_failure(17_700);
    assert_eq!(
        engine
            .evaluate_autosave(18_500, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::DeferredByBackoff {
            remaining_ms: 1_200,
            consecutive_failures: 1,
        }
    );
    assert_eq!(
        engine
            .evaluate_autosave(18_500, TransportActivity::Idle, true)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::TriggerIncrementalFlush {
            reason: TriggerReason::ManualForce
        }
    );

    engine
        .flush_dirty_incremental(20_000)
        .map_err(|e| e.to_string())?;
    engine
        .mark_chunk_write(3, ChunkDomain::PluginState, b"p3".to_vec(), 21_000)
        .map_err(|e| e.to_string())?;
    engine
        .flush_dirty_incremental(26_000)
        .map_err(|e| e.to_string())?;

    let (flushes_since_cp, total_flushes, total_cp, failures) = engine.scheduler().stats();
    assert_eq!(flushes_since_cp, 2);
    assert_eq!(total_flushes, 2);
    assert_eq!(total_cp, 0);
    assert_eq!(failures, 0);

    assert_eq!(
        engine
            .evaluate_autosave(27_000, TransportActivity::Idle, false)
            .map_err(|e| e.to_string())?,
        AutosaveDecision::TriggerCheckpointCompaction {
            reason: TriggerReason::FlushCountCompactionThreshold
        }
    );
    assert_eq!(
        TriggerReason::FlushCountCompactionThreshold.label(),
        "增量刷盘次数达到检查点合并阈值"
    );

    Ok(())
}

#[test]
fn test_direct_wal_operations_and_error_code_coverage() -> Result<(), String> {
    let mut set = BTreeSet::new();
    set.insert(1);
    let mut raw = Vec::new();
    let e1 = WalRecordEnvelope::build(
        1,
        0,
        1,
        100,
        0xcbf2_9ce4_8422_2325,
        WalOperation::WriteChunk {
            chunk_id: 50,
            domain: ChunkDomain::ProjectMeta,
            base_version: 0,
            new_version: 1,
            tx_id: 0,
            payload: b"direct-v1".to_vec(),
        },
        4096,
    )
    .map_err(|e| e.to_string())?;
    let e2 = WalRecordEnvelope::build(
        2,
        1,
        1,
        200,
        e1.chain_hash,
        WalOperation::DeleteChunk {
            chunk_id: 50,
            domain: ChunkDomain::ProjectMeta,
            base_version: 1,
            tx_id: 0,
        },
        4096,
    )
    .map_err(|e| e.to_string())?;
    raw.extend_from_slice(&e1.encode_frame().map_err(|e| e.to_string())?);
    raw.extend_from_slice(&e2.encode_frame().map_err(|e| e.to_string())?);

    let report =
        recover_from_wal(None, &raw, &RecoveryPolicy::strict()).map_err(|e| e.to_string())?;
    assert_eq!(report.recovered_lsn, 2);
    assert_eq!(report.recovered_chunks.len(), 0);
    assert_eq!(report.torn_write_outcome, FrameDecodeOutcome::CleanStream);

    let conflict_err = AutosaveWalError::VersionConflict {
        chunk_id: 50,
        current_version: 2,
        base_version: 1,
    };
    assert_eq!(conflict_err.error_code(), 6010);
    assert!(conflict_err.to_string().contains("版本冲突"));

    let size_err = AutosaveWalError::PayloadTooLarge {
        size: 100,
        limit: 64,
    };
    assert_eq!(size_err.error_code(), 6009);
    assert!(size_err.to_string().contains("超出上限"));

    let ts_err = AutosaveWalError::TimestampRegression {
        previous_ms: 500,
        received_ms: 400,
    };
    assert_eq!(ts_err.error_code(), 6005);
    assert!(ts_err.to_string().contains("时间戳发生回退"));

    let fmt_err = AutosaveWalError::InvalidFrameFormat {
        offset: 8,
        detail: "测试格式异常".to_string(),
    };
    assert_eq!(fmt_err.error_code(), 6008);
    assert!(fmt_err.to_string().contains("预写日志帧格式错误"));

    let tx_err = AutosaveWalError::TransactionStateError {
        tx_id: 7,
        detail: "测试事务异常".to_string(),
    };
    assert_eq!(tx_err.error_code(), 6011);
    assert!(tx_err.to_string().contains("状态异常"));

    assert_eq!(set.len(), 1);
    Ok(())
}
