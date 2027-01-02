use super::*;

fn make_payload(seed: u8, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        out.push(seed.wrapping_add((i as u8).wrapping_mul(31)));
    }
    out
}

#[test]
fn test_policy_validation_and_presets() -> Result<(), String> {
    let std_policy = AutosaveRingPolicy::standard_for_project("symphony_mix_01")
        .map_err(|e| format!("标准策略构建失败：{}", e))?;
    assert_eq!(std_policy.ring_slot_capacity, 12);

    let live = AutosaveRingPolicy::live_stage_for_project("live-tour-2027")
        .map_err(|e| format!("现场预设构建失败：{}", e))?;
    assert!(!live.allow_playing_flush_after_max_deferral);
    assert_eq!(live.ring_slot_capacity, 8);

    let bad_slug = AutosaveRingPolicy::standard_for_project("bad slug/name");
    assert!(bad_slug.is_err());
    if let Err(err) = bad_slug {
        assert!(err.to_string().contains("工程标识包含非法字符"));
    }

    let mut bad_cap = AutosaveRingPolicy::standard_for_project("valid_proj")
        .map_err(|e| format!("标准策略构建失败：{}", e))?;
    bad_cap.ring_slot_capacity = 2;
    assert!(bad_cap.validate().is_err());

    let mut bad_ratio = AutosaveRingPolicy::standard_for_project("valid_proj")
        .map_err(|e| format!("标准策略构建失败：{}", e))?;
    bad_ratio.delta_to_baseline_ratio_bps = 12_000;
    assert!(bad_ratio.validate().is_err());

    let mut bad_window = AutosaveRingPolicy::standard_for_project("valid_proj")
        .map_err(|e| format!("标准策略构建失败：{}", e))?;
    bad_window.min_write_spacing_ms = 200_000;
    bad_window.max_deferral_ms = 60_000;
    assert!(bad_window.validate().is_err());

    Ok(())
}

#[test]
fn test_deterministic_checksum_and_chain_digest() -> Result<(), String> {
    let p1 = make_payload(7, 4096);
    let p2 = make_payload(7, 4096);
    let mut p3 = p1.clone();
    p3[1024] ^= 0x01;

    let c1 = compute_payload_checksum(&p1);
    let c2 = compute_payload_checksum(&p2);
    let c3 = compute_payload_checksum(&p3);
    assert_eq!(c1, c2);
    assert_ne!(c1, c3);

    let base_digest = compute_chain_digest(None, 1, 10, SnapshotKind::BaselineFull, c1, 4096);
    let delta_a =
        compute_chain_digest(Some(base_digest), 2, 11, SnapshotKind::DeltaPatch, c3, 4096);
    let delta_b = compute_chain_digest(
        Some(base_digest ^ 1),
        2,
        11,
        SnapshotKind::DeltaPatch,
        c3,
        4096,
    );
    assert_ne!(delta_a, delta_b);

    let fname = build_snapshot_file_name("song_a", 3, 12, 45, SnapshotKind::DeltaPatch);
    assert_eq!(fname, "song_a_slot03_id000012_rev000045.udaw.delta");
    assert_eq!(
        build_temp_file_name("song_a", 3, 9),
        ".song_a_slot03_tx000009.tmp"
    );
    Ok(())
}

