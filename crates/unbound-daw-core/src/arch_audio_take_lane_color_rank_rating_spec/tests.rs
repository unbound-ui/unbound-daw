use std::collections::{BTreeMap, BTreeSet};

use super::{
    ColorAssignmentPolicy, ColorRgb, PaletteTheme, QualityFlag, RankTier, RankWeights, SortKey,
    SortSpecification, StarRating, TakeColorToken, TakeFilterCriteria, TakeGroupId, TakeLaneId,
    TakeLaneRankRegistry, TakeLaneRecord, TakeLaneSpecError, TakeMetrics, TieBreaker, TrackId,
    assign_lane_color, audit_group_colors, diff_snapshots, evaluate_take_score,
};

fn build_take(
    id: u64,
    group_id: u64,
    take_number: u32,
    label: &str,
    rating: StarRating,
    flags: &[QualityFlag],
) -> Result<TakeLaneRecord, TakeLaneSpecError> {
    let mut flag_set = BTreeSet::new();
    for flag in flags {
        flag_set.insert(*flag);
    }
    Ok(TakeLaneRecord {
        id: TakeLaneId::try_new(id)?,
        group_id: TakeGroupId::try_new(group_id)?,
        track_id: TrackId::try_new(1)?,
        take_number,
        label: label.to_string(),
        recorded_order: u64::from(take_number),
        updated_at_epoch_ms: 1_700_000_000_000 + id * 1000,
        rating,
        flags: flag_set,
        color: TakeColorToken::SemanticIndex((take_number % 12) as u8),
        metrics: TakeMetrics::neutral_default(),
        tags: BTreeSet::new(),
        revision: 0,
    })
}

#[test]
fn validates_identifiers_star_rating_and_metrics_with_chinese_errors()
-> Result<(), TakeLaneSpecError> {
    let id_err = TakeLaneId::try_new(0);
    assert!(id_err.is_err());
    if let Err(err) = id_err {
        assert!(err.message_zh().contains("大于零"));
    }

    let rating_err = StarRating::try_from_u8(6);
    assert!(rating_err.is_err());
    if let Err(err) = rating_err {
        assert!(err.message_zh().contains("星级评分"));
    }

    let hex_err = ColorRgb::parse_hex("ZZZZZZ");
    assert!(hex_err.is_err());
    if let Err(err) = hex_err {
        assert!(err.message_zh().contains("十六进制色彩"));
    }

    let parsed = ColorRgb::parse_hex("#38bdf8")?;
    assert_eq!(parsed.to_hex(), "#38BDF8");

    let mut bad_metrics = TakeMetrics::neutral_default();
    bad_metrics.rms_dbfs_milli = -1_000;
    bad_metrics.peak_dbfs_milli = -6_000;
    let metrics_err = bad_metrics.validate();
    assert!(metrics_err.is_err());
    if let Err(err) = metrics_err {
        assert!(err.message_zh().contains("均方根"));
    }

    let mut bad_filter = TakeFilterCriteria::allow_all();
    bad_filter.min_rating = StarRating::Four;
    bad_filter.max_rating = StarRating::Two;
    let filter_err = bad_filter.validate();
    assert!(filter_err.is_err());
    if let Err(err) = filter_err {
        assert!(err.message_zh().contains("评分筛选区间"));
    }

    Ok(())
}

#[test]
fn all_four_themes_have_distinct_swatches_and_strong_contrast() -> Result<(), TakeLaneSpecError> {
    let themes = PaletteTheme::all();
    for theme in themes {
        let bg = theme.canvas_background();
        let swatches = theme.swatches();
        let mut unique = BTreeSet::new();
        for color in swatches {
            assert!(unique.insert(color));
            assert!(color.contrast_ratio_milli(bg) >= 3000);
        }
        assert_eq!(unique.len(), 12);
    }

    let invalid = PaletteTheme::DarkStudio.swatch(12);
    assert!(matches!(
        invalid,
        Err(TakeLaneSpecError::InvalidPaletteIndex {
            index: 12,
            limit: 12
        })
    ));

    let low = PaletteTheme::DarkStudio.rating_swatch(StarRating::One);
    let high = PaletteTheme::DarkStudio.rating_swatch(StarRating::Five);
    assert_ne!(low, high);
    Ok(())
}

