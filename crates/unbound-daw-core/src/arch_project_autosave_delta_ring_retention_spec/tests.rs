use super::{
    AutosaveDeltaRing, AutosaveRetentionError, AutosaveRingConfig, EvictionReason,
    RollbackStrategy, SlotHealth, SlotWriteRequest, SnapshotKind, compute_fnv1a64,
};

fn make_request(
    slot_id: u64,
    sequence: u64,
    timestamp_ms: u64,
    kind: SnapshotKind,
    base_slot_id: Option<u64>,
    payload_bytes: u64,
    edit_ops_count: u32,
    pinned: bool,
) -> SlotWriteRequest {
    SlotWriteRequest {
        slot_id,
        sequence,
        timestamp_ms,
        kind,
        base_slot_id,
        payload_bytes,
        logical_state_bytes: payload_bytes.saturating_mul(2),
        edit_ops_count,
        checksum_fnv64: compute_fnv1a64(&slot_id.to_le_bytes()),
        health: SlotHealth::Verified,
        pinned,
        label: format!("自动保存点-{}", slot_id),
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = AutosaveRingConfig::standard();
    cfg.ring_capacity = 1;
    let err = AutosaveDeltaRing::new(cfg).err();
    assert!(matches!(
        err,
        Some(AutosaveRetentionError::InvalidConfig(_))
    ));
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("配置无效"));
        assert!(msg.contains("2 到 1024"));
    }

    let mut cfg2 = AutosaveRingConfig::standard();
    cfg2.min_free_bytes_reserve = cfg2.max_disk_bytes;
    let err2 = AutosaveDeltaRing::new(cfg2).err();
    assert!(matches!(
        err2,
        Some(AutosaveRetentionError::InvalidConfig(_))
    ));

    let mut cfg3 = AutosaveRingConfig::standard();
    cfg3.max_pinned_slots = cfg3.ring_capacity;
    let err3 = AutosaveDeltaRing::new(cfg3).err();
    assert!(matches!(
        err3,
        Some(AutosaveRetentionError::InvalidConfig(_))
    ));
}

#[test]
fn delta_chain_recording_and_recovery_plan() {
    let cfg = AutosaveRingConfig {
        ring_capacity: 8,
        max_disk_bytes: 100 * 1024,
        soft_quota_ratio_bps: 8_000,
        max_delta_chain_depth: 3,
        max_pinned_slots: 2,
        keyframe_interval_ops: 20,
        require_full_frame_anchor: true,
        protect_latest_verified: true,
        min_free_bytes_reserve: 4 * 1024,
        max_single_delta_bytes: 16 * 1024,
    };
    let mut ring = match AutosaveDeltaRing::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        ring.record_slot(make_request(
            1,
            1,
            1_000,
            SnapshotKind::FullKeyFrame,
            None,
            10_240,
            1,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            2,
            2,
            2_000,
            SnapshotKind::DeltaFrame,
            Some(1),
            2_048,
            5,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            3,
            3,
            3_000,
            SnapshotKind::DeltaFrame,
            Some(2),
            2_048,
            6,
            false
        ))
        .is_ok()
    );
    let out4 = ring.record_slot(make_request(
        4,
        4,
        4_000,
        SnapshotKind::DeltaFrame,
        Some(3),
        2_048,
        4,
        false,
    ));
    let Ok(outcome4) = out4 else {
        assert!(false, "写入第 4 个增量槽位失败");
        return;
    };
    assert!(outcome4.promoted_hint);

    let err_depth = ring.record_slot(make_request(
        5,
        5,
        5_000,
        SnapshotKind::DeltaFrame,
        Some(4),
        2_048,
        3,
        false,
    ));
    assert!(matches!(
        err_depth,
        Err(AutosaveRetentionError::ChainDepthExceeded {
            slot_id: 5,
            depth: 4,
            max_depth: 3
        })
    ));

    let Ok(plan) = ring.build_recovery_chain(4) else {
        assert!(false, "构建恢复链失败");
        return;
    };
    assert_eq!(plan.anchor_slot_id, 1);
    assert_eq!(plan.ordered_slot_ids, vec![1, 2, 3, 4]);
    assert_eq!(plan.delta_steps, 3);
    assert_eq!(plan.total_read_bytes, 10_240 + 2_048 * 3);
}

