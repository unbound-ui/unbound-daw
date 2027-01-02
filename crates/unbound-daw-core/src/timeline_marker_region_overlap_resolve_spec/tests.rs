use super::*;

fn make_config(policy: OverlapResolutionPolicy) -> OverlapConfig {
    OverlapConfig {
        policy,
        ..OverlapConfig::default()
    }
}

#[test]
fn rejects_invalid_config_and_regions() {
    let bad_cfg = OverlapConfig {
        max_regions: 0,
        ..OverlapConfig::default()
    };
    let err = validate_config(&bad_cfg).err();
    assert!(matches!(
        err,
        Some(RegionOverlapError::InvalidMaxRegions { max_regions: 0 })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("最大区间标记数量")));

    let bad_min = OverlapConfig {
        min_fragment_ticks: 0,
        ..OverlapConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_min),
        Err(RegionOverlapError::InvalidMinFragmentTicks {
            min_fragment_ticks: 0
        })
    ));

    let cfg = OverlapConfig::default();
    let dup = vec![
        RegionMarkerEntry::new("r1", "主歌", RegionLayerKind::Structure, 0, 100, 50, 1),
        RegionMarkerEntry::new("r1", "副歌", RegionLayerKind::Structure, 50, 150, 50, 2),
    ];
    assert!(matches!(
        validate_regions(&dup, &cfg),
        Err(RegionOverlapError::DuplicateRegionId(_))
    ));

    let bad_span = vec![RegionMarkerEntry::new(
        "r2",
        "无效区间",
        RegionLayerKind::Cue,
        200,
        200,
        50,
        1,
    )];
    assert!(matches!(
        validate_regions(&bad_span, &cfg),
        Err(RegionOverlapError::InvalidSpan { .. })
    ));
}

#[test]
fn classifies_overlap_relations_and_touching() {
    assert_eq!(
        classify_overlap(10, 50, 30, 80, true),
        Some((OverlapRelation::PartialOverlap, 30, 50))
    );
    assert_eq!(
        classify_overlap(10, 100, 20, 40, true),
        Some((OverlapRelation::Contained, 20, 40))
    );
    assert_eq!(
        classify_overlap(10, 50, 10, 50, true),
        Some((OverlapRelation::IdenticalSpan, 10, 50))
    );
    assert_eq!(classify_overlap(10, 50, 50, 90, true), None);
    assert_eq!(
        classify_overlap(10, 50, 50, 90, false),
        Some((OverlapRelation::Touching, 50, 50))
    );
}

