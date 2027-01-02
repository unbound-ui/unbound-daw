use super::*;

fn sample_clip(
    id: u64,
    start: u64,
    end: u64,
    locked: bool,
    label: &str,
) -> Result<PlaylistClipRecord, TrackVersionError> {
    Ok(PlaylistClipRecord {
        clip_id: PlaylistClipId(id),
        kind: ClipKind::Audio,
        range: TickRange::new(start, end)?,
        source_asset_id: 100 + id,
        source_offset_frames: 0,
        gain_mb: 0,
        muted: false,
        locked,
        fade_in_ticks: 10,
        fade_out_ticks: 10,
        label: label.to_owned(),
    })
}

#[test]
fn create_clone_and_identical_diff_has_zero_changes() -> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(7), "主唱初版")?;
    let v1 = bank.active_version_id();
    bank.upsert_clip(v1, sample_clip(1, 0, 960, false, "主歌A")?)?;
    bank.upsert_clip(v1, sample_clip(2, 960, 1920, false, "副歌A")?)?;

    let v2 = bank.create_named_snapshot("副歌备份版", Some(v1), false)?;
    let report = bank.audit_diff(v1, v2, None)?;
    assert!(report.is_identical);
    assert_eq!(report.added_count, 0);
    assert_eq!(report.removed_count, 0);
    assert_eq!(report.modified_count, 0);
    assert_eq!(report.unchanged_count, 2);
    assert!(report.overlaps.is_empty());
    assert_eq!(report.from_digest_hex, report.to_digest_hex);
    Ok(())
}

#[test]
fn reject_duplicate_empty_and_overlong_names() -> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(1), "基础版")?;
    assert_eq!(
        bank.create_named_snapshot("   ", None, false),
        Err(TrackVersionError::EmptyVersionName)
    );
    assert_eq!(
        bank.create_named_snapshot("基础版", None, false),
        Err(TrackVersionError::DuplicateVersionName("基础版".to_owned()))
    );
    let long_name = "版".repeat(60);
    assert_eq!(
        bank.create_named_snapshot(&long_name, None, false),
        Err(TrackVersionError::NameTooLong {
            max_bytes: MAX_NAME_BYTES
        })
    );
    Ok(())
}

#[test]
fn protect_active_and_pinned_versions_from_deletion() -> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(2), "定稿版")?;
    let v1 = bank.active_version_id();
    assert_eq!(
        bank.delete_version(v1),
        Err(TrackVersionError::CannotDeleteActiveVersion(v1))
    );
    let v2 = bank.create_named_snapshot("固定快照", Some(v1), true)?;
    assert_eq!(
        bank.delete_version(v2),
        Err(TrackVersionError::CannotDeletePinnedVersion(v2))
    );
    bank.set_pinned(v2, false)?;
    bank.delete_version(v2)?;
    assert!(bank.get_version(v2).is_none());
    Ok(())
}

#[test]
fn overlap_audit_detects_partial_and_locked_conflicts() -> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(3), "当前版")?;
    let v1 = bank.active_version_id();
    bank.upsert_clip(v1, sample_clip(1, 0, 1000, true, "锁定主干")?)?;
    let v2 = bank.create_named_snapshot("候选版", Some(v1), false)?;
    bank.upsert_clip(v2, sample_clip(2, 500, 1500, false, "重叠候选")?)?;

    let report = bank.audit_diff(v1, v2, None)?;
    assert_eq!(report.added_count, 1);
    assert_eq!(report.overlaps.len(), 1);
    assert_eq!(
        report.overlaps[0].kind,
        OverlapConflictKind::LockedClipProtected
    );
    assert_eq!(report.overlaps[0].overlap_range, TickRange::new(500, 1000)?);

    let err = bank.switch_version(v2, SwitchPolicy::StrictRejectOverlap);
    assert_eq!(
        err,
        Err(TrackVersionError::OverlapRejected { overlap_count: 1 })
    );
    Ok(())
}

#[test]
fn switch_undo_redo_roundtrip_is_exact() -> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(4), "版本一")?;
    let v1 = bank.active_version_id();
    let v2 = bank.create_named_snapshot("版本二", Some(v1), false)?;
    bank.upsert_clip(v2, sample_clip(10, 0, 480, false, "吉他riff")?)?;

    let sw = bank.switch_version(v2, SwitchPolicy::AllowWithAudit)?;
    assert_eq!(sw.from_version_id, v1);
    assert_eq!(sw.to_version_id, v2);
    assert_eq!(bank.active_version_id(), v2);

    let undone = bank.undo_switch()?;
    assert_eq!(undone.to_version_id, v1);
    assert_eq!(bank.active_version_id(), v1);

    let redone = bank.redo_switch()?;
    assert_eq!(redone.to_version_id, v2);
    assert_eq!(bank.active_version_id(), v2);

    assert_eq!(bank.redo_switch(), Err(TrackVersionError::NothingToRedo));
    Ok(())
}

