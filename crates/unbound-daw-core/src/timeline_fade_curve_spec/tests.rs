use super::{
    AMPLITUDE_SUM_TOLERANCE, DEFAULT_FADE_DURATION_MS, EQUAL_POWER_TOLERANCE, FadeCurveError,
    FadeCurveKind, FadeCurveSpec, MAX_CENTER_BIAS, MAX_CURVE_TENSION, MAX_FADE_DURATION_MS,
    MIN_CENTER_BIAS, MIN_CURVE_TENSION, MIN_FADE_DURATION_MS, audit_crossfade_power,
    evaluate_curve_pair, evaluate_fade_gains, evaluate_fade_table, verify_equal_power_contract,
    warp_fade_position,
};

#[test]
fn default_spec_matches_issue_constants() {
    let spec = FadeCurveSpec::default();
    assert_eq!(spec.curve, FadeCurveKind::EqualPower);
    assert_eq!(spec.duration_ms, DEFAULT_FADE_DURATION_MS);
    assert_eq!(spec.center_bias, 0.0);
    assert_eq!(spec.tension, 0.0);
    assert!(spec.zero_cross_snap);
    assert!(spec.validate().is_ok());
}

#[test]
fn curve_labels_are_simplified_chinese() {
    assert_eq!(FadeCurveKind::ALL.len(), 4);
    for curve in FadeCurveKind::ALL {
        let label = curve.label_zh();
        assert!(!label.is_empty());
        assert!(label.chars().any(|ch| ch > '\u{4e00}'));
    }
    assert!(FadeCurveKind::EqualPower.is_equal_power());
    assert!(!FadeCurveKind::Linear.is_equal_power());
    assert!(!FadeCurveKind::SCurve.is_equal_power());
    assert!(!FadeCurveKind::Logarithmic.is_equal_power());
}

#[test]
fn equal_power_contract_holds_across_dense_grid() {
    let spec = FadeCurveSpec::default();
    let report = verify_equal_power_contract(&spec, 2049);
    assert!(report.is_ok());
    if let Ok(audit) = report {
        assert_eq!(audit.curve, FadeCurveKind::EqualPower);
        assert_eq!(audit.sample_count, 2049);
        assert!(audit.max_power_deviation <= EQUAL_POWER_TOLERANCE);
        assert!(audit.endpoint_boundary_ok);
        assert!(audit.monotonic_ok);
    }
}

#[test]
fn equal_power_midpoint_is_inverse_sqrt_two() {
    let sample = evaluate_curve_pair(FadeCurveKind::EqualPower, 0.5);
    assert!(sample.is_ok());
    if let Ok(pair) = sample {
        let expected = std::f64::consts::FRAC_1_SQRT_2;
        assert!((pair.outgoing_gain - expected).abs() <= 1e-12);
        assert!((pair.incoming_gain - expected).abs() <= 1e-12);
        assert!((pair.power_sum - 1.0).abs() <= 1e-12);
    }
}

#[test]
fn equal_power_holds_with_nonzero_bias_and_tension() {
    let spec = FadeCurveSpec::new(FadeCurveKind::EqualPower, 24.0, 0.35, -0.4, false);
    assert!(spec.is_ok());
    if let Ok(valid) = spec {
        let report = verify_equal_power_contract(&valid, 513);
        assert!(report.is_ok());
        if let Ok(audit) = report {
            assert!(audit.max_power_deviation <= EQUAL_POWER_TOLERANCE);
            assert!(audit.monotonic_ok);
            assert!(audit.endpoint_boundary_ok);
        }
    }
}

#[test]
fn linear_and_scurve_preserve_unit_amplitude_sum() {
    for curve in [FadeCurveKind::Linear, FadeCurveKind::SCurve] {
        let spec = FadeCurveSpec {
            curve,
            ..FadeCurveSpec::default()
        };
        let report = audit_crossfade_power(&spec, 513);
        assert!(report.is_ok());
        if let Ok(audit) = report {
            assert!(audit.max_amplitude_deviation <= AMPLITUDE_SUM_TOLERANCE);
            assert!(audit.endpoint_boundary_ok);
            assert!(audit.monotonic_ok);
        }
    }
}

