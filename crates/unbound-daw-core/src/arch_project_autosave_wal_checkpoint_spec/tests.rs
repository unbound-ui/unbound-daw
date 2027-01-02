use super::*;

fn default_policies() -> (CheckpointPolicy, RingRetentionPolicy, DiskQuotaBudget) {
    (
        CheckpointPolicy {
            max_frames_since_checkpoint: 4,
            max_wal_bytes_since_checkpoint: 1024,
            max_interval_ms: 5_000,
            min_retained_tail_frames: 0,
        },
        RingRetentionPolicy {
            max_retained_epochs: 3,
            promote_oldest_to_full_baseline: true,
        },
        DiskQuotaBudget {
            max_total_bytes: 16_384,
            max_wal_bytes: 8_192,
            max_snapshots_bytes: 8_192,
            warning_ratio_permille: 800,
        },
    )
}

#[test]
fn test_normal_append_monotonic_lsn_and_crc32() -> Result<(), String> {
    let (cp, ret, quota) = default_policies();
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    let f1 = engine
        .append_frame(1_000, WalOpKind::TrackInsert, 101, b"lead-vocal")
        .map_err(|err| format!("追加第 1 帧失败: {err}"))?;
    let f2 = engine
        .append_frame(1_200, WalOpKind::ClipEdit, 202, b"verse-take-3")
        .map_err(|err| format!("追加第 2 帧失败: {err}"))?;
    let f3 = engine
        .append_frame(1_400, WalOpKind::PluginParam, 303, b"eq-lowcut-80hz")
        .map_err(|err| format!("追加第 3 帧失败: {err}"))?;

    assert_eq!(f1.lsn, 1, "首帧日志序列号必须为 1");
    assert_eq!(f2.lsn, 2, "第 2 帧日志序列号必须严格递增为 2");
    assert_eq!(f3.lsn, 3, "第 3 帧日志序列号必须严格递增为 3");
    assert!(f1.verify_checksum(), "第 1 帧校验和必须通过验证");
    assert!(f2.verify_checksum(), "第 2 帧校验和必须通过验证");
    assert!(f3.verify_checksum(), "第 3 帧校验和必须通过验证");
    assert_eq!(f1.op_kind.label(), "新增轨道", "操作标签应为简体中文");
    assert_eq!(engine.last_lsn(), 3, "最新日志序列号应推进至 3");
    assert_eq!(engine.active_entities().len(), 3, "活跃实体数量应为 3");
    Ok(())
}

#[test]
fn test_checkpoint_trigger_policies_and_wal_truncation() -> Result<(), String> {
    let (mut cp, ret, quota) = default_policies();
    cp.max_frames_since_checkpoint = 3;
    cp.min_retained_tail_frames = 1;
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    assert_eq!(
        engine.should_trigger_checkpoint(10_000),
        None,
        "无待固化日志帧时不应触发检查点"
    );

    engine
        .append_frame(1_000, WalOpKind::TrackInsert, 1, b"kick")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    assert_eq!(
        engine.should_trigger_checkpoint(6_000),
        Some(CheckpointTriggerReason::TimeIntervalThreshold),
        "超过最大时间间隔阈值时应触发时间检查点"
    );

    engine
        .append_frame(1_100, WalOpKind::AutomationPoint, 2, b"gain-ramp")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .append_frame(1_200, WalOpKind::MixerRouting, 3, b"bus-drums")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    let reason = engine.should_trigger_checkpoint(1_200);
    assert_eq!(
        reason,
        Some(CheckpointTriggerReason::FrameCountThreshold),
        "达到帧数阈值时应优先触发帧数检查点"
    );

    let (record, watermark, evicted) = engine
        .commit_incremental_checkpoint(1_250, CheckpointTriggerReason::FrameCountThreshold)
        .map_err(|err| format!("提交检查点失败: {err}"))?;
    assert_eq!(record.snapshot_epoch, 1, "首个检查点世代号应为 1");
    assert_eq!(record.base_epoch, None, "首个检查点应为全量基线快照");
    assert_eq!(record.checkpoint_lsn, 3, "检查点水位应与最新日志序号对齐");
    assert_eq!(
        record.trigger_reason.label(),
        "日志帧数达到检查点阈值",
        "检查点触发原因文案应为简体中文"
    );
    assert_eq!(
        watermark.safe_truncate_lsn, 2,
        "保留 1 条热尾帧后安全截断水位应为 2"
    );
    assert_eq!(watermark.reclaimed_frames, 2, "本次截断应回收 2 条日志帧");
    assert!(watermark.reclaimed_bytes > 0, "本次截断应回收正数字节数");
    assert!(evicted.is_empty(), "未超过保留上限时不应淘汰旧世代");
    assert_eq!(engine.wal_frames().len(), 1, "截断后应仅剩 1 条热尾帧");
    assert_eq!(
        engine.last_checkpoint_lsn(),
        3,
        "已固化检查点水位应更新为 3"
    );

    let second_try =
        engine.commit_incremental_checkpoint(1_300, CheckpointTriggerReason::ManualFlush);
    assert_eq!(
        second_try,
        Err(WalCheckpointError::NoPendingChangesForCheckpoint),
        "检查点之后无新增变更时应返回无待固化变更错误"
    );
    Ok(())
}

