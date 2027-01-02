use super::{
    ElasticWarpMap, QuantizeGridDivision, QuantizeSpec, TransientPreservationWindow,
    WarpMappingError, WarpMarker, WarpMarkerId, WarpMarkerKind, WarpStretchLimits,
    snap_beat_to_grid,
};

fn build_marker(
    id: u64,
    source_sample: u64,
    timeline_beat: f64,
    kind: WarpMarkerKind,
) -> WarpMarker {
    WarpMarker {
        id: WarpMarkerId(id),
        source_sample,
        timeline_beat,
        kind,
        transient_strength: match kind {
            WarpMarkerKind::TransientAnchor => 0.9,
            WarpMarkerKind::BoundaryAnchor | WarpMarkerKind::ManualAnchor => 0.0,
        },
        preservation_window: None,
        locked: false,
    }
}

fn build_base_map() -> Result<ElasticWarpMap, WarpMappingError> {
    let limits = WarpStretchLimits::standard();
    ElasticWarpMap::new(
        48_000,
        120.0,
        192_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 48_000, 2.0, WarpMarkerKind::ManualAnchor),
            build_marker(3, 96_000, 5.0, WarpMarkerKind::ManualAnchor),
            build_marker(4, 192_000, 8.0, WarpMarkerKind::BoundaryAnchor),
        ],
    )
}

#[test]
fn piecewise_affine_forward_and_inverse_roundtrip() -> Result<(), String> {
    let map = build_base_map().map_err(|e| e.to_string())?;
    assert_eq!(map.sample_rate_hz(), 48_000);
    assert!((map.base_bpm() - 120.0).abs() < 1e-9);
    assert_eq!(map.source_total_samples(), 192_000);
    assert_eq!(map.limits(), WarpStretchLimits::standard());
    assert!((map.total_timeline_beats().map_err(|e| e.to_string())? - 8.0).abs() < 1e-9);

    let segments = map.segments().map_err(|e| e.to_string())?;
    assert_eq!(segments.len(), 3);
    assert!((segments[0].stretch_ratio - 1.0).abs() < 1e-9);
    assert!((segments[1].stretch_ratio - 1.5).abs() < 1e-9);
    assert!((segments[2].stretch_ratio - 0.75).abs() < 1e-9);
    assert!((segments[1].effective_bpm - 80.0).abs() < 1e-9);
    assert!((segments[2].effective_bpm - 160.0).abs() < 1e-9);

    let probe_samples = [
        0.0, 12_000.0, 48_000.0, 72_000.0, 96_000.0, 144_000.0, 192_000.0,
    ];
    let expected_beats = [0.0, 0.5, 2.0, 3.5, 5.0, 6.5, 8.0];
    for (sample, expected_beat) in probe_samples.iter().zip(expected_beats.iter()) {
        let mapped_beat = map.map_source_to_beat(*sample).map_err(|e| e.to_string())?;
        assert!((mapped_beat - *expected_beat).abs() < 1e-9);
        let back_sample = map
            .map_beat_to_source(mapped_beat)
            .map_err(|e| e.to_string())?;
        assert!((back_sample - *sample).abs() < 1e-6);
    }

    let mid_ratio = map
        .stretch_ratio_at_source(60_000.0)
        .map_err(|e| e.to_string())?;
    assert!((mid_ratio - 1.5).abs() < 1e-9);
    let tail_rate = map.playback_rate_at_beat(6.0).map_err(|e| e.to_string())?;
    assert!((tail_rate - (1.0 / 0.75)).abs() < 1e-9);
    Ok(())
}

#[test]
fn rejects_non_monotonic_and_stretch_bounds_violations() -> Result<(), String> {
    let limits = WarpStretchLimits::standard();
    let non_monotonic = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        limits,
        vec![
            build_marker(1, 0, 2.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 48_000, 1.5, WarpMarkerKind::BoundaryAnchor),
        ],
    );
    assert!(matches!(
        non_monotonic,
        Err(WarpMappingError::NonMonotonicMapping { .. })
    ));

    let too_stretched = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 24_000, 5.0, WarpMarkerKind::BoundaryAnchor),
        ],
    );
    assert!(matches!(
        too_stretched,
        Err(WarpMappingError::StretchRatioOutOfBounds { .. })
    ));

    let too_compressed = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 96_000, 0.5, WarpMarkerKind::BoundaryAnchor),
        ],
    );
    assert!(matches!(
        too_compressed,
        Err(WarpMappingError::StretchRatioOutOfBounds { .. })
    ));

    let too_short = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 32, 0.001, WarpMarkerKind::BoundaryAnchor),
        ],
    );
    assert!(matches!(
        too_short,
        Err(WarpMappingError::SegmentTooShort { .. })
    ));
    Ok(())
}

