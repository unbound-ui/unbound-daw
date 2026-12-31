use super::{
    ClipDiffKind, ClipId, ConflictKind, ConflictResolution, MAX_PLAYLISTS_PER_TRACK,
    PlaylistClipSnapshot, PlaylistId, PlaylistSpecError, TrackId, TrackPlaylistBank,
};

fn make_clip(
    clip_id: u64,
    source_id: u64,
    label: &str,
    start_tick: u64,
    duration_ticks: u64,
) -> PlaylistClipSnapshot {
    PlaylistClipSnapshot {
        clip_id: ClipId(clip_id),
        source_id,
        label: label.to_string(),
        start_tick,
        duration_ticks,
        source_offset_ticks: 0,
        gain_milli_db: 0,
        muted: false,
        locked: false,
    }
}

#[test]
fn playlist_crud_duplicate_switch_and_protection() -> Result<(), PlaylistSpecError> {
    let mut bank = TrackPlaylistBank::new(TrackId(7), PlaylistId(1), "主版本")?;
    assert_eq!(bank.track_id(), TrackId(7));
    assert_eq!(bank.active_playlist_id(), PlaylistId(1));
    assert_eq!(bank.playlist_count(), 1);

    bank.upsert_clip(PlaylistId(1), make_clip(10, 100, "主歌人声", 0, 960))?;
    bank.duplicate_playlist(PlaylistId(1), PlaylistId(2), "副分支A")?;
    bank.create_playlist(PlaylistId(3), Some(PlaylistId(2)), "空白分支B")?;
    assert_eq!(bank.playlist_count(), 3);
    assert_eq!(
        bank.get_playlist(PlaylistId(2))?.parent_id,
        Some(PlaylistId(1))
    );
    assert_eq!(bank.get_playlist(PlaylistId(2))?.clips.len(), 1);

    bank.rename_playlist(PlaylistId(2), "副分支A-修订")?;
    assert_eq!(bank.get_playlist(PlaylistId(2))?.label, "副分支A-修订");

    let delete_active = bank.delete_playlist(PlaylistId(1));
    assert_eq!(
        delete_active,
        Err(PlaylistSpecError::CannotDeleteActivePlaylist {
            playlist_id: PlaylistId(1),
        })
    );

    bank.set_pinned(PlaylistId(2), true)?;
    let delete_pinned = bank.delete_playlist(PlaylistId(2));
    assert_eq!(
        delete_pinned,
        Err(PlaylistSpecError::CannotDeletePinnedPlaylist {
            playlist_id: PlaylistId(2),
        })
    );

    bank.switch_active(PlaylistId(2))?;
    assert_eq!(bank.active_playlist_id(), PlaylistId(2));
    assert_eq!(bank.active_playlist()?.label, "副分支A-修订");

    bank.set_pinned(PlaylistId(2), false)?;
    bank.switch_active(PlaylistId(1))?;
    bank.delete_playlist(PlaylistId(2))?;
    assert_eq!(bank.playlist_count(), 2);
    assert_eq!(
        bank.get_playlist(PlaylistId(3))?.parent_id,
        Some(PlaylistId(1))
    );

    let removed = bank.remove_clip(PlaylistId(1), ClipId(10))?;
    assert_eq!(removed.clip_id, ClipId(10));
    assert!(bank.get_playlist(PlaylistId(1))?.clips.is_empty());
    Ok(())
}

#[test]
fn playlist_limit_and_validation_errors() -> Result<(), PlaylistSpecError> {
    assert_eq!(
        TrackPlaylistBank::new(TrackId(1), PlaylistId(1), "   "),
        Err(PlaylistSpecError::EmptyLabel)
    );
    let mut bank = TrackPlaylistBank::new(TrackId(1), PlaylistId(1), "主版本")?;
    for id in 2..=(MAX_PLAYLISTS_PER_TRACK as u64) {
        bank.create_playlist(PlaylistId(id), Some(PlaylistId(1)), "备选版本")?;
    }
    assert_eq!(
        bank.create_playlist(PlaylistId(99), Some(PlaylistId(1)), "超限版本"),
        Err(PlaylistSpecError::PlaylistLimitExceeded {
            limit: MAX_PLAYLISTS_PER_TRACK,
        })
    );
    assert_eq!(
        bank.upsert_clip(PlaylistId(1), make_clip(1, 1, "零时长", 0, 0)),
        Err(PlaylistSpecError::ZeroDurationClip { clip_id: ClipId(1) })
    );
    assert_eq!(
        bank.upsert_clip(PlaylistId(1), make_clip(2, 1, "溢出", u64::MAX - 4, 10)),
        Err(PlaylistSpecError::TimeRangeOverflow { clip_id: ClipId(2) })
    );
    Ok(())
}