#[test]
fn test_crash_replay_and_dry_run_read_only_isolation() -> Result<(), String> {
    let (cp, ret, quota) = default_policies();
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    engine
        .append_frame(500, WalOpKind::TrackInsert, 10, b"piano")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .append_frame(600, WalOpKind::MarkerUpdate, 20, b"chorus-bar-17")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .commit_incremental_checkpoint(700, CheckpointTriggerReason::ManualFlush)
        .map_err(|err| format!("提交检查点失败: {err}"))?;

    engine
        .append_frame(800, WalOpKind::ClipEdit, 10, b"piano-quantized")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .append_frame(900, WalOpKind::TrackRemove, 20, b"remove-marker")
        .map_err(|err| format!("追加帧失败: {err}"))?;

    let frames_before = engine.wal_frames().len();
    let digest_before = compute_state_digest(engine.active_entities());

    let plan = engine.dry_run_recovery();
    assert!(plan.is_clean_recovery, "健康日志重放预演应判定为干净恢复");
    assert_eq!(plan.base_snapshot_epoch, Some(1), "应从第 1 世代检查点起步");
    assert_eq!(plan.base_checkpoint_lsn, 2, "基线水位应为 2");
    assert_eq!(
        plan.replayed_frame_count, 2,
        "应重放检查点之后的 2 条完整日志帧"
    );
    assert_eq!(plan.recovered_lsn, 4, "重放后恢复水位应达到 4");
    assert_eq!(
        plan.recovered_state_digest, digest_before,
        "重放恢复后的工程状态摘要必须与崩溃前内存态完全一致"
    );
    assert!(
        !plan.recovered_entities.contains_key(&20),
        "删除操作重放后实体 20 应从状态中移除"
    );
    assert_eq!(
        engine.wal_frames().len(),
        frames_before,
        "只读恢复预演严禁修改内存中的日志帧列表"
    );
    Ok(())
}

#[test]
fn test_torn_tail_detection_and_rollback_recovery() -> Result<(), String> {
    let (cp, ret, quota) = default_policies();
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    engine
        .append_frame(1_000, WalOpKind::TrackInsert, 1, b"bass")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .append_frame(1_100, WalOpKind::PluginParam, 1, b"comp-ratio-4")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    let torn = engine.inject_torn_tail_frame(1_200, WalOpKind::ClipEdit, 1, b"partial-write");
    assert_eq!(
        torn.frame_state,
        FrameIntegrityState::TornTail,
        "注入的尾部故障帧状态必须为尾部撕裂"
    );

    let dry_plan = engine.dry_run_recovery();
    assert!(dry_plan.is_clean_recovery, "仅尾部撕裂帧应允许安全截断恢复");
    assert_eq!(dry_plan.replayed_frame_count, 2, "应重放前 2 条完整帧");
    assert_eq!(
        dry_plan.truncated_torn_tail_count, 1,
        "应检测到 1 条尾部撕裂帧待截断"
    );
    assert_eq!(
        dry_plan.recovered_lsn, 2,
        "回滚后恢复水位应停留在最后完整帧 2"
    );
    assert!(
        dry_plan
            .diagnostics
            .iter()
            .any(|d| d.code == RecoveryDiagnosticCode::TornTailTruncated
                && d.message.contains("尾部撕裂")),
        "诊断列表必须包含简体中文尾部撕裂截断说明"
    );
    assert_eq!(
        engine.wal_frames().len(),
        3,
        "预演阶段不应提前修改磁盘日志帧"
    );

    let applied = engine
        .apply_recovery()
        .map_err(|err| format!("执行尾部撕裂恢复不应失败: {err}"))?;
    assert_eq!(applied.recovered_lsn, 2, "实际恢复水位应为 2");
    assert_eq!(
        engine.wal_frames().len(),
        2,
        "实际恢复后应截断移除尾部撕裂帧"
    );
    assert_eq!(engine.last_lsn(), 2, "恢复后最新日志序号应回退至 2");

    let next_frame = engine
        .append_frame(1_500, WalOpKind::MarkerUpdate, 9, b"post-recovery")
        .map_err(|err| format!("恢复后继续追加日志失败: {err}"))?;
    assert_eq!(next_frame.lsn, 3, "截断回滚后新追加帧序号应从 3 续接");
    Ok(())
}