#[test]
fn ring_wrap_and_pinned_protection() {
    let cfg = AutosaveRingConfig {
        ring_capacity: 4,
        max_disk_bytes: 200 * 1024,
        soft_quota_ratio_bps: 8_500,
        max_delta_chain_depth: 4,
        max_pinned_slots: 1,
        keyframe_interval_ops: 100,
        require_full_frame_anchor: true,
        protect_latest_verified: true,
        min_free_bytes_reserve: 4 * 1024,
        max_single_delta_bytes: 32 * 1024,
    };
    let Ok(mut ring) = AutosaveDeltaRing::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    assert!(
        ring.record_slot(make_request(
            10,
            1,
            100,
            SnapshotKind::CheckpointFull,
            None,
            8_192,
            2,
            true
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            20,
            2,
            200,
            SnapshotKind::FullKeyFrame,
            None,
            8_192,
            2,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            30,
            3,
            300,
            SnapshotKind::FullKeyFrame,
            None,
            8_192,
            2,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            40,
            4,
            400,
            SnapshotKind::FullKeyFrame,
            None,
            8_192,
            2,
            false
        ))
        .is_ok()
    );

    let Ok(out5) = ring.record_slot(make_request(
        50,
        5,
        500,
        SnapshotKind::FullKeyFrame,
        None,
        8_192,
        2,
        false,
    )) else {
        assert!(false, "第 5 次环形覆盖写入失败");
        return;
    };

    assert!(!out5.evictions.is_empty());
    assert_eq!(
        out5.evictions[0].reason,
        EvictionReason::RingCapacityOverflow
    );
    assert!(ring.slot(10).is_some());
    assert!(ring.slot(50).is_some());
    assert_eq!(ring.slots().len(), 4);
}

#[test]
fn quota_pressure_evicts_corrupted_first_then_oldest() {
    let cfg = AutosaveRingConfig {
        ring_capacity: 8,
        max_disk_bytes: 40_000,
        soft_quota_ratio_bps: 7_500,
        max_delta_chain_depth: 4,
        max_pinned_slots: 2,
        keyframe_interval_ops: 100,
        require_full_frame_anchor: true,
        protect_latest_verified: true,
        min_free_bytes_reserve: 4_000,
        max_single_delta_bytes: 20_000,
    };
    let Ok(mut ring) = AutosaveDeltaRing::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    assert!(
        ring.record_slot(make_request(
            1,
            1,
            100,
            SnapshotKind::FullKeyFrame,
            None,
            10_000,
            1,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            2,
            2,
            200,
            SnapshotKind::FullKeyFrame,
            None,
            10_000,
            1,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            3,
            3,
            300,
            SnapshotKind::FullKeyFrame,
            None,
            10_000,
            1,
            false
        ))
        .is_ok()
    );
    assert!(ring.mark_slot_health(2, SlotHealth::Corrupted).is_ok());

    let Ok(out4) = ring.record_slot(make_request(
        4,
        4,
        400,
        SnapshotKind::FullKeyFrame,
        None,
        12_000,
        1,
        false,
    )) else {
        assert!(false, "配额压力写入失败");
        return;
    };

    assert!(ring.slot(2).is_none());
    assert!(
        out4.evictions
            .iter()
            .any(|e| e.slot_id == 2 && e.reason == EvictionReason::CorruptedPurge)
    );
    assert!(ring.used_bytes() <= 36_000);
}

#[test]
fn rollback_selection_supports_all_strategies() {
    let cfg = AutosaveRingConfig::standard();
    let Ok(mut ring) = AutosaveDeltaRing::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    assert!(
        ring.record_slot(make_request(
            1,
            1,
            1_000,
            SnapshotKind::CheckpointFull,
            None,
            16_384,
            5,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            2,
            2,
            2_000,
            SnapshotKind::DeltaFrame,
            Some(1),
            4_096,
            5,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            3,
            3,
            3_000,
            SnapshotKind::DeltaFrame,
            Some(2),
            4_096,
            5,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            4,
            4,
            4_000,
            SnapshotKind::FullKeyFrame,
            None,
            8_192,
            3,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            5,
            5,
            5_000,
            SnapshotKind::DeltaFrame,
            Some(4),
            1_024,
            2,
            false
        ))
        .is_ok()
    );

    let Ok(latest) = ring.select_rollback_point(RollbackStrategy::LatestVerified) else {
        assert!(false, "选择最新回滚点失败");
        return;
    };
    assert_eq!(latest.target_slot_id, 5);

    let Ok(lowest_cost) = ring.select_rollback_point(RollbackStrategy::LowestRecoveryCost) else {
        assert!(false, "选择最低恢复成本回滚点失败");
        return;
    };
    assert_eq!(lowest_cost.target_slot_id, 4);
    assert_eq!(lowest_cost.delta_steps, 0);

    let Ok(checkpoint) = ring.select_rollback_point(RollbackStrategy::PreferredCheckpoint) else {
        assert!(false, "选择里程碑检查点回滚失败");
        return;
    };
    assert_eq!(checkpoint.target_slot_id, 1);

    let Ok(before_ts) = ring.select_rollback_point(RollbackStrategy::BeforeTimestamp(2_500)) else {
        assert!(false, "选择指定时间戳前回滚点失败");
        return;
    };
    assert_eq!(before_ts.target_slot_id, 2);
}

