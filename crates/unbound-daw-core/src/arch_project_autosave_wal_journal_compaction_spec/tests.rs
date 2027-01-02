use super::{
    ChecksumAlgorithm, CompactionPhase, CompactionTriggerReason, DiagnosticSeverity,
    DualBufferManifest, EngineAccessMode, FrameDecodeOutcome, ManifestRecord, ManifestSlotId,
    ProjectClip, ProjectMutationOp, ProjectState, RecoveryPolicy, WalAutosaveEngine, WalError,
    WalFrame, WalJournalConfig, compute_crc32, compute_fnv1a64, decode_frame_at,
};

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>, context: &str) -> Option<T> {
    match res {
        Ok(val) => Some(val),
        Err(err) => {
            assert!(false, "{context} 失败：{err}");
            None
        }
    }
}

#[test]
fn test_crc32_and_fnv1a64_deterministic_vectors() {
    let crc = compute_crc32(b"123456789");
    assert_eq!(crc, 0xCBF4_3926);

    let fnv_empty = compute_fnv1a64(b"");
    assert_eq!(fnv_empty, 0xcbf2_9ce4_8422_2325);

    let fnv_a = compute_fnv1a64(b"unbound-daw-wal");
    let fnv_b = compute_fnv1a64(b"unbound-daw-wal");
    let fnv_c = compute_fnv1a64(b"unbound-daw-wal!");
    assert_eq!(fnv_a, fnv_b);
    assert_ne!(fnv_a, fnv_c);
}

#[test]
fn test_monotonic_lsn_append_and_all_checksum_modes() {
    for algo in [
        ChecksumAlgorithm::Crc32,
        ChecksumAlgorithm::Fnv1a64,
        ChecksumAlgorithm::DualCrc32AndFnv1a64,
    ] {
        let cfg = WalJournalConfig {
            checksum_algorithm: algo,
            ..WalJournalConfig::default()
        };
        let Some(mut engine) = must_ok(WalAutosaveEngine::new(cfg), "初始化引擎") else {
            return;
        };

        let Some(f1) = must_ok(
            engine.append_mutation(
                ProjectMutationOp::SetTempoMillibpm { millibpm: 128_500 },
                1000,
            ),
            "追加帧1",
        ) else {
            return;
        };
        let Some(f2) = must_ok(
            engine.append_mutation(
                ProjectMutationOp::SetTrackGainMillidb {
                    track_id: 1,
                    gain_millidb: -350,
                },
                1010,
            ),
            "追加帧2",
        ) else {
            return;
        };
        let Some(f3) = must_ok(
            engine.append_mutation(
                ProjectMutationOp::UpsertClip(ProjectClip {
                    clip_id: 42,
                    track_id: 1,
                    start_tick: 960,
                    length_ticks: 1920,
                    payload_digest: 0xDEAD_BEEF_1234_5678,
                }),
                1020,
            ),
            "追加帧3",
        ) else {
            return;
        };

        assert_eq!(f1.header.lsn, 1);
        assert_eq!(f2.header.lsn, 2);
        assert_eq!(f3.header.lsn, 3);
        assert!(f1.verify_integrity().is_ok());
        assert!(f2.verify_integrity().is_ok());
        assert!(f3.verify_integrity().is_ok());
        assert_eq!(engine.project_state().applied_lsn, 3);
        assert_eq!(engine.project_state().tempo_millibpm, 128_500);
        assert_eq!(
            engine.project_state().track_gains_millidb.get(&1),
            Some(&-350)
        );
        assert!(engine.project_state().clips.contains_key(&42));
    }
}

#[test]
fn test_project_state_rejects_non_monotonic_lsn() {
    let mut state = ProjectState::new();
    let op = ProjectMutationOp::SetTrackMute {
        track_id: 2,
        muted: true,
    };
    assert!(state.apply_op(1, &op).is_ok());
    let dup = state.apply_op(1, &op);
    assert!(matches!(
        dup,
        Err(WalError::NonMonotonicLsn {
            last_lsn: 1,
            attempted_lsn: 1
        })
    ));
    let rewind = state.apply_op(0, &op);
    assert!(matches!(
        rewind,
        Err(WalError::NonMonotonicLsn {
            last_lsn: 1,
            attempted_lsn: 0
        })
    ));
}

