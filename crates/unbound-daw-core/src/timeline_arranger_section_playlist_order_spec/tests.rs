use super::*;

fn build_demo_engine() -> Result<ArrangerOrderEngine, ArrangerPlaylistError> {
    let mut engine = ArrangerOrderEngine::new();
    engine.register_section(SectionBlock::new(
        "sec_intro",
        "前奏",
        SectionKind::Intro,
        TickRange::new(0, 3840)?,
    )?)?;
    engine.register_section(SectionBlock::new(
        "sec_verse",
        "主歌",
        SectionKind::Verse,
        TickRange::new(3840, 11520)?,
    )?)?;
    engine.register_section(SectionBlock::new(
        "sec_chorus",
        "副歌",
        SectionKind::Chorus,
        TickRange::new(11520, 19200)?,
    )?)?;
    engine.register_section(SectionBlock::new(
        "sec_outro",
        "尾奏",
        SectionKind::Outro,
        TickRange::new(19200, 23040)?,
    )?)?;
    engine.create_playlist("pl_main", "正式编曲链", true)?;
    Ok(engine)
}

#[test]
fn test_non_destructive_reorder_and_flatten() -> Result<(), ArrangerPlaylistError> {
    let mut engine = build_demo_engine()?;
    engine.append_entry("pl_main", PlaylistEntry::new("e1", "sec_intro", 1)?)?;
    engine.append_entry("pl_main", PlaylistEntry::new("e2", "sec_chorus", 2)?)?;
    engine.append_entry("pl_main", PlaylistEntry::new("e3", "sec_verse", 1)?)?;
    engine.append_entry("pl_main", PlaylistEntry::new("e4", "sec_outro", 1)?)?;

    let opts = FlattenOptions::default();
    let expanded = engine.flatten_playlist("pl_main", &opts)?;
    assert_eq!(expanded.active_segment_count(), 5);
    assert_eq!(expanded.total_ticks, 3840 + 7680 * 2 + 7680 + 3840);
    assert!(expanded.verify_checksum().is_ok());

    let intro_src = engine.sections().get("sec_intro").ok_or_else(|| {
        ArrangerPlaylistError::SectionNotFound {
            section_id: "sec_intro".to_string(),
        }
    })?;
    assert_eq!(intro_src.range, TickRange::new(0, 3840)?);

    let pos = expanded.map_expanded_tick_to_source(4000);
    assert!(pos.is_some());
    if let Some(p) = pos {
        assert_eq!(p.section_id, "sec_chorus");
        assert_eq!(p.iteration_index, 0);
        assert_eq!(p.source_tick, 11520 + 160);
    }

    let back = expanded.map_source_tick_to_expanded(11680);
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].expanded_tick, 4000);
    assert_eq!(back[1].expanded_tick, 4000 + 7680);
    assert!(expanded.summary_zh().contains("正式编曲链"));
    Ok(())
}

#[test]
fn test_crossfade_overlap_clamping() -> Result<(), ArrangerPlaylistError> {
    let mut engine = build_demo_engine()?;
    engine.append_entry("pl_main", PlaylistEntry::new("e1", "sec_intro", 1)?)?;
    let mut chorus = PlaylistEntry::new("e2", "sec_chorus", 1)?;
    chorus.boundary_mode = BoundaryMode::Crossfade;
    chorus.crossfade_ticks = 9999;
    engine.append_entry("pl_main", chorus)?;

    let opts = FlattenOptions {
        strategy: FlattenStrategy::PreserveCrossfadeOverlap,
        ..FlattenOptions::default()
    };
    let expanded = engine.flatten_playlist("pl_main", &opts)?;
    assert_eq!(expanded.crossfades.len(), 1);
    assert_eq!(expanded.crossfades[0].range.len(), 1920);
    assert_eq!(expanded.crossfades[0].clamped_from_ticks, 9999);
    assert_eq!(expanded.total_ticks, 3840 + 7680 - 1920);
    Ok(())
}

#[test]
fn test_jump_trace_and_cycle_guard() -> Result<(), ArrangerPlaylistError> {
    let mut engine = build_demo_engine()?;
    engine.append_entry("pl_main", PlaylistEntry::new("e1", "sec_verse", 1)?)?;
    engine.append_entry("pl_main", PlaylistEntry::new("e2", "sec_chorus", 1)?)?;
    engine.append_entry("pl_main", PlaylistEntry::new("e3", "sec_outro", 1)?)?;
    engine.set_entry_jump_target("pl_main", "e2", Some("e1".to_string()), 1)?;

    let expanded = engine.flatten_playlist("pl_main", &FlattenOptions::default())?;
    assert_eq!(expanded.jump_trace.len(), 1);
    assert_eq!(expanded.active_segment_count(), 5);
    assert_eq!(expanded.segments[0].section_id, "sec_verse");
    assert_eq!(expanded.segments[1].section_id, "sec_chorus");
    assert_eq!(expanded.segments[2].section_id, "sec_verse");
    assert_eq!(expanded.segments[3].section_id, "sec_chorus");
    assert_eq!(expanded.segments[4].section_id, "sec_outro");

    let mut tight_opts = FlattenOptions::default();
    tight_opts.max_expanded_segments = 3;
    let err = engine.flatten_playlist("pl_main", &tight_opts);
    assert!(matches!(
        err,
        Err(ArrangerPlaylistError::MaxExpandedSegmentsExceeded { limit: 3 })
    ));
    Ok(())
}

