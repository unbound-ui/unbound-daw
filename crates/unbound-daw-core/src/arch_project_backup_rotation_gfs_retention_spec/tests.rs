use super::{
    BackupOrigin, BackupRecord, BackupTier, GfsRetentionError, GfsRetentionPolicy,
    ProjectBackupRegistry, RegistrySnapshot, RetentionDisposition, SelectionRule,
    bucket_key_for_tier, civil_from_unix_secs, compute_content_hash, diff_snapshots,
    evaluate_rotation_plan, iso_week_year_and_number,
};
use std::collections::BTreeSet;

fn make_record(
    id: &str,
    project: &str,
    ts: u64,
    size: u64,
    hash: u64,
    origin: BackupOrigin,
    pinned: bool,
    rev: u64,
) -> BackupRecord {
    BackupRecord {
        backup_id: String::from(id),
        project_id: String::from(project),
        created_at_secs: ts,
        size_bytes: size,
        content_hash_fnv64: hash,
        origin,
        label: format!("备份 {}", id),
        pinned,
        verified: true,
        parent_backup_id: None,
        revision_number: rev,
        tags: BTreeSet::new(),
    }
}

#[test]
fn test_civil_calendar_and_iso_week_buckets() {
    let dt = civil_from_unix_secs(1_767_225_600).ok();
    assert!(dt.is_some());
    if let Some(d) = dt {
        assert_eq!(d.year, 2026);
        assert_eq!(d.month, 1);
        assert_eq!(d.day, 1);
        assert_eq!(d.hour, 0);
        let (wy, wn) = iso_week_year_and_number(d);
        assert_eq!((wy, wn), (2026, 1));
    }

    let h = bucket_key_for_tier(1_767_229_200, BackupTier::Hourly, 1).ok();
    assert_eq!(h.as_deref(), Some("2026-01-01T01"));
    let day = bucket_key_for_tier(1_767_229_200, BackupTier::Daily, 1).ok();
    assert_eq!(day.as_deref(), Some("2026-01-01"));
    let month = bucket_key_for_tier(1_767_229_200, BackupTier::Monthly, 1).ok();
    assert_eq!(month.as_deref(), Some("2026-01"));
    let year = bucket_key_for_tier(1_767_229_200, BackupTier::Yearly, 1).ok();
    assert_eq!(year.as_deref(), Some("2026"));

    let bad_week = bucket_key_for_tier(1_767_229_200, BackupTier::Weekly, 3);
    assert!(matches!(
        bad_week,
        Err(GfsRetentionError::InvalidWeekStartDay(3))
    ));
}

#[test]
fn test_policy_validation_and_error_messages_zh() {
    let mut invalid = GfsRetentionPolicy::studio_default();
    invalid.keep_hourly = 0;
    invalid.keep_daily = 0;
    invalid.keep_weekly = 0;
    invalid.keep_monthly = 0;
    invalid.keep_yearly = 0;
    invalid.min_keep_latest = 0;
    let err = invalid.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.message_zh().contains("不能同时为零"));
    }

    let mut over = GfsRetentionPolicy::compact_laptop();
    over.min_keep_latest = 10;
    over.max_total_count = 5;
    assert!(over.validate().is_err());
    assert!(GfsRetentionPolicy::studio_default().validate().is_ok());
    assert!(GfsRetentionPolicy::compact_laptop().validate().is_ok());
    assert!(GfsRetentionPolicy::archival_mastering().validate().is_ok());
}

