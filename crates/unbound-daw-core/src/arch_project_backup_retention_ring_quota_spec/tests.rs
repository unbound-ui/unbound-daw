use super::*;

fn make_entry(
    id: &str,
    seq: u64,
    ts: u64,
    size_bytes: u64,
    kind: BackupKind,
    tier: RetentionTier,
) -> BackupEntry {
    BackupEntry {
        id: id.to_string(),
        project_id: "proj-alpha".to_string(),
        sequence: seq,
        created_at_epoch_secs: ts,
        size_bytes,
        kind,
        tier,
        health: BackupHealthStatus::Healthy,
        content_hash: Some(format!("hash-{id}")),
        pinned: false,
        locked: false,
        is_active_recovery_source: false,
        tags: BTreeSet::new(),
    }
}

fn normal_disk() -> DiskSpaceSnapshot {
    DiskSpaceSnapshot {
        total_bytes: 100 * 1024 * 1024 * 1024,
        available_bytes: 60 * 1024 * 1024 * 1024,
        backup_dir_bytes: 1024 * 1024 * 1024,
    }
}

#[test]
fn presets_validate_and_default_tiers_resolve() {
    let presets = [
        studio_default_config(),
        compact_laptop_config(),
        archival_production_config(),
        strict_low_disk_config(),
    ];
    for cfg in presets {
        assert!(cfg.validate().is_ok());
        assert_eq!(
            cfg.default_tier_for_kind(BackupKind::MilestonePinned),
            RetentionTier::Pinned
        );
        assert_eq!(
            cfg.default_tier_for_kind(BackupKind::AutoInterval),
            RetentionTier::Cold
        );
    }

    let mut bad = studio_default_config();
    bad.watermarks.high_ppm = 600_000;
    bad.watermarks.elevated_ppm = 700_000;
    assert!(bad.validate().is_err());

    let mut bad_cap = studio_default_config();
    bad_cap.ring_capacity = 0;
    assert!(bad_cap.validate().is_err());
}

