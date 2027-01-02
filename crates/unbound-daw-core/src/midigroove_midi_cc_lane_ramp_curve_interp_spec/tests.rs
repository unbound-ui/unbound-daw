use super::{
    CcEvent, CcLaneError, CcLaneResolution, CcLaneSnapshot, CcRampRequest, RampCurveMode,
    ThinningPolicy, authoritative_ppq, build_and_thin_cc_ramp, build_cc_ramp, evaluate_curve_unit,
    evaluate_ramp_value, sample_cc_value_at, thin_cc_events,
};

#[test]
fn ppq_matches_authoritative_960() {
    assert_eq!(authoritative_ppq(), 960);
}

#[test]
fn linear_ramp_builds_endpoints_and_midpoint() {
    let request = CcRampRequest {
        channel: 0,
        cc_number: 11,
        resolution: CcLaneResolution::Bits7,
        start_tick: 0,
        end_tick: 960,
        start_value: 0,
        end_value: 120,
        step_ticks: 240,
        curve: RampCurveMode::Linear,
    };
    let events = build_cc_ramp(&request).ok().unwrap_or_default();
    assert_eq!(
        events,
        vec![
            CcEvent { tick: 0, value: 0 },
            CcEvent {
                tick: 240,
                value: 30
            },
            CcEvent {
                tick: 480,
                value: 60
            },
            CcEvent {
                tick: 720,
                value: 90
            },
            CcEvent {
                tick: 960,
                value: 120
            },
        ]
    );
}

#[test]
fn exponential_and_logarithmic_curves_show_expected_curvature() {
    let exp_mid = evaluate_curve_unit(0.5, RampCurveMode::Exponential { curvature: 3.0 })
        .ok()
        .unwrap_or(-1.0);
    let log_mid = evaluate_curve_unit(0.5, RampCurveMode::Logarithmic { curvature: 3.0 })
        .ok()
        .unwrap_or(-1.0);
    assert!(exp_mid > 0.0 && exp_mid < 0.5);
    assert!(log_mid > 0.5 && log_mid < 1.0);

    let s_mid = evaluate_curve_unit(0.5, RampCurveMode::SCurve)
        .ok()
        .unwrap_or(-1.0);
    assert!((s_mid - 0.5).abs() < 1e-12);

    let step_low = evaluate_curve_unit(0.99, RampCurveMode::StepHold)
        .ok()
        .unwrap_or(-1.0);
    let step_high = evaluate_curve_unit(1.0, RampCurveMode::StepHold)
        .ok()
        .unwrap_or(-1.0);
    assert_eq!(step_low, 0.0);
    assert_eq!(step_high, 1.0);
}

#[test]
fn thinning_collapses_collinear_linear_ramp_to_two_endpoints() {
    let request = CcRampRequest {
        channel: 1,
        cc_number: 74,
        resolution: CcLaneResolution::Bits7,
        start_tick: 0,
        end_tick: 960,
        start_value: 0,
        end_value: 127,
        step_ticks: 16,
        curve: RampCurveMode::Linear,
    };
    let policy = ThinningPolicy {
        tolerance: 1.0,
        deduplicate_same_value: true,
        deduplicate_same_tick: true,
        preserve_step_edges: true,
        min_interval_ticks: 0,
    };
    let result = build_and_thin_cc_ramp(&request, &policy);
    assert!(result.is_ok());
    if let Ok(thinned) = result {
        assert_eq!(thinned.stats.output_count, 2);
        assert!(thinned.stats.removed_count > 50);
        assert!(thinned.stats.max_deviation <= 1.0);
        assert_eq!(thinned.events[0], CcEvent { tick: 0, value: 0 });
        assert_eq!(
            thinned.events[1],
            CcEvent {
                tick: 960,
                value: 127
            }
        );
    }
}

#[test]
fn thinning_preserves_exponential_curve_within_tolerance() {
    let request = CcRampRequest {
        channel: 2,
        cc_number: 1,
        resolution: CcLaneResolution::Bits14,
        start_tick: 0,
        end_tick: 1920,
        start_value: 0,
        end_value: 16_383,
        step_ticks: 30,
        curve: RampCurveMode::Exponential { curvature: 4.0 },
    };
    let policy = ThinningPolicy {
        tolerance: 120.0,
        deduplicate_same_value: true,
        deduplicate_same_tick: true,
        preserve_step_edges: true,
        min_interval_ticks: 0,
    };
    let result = build_and_thin_cc_ramp(&request, &policy);
    assert!(result.is_ok());
    if let Ok(thinned) = result {
        assert!(thinned.stats.output_count >= 3);
        assert!(thinned.stats.output_count < thinned.stats.input_count);
        assert!(thinned.stats.max_deviation <= 120.0);
    }
}