#[test]
fn scope_isolation_separates_layers_and_tracks() {
    let regions = vec![
        RegionMarkerEntry::new("a", "结构段", RegionLayerKind::Structure, 0, 400, 50, 1)
            .with_track("t1"),
        RegionMarkerEntry::new("b", "循环段", RegionLayerKind::Loop, 100, 300, 100, 2)
            .with_track("t1"),
        RegionMarkerEntry::new("c", "结构段二", RegionLayerKind::Structure, 50, 200, 80, 3)
            .with_track("t2"),
    ];
    let isolated = make_config(OverlapResolutionPolicy::Reject);
    let conflicts = match detect_overlaps(&regions, &isolated) {
        Ok(c) => c,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert!(conflicts.is_empty());

    let shared_cfg = OverlapConfig {
        policy: OverlapResolutionPolicy::Reject,
        per_layer_isolation: false,
        per_track_isolation: false,
        ..OverlapConfig::default()
    };
    let shared_conflicts = match detect_overlaps(&regions, &shared_cfg) {
        Ok(c) => c,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(shared_conflicts.len(), 3);
}

#[test]
fn reject_policy_blocks_overlapping_regions() {
    let regions = vec![
        RegionMarkerEntry::new("a", "主歌", RegionLayerKind::Structure, 0, 200, 50, 1),
        RegionMarkerEntry::new("b", "副歌", RegionLayerKind::Structure, 150, 350, 100, 2),
    ];
    let err = resolve_overlaps(&regions, &make_config(OverlapResolutionPolicy::Reject));
    assert!(matches!(
        err,
        Err(RegionOverlapError::ForbiddenOverlap {
            overlap_ticks: 50,
            ..
        })
    ));
}

#[test]
fn keep_higher_priority_drops_lower_region() {
    let regions = vec![
        RegionMarkerEntry::new(
            "low",
            "低优先",
            RegionLayerKind::Cue,
            0,
            200,
            MarkerRegionPriority::Low.weight(),
            1,
        ),
        RegionMarkerEntry::new(
            "high",
            "高优先",
            RegionLayerKind::Cue,
            100,
            300,
            MarkerRegionPriority::High.weight(),
            2,
        ),
    ];
    let report = match resolve_overlaps(
        &regions,
        &make_config(OverlapResolutionPolicy::KeepHigherPriority),
    ) {
        Ok(r) => r,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(report.total_overlap_ticks, 100);
    assert_eq!(report.resolved.len(), 1);
    assert_eq!(report.resolved[0].source_id, "high");
    assert_eq!(report.dropped.len(), 1);
    assert_eq!(report.dropped[0].source_id, "low");
    assert_eq!(report.dropped[0].replaced_by_id.as_deref(), Some("high"));
}

#[test]
fn split_and_trim_policies_preserve_non_overlapping_fragments() {
    let regions = vec![
        RegionMarkerEntry::new(
            "base",
            "底层区间",
            RegionLayerKind::Structure,
            0,
            400,
            MarkerRegionPriority::Normal.weight(),
            1,
        ),
        RegionMarkerEntry::new(
            "top",
            "顶层插段",
            RegionLayerKind::Structure,
            100,
            220,
            MarkerRegionPriority::Critical.weight(),
            2,
        ),
    ];

    let split_report = match resolve_overlaps(
        &regions,
        &make_config(OverlapResolutionPolicy::SplitAroundHigherPriority),
    ) {
        Ok(r) => r,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(split_report.resolved.len(), 3);
    assert_eq!(split_report.resolved[0].start_tick, 0);
    assert_eq!(split_report.resolved[0].end_tick, 100);
    assert!(split_report.resolved[0].modified);
    assert_eq!(split_report.resolved[1].source_id, "top");
    assert_eq!(split_report.resolved[2].start_tick, 220);
    assert_eq!(split_report.resolved[2].end_tick, 400);

    let trim_report = match resolve_overlaps(
        &regions,
        &make_config(OverlapResolutionPolicy::TrimLowerPriority),
    ) {
        Ok(r) => r,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(trim_report.resolved.len(), 2);
    assert_eq!(trim_report.resolved[0].source_id, "top");
    assert_eq!(trim_report.resolved[1].start_tick, 220);
    assert_eq!(trim_report.resolved[1].end_tick, 400);
}

#[test]
fn merge_same_layer_combines_spans_and_keeps_winner_metadata() {
    let regions = vec![
        RegionMarkerEntry::new("m1", "段落甲", RegionLayerKind::Lyrics, 0, 180, 50, 1),
        RegionMarkerEntry::new("m2", "段落乙", RegionLayerKind::Lyrics, 120, 320, 120, 2),
        RegionMarkerEntry::new("m3", "独立段", RegionLayerKind::Lyrics, 500, 620, 50, 3),
    ];
    let report = match resolve_overlaps(
        &regions,
        &make_config(OverlapResolutionPolicy::MergeSameLayer),
    ) {
        Ok(r) => r,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(report.resolved.len(), 2);
    assert_eq!(report.resolved[0].source_id, "m2");
    assert_eq!(report.resolved[0].start_tick, 0);
    assert_eq!(report.resolved[0].end_tick, 320);
    assert_eq!(
        report.resolved[0].merged_from,
        vec!["m1".to_string(), "m2".to_string()]
    );
    assert_eq!(report.dropped.len(), 1);
    assert_eq!(report.dropped[0].source_id, "m1");
}

#[test]
fn locked_region_conflict_is_rejected_and_min_fragment_drops_sliver() {
    let locked_regions = vec![
        RegionMarkerEntry::new("l1", "锁定甲", RegionLayerKind::Punch, 0, 100, 10, 1)
            .with_locked(true),
        RegionMarkerEntry::new("l2", "锁定乙", RegionLayerKind::Punch, 50, 150, 200, 2)
            .with_locked(true),
    ];
    let err = resolve_overlaps(
        &locked_regions,
        &make_config(OverlapResolutionPolicy::KeepHigherPriority),
    );
    assert!(matches!(
        err,
        Err(RegionOverlapError::LockedRegionConflict { .. })
    ));

    let sliver_regions = vec![
        RegionMarkerEntry::new("s1", "主区间", RegionLayerKind::Cue, 0, 100, 100, 1),
        RegionMarkerEntry::new("s2", "薄片区间", RegionLayerKind::Cue, 90, 108, 10, 2),
    ];
    let cfg = OverlapConfig {
        policy: OverlapResolutionPolicy::TrimLowerPriority,
        min_fragment_ticks: 16,
        ..OverlapConfig::default()
    };
    let report = match resolve_overlaps(&sliver_regions, &cfg) {
        Ok(r) => r,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(report.resolved.len(), 1);
    assert_eq!(report.resolved[0].source_id, "s1");
    assert_eq!(report.dropped.len(), 1);
    assert_eq!(report.dropped[0].source_id, "s2");
}
