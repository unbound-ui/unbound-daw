use super::{
    MarkerFilter, MarkerId, MarkerKind, MarkerRegionError, NavTarget, RegionColorTag, RegionId,
    RehearsalMarker, SectionRegion, TimelineMarkerRegionNav,
};

#[test]
fn color_tags_have_distinct_ranks_and_chinese_labels() {
    let tags = RegionColorTag::all();
    assert_eq!(tags.len(), 8);
    for (idx, tag) in tags.iter().enumerate() {
        assert_eq!(usize::from(tag.sort_rank()), idx);
        assert!(!tag.label_zh().is_empty());
        assert!(tag.token_key().starts_with("region."));
    }
}

#[test]
fn marker_crud_and_hotkey_uniqueness() {
    let mut nav = TimelineMarkerRegionNav::new();
    let m1 = nav.add_marker(
        1_920,
        "前奏".to_string(),
        "吉他进场".to_string(),
        MarkerKind::Rehearsal,
        Some(1),
    );
    assert!(m1.is_ok());
    let id1 = match m1 {
        Ok(id) => id,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };

    let conflict = nav.add_marker(
        3_840,
        "主歌".to_string(),
        String::new(),
        MarkerKind::SectionBoundary,
        Some(1),
    );
    assert_eq!(conflict, Err(MarkerRegionError::HotkeySlotConflict(1)));

    let invalid_slot = nav.add_marker(
        3_840,
        "副歌".to_string(),
        String::new(),
        MarkerKind::Cue,
        Some(10),
    );
    assert_eq!(invalid_slot, Err(MarkerRegionError::InvalidHotkeySlot(10)));

    assert_eq!(nav.assign_hotkey(id1, Some(2)), Ok(()));
    assert_eq!(nav.marker_by_hotkey(1), None);
    assert_eq!(nav.marker_by_hotkey(2).map(|m| m.id), Some(id1));

    assert_eq!(nav.update_marker_tick(id1, 2_000), Ok(()));
    assert_eq!(nav.get_marker(id1).map(|m| m.tick), Some(2_000));
    assert_eq!(
        nav.rename_marker(id1, "前奏修正".to_string(), "双吉他".to_string()),
        Ok(())
    );

    assert_eq!(nav.set_marker_locked(id1, true), Ok(()));
    assert_eq!(
        nav.update_marker_tick(id1, 2_100),
        Err(MarkerRegionError::MarkerLocked(id1.0))
    );
    assert_eq!(
        nav.remove_marker(id1),
        Err(MarkerRegionError::MarkerLocked(id1.0))
    );

    assert_eq!(nav.set_marker_locked(id1, false), Ok(()));
    assert!(nav.remove_marker(id1).is_ok());
    assert_eq!(nav.get_marker(id1), None);
}

#[test]
fn marker_validation_errors_are_chinese() {
    let mut nav = TimelineMarkerRegionNav::new();
    let empty_err = nav.add_marker(0, "   ".to_string(), String::new(), MarkerKind::Cue, None);
    assert_eq!(empty_err, Err(MarkerRegionError::EmptyName));
    assert_eq!(MarkerRegionError::EmptyName.to_string(), "名称不能为空");

    let long_name = "记".repeat(129);
    let long_err = nav.add_marker(0, long_name, String::new(), MarkerKind::Cue, None);
    assert_eq!(long_err, Err(MarkerRegionError::NameTooLong { max: 128 }));

    let long_note = "注".repeat(513);
    let note_err = nav.add_marker(0, "测试".to_string(), long_note, MarkerKind::Cue, None);
    assert_eq!(note_err, Err(MarkerRegionError::NoteTooLong { max: 512 }));

    let dup_marker = RehearsalMarker {
        id: MarkerId(42),
        tick: 100,
        name: "重复".to_string(),
        note: String::new(),
        kind: MarkerKind::Custom,
        hotkey_slot: None,
        locked: false,
    };
    assert_eq!(nav.insert_marker(dup_marker.clone()), Ok(()));
    assert_eq!(
        nav.insert_marker(dup_marker),
        Err(MarkerRegionError::DuplicateMarkerId(42))
    );
    assert!(
        MarkerRegionError::DuplicateMarkerId(42)
            .to_string()
            .contains("排练记号编号已存在")
    );
}

