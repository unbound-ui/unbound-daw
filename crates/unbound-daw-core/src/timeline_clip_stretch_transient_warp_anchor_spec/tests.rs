use super::*;

fn build_default_map() -> Result<ClipTransientWarpAnchorMap, String> {
    let bounds = StretchRatioBounds::default();
    ClipTransientWarpAnchorMap::new(0, 48_000, 10_000, 58_000, bounds).map_err(|e| e.to_string())
}

#[test]
fn initializes_monotonic_boundary_anchors_and_bounds() -> Result<(), String> {
    let map = build_default_map()?;
    assert_eq!(StretchRatioBounds::ratio_scale_ppm(), 1_000_000);
    assert_eq!(map.bounds(), StretchRatioBounds::default());
    assert_eq!(map.start_anchor_id(), 1);
    assert_eq!(map.end_anchor_id(), 2);
    assert_eq!(map.anchors_ordered().len(), 2);
    let segs = map.segments().map_err(|e| e.to_string())?;
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].source_span(), 48_000);
    assert_eq!(segs[0].timeline_span(), 48_000);
    assert_eq!(segs[0].stretch_ratio_ppm, 1_000_000);
    assert!((segs[0].stretch_ratio() - 1.0).abs() < 1e-9);
    map.verify_bijection_invariants()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn rejects_invalid_bounds_and_clip_boundaries() -> Result<(), String> {
    let bad_bounds = StretchRatioBounds::new(0, 2_000_000, 1);
    assert!(matches!(
        bad_bounds,
        Err(WarpAnchorError::InvalidStretchRatioBounds { .. })
    ));
    if let Err(err) = bad_bounds {
        assert!(err.to_string().contains("非法拉伸倍率上下限配置"));
    }

    let bad_min_above_one = StretchRatioBounds::new(1_500_000, 2_000_000, 1);
    assert!(matches!(
        bad_min_above_one,
        Err(WarpAnchorError::InvalidStretchRatioBounds { .. })
    ));

    let bad_clip =
        ClipTransientWarpAnchorMap::new(10_000, 10_000, 0, 48_000, StretchRatioBounds::default());
    assert!(matches!(
        bad_clip,
        Err(WarpAnchorError::InvalidClipBoundary { .. })
    ));
    if let Err(err) = bad_clip {
        assert!(err.to_string().contains("非法音频片段边界"));
    }

    let extreme_clip =
        ClipTransientWarpAnchorMap::new(0, 48_000, 0, 5_000, StretchRatioBounds::default());
    assert!(matches!(
        extreme_clip,
        Err(WarpAnchorError::StretchRatioOutOfBounds { .. })
    ));
    Ok(())
}

#[test]
fn registers_transients_and_creates_snapped_anchors() -> Result<(), String> {
    let mut map = build_default_map()?;
    map.register_transient(TransientMarker {
        id: 101,
        source_sample: 12_000,
        strength_per_mille: 850,
        locked: false,
        label: String::from("底鼓瞬态"),
    })
    .map_err(|e| e.to_string())?;
    map.register_transient(TransientMarker {
        id: 102,
        source_sample: 36_000,
        strength_per_mille: 920,
        locked: true,
        label: String::from("军鼓瞬态"),
    })
    .map_err(|e| e.to_string())?;

    assert_eq!(map.transients().len(), 2);

    let dup_id = map.register_transient(TransientMarker {
        id: 101,
        source_sample: 20_000,
        strength_per_mille: 500,
        locked: false,
        label: String::from("重复编号"),
    });
    assert!(matches!(
        dup_id,
        Err(WarpAnchorError::DuplicateTransientId(101))
    ));

    let dup_pos = map.register_transient(TransientMarker {
        id: 103,
        source_sample: 12_000,
        strength_per_mille: 500,
        locked: false,
        label: String::from("重复位置"),
    });
    assert!(matches!(
        dup_pos,
        Err(WarpAnchorError::DuplicateTransientPosition(12_000))
    ));

    let bad_strength = map.register_transient(TransientMarker {
        id: 104,
        source_sample: 18_000,
        strength_per_mille: 1_200,
        locked: false,
        label: String::from("非法强度"),
    });
    assert!(matches!(
        bad_strength,
        Err(WarpAnchorError::InvalidTransientStrength { .. })
    ));

    let out_range = map.register_transient(TransientMarker {
        id: 105,
        source_sample: 48_000,
        strength_per_mille: 500,
        locked: false,
        label: String::from("越界瞬态"),
    });
    assert!(matches!(
        out_range,
        Err(WarpAnchorError::TransientOutOfSourceRange { .. })
    ));

    let anchor_a = map
        .add_anchor_from_transient(10, 101, None, false)
        .map_err(|e| e.to_string())?;
    assert_eq!(anchor_a.source_sample, 12_000);
    assert_eq!(anchor_a.timeline_sample, 22_000);
    assert_eq!(anchor_a.transient_id, Some(101));

    let anchor_b = map
        .add_anchor_from_transient(11, 102, Some(46_000), false)
        .map_err(|e| e.to_string())?;
    assert_eq!(anchor_b.timeline_sample, 46_000);

    map.add_anchor(12, 35_900, 45_900, None, false)
        .map_err(|e| e.to_string())?;
    let snapped_tid = map
        .snap_anchor_to_nearest_transient(12, 200)
        .map_err(|e| e.to_string())?;
    assert_eq!(snapped_tid, 102);
    assert_eq!(map.anchor(12).and_then(|a| a.transient_id), Some(102));

    let miss = map.snap_anchor_to_nearest_transient(12, 10);
    assert!(matches!(
        miss,
        Err(WarpAnchorError::NoTransientWithinTolerance { .. })
    ));
    Ok(())
}