#[test]
fn color_assignment_policies_and_harmony_audit() -> Result<(), TakeLaneSpecError> {
    let rec = build_take(1, 10, 1, "主唱第一轨", StarRating::Five, &[])?;

    let seq = assign_lane_color(
        &rec,
        PaletteTheme::DarkStudio,
        ColorAssignmentPolicy::SequentialCycle,
        &[],
        3,
    )?;
    assert_eq!(
        seq.resolve_rgb(PaletteTheme::DarkStudio),
        PaletteTheme::DarkStudio.swatch(3)?
    );

    let stable_a = assign_lane_color(
        &rec,
        PaletteTheme::WarmAnalog,
        ColorAssignmentPolicy::HashStable,
        &[],
        0,
    )?;
    let stable_b = assign_lane_color(
        &rec,
        PaletteTheme::WarmAnalog,
        ColorAssignmentPolicy::HashStable,
        &[],
        9,
    )?;
    assert_eq!(stable_a, stable_b);

    let seed_color = PaletteTheme::DarkStudio.swatch(0)?;
    let opt = assign_lane_color(
        &rec,
        PaletteTheme::DarkStudio,
        ColorAssignmentPolicy::ContrastOptimized,
        &[seed_color],
        0,
    )?;
    assert_ne!(opt.resolve_rgb(PaletteTheme::DarkStudio), seed_color);

    let heat = assign_lane_color(
        &rec,
        PaletteTheme::HighContrast,
        ColorAssignmentPolicy::RatingHeatMapped,
        &[],
        0,
    )?;
    assert_eq!(
        heat.resolve_rgb(PaletteTheme::HighContrast),
        PaletteTheme::HighContrast.rating_swatch(StarRating::Five)
    );

    let manual_err = assign_lane_color(
        &rec,
        PaletteTheme::DarkStudio,
        ColorAssignmentPolicy::ManualOnly,
        &[],
        0,
    );
    assert!(matches!(
        manual_err,
        Err(TakeLaneSpecError::ManualColorMissing { take_id: 1 })
    ));

    let mut lane_a = build_take(1, 10, 1, "碰撞A", StarRating::Three, &[])?;
    let mut lane_b = build_take(2, 10, 2, "碰撞B", StarRating::Three, &[])?;
    lane_a.color = TakeColorToken::CustomRgb(ColorRgb::new(16, 24, 44));
    lane_b.color = TakeColorToken::CustomRgb(ColorRgb::new(18, 25, 45));
    let report = audit_group_colors(&[lane_a, lane_b], PaletteTheme::DarkStudio, 3000, 95);
    assert_eq!(report.low_contrast_count, 2);
    assert_eq!(report.adjacent_collision_count, 1);
    assert_eq!(report.issues.len(), 3);
    Ok(())
}

#[test]
fn score_breakdown_and_tier_classification_reflect_penalties() -> Result<(), TakeLaneSpecError> {
    let weights = RankWeights::studio_default();

    let clean = build_take(
        1,
        20,
        1,
        "无瑕疵主唱",
        StarRating::Five,
        &[
            QualityFlag::Favorite,
            QualityFlag::Pinned,
            QualityFlag::CompleteTake,
        ],
    )?;
    let clean_score = evaluate_take_score(&clean, &weights)?;
    assert_eq!(clean_score.tier, RankTier::S);
    assert_eq!(clean_score.technical_penalty, 0);

    let mut clipped = build_take(
        2,
        20,
        2,
        "削波录音",
        StarRating::Five,
        &[QualityFlag::HasClipping],
    )?;
    clipped.metrics.clip_count = 10;
    clipped.metrics.timing_offset_ms = 20;
    clipped.metrics.pitch_deviation_cents = 10;
    let clipped_score = evaluate_take_score(&clipped, &weights)?;
    assert!(clipped_score.total_score < clean_score.total_score);
    assert_eq!(clipped_score.technical_penalty, 3600 + 500 + 150);

    let archived = build_take(
        3,
        20,
        3,
        "归档轨",
        StarRating::Five,
        &[QualityFlag::Archived],
    )?;
    let archived_score = evaluate_take_score(&archived, &weights)?;
    assert_eq!(archived_score.tier, RankTier::D);
    Ok(())
}