#[test]
fn non_destructive_window_rollback_preserves_outside_and_locked_clips()
-> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(5), "原始基线")?;
    let v1 = bank.active_version_id();
    bank.upsert_clip(v1, sample_clip(1, 0, 1000, false, "旧前段")?)?;
    bank.upsert_clip(v1, sample_clip(2, 1000, 2000, false, "旧后段")?)?;

    let v2 = bank.create_named_snapshot("当前修改版", Some(v1), false)?;
    let mut modified_front = sample_clip(1, 0, 1000, false, "新前段")?;
    modified_front.gain_mb = 300;
    bank.upsert_clip(v2, modified_front)?;
    bank.upsert_clip(v2, sample_clip(3, 1200, 1800, true, "锁定后段")?)?;
    bank.switch_version(v2, SwitchPolicy::AllowWithAudit)?;

    let window = TickRange::new(0, 1000)?;
    let plan = bank.plan_rollback(
        v1,
        RollbackMode::WindowOnly(window),
        SwitchPolicy::PreserveLockedClips,
    )?;
    assert!(plan.can_apply);
    assert!(plan.restored_clip_ids.contains(&PlaylistClipId(1)));
    assert!(plan.preserved_clip_ids.contains(&PlaylistClipId(2)));
    assert!(plan.preserved_clip_ids.contains(&PlaylistClipId(3)));

    let v3 = bank.apply_rollback(
        v1,
        RollbackMode::WindowOnly(window),
        SwitchPolicy::PreserveLockedClips,
        "前段回滚快照",
    )?;
    assert_eq!(bank.active_version_id(), v3);
    assert!(bank.get_version(v1).is_some());
    assert!(bank.get_version(v2).is_some());
    let snap_v3 = bank.get_version(v3);
    assert!(snap_v3.is_some());
    if let Some(s) = snap_v3 {
        assert_eq!(s.clips.get(&PlaylistClipId(1)).map(|c| c.gain_mb), Some(0));
        assert!(s.clips.contains_key(&PlaylistClipId(3)));
    }
    assert!(bank.verify_integrity(v3)?);
    Ok(())
}

#[test]
fn locked_clip_cannot_be_overwritten_or_removed() -> Result<(), TrackVersionError> {
    let mut bank = TrackVersionBank::new(TimelineTrackId(6), "锁定测试版")?;
    let v1 = bank.active_version_id();
    bank.upsert_clip(v1, sample_clip(9, 0, 500, true, "母带定稿片段")?)?;
    assert_eq!(
        bank.upsert_clip(v1, sample_clip(9, 0, 600, false, "试图覆盖")?),
        Err(TrackVersionError::ClipLocked(PlaylistClipId(9)))
    );
    assert_eq!(
        bank.remove_clip(v1, PlaylistClipId(9)),
        Err(TrackVersionError::ClipLocked(PlaylistClipId(9)))
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errors = [
        TrackVersionError::EmptyVersionName,
        TrackVersionError::NameTooLong { max_bytes: 128 },
        TrackVersionError::DuplicateVersionName("主版".to_owned()),
        TrackVersionError::VersionNotFound(TrackVersionId(99)),
        TrackVersionError::ClipNotFound(PlaylistClipId(88)),
        TrackVersionError::VersionLimitReached { max_versions: 32 },
        TrackVersionError::ClipLimitReached { max_clips: 2048 },
        TrackVersionError::CannotDeleteActiveVersion(TrackVersionId(1)),
        TrackVersionError::CannotDeletePinnedVersion(TrackVersionId(2)),
        TrackVersionError::InvalidTickRange {
            start_tick: 10,
            end_tick: 5,
        },
        TrackVersionError::InvalidFadeRange {
            clip_id: PlaylistClipId(3),
        },
        TrackVersionError::ClipLocked(PlaylistClipId(4)),
        TrackVersionError::OverlapRejected { overlap_count: 2 },
        TrackVersionError::NothingToUndo,
        TrackVersionError::NothingToRedo,
        TrackVersionError::RevisionOverflow,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
