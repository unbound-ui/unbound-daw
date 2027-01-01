use super::{
    MarkerKind, OverlapPolicy, SnapGridConfig, SnapTargetKind, SnapTolerance, TimelineMarker,
    TimelineRegion, TimelineSpecError, batch_shift_markers, batch_shift_regions,
    normalize_and_sort_regions, resolve_region_overlaps, snap_position, snap_region_bounds,
    validate_marker, validate_region, validate_timeline_items,
};

fn make_marker(id: u64, name: &str, position_sample: i64, locked: bool) -> TimelineMarker {
    TimelineMarker {
        id,
        name: name.to_string(),
        position_sample,
        color_argb: 0xFF33_99FF,
        locked,
        kind: MarkerKind::Cue,
    }
}

fn make_region(
    id: u64,
    name: &str,
    start_sample: i64,
    end_sample: i64,
    locked: bool,
) -> TimelineRegion {
    TimelineRegion {
        id,
        name: name.to_string(),
        start_sample,
        end_sample,
        color_argb: 0xFF22_CC88,
        locked,
        muted: false,
    }
}

#[test]
fn validate_marker_and_region_boundaries() {
    let ok_marker = make_marker(1, "主歌起点", 0, false);
    assert!(validate_marker(&ok_marker).is_ok());

    let empty_marker = make_marker(2, "   ", 100, false);
    assert_eq!(
        validate_marker(&empty_marker),
        Err(TimelineSpecError::EmptyName {
            kind: "标记",
            id: 2
        })
    );

    let long_name = "轨".repeat(129);
    let long_marker = make_marker(3, &long_name, 100, false);
    assert_eq!(
        validate_marker(&long_marker),
        Err(TimelineSpecError::NameTooLong {
            kind: "标记",
            id: 3,
            len: 129,
            max: 128
        })
    );

    let neg_marker = make_marker(4, "负位置", -1, false);
    assert_eq!(
        validate_marker(&neg_marker),
        Err(TimelineSpecError::NegativePosition {
            kind: "标记",
            id: 4,
            position: -1
        })
    );

    let bad_region = make_region(10, "无效区间", 500, 500, false);
    assert_eq!(
        validate_region(&bad_region),
        Err(TimelineSpecError::InvalidRegionRange {
            id: 10,
            start: 500,
            end: 500
        })
    );

    let dup_markers = [
        make_marker(1, "A", 0, false),
        make_marker(1, "B", 100, false),
    ];
    assert_eq!(
        validate_timeline_items(&dup_markers, &[]),
        Err(TimelineSpecError::DuplicateId {
            kind: "标记",
            id: 1
        })
    );

    let dup_regions = [
        make_region(9, "R1", 0, 100, false),
        make_region(9, "R2", 100, 200, false),
    ];
    assert_eq!(
        validate_timeline_items(&[], &dup_regions),
        Err(TimelineSpecError::DuplicateId {
            kind: "区间",
            id: 9
        })
    );
}

#[test]
fn tolerance_modes_resolve_correctly() {
    assert_eq!(
        SnapTolerance::AbsoluteSamples(512).resolve_samples(48_000),
        Ok(512)
    );
    assert_eq!(
        SnapTolerance::RelativeMilliseconds(10.0).resolve_samples(48_000),
        Ok(480)
    );
    assert_eq!(
        SnapTolerance::RelativePixels {
            pixels: 8.0,
            samples_per_pixel: 125.0,
        }
        .resolve_samples(48_000),
        Ok(1000)
    );
    assert_eq!(
        SnapTolerance::HybridMin {
            absolute_samples: 300,
            relative_pixels: 8.0,
            samples_per_pixel: 100.0,
        }
        .resolve_samples(48_000),
        Ok(300)
    );
    assert_eq!(
        SnapTolerance::HybridMax {
            absolute_samples: 300,
            relative_pixels: 8.0,
            samples_per_pixel: 100.0,
        }
        .resolve_samples(48_000),
        Ok(800)
    );
    assert!(
        SnapTolerance::RelativeMilliseconds(f64::NAN)
            .resolve_samples(48_000)
            .is_err()
    );
    assert!(
        SnapTolerance::AbsoluteSamples(-5)
            .resolve_samples(48_000)
            .is_err()
    );
    assert_eq!(
        SnapTolerance::AbsoluteSamples(10).resolve_samples(0),
        Err(TimelineSpecError::InvalidSampleRate(0))
    );
}