#[test]
fn local_adjacent_drag_recalculates_only_two_neighbor_segments() -> Result<(), String> {
    let mut map = build_default_map()?;
    map.add_anchor(10, 16_000, 26_000, None, false)
        .map_err(|e| e.to_string())?;
    map.add_anchor(11, 32_000, 42_000, None, false)
        .map_err(|e| e.to_string())?;

    let window = map
        .compute_drag_window(10, AnchorDragMode::LocalAdjacent)
        .map_err(|e| e.to_string())?;
    assert_eq!(window.min_timeline_sample, 14_000);
    assert_eq!(window.max_timeline_sample, 38_000);

    let report = map
        .drag_anchor(10, 34_000, AnchorDragMode::LocalAdjacent, false)
        .map_err(|e| e.to_string())?;
    assert!(!report.clamped);
    assert_eq!(report.previous_timeline_sample, 26_000);
    assert_eq!(report.applied_timeline_sample, 34_000);
    assert_eq!(report.delta_samples, 8_000);
    assert!(report.shifted_anchor_ids.is_empty());
    assert_eq!(report.recalculated_segments.len(), 2);
    assert_eq!(report.recalculated_segments[0].stretch_ratio_ppm, 1_500_000);
    assert_eq!(report.recalculated_segments[1].stretch_ratio_ppm, 500_000);
    assert!(report.diagnostic_message.contains("仅相邻段弹性重算"));

    let segs = map.segments().map_err(|e| e.to_string())?;
    assert_eq!(segs.len(), 3);
    assert_eq!(segs[0].stretch_ratio_ppm, 1_500_000);
    assert_eq!(segs[1].stretch_ratio_ppm, 500_000);
    assert_eq!(segs[2].stretch_ratio_ppm, 1_000_000);
    assert_eq!(map.anchor(11).map(|a| a.timeline_sample), Some(42_000));
    assert_eq!(map.anchor(2).map(|a| a.timeline_sample), Some(58_000));
    Ok(())
}