#[test]
fn thinning_deduplicates_same_tick_and_flat_runs_with_step_edge() {
    let events = vec![
        CcEvent { tick: 0, value: 20 },
        CcEvent { tick: 0, value: 24 },
        CcEvent {
            tick: 120,
            value: 24,
        },
        CcEvent {
            tick: 240,
            value: 24,
        },
        CcEvent {
            tick: 360,
            value: 96,
        },
        CcEvent {
            tick: 480,
            value: 96,
        },
    ];
    let policy = ThinningPolicy {
        tolerance: 0.0,
        deduplicate_same_value: true,
        deduplicate_same_tick: true,
        preserve_step_edges: true,
        min_interval_ticks: 0,
    };
    let result = thin_cc_events(&events, &policy);
    assert!(result.is_ok());
    if let Ok(thinned) = result {
        assert_eq!(
            thinned.events,
            vec![
                CcEvent { tick: 0, value: 24 },
                CcEvent {
                    tick: 240,
                    value: 24
                },
                CcEvent {
                    tick: 360,
                    value: 96
                },
                CcEvent {
                    tick: 480,
                    value: 96
                },
            ]
        );
    }
}

#[test]
fn snapshot_stores_multiple_lanes_and_samples_interpolated_value() {
    let mut snapshot = CcLaneSnapshot::new();
    let req_mod = CcRampRequest {
        channel: 0,
        cc_number: 1,
        resolution: CcLaneResolution::Bits7,
        start_tick: 0,
        end_tick: 960,
        start_value: 0,
        end_value: 100,
        step_ticks: 480,
        curve: RampCurveMode::Linear,
    };
    let req_expr = CcRampRequest {
        channel: 3,
        cc_number: 11,
        resolution: CcLaneResolution::Bits14,
        start_tick: 0,
        end_tick: 960,
        start_value: 2_000,
        end_value: 12_000,
        step_ticks: 960,
        curve: RampCurveMode::Linear,
    };
    let stats_mod = snapshot.apply_ramp(&req_mod, Some(&ThinningPolicy::default()));
    let stats_expr = snapshot.apply_ramp(&req_expr, None);
    assert!(stats_mod.is_ok());
    assert!(stats_expr.is_ok());
    assert_eq!(snapshot.lane_count(), 2);
    assert_eq!(snapshot.active_channels().len(), 2);
    assert_eq!(snapshot.total_event_count(), 4);

    let sampled =
        snapshot.sample_lane_at(0, 1, 240, RampCurveMode::Linear, CcLaneResolution::Bits7);
    assert_eq!(sampled, Ok(Some(25)));
    assert_eq!(
        sample_cc_value_at(
            snapshot.lane_events(3, 11).unwrap_or(&[]),
            480,
            RampCurveMode::Linear,
            CcLaneResolution::Bits14,
        ),
        Ok(Some(7_000))
    );
}

#[test]
fn errors_are_simplified_chinese_and_reject_invalid_inputs() {
    let bad_channel = CcRampRequest {
        channel: 16,
        cc_number: 1,
        resolution: CcLaneResolution::Bits7,
        start_tick: 0,
        end_tick: 960,
        start_value: 0,
        end_value: 127,
        step_ticks: 60,
        curve: RampCurveMode::Linear,
    };
    let err = build_cc_ramp(&bad_channel);
    assert!(matches!(
        err,
        Err(CcLaneError::InvalidChannel { channel: 16 })
    ));
    if let Err(error) = err {
        assert!(error.to_string().contains("通道"));
    }

    let bad_curve = evaluate_ramp_value(
        0,
        127,
        0.5,
        RampCurveMode::Exponential { curvature: 9.5 },
        CcLaneResolution::Bits7,
    );
    assert!(matches!(
        bad_curve,
        Err(CcLaneError::InvalidCurvature { .. })
    ));

    let bad_tol = thin_cc_events(
        &[CcEvent { tick: 0, value: 10 }],
        &ThinningPolicy {
            tolerance: -0.5,
            ..ThinningPolicy::default()
        },
    );
    assert!(matches!(bad_tol, Err(CcLaneError::InvalidTolerance { .. })));
}
