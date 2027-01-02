use std::collections::BTreeMap;

use super::{
    AutosaveDeltaJournalEngine, AutosaveJournalError, BaselineCheckpoint, ChecksumAlgorithm,
    CompactionPolicy, CompactionTriggerReason, DeltaFrame, DeltaOperationKind,
    DiskWriteBudgetPolicy, FrameChecksum, ProjectEntityKey, ProjectEntityValue,
    ProjectStateSnapshot, TornWriteDisposition, VersionRollbackTarget, compute_crc32_ieee,
    compute_fnv1a_64,
};

fn build_demo_engine(
    compaction_policy: CompactionPolicy,
    budget_policy: DiskWriteBudgetPolicy,
) -> AutosaveDeltaJournalEngine {
    let mut initial = BTreeMap::new();
    initial.insert(
        ProjectEntityKey::ProjectMeta(String::from("title")),
        ProjectEntityValue::Text(String::from("午夜合成器编曲工程")),
    );
    initial.insert(
        ProjectEntityKey::Track(1),
        ProjectEntityValue::Text(String::from("主唱人声轨")),
    );
    match AutosaveDeltaJournalEngine::initialize(
        String::from("proj-w80-001"),
        2,
        initial,
        1_000,
        compaction_policy,
        budget_policy,
    ) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化测试引擎失败：{err}");
            loop {}
        }
    }
}

fn upsert_track_scalar(track_id: u64, value: i64) -> DeltaOperationKind {
    DeltaOperationKind::UpsertEntity(
        ProjectEntityKey::Track(track_id),
        ProjectEntityValue::ScalarMilli(value),
    )
}

#[test]
fn test_crc32_and_fnv1a_deterministic_vectors() {
    let sample = b"123456789";
    assert_eq!(compute_crc32_ieee(sample), 0xCBF4_3926);
    assert_eq!(compute_fnv1a_64(b""), 0xCBF2_9CE4_8422_2325);
    let checksum = FrameChecksum::compute(sample);
    assert!(checksum.verify(sample));
    assert!(checksum.verify_with(sample, ChecksumAlgorithm::Crc32Ieee));
    assert!(checksum.verify_with(sample, ChecksumAlgorithm::Fnv1a64));
    assert!(!checksum.verify(b"123456780"));
}

#[test]
fn test_baseline_checkpoint_seal_roundtrip_and_tamper_rejection() {
    let Ok(mut snap) = ProjectStateSnapshot::new(String::from("proj-cp"), 3) else {
        assert!(false, "创建快照失败");
        return;
    };
    snap.entries.insert(
        ProjectEntityKey::Clip(42),
        ProjectEntityValue::RangeTick(960, 3840),
    );
    snap.entries
        .insert(ProjectEntityKey::Track(8), ProjectEntityValue::Flag(true));
    let cp = BaselineCheckpoint::seal(7, 15, 5_000, 2, snap);
    assert!(cp.verify_integrity().is_ok());

    let encoded = cp.encode_bytes();
    let Ok(decoded) = BaselineCheckpoint::decode_bytes(&encoded) else {
        assert!(false, "解码检查点失败");
        return;
    };
    assert_eq!(decoded, cp);

    let mut tampered = encoded;
    let mid = tampered.len() / 2;
    tampered[mid] ^= 0xFF;
    let Err(err) = BaselineCheckpoint::decode_bytes(&tampered) else {
        assert!(false, "篡改后的检查点不应通过校验");
        return;
    };
    assert!(err.to_string().contains("检查点"));
}

#[test]
fn test_append_monotonic_sequence_and_live_replay_equivalence() {
    let mut engine = build_demo_engine(
        CompactionPolicy::standard_studio_default(),
        DiskWriteBudgetPolicy::standard_studio_default(),
    );
    assert!(
        engine
            .append_operation(
                DeltaOperationKind::UpsertEntity(
                    ProjectEntityKey::PluginParam(1, 12),
                    ProjectEntityValue::ScalarMilli(-3_500),
                ),
                1_100,
            )
            .is_ok()
    );
    let mut batch = BTreeMap::new();
    batch.insert(
        ProjectEntityKey::Clip(3),
        Some(ProjectEntityValue::RangeTick(0, 1920)),
    );
    batch.insert(
        ProjectEntityKey::Track(9),
        Some(ProjectEntityValue::Text(String::from("副歌铺底轨"))),
    );
    assert!(
        engine
            .append_operation(DeltaOperationKind::BatchPatch(batch), 1_250)
            .is_ok()
    );
    assert!(
        engine
            .append_operation(DeltaOperationKind::TempoMapChange(128_500, 6, 8), 1_400)
            .is_ok()
    );
    assert!(
        engine
            .append_operation(
                DeltaOperationKind::DeleteEntity(ProjectEntityKey::Track(9)),
                1_500,
            )
            .is_ok()
    );
    assert_eq!(engine.pending_delta_frames().len(), 4);
    assert_eq!(engine.live_snapshot().tempo_bpm_milli, 128_500);
    assert_eq!(engine.advance_session_epoch(), 2);

    let Ok(audit) = engine.verify_crash_replay_equivalence() else {
        assert!(false, "崩溃重放等价校验失败");
        return;
    };
    assert_eq!(audit.replayed_frame_count, 4);
    assert_eq!(audit.final_sequence, 4);
    assert_eq!(
        audit.torn_write_disposition,
        TornWriteDisposition::CleanStream
    );
    assert!(audit.diagnostic_summary.contains("恢复完成"));
}