#[test]
fn window_promote_preserves_outside_clips() -> Result<(), PlaylistSpecError> {
    let mut bank = TrackPlaylistBank::new(TrackId(3), PlaylistId(1), "目标")?;
    bank.upsert_clip(PlaylistId(1), make_clip(1, 10, "前段", 0, 400))?;
    bank.upsert_clip(PlaylistId(1), make_clip(2, 11, "中段旧", 500, 400))?;
    bank.upsert_clip(PlaylistId(1), make_clip(3, 12, "后段", 1200, 300))?;

    bank.create_playlist(PlaylistId(2), Some(PlaylistId(1)), "候选")?;
    bank.upsert_clip(PlaylistId(2), make_clip(20, 21, "中段新", 600, 200))?;
    bank.upsert_clip(PlaylistId(2), make_clip(21, 22, "窗口外候选", 1600, 200))?;

    let promoted = bank.promote_window(PlaylistId(2), PlaylistId(1), 450, 1000)?;
    assert_eq!(promoted, 1);
    let target = bank.get_playlist(PlaylistId(1))?;
    assert!(target.clips.contains_key(&ClipId(1)));
    assert!(!target.clips.contains_key(&ClipId(2)));
    assert!(target.clips.contains_key(&ClipId(3)));
    assert!(target.clips.contains_key(&ClipId(20)));
    assert!(!target.clips.contains_key(&ClipId(21)));
    assert_eq!(
        bank.promote_window(PlaylistId(2), PlaylistId(1), 1000, 450),
        Err(PlaylistSpecError::InvalidWindow {
            start: 1000,
            end: 450,
        })
    );
    Ok(())
}

#[test]
fn cross_playlist_diff_reports_add_remove_move_trim_and_meta() -> Result<(), PlaylistSpecError> {
    let mut bank = TrackPlaylistBank::new(TrackId(9), PlaylistId(1), "基线")?;
    bank.upsert_clip(PlaylistId(1), make_clip(1, 1, "保留", 0, 400))?;
    bank.upsert_clip(PlaylistId(1), make_clip(2, 2, "待删除", 500, 200))?;
    bank.upsert_clip(PlaylistId(1), make_clip(3, 3, "待移动", 800, 200))?;
    bank.upsert_clip(PlaylistId(1), make_clip(4, 4, "待裁剪", 1200, 400))?;
    bank.upsert_clip(PlaylistId(1), make_clip(5, 5, "待改元数据", 1800, 300))?;

    bank.duplicate_playlist(PlaylistId(1), PlaylistId(2), "对比")?;
    bank.remove_clip(PlaylistId(2), ClipId(2))?;
    bank.upsert_clip(PlaylistId(2), make_clip(3, 3, "待移动", 960, 200))?;
    let mut trimmed = make_clip(4, 4, "待裁剪", 1200, 250);
    trimmed.source_offset_ticks = 50;
    bank.upsert_clip(PlaylistId(2), trimmed)?;
    let mut meta = make_clip(5, 5, "新标题", 1800, 300);
    meta.gain_milli_db = -150;
    meta.muted = true;
    bank.upsert_clip(PlaylistId(2), meta)?;
    bank.upsert_clip(PlaylistId(2), make_clip(6, 6, "新增", 2400, 300))?;

    let report = bank.diff(PlaylistId(1), PlaylistId(2))?;
    assert_eq!(report.added_count, 1);
    assert_eq!(report.removed_count, 1);
    assert_eq!(report.moved_count, 1);
    assert_eq!(report.trimmed_count, 1);
    assert_eq!(report.modified_count, 1);
    let kinds: Vec<(u64, ClipDiffKind)> = report
        .entries
        .iter()
        .map(|entry| (entry.clip_id.0, entry.kind))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (2, ClipDiffKind::Removed),
            (3, ClipDiffKind::Moved),
            (4, ClipDiffKind::Trimmed),
            (5, ClipDiffKind::Modified),
            (6, ClipDiffKind::Added),
        ]
    );
    Ok(())
}

