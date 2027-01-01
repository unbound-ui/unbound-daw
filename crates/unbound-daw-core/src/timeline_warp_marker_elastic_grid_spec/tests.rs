use super::{
    BoundaryExtrapolationPolicy, StretchSeverity, TransientCandidate, TransientSnapPolicy,
    WarpDragMode, WarpGridConfig, WarpGridMap, WarpMarker, WarpMarkerId, WarpSpecError,
};

fn sample_markers_nominal() -> Vec<WarpMarker> {
    vec![
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 0,
            timeline_tick: 0,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(2),
            source_sample: 24_000,
            timeline_tick: 960,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(3),
            source_sample: 48_000,
            timeline_tick: 1920,
            locked: false,
        },
    ]
}

fn assert_close(actual: f64, want: f64, tol: f64) {
    let diff = (actual - want).abs();
    assert!(
        diff <= tol,
        "actual={} want={} diff={} tol={}",
        actual,
        want,
        diff,
        tol
    );
}

#[test]
fn config_validation_and_nominal_rates() {
    let cfg = WarpGridConfig::default();
    assert!(cfg.validate().is_ok());
    assert_close(cfg.nominal_ticks_per_sample(), 0.04, 1e-12);
    assert_close(cfg.nominal_samples_per_tick(), 25.0, 1e-12);

    let mut bad_sr = cfg;
    bad_sr.sample_rate_hz = 0;
    assert!(matches!(
        bad_sr.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));

    let mut bad_tpq = cfg;
    bad_tpq.ticks_per_quarter = 0;
    assert!(matches!(
        bad_tpq.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));

    let mut bad_bpm = cfg;
    bad_bpm.base_tempo_bpm = -10.0;
    assert!(matches!(
        bad_bpm.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));

    let mut bad_ratio = cfg;
    bad_ratio.min_stretch_ratio = 2.0;
    bad_ratio.max_stretch_ratio = 1.0;
    assert!(matches!(
        bad_ratio.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));

    let mut bad_warn = cfg;
    bad_warn.warn_min_stretch_ratio = 3.0;
    bad_warn.warn_max_stretch_ratio = 2.0;
    assert!(matches!(
        bad_warn.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));

    let mut bad_gap = cfg;
    bad_gap.min_marker_tick_gap = 0;
    assert!(matches!(
        bad_gap.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));

    let mut bad_sample_gap = cfg;
    bad_sample_gap.min_marker_sample_gap = 0;
    assert!(matches!(
        bad_sample_gap.validate(),
        Err(WarpSpecError::InvalidConfig(_))
    ));
}

#[test]
fn monotonic_and_duplicate_marker_validation() {
    let cfg = WarpGridConfig::default();

    assert!(matches!(
        WarpGridMap::new(cfg, Vec::new()),
        Err(WarpSpecError::EmptyMarkers)
    ));

    let dup = vec![
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 0,
            timeline_tick: 0,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 24_000,
            timeline_tick: 960,
            locked: false,
        },
    ];
    assert!(matches!(
        WarpGridMap::new(cfg, dup),
        Err(WarpSpecError::DuplicateMarkerId(WarpMarkerId(1)))
    ));

    let bad_sample = vec![
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 1000,
            timeline_tick: 0,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(2),
            source_sample: 1000,
            timeline_tick: 960,
            locked: false,
        },
    ];
    assert!(matches!(
        WarpGridMap::new(cfg, bad_sample),
        Err(WarpSpecError::NonMonotonicSourceSample { .. })
    ));

    let bad_tick = vec![
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 0,
            timeline_tick: 960,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(2),
            source_sample: 24_000,
            timeline_tick: 960,
            locked: false,
        },
    ];
    assert!(matches!(
        WarpGridMap::new(cfg, bad_tick),
        Err(WarpSpecError::NonMonotonicTimelineTick { .. })
    ));
}

