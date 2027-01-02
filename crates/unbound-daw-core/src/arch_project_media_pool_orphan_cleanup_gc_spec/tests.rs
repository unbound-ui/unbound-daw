use super::*;

fn sample_asset(
    id: &str,
    path: &str,
    kind: MediaKind,
    location: MediaLocation,
    size_bytes: u64,
    hash: &str,
    created_at_ms: u64,
    last_used_at_ms: u64,
) -> MediaAsset {
    MediaAsset {
        id: AssetId::new(id).ok().unwrap_or_else(|| unreachable_id()),
        display_name: id.to_string(),
        relative_path: path.to_string(),
        kind,
        location,
        size_bytes,
        content_hash: hash.to_string(),
        created_at_ms,
        last_used_at_ms,
        sample_rate_hz: Some(48_000),
        channel_count: Some(2),
        duration_ms: Some(12_000),
        pinned_reasons: BTreeSet::new(),
        read_only: false,
        missing_on_disk: false,
    }
}

fn unreachable_id() -> AssetId {
    match AssetId::new("fallback") {
        Ok(id) => id,
        Err(err) => {
            assert!(err.message().is_empty());
            loop {}
        }
    }
}

fn make_asset_id(raw: &str) -> AssetId {
    match AssetId::new(raw) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "意外的素材标识错误: {err}");
            unreachable_id()
        }
    }
}

fn make_ref_id(raw: &str) -> ReferenceId {
    match ReferenceId::new(raw) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "意外的引用标识错误: {err}");
            loop {}
        }
    }
}

#[test]
fn identifier_and_path_validation_emit_chinese_errors() {
    let empty_id = AssetId::new("   ");
    assert!(empty_id.is_err());
    if let Err(err) = empty_id {
        assert!(err.message().contains("不能为空"));
    }

    let bad_path = validate_relative_path("../escape.wav");
    assert!(bad_path.is_err());
    if let Err(err) = bad_path {
        assert!(err.message().contains("越界"));
    }

    let abs_path = validate_relative_path("/abs/file.wav");
    assert!(abs_path.is_err());

    let drive_path = validate_relative_path("C:\\audio\\kick.wav");
    assert!(drive_path.is_err());

    assert!(validate_relative_path("Audio/Takes/vocal_01.wav").is_ok());
}

#[test]
fn policy_validation_guards_thresholds() {
    let mut policy = GcPolicy::default();
    assert!(policy.validate().is_ok());

    policy.max_batch_items = 0;
    assert!(policy.validate().is_err());

    policy.max_batch_items = 10;
    policy.min_orphan_age_ms = 5000;
    policy.grace_period_ms = 1000;
    assert!(policy.validate().is_err());
}

#[test]
fn scan_classifies_live_undo_pinned_grace_external_readonly_and_orphan() {
    let mut engine = MediaPoolGcEngine::new();
    let now_ms = 200_000_000;

    let a_live = sample_asset(
        "live",
        "Audio/live.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        1024,
        "h-live",
        1000,
        1000,
    );
    let a_undo = sample_asset(
        "undo",
        "Audio/undo.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        2048,
        "h-undo",
        1000,
        1000,
    );
    let mut a_pin = sample_asset(
        "pin",
        "Audio/pin.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        4096,
        "h-pin",
        1000,
        1000,
    );
    a_pin.pinned_reasons.insert(AssetPinReason::UserPinned);

    let a_grace = sample_asset(
        "grace",
        "Audio/grace.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        512,
        "h-grace",
        now_ms - 600_000,
        now_ms - 600_000,
    );
    let a_ext = sample_asset(
        "ext",
        "External/loop.wav",
        MediaKind::Audio,
        MediaLocation::ExternalLinked,
        4096,
        "h-ext",
        1000,
        1000,
    );
    let mut a_ro = sample_asset(
        "ro",
        "Audio/ro.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        512,
        "h-ro",
        1000,
        1000,
    );
    a_ro.read_only = true;

    let a_orphan = sample_asset(
        "orphan",
        "Audio/orphan.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        8192,
        "h-orphan",
        1000,
        1000,
    );

    for asset in [a_live, a_undo, a_pin, a_grace, a_ext, a_ro, a_orphan] {
        assert!(engine.register_asset(asset).is_ok());
    }

    assert!(
        engine
            .add_reference(AssetReference {
                id: make_ref_id("r1"),
                asset_id: make_asset_id("live"),
                source_kind: ReferenceSourceKind::TimelineClip,
                owner_id: "track-1".to_string(),
                active: true,
                retained_by_undo: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .add_reference(AssetReference {
                id: make_ref_id("r2"),
                asset_id: make_asset_id("undo"),
                source_kind: ReferenceSourceKind::UndoStack,
                owner_id: "undo-42".to_string(),
                active: false,
                retained_by_undo: true,
            })
            .is_ok()
    );

    let policy = GcPolicy::default();
    let report = match engine.scan(now_ms, &policy) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "扫描失败: {err}");
            return;
        }
    };

    assert_eq!(report.total_assets, 7);
    assert_eq!(report.live_active_count, 1);
    assert_eq!(report.live_undo_count, 1);
    assert_eq!(report.pinned_count, 1);
    assert_eq!(report.grace_protected_count, 1);
    assert_eq!(report.external_protected_count, 1);
    assert_eq!(report.readonly_protected_count, 1);
    assert_eq!(report.eligible_count, 1);
    assert_eq!(report.eligible_bytes, 8192);
    assert!(report.digest.starts_with("gc-v1:"));
}

