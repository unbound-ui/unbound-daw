use super::*;

fn sample_base_snapshot(policy: &SnapshotDiffPolicy) -> Result<ProjectSnapshot, SnapshotDiffError> {
    let root = SnapshotNode::new(1, "/", NodeKind::ProjectRoot)?
        .with_property("bpm", PropertyValue::from_f64(120.0)?)?;
    let drums = SnapshotNode::new(2, "/tracks/drums", NodeKind::AudioTrack)?
        .with_property("gain_db", PropertyValue::from_f64(-3.0)?)?
        .with_property("mute", PropertyValue::Bool(false))?;
    let bass = SnapshotNode::new(3, "/tracks/bass", NodeKind::MidiTrack)?
        .with_property("volume", PropertyValue::Int(95))?;
    let bus = SnapshotNode::new(4, "/mixer/master", NodeKind::MixerBus)?
        .with_property("limiter", PropertyValue::Bool(true))?;
    let clip = SnapshotNode::new(5, "/tracks/drums/clip_1", NodeKind::Clip)?
        .with_property("length_bars", PropertyValue::Int(4))?;
    ProjectSnapshot::build(
        SnapshotId::new(1)?,
        None,
        "初始工程基线",
        "工程师甲",
        1000,
        true,
        vec![root, drums, bass, bus, clip],
        policy,
    )
}

fn sample_target_snapshot(
    policy: &SnapshotDiffPolicy,
) -> Result<ProjectSnapshot, SnapshotDiffError> {
    let root = SnapshotNode::new(1, "/", NodeKind::ProjectRoot)?
        .with_property("bpm", PropertyValue::from_f64(128.0)?)?;
    let drums = SnapshotNode::new(2, "/tracks/drums", NodeKind::AudioTrack)?
        .with_property("gain_db", PropertyValue::from_f64(-1.5)?)?
        .with_property("mute", PropertyValue::Bool(false))?;
    let bus = SnapshotNode::new(4, "/mixer/master", NodeKind::MixerBus)?
        .with_property("limiter", PropertyValue::Bool(true))?;
    let moved_clip = SnapshotNode::new(5, "/tracks/drums/intro_clip", NodeKind::Clip)?
        .with_property("length_bars", PropertyValue::Int(8))?;
    let vocal = SnapshotNode::new(6, "/tracks/vocal", NodeKind::AudioTrack)?
        .with_property("gain_db", PropertyValue::from_f64(0.0)?)?;
    ProjectSnapshot::build(
        SnapshotId::new(2)?,
        Some(SnapshotId::new(1)?),
        "调整节奏与人声轨",
        "工程师甲",
        2000,
        false,
        vec![root, drums, bus, moved_clip, vocal],
        policy,
    )
}

#[test]
fn test_diff_detects_all_change_kinds_and_severity() -> Result<(), SnapshotDiffError> {
    let policy = standard_studio_policy();
    let base = sample_base_snapshot(&policy)?;
    let target = sample_target_snapshot(&policy)?;
    let diff = compute_diff(&base, &target, &policy)?;

    assert!(!diff.summary.is_identical);
    assert_eq!(diff.summary.unchanged_count, 1);
    assert_eq!(diff.summary.added_count, 1);
    assert_eq!(diff.summary.removed_count, 1);
    assert_eq!(diff.summary.modified_count, 2);
    assert_eq!(diff.summary.moved_count, 1);
    assert_eq!(diff.summary.max_severity, DiffSeverity::Critical);
    assert_eq!(diff.filter_by_severity(DiffSeverity::Critical).len(), 1);
    assert_eq!(diff.filter_by_prefix("/tracks/drums").len(), 2);

    let moved = diff
        .nodes
        .get("/tracks/drums/intro_clip")
        .ok_or(SnapshotDiffError::SelectivePrefixRequired)?;
    assert_eq!(moved.change, ChangeKind::Moved);
    assert_eq!(moved.previous_path.as_deref(), Some("/tracks/drums/clip_1"));
    assert_eq!(moved.property_diffs.len(), 1);
    Ok(())
}

#[test]
fn test_identical_snapshots_produce_empty_changes() -> Result<(), SnapshotDiffError> {
    let policy = standard_studio_policy();
    let base = sample_base_snapshot(&policy)?;
    let diff = compute_diff(&base, &base, &policy)?;
    assert!(diff.summary.is_identical);
    assert_eq!(diff.summary.max_severity, DiffSeverity::Info);
    assert_eq!(diff.changed_nodes().len(), 0);
    Ok(())
}

#[test]
fn test_rollback_plan_and_selective_subtree_execution() -> Result<(), SnapshotDiffError> {
    let policy = standard_studio_policy();
    let mut ledger = SnapshotHistoryLedger::new(policy.clone())?;
    let base = sample_base_snapshot(&policy)?;
    let target = sample_target_snapshot(&policy)?;
    ledger.record_snapshot(base)?;
    ledger.record_snapshot(target)?;

    let plan = ledger.plan_rollback(
        &SnapshotId::new(2)?,
        &SnapshotId::new(1)?,
        RollbackMode::SelectiveSubtree,
        Some("/tracks/drums"),
        "回退鼓组片段重命名与音量改动",
        "工程师乙",
        3000,
    )?;
    assert_eq!(plan.mode, RollbackMode::SelectiveSubtree);
    assert_eq!(plan.steps.len(), 2);
    assert!(plan.risk_score > 0);

    let restored = ledger.execute_rollback(&plan, SnapshotId::new(3)?, "部分回滚鼓组", 3500)?;
    assert!(restored.nodes.contains_key("/tracks/drums/clip_1"));
    assert!(!restored.nodes.contains_key("/tracks/drums/intro_clip"));
    assert!(restored.nodes.contains_key("/tracks/vocal"));

    let report = ledger.audit_integrity()?;
    assert!(report.is_valid);
    assert_eq!(report.snapshot_count, 3);
    assert_eq!(report.protected_count, 1);
    assert_eq!(report.audit_count, 4);
    Ok(())
}