#[test]
fn magnetic_snap_respects_priority_and_ignore_marker() {
    let mut cfg = SnapGridConfig::new(48_000, 120.0);
    cfg.tolerance = SnapTolerance::AbsoluteSamples(400);
    let markers = [
        make_marker(1, "关键锚点", 96_120, false),
        make_marker(2, "自身锚点", 96_010, false),
    ];

    let snapped = match snap_position(96_050, &cfg, &markers) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(snapped.applied_target, Some(SnapTargetKind::Marker));
    assert_eq!(snapped.snapped_sample, 96_010);
    assert_eq!(snapped.source_marker_id, Some(2));

    cfg.ignore_marker_id = Some(2);
    let snapped_ignored = match snap_position(96_050, &cfg, &markers) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(snapped_ignored.applied_target, Some(SnapTargetKind::Marker));
    assert_eq!(snapped_ignored.snapped_sample, 96_120);
    assert_eq!(snapped_ignored.source_marker_id, Some(1));

    cfg.priority_order = vec![
        SnapTargetKind::Bar,
        SnapTargetKind::Beat,
        SnapTargetKind::SubBeat,
        SnapTargetKind::Frame,
        SnapTargetKind::Marker,
        SnapTargetKind::Sample,
    ];
    let snapped_bar = match snap_position(96_050, &cfg, &markers) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(snapped_bar.applied_target, Some(SnapTargetKind::Bar));
    assert_eq!(snapped_bar.snapped_sample, 96_000);
    assert_eq!(snapped_bar.source_marker_id, None);
}

#[test]
fn snap_handles_disabled_and_frame_grid_and_tie_break() {
    let mut cfg = SnapGridConfig::new(48_000, 120.0);
    cfg.magnetic_enabled = false;
    let off = match snap_position(1234, &cfg, &[]) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(off.snapped_sample, 1234);
    assert_eq!(off.applied_target, None);

    cfg.magnetic_enabled = true;
    cfg.enabled_targets = vec![SnapTargetKind::Frame];
    cfg.frame_rate_fps = 24.0;
    cfg.tolerance = SnapTolerance::AbsoluteSamples(200);
    let on_frame = match snap_position(2050, &cfg, &[]) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(on_frame.applied_target, Some(SnapTargetKind::Frame));
    assert_eq!(on_frame.snapped_sample, 2000);

    cfg.enabled_targets = vec![SnapTargetKind::Marker];
    cfg.tolerance = SnapTolerance::AbsoluteSamples(100);
    let tie_markers = [
        make_marker(20, "右", 10_050, false),
        make_marker(10, "左", 9_950, false),
    ];
    let tie = match snap_position(10_000, &cfg, &tie_markers) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(tie.snapped_sample, 9_950);
    assert_eq!(tie.source_marker_id, Some(10));
}

#[test]
fn snap_region_bounds_and_reject_zero_length() {
    let mut cfg = SnapGridConfig::new(48_000, 120.0);
    cfg.enabled_targets = vec![SnapTargetKind::Beat];
    cfg.tolerance = SnapTolerance::AbsoluteSamples(5_000);

    let region = make_region(1, "副歌", 23_500, 48_400, false);
    let snapped = match snap_region_bounds(&region, &cfg, &[]) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(snapped.start_sample, 24_000);
    assert_eq!(snapped.end_sample, 48_000);

    let tiny = make_region(2, "短区间", 23_900, 24_100, false);
    assert_eq!(
        snap_region_bounds(&tiny, &cfg, &[]),
        Err(TimelineSpecError::InvalidRegionRange {
            id: 2,
            start: 24_000,
            end: 24_000
        })
    );
}

