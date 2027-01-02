use super::{
    PanCompensationMode, PanLawError, PanLawKind, PanLawProfile, compare_compensation_offset,
    db_to_linear, evaluate_pan_gains, linear_to_db, sample_pan_curve, validate_all_standard_laws,
    validate_pan_law_curve,
};

#[test]
fn test_all_standard_laws_uncompensated_and_compensated_pass() {
    let reports = validate_all_standard_laws(101);
    assert!(reports.is_ok());
    let Ok(map) = reports else {
        return;
    };
    assert_eq!(map.len(), 8);
    for report in map.values() {
        assert!(report.is_valid());
        assert!(report.failed_checks.is_empty());
        assert!(!report.passed_checks.is_empty());
        assert!(report.max_center_error_db <= 1e-6);
        assert!(report.max_endpoint_error_db <= 1e-6);
        assert!(report.max_symmetry_error_db <= 1e-6);
    }
}

#[test]
fn test_center_attenuation_depths_match_nominal_specs() {
    let zero = PanLawKind::ZeroDb.center_attenuation_db();
    let minus3 = PanLawKind::Minus3Db.center_attenuation_db();
    let minus45 = PanLawKind::Minus4Point5Db.center_attenuation_db();
    let minus6 = PanLawKind::Minus6Db.center_attenuation_db();

    assert!(zero.abs() < 1e-12);
    assert!((minus3 - (-3.010299956639812)).abs() < 1e-6);
    assert!((minus45 - (-4.515449934959718)).abs() < 1e-6);
    assert!((minus6 - (-6.020599913279624)).abs() < 1e-6);
}

#[test]
fn test_compensated_mode_restores_unity_center_gain() {
    for law in PanLawKind::all() {
        let profile = PanLawProfile::standard(law, PanCompensationMode::CompensatedToUnityCenter);
        let pair = evaluate_pan_gains(&profile, 0.0);
        assert!(pair.is_ok());
        let Ok(p) = pair else {
            return;
        };
        assert!((p.left - 1.0).abs() < 1e-12);
        assert!((p.right - 1.0).abs() < 1e-12);
        assert!(p.left_db.abs() < 1e-9);
        assert!(p.right_db.abs() < 1e-9);
    }
}

#[test]
fn test_compensation_offset_uniform_across_positions() {
    let positions = [-0.8, -0.5, -0.25, 0.0, 0.25, 0.5, 0.8];
    for law in PanLawKind::all() {
        let target = law.compensation_db();
        for pan in positions {
            let offset = compare_compensation_offset(law, pan);
            assert!(offset.is_ok());
            let Ok(actual) = offset else {
                return;
            };
            assert!((actual - target).abs() < 1e-9);
        }
    }
}

#[test]
fn test_minus_3db_preserves_stereo_power_across_curve() {
    let profile = PanLawProfile::standard(PanLawKind::Minus3Db, PanCompensationMode::Uncompensated);
    let curve = sample_pan_curve(&profile, 201);
    assert!(curve.is_ok());
    let Ok(samples) = curve else {
        return;
    };
    for s in samples {
        assert!((s.energy_sum_sq - 1.0).abs() < 1e-12);
        assert!(s.energy_db.abs() < 1e-9);
    }
}

#[test]
fn test_minus_6db_preserves_voltage_sum_across_curve() {
    let profile = PanLawProfile::standard(PanLawKind::Minus6Db, PanCompensationMode::Uncompensated);
    let curve = sample_pan_curve(&profile, 201);
    assert!(curve.is_ok());
    let Ok(samples) = curve else {
        return;
    };
    for s in samples {
        assert!((s.voltage_sum - 1.0).abs() < 1e-12);
        assert!(s.voltage_db.abs() < 1e-9);
    }
}

#[test]
fn test_zero_db_keeps_dominant_channel_at_unity() {
    let profile = PanLawProfile::standard(PanLawKind::ZeroDb, PanCompensationMode::Uncompensated);
    let left_half = evaluate_pan_gains(&profile, -0.6);
    assert!(left_half.is_ok());
    if let Ok(p) = left_half {
        assert!((p.left - 1.0).abs() < 1e-12);
        assert!((p.right - 0.4).abs() < 1e-12);
    }
    let right_half = evaluate_pan_gains(&profile, 0.6);
    assert!(right_half.is_ok());
    if let Ok(p) = right_half {
        assert!((p.right - 1.0).abs() < 1e-12);
        assert!((p.left - 0.4).abs() < 1e-12);
    }
}

#[test]
fn test_minus_4_5db_center_sits_between_3db_and_6db() {
    let p3 = PanLawProfile::standard(PanLawKind::Minus3Db, PanCompensationMode::Uncompensated);
    let p45 = PanLawProfile::standard(
        PanLawKind::Minus4Point5Db,
        PanCompensationMode::Uncompensated,
    );
    let p6 = PanLawProfile::standard(PanLawKind::Minus6Db, PanCompensationMode::Uncompensated);
    let (Ok(g3), Ok(g45), Ok(g6)) = (
        evaluate_pan_gains(&p3, 0.0),
        evaluate_pan_gains(&p45, 0.0),
        evaluate_pan_gains(&p6, 0.0),
    ) else {
        assert!(false);
        return;
    };
    assert!(g45.left < g3.left);
    assert!(g45.left > g6.left);
    assert!(g45.energy_db < 0.0);
    assert!(g45.voltage_db > 0.0);
}

#[test]
fn test_invalid_inputs_return_chinese_errors() {
    let profile = PanLawProfile::standard(PanLawKind::Minus3Db, PanCompensationMode::Uncompensated);
    let bad_pan = evaluate_pan_gains(&profile, 1.25);
    assert!(matches!(
        bad_pan,
        Err(PanLawError::InvalidPanPosition { .. })
    ));
    if let Err(err) = bad_pan {
        assert!(err.to_string().contains("声像位置超出有效范围"));
    }

    let bad_nan = evaluate_pan_gains(&profile, f64::NAN);
    assert!(matches!(
        bad_nan,
        Err(PanLawError::InvalidPanPosition { .. })
    ));

    let even_steps = validate_pan_law_curve(&profile, 100);
    assert!(matches!(
        even_steps,
        Err(PanLawError::InvalidSampleCount { steps: 100 })
    ));
    if let Err(err) = even_steps {
        assert!(err.to_string().contains("采样点数无效"));
    }

    let small_steps = validate_pan_law_curve(&profile, 1);
    assert!(matches!(
        small_steps,
        Err(PanLawError::InvalidSampleCount { steps: 1 })
    ));

    let mut bad_tol = profile.clone();
    bad_tol.max_center_error_db = 0.0;
    let tol_err = validate_pan_law_curve(&bad_tol, 11);
    assert!(matches!(tol_err, Err(PanLawError::InvalidTolerance { .. })));
    if let Err(err) = tol_err {
        assert!(err.to_string().contains("容差无效"));
    }
}

#[test]
fn test_db_linear_roundtrip_and_non_positive_handling() {
    let values = [-24.0, -6.0, -4.5, -3.0, 0.0, 3.0, 6.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1e-12);
    }
    assert_eq!(linear_to_db(0.0), f64::NEG_INFINITY);
    assert_eq!(linear_to_db(-0.5), f64::NEG_INFINITY);
    assert_eq!(linear_to_db(f64::NAN), f64::NEG_INFINITY);
}