#[test]
fn test_checksum_mismatch_alert_and_recovery_block() -> Result<(), String> {
    let (cp, ret, quota) = default_policies();
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    engine
        .append_frame(100, WalOpKind::TrackInsert, 1, b"synth")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .append_frame(200, WalOpKind::ClipEdit, 1, b"arp-pattern")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine
        .append_frame(300, WalOpKind::PluginParam, 1, b"cutoff-1200hz")
        .map_err(|err| format!("追加帧失败: {err}"))?;

    assert!(
        engine.corrupt_frame_checksum(2),
        "篡改序号 2 的日志帧校验和应成功"
    );

    let plan = engine.dry_run_recovery();
    assert!(
        !plan.is_clean_recovery,
        "存在校验和损坏帧时不得判定为干净恢复"
    );
    assert_eq!(plan.recovered_lsn, 1, "遇到损坏帧前应仅重放至安全序号 1");
    assert!(
        plan.corrupted_lsns.contains(&2),
        "损坏序号集合必须精确记录序号 2"
    );
    assert!(
        plan.diagnostics.iter().any(
            |d| d.code == RecoveryDiagnosticCode::ChecksumMismatchDetected
                && d.message.contains("校验和不匹配")
        ),
        "诊断信息必须包含简体中文校验和不匹配告警"
    );

    let result = engine.apply_recovery();
    match result {
        Err(WalCheckpointError::ChecksumMismatch {
            lsn,
            recorded_crc,
            computed_crc,
        }) => {
            assert_eq!(lsn, 2, "报错序号应为 2");
            assert_ne!(recorded_crc, computed_crc, "记录值与计算值应不同");
            let msg = format!(
                "{}",
                WalCheckpointError::ChecksumMismatch {
                    lsn,
                    recorded_crc,
                    computed_crc,
                }
            );
            assert!(
                msg.contains("日志帧校验和不匹配"),
                "错误展示文案必须为简体中文"
            );
        }
        other => {
            return Err(format!("预期返回校验和不匹配错误，实际结果: {other:?}"));
        }
    }
    Ok(())
}

#[test]
fn test_lsn_gap_and_mid_log_torn_frame_detection() -> Result<(), String> {
    let (cp, ret, quota) = default_policies();
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    engine
        .append_frame(100, WalOpKind::TrackInsert, 1, b"strings")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    let gap_frame = WalFrame::new(5, 200, WalOpKind::ClipEdit, 1, b"skipped-lsn");
    engine.inject_raw_frame_for_fault_test(gap_frame);

    let gap_plan = engine.dry_run_recovery();
    assert!(
        !gap_plan.is_clean_recovery,
        "存在序列号断层时不应判定为干净恢复"
    );
    assert!(
        gap_plan.corrupted_lsns.contains(&5),
        "断层序号 5 应被纳入异常序号集合"
    );
    let gap_err = engine.apply_recovery();
    assert_eq!(
        gap_err,
        Err(WalCheckpointError::NonMonotonicLsn {
            previous_lsn: 1,
            observed_lsn: 5,
        }),
        "执行恢复时应阻断并返回序列号不连续错误"
    );

    let mut engine_mid = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;
    engine_mid
        .append_frame(100, WalOpKind::TrackInsert, 1, b"brass")
        .map_err(|err| format!("追加帧失败: {err}"))?;
    engine_mid.inject_torn_tail_frame(200, WalOpKind::ClipEdit, 1, b"mid-torn");
    engine_mid
        .append_frame(300, WalOpKind::MarkerUpdate, 2, b"after-torn")
        .map_err(|err| format!("追加帧失败: {err}"))?;

    let mid_err = engine_mid.apply_recovery();
    assert_eq!(
        mid_err,
        Err(WalCheckpointError::MidLogTornFrame { lsn: 2 }),
        "非尾部撕裂帧必须触发阻断错误"
    );
    Ok(())
}

