use super::{
    WarpAnchorRole, WarpClampReason, WarpClipBounds, WarpClipId, WarpMarker, WarpMarkerId,
    WarpMarkerSet, WarpStretchError, WarpStretchPolicy, default_max_markers_per_clip,
    default_max_stretch_ratio, default_min_interval_ticks, default_min_stretch_ratio,
};

fn sample_bounds() -> WarpClipBounds {
    WarpClipBounds {
        source_start_tick: 0,
        source_end_tick: 1920,
        timeline_start_tick: 480,
        timeline_end_tick: 2400,
    }
}

fn sample_set() -> Result<WarpMarkerSet, WarpStretchError> {
    WarpMarkerSet::with_default_endpoints(
        WarpClipId(101),
        sample_bounds(),
        WarpMarkerId(1),
        WarpMarkerId(99),
    )
}

#[test]
fn default_constants_are_sensible() {
    assert!((default_min_stretch_ratio() - 0.25).abs() < 1e-12);
    assert!((default_max_stretch_ratio() - 4.0).abs() < 1e-12);
    assert_eq!(default_min_interval_ticks(), 12);
    assert_eq!(default_max_markers_per_clip(), 512);
}

#[test]
fn policy_validation_rejects_invalid_and_non_finite() {
    let bad_non_finite = WarpStretchPolicy {
        min_stretch_ratio: f64::NAN,
        ..WarpStretchPolicy::default()
    };
    assert_eq!(
        bad_non_finite.validate(),
        Err(WarpStretchError::NonFiniteParameter)
    );

    let bad_range = WarpStretchPolicy {
        min_stretch_ratio: 2.5,
        max_stretch_ratio: 1.5,
        ..WarpStretchPolicy::default()
    };
    assert_eq!(
        bad_range.validate(),
        Err(WarpStretchError::InvalidPolicyRange)
    );

    let bad_interval = WarpStretchPolicy {
        min_interval_ticks: 0,
        ..WarpStretchPolicy::default()
    };
    assert_eq!(
        bad_interval.validate(),
        Err(WarpStretchError::InvalidPolicyRange)
    );
}

#[test]
fn clamp_stretch_ratio_clamps_within_policy() {
    let policy = WarpStretchPolicy::default();
    let low = WarpMarkerSet::clamp_stretch_ratio(0.05, &policy);
    assert_eq!(low, Ok(0.25));
    let high = WarpMarkerSet::clamp_stretch_ratio(9.0, &policy);
    assert_eq!(high, Ok(4.0));
    let mid = WarpMarkerSet::clamp_stretch_ratio(1.5, &policy);
    assert_eq!(mid, Ok(1.5));
    let inf = WarpMarkerSet::clamp_stretch_ratio(f64::INFINITY, &policy);
    assert_eq!(inf, Err(WarpStretchError::NonFiniteParameter));
}

