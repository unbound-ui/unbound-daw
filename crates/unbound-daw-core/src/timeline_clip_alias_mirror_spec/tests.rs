use super::{
    AliasGroupId, AliasMirrorError, AliasMirrorLedger, AliasRole, AliasSyncMask, ClipContent,
    ClipId, MirrorRevision, MirrorUpdateRequest, TrackId,
};

fn sample_content(title: &str, duration_ticks: u64) -> Result<ClipContent, AliasMirrorError> {
    ClipContent::new(title.to_string(), duration_ticks, 0, 0, false)
}

#[test]
fn create_group_and_attach_mirrors_sync_fields() -> Result<(), AliasMirrorError> {
    let mut ledger = AliasMirrorLedger::new();
    let base = sample_content("副歌合成器", 1920)?;
    let alt = ClipContent::new("旧名称".to_string(), 960, -3000, 2, true)?;
    ledger.register_clip(ClipId(1), TrackId(10), 0, base.clone())?;
    ledger.register_clip(ClipId(2), TrackId(10), 3840, alt)?;

    let rev1 = ledger.create_group(AliasGroupId(100), ClipId(1), AliasSyncMask::all())?;
    assert_eq!(rev1, MirrorRevision(1));

    let rev2 = ledger.attach_mirror(AliasGroupId(100), ClipId(2))?;
    assert_eq!(rev2, MirrorRevision(2));
    assert_eq!(ledger.clip_count(), 2);
    assert_eq!(ledger.group_count(), 1);
    assert_eq!(ledger.group_of_clip(ClipId(2)), Some(AliasGroupId(100)));

    let c2 = ledger
        .get_clip(ClipId(2))
        .ok_or(AliasMirrorError::ClipNotFound(ClipId(2)))?;
    assert_eq!(c2.role, AliasRole::Mirror);
    assert_eq!(c2.content, base);
    assert_eq!(ledger.clip_end_tick(ClipId(2))?, 3840 + 1920);
    assert!(ledger.find_drifted_members(AliasGroupId(100))?.is_empty());
    Ok(())
}

#[test]
fn mirror_update_respects_sync_mask_and_local_offsets() -> Result<(), AliasMirrorError> {
    let mut ledger = AliasMirrorLedger::new();
    ledger.register_clip(
        ClipId(1),
        TrackId(1),
        0,
        ClipContent::new("主唱 A".to_string(), 1000, 0, 0, false)?,
    )?;
    ledger.register_clip(
        ClipId(2),
        TrackId(2),
        2000,
        ClipContent::new("和声 B".to_string(), 500, -4000, 7, true)?,
    )?;
    ledger.set_local_offsets(ClipId(2), -1500, 3)?;
    let rev1 = ledger.create_group(
        AliasGroupId(1),
        ClipId(1),
        AliasSyncMask::timing_and_title(),
    )?;
    let rev2 = ledger.attach_mirror(AliasGroupId(1), ClipId(2))?;
    assert_eq!(rev1, MirrorRevision(1));
    assert_eq!(rev2, MirrorRevision(2));

    let updated = ClipContent::new("主唱 B".to_string(), 1200, 2000, -2, false)?;
    let outcome = ledger.apply_mirror_update(MirrorUpdateRequest {
        group_id: AliasGroupId(1),
        source_clip_id: ClipId(1),
        expected_revision: rev2,
        new_content: updated,
        allow_mirror_write: false,
    })?;
    assert_eq!(outcome.new_revision, MirrorRevision(3));
    assert_eq!(outcome.updated_clips, vec![ClipId(1), ClipId(2)]);
    assert!(outcome.skipped_locked_clips.is_empty());

    let c2 = ledger
        .get_clip(ClipId(2))
        .ok_or(AliasMirrorError::ClipNotFound(ClipId(2)))?;
    assert_eq!(c2.content.title, "主唱 B");
    assert_eq!(c2.content.duration_ticks, 1200);
    assert_eq!(c2.content.gain_db_milli, -4000);
    assert_eq!(c2.content.transpose_semitones, 7);
    assert!(c2.content.muted);
    assert_eq!(ledger.effective_gain_db_milli(ClipId(2))?, -5500);
    assert_eq!(ledger.effective_transpose_semitones(ClipId(2))?, 10);
    Ok(())
}

