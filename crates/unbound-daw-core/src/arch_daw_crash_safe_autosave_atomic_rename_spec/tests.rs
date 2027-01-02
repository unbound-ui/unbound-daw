use super::*;

fn make_coordinator(free_bytes: u64) -> AutosaveCoordinator {
    let policy = AutosavePolicy::studio_strict();
    let mut storage = StorageSnapshot::new(free_bytes);
    storage
        .seed_target(
            "projects/song_a/session.udaw",
            b"v1-original-project".to_vec(),
            100,
        )
        .expect("初始化工程失败");
    AutosaveCoordinator::new(policy, storage).expect("创建协调器失败")
}

#[test]
fn full_atomic_save_lifecycle_and_journal_chain() {
    let mut coord = make_coordinator(256 * 1024 * 1024);
    let payload = b"v2-updated-project-data".to_vec();
    let txn_id = coord
        .execute_full_save(
            "projects/song_a/session.udaw",
            AutosaveTrigger::PeriodicTimer,
            &payload,
            200,
        )
        .expect("完整自动保存应成功");
    let txn = coord.txn(txn_id).expect("应能读取已提交事务");
    assert_eq!(txn.state, TxnState::Committed);
    assert_eq!(txn.fsync_calls, 1);
    assert_eq!(txn.dir_sync_calls, 1);
    assert!(txn.backup_created.is_some());
    assert!(coord.active_txn_id().is_none());
    let target = coord
        .storage()
        .targets
        .get("projects/song_a/session.udaw")
        .expect("目标文件应存在");
    assert_eq!(target.bytes, payload);
    assert!(coord.storage().temps.is_empty());
    assert_eq!(coord.storage().backups.len(), 1);
    let tip = coord.verify_journal_chain().expect("日志哈希链应完整");
    assert_ne!(tip, 0);
    let report = coord.audit(210);
    assert!(report.journal_valid);
    assert_eq!(report.committed_count, 1);
    assert_eq!(report.failed_count, 0);
    assert_eq!(report.orphaned_temps, 0);
}

#[test]
fn path_validation_rejects_unsafe_paths_with_zh_errors() {
    let empty_err = normalize_and_validate_path("   ").expect_err("空路径应被拒绝");
    assert!(empty_err.message_zh().contains("不能为空"));

    let trav_err =
        normalize_and_validate_path("projects/../secret.udaw").expect_err("路径穿越应被拒绝");
    assert!(trav_err.message_zh().contains("穿越"));

    let nul_err = normalize_and_validate_path("projects/a\0b.udaw").expect_err("空字节应被拒绝");
    assert!(nul_err.message_zh().contains("控制字符"));

    let dot_err =
        normalize_and_validate_path("projects/song./session.udaw").expect_err("尾随点号应被拒绝");
    assert!(dot_err.message_zh().contains("点号或空格"));

    let double_sep = format!("projects\\./song_a{}{}session.udaw", '/', '/');
    let norm = normalize_and_validate_path(&double_sep).expect("合法路径应归一化");
    assert_eq!(norm, "projects/song_a/session.udaw");
}

#[test]
fn disk_space_and_payload_limits_are_enforced() {
    let mut low_disk = make_coordinator(1024);
    let err = low_disk
        .begin_txn(
            "projects/song_a/session.udaw",
            AutosaveTrigger::DirtyThreshold,
            b"payload",
            110,
        )
        .expect_err("磁盘不足应被拦截");
    assert_eq!(err.code(), "E_AUTOSAVE_DISK_SPACE");
    assert!(err.message_zh().contains("空间不足"));

    let mut policy = AutosavePolicy::balanced_default();
    policy.max_payload_bytes = 8;
    policy.min_free_bytes_reserve = 0;
    let storage = StorageSnapshot::new(1024 * 1024);
    let mut small_limit = AutosaveCoordinator::new(policy, storage).expect("策略有效");
    let size_err = small_limit
        .begin_txn(
            "projects/song_a/session.udaw",
            AutosaveTrigger::ManualSnapshot,
            b"0123456789",
            120,
        )
        .expect_err("超过载荷上限应被拦截");
    assert_eq!(size_err.code(), "E_AUTOSAVE_PAYLOAD_TOO_LARGE");
    assert!(size_err.message_zh().contains("超过上限"));
}

#[test]
fn single_active_txn_guard_and_rollback() {
    let mut coord = make_coordinator(256 * 1024 * 1024);
    let txn1 = coord
        .begin_txn(
            "projects/song_a/session.udaw",
            AutosaveTrigger::BeforeRender,
            b"v2",
            150,
        )
        .expect("首笔事务应成功");
    let err = coord
        .begin_txn(
            "projects/song_a/session.udaw",
            AutosaveTrigger::BeforeRender,
            b"v3",
            151,
        )
        .expect_err("并发第二笔事务应被拒绝");
    assert_eq!(err.code(), "E_AUTOSAVE_ACTIVE_TXN");
    coord
        .write_temp_chunk(txn1, b"v2", true, 152)
        .expect("写入临时文件应成功");
    coord
        .rollback_txn(txn1, "用户取消导出", 153)
        .expect("回滚应成功");
    assert!(coord.active_txn_id().is_none());
    assert!(coord.storage().temps.is_empty());
    let txn = coord.txn(txn1).expect("应保留回滚事务记录");
    assert_eq!(txn.state, TxnState::RolledBack);
}

