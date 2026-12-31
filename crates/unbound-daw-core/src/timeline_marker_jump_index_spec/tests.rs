use super::{
    BarQuantizeMode, DEFAULT_PPQ, MarkerId, MarkerIndexError, MarkerIssueKind,
    MarkerPlaylistVersionId, MarkerTrackId, TIMELINE_MARKER_JUMP_INDEX_SCHEMA_V1, TimeGridSpec,
    TimelineMarkerJumpIndex, TimelineMarkerKind, TimelineMarkerRecord, normalize_marker_name,
};

fn make_record(
    id: u64,
    kind: TimelineMarkerKind,
    name: &str,
    position_tick: u64,
    end_tick: Option<u64>,
) -> TimelineMarkerRecord {
    TimelineMarkerRecord {
        id: MarkerId(id),
        kind,
        name: name.to_string(),
        position_tick,
        end_tick,
        version_id: Some(MarkerPlaylistVersionId(1)),
        track_id: Some(MarkerTrackId(7)),
    }
}

#[test]
fn grid_and_bar_quantization() -> Result<(), String> {
    let grid = TimeGridSpec::new(DEFAULT_PPQ, 4).map_err(|e| e.to_string())?;
    assert_eq!(grid.ticks_per_bar().map_err(|e| e.to_string())?, 3840);
    assert_eq!(grid.bar_index_zero_based(0).map_err(|e| e.to_string())?, 0);
    assert_eq!(
        grid.bar_index_zero_based(3840).map_err(|e| e.to_string())?,
        1
    );
    assert_eq!(
        grid.quantize_tick(3840, BarQuantizeMode::Nearest)
            .map_err(|e| e.to_string())?,
        3840
    );
    assert_eq!(
        grid.quantize_tick(1000, BarQuantizeMode::Floor)
            .map_err(|e| e.to_string())?,
        0
    );
    assert_eq!(
        grid.quantize_tick(1000, BarQuantizeMode::Ceil)
            .map_err(|e| e.to_string())?,
        3840
    );
    assert_eq!(
        grid.quantize_tick(1919, BarQuantizeMode::Nearest)
            .map_err(|e| e.to_string())?,
        0
    );
    assert_eq!(
        grid.quantize_tick(1920, BarQuantizeMode::Nearest)
            .map_err(|e| e.to_string())?,
        3840
    );
    assert_eq!(
        grid.quantize_tick(2000, BarQuantizeMode::Nearest)
            .map_err(|e| e.to_string())?,
        3840
    );
    assert_eq!(BarQuantizeMode::Floor.label_zh(), "向下对齐小节");
    assert_eq!(BarQuantizeMode::Ceil.label_zh(), "向上对齐小节");
    assert_eq!(BarQuantizeMode::Nearest.label_zh(), "就近对齐小节");
    assert_eq!(
        TimeGridSpec::new(0, 4),
        Err(MarkerIndexError::InvalidTimeGrid)
    );
    Ok(())
}

