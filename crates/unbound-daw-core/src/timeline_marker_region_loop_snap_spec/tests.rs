use super::{
    DiagnosticSeverity, FrameRateSpec, MarkerCategory, MarkerId, OverlapPolicy, RegionId,
    SnapResolveOrder, SnapTargetKind, TagColor, TimelineMarkerRegionLoopSnapModel,
    TimelineMeterMap, TimelineSpecError,
};

fn ok_marker(res: Result<MarkerId, TimelineSpecError>) -> MarkerId {
    match res {
        Ok(id) => id,
        Err(_) => MarkerId(0),
    }
}

fn ok_region(res: Result<RegionId, TimelineSpecError>) -> RegionId {
    match res {
        Ok(id) => id,
        Err(_) => RegionId(0),
    }
}

#[test]
fn marker_crud_reorder_and_lock() {
    let mut model = TimelineMarkerRegionLoopSnapModel::default();
    let m1 = ok_marker(model.add_marker(
        "前奏",
        0,
        TagColor::Cobalt,
        MarkerCategory::Arrangement,
        "开场",
    ));
    let m2 = ok_marker(model.add_marker(
        "主歌",
        3_840,
        TagColor::Emerald,
        MarkerCategory::Arrangement,
        "",
    ));
    assert_ne!(m1.0, 0);
    assert_ne!(m2.0, 0);

    assert!(model.rename_marker(m1, "引子").is_ok());
    assert!(
        model
            .recolor_marker(m2, TagColor::Coral, MarkerCategory::Cue)
            .is_ok()
    );
    assert!(model.reorder_markers(&[m2, m1]).is_ok());

    let ordered = model.markers_ordered();
    assert_eq!(ordered[0].id, m2);
    assert_eq!(ordered[1].id, m1);
    assert_eq!(ordered[1].name, "引子");

    assert!(model.set_marker_locked(m1, true).is_ok());
    assert_eq!(
        model.move_marker(m1, 960),
        Err(TimelineSpecError::ItemLocked)
    );
    assert_eq!(model.remove_marker(m1), Err(TimelineSpecError::ItemLocked));

    assert!(model.set_marker_locked(m1, false).is_ok());
    assert!(model.remove_marker(m1).is_ok());
    assert_eq!(model.markers_ordered().len(), 1);
}

#[test]
fn region_overlap_policies_allow_reject_clamp() {
    let mut model = TimelineMarkerRegionLoopSnapModel::default();
    let r1 = model.add_region(
        "主歌一",
        1_000,
        5_000,
        TagColor::Amber,
        MarkerCategory::Arrangement,
        "",
        OverlapPolicy::Reject,
    );
    assert!(r1.is_ok());

    let rejected = model.add_region(
        "冲突区间",
        4_000,
        6_000,
        TagColor::Coral,
        MarkerCategory::Arrangement,
        "",
        OverlapPolicy::Reject,
    );
    assert!(matches!(
        rejected,
        Err(TimelineSpecError::RegionOverlapRejected { .. })
    ));

    let clamped_id = ok_region(model.add_region(
        "钳位区间",
        4_000,
        6_000,
        TagColor::Cyan,
        MarkerCategory::Arrangement,
        "",
        OverlapPolicy::Clamp,
    ));
    let clamped = model.region(clamped_id);
    assert!(matches!(
        clamped,
        Some(r) if r.start_tick == 5_000 && r.end_tick == 6_000
    ));

    let occluded = model.add_region(
        "被覆盖",
        1_500,
        2_500,
        TagColor::Slate,
        MarkerCategory::Arrangement,
        "",
        OverlapPolicy::Clamp,
    );
    assert!(matches!(
        occluded,
        Err(TimelineSpecError::RegionFullyOccluded { .. })
    ));

    let allowed = model.add_region(
        "允许重叠",
        1_200,
        3_200,
        TagColor::Violet,
        MarkerCategory::MixNote,
        "",
        OverlapPolicy::Allow,
    );
    assert!(allowed.is_ok());
}