#[test]
fn locked_member_is_skipped_and_reported_as_drifted() -> Result<(), AliasMirrorError> {
    let mut ledger = AliasMirrorLedger::new();
    ledger.register_clip(ClipId(1), TrackId(1), 0, sample_content("鼓组", 480)?)?;
    ledger.register_clip(ClipId(2), TrackId(1), 960, sample_content("鼓组", 480)?)?;
    ledger.create_group(AliasGroupId(7), ClipId(1), AliasSyncMask::all())?;
    let rev = ledger.attach_mirror(AliasGroupId(7), ClipId(2))?;
    ledger.set_clip_locked(ClipId(2), true)?;

    let outcome = ledger.apply_mirror_update(MirrorUpdateRequest {
        group_id: AliasGroupId(7),
        source_clip_id: ClipId(1),
        expected_revision: rev,
        new_content: ClipContent::new("鼓组加强".to_string(), 960, 1000, 0, false)?,
        allow_mirror_write: false,
    })?;
    assert_eq!(outcome.updated_clips, vec![ClipId(1)]);
    assert_eq!(outcome.skipped_locked_clips, vec![ClipId(2)]);
    assert_eq!(
        ledger.find_drifted_members(AliasGroupId(7))?,
        vec![ClipId(2)]
    );

    let err = ledger.apply_mirror_update(MirrorUpdateRequest {
        group_id: AliasGroupId(7),
        source_clip_id: ClipId(2),
        expected_revision: outcome.new_revision,
        new_content: sample_content("不可写入", 480)?,
        allow_mirror_write: true,
    });
    assert_eq!(err, Err(AliasMirrorError::SourceClipLocked(ClipId(2))));
    Ok(())
}

#[test]
fn reverse_write_promotion_detach_and_dissolve() -> Result<(), AliasMirrorError> {
    let mut ledger = AliasMirrorLedger::new();
    ledger.register_clip(ClipId(10), TrackId(3), 0, sample_content("贝斯", 960)?)?;
    ledger.register_clip(ClipId(20), TrackId(3), 1920, sample_content("贝斯", 960)?)?;
    ledger.create_group(AliasGroupId(5), ClipId(10), AliasSyncMask::all())?;
    let rev = ledger.attach_mirror(AliasGroupId(5), ClipId(20))?;

    let denied = ledger.apply_mirror_update(MirrorUpdateRequest {
        group_id: AliasGroupId(5),
        source_clip_id: ClipId(20),
        expected_revision: rev,
        new_content: sample_content("拒绝写入", 960)?,
        allow_mirror_write: false,
    });
    assert_eq!(
        denied,
        Err(AliasMirrorError::MirrorWriteDisabled(ClipId(20)))
    );

    let allowed = ledger.apply_mirror_update(MirrorUpdateRequest {
        group_id: AliasGroupId(5),
        source_clip_id: ClipId(20),
        expected_revision: rev,
        new_content: sample_content("反向同步", 960)?,
        allow_mirror_write: true,
    })?;
    assert_eq!(allowed.updated_clips, vec![ClipId(10), ClipId(20)]);

    let stale = ledger.apply_mirror_update(MirrorUpdateRequest {
        group_id: AliasGroupId(5),
        source_clip_id: ClipId(10),
        expected_revision: rev,
        new_content: sample_content("过期修订", 960)?,
        allow_mirror_write: false,
    });
    assert_eq!(
        stale,
        Err(AliasMirrorError::RevisionConflict {
            group_id: AliasGroupId(5),
            expected: rev,
            actual: allowed.new_revision,
        })
    );

    assert_eq!(
        ledger.detach_mirror(AliasGroupId(5), ClipId(10)),
        Err(AliasMirrorError::CannotDetachPrimary(ClipId(10)))
    );
    let promo_rev = ledger.promote_primary(AliasGroupId(5), ClipId(20))?;
    assert_eq!(promo_rev, allowed.new_revision.next());
    let group = ledger
        .get_group(AliasGroupId(5))
        .ok_or(AliasMirrorError::GroupNotFound(AliasGroupId(5)))?;
    assert_eq!(group.primary_clip_id, ClipId(20));

    let detach_rev = ledger.detach_mirror(AliasGroupId(5), ClipId(10))?;
    assert_eq!(detach_rev, promo_rev.next());
    assert_eq!(ledger.group_of_clip(ClipId(10)), None);

    let dissolved = ledger.dissolve_group(AliasGroupId(5))?;
    assert_eq!(dissolved, vec![ClipId(20)]);
    assert_eq!(ledger.group_count(), 0);
    Ok(())
}

