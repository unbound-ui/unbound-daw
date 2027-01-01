use super::{
    CompVersionSet, CompVersionSnapshot, CompingSpecError, CrossfadeCurve, CrossfadeSpec,
    GapBackfillPolicy, OverlapPolicy, SegmentOrigin, SliceAlignmentSpec, SnapMode, TakeSlice,
    TimelineClockSpec, align_slice_boundaries, clamp_crossfade_duration_ms,
    compute_snapshot_checksum, evaluate_equal_power_gains, resolve_comp_coverage,
    validate_comp_snapshot, validate_crossfade, validate_version_set,
};

fn default_clock() -> TimelineClockSpec {
    TimelineClockSpec {
        sample_rate_hz: 48_000,
        ppq: 480,
        bpm: 120.0,
    }
}

fn make_slice(slice_id: u64, lane_id: u64, start_tick: u64, end_tick: u64) -> TakeSlice {
    TakeSlice {
        slice_id,
        lane_id,
        start_tick,
        end_tick,
        source_offset_frames: 0,
        pre_handle_frames: 2_400,
        post_handle_frames: 2_400,
        zero_cross_offset_ms: 0.0,
        priority: 1,
    }
}

#[test]
fn align_slice_snaps_nearest_ceil_and_preserves_handles() {
    let mut slice = make_slice(1, 2, 115, 370);
    slice.zero_cross_offset_ms = 2.5;
    let spec = SliceAlignmentSpec {
        grid_ticks: 120,
        snap_mode: SnapMode::Nearest,
        max_zero_cross_radius_ms: 5.0,
    };
    let aligned = align_slice_boundaries(&slice, &spec);
    assert!(aligned.is_ok());
    if let Ok(a) = aligned {
        assert_eq!(a.aligned_start_tick, 120);
        assert_eq!(a.aligned_end_tick, 360);
        assert_eq!(a.pre_handle_frames, 2_400);
        assert_eq!(a.post_handle_frames, 2_400);
    }

    let ceil_spec = SliceAlignmentSpec {
        grid_ticks: 120,
        snap_mode: SnapMode::Ceil,
        max_zero_cross_radius_ms: 5.0,
    };
    let ceil_aligned = align_slice_boundaries(&slice, &ceil_spec);
    assert!(ceil_aligned.is_ok());
    if let Ok(a) = ceil_aligned {
        assert_eq!(a.aligned_start_tick, 120);
        assert_eq!(a.aligned_end_tick, 480);
    }
}

#[test]
fn align_slice_collapsing_range_expands_to_one_grid() {
    let slice = make_slice(2, 1, 10, 20);
    let spec = SliceAlignmentSpec {
        grid_ticks: 120,
        snap_mode: SnapMode::Floor,
        max_zero_cross_radius_ms: 5.0,
    };
    let aligned = align_slice_boundaries(&slice, &spec);
    assert!(aligned.is_ok());
    if let Ok(a) = aligned {
        assert_eq!(a.aligned_start_tick, 0);
        assert_eq!(a.aligned_end_tick, 120);
    }
}