#[test]
fn test_protected_snapshot_and_missing_reason_rejected() -> Result<(), SnapshotDiffError> {
    let policy = strict_mastering_policy();
    let mut ledger = SnapshotHistoryLedger::new(policy.clone())?;
    ledger.record_snapshot(sample_base_snapshot(&policy)?)?;
    ledger.record_snapshot(sample_target_snapshot(&policy)?)?;

    let err_reason = ledger.plan_rollback(
        &SnapshotId::new(2)?,
        &SnapshotId::new(1)?,
        RollbackMode::FullRestore,
        None,
        "   ",
        "工程师乙",
        2500,
    );
    assert_eq!(err_reason, Err(SnapshotDiffError::RollbackReasonRequired));

    let err_protected = ledger.plan_rollback(
        &SnapshotId::new(1)?,
        &SnapshotId::new(2)?,
        RollbackMode::FullRestore,
        None,
        "尝试覆盖受保护基线",
        "工程师乙",
        2600,
    );
    assert_eq!(
        err_protected,
        Err(SnapshotDiffError::ProtectedSnapshotOverwrite {
            id: SnapshotId::new(1)?,
        })
    );
    assert_eq!(ledger.audit_log().len(), 4);
    assert!(ledger.audit_integrity()?.is_valid);
    Ok(())
}

#[test]
fn test_type_change_policy_and_compact_draft_mode() -> Result<(), SnapshotDiffError> {
    let strict = standard_studio_policy();
    let compact = compact_draft_policy();
    let base = ProjectSnapshot::build(
        SnapshotId::new(10)?,
        None,
        "草稿一",
        "制作人",
        100,
        false,
        vec![SnapshotNode::new(
            100,
            "/tracks/lead",
            NodeKind::AudioTrack,
        )?],
        &compact,
    )?;
    let target = ProjectSnapshot::build(
        SnapshotId::new(11)?,
        Some(SnapshotId::new(10)?),
        "草稿二",
        "制作人",
        200,
        false,
        vec![SnapshotNode::new(100, "/tracks/lead", NodeKind::MidiTrack)?],
        &compact,
    )?;

    let blocked = compute_diff(&base, &target, &strict);
    assert_eq!(
        blocked,
        Err(SnapshotDiffError::TypeChangeDisallowed {
            path: "/tracks/lead".to_string(),
        })
    );

    let allowed = compute_diff(&base, &target, &compact)?;
    assert_eq!(allowed.summary.type_changed_count, 1);
    assert_eq!(allowed.summary.max_severity, DiffSeverity::High);
    Ok(())
}

#[test]
fn test_path_validation_and_non_finite_float_rejection() {
    assert!(validate_canonical_path("relative/path", 8).is_err());
    assert!(validate_canonical_path("/tracks/", 8).is_err());
    assert!(validate_canonical_path("/tracks/../master", 8).is_err());
    assert!(validate_canonical_path("/a/b/c", 2).is_err());
    assert_eq!(validate_canonical_path("/", 8), Ok(0));
    assert_eq!(validate_canonical_path("/tracks/drums", 8), Ok(2));
    assert_eq!(
        PropertyValue::from_f64(f64::NAN),
        Err(SnapshotDiffError::NonFiniteFloat)
    );
    assert_eq!(
        PropertyValue::from_f64(f64::INFINITY),
        Err(SnapshotDiffError::NonFiniteFloat)
    );
}

#[test]
fn test_prune_unprotected_preserves_protected_snapshots() -> Result<(), SnapshotDiffError> {
    let policy = standard_studio_policy();
    let mut ledger = SnapshotHistoryLedger::new(policy.clone())?;
    let s1 = sample_base_snapshot(&policy)?;
    let s2 = sample_target_snapshot(&policy)?;
    let s3 = ProjectSnapshot::build(
        SnapshotId::new(3)?,
        Some(SnapshotId::new(2)?),
        "第三版草稿",
        "工程师甲",
        3000,
        false,
        vec![SnapshotNode::new(1, "/", NodeKind::ProjectRoot)?],
        &policy,
    )?;
    ledger.record_snapshot(s1)?;
    ledger.record_snapshot(s2)?;
    ledger.record_snapshot(s3)?;

    let removed = ledger.prune_unprotected(1, "维护脚本", 4000)?;
    assert_eq!(removed, vec![SnapshotId::new(2)?]);
    assert!(ledger.snapshots().contains_key(&SnapshotId::new(1)?));
    assert!(!ledger.snapshots().contains_key(&SnapshotId::new(2)?));
    assert!(ledger.snapshots().contains_key(&SnapshotId::new(3)?));
    assert!(ledger.audit_integrity()?.is_valid);
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let err = SnapshotDiffError::SnapshotNotFound { id: SnapshotId(99) };
    let msg = err.message_zh();
    assert!(msg.contains("未找到指定快照"));
    assert_eq!(format!("{}", err), msg);

    let err2 = SnapshotDiffError::AuditChainBroken { seq: 7 };
    assert!(err2.message_zh().contains("审计哈希链"));
}
