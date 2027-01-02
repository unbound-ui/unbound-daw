use super::*;

fn make_param_submission(
    target_id: u64,
    param_index: u32,
    source_tag: u32,
    before_q16: i64,
    after_q16: i64,
    timestamp_ms: u64,
    payload_bytes: u64,
) -> CommandSubmission {
    let seed = target_id
        .wrapping_mul(31)
        .wrapping_add(u64::from(param_index))
        .wrapping_add(timestamp_ms);
    CommandSubmission {
        kind: CommandKind::ParameterAdjust,
        label: String::from("推子增益连续微调"),
        timestamp_ms,
        payload_bytes,
        payload_hash: compute_fnv1a_64(&seed.to_le_bytes()),
        coalesce_key: Some(CoalesceKey {
            target_id,
            param_index,
            source_tag,
        }),
        param_delta: Some(ParameterDelta::new(before_q16, after_q16)),
        force_no_coalesce: false,
    }
}

fn make_clip_submission(
    kind: CommandKind,
    label: &str,
    timestamp_ms: u64,
    payload_bytes: u64,
) -> CommandSubmission {
    CommandSubmission {
        kind,
        label: String::from(label),
        timestamp_ms,
        payload_bytes,
        payload_hash: compute_fnv1a_64(label.as_bytes()),
        coalesce_key: None,
        param_delta: None,
        force_no_coalesce: false,
    }
}

#[test]
fn test_coalescing_window_noop_cancel_and_barriers() -> Result<(), String> {
    let mut cfg = JournalPolicyConfig::default();
    cfg.coalesce.window_ms = 500;
    cfg.coalesce.max_merged_steps = 4;
    cfg.coalesce.cancel_noop_within_deadband_q16 = 8;
    let mut engine = UndoCommandJournalEngine::new(cfg).map_err(|e| e.to_string())?;

    let d1 = engine
        .record_command(make_param_submission(10, 1, 1, 0, 1000, 100, 256))
        .map_err(|e| e.to_string())?;
    let n1 = match d1 {
        CoalesceDecision::OpenedNewEntry {
            new_node_id,
            reason: CoalesceRejectionReason::NoPreviousCommand,
        } => new_node_id,
        other => return Err(format!("首条命令决策异常：{:?}", other)),
    };

    let d2 = engine
        .record_command(make_param_submission(10, 1, 1, 1000, 2400, 250, 256))
        .map_err(|e| e.to_string())?;
    match d2 {
        CoalesceDecision::Merged {
            target_node_id,
            merged_steps,
            bytes_saved,
        } => {
            assert_eq!(target_node_id, n1);
            assert_eq!(merged_steps, 2);
            assert_eq!(bytes_saved, 256);
        }
        other => return Err(format!("窗口内同键命令应合并：{:?}", other)),
    }

    let d3 = engine
        .record_command(make_param_submission(10, 1, 2, 2400, 3000, 300, 256))
        .map_err(|e| e.to_string())?;
    match d3 {
        CoalesceDecision::OpenedNewEntry {
            reason: CoalesceRejectionReason::SourceMismatch,
            ..
        } => {}
        other => return Err(format!("不同来源标识应拒绝合并：{:?}", other)),
    }

    let d4 = engine
        .record_command(make_param_submission(10, 1, 2, 3000, 2404, 420, 256))
        .map_err(|e| e.to_string())?;
    match d4 {
        CoalesceDecision::CancelledNoOp {
            bytes_reclaimed, ..
        } => {
            assert_eq!(bytes_reclaimed, 256);
        }
        other => return Err(format!("回到死区原值应触发净零抵消：{:?}", other)),
    }
    assert_eq!(engine.cursor_node_id(), n1);

    let d5 = engine
        .record_command(make_param_submission(10, 1, 1, 2400, 2800, 1200, 256))
        .map_err(|e| e.to_string())?;
    match d5 {
        CoalesceDecision::OpenedNewEntry {
            reason: CoalesceRejectionReason::WindowExpired,
            ..
        } => {}
        other => return Err(format!("超时窗口应开启新条目：{:?}", other)),
    }

    let d6 = engine
        .record_command(make_clip_submission(
            CommandKind::TrackRoutingChange,
            "重连总线侧链路由",
            1250,
            1024,
        ))
        .map_err(|e| e.to_string())?;
    match d6 {
        CoalesceDecision::OpenedNewEntry {
            reason: CoalesceRejectionReason::BarrierCommandKind,
            ..
        } => {}
        other => return Err(format!("结构屏障命令不得合并：{:?}", other)),
    }

    let audit = engine.run_deterministic_audit();
    assert!(audit.passed);
    Ok(())
}