#[test]
fn transient_preservation_window_prevents_overlap_tear_and_overstretch() -> Result<(), String> {
    let win = TransientPreservationWindow::new(1_200, 2_400).map_err(|e| e.to_string())?;
    let limits = WarpStretchLimits::standard();

    let mut t1 = build_marker(2, 24_000, 1.0, WarpMarkerKind::TransientAnchor);
    t1.preservation_window = Some(win);
    let mut t2 = build_marker(3, 26_000, 1.0833333333, WarpMarkerKind::TransientAnchor);
    t2.preservation_window = Some(win);

    let overlap_res = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            t1,
            t2,
            build_marker(4, 96_000, 4.0, WarpMarkerKind::BoundaryAnchor),
        ],
    );
    assert!(matches!(
        overlap_res,
        Err(WarpMappingError::TransientWindowOverlap { .. })
    ));

    let mut map = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            t1,
            build_marker(4, 96_000, 4.0, WarpMarkerKind::BoundaryAnchor),
        ],
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(
        map.is_in_transient_preservation_window(23_500),
        Some(WarpMarkerId(2))
    );
    assert_eq!(map.is_in_transient_preservation_window(10_000), None);

    let tear_res = map.add_marker(build_marker(5, 25_000, 1.04, WarpMarkerKind::ManualAnchor));
    assert!(matches!(
        tear_res,
        Err(WarpMappingError::TransientWindowTear { .. })
    ));

    let overstretch_res = map.move_marker_beat(WarpMarkerId(2), 1.5);
    assert!(matches!(
        overstretch_res,
        Err(WarpMappingError::TransientWindowStretchViolation { .. })
    ));

    let (pre_guard, post_guard) = map
        .insert_transient_guard_anchors(WarpMarkerId(2), WarpMarkerId(10), WarpMarkerId(11))
        .map_err(|e| e.to_string())?;
    assert_eq!(pre_guard.source_sample, 22_800);
    assert_eq!(post_guard.source_sample, 26_400);

    let segments = map.segments().map_err(|e| e.to_string())?;
    let protected_segs: Vec<_> = segments
        .iter()
        .filter(|s| s.touches_transient_window)
        .collect();
    assert_eq!(protected_segs.len(), 2);
    for seg in protected_segs {
        assert!((seg.stretch_ratio - 1.0).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn quantize_grid_snap_supports_swing_strength_radius_and_clamping() -> Result<(), String> {
    let swing_spec = QuantizeSpec {
        division: QuantizeGridDivision::Sixteenth,
        swing_ratio: 0.6,
        strength: 1.0,
        snap_radius_beats: None,
        min_transient_strength: 0.5,
        preserve_locked: true,
        clamp_to_stretch_limits: true,
    };
    let snapped = snap_beat_to_grid(0.28, &swing_spec).map_err(|e| e.to_string())?;
    assert!((snapped - 0.30).abs() < 1e-9);

    let mut limits = WarpStretchLimits::standard();
    limits.enforce_protected_ratio = false;

    let mut locked_transient = build_marker(2, 24_000, 1.08, WarpMarkerKind::TransientAnchor);
    locked_transient.locked = true;

    let mut weak_transient = build_marker(3, 48_000, 2.09, WarpMarkerKind::TransientAnchor);
    weak_transient.transient_strength = 0.2;

    let far_transient = build_marker(4, 72_000, 3.12, WarpMarkerKind::TransientAnchor);
    let strong_transient = build_marker(5, 96_000, 4.04, WarpMarkerKind::TransientAnchor);

    let mut map = ElasticWarpMap::new(
        48_000,
        120.0,
        144_000,
        limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            locked_transient,
            weak_transient,
            far_transient,
            strong_transient,
            build_marker(6, 144_000, 6.0, WarpMarkerKind::BoundaryAnchor),
        ],
    )
    .map_err(|e| e.to_string())?;

    let spec = QuantizeSpec {
        division: QuantizeGridDivision::Quarter,
        swing_ratio: 0.5,
        strength: 0.5,
        snap_radius_beats: Some(0.08),
        min_transient_strength: 0.5,
        preserve_locked: true,
        clamp_to_stretch_limits: true,
    };
    let report = map.quantize_transients(&spec).map_err(|e| e.to_string())?;
    assert!(report.skipped_locked.contains(&WarpMarkerId(2)));
    assert!(report.skipped_below_threshold.contains(&WarpMarkerId(3)));
    assert!(report.skipped_out_of_radius.contains(&WarpMarkerId(4)));
    assert_eq!(report.changes.len(), 1);
    assert_eq!(report.changes[0].id, WarpMarkerId(5));
    assert!((report.changes[0].target_grid_beat - 4.0).abs() < 1e-9);
    assert!((report.changes[0].applied_beat - 4.02).abs() < 1e-9);
    assert!(!report.changes[0].clamped);

    let mut tight_limits = WarpStretchLimits::standard();
    tight_limits.min_stretch_ratio = 0.95;
    tight_limits.max_stretch_ratio = 1.05;
    tight_limits.protected_min_ratio = 0.95;
    tight_limits.protected_max_ratio = 1.05;

    let mut clamp_map = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        tight_limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 48_000, 2.08, WarpMarkerKind::TransientAnchor),
            build_marker(3, 96_000, 4.0, WarpMarkerKind::BoundaryAnchor),
        ],
    )
    .map_err(|e| e.to_string())?;

    let clamp_spec = QuantizeSpec {
        division: QuantizeGridDivision::Half,
        swing_ratio: 0.5,
        strength: 1.0,
        snap_radius_beats: None,
        min_transient_strength: 0.5,
        preserve_locked: true,
        clamp_to_stretch_limits: true,
    };
    let clamp_report = clamp_map
        .quantize_transients(&clamp_spec)
        .map_err(|e| e.to_string())?;
    assert_eq!(clamp_report.changes.len(), 1);
    assert!(!clamp_report.changes[0].clamped);
    assert!((clamp_report.changes[0].applied_beat - 2.0).abs() < 1e-9);

    let mut clamp_trigger_map = ElasticWarpMap::new(
        48_000,
        120.0,
        96_000,
        tight_limits,
        vec![
            build_marker(1, 0, 0.0, WarpMarkerKind::BoundaryAnchor),
            build_marker(2, 24_000, 1.04, WarpMarkerKind::TransientAnchor),
            build_marker(3, 96_000, 4.0, WarpMarkerKind::BoundaryAnchor),
        ],
    )
    .map_err(|e| e.to_string())?;

    let clamp_trigger_spec = QuantizeSpec {
        division: QuantizeGridDivision::CustomBeats(0.75),
        swing_ratio: 0.5,
        strength: 1.0,
        snap_radius_beats: None,
        min_transient_strength: 0.5,
        preserve_locked: true,
        clamp_to_stretch_limits: true,
    };
    let triggered = clamp_trigger_map
        .quantize_transients(&clamp_trigger_spec)
        .map_err(|e| e.to_string())?;
    assert_eq!(triggered.changes.len(), 1);
    assert!(triggered.changes[0].clamped);
    assert!((triggered.changes[0].applied_beat - 0.95).abs() < 1e-9);
    Ok(())
}