#[test]
fn test_compaction_triggered_by_frame_count_and_merges_state() {
    let mut compact_policy = CompactionPolicy::standard_studio_default();
    compact_policy.max_delta_frames_before_compact = 4;
    compact_policy.retained_checkpoint_history = 2;
    let mut engine = build_demo_engine(
        compact_policy,
        DiskWriteBudgetPolicy::standard_studio_default(),
    );

    for idx in 1..=4_u64 {
        assert!(
            engine
                .append_operation(
                    upsert_track_scalar(1, (idx as i64) * 250),
                    1_000 + idx * 100
                )
                .is_ok()
        );
    }
    assert_eq!(
        engine.evaluate_compaction_need(1_450),
        CompactionTriggerReason::FrameCountExceeded(4, 4)
    );
    let before_digest = engine.live_snapshot().state_digest_fnv64();
    let Ok(outcome) = engine.run_compaction(1_500, false) else {
        assert!(false, "后台压缩合并失败");
        return;
    };
    assert_eq!(outcome.new_checkpoint_id, 2);
    assert_eq!(outcome.compaction_epoch, 1);
    assert_eq!(outcome.compacted_frame_count, 4);
    assert!(outcome.reclaimed_journal_bytes > 0);
    assert!(outcome.summary_zh.contains("压缩完成"));
    assert_eq!(engine.pending_delta_frames().len(), 0);
    assert_eq!(engine.compaction_count(), 1);
    assert_eq!(
        engine.active_checkpoint().snapshot.state_digest_fnv64(),
        before_digest
    );
    assert_eq!(engine.checkpoint_history().len(), 2);
    assert!(engine.budget_ledger().compaction_charge_count() >= 1);
}

#[test]
fn test_compaction_triggered_by_redundancy_and_elapsed_time() {
    let mut compact_policy = CompactionPolicy::standard_studio_default();
    compact_policy.max_delta_frames_before_compact = 64;
    compact_policy.max_elapsed_ms_before_compact = 5_000;
    compact_policy.min_redundant_ratio_permille = 500;
    let mut engine = build_demo_engine(
        compact_policy,
        DiskWriteBudgetPolicy::standard_studio_default(),
    );

    assert_eq!(
        engine.evaluate_compaction_need(1_100),
        CompactionTriggerReason::NotNeeded
    );
    assert!(matches!(
        engine.run_compaction(1_100, false),
        Err(AutosaveJournalError::CompactionSkipped(_))
    ));
    assert!(
        engine
            .append_operation(upsert_track_scalar(2, 100), 1_200)
            .is_ok()
    );
    assert!(matches!(
        engine.evaluate_compaction_need(7_000),
        CompactionTriggerReason::ElapsedTimeExceeded(_, 5_000)
    ));
    assert!(
        engine
            .append_operation(upsert_track_scalar(2, 200), 1_300)
            .is_ok()
    );
    assert_eq!(
        engine.evaluate_compaction_need(1_350),
        CompactionTriggerReason::RedundancyRatioExceeded(500, 500)
    );
}

#[test]
fn test_torn_write_truncated_tail_recovery() {
    let mut engine = build_demo_engine(
        CompactionPolicy::standard_studio_default(),
        DiskWriteBudgetPolicy::standard_studio_default(),
    );
    assert!(
        engine
            .append_operation(upsert_track_scalar(10, 100), 1_100)
            .is_ok()
    );
    let snap_first = engine.live_snapshot().clone();
    assert!(
        engine
            .append_operation(upsert_track_scalar(11, 200), 1_200)
            .is_ok()
    );

    let full_raw = engine.export_raw_journal_bytes().to_vec();
    let truncated = &full_raw[..full_raw.len() - 5];
    let Ok((recovered, audit)) =
        AutosaveDeltaJournalEngine::replay_from_raw_stream(engine.active_checkpoint(), truncated)
    else {
        assert!(false, "截断尾部恢复失败");
        return;
    };
    assert_eq!(recovered, snap_first);
    assert_eq!(audit.replayed_frame_count, 1);
    assert!(matches!(
        audit.torn_write_disposition,
        TornWriteDisposition::TruncatedTailDiscarded(_, _, 1)
    ));
    assert!(audit.warnings[0].contains("安全丢弃"));
}