#[test]
fn register_rejects_duplicate_and_project_mismatch() {
    let ring = BackupRetentionRing::new("proj-alpha".to_string(), studio_default_config())
        .err()
        .is_none();
    assert!(ring);

    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), studio_default_config())
    {
        Ok(r) => r,
        Err(err) => {
            assert!(!err.message_zh().is_empty());
            return;
        }
    };
    let e1 = make_entry(
        "b1",
        1,
        1000,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    assert!(ring.register(e1.clone()).is_ok());
    assert!(matches!(
        ring.register(e1),
        Err(BackupQuotaError::DuplicateEntryId(_))
    ));

    let mut wrong_proj = make_entry(
        "b2",
        2,
        2000,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    wrong_proj.project_id = "proj-beta".to_string();
    assert!(matches!(
        ring.register(wrong_proj),
        Err(BackupQuotaError::ProjectMismatch { .. })
    ));

    assert!(ring.set_pinned("b1", true).is_ok());
    assert!(ring.set_locked("b1", true).is_ok());
    assert!(ring.set_health("b1", BackupHealthStatus::Degraded).is_ok());
    assert!(ring.set_active_recovery_source("b1", true).is_ok());
    let stored = ring.get("b1");
    assert!(stored.is_some());
    if let Some(item) = stored {
        assert!(item.pinned);
        assert!(item.locked);
        assert_eq!(item.health, BackupHealthStatus::Degraded);
        assert!(item.is_active_recovery_source);
    }
}

#[test]
fn protection_guards_prevent_eviction() {
    let mut cfg = strict_low_disk_config();
    cfg.ring_capacity = 2;
    cfg.min_keep_count = 1;
    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut pinned = make_entry(
        "b1",
        1,
        100,
        100 * 1024 * 1024,
        BackupKind::MilestonePinned,
        RetentionTier::Pinned,
    );
    pinned.pinned = true;

    let mut locked = make_entry(
        "b2",
        2,
        200,
        100 * 1024 * 1024,
        BackupKind::ManualSnapshot,
        RetentionTier::Warm,
    );
    locked.locked = true;

    let migration = make_entry(
        "b3",
        3,
        300,
        100 * 1024 * 1024,
        BackupKind::PreMigration,
        RetentionTier::Hot,
    );
    let latest = make_entry(
        "b4",
        4,
        400,
        100 * 1024 * 1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    let expendable = make_entry(
        "b5",
        5,
        50,
        100 * 1024 * 1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );

    for e in [pinned, locked, migration, latest, expendable] {
        assert!(ring.register(e).is_ok());
    }

    let plan = match ring.plan_eviction(500, &normal_disk()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let evicted_ids: BTreeSet<String> = plan.evict_items.iter().map(|i| i.id.clone()).collect();
    assert!(!evicted_ids.contains("b1"));
    assert!(!evicted_ids.contains("b2"));
    assert!(!evicted_ids.contains("b3"));
    assert!(!evicted_ids.contains("b4"));
    assert!(evicted_ids.contains("b5"));
    assert!(!plan.warnings.is_empty());
}

#[test]
fn corrupt_and_duplicate_hash_entries_are_cleaned() {
    let mut cfg = studio_default_config();
    cfg.min_keep_count = 1;
    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut corrupt = make_entry(
        "bad",
        1,
        100,
        2048,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    corrupt.health = BackupHealthStatus::Corrupted;

    let mut dup_old = make_entry(
        "old",
        2,
        200,
        4096,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    dup_old.content_hash = Some("same-sha".to_string());

    let mut dup_new = make_entry(
        "new",
        3,
        300,
        4096,
        BackupKind::PreSave,
        RetentionTier::Warm,
    );
    dup_new.content_hash = Some("same-sha".to_string());

    for e in [corrupt, dup_old, dup_new] {
        assert!(ring.register(e).is_ok());
    }

    let plan = match ring.plan_eviction(400, &normal_disk()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let reasons: BTreeMap<String, EvictionReason> = plan
        .evict_items
        .iter()
        .map(|i| (i.id.clone(), i.reason))
        .collect();
    assert_eq!(reasons.get("bad"), Some(&EvictionReason::CorruptOrInvalid));
    assert_eq!(
        reasons.get("old"),
        Some(&EvictionReason::SupersededDuplicate)
    );
    assert!(!reasons.contains_key("new"));
}

#[test]
fn age_and_tier_quotas_evict_oldest_first() {
    let mut cfg = studio_default_config();
    cfg.min_keep_count = 1;
    if let Some(cold) = cfg.tier_rules.get_mut(&RetentionTier::Cold) {
        cold.max_count = 2;
        cold.max_age_secs = Some(1000);
    }

    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let expired = make_entry(
        "c1",
        1,
        100,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    let c2 = make_entry(
        "c2",
        2,
        1500,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    let c3 = make_entry(
        "c3",
        3,
        1600,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    let c4 = make_entry(
        "c4",
        4,
        1700,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );

    for e in [expired, c2, c3, c4] {
        assert!(ring.register(e).is_ok());
    }

    let plan = match ring.plan_eviction(2000, &normal_disk()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let reasons: BTreeMap<String, EvictionReason> = plan
        .evict_items
        .iter()
        .map(|i| (i.id.clone(), i.reason))
        .collect();
    assert_eq!(reasons.get("c1"), Some(&EvictionReason::MaxAgeExceeded));
    assert_eq!(reasons.get("c2"), Some(&EvictionReason::TierQuotaExceeded));
    assert!(!reasons.contains_key("c3"));
    assert!(!reasons.contains_key("c4"));
}

#[test]
fn ring_capacity_and_byte_quota_evict_appropriately() {
    let mut cfg = studio_default_config();
    cfg.ring_capacity = 3;
    cfg.min_keep_count = 1;
    cfg.max_total_bytes = 2500;
    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 1..=5u64 {
        let entry = make_entry(
            &format!("e{i}"),
            i,
            1000 + i * 10,
            1000,
            BackupKind::ManualSnapshot,
            RetentionTier::Warm,
        );
        assert!(ring.register(entry).is_ok());
    }

    let plan = match ring.plan_eviction(1200, &normal_disk()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(plan.keep_ids.len() <= 3);
    assert!(plan.projected_remaining_bytes <= 2500);
    assert!(plan.reclaim_bytes >= 3000);
}

#[test]
fn disk_watermark_pressure_levels_and_reclaim() {
    let mut cfg = studio_default_config();
    cfg.min_keep_count = 1;
    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 1..=5u64 {
        let entry = make_entry(
            &format!("w{i}"),
            i,
            1000 + i * 10,
            2 * 1024 * 1024 * 1024,
            BackupKind::AutoInterval,
            RetentionTier::Cold,
        );
        assert!(ring.register(entry).is_ok());
    }

    let total = 100 * 1024 * 1024 * 1024u64;
    let high_disk = DiskSpaceSnapshot {
        total_bytes: total,
        available_bytes: 18 * 1024 * 1024 * 1024,
        backup_dir_bytes: 10 * 1024 * 1024 * 1024,
    };
    assert_eq!(
        ring.classify_pressure(&high_disk),
        Ok(DiskPressureLevel::High)
    );

    let crit_disk = DiskSpaceSnapshot {
        total_bytes: total,
        available_bytes: 8 * 1024 * 1024 * 1024,
        backup_dir_bytes: 10 * 1024 * 1024 * 1024,
    };
    assert_eq!(
        ring.classify_pressure(&crit_disk),
        Ok(DiskPressureLevel::Critical)
    );

    let emerg_disk = DiskSpaceSnapshot {
        total_bytes: total,
        available_bytes: 3 * 1024 * 1024 * 1024,
        backup_dir_bytes: 10 * 1024 * 1024 * 1024,
    };
    assert_eq!(
        ring.classify_pressure(&emerg_disk),
        Ok(DiskPressureLevel::Emergency)
    );

    let plan = match ring.plan_eviction(2000, &high_disk) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(plan.pressure_level, DiskPressureLevel::High);
    assert!(plan.reclaim_bytes >= 8 * 1024 * 1024 * 1024);
    assert!(plan.shortfall_bytes > 0);
}

#[test]
fn apply_eviction_plan_is_idempotent_and_rejects_locked() {
    let mut cfg = studio_default_config();
    cfg.min_keep_count = 1;
    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut bad = make_entry(
        "bad",
        1,
        100,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    bad.health = BackupHealthStatus::MissingBlob;
    let good = make_entry(
        "good",
        2,
        200,
        1024,
        BackupKind::PreSave,
        RetentionTier::Hot,
    );
    assert!(ring.register(bad).is_ok());
    assert!(ring.register(good).is_ok());

    let plan = match ring.plan_eviction(300, &normal_disk()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(ring.apply_eviction_plan(&plan), Ok(1));
    assert_eq!(ring.apply_eviction_plan(&plan), Ok(0));
    assert_eq!(ring.len(), 1);

    let stale_bad = make_entry(
        "bad",
        1,
        100,
        1024,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    assert!(ring.register(stale_bad).is_ok());
    assert!(ring.set_locked("bad", true).is_ok());
    assert!(matches!(
        ring.apply_eviction_plan(&plan),
        Err(BackupQuotaError::InvalidPlan(_))
    ));
}

#[test]
fn fingerprint_and_audit_report_are_deterministic() {
    let mut ring =
        match BackupRetentionRing::new("proj-alpha".to_string(), archival_production_config()) {
            Ok(r) => r,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    let e1 = make_entry(
        "a1",
        1,
        100,
        4096,
        BackupKind::AutoInterval,
        RetentionTier::Cold,
    );
    let e2 = make_entry("a2", 2, 200, 8192, BackupKind::PreSave, RetentionTier::Warm);
    assert!(ring.register(e1).is_ok());
    assert!(ring.register(e2).is_ok());

    let fp1 = ring.fingerprint_u64();
    assert!(ring.verify_fingerprint(fp1));

    let audit = match ring.audit(300, &normal_disk()) {
        Ok(a) => a,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(audit.total_entries, 2);
    assert_eq!(audit.total_bytes, 12288);
    assert_eq!(audit.fingerprint_u64, fp1);
    assert_eq!(audit.planned_evict_count, 0);
}

#[test]
fn all_error_messages_are_chinese_and_warn_only_preserves_entries() {
    let errors = [
        BackupQuotaError::EmptyField("id"),
        BackupQuotaError::InvalidConfig("配置错误".to_string()),
        BackupQuotaError::InvalidDiskSnapshot("快照错误".to_string()),
        BackupQuotaError::DuplicateEntryId("x".to_string()),
        BackupQuotaError::EntryNotFound("y".to_string()),
        BackupQuotaError::ProjectMismatch {
            expected: "a".to_string(),
            actual: "b".to_string(),
        },
        BackupQuotaError::NumericOverflow("溢出"),
        BackupQuotaError::InvalidPlan("计划错误".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let mut cfg = archival_production_config();
    cfg.ring_capacity = 1;
    cfg.min_keep_count = 1;
    let mut ring = match BackupRetentionRing::new("proj-alpha".to_string(), cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        ring.register(make_entry(
            "w1",
            1,
            100,
            1024,
            BackupKind::AutoInterval,
            RetentionTier::Cold
        ))
        .is_ok()
    );
    assert!(
        ring.register(make_entry(
            "w2",
            2,
            200,
            1024,
            BackupKind::AutoInterval,
            RetentionTier::Cold
        ))
        .is_ok()
    );
    let plan = match ring.plan_eviction(300, &normal_disk()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(plan.evict_items.len(), 0);
    assert!(!plan.warnings.is_empty());
}