#[test]
fn test_torn_write_tail_truncation_and_clean_replay_recovery() {
    let cfg = WalJournalConfig {
        max_segment_bytes: 512,
        compaction_frame_threshold: 32,
        ..WalJournalConfig::default()
    };
    let Some(mut engine) = must_ok(WalAutosaveEngine::new(cfg.clone()), "初始化引擎") else {
        return;
    };

    for idx in 1..=5u32 {
        let _ = must_ok(
            engine.append_mutation(
                ProjectMutationOp::SetTrackGainMillidb {
                    track_id: idx,
                    gain_millidb: (idx as i32) * -100,
                },
                2000 + u64::from(idx),
            ),
            "写入有效增量帧",
        );
    }

    let Some(valid_digest) = must_ok(engine.project_state().state_digest(), "计算基线状态摘要")
    else {
        return;
    };

    let Some(extra_frame) = must_ok(
        WalFrame::build(
            6,
            1,
            2099,
            ChecksumAlgorithm::DualCrc32AndFnv1a64,
            &ProjectMutationOp::SetProjectProperty {
                key: "title".to_string(),
                value: "断电半写入测试工程".to_string(),
            },
        ),
        "构造第6帧",
    ) else {
        return;
    };
    let encoded_extra = extra_frame.encode_frame();
    let torn_prefix = &encoded_extra[..20];
    let _ = must_ok(
        engine.simulate_torn_tail_bytes(1, torn_prefix),
        "注入断电半帧",
    );

    let (manifest, snapshots, segments) = engine.into_storage_parts();
    let Some((recovered_engine, report)) = must_ok(
        WalAutosaveEngine::recover_from_storage(
            cfg,
            manifest,
            snapshots,
            segments,
            RecoveryPolicy::TruncateTornTailAndReplay,
            3000,
        ),
        "执行断电截断恢复",
    ) else {
        return;
    };

    assert_eq!(report.final_mode, EngineAccessMode::ReadWrite);
    assert_eq!(report.replayed_frames, 5);
    assert_eq!(report.recovered_lsn, 5);
    assert_eq!(report.truncated_segment_id, Some(1));
    assert_eq!(report.discarded_bytes, 20);
    assert!(
        report.diagnostics.iter().any(
            |d| d.severity == DiagnosticSeverity::Warning && d.message.contains("断电尾帧截断")
        )
    );

    let Some(recovered_digest) = must_ok(
        recovered_engine.project_state().state_digest(),
        "计算恢复后状态摘要",
    ) else {
        return;
    };
    assert_eq!(recovered_digest, valid_digest);
}