#[test]
fn test_throttle_blocks_recording_live_and_gesture_windows() -> Result<(), String> {
    let policy = AutosaveRingPolicy::standard_for_project("recording_session")
        .map_err(|e| format!("策略初始化失败：{}", e))?;
    let mut ctrl =
        AutosaveRingController::new(policy, 1, 1_000).map_err(|e| format!("控制器失败：{}", e))?;

    for i in 0..30 {
        ctrl.tracker
            .record_edit(DirtyEditKind::MidiEdit, Some(2048), 2_000 + i * 100)
            .map_err(|e| format!("记录编辑失败：{}", e))?;
    }

    ctrl.update_transport_state(TransportActivityState::Recording, 65_000);
    assert!(ctrl.transport_state.is_realtime_critical());
    assert!(ctrl.transport_state.blocks_immediate_write());
    match ctrl.poll_autosave_decision(70_000, false) {
        ThrottleDecision::DeferUntil {
            urgency, reason, ..
        } => {
            assert_eq!(urgency, DeferralUrgency::High);
            assert!(reason.contains("录音"));
        }
        other => return Err(format!("录音期应当延迟写盘，实际返回：{:?}", other)),
    }

    match ctrl.poll_autosave_decision(250_000, false) {
        ThrottleDecision::DeferUntil { urgency, .. } => {
            assert_eq!(urgency, DeferralUrgency::CriticalAudioProtected);
        }
        other => return Err(format!("长录音期应升级为音频保护告警，实际：{:?}", other)),
    }

    ctrl.update_transport_state(TransportActivityState::LivePerformance, 255_000);
    assert!(matches!(
        ctrl.poll_autosave_decision(260_000, true),
        ThrottleDecision::DeferUntil { .. }
    ));

    ctrl.update_transport_state(TransportActivityState::Stopped, 261_000);
    match ctrl.poll_autosave_decision(263_000, false) {
        ThrottleDecision::DeferUntil { reason, .. } => assert!(reason.contains("冷却保护窗口")),
        other => return Err(format!("冷却期内应延迟写盘，实际：{:?}", other)),
    }

    match ctrl.poll_autosave_decision(266_000, false) {
        ThrottleDecision::AllowImmediate {
            snapshot_kind,
            baseline_promotion,
            ..
        } => {
            assert_eq!(snapshot_kind, SnapshotKind::BaselineFull);
            assert_eq!(baseline_promotion, Some(BaselinePromotionReason::RingEmpty));
        }
        other => return Err(format!("冷却结束后应允许立即写盘，实际：{:?}", other)),
    }

    ctrl.update_transport_state(TransportActivityState::ActiveGestureDrag, 267_000);
    assert!(matches!(
        ctrl.poll_autosave_decision(267_500, false),
        ThrottleDecision::DeferUntil { .. }
    ));

    ctrl.update_transport_state(TransportActivityState::BouncingExport, 268_000);
    assert!(matches!(
        ctrl.poll_autosave_decision(269_000, false),
        ThrottleDecision::DeferUntil { .. }
    ));

    let tele = ctrl.build_telemetry_snapshot();
    assert!(tele.deferred_polls >= 5);
    assert!(tele.realtime_protected_deferrals >= 3);
    Ok(())
}

#[test]
fn test_playing_flush_and_disk_pressure_backoff() -> Result<(), String> {
    let policy = AutosaveRingPolicy::standard_for_project("mix_playback")
        .map_err(|e| format!("策略初始化失败：{}", e))?;
    let mut ctrl =
        AutosaveRingController::new(policy, 1, 10_000).map_err(|e| format!("控制器失败：{}", e))?;

    ctrl.tracker
        .record_edit(DirtyEditKind::TrackStructure, Some(64 * 1024), 12_000)
        .map_err(|e| format!("记录编辑失败：{}", e))?;

    ctrl.update_transport_state(TransportActivityState::Playing, 80_000);
    assert!(matches!(
        ctrl.poll_autosave_decision(80_000, false),
        ThrottleDecision::DeferUntil { .. }
    ));
    assert!(matches!(
        ctrl.poll_autosave_decision(200_000, false),
        ThrottleDecision::AllowImmediate { .. }
    ));

    ctrl.update_transport_state(TransportActivityState::Stopped, 201_000);
    let payload = make_payload(1, 64 * 1024);
    ctrl.execute_atomic_autosave(&payload, &payload, 201_000, false)
        .map_err(|e| format!("首次基线落盘失败：{}", e))?;

    for i in 0..26 {
        ctrl.tracker
            .record_edit(DirtyEditKind::AutomationPoint, Some(512), 202_000 + i * 50)
            .map_err(|e| format!("记录编辑失败：{}", e))?;
    }
    ctrl.disk_pressure = DiskPressureLevel::Elevated;
    match ctrl.poll_autosave_decision(215_000, false) {
        ThrottleDecision::DeferUntil { reason, .. } => assert!(reason.contains("磁盘压力升高")),
        other => return Err(format!("磁盘压力升高应退避，实际：{:?}", other)),
    }

    ctrl.disk_pressure = DiskPressureLevel::Critical;
    match ctrl.poll_autosave_decision(240_000, false) {
        ThrottleDecision::DeferUntil {
            reason, urgency, ..
        } => {
            assert_eq!(urgency, DeferralUrgency::High);
            assert!(reason.contains("高危压力"));
        }
        other => return Err(format!("临界压力应触发高优先级退避，实际：{:?}", other)),
    }

    assert!(matches!(
        ctrl.poll_autosave_decision(265_000, false),
        ThrottleDecision::AllowImmediate {
            snapshot_kind: SnapshotKind::DeltaPatch,
            ..
        }
    ));
    Ok(())
}

