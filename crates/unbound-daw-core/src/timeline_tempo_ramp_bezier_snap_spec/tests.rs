use super::{
    BezierTempoRampSegment, SampleSnapPolicy, TempoMonotonicityPolicy, TempoRampId,
    TempoRampSpecConfig, TempoRampSpecError, analyze_bezier_extrema, audit_tempo_ramp_track,
    clamp_ramp_extrema, evaluate_bpm_at_tick, integrate_segment_seconds, snap_sample_position,
    validate_segment_monotonicity, verify_tick_sample_roundtrip,
};

#[test]
fn constant_tempo_bezier_matches_exact_sample_duration() -> Result<(), TempoRampSpecError> {
    let config = TempoRampSpecConfig::default();
    let seg = BezierTempoRampSegment {
        id: TempoRampId(1),
        start_tick: 0,
        end_tick: 960 * 4,
        start_bpm: 120.0,
        end_bpm: 120.0,
        ctrl1_x: 0.25,
        ctrl1_bpm: 120.0,
        ctrl2_x: 0.75,
        ctrl2_bpm: 120.0,
    };

    let (seconds, quad_err) = integrate_segment_seconds(&seg, &config)?;
    assert!((seconds - 2.0).abs() < 1e-12);
    assert!(quad_err < 1e-9);

    let mid_bpm = evaluate_bpm_at_tick(&seg, 960 * 2)?;
    assert!((mid_bpm - 120.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn linear_tempo_ramp_matches_logarithmic_analytical_integral() -> Result<(), TempoRampSpecError> {
    let config = TempoRampSpecConfig {
        monotonicity_policy: TempoMonotonicityPolicy::StrictTimeAndTempoMonotonic,
        ..TempoRampSpecConfig::default()
    };
    let seg = BezierTempoRampSegment {
        id: TempoRampId(2),
        start_tick: 0,
        end_tick: 960 * 4,
        start_bpm: 60.0,
        end_bpm: 120.0,
        ctrl1_x: 1.0 / 3.0,
        ctrl1_bpm: 80.0,
        ctrl2_x: 2.0 / 3.0,
        ctrl2_bpm: 100.0,
    };

    let (seconds, quad_err) = integrate_segment_seconds(&seg, &config)?;
    let expected = 4.0 * 60.0 * (120.0_f64 / 60.0_f64).ln() / (120.0 - 60.0);
    assert!((seconds - expected).abs() < 1e-9);
    assert!(quad_err <= config.max_integration_error_samples);
    Ok(())
}

#[test]
fn overshoot_extremum_detected_and_clamped_cleanly() -> Result<(), TempoRampSpecError> {
    let strict_config = TempoRampSpecConfig {
        min_bpm: 40.0,
        max_bpm: 240.0,
        monotonicity_policy: TempoMonotonicityPolicy::StrictTimeAndTempoMonotonic,
        ..TempoRampSpecConfig::default()
    };
    let overshoot_seg = BezierTempoRampSegment {
        id: TempoRampId(3),
        start_tick: 0,
        end_tick: 1920,
        start_bpm: 100.0,
        end_bpm: 140.0,
        ctrl1_x: 0.3,
        ctrl1_bpm: 280.0,
        ctrl2_x: 0.7,
        ctrl2_bpm: 80.0,
    };

    let raw_extrema = analyze_bezier_extrema(&overshoot_seg, &strict_config)?;
    assert!(raw_extrema.has_interior_extremum);
    assert!(raw_extrema.exceeds_endpoint_envelope);

    let err = validate_segment_monotonicity(&overshoot_seg, &strict_config);
    assert!(matches!(
        err,
        Err(TempoRampSpecError::TempoNotMonotonic { .. })
    ));

    let clamped = clamp_ramp_extrema(&overshoot_seg, &strict_config)?;
    assert!(clamped.was_clamped);
    assert!(!clamped.after_extrema.exceeds_endpoint_envelope);
    assert!(!clamped.after_extrema.exceeds_config_bounds);

    let validated = validate_segment_monotonicity(&clamped.segment, &strict_config)?;
    assert!(validated.min_bpm >= 100.0 - 1e-9);
    assert!(validated.max_bpm <= 140.0 + 1e-9);
    Ok(())
}

#[test]
fn rejects_out_of_range_time_control_points() {
    let config = TempoRampSpecConfig::default();
    let bad_seg = BezierTempoRampSegment {
        id: TempoRampId(4),
        start_tick: 0,
        end_tick: 960,
        start_bpm: 120.0,
        end_bpm: 130.0,
        ctrl1_x: 1.25,
        ctrl1_bpm: 123.0,
        ctrl2_x: 0.75,
        ctrl2_bpm: 127.0,
    };

    let res = validate_segment_monotonicity(&bad_seg, &config);
    assert!(matches!(
        res,
        Err(TempoRampSpecError::ControlPointXOutOfRange { id, .. }) if id == TempoRampId(4)
    ));
}

#[test]
fn rejects_non_monotonic_time_axis_and_reports_chinese_error() {
    let config = TempoRampSpecConfig::default();
    let seg = BezierTempoRampSegment {
        id: TempoRampId(5),
        start_tick: 0,
        end_tick: 960,
        start_bpm: 100.0,
        end_bpm: 120.0,
        ctrl1_x: 1.0,
        ctrl1_bpm: 105.0,
        ctrl2_x: 0.0,
        ctrl2_bpm: 115.0,
    };

    let res = validate_segment_monotonicity(&seg, &config);
    match res {
        Err(err) => {
            assert!(matches!(
                err,
                TempoRampSpecError::TimeAxisNotMonotonic { .. }
            ));
            let msg = err.to_string();
            assert!(msg.contains("时间轴贝塞尔曲线不满足单调递增要求"));
        }
        Ok(_) => assert!(false),
    }
}

#[test]
fn multi_segment_track_audit_checks_continuity_and_block_alignment()
-> Result<(), TempoRampSpecError> {
    let config = TempoRampSpecConfig {
        snap_policy: SampleSnapPolicy::BlockAligned {
            block_size_samples: 64,
        },
        max_sample_drift_tolerance: 32.0,
        monotonicity_policy: TempoMonotonicityPolicy::StrictTimeAndTempoMonotonic,
        ..TempoRampSpecConfig::default()
    };

    let segments = [
        BezierTempoRampSegment {
            id: TempoRampId(10),
            start_tick: 0,
            end_tick: 1920,
            start_bpm: 90.0,
            end_bpm: 120.0,
            ctrl1_x: 0.3,
            ctrl1_bpm: 95.0,
            ctrl2_x: 0.7,
            ctrl2_bpm: 115.0,
        },
        BezierTempoRampSegment {
            id: TempoRampId(20),
            start_tick: 1920,
            end_tick: 3840,
            start_bpm: 120.0,
            end_bpm: 120.0,
            ctrl1_x: 0.25,
            ctrl1_bpm: 120.0,
            ctrl2_x: 0.75,
            ctrl2_bpm: 120.0,
        },
    ];

    let report = audit_tempo_ramp_track(&segments, &config)?;
    assert_eq!(report.segment_count, 2);
    assert_eq!(report.total_ticks, 3840);
    assert_eq!(report.total_snapped_samples % 64, 0);
    assert!(report.max_quadrature_error_samples <= config.max_integration_error_samples);
    assert!(report.max_boundary_drift_samples <= 32.0);
    assert!(report.segment_reports.contains_key(&TempoRampId(10)));
    assert!(report.segment_reports.contains_key(&TempoRampId(20)));
    assert!(report.clamped_ids.is_empty());
    Ok(())
}

#[test]
fn detects_discontinuous_timeline_and_tempo_boundary() {
    let config = TempoRampSpecConfig::default();
    let gap_segments = [
        BezierTempoRampSegment {
            id: TempoRampId(1),
            start_tick: 0,
            end_tick: 960,
            start_bpm: 100.0,
            end_bpm: 120.0,
            ctrl1_x: 0.3,
            ctrl1_bpm: 105.0,
            ctrl2_x: 0.7,
            ctrl2_bpm: 115.0,
        },
        BezierTempoRampSegment {
            id: TempoRampId(2),
            start_tick: 1000,
            end_tick: 1920,
            start_bpm: 120.0,
            end_bpm: 130.0,
            ctrl1_x: 0.3,
            ctrl1_bpm: 122.0,
            ctrl2_x: 0.7,
            ctrl2_bpm: 128.0,
        },
    ];
    let gap_res = audit_tempo_ramp_track(&gap_segments, &config);
    assert!(matches!(
        gap_res,
        Err(TempoRampSpecError::DiscontinuousTimeline { .. })
    ));

    let jump_segments = [
        gap_segments[0],
        BezierTempoRampSegment {
            id: TempoRampId(3),
            start_tick: 960,
            end_tick: 1920,
            start_bpm: 125.0,
            end_bpm: 130.0,
            ctrl1_x: 0.3,
            ctrl1_bpm: 126.0,
            ctrl2_x: 0.7,
            ctrl2_bpm: 129.0,
        },
    ];
    let jump_res = audit_tempo_ramp_track(&jump_segments, &config);
    assert!(matches!(
        jump_res,
        Err(TempoRampSpecError::DiscontinuousTempoBoundary { .. })
    ));
}

#[test]
fn tick_sample_roundtrip_and_snap_policies_are_accurate() -> Result<(), TempoRampSpecError> {
    let config = TempoRampSpecConfig::default();
    let seg = BezierTempoRampSegment {
        id: TempoRampId(99),
        start_tick: 480,
        end_tick: 480 + 960 * 3,
        start_bpm: 80.0,
        end_bpm: 140.0,
        ctrl1_x: 0.2,
        ctrl1_bpm: 90.0,
        ctrl2_x: 0.8,
        ctrl2_bpm: 135.0,
    };

    for tick in [480, 960, 1920, 2880, 480 + 960 * 3] {
        let (sample_pos, tick_err) = verify_tick_sample_roundtrip(&seg, tick, &config)?;
        assert!(sample_pos >= 0.0);
        assert!(tick_err < 1e-4);
    }

    assert_eq!(
        snap_sample_position(100.4, SampleSnapPolicy::NearestSample)?,
        100
    );
    assert_eq!(
        snap_sample_position(100.6, SampleSnapPolicy::NearestSample)?,
        101
    );
    assert_eq!(
        snap_sample_position(100.9, SampleSnapPolicy::FloorSample)?,
        100
    );
    assert_eq!(
        snap_sample_position(100.1, SampleSnapPolicy::CeilSample)?,
        101
    );
    assert_eq!(
        snap_sample_position(
            150.0,
            SampleSnapPolicy::BlockAligned {
                block_size_samples: 64
            }
        )?,
        128
    );
    Ok(())
}