#[test]
fn loop_brace_and_punch_range_validation_and_link() {
    let mut model = TimelineMarkerRegionLoopSnapModel::default();
    let region_id = ok_region(model.add_region(
        "副歌",
        7_680,
        15_360,
        TagColor::Emerald,
        MarkerCategory::Arrangement,
        "",
        OverlapPolicy::Reject,
    ));

    assert!(model.link_loop_to_region(region_id, true).is_ok());
    assert!(model.loop_brace.enabled);
    assert_eq!(model.loop_brace.start_tick, 7_680);
    assert_eq!(model.loop_brace.end_tick, 15_360);

    assert!(
        model
            .set_region_bounds(region_id, 8_000, 16_000, OverlapPolicy::Reject)
            .is_ok()
    );
    assert_eq!(model.loop_brace.start_tick, 8_000);
    assert_eq!(model.loop_brace.end_tick, 16_000);

    assert!(matches!(
        model.set_loop_range(100, 100, true),
        Err(TimelineSpecError::InvalidLoopRange { .. })
    ));
    assert!(matches!(
        model.set_punch_range(2_000, 2_010, true, true),
        Err(TimelineSpecError::InvalidPunchRange { .. })
    ));

    assert!(model.set_punch_range(1_000, 9_000, true, true).is_ok());
    let report = model.diagnostic_report();
    assert!(
        report
            .issues
            .iter()
            .any(|item| item.code == "PUNCH_OUTSIDE_LOOP"
                && item.severity == DiagnosticSeverity::Warning)
    );
}

#[test]
fn cross_time_signature_bar_and_beat_math() {
    let mut meter = TimelineMeterMap::new(960, 48_000, 120_000, FrameRateSpec::Fps30);
    assert_eq!(meter.bar_to_tick(1), 0);
    assert_eq!(meter.bar_to_tick(2), 3_840);
    assert_eq!(meter.bar_to_tick(3), 7_680);

    assert!(meter.set_time_signature_at_bar(3, 3, 4).is_ok());
    assert_eq!(meter.bar_to_tick(3), 7_680);
    assert_eq!(meter.bar_to_tick(4), 10_560);

    let pos = meter.tick_to_bar_beat(9_600);
    assert_eq!(pos.bar, 3);
    assert_eq!(pos.beat, 3);
    assert_eq!(pos.tick_in_beat, 0);

    assert_eq!(meter.nearest_bar_tick(10_400), 10_560);
    assert_eq!(meter.nearest_beat_tick(8_600), 8_640);
    assert_eq!(meter.nearest_sub_beat_tick(8_890, 4), 8_880);
}

#[test]
fn multi_tier_snap_priority_and_relative_mode() {
    let mut model = TimelineMarkerRegionLoopSnapModel::default();
    let _ = model.add_marker("对齐点", 3_900, TagColor::Cyan, MarkerCategory::Cue, "");
    model.register_zero_crossing(3_870);

    let d1 = model.resolve_snap(3_880);
    assert_eq!(d1.matched_kind, Some(SnapTargetKind::MarkerEdge));
    assert_eq!(d1.resolved_tick, 3_900);

    model.snap_config.resolve_order = SnapResolveOrder::DistanceThenPriority;
    let d2 = model.resolve_snap(3_880);
    assert_eq!(d2.matched_kind, Some(SnapTargetKind::ZeroCrossing));
    assert_eq!(d2.resolved_tick, 3_870);

    model.set_snap_tier(SnapTargetKind::Frame, true, 1, 60);
    let d_frame = model.resolve_snap(100);
    assert_eq!(d_frame.matched_kind, Some(SnapTargetKind::Frame));

    model.snap_config.relative_mode = true;
    let d_rel = model.resolve_snap_relative(100, 500);
    assert_eq!(d_rel.resolved_tick, 580);
}

#[test]
fn snapshot_digest_determinism_and_chinese_errors() {
    let mut a = TimelineMarkerRegionLoopSnapModel::default();
    let mut b = TimelineMarkerRegionLoopSnapModel::default();

    assert!(
        a.add_marker(
            "段落甲",
            960,
            TagColor::Amber,
            MarkerCategory::Arrangement,
            "备注"
        )
        .is_ok()
    );
    assert!(
        b.add_marker(
            "段落甲",
            960,
            TagColor::Amber,
            MarkerCategory::Arrangement,
            "备注"
        )
        .is_ok()
    );
    assert_eq!(a.snapshot().digest_hex, b.snapshot().digest_hex);

    assert!(b.set_loop_range(0, 3_840, true).is_ok());
    assert_ne!(a.snapshot().digest_hex, b.snapshot().digest_hex);

    let err = a.add_marker("   ", 0, TagColor::Slate, MarkerCategory::Cue, "");
    assert_eq!(err, Err(TimelineSpecError::EmptyName));
    if let Err(e) = err {
        assert_eq!(e.to_string(), "名称不能为空");
    }

    let report = b.diagnostic_report();
    assert!(report.summary_zh.contains("标记 1 个"));
    assert!(report.summary_zh.contains("循环已启用"));
}