#[test]
fn three_way_merge_conflict_detection() -> Result<(), PlaylistSpecError> {
    let mut bank = TrackPlaylistBank::new(TrackId(12), PlaylistId(1), "祖先")?;
    bank.upsert_clip(PlaylistId(1), make_clip(1, 1, "双方都改", 0, 400))?;
    bank.upsert_clip(PlaylistId(1), make_clip(2, 2, "改删冲突", 500, 300))?;
    bank.upsert_clip(PlaylistId(1), make_clip(3, 3, "无冲突更新", 1000, 200))?;
    bank.upsert_clip(PlaylistId(1), make_clip(4, 4, "对方删除", 1400, 200))?;

    bank.duplicate_playlist(PlaylistId(1), PlaylistId(2), "当前")?;
    bank.duplicate_playlist(PlaylistId(1), PlaylistId(3), "候选")?;

    bank.upsert_clip(PlaylistId(2), make_clip(1, 1, "双方都改", 120, 400))?;
    bank.upsert_clip(PlaylistId(3), make_clip(1, 1, "双方都改", 240, 400))?;

    bank.upsert_clip(PlaylistId(2), make_clip(2, 2, "改删冲突-我方改", 500, 350))?;
    bank.remove_clip(PlaylistId(3), ClipId(2))?;

    bank.upsert_clip(PlaylistId(3), make_clip(3, 3, "无冲突更新-对方", 1050, 200))?;
    bank.remove_clip(PlaylistId(3), ClipId(4))?;

    bank.upsert_clip(PlaylistId(2), make_clip(5, 5, "同名新增A", 2000, 200))?;
    bank.upsert_clip(PlaylistId(3), make_clip(5, 5, "同名新增B", 2000, 300))?;
    bank.upsert_clip(PlaylistId(3), make_clip(6, 6, "干净新增", 2600, 200))?;

    let analysis = bank.detect_merge_conflicts(PlaylistId(1), PlaylistId(2), PlaylistId(3))?;
    assert!(analysis.has_conflicts());
    assert_eq!(analysis.clean_additions.len(), 1);
    assert_eq!(analysis.clean_additions[0].clip_id, ClipId(6));
    assert_eq!(analysis.clean_removals, vec![ClipId(4)]);
    assert_eq!(analysis.clean_updates.len(), 1);
    assert_eq!(analysis.clean_updates[0].clip_id, ClipId(3));

    assert_eq!(analysis.conflicts.len(), 3);
    assert_eq!(analysis.conflicts[0].clip_id, ClipId(1));
    assert_eq!(
        analysis.conflicts[0].kind,
        ConflictKind::BothModifiedSameEntity
    );
    assert_eq!(
        analysis.conflicts[0].suggested_resolution,
        ConflictResolution::ForkNewBranch
    );
    assert_eq!(analysis.conflicts[1].clip_id, ClipId(2));
    assert_eq!(
        analysis.conflicts[1].kind,
        ConflictKind::ModifyDeleteConflict
    );
    assert_eq!(
        analysis.conflicts[1].suggested_resolution,
        ConflictResolution::KeepActive
    );
    assert_eq!(analysis.conflicts[2].clip_id, ClipId(5));
    assert_eq!(
        analysis.conflicts[2].kind,
        ConflictKind::BothAddedDifferentContent
    );
    Ok(())
}

#[test]
fn deterministic_json_round_trip_and_error_paths() -> Result<(), PlaylistSpecError> {
    let mut bank = TrackPlaylistBank::new(TrackId(42), PlaylistId(1), "主版本 \"A\"\\B\n换行")?;
    let mut clip = make_clip(99, 777, "鼓组\t轻音", 480, 960);
    clip.source_offset_ticks = 120;
    clip.gain_milli_db = -325;
    clip.muted = true;
    clip.locked = true;
    bank.upsert_clip(PlaylistId(1), clip)?;
    bank.duplicate_playlist(PlaylistId(1), PlaylistId(2), "快照-2")?;
    bank.set_pinned(PlaylistId(2), true)?;

    let json_first = bank.to_canonical_json();
    let decoded = TrackPlaylistBank::from_canonical_json(&json_first)?;
    assert_eq!(decoded, bank);
    let json_second = decoded.to_canonical_json();
    assert_eq!(json_first, json_second);

    let bad_version = json_first.replace("\"schema_version\":1", "\"schema_version\":99");
    let err = TrackPlaylistBank::from_canonical_json(&bad_version);
    assert_eq!(
        err,
        Err(PlaylistSpecError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1,
        })
    );

    let malformed = "{bad";
    assert!(matches!(
        TrackPlaylistBank::from_canonical_json(malformed),
        Err(PlaylistSpecError::JsonParse { .. })
    ));
    let trailing = format!("{} {{}}", json_first);
    assert!(matches!(
        TrackPlaylistBank::from_canonical_json(&trailing),
        Err(PlaylistSpecError::JsonParse { .. })
    ));
    Ok(())
}