#[test]
fn marker_lifecycle_locking_and_chinese_error_messages() -> Result<(), String> {
    let mut map = build_base_map().map_err(|e| e.to_string())?;
    map.set_marker_locked(WarpMarkerId(2), true)
        .map_err(|e| e.to_string())?;

    let locked_move = map.move_marker_beat(WarpMarkerId(2), 2.2);
    assert!(matches!(
        locked_move,
        Err(WarpMappingError::MarkerLocked { .. })
    ));

    let locked_remove = map.remove_marker(WarpMarkerId(2));
    assert!(matches!(
        locked_remove,
        Err(WarpMappingError::MarkerLocked { .. })
    ));

    map.set_marker_locked(WarpMarkerId(2), false)
        .map_err(|e| e.to_string())?;
    let removed = map
        .remove_marker(WarpMarkerId(2))
        .map_err(|e| e.to_string())?;
    assert_eq!(removed.id, WarpMarkerId(2));
    assert!(map.marker_by_id(WarpMarkerId(2)).is_none());

    let divisions = [
        QuantizeGridDivision::Whole,
        QuantizeGridDivision::Half,
        QuantizeGridDivision::Quarter,
        QuantizeGridDivision::Eighth,
        QuantizeGridDivision::Sixteenth,
        QuantizeGridDivision::ThirtySecond,
        QuantizeGridDivision::TripletQuarter,
        QuantizeGridDivision::TripletEighth,
        QuantizeGridDivision::TripletSixteenth,
        QuantizeGridDivision::CustomBeats(0.5),
    ];
    for div in divisions {
        let step = div.step_beats().map_err(|e| e.to_string())?;
        assert!(step > 0.0);
    }

    let errors = [
        WarpMappingError::InvalidSampleRate { sample_rate_hz: 0 },
        WarpMappingError::InvalidBaseBpm { base_bpm: 0.0 },
        WarpMappingError::InvalidClipDuration {
            source_total_samples: 0,
        },
        WarpMappingError::InvalidStretchLimits,
        WarpMappingError::NonFiniteValue,
        WarpMappingError::DuplicateMarkerId {
            id: WarpMarkerId(1),
        },
        WarpMappingError::MarkerNotFound {
            id: WarpMarkerId(9),
        },
        WarpMappingError::MarkerLocked {
            id: WarpMarkerId(2),
        },
        WarpMappingError::SourceSampleOutOfRange {
            sample: 10,
            total_samples: 5,
        },
        WarpMappingError::TimelineBeatNegative { beat: -1.0 },
        WarpMappingError::NonMonotonicMapping {
            prev_id: WarpMarkerId(1),
            next_id: WarpMarkerId(2),
        },
        WarpMappingError::StretchRatioOutOfBounds {
            start_id: WarpMarkerId(1),
            end_id: WarpMarkerId(2),
            ratio: 5.0,
            min_ratio: 0.25,
            max_ratio: 4.0,
        },
        WarpMappingError::SegmentTooShort {
            start_id: WarpMarkerId(1),
            end_id: WarpMarkerId(2),
        },
        WarpMappingError::TransientWindowOverlap {
            left_id: WarpMarkerId(1),
            right_id: WarpMarkerId(2),
        },
        WarpMappingError::TransientWindowTear {
            transient_id: WarpMarkerId(1),
            offending_id: WarpMarkerId(2),
        },
        WarpMappingError::TransientWindowStretchViolation {
            transient_id: WarpMarkerId(1),
            ratio: 1.5,
            min_ratio: 0.9,
            max_ratio: 1.1,
        },
        WarpMappingError::InvalidTransientStrength { strength: 1.5 },
        WarpMappingError::InvalidPreservationWindow,
        WarpMappingError::InsufficientMarkers,
        WarpMappingError::InvalidQuantizeGrid,
        WarpMappingError::QueryOutOfRange,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}

#[test]
fn query_out_of_range_and_non_finite_rejected() -> Result<(), String> {
    let map = build_base_map().map_err(|e| e.to_string())?;
    assert!(matches!(
        map.map_source_to_beat(-1.0),
        Err(WarpMappingError::QueryOutOfRange)
    ));
    assert!(matches!(
        map.map_source_to_beat(200_000.0),
        Err(WarpMappingError::QueryOutOfRange)
    ));
    assert!(matches!(
        map.map_beat_to_source(-0.5),
        Err(WarpMappingError::QueryOutOfRange)
    ));
    assert!(matches!(
        map.map_beat_to_source(9.0),
        Err(WarpMappingError::QueryOutOfRange)
    ));
    assert!(matches!(
        map.map_source_to_beat(f64::NAN),
        Err(WarpMappingError::NonFiniteValue)
    ));
    assert!(matches!(
        map.map_beat_to_source(f64::INFINITY),
        Err(WarpMappingError::NonFiniteValue)
    ));
    Ok(())
}