#[test]
fn test_atomic_commit_journal_state_machine_and_checksum_failure() -> Result<(), String> {
    let mut journal = AtomicCommitJournal::new();
    let payload = make_payload(42, 2048);
    let mut bad_readback = payload.clone();
    bad_readback[100] ^= 0xff;

    let base_meta = SnapshotMeta {
        slot_index: 0,
        snapshot_id: 1,
        project_revision: 10,
        kind: SnapshotKind::BaselineFull,
        baseline_snapshot_id: 1,
        parent_snapshot_id: None,
        chain_depth: 0,
        payload_bytes: 2048,
        edit_count_covered: 5,
    };
    let tx = journal
        .begin_transaction("atomic_test", base_meta.clone())
        .map_err(|e| format!("开启事务失败：{}", e))?;

    let conflict = journal.begin_transaction("atomic_test", base_meta);
    assert!(matches!(
        conflict,
        Err(AutosaveRingError::TransactionStateError(..))
    ));

    assert!(matches!(
        journal.mark_fsynced(tx.transaction_id),
        Err(AutosaveRingError::TransactionStateError(..))
    ));

    assert!(matches!(
        journal.write_and_verify_staged(tx.transaction_id, &payload, &bad_readback, None),
        Err(AutosaveRingError::ChecksumMismatch(..))
    ));

    let aborted_temp = journal
        .abort_transaction(tx.transaction_id)
        .map_err(|e| format!("中止事务失败：{}", e))?;
    assert!(aborted_temp.ends_with(".tmp"));
    assert_eq!(journal.aborted_count, 1);

    let mut discovered_temps = BTreeMap::new();
    discovered_temps.insert(aborted_temp, 2048);
    discovered_temps.insert(".atomic_test_slot02_tx000099.tmp".to_string(), 4096);
    let plan = journal.plan_orphan_cleanup(&discovered_temps);
    assert_eq!(plan.orphan_temp_files.len(), 2);
    assert_eq!(plan.reclaimed_estimated_bytes, 6144);

    let meta2 = SnapshotMeta {
        slot_index: 0,
        snapshot_id: 2,
        project_revision: 10,
        kind: SnapshotKind::BaselineFull,
        baseline_snapshot_id: 2,
        parent_snapshot_id: None,
        chain_depth: 0,
        payload_bytes: 2048,
        edit_count_covered: 5,
    };
    let tx2 = journal
        .begin_transaction("atomic_test", meta2)
        .map_err(|e| format!("第二次开启事务失败：{}", e))?;
    journal
        .write_and_verify_staged(tx2.transaction_id, &payload, &payload, None)
        .map_err(|e| format!("写入校验失败：{}", e))?;
    journal
        .mark_fsynced(tx2.transaction_id)
        .map_err(|e| format!("fsync 标记失败：{}", e))?;
    let committed = journal
        .complete_atomic_rename(tx2.transaction_id, 11_050)
        .map_err(|e| format!("原子重命名失败：{}", e))?;
    assert_eq!(committed.meta.snapshot_id, 2);
    assert_eq!(journal.committed_count, 1);
    Ok(())
}