#[test]
fn ordered_insert_jump_and_nearest() -> Result<(), String> {
    let grid = TimeGridSpec::new(DEFAULT_PPQ, 4).map_err(|e| e.to_string())?;
    let mut index = TimelineMarkerJumpIndex::new(38_400, grid).map_err(|e| e.to_string())?;
    assert!(index.is_empty());
    assert_eq!(index.timeline_end_tick(), 38_400);
    assert_eq!(index.grid(), grid);

    index
        .insert(make_record(
            2,
            TimelineMarkerKind::RehearsalMark,
            "A",
            7680,
            None,
        ))
        .map_err(|e| e.to_string())?;
    index
        .insert(make_record(1, TimelineMarkerKind::Section, "前奏", 0, None))
        .map_err(|e| e.to_string())?;
    index
        .insert(make_record(
            3,
            TimelineMarkerKind::LoopAnchor,
            "副歌循环",
            15_360,
            Some(23_040),
        ))
        .map_err(|e| e.to_string())?;
    index
        .insert(make_record(
            4,
            TimelineMarkerKind::Section,
            "尾声",
            30_720,
            None,
        ))
        .map_err(|e| e.to_string())?;

    assert_eq!(index.len(), 4);
    assert_eq!(
        index.get(MarkerId(1)).map(|r| r.name.as_str()),
        Some("前奏")
    );
    assert_eq!(index.get_by_name("  a ").map(|r| r.id), Some(MarkerId(2)));

    let ordered_ids: Vec<MarkerId> = index.ordered_markers().into_iter().map(|r| r.id).collect();
    assert_eq!(
        ordered_ids,
        vec![MarkerId(1), MarkerId(2), MarkerId(3), MarkerId(4)]
    );

    assert_eq!(index.jump_next(0).map(|r| r.id), Some(MarkerId(2)));
    assert_eq!(index.jump_next(7680).map(|r| r.id), Some(MarkerId(3)));
    assert_eq!(index.jump_next(30_720), None);

    assert_eq!(index.jump_prev(30_720).map(|r| r.id), Some(MarkerId(3)));
    assert_eq!(index.jump_prev(7680).map(|r| r.id), Some(MarkerId(1)));
    assert_eq!(index.jump_prev(0), None);

    assert_eq!(
        index
            .jump_next_by_kind(0, TimelineMarkerKind::Section)
            .map(|r| r.id),
        Some(MarkerId(4))
    );
    assert_eq!(
        index
            .jump_prev_by_kind(30_720, TimelineMarkerKind::LoopAnchor)
            .map(|r| r.id),
        Some(MarkerId(3))
    );
    assert_eq!(
        index.jump_next_by_kind(15_360, TimelineMarkerKind::LoopAnchor),
        None
    );

    assert_eq!(index.jump_nearest(1000).map(|r| r.id), Some(MarkerId(1)));
    assert_eq!(index.jump_nearest(7000).map(|r| r.id), Some(MarkerId(2)));
    assert_eq!(index.jump_nearest(38_000).map(|r| r.id), Some(MarkerId(4)));

    let range_ids: Vec<MarkerId> = index
        .range_query(7680, 15_360)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(range_ids, vec![MarkerId(2), MarkerId(3)]);

    assert_eq!(
        index.range_query(20_000, 10_000),
        Err(MarkerIndexError::InvalidTickRange {
            start_tick: 20_000,
            end_tick: 10_000
        })
    );

    let removed = index.remove(MarkerId(2)).map_err(|e| e.to_string())?;
    assert_eq!(removed.id, MarkerId(2));
    assert_eq!(index.len(), 3);
    assert_eq!(index.get_by_name("A"), None);
    assert_eq!(
        index.remove(MarkerId(99)),
        Err(MarkerIndexError::MarkerNotFound(MarkerId(99)))
    );
    Ok(())
}

#[test]
fn quantize_marker_and_error_checks() -> Result<(), String> {
    let grid = TimeGridSpec::new(DEFAULT_PPQ, 4).map_err(|e| e.to_string())?;
    let mut index = TimelineMarkerJumpIndex::new(10_000, grid).map_err(|e| e.to_string())?;
    index
        .insert(make_record(
            10,
            TimelineMarkerKind::Section,
            "主歌",
            2500,
            None,
        ))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        index
            .quantize_marker_to_bar(MarkerId(10), BarQuantizeMode::Nearest)
            .map_err(|e| e.to_string())?,
        3840
    );
    assert_eq!(index.get(MarkerId(10)).map(|r| r.position_tick), Some(3840));
    assert_eq!(
        index.quantize_position(9000, BarQuantizeMode::Ceil),
        Err(MarkerIndexError::PositionOutOfBounds {
            tick: 11_520,
            timeline_end_tick: 10_000
        })
    );
    assert_eq!(
        index.insert(make_record(
            11,
            TimelineMarkerKind::Section,
            "主歌",
            4000,
            None
        )),
        Err(MarkerIndexError::DuplicateMarkerName {
            normalized_name: "主歌".to_string(),
            existing_id: MarkerId(10)
        })
    );
    assert_eq!(
        index.insert(make_record(
            12,
            TimelineMarkerKind::Section,
            "   ",
            100,
            None
        )),
        Err(MarkerIndexError::EmptyName)
    );
    assert_eq!(
        index.insert(make_record(
            13,
            TimelineMarkerKind::LoopAnchor,
            "无效循环",
            4000,
            Some(4000)
        )),
        Err(MarkerIndexError::InvalidRangeLength)
    );
    assert_eq!(
        index.insert(make_record(
            14,
            TimelineMarkerKind::Section,
            "越界段落",
            10_001,
            None
        )),
        Err(MarkerIndexError::PositionOutOfBounds {
            tick: 10_001,
            timeline_end_tick: 10_000
        })
    );
    assert_eq!(
        index.insert(make_record(
            10,
            TimelineMarkerKind::Section,
            "重复编号",
            500,
            None
        )),
        Err(MarkerIndexError::DuplicateMarkerId(MarkerId(10)))
    );
    let long_name = "段".repeat(129);
    assert_eq!(
        index.insert(make_record(
            15,
            TimelineMarkerKind::Section,
            &long_name,
            500,
            None
        )),
        Err(MarkerIndexError::NameTooLong {
            max_chars: 128,
            actual_chars: 129
        })
    );
    assert_eq!(
        TimelineMarkerJumpIndex::new(0, grid),
        Err(MarkerIndexError::InvalidTimelineLength)
    );
    assert_eq!(TimelineMarkerKind::Section.label_zh(), "段落");
    assert_eq!(TimelineMarkerKind::RehearsalMark.label_zh(), "排练记号");
    assert_eq!(TimelineMarkerKind::LoopAnchor.label_zh(), "循环锚点");
    assert_eq!(MarkerIssueKind::NameConflict.label_zh(), "命名冲突");
    assert_eq!(MarkerIssueKind::OutOfBounds.label_zh(), "位置越界");
    assert_eq!(MarkerIssueKind::InvalidLoopSpan.label_zh(), "循环区间无效");
    assert!(MarkerIndexError::EmptyName.to_string().contains("不能为空"));
    assert!(
        MarkerIndexError::InvalidTimelineLength
            .to_string()
            .contains("大于零")
    );
    assert!(MarkerIndexError::TickOverflow.to_string().contains("溢出"));
    Ok(())
}