#[test]
fn stretch_ratio_analysis_warnings_and_strict_bounds() {
    let cfg = WarpGridConfig::default();
    let markers = vec![
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 0,
            timeline_tick: 0,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(2),
            source_sample: 24_000,
            timeline_tick: 384,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(3),
            source_sample: 48_000,
            timeline_tick: 2784,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(4),
            source_sample: 72_000,
            timeline_tick: 7584,
            locked: false,
        },
    ];

    let Ok(map) = WarpGridMap::new(cfg, markers) else {
        assert!(false, "有效锚点构造不应失败");
        return;
    };

    assert_eq!(map.config().sample_rate_hz, 48_000);
    assert_eq!(map.markers().len(), 4);
    assert!(map.marker_by_id(WarpMarkerId(2)).is_some());

    let segments = map.analyze_segments();
    assert_eq!(segments.len(), 3);

    assert_eq!(segments[0].left_marker_id, WarpMarkerId(1));
    assert_eq!(segments[0].right_marker_id, WarpMarkerId(2));
    assert_eq!(segments[0].source_delta_samples, 24_000);
    assert_eq!(segments[0].timeline_delta_ticks, 384);
    assert_close(segments[0].raw_stretch_ratio, 0.4, 1e-6);
    assert_close(segments[0].effective_stretch_ratio, 0.4, 1e-6);
    assert_eq!(segments[0].severity, StretchSeverity::WarningLow);

    assert_close(segments[1].raw_stretch_ratio, 2.5, 1e-6);
    assert_eq!(segments[1].severity, StretchSeverity::WarningHigh);

    assert_close(segments[2].raw_stretch_ratio, 5.0, 1e-6);
    assert_close(segments[2].effective_stretch_ratio, 4.0, 1e-6);
    assert_eq!(segments[2].severity, StretchSeverity::ClampedHigh);

    assert_eq!(map.warnings().len(), 3);
    assert!(matches!(
        map.validate_strict_stretch_bounds(),
        Err(WarpSpecError::StretchRatioOutOfBounds {
            left_id: WarpMarkerId(3),
            right_id: WarpMarkerId(4),
            ..
        })
    ));

    let Ok(nominal_map) = WarpGridMap::new(cfg, sample_markers_nominal()) else {
        assert!(false, "基准锚点构造不应失败");
        return;
    };
    assert!(nominal_map.validate_strict_stretch_bounds().is_ok());
    assert!(nominal_map.warnings().is_empty());
}

#[test]
fn bidirectional_piecewise_interpolation_and_boundary_policies() {
    let markers = vec![
        WarpMarker {
            id: WarpMarkerId(1),
            source_sample: 24_000,
            timeline_tick: 1000,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(2),
            source_sample: 48_000,
            timeline_tick: 2920,
            locked: false,
        },
        WarpMarker {
            id: WarpMarkerId(3),
            source_sample: 72_000,
            timeline_tick: 3400,
            locked: false,
        },
    ];

    let cfg_nominal = WarpGridConfig {
        boundary_policy: BoundaryExtrapolationPolicy::NominalRate,
        ..WarpGridConfig::default()
    };
    let Ok(map_nominal) = WarpGridMap::new(cfg_nominal, markers.clone()) else {
        assert!(false, "构造失败");
        return;
    };

    let Ok(mid_tick) = map_nominal.source_sample_to_timeline_tick(36_000.0) else {
        assert!(false, "插值失败");
        return;
    };
    assert_close(mid_tick, 1960.0, 1e-6);

    let Ok(mid_sample) = map_nominal.timeline_tick_to_source_sample(1960.0) else {
        assert!(false, "反查失败");
        return;
    };
    assert_close(mid_sample, 36_000.0, 1e-6);

    let Ok(before_tick) = map_nominal.source_sample_to_timeline_tick(0.0) else {
        assert!(false, "左外延失败");
        return;
    };
    assert_close(before_tick, 40.0, 1e-6);

    let Ok(after_tick) = map_nominal.source_sample_to_timeline_tick(96_000.0) else {
        assert!(false, "右外延失败");
        return;
    };
    assert_close(after_tick, 4360.0, 1e-6);

    let Ok(after_sample) = map_nominal.timeline_tick_to_source_sample(4360.0) else {
        assert!(false, "右外延反查失败");
        return;
    };
    assert_close(after_sample, 96_000.0, 1e-6);

    let cfg_nearest = WarpGridConfig {
        boundary_policy: BoundaryExtrapolationPolicy::NearestSegmentRate,
        ..WarpGridConfig::default()
    };
    let Ok(map_nearest) = WarpGridMap::new(cfg_nearest, markers.clone()) else {
        assert!(false, "构造失败");
        return;
    };
    let Ok(nearest_before) = map_nearest.source_sample_to_timeline_tick(12_000.0) else {
        assert!(false, "临近段左外延失败");
        return;
    };
    assert_close(nearest_before, 40.0, 1e-6);

    let Ok(nearest_after) = map_nearest.source_sample_to_timeline_tick(96_000.0) else {
        assert!(false, "临近段右外延失败");
        return;
    };
    assert_close(nearest_after, 3880.0, 1e-6);

    let cfg_clamp = WarpGridConfig {
        boundary_policy: BoundaryExtrapolationPolicy::ClampToBoundary,
        ..WarpGridConfig::default()
    };
    let Ok(map_clamp) = WarpGridMap::new(cfg_clamp, markers) else {
        assert!(false, "构造失败");
        return;
    };
    let Ok(clamped_before) = map_clamp.source_sample_to_timeline_tick(0.0) else {
        assert!(false, "钳位左边界失败");
        return;
    };
    assert_close(clamped_before, 1000.0, 1e-6);
    let Ok(clamped_after) = map_clamp.timeline_tick_to_source_sample(9999.0) else {
        assert!(false, "钳位右边界失败");
        return;
    };
    assert_close(clamped_after, 72_000.0, 1e-6);

    assert!(matches!(
        map_clamp.source_sample_to_timeline_tick(-1.0),
        Err(WarpSpecError::InvalidQueryValue(_))
    ));
    assert!(matches!(
        map_clamp.timeline_tick_to_source_sample(f64::NAN),
        Err(WarpSpecError::InvalidQueryValue(_))
    ));
}