#[test]
fn test_corrupt_mid_frame_checksum_quarantine() {
    let mut engine = build_demo_engine(
        CompactionPolicy::standard_studio_default(),
        DiskWriteBudgetPolicy::standard_studio_default(),
    );
    assert!(
        engine
            .append_operation(upsert_track_scalar(5, 11), 1_100)
            .is_ok()
    );
    let first_len = engine.export_raw_journal_bytes().len();
    let snap_one = engine.live_snapshot().clone();
    assert!(
        engine
            .append_operation(upsert_track_scalar(6, 22), 1_200)
            .is_ok()
    );
    assert!(
        engine
            .append_operation(upsert_track_scalar(7, 33), 1_300)
            .is_ok()
    );

    let mut corrupted = engine.export_raw_journal_bytes().to_vec();
    corrupted[first_len + 38] ^= 0x55;
    let Ok((recovered, audit)) =
        AutosaveDeltaJournalEngine::replay_from_raw_stream(engine.active_checkpoint(), &corrupted)
    else {
        assert!(false, "损坏帧隔离重放失败");
        return;
    };
    assert_eq!(recovered, snap_one);
    assert_eq!(audit.replayed_frame_count, 1);
    assert!(matches!(
        audit.torn_write_disposition,
        TornWriteDisposition::CorruptMidFrameQuarantined(off, Some(2), _) if off == first_len
    ));
}

#[test]
fn test_version_rollback_by_sequence_timestamp_and_checkpoint() {
    let mut compact_policy = CompactionPolicy::standard_studio_default();
    compact_policy.retained_checkpoint_history = 4;
    let mut engine = build_demo_engine(
        compact_policy,
        DiskWriteBudgetPolicy::standard_studio_default(),
    );

    assert!(
        engine
            .append_operation(upsert_track_scalar(10, 100), 2_000)
            .is_ok()
    );
    let snap_seq1 = engine.live_snapshot().clone();
    assert!(
        engine
            .append_operation(upsert_track_scalar(10, 200), 3_000)
            .is_ok()
    );
    let snap_seq2 = engine.live_snapshot().clone();
    assert!(engine.run_compaction(3_500, true).is_ok());
    assert!(
        engine
            .append_operation(upsert_track_scalar(10, 300), 4_000)
            .is_ok()
    );

    let Ok((rb_seq1, a1)) = engine.rollback_to(VersionRollbackTarget::SequenceNumber(1)) else {
        assert!(false, "按序列号回溯失败");
        return;
    };
    assert_eq!(rb_seq1, snap_seq1);
    assert_eq!(a1.final_sequence, 1);

    let Ok((rb_ts, a2)) = engine.rollback_to(VersionRollbackTarget::TimestampAtOrBeforeMs(3_200))
    else {
        assert!(false, "按时间戳回溯失败");
        return;
    };
    assert_eq!(rb_ts, snap_seq2);
    assert_eq!(a2.final_sequence, 2);

    let Ok((rb_cp, a3)) = engine.rollback_to(VersionRollbackTarget::CheckpointId(2)) else {
        assert!(false, "按检查点回溯失败");
        return;
    };
    assert_eq!(rb_cp, snap_seq2);
    assert_eq!(a3.baseline_checkpoint_id, 2);
    assert!(
        engine
            .live_snapshot()
            .diff_keys_against(&snap_seq1)
            .contains(&ProjectEntityKey::Track(10))
    );
}

#[test]
fn test_disk_write_budget_throttling_and_window_recovery() {
    let budget = DiskWriteBudgetPolicy {
        window_duration_ms: 2_000,
        max_bytes_per_window: 500,
        max_frames_per_window: 2,
        max_single_frame_bytes: 256,
        compaction_reserve_bytes: 100,
        min_flush_interval_ms: 100,
    };
    let mut engine = build_demo_engine(CompactionPolicy::standard_studio_default(), budget);

    assert!(
        engine
            .append_operation(upsert_track_scalar(1, 10), 1_100)
            .is_ok()
    );
    assert!(matches!(
        engine.append_operation(upsert_track_scalar(1, 20), 1_150),
        Err(AutosaveJournalError::WriteBudgetExceeded(50, _))
    ));
    assert!(
        engine
            .append_operation(upsert_track_scalar(1, 30), 1_250)
            .is_ok()
    );
    assert!(matches!(
        engine.append_operation(upsert_track_scalar(1, 40), 1_400),
        Err(AutosaveJournalError::WriteBudgetExceeded(_, _))
    ));
    assert_eq!(engine.budget_ledger().throttled_count(), 2);

    assert!(
        engine
            .append_operation(upsert_track_scalar(1, 50), 3_500)
            .is_ok()
    );
    assert!(engine.budget_ledger().total_bytes_written() > 0);
    assert_eq!(engine.budget_ledger().total_frames_written(), 3);
    assert!(engine.budget_ledger().utilization_permille(3_500) <= 1000);
}