#[test]
fn test_ring_rolling_eviction_baseline_promotion_and_quota() -> Result<(), String> {
    let mut policy = AutosaveRingPolicy::standard_for_project("rolling_ring")
        .map_err(|e| format!("策略初始化失败：{}", e))?;
    policy.ring_slot_capacity = 6;
    policy.min_retained_baselines = 1;
    policy.max_ring_disk_bytes = 72 * 1024;
    policy.max_single_write_bytes = 40 * 1024;
    policy.max_delta_chain_len = 2;
    policy.delta_to_baseline_ratio_bps = 8_000;
    policy.min_write_spacing_ms = 5_000;
    policy.validate().map_err(|e| format!("校验失败：{}", e))?;

    let mut ctrl =
        AutosaveRingController::new(policy, 1, 10_000).map_err(|e| format!("控制器失败：{}", e))?;

    let mut now = 20_000u64;
    let mut seen_kinds = Vec::new();
    for step in 0..8u8 {
        for _ in 0..3 {
            ctrl.tracker
                .record_edit(DirtyEditKind::MidiEdit, Some(2048), now)
                .map_err(|e| format!("编辑失败：{}", e))?;
            now += 200;
        }
        now += 65_000;
        let bytes_len = if step % 3 == 0 { 24 * 1024 } else { 6 * 1024 };
        let payload = make_payload(step.wrapping_add(10), bytes_len);
        let entry = ctrl
            .execute_atomic_autosave(&payload, &payload, now, false)
            .map_err(|e| format!("第 {} 轮自动保存失败：{}", step, e))?;
        seen_kinds.push(entry.meta.kind);
    }

    assert_eq!(seen_kinds[0], SnapshotKind::BaselineFull);
    assert_eq!(seen_kinds[1], SnapshotKind::DeltaPatch);
    assert_eq!(seen_kinds[2], SnapshotKind::DeltaPatch);
    assert_eq!(seen_kinds[3], SnapshotKind::BaselineFull);
    assert!(ctrl.ring.total_disk_bytes() <= ctrl.policy.max_ring_disk_bytes);

    let latest = match ctrl.ring.latest_active_entry() {
        Some(e) => e.meta.snapshot_id,
        None => return Err("缺少最新活跃快照".to_string()),
    };
    let chain = ctrl
        .ring
        .resolve_snapshot_chain(latest)
        .map_err(|e| format!("最新链路追溯失败：{}", e))?;
    assert_eq!(chain[0].meta.kind, SnapshotKind::BaselineFull);

    let tele = ctrl.build_telemetry_snapshot();
    assert_eq!(tele.committed_transactions, 8);
    assert!(tele.quota_eviction_events >= 1);
    Ok(())
}

#[test]
fn test_crash_recovery_complete_and_corrupted_chain_fallback() -> Result<(), String> {
    let mut policy = AutosaveRingPolicy::standard_for_project("crash_recover")
        .map_err(|e| format!("策略初始化失败：{}", e))?;
    policy.max_delta_chain_len = 4;
    policy.ring_slot_capacity = 8;
    policy.validate().map_err(|e| format!("校验失败：{}", e))?;

    let mut ctrl =
        AutosaveRingController::new(policy, 10, 1_000).map_err(|e| format!("控制器失败：{}", e))?;

    let mut now = 70_000u64;
    let mut entries = Vec::new();
    for step in 0..4u8 {
        for _ in 0..5 {
            ctrl.tracker
                .record_edit(DirtyEditKind::ClipMove, Some(512), now)
                .map_err(|e| format!("编辑失败：{}", e))?;
            now += 100;
        }
        now += 65_000;
        let len = if step == 0 { 64 * 1024 } else { 2048 };
        let payload = make_payload(step + 1, len);
        let entry = ctrl
            .execute_atomic_autosave(&payload, &payload, now, false)
            .map_err(|e| format!("落盘失败：{}", e))?;
        entries.push(entry);
    }

    let main_old = MainProjectState {
        project_revision: 10,
        last_saved_at_ms: 1_000,
        is_readable_and_valid: true,
    };
    let mut temps = BTreeMap::new();
    temps.insert(".crash_recover_slot04_tx000005.tmp".to_string(), 1024);

    let clean_report = ctrl
        .simulate_crash_recovery(
            &main_old,
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &temps,
            now + 5_000,
        )
        .map_err(|e| format!("健康恢复仲裁失败：{}", e))?;
    assert_eq!(
        clean_report.decision,
        RecoveryDecisionKind::RestoreLatestComplete
    );
    assert_eq!(
        clean_report.selected_snapshot_id,
        Some(entries[3].meta.snapshot_id)
    );
    assert_eq!(clean_report.replay_steps.len(), 4);
    assert_eq!(clean_report.orphan_cleanup.orphan_temp_files.len(), 1);

    let mut corrupt_mid = BTreeSet::new();
    corrupt_mid.insert(entries[2].meta.slot_index);
    let fallback_ancestor = ctrl
        .simulate_crash_recovery(
            &main_old,
            &corrupt_mid,
            &BTreeSet::new(),
            &BTreeSet::new(),
            &temps,
            now + 5_000,
        )
        .map_err(|e| format!("中间节点损坏降级失败：{}", e))?;
    assert_eq!(
        fallback_ancestor.decision,
        RecoveryDecisionKind::FallbackToHealthyAncestor
    );
    assert_eq!(
        fallback_ancestor.selected_snapshot_id,
        Some(entries[1].meta.snapshot_id)
    );
    assert_eq!(fallback_ancestor.replay_steps.len(), 2);
    assert!(fallback_ancestor.estimated_lost_edits >= 10);

    let mut trunc_first_delta = BTreeSet::new();
    trunc_first_delta.insert(entries[1].meta.slot_index);
    let fallback_base = ctrl
        .simulate_crash_recovery(
            &main_old,
            &BTreeSet::new(),
            &trunc_first_delta,
            &BTreeSet::new(),
            &BTreeMap::new(),
            now + 5_000,
        )
        .map_err(|e| format!("首份增量截断降级失败：{}", e))?;
    assert_eq!(
        fallback_base.decision,
        RecoveryDecisionKind::FallbackToBaselineOnly
    );
    assert_eq!(
        fallback_base.selected_snapshot_id,
        Some(entries[0].meta.snapshot_id)
    );
    assert_eq!(fallback_base.replay_steps.len(), 1);

    let main_newer = MainProjectState {
        project_revision: entries[3].meta.project_revision + 5,
        last_saved_at_ms: now + 2_000,
        is_readable_and_valid: true,
    };
    let prefer_main = ctrl
        .simulate_crash_recovery(
            &main_newer,
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
            now + 5_000,
        )
        .map_err(|e| format!("主工程更新仲裁失败：{}", e))?;
    assert_eq!(
        prefer_main.decision,
        RecoveryDecisionKind::PreferMainProjectNewer
    );

    let main_broken = MainProjectState {
        project_revision: 10,
        last_saved_at_ms: 1_000,
        is_readable_and_valid: false,
    };
    let mut corrupt_base = BTreeSet::new();
    corrupt_base.insert(entries[0].meta.slot_index);
    let manual_needed = ctrl
        .simulate_crash_recovery(
            &main_broken,
            &corrupt_base,
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
            now + 5_000,
        )
        .map_err(|e| format!("全损仲裁失败：{}", e))?;
    assert_eq!(
        manual_needed.decision,
        RecoveryDecisionKind::ManualInterventionRequired
    );
    Ok(())
}