#[test]
fn insert_and_validate_monotonic_markers() {
    let policy = WarpStretchPolicy::default();
    let set = sample_set();
    assert!(set.is_ok());
    let mut set = match set {
        Ok(v) => v,
        Err(_) => return,
    };

    let m2 = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 480,
        timeline_tick: 960,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    let m3 = WarpMarker {
        id: WarpMarkerId(3),
        source_tick: 960,
        timeline_tick: 1440,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(set.insert_marker(m2, &policy), Ok(()));
    assert_eq!(set.insert_marker(m3, &policy), Ok(()));

    let audit = set.validate(&policy);
    assert!(audit.is_ok());
    if let Ok(report) = audit {
        assert!(report.is_valid);
        assert_eq!(report.marker_count, 4);
        assert_eq!(report.segments.len(), 3);
        assert!((report.min_observed_ratio - 1.0).abs() < 1e-9);
        assert!((report.max_observed_ratio - 1.0).abs() < 1e-9);
        assert!((report.overall_ratio - 1.0).abs() < 1e-9);
    }
}

#[test]
fn insert_rejects_non_monotonic_and_duplicate_ids() {
    let policy = WarpStretchPolicy::default();
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };

    let m2 = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 600,
        timeline_tick: 1080,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(set.insert_marker(m2, &policy), Ok(()));

    let dup = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 900,
        timeline_tick: 1380,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(
        set.insert_marker(dup, &policy),
        Err(WarpStretchError::DuplicateMarkerId(WarpMarkerId(2)))
    );

    let crossed = WarpMarker {
        id: WarpMarkerId(3),
        source_tick: 900,
        timeline_tick: 900,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(
        set.insert_marker(crossed, &policy),
        Err(WarpStretchError::NonMonotonicTimelineOrder {
            prev_id: WarpMarkerId(2),
            next_id: WarpMarkerId(3),
        })
    );
}

#[test]
fn move_marker_clamps_to_stretch_ratio_bounds() {
    let policy = WarpStretchPolicy {
        min_stretch_ratio: 0.5,
        max_stretch_ratio: 2.0,
        allow_boundary_clamp: true,
        ..WarpStretchPolicy::default()
    };
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };

    let m2 = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 960,
        timeline_tick: 1440,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(set.insert_marker(m2, &policy), Ok(()));

    let too_left = set.move_marker_timeline(WarpMarkerId(2), 500, &policy);
    assert!(too_left.is_ok());
    if let Ok(outcome) = too_left {
        assert_eq!(outcome.applied_timeline_tick, 960);
        assert!(!outcome.adjustments.is_empty());
        assert_eq!(
            outcome.adjustments[0].reason,
            WarpClampReason::ClampedToMinStretchRatio
        );
    }

    let too_right = set.move_marker_timeline(WarpMarkerId(2), 2390, &policy);
    assert!(too_right.is_ok());
    if let Ok(outcome) = too_right {
        assert_eq!(outcome.applied_timeline_tick, 1920);
        assert!(!outcome.adjustments.is_empty());
    }
}

#[test]
fn move_marker_without_clamp_reports_exact_errors() {
    let policy = WarpStretchPolicy {
        min_stretch_ratio: 0.5,
        max_stretch_ratio: 2.0,
        allow_boundary_clamp: false,
        ..WarpStretchPolicy::default()
    };
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };

    let m2 = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 960,
        timeline_tick: 1440,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(set.insert_marker(m2, &policy), Ok(()));

    let err_oob = set.move_marker_timeline(WarpMarkerId(2), 2500, &policy);
    assert!(matches!(
        err_oob,
        Err(WarpStretchError::TimelineOutOfBounds { .. })
    ));

    let err_low = set.move_marker_timeline(WarpMarkerId(2), 700, &policy);
    assert!(matches!(
        err_low,
        Err(WarpStretchError::StretchRatioBelowMin { .. })
    ));

    let err_right_low = set.move_marker_timeline(WarpMarkerId(2), 2300, &policy);
    assert!(matches!(
        err_right_low,
        Err(WarpStretchError::StretchRatioBelowMin { .. })
    ));

    let tight_policy = WarpStretchPolicy {
        min_stretch_ratio: 0.5,
        max_stretch_ratio: 1.5,
        allow_boundary_clamp: false,
        ..WarpStretchPolicy::default()
    };
    let err_high = set.move_marker_timeline(WarpMarkerId(2), 1960, &tight_policy);
    assert!(matches!(
        err_high,
        Err(WarpStretchError::StretchRatioAboveMax { .. })
    ));
}

#[test]
fn locked_and_boundary_markers_are_protected() {
    let policy = WarpStretchPolicy::default();
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(
        set.remove_marker(WarpMarkerId(1)),
        Err(WarpStretchError::BoundaryAnchorProtected(WarpMarkerId(1)))
    );
    assert_eq!(
        set.move_marker_timeline(WarpMarkerId(99), 2000, &policy),
        Err(WarpStretchError::MarkerLocked(WarpMarkerId(99)))
    );

    let locked = WarpMarker {
        id: WarpMarkerId(5),
        source_tick: 960,
        timeline_tick: 1440,
        role: WarpAnchorRole::Internal,
        locked: true,
    };
    assert_eq!(set.insert_marker(locked, &policy), Ok(()));
    assert_eq!(
        set.remove_marker(WarpMarkerId(5)),
        Err(WarpStretchError::MarkerLocked(WarpMarkerId(5)))
    );
    assert!(set.locked_ids().contains(&WarpMarkerId(5)));
}