#[test]
fn test_nested_transactions_commit_and_abort_rollback() -> Result<(), String> {
    let mut engine =
        UndoCommandJournalEngine::new(JournalPolicyConfig::default()).map_err(|e| e.to_string())?;

    let tx_outer = engine
        .begin_transaction(String::from("批量切片对齐事务"), 100)
        .map_err(|e| e.to_string())?;
    engine
        .record_command(make_clip_submission(
            CommandKind::ClipMove,
            "移动主唱片段",
            110,
            512,
        ))
        .map_err(|e| e.to_string())?;

    let _tx_inner = engine
        .begin_transaction(String::from("子事务微调"), 120)
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.active_transaction_depth(), 2);
    engine
        .record_command(make_clip_submission(
            CommandKind::ClipSplit,
            "切分瞬态点",
            130,
            384,
        ))
        .map_err(|e| e.to_string())?;

    let undo_err = engine.undo();
    assert!(matches!(
        undo_err,
        Err(JournalPolicyError::TransactionStillOpen { active_depth: 2 })
    ));

    let aborted_nodes = engine.abort_transaction(140).map_err(|e| e.to_string())?;
    assert_eq!(aborted_nodes, 1);
    assert_eq!(engine.active_transaction_depth(), 1);
    assert_eq!(engine.resource_usage().memory_bytes, 512);

    let summary = engine.commit_transaction(150).map_err(|e| e.to_string())?;
    assert_eq!(summary.transaction_id, tx_outer);
    assert_eq!(summary.committed_nodes, 1);
    assert_eq!(summary.total_bytes, 512);
    assert_eq!(engine.active_transaction_depth(), 0);

    let audit = engine.run_deterministic_audit();
    assert!(audit.passed);
    assert!(audit.findings.is_empty());
    Ok(())
}

#[test]
fn test_nonlinear_branching_tree_and_pruning_budget() -> Result<(), String> {
    let mut cfg = JournalPolicyConfig::default();
    cfg.branch_prune.max_branches = 2;
    cfg.branch_prune.protected_recent_branches = 1;
    cfg.branch_prune.inactive_branch_ttl_ms = 5000;
    let mut engine = UndoCommandJournalEngine::new(cfg).map_err(|e| e.to_string())?;

    engine
        .record_command(make_clip_submission(
            CommandKind::ClipMove,
            "基础主链操作",
            100,
            1024,
        ))
        .map_err(|e| e.to_string())?;
    let fork_id = engine.cursor_node_id();

    engine
        .record_command(make_clip_submission(
            CommandKind::ClipSplit,
            "主链分支一",
            200,
            2048,
        ))
        .map_err(|e| e.to_string())?;
    let branch_a_tip = engine.cursor_node_id();

    engine.undo().map_err(|e| e.to_string())?;
    assert_eq!(engine.cursor_node_id(), fork_id);

    engine
        .record_command(make_clip_submission(
            CommandKind::PluginStateMutation,
            "受保护保存点分支",
            300,
            2048,
        ))
        .map_err(|e| e.to_string())?;
    let saved_tip = engine.cursor_node_id();
    let _sp = engine.mark_save_point().map_err(|e| e.to_string())?;

    engine.checkout_node(fork_id).map_err(|e| e.to_string())?;
    engine
        .record_command(make_clip_submission(
            CommandKind::ClipMove,
            "近期备选分支",
            400,
            1024,
        ))
        .map_err(|e| e.to_string())?;

    engine.checkout_node(fork_id).map_err(|e| e.to_string())?;
    engine
        .record_command(make_clip_submission(
            CommandKind::ClipMove,
            "当前活动分支",
            500,
            1024,
        ))
        .map_err(|e| e.to_string())?;
    let active_tip = engine.cursor_node_id();

    let report = engine
        .prune_inactive_branches(6500, false)
        .map_err(|e| e.to_string())?;
    assert!(!report.pruned_branch_ids.is_empty());
    assert!(report.reclaimed_memory_bytes >= 2048);
    assert_eq!(report.skipped_protected_branches, 1);
    assert!(engine.node(branch_a_tip).is_none());
    assert!(engine.node(saved_tip).is_some());
    assert!(engine.node(active_tip).is_some());

    engine.checkout_node(saved_tip).map_err(|e| e.to_string())?;
    assert_eq!(engine.cursor_node_id(), saved_tip);

    let audit = engine.run_deterministic_audit();
    assert!(audit.passed);
    Ok(())
}