#[test]
fn test_manual_save_resets_dirty_and_structural_baseline_promotion() -> Result<(), String> {
    let policy = AutosaveRingPolicy::standard_for_project("manual_save_flow")
        .map_err(|e| format!("策略初始化失败：{}", e))?;
    let mut ctrl =
        AutosaveRingController::new(policy, 1, 5_000).map_err(|e| format!("控制器失败：{}", e))?;

    ctrl.tracker
        .record_edit(DirtyEditKind::MixerRouting, Some(4096), 6_000)
        .map_err(|e| format!("记录编辑失败：{}", e))?;
    assert!(ctrl.tracker.is_dirty());

    assert!(matches!(
        ctrl.tracker
            .record_edit(DirtyEditKind::MarkerEdit, None, 5_500),
        Err(AutosaveRingError::TimestampRegression(..))
    ));

    ctrl.tracker.mark_manual_save(7_000);
    assert!(!ctrl.tracker.is_dirty());
    assert_eq!(
        ctrl.poll_autosave_decision(80_000, false),
        ThrottleDecision::SkipClean
    );

    ctrl.tracker
        .record_edit(DirtyEditKind::TempoMapChange, Some(4096), 81_000)
        .map_err(|e| format!("编辑失败：{}", e))?;
    let p1 = make_payload(3, 8192);
    let e1 = ctrl
        .execute_atomic_autosave(&p1, &p1, 150_000, false)
        .map_err(|e| format!("首次基线失败：{}", e))?;
    assert_eq!(e1.meta.kind, SnapshotKind::BaselineFull);

    ctrl.tracker
        .record_edit(DirtyEditKind::PluginParameter, Some(2048), 160_000)
        .map_err(|e| format!("编辑失败：{}", e))?;
    ctrl.tracker.force_baseline_next = true;
    match ctrl.poll_autosave_decision(220_000, false) {
        ThrottleDecision::AllowImmediate {
            snapshot_kind,
            baseline_promotion,
            ..
        } => {
            assert_eq!(snapshot_kind, SnapshotKind::BaselineFull);
            assert_eq!(
                baseline_promotion,
                Some(BaselinePromotionReason::StructuralRebuildRequested)
            );
        }
        other => return Err(format!("结构重建应强制提升基线，实际：{:?}", other)),
    }

    ctrl.ring
        .mark_slot_corrupted(e1.meta.slot_index)
        .map_err(|e| format!("标记槽位损坏失败：{}", e))?;
    assert_eq!(ctrl.ring.active_slot_count(), 0);
    Ok(())
}