#[test]
fn fnv1a_digest_determinism_and_audit_report() -> Result<(), String> {
    let grid = TimeGridSpec::new(DEFAULT_PPQ, 4).map_err(|e| e.to_string())?;
    let mut idx_a = TimelineMarkerJumpIndex::new(20_000, grid).map_err(|e| e.to_string())?;
    let mut idx_b = TimelineMarkerJumpIndex::new(20_000, grid).map_err(|e| e.to_string())?;

    let r1 = make_record(1, TimelineMarkerKind::Section, "Intro", 0, None);
    let r2 = make_record(2, TimelineMarkerKind::RehearsalMark, "Verse A", 3840, None);
    let r3 = make_record(
        3,
        TimelineMarkerKind::LoopAnchor,
        "Chorus",
        7680,
        Some(15_360),
    );

    idx_a.insert(r1.clone()).map_err(|e| e.to_string())?;
    idx_a.insert(r2.clone()).map_err(|e| e.to_string())?;
    idx_a.insert(r3.clone()).map_err(|e| e.to_string())?;

    idx_b.insert(r3.clone()).map_err(|e| e.to_string())?;
    idx_b.insert(r1.clone()).map_err(|e| e.to_string())?;
    idx_b.insert(r2.clone()).map_err(|e| e.to_string())?;

    assert_eq!(
        TIMELINE_MARKER_JUMP_INDEX_SCHEMA_V1,
        "timeline_marker_jump_index_v1"
    );
    assert_eq!(idx_a.digest_fnv1a64(), idx_b.digest_fnv1a64());
    assert_eq!(idx_a.digest_hex(), idx_b.digest_hex());
    assert_eq!(idx_a.digest_hex().len(), 16);

    idx_b
        .insert(make_record(
            4,
            TimelineMarkerKind::Section,
            "Bridge",
            16_000,
            None,
        ))
        .map_err(|e| e.to_string())?;
    assert_ne!(idx_a.digest_fnv1a64(), idx_b.digest_fnv1a64());

    assert_eq!(normalize_marker_name("  Chorus   Part A "), "chorus part a");

    let audit_records = vec![
        make_record(1, TimelineMarkerKind::Section, "Verse", 0, None),
        make_record(2, TimelineMarkerKind::Section, " verse ", 3840, None),
        make_record(
            3,
            TimelineMarkerKind::LoopAnchor,
            "BadLoop",
            5000,
            Some(4000),
        ),
        make_record(4, TimelineMarkerKind::Section, "FarEnd", 25_000, None),
    ];
    let report = TimelineMarkerJumpIndex::audit_records(20_000, &audit_records);
    assert_eq!(report.issue_count, 3);
    assert_eq!(report.digest_hex.len(), 16);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == MarkerIssueKind::NameConflict)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == MarkerIssueKind::InvalidLoopSpan)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == MarkerIssueKind::OutOfBounds)
    );
    Ok(())
}