#[test]
fn payload_verification_and_orphan_propagation() {
    let cfg = AutosaveRingConfig::standard();
    let Ok(mut ring) = AutosaveDeltaRing::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let data_1 = b"project-keyframe-payload-1";
    let mut req1 = make_request(
        1,
        1,
        1_000,
        SnapshotKind::FullKeyFrame,
        None,
        4_096,
        1,
        false,
    );
    req1.checksum_fnv64 = compute_fnv1a64(data_1);
    assert!(ring.record_slot(req1).is_ok());

    let req2 = make_request(
        2,
        2,
        2_000,
        SnapshotKind::DeltaFrame,
        Some(1),
        1_024,
        2,
        false,
    );
    assert!(ring.record_slot(req2).is_ok());

    assert_eq!(ring.verify_slot_payload(1, data_1), Ok(true));

    let bad_verify = ring.verify_slot_payload(1, b"corrupted-bytes");
    assert!(matches!(
        bad_verify,
        Err(AutosaveRetentionError::ChecksumMismatch { slot_id: 1, .. })
    ));
    assert_eq!(ring.slot(1).map(|s| s.health), Some(SlotHealth::Corrupted));
    assert_eq!(
        ring.slot(2).map(|s| s.health),
        Some(SlotHealth::OrphanedBase)
    );
    assert!(matches!(
        ring.select_rollback_point(RollbackStrategy::LatestVerified),
        Err(AutosaveRetentionError::NoRecoverableRollbackPoint)
    ));
}

#[test]
fn manifest_export_verify_and_soft_quota_prune() {
    let cfg = AutosaveRingConfig {
        ring_capacity: 8,
        max_disk_bytes: 50_000,
        soft_quota_ratio_bps: 6_000,
        max_delta_chain_depth: 4,
        max_pinned_slots: 2,
        keyframe_interval_ops: 100,
        require_full_frame_anchor: true,
        protect_latest_verified: true,
        min_free_bytes_reserve: 5_000,
        max_single_delta_bytes: 20_000,
    };
    let Ok(mut ring) = AutosaveDeltaRing::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    assert!(
        ring.record_slot(make_request(
            1,
            1,
            100,
            SnapshotKind::FullKeyFrame,
            None,
            12_000,
            1,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            2,
            2,
            200,
            SnapshotKind::FullKeyFrame,
            None,
            12_000,
            1,
            false
        ))
        .is_ok()
    );
    assert!(
        ring.record_slot(make_request(
            3,
            3,
            300,
            SnapshotKind::FullKeyFrame,
            None,
            12_000,
            1,
            false
        ))
        .is_ok()
    );

    let quota_before = ring.quota_snapshot();
    assert!(quota_before.under_soft_pressure);
    assert!(!quota_before.over_hard_quota);

    let pruned = ring.prune_to_soft_quota(350);
    assert!(!pruned.is_empty());
    assert!(ring.used_bytes() <= ring.config().effective_soft_limit());

    let manifest = ring.export_manifest();
    assert_eq!(manifest.recommended_rollback_slot, Some(3));
    assert!(manifest.summary_zh.contains("推荐崩溃回滚槽位 3"));
    assert!(ring.verify_manifest(&manifest).is_ok());

    let mut tampered = manifest.clone();
    tampered.used_bytes = tampered.used_bytes.saturating_add(1);
    assert!(matches!(
        ring.verify_manifest(&tampered),
        Err(AutosaveRetentionError::ManifestVerificationFailed(_))
    ));
}

#[test]
fn rejects_non_monotonic_and_invalid_base_requests() {
    let cfg = AutosaveRingConfig::standard();
    let Ok(mut ring) = AutosaveDeltaRing::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    assert!(
        ring.record_slot(make_request(
            1,
            10,
            1_000,
            SnapshotKind::FullKeyFrame,
            None,
            4_096,
            1,
            false
        ))
        .is_ok()
    );

    assert!(matches!(
        ring.record_slot(make_request(
            1,
            11,
            1_100,
            SnapshotKind::FullKeyFrame,
            None,
            4_096,
            1,
            false
        )),
        Err(AutosaveRetentionError::DuplicateSlotId(1))
    ));
    assert!(matches!(
        ring.record_slot(make_request(
            2,
            10,
            1_100,
            SnapshotKind::FullKeyFrame,
            None,
            4_096,
            1,
            false
        )),
        Err(AutosaveRetentionError::NonMonotonicSequence { .. })
    ));
    assert!(matches!(
        ring.record_slot(make_request(
            2,
            11,
            900,
            SnapshotKind::FullKeyFrame,
            None,
            4_096,
            1,
            false
        )),
        Err(AutosaveRetentionError::NonMonotonicTimestamp { .. })
    ));
    assert!(matches!(
        ring.record_slot(make_request(
            2,
            11,
            1_200,
            SnapshotKind::DeltaFrame,
            Some(99),
            1_024,
            1,
            false
        )),
        Err(AutosaveRetentionError::BaseSlotMissing {
            slot_id: 2,
            base_slot_id: 99
        })
    ));
    assert!(matches!(
        ring.record_slot(make_request(
            2,
            11,
            1_200,
            SnapshotKind::FullKeyFrame,
            Some(1),
            4_096,
            1,
            false
        )),
        Err(AutosaveRetentionError::InvalidBaseSlot {
            slot_id: 2,
            base_slot_id: 1
        })
    ));
    assert!(ring.set_slot_pinned(1, true).is_ok());
    assert!(ring.set_slot_pinned(1, false).is_ok());
}