#[test]
fn test_async_compaction_with_concurrent_foreground_writes_and_reclaim() {
    let cfg = WalJournalConfig {
        max_segment_bytes: 160,
        compaction_frame_threshold: 6,
        compaction_byte_threshold: 512,
        retained_segment_limit: 1,
        max_reclaimable_segments: 2,
        checksum_algorithm: ChecksumAlgorithm::DualCrc32AndFnv1a64,
    };
    let Some(mut engine) = must_ok(WalAutosaveEngine::new(cfg.clone()), "初始化压缩测试引擎")
    else {
        return;
    };

    for idx in 1..=8u32 {
        let _ = must_ok(
            engine.append_mutation(
                ProjectMutationOp::SetTrackGainMillidb {
                    track_id: idx,
                    gain_millidb: (idx as i32) * 15,
                },
                4000 + u64::from(idx),
            ),
            "写入触发压缩的日志帧",
        );
    }

    let trigger = engine.check_compaction_trigger();
    assert_eq!(
        trigger,
        Some(CompactionTriggerReason::FrameCountThresholdReached)
    );

    let Some(job_id) = must_ok(
        engine.begin_async_compaction(CompactionTriggerReason::FrameCountThresholdReached, 4100),
        "启动异步检查点压缩",
    ) else {
        return;
    };
    assert_eq!(job_id, 1);
    assert!(matches!(
        engine.compaction_phase(),
        CompactionPhase::SnapshotPrepared { target_lsn: 8, .. }
    ));

    let _ = must_ok(
        engine.append_mutation(
            ProjectMutationOp::SetProjectProperty {
                key: "mix_bus".to_string(),
                value: "master_v2".to_string(),
            },
            4150,
        ),
        "压缩期间前台追加帧9",
    );
    let _ = must_ok(
        engine.append_mutation(
            ProjectMutationOp::SetTempoMillibpm { millibpm: 140_000 },
            4160,
        ),
        "压缩期间前台追加帧10",
    );

    let Some(compaction_report) = must_ok(
        engine.commit_async_compaction(4200),
        "提交异步检查点压缩并回收旧段",
    ) else {
        return;
    };

    assert_eq!(compaction_report.checkpoint_id, 1);
    assert_eq!(compaction_report.target_lsn, 8);
    assert!(!compaction_report.reclaimed_segment_ids.is_empty());
    assert!(compaction_report.reclaimed_bytes > 0);
    assert_eq!(engine.active_checkpoint_id(), 1);
    assert_eq!(engine.checkpoint_lsn(), 8);

    let Some(target_digest) = must_ok(engine.project_state().state_digest(), "计算压缩后状态摘要")
    else {
        return;
    };

    let (manifest, snapshots, segments) = engine.into_storage_parts();
    let Some((recovered, rec_report)) = must_ok(
        WalAutosaveEngine::recover_from_storage(
            cfg,
            manifest,
            snapshots,
            segments,
            RecoveryPolicy::TruncateTornTailAndReplay,
            4300,
        ),
        "从检查点加增量段恢复",
    ) else {
        return;
    };

    assert_eq!(rec_report.loaded_checkpoint_id, 1);
    assert_eq!(rec_report.baseline_lsn, 8);
    assert_eq!(rec_report.replayed_frames, 2);
    assert_eq!(rec_report.recovered_lsn, 10);
    assert_eq!(recovered.project_state().tempo_millibpm, 140_000);
    assert_eq!(
        recovered
            .project_state()
            .properties
            .get("mix_bus")
            .map(String::as_str),
        Some("master_v2")
    );
    let Some(recovered_digest) =
        must_ok(recovered.project_state().state_digest(), "校验恢复后摘要")
    else {
        return;
    };
    assert_eq!(recovered_digest, target_digest);
}

#[test]
fn test_dual_buffer_manifest_atomic_switch_and_fallback() {
    let mut manifest = DualBufferManifest::new();
    let mut segs1 = std::collections::BTreeSet::new();
    segs1.insert(1);
    let rec1 = ManifestRecord::build(1, 0, 0, 1, segs1);
    let Some(slot1) = must_ok(manifest.switch_atomic(rec1), "首次写入清单槽位A") else {
        return;
    };
    assert_eq!(slot1, ManifestSlotId::SlotA);

    let mut segs2 = std::collections::BTreeSet::new();
    segs2.insert(2);
    let rec2 = ManifestRecord::build(2, 1, 10, 11, segs2);
    let Some(slot2) = must_ok(manifest.switch_atomic(rec2), "二次切换至清单槽位B") else {
        return;
    };
    assert_eq!(slot2, ManifestSlotId::SlotB);

    let Some((loaded_slot, loaded_rec, warn)) =
        must_ok(manifest.load_latest_valid(), "读取最新清单")
    else {
        return;
    };
    assert_eq!(loaded_slot, ManifestSlotId::SlotB);
    assert_eq!(loaded_rec.epoch, 2);
    assert!(warn.is_none());

    manifest.corrupt_slot_for_simulation(ManifestSlotId::SlotB, vec![0xAA; 64]);
    let Some((fallback_slot, fallback_rec, fallback_warn)) =
        must_ok(manifest.load_latest_valid(), "槽位B损坏时回退至槽位A")
    else {
        return;
    };
    assert_eq!(fallback_slot, ManifestSlotId::SlotA);
    assert_eq!(fallback_rec.epoch, 1);
    assert!(fallback_warn.is_some());

    manifest.corrupt_slot_for_simulation(ManifestSlotId::SlotA, vec![0x55; 12]);
    let both_bad = manifest.load_latest_valid();
    assert!(matches!(both_bad, Err(WalError::ManifestUnavailable(_))));
}