#[test]
fn align_slice_rejects_excessive_zero_cross_offset() {
    let mut slice = make_slice(3, 1, 0, 480);
    slice.zero_cross_offset_ms = 6.2;
    let err = align_slice_boundaries(&slice, &SliceAlignmentSpec::default());
    assert!(matches!(
        err,
        Err(CompingSpecError::ZeroCrossRadiusExceeded { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("过零点吸附偏移"));
    }
}

#[test]
fn crossfade_equal_power_gains_preserve_unit_energy() {
    for step in 0..=16 {
        let pos = (step as f64) / 16.0;
        let gains = evaluate_equal_power_gains(pos);
        assert!(gains.is_ok());
        if let Ok(g) = gains {
            let energy = g.fade_out * g.fade_out + g.fade_in * g.fade_in;
            assert!((energy - 1.0).abs() <= 1e-5);
        }
    }
}

#[test]
fn crossfade_clamps_and_validates_slice_limit_and_handles() {
    assert!((clamp_crossfade_duration_ms(1.0, 100.0) - 2.0).abs() < 1e-9);
    assert!((clamp_crossfade_duration_ms(80.0, 200.0) - 50.0).abs() < 1e-9);
    assert!((clamp_crossfade_duration_ms(20.0, 16.0) - 8.0).abs() < 1e-9);

    let clock = default_clock();
    let left = make_slice(10, 1, 0, 480);
    let right = make_slice(11, 2, 480, 960);
    for curve in [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Linear,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::Logarithmic,
    ] {
        let cf = CrossfadeSpec {
            seam_tick: 480,
            duration_ms: 10.0,
            curve,
            require_handles: true,
        };
        assert_eq!(validate_crossfade(&left, &right, &cf, &clock), Ok(480));
    }

    let cf = CrossfadeSpec {
        seam_tick: 480,
        duration_ms: 10.0,
        curve: CrossfadeCurve::EqualPower,
        require_handles: true,
    };

    let short_right = make_slice(12, 2, 480, 492);
    let err = validate_crossfade(&left, &short_right, &cf, &clock);
    assert!(matches!(
        err,
        Err(CompingSpecError::CrossfadeExceedsSliceLimit { .. })
    ));

    let mut no_handle = make_slice(13, 2, 480, 960);
    no_handle.pre_handle_frames = 10;
    let err = validate_crossfade(&left, &no_handle, &cf, &clock);
    assert!(matches!(
        err,
        Err(CompingSpecError::InsufficientHandleFrames { .. })
    ));
}

#[test]
fn coverage_strict_exclusive_rejects_overlap() {
    let s1 = make_slice(1, 1, 0, 300);
    let s2 = make_slice(2, 2, 240, 480);
    let res = resolve_comp_coverage(
        0,
        480,
        &[s1, s2],
        OverlapPolicy::StrictExclusive,
        GapBackfillPolicy::RejectGaps,
        None,
    );
    assert!(matches!(
        res,
        Err(CompingSpecError::SelectionOverlapConflict { .. })
    ));
}

#[test]
fn coverage_priority_resolution_and_fallback_backfill() {
    let mut low = make_slice(1, 1, 0, 400);
    low.priority = 1;
    let mut high = make_slice(2, 2, 200, 600);
    high.priority = 5;
    let tail = make_slice(3, 1, 800, 960);

    let plan = resolve_comp_coverage(
        0,
        960,
        &[low, high, tail],
        OverlapPolicy::HigherPriorityWins,
        GapBackfillPolicy::FillFromFallbackLane,
        Some(99),
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.backfilled_gap_count, 1);
        assert_eq!(p.silence_gap_count, 0);
        assert_eq!(p.segments.len(), 4);
        assert_eq!(p.segments[0].slice_id, Some(1));
        assert_eq!(p.segments[1].slice_id, Some(2));
        assert_eq!(p.segments[2].origin, SegmentOrigin::FallbackBackfill);
        assert_eq!(p.segments[2].lane_id, Some(99));
        assert_eq!(p.segments[3].slice_id, Some(3));
    }
}

#[test]
fn coverage_reject_gaps_and_silence_mode() {
    let s1 = make_slice(1, 1, 0, 240);
    let s2 = make_slice(2, 1, 480, 960);
    let err = resolve_comp_coverage(
        0,
        960,
        &[s1, s2],
        OverlapPolicy::StrictExclusive,
        GapBackfillPolicy::RejectGaps,
        None,
    );
    assert!(matches!(
        err,
        Err(CompingSpecError::UncoveredGap {
            gap_start: 240,
            gap_end: 480
        })
    ));

    let plan = resolve_comp_coverage(
        0,
        960,
        &[s1, s2],
        OverlapPolicy::StrictExclusive,
        GapBackfillPolicy::LeaveSilence,
        None,
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.silence_gap_count, 1);
        assert_eq!(p.segments[1].origin, SegmentOrigin::SilenceGap);
    }
}

#[test]
fn snapshot_checksum_validation_and_tamper_detection() {
    let s1 = make_slice(1, 1, 0, 480);
    let s2 = make_slice(2, 2, 480, 960);
    let plan = resolve_comp_coverage(
        0,
        960,
        &[s1, s2],
        OverlapPolicy::StrictExclusive,
        GapBackfillPolicy::RejectGaps,
        None,
    );
    assert!(plan.is_ok());
    let segments = match plan {
        Ok(p) => p.segments,
        Err(_) => Vec::new(),
    };

    let mut snapshot = CompVersionSnapshot {
        track_id: 7,
        version_id: 1,
        clock: default_clock(),
        range_start_tick: 0,
        range_end_tick: 960,
        segments,
        seam_crossfades: vec![CrossfadeSpec {
            seam_tick: 480,
            duration_ms: 10.0,
            curve: CrossfadeCurve::EqualPower,
            require_handles: true,
        }],
        expected_checksum: 0,
    };
    let checksum = compute_snapshot_checksum(&snapshot);
    snapshot.expected_checksum = checksum;

    assert_eq!(validate_comp_snapshot(&snapshot), Ok(checksum));

    let mut tampered = snapshot.clone();
    tampered.seam_crossfades[0].duration_ms = 12.0;
    assert!(matches!(
        validate_comp_snapshot(&tampered),
        Err(CompingSpecError::ChecksumMismatch { .. })
    ));

    let set = CompVersionSet {
        track_id: 7,
        active_version_id: 1,
        versions: vec![snapshot],
    };
    let validated = validate_version_set(&set);
    assert!(validated.is_ok());
    if let Ok(map) = validated {
        assert_eq!(map.get(&1), Some(&checksum));
    }
}