#[test]
fn test_split_merge_and_lock_guards() -> Result<(), ArrangerPlaylistError> {
    let mut engine = build_demo_engine()?;
    engine.split_section_at_tick("sec_verse", 7680, "sec_verse_b", "主歌下半")?;
    assert_eq!(engine.sections().len(), 5);
    engine.merge_adjacent_sections("sec_verse", "sec_verse_b")?;
    assert_eq!(engine.sections().len(), 4);

    engine.set_section_locked("sec_intro", true)?;
    let err = engine.remove_section("sec_intro");
    assert!(matches!(
        err,
        Err(ArrangerPlaylistError::SectionLocked { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("锁定"));
    }

    engine.append_entry("pl_main", PlaylistEntry::new("e1", "sec_verse", 1)?)?;
    let ref_err = engine.remove_section("sec_verse");
    assert!(matches!(
        ref_err,
        Err(ArrangerPlaylistError::SectionReferencedByPlaylist { .. })
    ));
    Ok(())
}

#[test]
fn test_undo_redo_and_snapshot_integrity() -> Result<(), ArrangerPlaylistError> {
    let mut engine = build_demo_engine()?;
    engine.append_entry("pl_main", PlaylistEntry::new("e1", "sec_intro", 1)?)?;
    let rev_before = engine.revision();
    let snap = engine.export_snapshot();

    engine.append_entry("pl_main", PlaylistEntry::new("e2", "sec_chorus", 1)?)?;
    assert_eq!(engine.revision(), rev_before + 1);
    assert_eq!(engine.undo()?, rev_before);
    assert_eq!(engine.redo()?, rev_before + 1);

    let mut tampered = snap.clone();
    tampered.checksum = tampered.checksum.wrapping_add(1);
    let err = engine.restore_snapshot(&tampered, None);
    assert!(matches!(
        err,
        Err(ArrangerPlaylistError::ChecksumMismatch { .. })
    ));

    let conflict = engine.restore_snapshot(&snap, Some(999));
    assert!(matches!(
        conflict,
        Err(ArrangerPlaylistError::RevisionConflict { .. })
    ));

    engine.restore_snapshot(&snap, Some(rev_before + 1))?;
    assert_eq!(
        engine.playlists().get("pl_main").map(|p| p.entries.len()),
        Some(1)
    );
    Ok(())
}

#[test]
fn test_diff_and_audit_report() -> Result<(), ArrangerPlaylistError> {
    let mut engine = build_demo_engine()?;
    engine.append_entry("pl_main", PlaylistEntry::new("e1", "sec_intro", 1)?)?;
    engine.append_entry("pl_main", PlaylistEntry::new("e2", "sec_verse", 1)?)?;
    let before = engine.flatten_playlist("pl_main", &FlattenOptions::default())?;

    engine.reorder_entries_by_ids("pl_main", &["e2".to_string(), "e1".to_string()])?;
    let after = engine.flatten_playlist("pl_main", &FlattenOptions::default())?;

    let diff = diff_expanded_timelines(&before, &after);
    assert!(!diff.is_identical());
    assert_eq!(diff.reordered_segments, 2);
    assert_eq!(diff.delta_total_ticks, 0);

    let audit = engine.audit_engine();
    assert!(audit.is_clean());
    assert_eq!(audit.compliance_score_bps, 10_000);
    Ok(())
}

#[test]
fn test_validation_and_chinese_errors() -> Result<(), ArrangerPlaylistError> {
    let bad_range = TickRange::new(100, 100);
    assert!(bad_range.is_err());
    if let Err(e) = bad_range {
        assert!(e.to_string().contains("无效的刻度范围"));
    }

    let bad_repeat = PlaylistEntry::new("e1", "sec_intro", 0);
    assert!(bad_repeat.is_err());
    if let Err(e) = bad_repeat {
        assert!(e.to_string().contains("重复次数"));
    }

    let mut engine = build_demo_engine()?;
    let overlap = SectionBlock::new(
        "sec_bad",
        "重叠段落",
        SectionKind::Bridge,
        TickRange::new(1000, 5000)?,
    )?;
    let err = engine.register_section(overlap);
    assert!(matches!(
        err,
        Err(ArrangerPlaylistError::SectionOverlap { .. })
    ));
    Ok(())
}