#[test]
fn test_read_only_safe_degradation_on_both_manifests_corrupted_and_write_failure() {
    let cfg = WalJournalConfig::default();
    let Some(mut engine) = must_ok(WalAutosaveEngine::new(cfg.clone()), "初始化降级测试引擎")
    else {
        return;
    };

    engine.inject_next_write_failure("磁盘空间不足");
    let write_err = engine.append_mutation(
        ProjectMutationOp::SetTempoMillibpm { millibpm: 135_000 },
        5000,
    );
    assert!(matches!(write_err, Err(WalError::StorageWriteFailure(_))));
    assert!(matches!(
        engine.access_mode(),
        EngineAccessMode::ReadOnlyDegraded { .. }
    ));

    let blocked = engine.append_mutation(
        ProjectMutationOp::SetTempoMillibpm { millibpm: 136_000 },
        5010,
    );
    assert!(matches!(blocked, Err(WalError::ReadOnlyDegraded(_))));

    let _ = must_ok(engine.exit_read_only_after_repair(), "修复后解除只读模式");
    assert_eq!(engine.access_mode(), &EngineAccessMode::ReadWrite);
    assert!(
        engine
            .append_mutation(
                ProjectMutationOp::SetTempoMillibpm { millibpm: 136_000 },
                5020
            )
            .is_ok()
    );

    engine.simulate_corrupt_manifest_slot(ManifestSlotId::SlotA, vec![0u8; 8]);
    engine.simulate_corrupt_manifest_slot(ManifestSlotId::SlotB, vec![0u8; 8]);
    let (manifest, snapshots, segments) = engine.into_storage_parts();

    let Some((degraded_engine, report)) = must_ok(
        WalAutosaveEngine::recover_from_storage(
            cfg,
            manifest,
            snapshots,
            segments,
            RecoveryPolicy::TruncateTornTailAndReplay,
            5100,
        ),
        "双槽损坏时安全降级只读",
    ) else {
        return;
    };

    assert!(matches!(
        report.final_mode,
        EngineAccessMode::ReadOnlyDegraded { .. }
    ));
    assert!(matches!(
        degraded_engine.access_mode(),
        EngineAccessMode::ReadOnlyDegraded { .. }
    ));
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    );
}

#[test]
fn test_corrupted_middle_segment_triggers_read_only_degradation_and_strict_mode_errors() {
    let cfg = WalJournalConfig {
        max_segment_bytes: 120,
        ..WalJournalConfig::default()
    };
    let Some(mut engine) = must_ok(
        WalAutosaveEngine::new(cfg.clone()),
        "初始化多段损坏测试引擎",
    ) else {
        return;
    };

    for idx in 1..=6u32 {
        let _ = must_ok(
            engine.append_mutation(
                ProjectMutationOp::SetTrackMute {
                    track_id: idx,
                    muted: idx % 2 == 0,
                },
                6000 + u64::from(idx),
            ),
            "写入多段日志帧",
        );
    }

    assert!(engine.segments().len() >= 2);
    let _ = must_ok(
        engine.simulate_corrupt_segment_byte(1, 50),
        "破坏第一段中间字节",
    );

    let (manifest, snapshots, segments) = engine.into_storage_parts();

    let strict_res = WalAutosaveEngine::recover_from_storage(
        cfg.clone(),
        manifest.clone(),
        snapshots.clone(),
        segments.clone(),
        RecoveryPolicy::StrictFailOnAnyCorruption,
        6100,
    );
    assert!(matches!(strict_res, Err(WalError::CorruptedFrame { .. })));

    let Some((degraded, report)) = must_ok(
        WalAutosaveEngine::recover_from_storage(
            cfg,
            manifest,
            snapshots,
            segments,
            RecoveryPolicy::TruncateTornTailAndReplay,
            6100,
        ),
        "中间段损坏时降级只读",
    ) else {
        return;
    };
    assert!(matches!(
        report.final_mode,
        EngineAccessMode::ReadOnlyDegraded { .. }
    ));
    assert!(matches!(
        degraded.access_mode(),
        EngineAccessMode::ReadOnlyDegraded { .. }
    ));
}