#[test]
fn test_gfs_tier_rotation_and_selection_rules() {
    let base = 1_767_225_600_u64;
    let records = vec![
        make_record(
            "b1",
            "proj-a",
            base + 60,
            100,
            11,
            BackupOrigin::AutoSave,
            false,
            1,
        ),
        make_record(
            "b2",
            "proj-a",
            base + 300,
            250,
            12,
            BackupOrigin::ManualSave,
            false,
            2,
        ),
        make_record(
            "b3",
            "proj-a",
            base + 600,
            120,
            13,
            BackupOrigin::AutoSave,
            false,
            3,
        ),
        make_record(
            "b4",
            "proj-a",
            base + 86_400,
            200,
            14,
            BackupOrigin::AutoSave,
            false,
            4,
        ),
        make_record(
            "b5",
            "proj-a",
            base + 2 * 86_400,
            200,
            15,
            BackupOrigin::AutoSave,
            false,
            5,
        ),
        make_record(
            "b6",
            "proj-a",
            base + 3 * 86_400,
            200,
            16,
            BackupOrigin::AutoSave,
            false,
            6,
        ),
    ];

    let policy = GfsRetentionPolicy {
        keep_hourly: 0,
        keep_daily: 2,
        keep_weekly: 0,
        keep_monthly: 0,
        keep_yearly: 0,
        min_keep_latest: 1,
        max_total_bytes: 0,
        max_total_count: 0,
        max_backup_age_secs: 0,
        selection_rule: SelectionRule::KeepLargestInBucket,
        protect_milestones: false,
        protect_pre_migration: false,
        dedup_identical_content: false,
        grace_period_secs: 0,
        week_start_day: 1,
    };

    let plan = evaluate_rotation_plan("proj-a", &records, &policy, base + 4 * 86_400);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.keep_ids, vec!["b6", "b5"]);
        assert_eq!(p.prune_ids.len(), 4);
        assert!(p.storage_budget_satisfied);
        assert!(p.count_budget_satisfied);
        assert!(p.render_summary_zh().contains("工程备份 GFS 轮转计划"));
    }

    let hourly_policy = GfsRetentionPolicy {
        keep_hourly: 1,
        keep_daily: 0,
        keep_weekly: 0,
        keep_monthly: 0,
        keep_yearly: 0,
        min_keep_latest: 0,
        max_total_bytes: 0,
        max_total_count: 0,
        max_backup_age_secs: 0,
        selection_rule: SelectionRule::KeepLargestInBucket,
        protect_milestones: false,
        protect_pre_migration: false,
        dedup_identical_content: false,
        grace_period_secs: 0,
        week_start_day: 1,
    };
    let day0_only = records[..3].to_vec();
    let hourly_plan = evaluate_rotation_plan("proj-a", &day0_only, &hourly_policy, base + 1_200);
    assert!(hourly_plan.is_ok());
    if let Ok(p) = hourly_plan {
        assert_eq!(p.keep_ids, vec!["b2"]);
    }
}

#[test]
fn test_protection_dedup_and_budget_enforcement() {
    let base = 1_767_225_600_u64;
    let same_hash = compute_content_hash(b"identical-project-bytes");
    let records = vec![
        make_record(
            "pin",
            "proj-b",
            base,
            300,
            100,
            BackupOrigin::AutoSave,
            true,
            1,
        ),
        make_record(
            "mile",
            "proj-b",
            base + 86_400,
            300,
            101,
            BackupOrigin::Milestone,
            false,
            2,
        ),
        make_record(
            "dup1",
            "proj-b",
            base + 2 * 86_400,
            200,
            same_hash,
            BackupOrigin::AutoSave,
            false,
            3,
        ),
        make_record(
            "dup2",
            "proj-b",
            base + 3 * 86_400,
            200,
            same_hash,
            BackupOrigin::AutoSave,
            false,
            4,
        ),
        make_record(
            "old_ok",
            "proj-b",
            base + 4 * 86_400,
            200,
            104,
            BackupOrigin::AutoSave,
            false,
            5,
        ),
    ];

    let policy = GfsRetentionPolicy {
        keep_hourly: 0,
        keep_daily: 10,
        keep_weekly: 0,
        keep_monthly: 0,
        keep_yearly: 0,
        min_keep_latest: 1,
        max_total_bytes: 500,
        max_total_count: 0,
        max_backup_age_secs: 0,
        selection_rule: SelectionRule::KeepNewestInBucket,
        protect_milestones: true,
        protect_pre_migration: true,
        dedup_identical_content: true,
        grace_period_secs: 0,
        week_start_day: 1,
    };

    let plan = evaluate_rotation_plan("proj-b", &records, &policy, base + 5 * 86_400);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(
            p.evaluations.get("dup1").map(|e| e.disposition),
            Some(RetentionDisposition::DedupPrune)
        );
        assert_eq!(
            p.evaluations
                .get("dup1")
                .and_then(|e| e.duplicate_of.as_deref()),
            Some("dup2")
        );
        assert_eq!(
            p.evaluations.get("pin").map(|e| e.disposition),
            Some(RetentionDisposition::Keep)
        );
        assert_eq!(
            p.evaluations.get("mile").map(|e| e.disposition),
            Some(RetentionDisposition::Keep)
        );
        assert!(!p.storage_budget_satisfied);
        assert!(!p.warnings.is_empty());
    }
}