#[test]
fn region_sort_and_overlap_policies() {
    let mut inverted = vec![
        make_region(2, "B", 300, 100, false),
        make_region(1, "A", 0, 150, false),
    ];
    normalize_and_sort_regions(&mut inverted);
    assert_eq!(inverted[0].id, 1);
    assert_eq!(inverted[1].start_sample, 100);
    assert_eq!(inverted[1].end_sample, 300);

    assert_eq!(
        resolve_region_overlaps(&inverted, OverlapPolicy::Reject),
        Err(TimelineSpecError::RegionOverlap {
            first_id: 1,
            second_id: 2,
            overlap_samples: 50
        })
    );

    let pushed = match resolve_region_overlaps(&inverted, OverlapPolicy::PushRight) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(pushed[0].end_sample, 150);
    assert_eq!(pushed[1].start_sample, 150);
    assert_eq!(pushed[1].end_sample, 350);

    let trimmed = match resolve_region_overlaps(&inverted, OverlapPolicy::TrimPrevious) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(trimmed[0].end_sample, 100);
    assert_eq!(trimmed[1].start_sample, 100);

    let covered = vec![
        make_region(1, "外", 100, 500, false),
        make_region(2, "同起", 100, 300, false),
    ];
    assert_eq!(
        resolve_region_overlaps(&covered, OverlapPolicy::TrimPrevious),
        Err(TimelineSpecError::RegionTrimmedEmpty { id: 2 })
    );
}

#[test]
fn batch_shift_is_atomic_for_markers_and_regions() {
    let mut markers = vec![
        make_marker(1, "M1", 100, false),
        make_marker(2, "M2", 200, true),
    ];
    assert_eq!(
        batch_shift_markers(&mut markers, &[1, 2], 50, false),
        Err(TimelineSpecError::LockedItemModification {
            kind: "标记",
            id: 2
        })
    );
    assert_eq!(markers[0].position_sample, 100);

    assert_eq!(batch_shift_markers(&mut markers, &[1, 2], 50, true), Ok(2));
    assert_eq!(markers[0].position_sample, 150);
    assert_eq!(markers[1].position_sample, 250);

    assert_eq!(
        batch_shift_markers(&mut markers, &[1], i64::MAX, false),
        Err(TimelineSpecError::ShiftOverflow {
            kind: "标记",
            id: 1,
            position: 150,
            delta: i64::MAX
        })
    );
    assert_eq!(
        batch_shift_markers(&mut markers, &[999], 10, false),
        Err(TimelineSpecError::ItemNotFound {
            kind: "标记",
            id: 999
        })
    );

    let mut regions = vec![
        make_region(1, "R1", 0, 100, false),
        make_region(2, "R2", 120, 220, false),
    ];
    assert_eq!(
        batch_shift_regions(&mut regions, &[1], 50, false, OverlapPolicy::Reject),
        Err(TimelineSpecError::RegionOverlap {
            first_id: 1,
            second_id: 2,
            overlap_samples: 30
        })
    );
    assert_eq!(regions[0].start_sample, 0);

    let shifted = match batch_shift_regions(&mut regions, &[1], 50, false, OverlapPolicy::PushRight)
    {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(shifted[0].start_sample, 50);
    assert_eq!(shifted[0].end_sample, 150);
    assert_eq!(shifted[1].start_sample, 150);
    assert_eq!(shifted[1].end_sample, 250);
}

#[test]
fn chinese_error_messages_are_non_empty() {
    let err = TimelineSpecError::InvalidTimeSignature {
        numerator: 0,
        denominator: 3,
    };
    assert!(err.to_string().contains("拍号"));
    assert!(err.to_string().contains("无效"));
}