#[test]
fn test_abort_compaction_preserves_existing_manifest_and_segments() {
    let cfg = WalJournalConfig {
        max_segment_bytes: 256,
        ..WalJournalConfig::default()
    };
    let Some(mut engine) = must_ok(WalAutosaveEngine::new(cfg), "初始化中止压缩测试引擎")
    else {
        return;
    };

    let _ = must_ok(
        engine.append_mutation(
            ProjectMutationOp::SetTrackGainMillidb {
                track_id: 9,
                gain_millidb: 120,
            },
            7000,
        ),
        "写入帧1",
    );
    let before_checkpoint = engine.active_checkpoint_id();
    let _ = must_ok(
        engine.begin_async_compaction(CompactionTriggerReason::ManualRequested, 7010),
        "发起手动压缩",
    );
    let _ = must_ok(
        engine.abort_async_compaction("模拟压缩后台取消"),
        "中止压缩任务",
    );

    assert!(matches!(
        engine.compaction_phase(),
        CompactionPhase::Aborted { job_id: 1, .. }
    ));
    assert_eq!(engine.active_checkpoint_id(), before_checkpoint);
    assert!(engine.snapshots().is_empty());
}

#[test]
fn test_corrupted_checkpoint_snapshot_degrades_safely() {
    let cfg = WalJournalConfig {
        max_segment_bytes: 256,
        ..WalJournalConfig::default()
    };
    let Some(mut engine) = must_ok(
        WalAutosaveEngine::new(cfg.clone()),
        "初始化快照损坏测试引擎",
    ) else {
        return;
    };

    let _ = must_ok(
        engine.append_mutation(
            ProjectMutationOp::SetTempoMillibpm { millibpm: 118_000 },
            8000,
        ),
        "写入帧1",
    );
    let _ = must_ok(
        engine.begin_async_compaction(CompactionTriggerReason::ManualRequested, 8010),
        "准备检查点",
    );
    let _ = must_ok(engine.commit_async_compaction(8020), "提交检查点");
    let _ = must_ok(
        engine.simulate_corrupt_snapshot_byte(1, 44),
        "破坏检查点快照字节",
    );

    let (manifest, snapshots, segments) = engine.into_storage_parts();
    let Some((_, report)) = must_ok(
        WalAutosaveEngine::recover_from_storage(
            cfg,
            manifest,
            snapshots,
            segments,
            RecoveryPolicy::TruncateTornTailAndReplay,
            8100,
        ),
        "快照损坏降级恢复",
    ) else {
        return;
    };
    assert!(matches!(
        report.final_mode,
        EngineAccessMode::ReadOnlyDegraded { .. }
    ));
    assert!(report.diagnostics.iter().any(
        |d| d.severity == DiagnosticSeverity::Error && d.message.contains("检查点快照校验失败")
    ));
}

#[test]
fn test_decode_frame_at_reports_torn_tail_and_corrupted_magic() {
    let short = vec![0x4C, 0x41, 0x57, 0x55, 0x01];
    assert!(matches!(
        decode_frame_at(1, &short, 0),
        FrameDecodeOutcome::TornTail { .. }
    ));

    let bad_magic = vec![0xFFu8; 64];
    assert!(matches!(
        decode_frame_at(1, &bad_magic, 0),
        FrameDecodeOutcome::Corrupted { .. }
    ));
}