#[test]
fn crash_during_write_preserves_original_and_recovers() {
    let mut coord = make_coordinator(256 * 1024 * 1024);
    let txn_id = coord
        .simulate_crash_at(
            "projects/song_a/session.udaw",
            AutosaveTrigger::PeriodicTimer,
            b"new-unsaved-project-state-123456",
            CrashPoint::DuringTempWrite,
            300,
        )
        .expect("应成功注入写入中途崩溃");
    assert_eq!(
        coord.txn(txn_id).expect("事务应存在").state,
        TxnState::Failed
    );
    let plan = coord
        .plan_recovery("projects/song_a/session.udaw")
        .expect("应生成恢复计划");
    assert_eq!(plan.action, RecoveryAction::KeepOriginalDiscardTemp);
    assert!(plan.target_preserved);
    let recovered = coord.apply_recovery(&plan, 305).expect("恢复执行应成功");
    assert!(recovered);
    assert!(coord.storage().temps.is_empty());
    assert_eq!(
        coord
            .storage()
            .targets
            .get("projects/song_a/session.udaw")
            .expect("原目标应保持完好")
            .bytes,
        b"v1-original-project"
    );
}

#[test]
fn crash_after_temp_sync_promotes_verified_temp() {
    let mut coord = make_coordinator(256 * 1024 * 1024);
    let payload = b"synced-complete-v2-payload".to_vec();
    let _txn_id = coord
        .simulate_crash_at(
            "projects/song_a/session.udaw",
            AutosaveTrigger::EmergencyShutdown,
            &payload,
            CrashPoint::AfterTempSync,
            400,
        )
        .expect("应成功注入刷盘后崩溃");
    let plan = coord
        .plan_recovery("projects/song_a/session.udaw")
        .expect("应生成恢复计划");
    assert_eq!(plan.action, RecoveryAction::PromoteVerifiedTemp);
    assert!(plan.verified_digest_match);
    let applied = coord.apply_recovery(&plan, 405).expect("提升恢复应成功");
    assert!(applied);
    assert_eq!(
        coord
            .storage()
            .targets
            .get("projects/song_a/session.udaw")
            .expect("新目标应已就位")
            .bytes,
        payload
    );
}

#[test]
fn backup_rotation_and_stale_temp_cleanup() {
    let mut policy = AutosavePolicy::balanced_default();
    policy.max_backups = 2;
    policy.stale_temp_ttl_secs = 60;
    let mut storage = StorageSnapshot::new(256 * 1024 * 1024);
    storage
        .seed_target("projects/song_a/session.udaw", b"v0".to_vec(), 10)
        .expect("初始化失败");
    storage.temps.insert(
        String::from("session.udaw.tmp.999999"),
        VirtualFile::new(
            String::from("session.udaw.tmp.999999"),
            b"stale".to_vec(),
            1,
            10,
            false,
        ),
    );
    let mut coord = AutosaveCoordinator::new(policy, storage).expect("协调器创建失败");
    for i in 1..=4u64 {
        let data = format!("version-{}", i).into_bytes();
        coord
            .execute_full_save(
                "projects/song_a/session.udaw",
                AutosaveTrigger::PeriodicTimer,
                &data,
                100 + i * 10,
            )
            .expect("保存应成功");
    }
    assert_eq!(coord.storage().backups.len(), 2);
    let cleaned = coord
        .cleanup_stale_temps(200)
        .expect("清理陈旧临时文件应成功");
    assert_eq!(cleaned, 1);
    assert!(coord.storage().temps.is_empty());
}

#[test]
fn manifest_integrity_and_tampered_journal_detection() {
    let mut coord = make_coordinator(256 * 1024 * 1024);
    coord
        .execute_full_save(
            "projects/song_a/session.udaw",
            AutosaveTrigger::ManualSnapshot,
            b"v2-final",
            500,
        )
        .expect("保存应成功");
    let manifest = coord.export_manifest();
    assert!(manifest.starts_with("ARCH_DAW_AUTOSAVE_ATOMIC_RENAME_V1\n"));
    AutosaveCoordinator::verify_manifest_integrity(&manifest).expect("原始清单应通过校验");
    let tampered_manifest = manifest.replace("已提交", "已回滚");
    let m_err = AutosaveCoordinator::verify_manifest_integrity(&tampered_manifest)
        .expect_err("被篡改的清单应被拦截");
    assert_eq!(m_err.code(), "E_AUTOSAVE_MANIFEST_INVALID");

    if let Some(first) = coord.storage_mut().journal.first_mut() {
        first.detail_zh = String::from("被恶意篡改的日志内容");
    }
    let j_err = coord
        .verify_journal_chain()
        .expect_err("被篡改的日志链应被检测");
    assert_eq!(j_err.code(), "E_AUTOSAVE_JOURNAL_TAMPERED");
    let plan = coord
        .plan_recovery("projects/song_a/session.udaw")
        .expect("应输出人工介入计划");
    assert_eq!(plan.action, RecoveryAction::ManualInterventionRequired);
}