#[test]
fn piecewise_linear_mapping_round_trips() {
    let policy = WarpStretchPolicy::default();
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };
    let m2 = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 640,
        timeline_tick: 1440,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(set.insert_marker(m2, &policy), Ok(()));

    let tl = set.map_source_to_timeline(320);
    assert!(tl.is_ok());
    if let Ok(val) = tl {
        assert!((val - 960.0).abs() < 1e-6);
    }

    let src = set.map_timeline_to_source(960);
    assert!(src.is_ok());
    if let Ok(val) = src {
        assert!((val - 320.0).abs() < 1e-6);
    }
}

#[test]
fn crop_to_timeline_window_reanchors_and_trims_near_edges() {
    let policy = WarpStretchPolicy::default();
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };
    let m_out = WarpMarker {
        id: WarpMarkerId(2),
        source_tick: 100,
        timeline_tick: 580,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    let m_near = WarpMarker {
        id: WarpMarkerId(3),
        source_tick: 245,
        timeline_tick: 725,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    let m_in = WarpMarker {
        id: WarpMarkerId(4),
        source_tick: 960,
        timeline_tick: 1440,
        role: WarpAnchorRole::Internal,
        locked: false,
    };
    assert_eq!(set.insert_marker(m_out, &policy), Ok(()));
    assert_eq!(set.insert_marker(m_near, &policy), Ok(()));
    assert_eq!(set.insert_marker(m_in, &policy), Ok(()));

    let result =
        set.crop_to_timeline_window(720, 1920, WarpMarkerId(201), WarpMarkerId(202), &policy);
    assert!(result.is_ok());
    if let Ok((cropped, adjustments)) = result {
        assert_eq!(cropped.bounds.timeline_start_tick, 720);
        assert_eq!(cropped.bounds.timeline_end_tick, 1920);
        assert_eq!(cropped.bounds.source_start_tick, 240);
        assert_eq!(cropped.bounds.source_end_tick, 1440);
        assert!(cropped.markers.contains_key(&WarpMarkerId(4)));
        assert!(!cropped.markers.contains_key(&WarpMarkerId(2)));
        assert!(!cropped.markers.contains_key(&WarpMarkerId(3)));
        assert_eq!(adjustments.len(), 2);
        for adj in adjustments {
            assert_eq!(adj.reason, WarpClampReason::RemovedDuringCrop);
        }
        assert!(cropped.validate(&policy).is_ok());
    }
}

#[test]
fn detect_ratio_violations_reports_out_of_range_segments() {
    let mut set = match sample_set() {
        Ok(v) => v,
        Err(_) => return,
    };
    set.markers.insert(
        WarpMarkerId(2),
        WarpMarker {
            id: WarpMarkerId(2),
            source_tick: 960,
            timeline_tick: 600,
            role: WarpAnchorRole::Internal,
            locked: false,
        },
    );
    let policy = WarpStretchPolicy {
        min_stretch_ratio: 0.5,
        max_stretch_ratio: 1.5,
        ..WarpStretchPolicy::default()
    };
    let violations = set.detect_ratio_violations(&policy);
    assert!(violations.is_ok());
    if let Ok(list) = violations {
        assert_eq!(list.len(), 2);
        assert!(!list[0].within_limits);
        assert!(!list[1].within_limits);
    }
}

#[test]
fn error_display_is_simplified_chinese() {
    let err = WarpStretchError::StretchRatioAboveMax {
        left_id: WarpMarkerId(1),
        right_id: WarpMarkerId(2),
        ratio: 5.0,
        max_ratio: 4.0,
    };
    let msg = format!("{err}");
    assert!(msg.contains("区间拉伸比超过最大限幅"));
    assert!(msg.contains("5.0000"));
    assert!(msg.contains("4.0000"));
}