#[test]
fn multi_key_sorting_filtering_and_comp_suggestion() -> Result<(), TakeLaneSpecError> {
    let mut reg = TakeLaneRankRegistry::new(
        PaletteTheme::DarkStudio,
        ColorAssignmentPolicy::ContrastOptimized,
        RankWeights::studio_default(),
    )?;
    let gid = TakeGroupId::try_new(100)?;

    let mut t1 = build_take(1, 100, 1, "Take 1", StarRating::Three, &[])?;
    t1.tags.insert("主歌".to_string());
    let mut t2 = build_take(
        2,
        100,
        2,
        "Take 2",
        StarRating::Five,
        &[QualityFlag::Favorite, QualityFlag::CompleteTake],
    )?;
    t2.tags.insert("副歌".to_string());
    let mut t3 = build_take(3, 100, 3, "Take 3", StarRating::Two, &[QualityFlag::Pinned])?;
    t3.tags.insert("副歌".to_string());
    let mut t4 = build_take(
        4,
        100,
        4,
        "Take 4",
        StarRating::Five,
        &[QualityFlag::Archived],
    )?;
    t4.tags.insert("副歌".to_string());

    reg.register_take(t1)?;
    reg.register_take(t2)?;
    reg.register_take(t3)?;
    reg.register_take(t4)?;

    let sort_comp = SortSpecification::recommended_comping();
    let ranked = reg.rank_and_sort_group(gid, &TakeFilterCriteria::allow_all(), &sort_comp)?;
    assert_eq!(ranked.len(), 4);
    assert_eq!(ranked[0].record.id.get(), 3);
    assert_eq!(ranked[1].record.id.get(), 2);
    assert_eq!(ranked[2].record.id.get(), 1);
    assert_eq!(ranked[3].record.id.get(), 4);

    let suggested = reg.suggest_comp_primary_take(gid)?;
    assert!(suggested.is_some());
    if let Some(entry) = suggested {
        assert_eq!(entry.record.id.get(), 3);
    }

    let mut filter = TakeFilterCriteria::allow_all();
    filter.min_rating = StarRating::Three;
    filter.include_archived = false;
    filter.required_tags.insert("副歌".to_string());
    let filtered = reg.rank_and_sort_group(gid, &filter, &SortSpecification::by_star_rating())?;
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].record.id.get(), 2);

    let by_num = SortSpecification {
        primary: SortKey::TakeNumberDesc,
        secondary: None,
        tertiary: None,
        pinned_first: false,
        archived_last: false,
        tie_breaker: TieBreaker::TakeIdAsc,
    };
    let desc_num = reg.rank_and_sort_group(gid, &TakeFilterCriteria::allow_all(), &by_num)?;
    assert_eq!(desc_num[0].record.take_number, 4);
    assert_eq!(desc_num[3].record.take_number, 1);
    Ok(())
}