#[test]
fn test_oversize_single_frame_rejected_by_budget_policy() {
    let budget = DiskWriteBudgetPolicy {
        window_duration_ms: 5_000,
        max_bytes_per_window: 4_096,
        max_frames_per_window: 32,
        max_single_frame_bytes: 96,
        compaction_reserve_bytes: 512,
        min_flush_interval_ms: 0,
    };
    let mut engine = build_demo_engine(CompactionPolicy::standard_studio_default(), budget);
    let huge_text = String::from("超长工程备注内容").repeat(16);
    assert!(matches!(
        engine.append_operation(
            DeltaOperationKind::UpsertEntity(
                ProjectEntityKey::ProjectMeta(String::from("notes")),
                ProjectEntityValue::Text(huge_text),
            ),
            1_100,
        ),
        Err(AutosaveJournalError::OversizeFrameRejected(_, 96))
    ));
}

#[test]
fn test_compaction_budget_reserve_protection() {
    let budget = DiskWriteBudgetPolicy {
        window_duration_ms: 10_000,
        max_bytes_per_window: 1_200,
        max_frames_per_window: 32,
        max_single_frame_bytes: 256,
        compaction_reserve_bytes: 900,
        min_flush_interval_ms: 0,
    };
    let mut engine = build_demo_engine(CompactionPolicy::standard_studio_default(), budget);
    assert!(
        engine
            .append_operation(upsert_track_scalar(3, 1), 1_100)
            .is_ok()
    );
    let mut blocked = false;
    for step in 0..8_u64 {
        let res = engine.append_operation(
            DeltaOperationKind::UpsertEntity(
                ProjectEntityKey::Track(3 + step),
                ProjectEntityValue::Text(String::from("轨道元数据填充内容")),
            ),
            1_200 + step * 10,
        );
        if matches!(res, Err(AutosaveJournalError::WriteBudgetExceeded(_, _))) {
            blocked = true;
            break;
        }
    }
    assert!(blocked);
    assert!(engine.run_compaction(1_400, true).is_ok());
}

#[test]
fn test_replay_skips_stale_frames_and_boundary_errors_are_chinese() {
    let mut engine = build_demo_engine(
        CompactionPolicy::standard_studio_default(),
        DiskWriteBudgetPolicy::standard_studio_default(),
    );
    assert!(
        engine
            .append_operation(upsert_track_scalar(20, 111), 1_100)
            .is_ok()
    );
    let old_bytes = engine.export_raw_journal_bytes().to_vec();
    assert!(engine.run_compaction(1_200, true).is_ok());
    assert!(
        engine
            .append_operation(upsert_track_scalar(21, 222), 1_300)
            .is_ok()
    );

    let mut combined = old_bytes;
    combined.extend_from_slice(engine.export_raw_journal_bytes());
    let Ok((replayed, audit)) =
        AutosaveDeltaJournalEngine::replay_from_raw_stream(engine.active_checkpoint(), &combined)
    else {
        assert!(false, "跳过历史帧重放不应失败");
        return;
    };
    assert_eq!(replayed, *engine.live_snapshot());
    assert_eq!(audit.skipped_duplicate_frames, 1);
    assert_eq!(audit.replayed_frame_count, 1);
    assert_eq!(audit.final_sequence, 2);

    let mut bad_compact = CompactionPolicy::standard_studio_default();
    bad_compact.retained_checkpoint_history = 0;
    let Err(err1) = bad_compact.validate() else {
        assert!(false, "非法压缩策略应报错");
        return;
    };
    assert!(err1.to_string().contains("至少需要保留"));

    assert!(matches!(
        engine.append_operation(
            DeltaOperationKind::DeleteEntity(ProjectEntityKey::Track(99)),
            500,
        ),
        Err(AutosaveJournalError::TimestampRegression(_, _))
    ));
    assert!(matches!(
        engine.rollback_to(VersionRollbackTarget::SequenceNumber(999)),
        Err(AutosaveJournalError::RollbackUnavailable(_))
    ));
    let frame = DeltaFrame::create(1, 1_000, 1, upsert_track_scalar(1, 0));
    assert!(frame.wire_byte_len() > 0);
}