#[test]
fn region_overlap_rejection_and_overlap_mode() {
    let mut strict = TimelineMarkerRegionNav::new();
    let r1 = strict.add_region(0, 1_000, "主歌".to_string(), RegionColorTag::Cobalt, false);
    assert!(r1.is_ok());
    let id1 = match r1 {
        Ok(id) => id,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };

    let overlap = strict.add_region(900, 1_800, "过渡".to_string(), RegionColorTag::Amber, false);
    assert_eq!(
        overlap,
        Err(MarkerRegionError::RegionOverlap {
            existing: id1.0,
            start: 900,
            end: 1_800,
        })
    );

    let adjacent = strict.add_region(
        1_000,
        2_000,
        "副歌".to_string(),
        RegionColorTag::Crimson,
        true,
    );
    assert!(adjacent.is_ok());

    let bad_range = strict.add_region(
        2_500,
        2_500,
        "零长".to_string(),
        RegionColorTag::Slate,
        false,
    );
    assert_eq!(
        bad_range,
        Err(MarkerRegionError::InvalidRegionRange {
            start: 2_500,
            end: 2_500,
        })
    );

    let mut loose = TimelineMarkerRegionNav::with_options(32, true);
    assert!(
        loose
            .add_region(0, 1_000, "A".to_string(), RegionColorTag::Emerald, false)
            .is_ok()
    );
    assert!(
        loose
            .add_region(500, 1_500, "B".to_string(), RegionColorTag::Violet, true)
            .is_ok()
    );
    assert_eq!(loose.region_at_tick(700).len(), 2);
    assert_eq!(loose.regions_by_color(RegionColorTag::Violet).len(), 1);
    assert_eq!(loose.regions_overlapping(1_200, 2_000).len(), 1);
}

#[test]
fn ripple_shift_respects_locks_and_checks_underflow() {
    let mut nav = TimelineMarkerRegionNav::new();
    let unlocked_m = nav
        .add_marker(
            2_000,
            "可移动记号".to_string(),
            String::new(),
            MarkerKind::Cue,
            None,
        )
        .ok();
    let locked_m = nav
        .add_marker(
            3_000,
            "锁定记号".to_string(),
            String::new(),
            MarkerKind::Cue,
            None,
        )
        .ok();
    let (Some(unlocked_m), Some(locked_m)) = (unlocked_m, locked_m) else {
        return assert!(false, "初始化记号失败");
    };
    assert_eq!(nav.set_marker_locked(locked_m, true), Ok(()));

    let r1 = nav
        .add_region(
            2_000,
            4_000,
            "主歌".to_string(),
            RegionColorTag::Cyan,
            false,
        )
        .ok();
    let Some(r1) = r1 else {
        return assert!(false, "初始化区间失败");
    };

    assert_eq!(nav.shift_after_tick(1_500, 500), Ok((1, 1)));
    assert_eq!(nav.get_marker(unlocked_m).map(|m| m.tick), Some(2_500));
    assert_eq!(nav.get_marker(locked_m).map(|m| m.tick), Some(3_000));
    assert_eq!(
        nav.get_region(r1).map(|r| (r.start_tick, r.end_tick)),
        Some((2_500, 4_500))
    );

    assert_eq!(
        nav.shift_after_tick(1_500, -3_000),
        Err(MarkerRegionError::TickUnderflow)
    );
    assert_eq!(nav.get_marker(unlocked_m).map(|m| m.tick), Some(2_500));
    assert_eq!(
        nav.get_region(r1).map(|r| (r.start_tick, r.end_tick)),
        Some((2_500, 4_500))
    );
}