#[test]
fn test_registry_apply_snapshot_diff_and_audit() {
    let base = 1_767_225_600_u64;
    let mut reg = ProjectBackupRegistry::new();
    let r1 = make_record(
        "r1",
        "proj-c",
        base,
        1024,
        201,
        BackupOrigin::AutoSave,
        false,
        1,
    );
    let mut r2 = make_record(
        "r2",
        "proj-c",
        base + 86_400,
        0,
        202,
        BackupOrigin::AutoSave,
        false,
        2,
    );
    r2.verified = false;
    r2.parent_backup_id = Some(String::from("missing-parent"));
    let r3 = make_record(
        "r3",
        "proj-c",
        base + 2 * 86_400,
        2048,
        202,
        BackupOrigin::ManualSave,
        true,
        3,
    );

    assert!(reg.register_backup(r1).is_ok());
    assert!(reg.register_backup(r2).is_ok());
    assert!(reg.register_backup(r3).is_ok());
    assert!(reg.add_tag("r3", "最终混音").is_ok());

    let pinned_rm = reg.remove_backup("r3", false);
    assert!(matches!(
        pinned_rm,
        Err(GfsRetentionError::ProtectedBackupRemoval(_))
    ));

    let audit = reg.audit_integrity();
    assert_eq!(audit.total_backups, 3);
    assert_eq!(audit.unverified_count, 1);
    assert_eq!(audit.zero_size_count, 1);
    assert_eq!(audit.dangling_parent_ids.len(), 1);
    assert_eq!(audit.duplicate_hash_groups, 1);
    assert!(audit.health_score_bps < 10_000);

    let snap_before = reg.export_snapshot();
    let restored = ProjectBackupRegistry::import_snapshot(&snap_before);
    assert!(restored.is_ok());

    let tampered = RegistrySnapshot {
        schema_version: snap_before.schema_version,
        records: snap_before.records.clone(),
        checksum: snap_before.checksum ^ 1,
    };
    assert!(matches!(
        ProjectBackupRegistry::import_snapshot(&tampered),
        Err(GfsRetentionError::SnapshotChecksumMismatch { .. })
    ));

    let policy = GfsRetentionPolicy {
        keep_hourly: 0,
        keep_daily: 1,
        keep_weekly: 0,
        keep_monthly: 0,
        keep_yearly: 0,
        min_keep_latest: 1,
        max_total_bytes: 0,
        max_total_count: 0,
        max_backup_age_secs: 0,
        selection_rule: SelectionRule::KeepNewestInBucket,
        protect_milestones: false,
        protect_pre_migration: false,
        dedup_identical_content: false,
        grace_period_secs: 0,
        week_start_day: 1,
    };
    let plan = reg.evaluate_project("proj-c", &policy, base + 3 * 86_400);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        let applied = reg.apply_plan(&p);
        assert!(applied.is_ok());
        if let Ok(res) = applied {
            assert_eq!(res.remaining_count, 1);
            assert_eq!(res.reclaimed_bytes, 1024);
        }
    }

    let snap_after = reg.export_snapshot();
    let diff = diff_snapshots(&snap_before, &snap_after);
    assert!(diff.added_ids.is_empty());
    assert_eq!(diff.removed_ids.len(), 2);
    assert!(diff.modified_ids.is_empty());
}