#[test]
fn registry_locking_undo_redo_optimistic_lock_and_snapshot_diff() -> Result<(), TakeLaneSpecError> {
    let mut reg = TakeLaneRankRegistry::new(
        PaletteTheme::WarmAnalog,
        ColorAssignmentPolicy::SequentialCycle,
        RankWeights::studio_default(),
    )?;
    let gid = TakeGroupId::try_new(7)?;
    let t1 = build_take(11, 7, 1, "吉他左", StarRating::Three, &[])?;
    let t2 = build_take(12, 7, 2, "吉他右", StarRating::Four, &[])?;
    reg.register_take(t1)?;
    reg.register_take(t2)?;

    let before = reg.snapshot();
    before.verify()?;

    let dup_num = build_take(13, 7, 1, "重复序号", StarRating::Two, &[])?;
    assert!(matches!(
        reg.register_take(dup_num),
        Err(TakeLaneSpecError::DuplicateTakeNumberInGroup {
            group_id: 7,
            take_number: 1
        })
    ));

    let cur_rev = reg.revision();
    let conflict = reg.set_rating(
        TakeLaneId::try_new(11)?,
        StarRating::Five,
        Some(cur_rev + 9),
        100,
    );
    assert!(matches!(
        conflict,
        Err(TakeLaneSpecError::RevisionConflict { .. })
    ));

    reg.set_rating(
        TakeLaneId::try_new(11)?,
        StarRating::Five,
        Some(cur_rev),
        100,
    )?;
    reg.set_manual_color(TakeLaneId::try_new(12)?, ColorRgb::new(255, 120, 40), 200)?;

    let mut batch = BTreeMap::new();
    batch.insert(TakeLaneId::try_new(11)?, StarRating::Four);
    batch.insert(TakeLaneId::try_new(12)?, StarRating::Five);
    assert_eq!(reg.batch_set_rating(&batch, 300)?, 2);

    let after = reg.snapshot();
    let diff = diff_snapshots(&before, &after);
    assert!(diff.rating_changed_ids.contains(&TakeLaneId::try_new(11)?));
    assert!(diff.color_changed_ids.contains(&TakeLaneId::try_new(12)?));

    reg.set_flag(TakeLaneId::try_new(11)?, QualityFlag::Locked, true, 400)?;
    assert!(matches!(
        reg.remove_take(TakeLaneId::try_new(11)?),
        Err(TakeLaneSpecError::TakeLaneLocked { take_id: 11 })
    ));
    assert!(matches!(
        reg.set_rating(TakeLaneId::try_new(11)?, StarRating::One, None, 500),
        Err(TakeLaneSpecError::TakeLaneLocked { take_id: 11 })
    ));

    reg.set_flag(TakeLaneId::try_new(11)?, QualityFlag::Locked, false, 600)?;
    assert_eq!(
        reg.reassign_group_colors(gid, ColorAssignmentPolicy::RatingHeatMapped, true)?,
        1
    );

    reg.undo()?;
    reg.redo()?;

    let mut tampered = reg.snapshot();
    tampered.checksum ^= 0x55AA;
    assert!(matches!(
        tampered.verify(),
        Err(TakeLaneSpecError::SnapshotChecksumMismatch { .. })
    ));

    let summary = reg.render_summary_zh(gid)?;
    assert!(summary.contains("分组 7 统计"));
    assert!(summary.contains("暖色模拟"));
    assert!(summary.contains("校验指纹"));
    Ok(())
}

#[test]
fn empty_group_queries_and_undo_boundaries() -> Result<(), TakeLaneSpecError> {
    let mut reg = TakeLaneRankRegistry::new(
        PaletteTheme::LightStudio,
        ColorAssignmentPolicy::SequentialCycle,
        RankWeights::studio_default(),
    )?;
    assert!(reg.is_empty());
    assert!(matches!(reg.undo(), Err(TakeLaneSpecError::EmptyUndoStack)));
    assert!(matches!(reg.redo(), Err(TakeLaneSpecError::EmptyRedoStack)));

    let missing_gid = TakeGroupId::try_new(999)?;
    assert!(matches!(
        reg.compute_group_statistics(missing_gid),
        Err(TakeLaneSpecError::GroupNotFound { group_id: 999 })
    ));
    assert!(reg.suggest_comp_primary_take(missing_gid)?.is_none());
    Ok(())
}