#[test]
fn validation_and_error_display_are_simplified_chinese() -> Result<(), AliasMirrorError> {
    assert_eq!(
        ClipContent::new("   ".to_string(), 100, 0, 0, false),
        Err(AliasMirrorError::EmptyTitle)
    );
    assert_eq!(
        ClipContent::new("零时长".to_string(), 0, 0, 0, false),
        Err(AliasMirrorError::InvalidDuration)
    );
    assert_eq!(
        ClipContent::new("过载".to_string(), 100, 30_000, 0, false),
        Err(AliasMirrorError::GainOutOfRange(30_000))
    );
    assert_eq!(
        ClipContent::new("移调越界".to_string(), 100, 0, 60, false),
        Err(AliasMirrorError::TransposeOutOfRange(60))
    );

    let mut tampered = sample_content("合法", 100)?;
    tampered.checksum ^= 0xff;
    let err = tampered.validate();
    assert!(matches!(
        err,
        Err(AliasMirrorError::ChecksumMismatch { .. })
    ));

    let mut ledger = AliasMirrorLedger::new();
    ledger.register_clip(
        ClipId(1),
        TrackId(1),
        u64::MAX - 10,
        sample_content("边界", 10)?,
    )?;
    assert_eq!(
        ledger.register_clip(ClipId(1), TrackId(1), 0, sample_content("重复", 10)?),
        Err(AliasMirrorError::ClipAlreadyExists(ClipId(1)))
    );
    assert_eq!(
        ledger.register_clip(
            ClipId(2),
            TrackId(1),
            u64::MAX - 5,
            sample_content("溢出", 10)?
        ),
        Err(AliasMirrorError::TickOverflow)
    );
    assert_eq!(
        ledger.create_group(
            AliasGroupId(9),
            ClipId(1),
            AliasSyncMask {
                mirror_title: false,
                mirror_duration: false,
                mirror_gain: false,
                mirror_transpose: false,
                mirror_mute: false,
            }
        ),
        Err(AliasMirrorError::NoSyncFieldsEnabled)
    );
    ledger.create_group(AliasGroupId(9), ClipId(1), AliasSyncMask::all())?;
    assert_eq!(
        ledger.create_group(AliasGroupId(9), ClipId(1), AliasSyncMask::all()),
        Err(AliasMirrorError::GroupAlreadyExists(AliasGroupId(9)))
    );
    assert_eq!(
        ledger.create_group(AliasGroupId(10), ClipId(1), AliasSyncMask::all()),
        Err(AliasMirrorError::ClipAlreadyInGroup(ClipId(1)))
    );
    assert_eq!(
        ledger.detach_mirror(AliasGroupId(9), ClipId(99)),
        Err(AliasMirrorError::ClipNotInGroup {
            clip_id: ClipId(99),
            group_id: AliasGroupId(9),
        })
    );
    assert_eq!(
        ledger.dissolve_group(AliasGroupId(404)),
        Err(AliasMirrorError::GroupNotFound(AliasGroupId(404)))
    );

    let messages = vec![
        AliasMirrorError::EmptyTitle.to_string(),
        AliasMirrorError::InvalidDuration.to_string(),
        AliasMirrorError::GainOutOfRange(-70_000).to_string(),
        AliasMirrorError::TransposeOutOfRange(-50).to_string(),
        AliasMirrorError::ClipNotFound(ClipId(1)).to_string(),
        AliasMirrorError::ClipAlreadyExists(ClipId(1)).to_string(),
        AliasMirrorError::GroupNotFound(AliasGroupId(1)).to_string(),
        AliasMirrorError::GroupAlreadyExists(AliasGroupId(1)).to_string(),
        AliasMirrorError::ClipAlreadyInGroup(ClipId(1)).to_string(),
        AliasMirrorError::ClipNotInGroup {
            clip_id: ClipId(1),
            group_id: AliasGroupId(2),
        }
        .to_string(),
        AliasMirrorError::SourceClipLocked(ClipId(1)).to_string(),
        AliasMirrorError::MirrorWriteDisabled(ClipId(1)).to_string(),
        AliasMirrorError::RevisionConflict {
            group_id: AliasGroupId(1),
            expected: MirrorRevision(1),
            actual: MirrorRevision(2),
        }
        .to_string(),
        AliasMirrorError::NoSyncFieldsEnabled.to_string(),
        AliasMirrorError::CannotDetachPrimary(ClipId(1)).to_string(),
        AliasMirrorError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        }
        .to_string(),
        AliasMirrorError::TickOverflow.to_string(),
    ];
    for msg in messages {
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