#[test]
fn drag_single_and_ripple_collision_stretch_and_lock() {
    let cfg = WarpGridConfig {
        min_marker_tick_gap: 10,
        ..WarpGridConfig::default()
    };
    let Ok(mut map) = WarpGridMap::new(cfg, sample_markers_nominal()) else {
        assert!(false, "构造失败");
        return;
    };

    let Ok((min_t, max_t)) = map.allowed_tick_range_for_drag(WarpMarkerId(2), WarpDragMode::Single)
    else {
        assert!(false, "范围计算失败");
        return;
    };
    assert_eq!(min_t, 240);
    assert_eq!(max_t, 1680);

    let Ok(preview_stretch) = map.preview_drag_marker(WarpMarkerId(2), 1800, WarpDragMode::Single)
    else {
        assert!(false, "预览失败");
        return;
    };
    assert_eq!(preview_stretch.applied_tick, 1680);
    assert!(!preview_stretch.clamped_by_collision);
    assert!(preview_stretch.clamped_by_stretch_limit);
    assert_eq!(preview_stretch.affected_marker_ids.len(), 1);
    assert!(!preview_stretch.warnings.is_empty());

    let Ok(preview_collision) =
        map.preview_drag_marker(WarpMarkerId(2), 2000, WarpDragMode::Single)
    else {
        assert!(false, "碰撞预览失败");
        return;
    };
    assert_eq!(preview_collision.applied_tick, 1680);
    assert!(preview_collision.clamped_by_collision);

    let Ok(applied_ripple) =
        map.apply_drag_marker(WarpMarkerId(2), 1440, WarpDragMode::RippleAfter)
    else {
        assert!(false, "连锁拖拽失败");
        return;
    };
    assert_eq!(applied_ripple.applied_tick, 1440);
    assert_eq!(applied_ripple.delta_tick, 480);
    assert_eq!(applied_ripple.affected_marker_ids.len(), 2);
    assert!(
        applied_ripple
            .affected_marker_ids
            .contains(&WarpMarkerId(2))
    );
    assert!(
        applied_ripple
            .affected_marker_ids
            .contains(&WarpMarkerId(3))
    );
    assert_eq!(map.markers()[1].timeline_tick, 1440);
    assert_eq!(map.markers()[2].timeline_tick, 2400);

    assert!(map.set_marker_locked(WarpMarkerId(3), true).is_ok());
    assert!(matches!(
        map.apply_drag_marker(WarpMarkerId(2), 1500, WarpDragMode::RippleAfter),
        Err(WarpSpecError::MarkerLocked(WarpMarkerId(3)))
    ));
    assert!(
        map.apply_drag_marker(WarpMarkerId(2), 1200, WarpDragMode::Single)
            .is_ok()
    );
    assert!(matches!(
        map.apply_drag_marker(WarpMarkerId(3), 2500, WarpDragMode::Single),
        Err(WarpSpecError::MarkerLocked(WarpMarkerId(3)))
    ));
    assert!(matches!(
        map.apply_drag_marker(WarpMarkerId(99), 1000, WarpDragMode::Single),
        Err(WarpSpecError::MarkerNotFound(WarpMarkerId(99)))
    ));
}