#[test]
fn logarithmic_curve_is_monotonic_and_boosts_early_incoming_gain() {
    let spec = FadeCurveSpec {
        curve: FadeCurveKind::Logarithmic,
        ..FadeCurveSpec::default()
    };
    let report = audit_crossfade_power(&spec, 513);
    assert!(report.is_ok());
    if let Ok(audit) = report {
        assert!(audit.endpoint_boundary_ok);
        assert!(audit.monotonic_ok);
    }
    let quarter = evaluate_fade_gains(&spec, 0.25);
    assert!(quarter.is_ok());
    if let Ok(pair) = quarter {
        assert!(pair.incoming_gain > 0.25);
        assert!(pair.outgoing_gain > 0.25);
    }
}

#[test]
fn verify_equal_power_rejects_other_curves() {
    for curve in [
        FadeCurveKind::Linear,
        FadeCurveKind::SCurve,
        FadeCurveKind::Logarithmic,
    ] {
        let spec = FadeCurveSpec {
            curve,
            ..FadeCurveSpec::default()
        };
        let res = verify_equal_power_contract(&spec, 64);
        assert_eq!(res, Err(FadeCurveError::CurveNotEqualPower { curve }));
        if let Err(err) = res {
            let msg = err.to_string();
            assert!(msg.contains("等功率"));
        }
    }
}

#[test]
fn clamped_duration_respects_half_clip_rule() {
    let spec = FadeCurveSpec {
        duration_ms: 40.0,
        ..FadeCurveSpec::default()
    };
    assert_eq!(spec.clamped_duration_for_pair(100.0, 200.0), Ok(40.0));
    assert_eq!(spec.clamped_duration_for_pair(30.0, 120.0), Ok(15.0));
    assert_eq!(spec.clamped_duration_for_pair(3.0, 10.0), Ok(1.5));
    assert_eq!(
        spec.clamped_duration_for_pair(0.0, 10.0),
        Err(FadeCurveError::InvalidClipDuration)
    );
    assert_eq!(
        spec.clamped_duration_for_pair(10.0, f64::NAN),
        Err(FadeCurveError::InvalidClipDuration)
    );
}

#[test]
fn spec_validation_reports_chinese_errors() {
    let cases = [
        FadeCurveSpec::new(FadeCurveKind::EqualPower, f64::NAN, 0.0, 0.0, true),
        FadeCurveSpec::new(
            FadeCurveKind::EqualPower,
            MIN_FADE_DURATION_MS - 0.1,
            0.0,
            0.0,
            true,
        ),
        FadeCurveSpec::new(
            FadeCurveKind::EqualPower,
            MAX_FADE_DURATION_MS + 0.1,
            0.0,
            0.0,
            true,
        ),
        FadeCurveSpec::new(FadeCurveKind::EqualPower, 10.0, f64::INFINITY, 0.0, true),
        FadeCurveSpec::new(
            FadeCurveKind::EqualPower,
            10.0,
            MIN_CENTER_BIAS - 0.01,
            0.0,
            true,
        ),
        FadeCurveSpec::new(
            FadeCurveKind::EqualPower,
            10.0,
            MAX_CENTER_BIAS + 0.01,
            0.0,
            true,
        ),
        FadeCurveSpec::new(
            FadeCurveKind::EqualPower,
            10.0,
            0.0,
            MIN_CURVE_TENSION - 0.01,
            true,
        ),
        FadeCurveSpec::new(
            FadeCurveKind::EqualPower,
            10.0,
            0.0,
            MAX_CURVE_TENSION + 0.01,
            true,
        ),
    ];
    for case in cases {
        assert!(case.is_err());
        if let Err(err) = case {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|ch| ch > '\u{4e00}'));
        }
    }
}

#[test]
fn warp_and_table_guard_invalid_inputs() {
    assert_eq!(
        warp_fade_position(-0.1, 0.0, 0.0),
        Err(FadeCurveError::PositionOutOfRange { position: -0.1 })
    );
    assert_eq!(
        warp_fade_position(1.1, 0.0, 0.0),
        Err(FadeCurveError::PositionOutOfRange { position: 1.1 })
    );
    assert_eq!(
        warp_fade_position(f64::NAN, 0.0, 0.0),
        Err(FadeCurveError::NonFiniteParameter)
    );
    let spec = FadeCurveSpec::default();
    assert_eq!(
        evaluate_fade_table(&spec, 1),
        Err(FadeCurveError::InvalidSampleCount)
    );
    let table = evaluate_fade_table(&spec, 5);
    assert!(table.is_ok());
    if let Ok(rows) = table {
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].position, 0.0);
        assert_eq!(rows[4].position, 1.0);
    }
}