#[test]
fn nav_history_back_forward_truncate_and_cap() {
    let mut nav = TimelineMarkerRegionNav::with_options(3, false);
    let m1 = nav
        .add_marker(
            100,
            "点一".to_string(),
            String::new(),
            MarkerKind::Rehearsal,
            Some(1),
        )
        .ok();
    let m2 = nav
        .add_marker(
            500,
            "点二".to_string(),
            String::new(),
            MarkerKind::Rehearsal,
            Some(2),
        )
        .ok();
    let r1 = nav
        .add_region(
            200,
            400,
            "区间一".to_string(),
            RegionColorTag::Magenta,
            true,
        )
        .ok();
    let (Some(m1), Some(m2), Some(r1)) = (m1, m2, r1) else {
        return assert!(false, "初始化失败");
    };

    assert_eq!(nav.nav_back(), Err(MarkerRegionError::EmptyHistoryBack));
    assert_eq!(
        nav.nav_forward(),
        Err(MarkerRegionError::EmptyHistoryForward)
    );

    let e1 = nav.jump_to_hotkey(1).ok();
    let e2 = nav.jump_to_region_start(r1).ok();
    let e3 = nav.jump_to_marker(m2).ok();
    assert_eq!(e1.as_ref().map(|e| e.target), Some(NavTarget::Marker(m1)));
    assert_eq!(
        e2.as_ref().map(|e| e.target),
        Some(NavTarget::RegionStart(r1))
    );
    assert_eq!(e3.as_ref().map(|e| e.target), Some(NavTarget::Marker(m2)));
    assert_eq!(nav.history_len(), 3);
    assert!(nav.can_go_back());
    assert!(!nav.can_go_forward());

    assert_eq!(nav.nav_back().map(|e| e.tick), Ok(200));
    assert!(nav.can_go_forward());
    assert_eq!(nav.jump_to_region_end(r1).map(|e| e.tick), Ok(400));
    assert!(!nav.can_go_forward());
    assert_eq!(nav.history_len(), 3);

    nav.record_nav_tick(999, "手动定位".to_string());
    assert_eq!(nav.history_len(), 3);
    assert_eq!(nav.current_nav().map(|e| e.tick), Some(999));

    nav.clear_history();
    assert_eq!(nav.history_len(), 0);
    assert_eq!(nav.current_nav(), None);
}

#[test]
fn prev_next_marker_filter_and_summary() {
    let mut nav = TimelineMarkerRegionNav::new();
    let _ = nav.add_marker(
        100,
        "开场鼓点".to_string(),
        "小军鼓".to_string(),
        MarkerKind::TempoHint,
        None,
    );
    let m2 = nav
        .add_marker(
            500,
            "主歌进入".to_string(),
            "人声轻入".to_string(),
            MarkerKind::Rehearsal,
            None,
        )
        .ok();
    let m3 = nav
        .add_marker(
            900,
            "副歌高潮".to_string(),
            "全乐队".to_string(),
            MarkerKind::Rehearsal,
            None,
        )
        .ok();
    let (Some(m2), Some(m3)) = (m2, m3) else {
        return assert!(false, "初始化记号失败");
    };
    assert_eq!(nav.set_marker_locked(m3, true), Ok(()));

    let _ = nav.insert_region(SectionRegion {
        id: RegionId(10),
        start_tick: 500,
        end_tick: 1_200,
        name: "主歌至副歌".to_string(),
        color_tag: RegionColorTag::Amber,
        loop_enabled: true,
        locked: true,
    });

    assert_eq!(
        nav.jump_next_marker(200).map(|e| e.target),
        Ok(NavTarget::Marker(m2))
    );
    assert_eq!(
        nav.jump_prev_marker(800).map(|e| e.target),
        Ok(NavTarget::Marker(m2))
    );
    assert_eq!(
        nav.jump_next_marker(900),
        Err(MarkerRegionError::MarkerNotFound(0))
    );

    let filtered = nav.filter_markers(&MarkerFilter {
        kind: Some(MarkerKind::Rehearsal),
        text: Some("人声".to_string()),
        include_locked: false,
    });
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, m2);

    let summary = nav.summary();
    assert_eq!(summary.marker_count, 3);
    assert_eq!(summary.locked_marker_count, 1);
    assert_eq!(summary.region_count, 1);
    assert_eq!(summary.locked_region_count, 1);
    assert_eq!(summary.looped_region_count, 1);
    assert_eq!(summary.total_region_ticks, 700);
    assert_eq!(summary.first_tick, Some(100));
    assert_eq!(summary.last_tick, Some(1_200));
    assert_eq!(
        summary.color_counts.get(&RegionColorTag::Amber).copied(),
        Some(1)
    );
    assert_eq!(nav.schema_version(), 1);
}