#[test]
fn insert_and_remove_marker_lifecycle() {
    let cfg = WarpGridConfig::default();
    let Ok(mut map) = WarpGridMap::new(cfg, sample_markers_nominal()) else {
        assert!(false, "构造失败");
        return;
    };

    let inserted = WarpMarker {
        id: WarpMarkerId(10),
        source_sample: 12_000,
        timeline_tick: 480,
        locked: false,
    };
    let Ok(pos) = map.insert_marker(inserted) else {
        assert!(false, "插入锚点失败");
        return;
    };
    assert_eq!(pos, 1);
    assert_eq!(map.markers().len(), 4);

    assert!(matches!(
        map.insert_marker(inserted),
        Err(WarpSpecError::DuplicateMarkerId(WarpMarkerId(10)))
    ));

    let Ok(removed) = map.remove_marker(WarpMarkerId(10)) else {
        assert!(false, "删除锚点失败");
        return;
    };
    assert_eq!(removed.id, WarpMarkerId(10));
    assert_eq!(map.markers().len(), 3);

    assert!(map.remove_marker(WarpMarkerId(3)).is_ok());
    assert!(map.remove_marker(WarpMarkerId(2)).is_ok());
    assert!(matches!(
        map.remove_marker(WarpMarkerId(1)),
        Err(WarpSpecError::CannotRemoveLastMarker(WarpMarkerId(1)))
    ));
}

#[test]
fn transient_snap_to_nearest_grid_and_quantize_markers() {
    let cfg = WarpGridConfig::default();
    let Ok(mut map) = WarpGridMap::new(cfg, sample_markers_nominal()) else {
        assert!(false, "构造失败");
        return;
    };

    let policy = TransientSnapPolicy {
        grid_step_ticks: 240,
        max_snap_distance_ticks: 80,
        min_transient_strength: 0.5,
        snap_strength: 1.0,
        respect_stretch_limits: true,
    };

    let candidates = vec![
        TransientCandidate {
            source_sample: 6_500,
            strength: 0.9,
        },
        TransientCandidate {
            source_sample: 15_000,
            strength: 0.2,
        },
        TransientCandidate {
            source_sample: 18_500,
            strength: 0.85,
        },
    ];

    let Ok(snapped) = map.snap_transients_to_grid(&candidates, &policy) else {
        assert!(false, "瞬态吸附失败");
        return;
    };
    assert_eq!(snapped.len(), 3);

    assert_eq!(snapped[0].original_tick, 260);
    assert_eq!(snapped[0].nearest_grid_tick, 240);
    assert_eq!(snapped[0].snapped_tick, 240);
    assert_eq!(snapped[0].delta_ticks, -20);
    assert!(snapped[0].snapped);
    assert!(!snapped[0].clamped_by_constraints);

    assert_eq!(snapped[1].original_tick, 600);
    assert_eq!(snapped[1].snapped_tick, 600);
    assert!(!snapped[1].snapped);

    assert_eq!(snapped[2].original_tick, 740);
    assert_eq!(snapped[2].nearest_grid_tick, 720);
    assert_eq!(snapped[2].snapped_tick, 720);
    assert!(snapped[2].snapped);

    let Ok(new_ids) = map.quantize_transients_as_markers(&candidates, &policy, 100) else {
        assert!(false, "量化插入锚点失败");
        return;
    };
    assert_eq!(new_ids, vec![WarpMarkerId(100), WarpMarkerId(101)]);
    assert_eq!(map.markers().len(), 5);
    assert!(map.validate_strict_stretch_bounds().is_ok());

    let bad_policy = TransientSnapPolicy {
        grid_step_ticks: 0,
        ..policy
    };
    assert!(matches!(
        map.snap_transients_to_grid(&candidates, &bad_policy),
        Err(WarpSpecError::InvalidSnapPolicy(_))
    ));
}

#[test]
fn error_messages_are_chinese() {
    let errors = vec![
        WarpSpecError::InvalidConfig("测试".to_string()),
        WarpSpecError::EmptyMarkers,
        WarpSpecError::DuplicateMarkerId(WarpMarkerId(1)),
        WarpSpecError::NonMonotonicSourceSample {
            prev_sample: 10,
            next_sample: 5,
            min_gap: 1,
        },
        WarpSpecError::NonMonotonicTimelineTick {
            prev_tick: 10,
            next_tick: 5,
            min_gap: 1,
        },
        WarpSpecError::MarkerNotFound(WarpMarkerId(7)),
        WarpSpecError::MarkerLocked(WarpMarkerId(7)),
        WarpSpecError::CannotRemoveLastMarker(WarpMarkerId(1)),
        WarpSpecError::StretchRatioOutOfBounds {
            left_id: WarpMarkerId(1),
            right_id: WarpMarkerId(2),
            ratio: 5.0,
            min_ratio: 0.25,
            max_ratio: 4.0,
        },
        WarpSpecError::InvalidQueryValue("非法".to_string()),
        WarpSpecError::InvalidTransient("非法".to_string()),
        WarpSpecError::InvalidSnapPolicy("非法".to_string()),
        WarpSpecError::NumericOverflow("溢出".to_string()),
    ];

    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