#[test]
fn test_ring_retention_eviction_and_baseline_promotion() -> Result<(), String> {
    let (cp, mut ret, quota) = default_policies();
    ret.max_retained_epochs = 2;
    ret.promote_oldest_to_full_baseline = true;
    let mut engine = AutosaveWalEngine::new(cp, ret, quota)
        .map_err(|err| format!("创建自动保存引擎失败: {err}"))?;

    for idx in 1_u64..=3 {
        let payload = format!("track-state-{idx}");
        engine
            .append_frame(idx * 1_000, WalOpKind::TrackInsert, idx, payload.as_bytes())
            .map_err(|err| format!("第 {idx} 轮追加帧失败: {err}"))?;
        let (_, _, evicted) = engine
            .commit_incremental_checkpoint(idx * 1_000 + 50, CheckpointTriggerReason::ManualFlush)
            .map_err(|err| format!("第 {idx} 轮提交检查点失败: {err}"))?;
        if idx <= 2 {
            assert!(evicted.is_empty(), "前 2 个世代不应触发环形淘汰");
        } else {
            assert_eq!(evicted, vec![1], "第 3 世代提交后应淘汰最旧的第 1 世代");
        }
    }

    let cps = engine.checkpoints();
    assert_eq!(cps.len(), 2, "环形保留队列长度必须严格受限于 2");
    assert_eq!(cps[0].snapshot_epoch, 2, "最旧保留世代应为第 2 世代");
    assert_eq!(
        cps[0].base_epoch, None,
        "淘汰原全量基线后，次旧世代必须自动提升为全量基线以防断链"
    );
    assert_eq!(cps[1].snapshot_epoch, 3, "最新世代应为第 3 世代");
    assert_eq!(
        cps[1].base_epoch,
        Some(2),
        "最新增量世代应指向第 2 世代作为基线"
    );
    Ok(())
}

#[test]
fn test_disk_quota_budget_warning_and_enforcement() -> Result<(), String> {
    let invalid_policy = CheckpointPolicy {
        max_frames_since_checkpoint: 0,
        max_wal_bytes_since_checkpoint: 512,
        max_interval_ms: 1_000,
        min_retained_tail_frames: 0,
    };
    let (_, ret, quota) = default_policies();
    let invalid_res = AutosaveWalEngine::new(invalid_policy, ret, quota);
    assert!(
        matches!(invalid_res, Err(WalCheckpointError::InvalidPolicy { .. })),
        "零帧数阈值策略必须被初始化校验拒绝"
    );

    let (cp, ret, _) = default_policies();
    let tight_quota = DiskQuotaBudget {
        max_total_bytes: 360,
        max_wal_bytes: 150,
        max_snapshots_bytes: 220,
        warning_ratio_permille: 500,
    };
    let mut engine = AutosaveWalEngine::new(cp, ret, tight_quota)
        .map_err(|err| format!("创建紧凑配额引擎失败: {err}"))?;

    engine
        .append_frame(100, WalOpKind::TrackInsert, 1, &[7_u8; 60])
        .map_err(|err| format!("首次写入在配额内不应失败: {err}"))?;
    let wal_err = engine.append_frame(200, WalOpKind::ClipEdit, 2, &[9_u8; 60]);
    assert!(
        matches!(wal_err, Err(WalCheckpointError::WalQuotaExceeded { .. })),
        "超出预写日志配额上限时必须返回预写日志超限错误"
    );

    engine
        .commit_incremental_checkpoint(300, CheckpointTriggerReason::WalByteThreshold)
        .map_err(|err| format!("提交检查点释放日志空间失败: {err}"))?;
    let usage = engine.quota_usage();
    assert_eq!(usage.wal_bytes, 0, "检查点截断后活跃日志字节应归零");
    assert!(usage.snapshots_bytes > 0, "快照应占用配额空间");
    assert!(
        usage.total_bytes <= tight_quota.max_total_bytes,
        "总占用不得超过总配额"
    );

    engine
        .append_frame(400, WalOpKind::TrackInsert, 2, &[5_u8; 60])
        .map_err(|err| format!("截断释放空间后应允许继续写入: {err}"))?;
    let usage_after = engine.quota_usage();
    assert!(
        usage_after.near_limit,
        "占用率超过千分之 500 阈值后应触发配额预警标志"
    );
    assert!(
        usage_after.utilization_permille >= 500,
        "配额利用率千分比应不低于 500"
    );

    let snap_err = engine.commit_incremental_checkpoint(500, CheckpointTriggerReason::ManualFlush);
    assert!(
        matches!(
            snap_err,
            Err(WalCheckpointError::SnapshotQuotaExceeded { .. })
        ),
        "累计快照超出快照子配额上限时必须返回快照配额超限错误"
    );
    Ok(())
}