#[test]
fn test_periodic_checkpoints_thinning_and_reconstruction_plan() -> Result<(), String> {
    let mut cfg = JournalPolicyConfig::default();
    cfg.checkpoint.interval_commands = 3;
    cfg.checkpoint.max_retained_checkpoints = 2;
    cfg.checkpoint.compression_ratio_permille = 500;
    let mut engine = UndoCommandJournalEngine::new(cfg).map_err(|e| e.to_string())?;

    for idx in 1..=3_u64 {
        engine
            .record_command(make_clip_submission(
                CommandKind::ClipMove,
                &format!("片段编辑-{}", idx),
                idx * 100,
                1000,
            ))
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(
        engine.evaluate_checkpoint_need(350),
        CheckpointDecision::Required {
            reason: CheckpointTriggerReason::CommandIntervalReached
        }
    );

    let cp1 = engine
        .create_checkpoint(20_000, compute_fnv1a_64(b"state-1"), 400, false)
        .map_err(|e| e.to_string())?;
    assert_eq!(cp1.compressed_bytes, 10_000);

    engine
        .record_command(make_clip_submission(
            CommandKind::TempoMapEdit,
            "曲速变更屏障",
            500,
            1000,
        ))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine.evaluate_checkpoint_need(510),
        CheckpointDecision::Required {
            reason: CheckpointTriggerReason::StructuralBarrier
        }
    );
    let cp2 = engine
        .create_checkpoint(22_000, compute_fnv1a_64(b"state-2"), 520, false)
        .map_err(|e| e.to_string())?;

    engine
        .record_command(make_clip_submission(
            CommandKind::ClipSplit,
            "后续切片一",
            600,
            1200,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .record_command(make_clip_submission(
            CommandKind::ClipSplit,
            "后续切片二",
            700,
            1500,
        ))
        .map_err(|e| e.to_string())?;
    let cp3 = engine
        .create_checkpoint(24_000, compute_fnv1a_64(b"state-3"), 750, false)
        .map_err(|e| e.to_string())?;

    assert_eq!(engine.checkpoint_count(), 2);
    assert!(engine.checkpoint(cp1.checkpoint_id).is_none());
    assert!(engine.checkpoint(cp2.checkpoint_id).is_some());
    assert!(engine.checkpoint(cp3.checkpoint_id).is_some());

    engine
        .record_command(make_clip_submission(
            CommandKind::PluginStateMutation,
            "混响预设微调",
            800,
            800,
        ))
        .map_err(|e| e.to_string())?;
    let tail_id = engine.cursor_node_id();
    let plan = engine
        .build_reconstruction_plan(tail_id)
        .map_err(|e| e.to_string())?;
    assert!(plan.uses_checkpoint);
    assert_eq!(plan.base_checkpoint_id, Some(cp3.checkpoint_id));
    assert_eq!(plan.replay_node_ids, vec![tail_id]);
    assert_eq!(plan.total_replay_bytes, 800);

    let audit = engine.run_deterministic_audit();
    assert!(audit.passed);
    Ok(())
}

#[test]
fn test_dual_watermark_incremental_compaction_spill_and_fold() -> Result<(), String> {
    let mut cfg = JournalPolicyConfig::default();
    cfg.watermark.memory_soft_bytes = 4096;
    cfg.watermark.memory_hard_bytes = 8192;
    cfg.watermark.disk_soft_bytes = 16384;
    cfg.watermark.disk_hard_bytes = 24576;
    cfg.watermark.min_active_tail_nodes = 2;
    cfg.watermark.cold_spill_age_ms = 1000;
    cfg.watermark.cooldown_ms = 500;
    cfg.watermark.compaction_batch_limit = 8;
    let mut engine = UndoCommandJournalEngine::new(cfg).map_err(|e| e.to_string())?;

    for idx in 1..=5_u64 {
        engine
            .record_command(make_clip_submission(
                CommandKind::PluginStateMutation,
                &format!("大插件状态-{}", idx),
                idx * 100,
                2048,
            ))
            .map_err(|e| e.to_string())?;
    }
    let _cp = engine
        .create_checkpoint(32_000, compute_fnv1a_64(b"cp-mid"), 600, false)
        .map_err(|e| e.to_string())?;

    for idx in 6..=7_u64 {
        engine
            .record_command(make_clip_submission(
                CommandKind::ClipMove,
                &format!("近期活动尾节点-{}", idx),
                idx * 100,
                1024,
            ))
            .map_err(|e| e.to_string())?;
    }

    let before = engine.resource_usage();
    assert_eq!(before.watermark_level, WatermarkLevel::MemoryHard);

    let step1 = engine
        .run_compaction_step(2500)
        .map_err(|e| e.to_string())?;
    assert!(!step1.actions.is_empty());
    assert!(step1.spilled_to_disk_bytes > 0);
    assert!(step1.folded_nodes > 0);

    let after = engine.resource_usage();
    assert!(after.memory_bytes < before.memory_bytes);
    assert!(after.folded_node_count > 0);

    let audit = engine.run_deterministic_audit();
    assert!(audit.passed);
    assert_eq!(audit.verified_memory_bytes, after.memory_bytes);
    assert_eq!(audit.verified_disk_bytes, after.disk_bytes);
    Ok(())
}

#[test]
fn test_wal_crash_recovery_corruption_modes_and_uncommitted_tx() -> Result<(), String> {
    let mut engine =
        UndoCommandJournalEngine::new(JournalPolicyConfig::default()).map_err(|e| e.to_string())?;

    engine
        .record_command(make_clip_submission(
            CommandKind::ClipMove,
            "已落盘普通命令",
            100,
            512,
        ))
        .map_err(|e| e.to_string())?;
    let committed_node = engine.cursor_node_id();

    let _tx = engine
        .begin_transaction(String::from("崩溃时未提交事务"), 200)
        .map_err(|e| e.to_string())?;
    engine
        .record_command(make_clip_submission(
            CommandKind::ClipSplit,
            "悬空事务内命令",
            210,
            512,
        ))
        .map_err(|e| e.to_string())?;
    let dangling_node = engine.cursor_node_id();

    let clean_frames = engine.wal_frames().to_vec();
    let strict_err =
        WalRecoveryEngine::replay_frames(&clean_frames, RecoveryMode::StrictRejectAnyError);
    assert!(matches!(
        strict_err,
        Err(JournalPolicyError::WalStrictRecoveryFailed { .. })
    ));

    let truncate_report =
        WalRecoveryEngine::replay_frames(&clean_frames, RecoveryMode::TruncateTailCorruption)
            .map_err(|e| e.to_string())?;
    assert_eq!(truncate_report.rolled_back_transactions.len(), 1);
    assert!(
        truncate_report
            .recovered_command_nodes
            .contains(&committed_node)
    );
    assert!(
        !truncate_report
            .recovered_command_nodes
            .contains(&dangling_node)
    );

    let mut corrupted = clean_frames;
    if let Some(last) = corrupted.last_mut() {
        last.frame_checksum ^= 0x00ff_00ff;
    }
    let stop_report =
        WalRecoveryEngine::replay_frames(&corrupted, RecoveryMode::StopAtFirstCorruption)
            .map_err(|e| e.to_string())?;
    assert_eq!(stop_report.anomalies.len(), 1);
    assert!(!stop_report.anomalies[0].truncated);
    assert_eq!(stop_report.valid_frames_applied, 1);

    let strict_corrupt =
        WalRecoveryEngine::replay_frames(&corrupted, RecoveryMode::StrictRejectAnyError);
    assert!(matches!(
        strict_corrupt,
        Err(JournalPolicyError::WalChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_config_validation_chinese_errors_and_digest_determinism() -> Result<(), String> {
    let mut bad_cfg = JournalPolicyConfig::default();
    bad_cfg.watermark.memory_hard_bytes = bad_cfg.watermark.memory_soft_bytes;
    let err = match UndoCommandJournalEngine::new(bad_cfg) {
        Ok(_) => return Err(String::from("非法水位配置不应构造成功")),
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("内存硬水位"));

    let mut e1 =
        UndoCommandJournalEngine::new(JournalPolicyConfig::default()).map_err(|e| e.to_string())?;
    let mut e2 =
        UndoCommandJournalEngine::new(JournalPolicyConfig::default()).map_err(|e| e.to_string())?;

    for idx in 1..=4_u64 {
        let sub = make_param_submission(
            99,
            3,
            1,
            (idx as i64 - 1) * 500,
            (idx as i64) * 500,
            idx * 50,
            256,
        );
        e1.record_command(sub.clone()).map_err(|e| e.to_string())?;
        e2.record_command(sub).map_err(|e| e.to_string())?;
    }

    assert_eq!(e1.compute_state_digest(), e2.compute_state_digest());
    assert_eq!(
        e1.verify_wal_chain().map_err(|e| e.to_string())?,
        e2.verify_wal_chain().map_err(|e| e.to_string())?
    );
    assert_eq!(CommandKind::ParameterAdjust.label_zh(), "参数微调");
    assert_eq!(StorageTier::ColdDisk.label_zh(), "冷磁盘层");
    assert_eq!(
        WatermarkLevel::DualHardEmergency.label_zh(),
        "内存磁盘双硬水位紧急"
    );
    assert_eq!(CompactionPhase::Cooldown.label_zh(), "压缩冷却期");
    assert_eq!(
        RecoveryMode::TruncateTailCorruption.label_zh(),
        "自动截断尾部撕裂帧并回滚未提交事务"
    );
    Ok(())
}