#[test]
fn move_to_trash_restore_and_expire_purge_workflow() {
    let mut engine = MediaPoolGcEngine::new();
    let now_ms = 200_000_000;
    let orphan = sample_asset(
        "old_take",
        "Audio/Takes/old_take.wav",
        MediaKind::Audio,
        MediaLocation::PoolManaged,
        16_384,
        "h-old",
        1000,
        1000,
    );
    assert!(engine.register_asset(orphan).is_ok());

    let mut policy = GcPolicy::default();
    policy.mode = GcMode::MoveToTrash;
    policy.trash_retention_ms = 10_000;

    let plan = match engine.build_plan(now_ms, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "生成计划失败: {err}");
            return;
        }
    };
    assert_eq!(plan.actionable_count(), 1);
    assert_eq!(plan.estimated_trash_bytes, 16_384);

    let res = match engine.execute_plan(&plan, now_ms, &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "执行计划失败: {err}");
            return;
        }
    };
    assert_eq!(res.moved_to_trash.len(), 1);
    assert_eq!(engine.trash_count(), 1);
    assert_eq!(engine.trash_used_bytes(), 16_384);

    let restored = match engine.restore_from_trash(&make_asset_id("old_take"), now_ms + 500) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "恢复失败: {err}");
            return;
        }
    };
    assert_eq!(restored.location, MediaLocation::PoolManaged);
    assert_eq!(restored.relative_path, "Audio/Takes/old_take.wav");
    assert_eq!(engine.trash_count(), 0);

    let later = now_ms + 500 + policy.grace_period_ms + 1000;
    let plan2 = match engine.build_plan(later, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "二次生成计划失败: {err}");
            return;
        }
    };
    assert!(engine.execute_plan(&plan2, later, &policy).is_ok());
    let purged = match engine.purge_expired_trash(later + 20_000) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "过期清理失败: {err}");
            return;
        }
    };
    assert_eq!(purged.len(), 1);
    assert_eq!(engine.asset_count(), 0);
    assert_eq!(engine.trash_count(), 0);
}

#[test]
fn toctou_protection_skips_asset_pinned_after_planning() {
    let mut engine = MediaPoolGcEngine::new();
    let now_ms = 200_000_000;
    assert!(
        engine
            .register_asset(sample_asset(
                "race",
                "Audio/race.wav",
                MediaKind::Audio,
                MediaLocation::PoolManaged,
                4096,
                "h-race",
                1000,
                1000,
            ))
            .is_ok()
    );

    let mut policy = GcPolicy::default();
    policy.mode = GcMode::PermanentDelete;

    let plan = match engine.build_plan(now_ms, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "生成计划失败: {err}");
            return;
        }
    };
    assert_eq!(plan.actionable_count(), 1);

    assert!(
        engine
            .pin_asset(&make_asset_id("race"), AssetPinReason::ActiveRecording)
            .is_ok()
    );

    let result = match engine.execute_plan(&plan, now_ms + 10, &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "执行计划失败: {err}");
            return;
        }
    };
    assert!(result.deleted_permanently.is_empty());
    assert_eq!(result.skipped.len(), 1);
    assert_eq!(engine.asset_count(), 1);
}

#[test]
fn duplicate_detection_and_trash_quota_eviction_are_deterministic() {
    let mut engine = MediaPoolGcEngine::new();
    let now_ms = 200_000_000;
    for (id, created, size) in [("dup_a", 1000u64, 5000u64), ("dup_b", 2000u64, 5000u64)] {
        assert!(
            engine
                .register_asset(sample_asset(
                    id,
                    &format!("Audio/{id}.wav"),
                    MediaKind::Audio,
                    MediaLocation::PoolManaged,
                    size,
                    "same-hash",
                    created,
                    created,
                ))
                .is_ok()
        );
    }

    let groups = engine.find_duplicate_groups();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].canonical_asset_id, make_asset_id("dup_a"));
    assert_eq!(groups[0].reclaimable_bytes, 5000);

    let mut policy = GcPolicy::default();
    policy.mode = GcMode::MoveToTrash;
    let plan = match engine.build_plan(now_ms, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "生成计划失败: {err}");
            return;
        }
    };
    assert!(engine.execute_plan(&plan, now_ms, &policy).is_ok());
    assert_eq!(engine.trash_used_bytes(), 10_000);

    let evicted = match engine.enforce_trash_quota(5000, now_ms + 100) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "配额裁剪失败: {err}");
            return;
        }
    };
    assert_eq!(evicted, vec![make_asset_id("dup_a")]);
    assert_eq!(engine.trash_used_bytes(), 5000);
}

#[test]
fn tampered_plan_digest_is_rejected() {
    let mut engine = MediaPoolGcEngine::new();
    let now_ms = 200_000_000;
    assert!(
        engine
            .register_asset(sample_asset(
                "x",
                "Audio/x.wav",
                MediaKind::Audio,
                MediaLocation::PoolManaged,
                1024,
                "h-x",
                1000,
                1000,
            ))
            .is_ok()
    );

    let policy = GcPolicy::default();
    let mut plan = match engine.build_plan(now_ms, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "生成计划失败: {err}");
            return;
        }
    };
    plan.digest = "gc-plan-v1:0000000000000000".to_string();

    let err = engine.execute_plan(&plan, now_ms, &policy);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.kind(), &GcErrorKind::PlanValidationFailed);
        assert!(e.message().contains("校验失败"));
    }
}