#[test]
fn ripple_shift_drag_preserves_all_downstream_segment_ratios() -> Result<(), String> {
    let mut map = build_default_map()?;
    map.add_anchor(10, 16_000, 26_000, None, false)
        .map_err(|e| e.to_string())?;
    map.add_anchor(11, 32_000, 42_000, None, false)
        .map_err(|e| e.to_string())?;

    let report = map
        .drag_anchor(10, 42_000, AnchorDragMode::RippleShift, false)
        .map_err(|e| e.to_string())?;
    assert!(!report.clamped);
    assert_eq!(report.delta_samples, 16_000);
    assert_eq!(report.shifted_anchor_ids, vec![11, 2]);
    assert_eq!(report.recalculated_segments.len(), 1);
    assert_eq!(report.recalculated_segments[0].stretch_ratio_ppm, 2_000_000);
    assert!(report.diagnostic_message.contains("连锁平移重算"));

    let segs = map.segments().map_err(|e| e.to_string())?;
    assert_eq!(segs[0].stretch_ratio_ppm, 2_000_000);
    assert_eq!(segs[1].stretch_ratio_ppm, 1_000_000);
    assert_eq!(segs[2].stretch_ratio_ppm, 1_000_000);
    assert_eq!(map.anchor(11).map(|a| a.timeline_sample), Some(58_000));
    assert_eq!(map.anchor(2).map(|a| a.timeline_sample), Some(74_000));
    map.verify_bijection_invariants()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn protects_against_reversal_extreme_compression_and_pinned_conflicts() -> Result<(), String> {
    let mut map = build_default_map()?;
    map.add_anchor(10, 16_000, 26_000, None, false)
        .map_err(|e| e.to_string())?;
    map.add_anchor(11, 32_000, 42_000, None, false)
        .map_err(|e| e.to_string())?;

    let reversal = map.drag_anchor(10, 45_000, AnchorDragMode::LocalAdjacent, false);
    assert!(matches!(
        reversal,
        Err(WarpAnchorError::NonMonotonicAnchorPosition { .. })
    ));

    let too_compressed = map.drag_anchor(10, 11_000, AnchorDragMode::LocalAdjacent, false);
    assert!(matches!(
        too_compressed,
        Err(WarpAnchorError::StretchRatioOutOfBounds { .. })
    ));

    let clamped = map
        .drag_anchor(10, 11_000, AnchorDragMode::LocalAdjacent, true)
        .map_err(|e| e.to_string())?;
    assert!(clamped.clamped);
    assert_eq!(clamped.applied_timeline_sample, 14_000);
    assert!(
        clamped
            .diagnostic_message
            .contains("已钳位至合法拉伸倍率边界")
    );

    map.set_anchor_pinned(11, true).map_err(|e| e.to_string())?;
    let blocked_ripple = map.drag_anchor(10, 26_000, AnchorDragMode::RippleShift, false);
    assert!(matches!(
        blocked_ripple,
        Err(WarpAnchorError::AnchorPinned(11))
    ));

    let unpin_start = map.set_anchor_pinned(1, false);
    assert!(matches!(
        unpin_start,
        Err(WarpAnchorError::BoundaryAnchorImmutable(1))
    ));

    map.set_anchor_pinned(11, false)
        .map_err(|e| e.to_string())?;
    let merged = map.remove_anchor(11).map_err(|e| e.to_string())?;
    assert_eq!(merged.left_anchor_id, 10);
    assert_eq!(merged.right_anchor_id, 2);
    Ok(())
}

#[test]
fn bidirectional_sample_lookup_is_exact_and_monotonic() -> Result<(), String> {
    let mut map = build_default_map()?;
    map.add_anchor(10, 16_000, 34_000, None, false)
        .map_err(|e| e.to_string())?;
    map.add_anchor(11, 32_000, 42_000, None, false)
        .map_err(|e| e.to_string())?;

    let mid_left = map
        .map_source_to_timeline(8_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(mid_left.mapped_sample, 22_000);
    assert_eq!(mid_left.segment_index, 0);
    assert_eq!(mid_left.local_stretch_ratio_ppm, 1_500_000);
    assert!((mid_left.fractional_position - 22_000.0).abs() < 1e-9);

    let roundtrip_left = map
        .map_timeline_to_source(22_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(roundtrip_left.mapped_sample, 8_000);
    assert_eq!(roundtrip_left.segment_index, 0);

    let mid_center = map
        .map_source_to_timeline(24_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(mid_center.mapped_sample, 38_000);
    assert_eq!(mid_center.segment_index, 1);
    assert_eq!(mid_center.local_stretch_ratio_ppm, 500_000);

    let roundtrip_center = map
        .map_timeline_to_source(38_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(roundtrip_center.mapped_sample, 24_000);

    let end_fwd = map
        .map_source_to_timeline(48_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(end_fwd.mapped_sample, 58_000);
    let end_rev = map
        .map_timeline_to_source(58_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(end_rev.mapped_sample, 48_000);

    let oob_src = map.map_source_to_timeline(48_001);
    assert!(matches!(
        oob_src,
        Err(WarpAnchorError::SourceSampleOutOfRange { .. })
    ));
    let oob_tl = map.map_timeline_to_source(9_999);
    assert!(matches!(
        oob_tl,
        Err(WarpAnchorError::TimelineSampleOutOfRange { .. })
    ));

    let diag = map.diagnostic_snapshot().map_err(|e| e.to_string())?;
    assert_eq!(diag.anchor_count, 4);
    assert_eq!(diag.segment_count, 3);
    assert_eq!(diag.global_stretch_ratio_ppm, 1_000_000);
    assert_eq!(diag.min_local_stretch_ratio_ppm, 500_000);
    assert_eq!(diag.max_local_stretch_ratio_ppm, 1_500_000);
    assert_eq!(diag.pinned_anchor_ids, vec![1]);
    assert!(diag.summary.contains("锚点 4 个"));
    Ok(())
}
