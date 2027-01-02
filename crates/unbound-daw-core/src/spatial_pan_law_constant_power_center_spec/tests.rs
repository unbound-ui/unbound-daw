use super::{
    CompensationMode, PanLawError, PanLawKind, PanLawRegistry, PanLawSpec, PanPoint,
    apply_stereo_pan, db_to_linear, evaluate_gains, linear_to_db, theoretical_center_db,
    validate_pan_point, validate_spec, validate_sweep, verify_stereo_symmetry,
};

#[test]
fn constant_power_neg3_db_preserves_unit_power() -> Result<(), PanLawError> {
    let spec = PanLawSpec::constant_power_neg3_db("stereo_eq_3db");
    let report = validate_sweep(&spec, 21)?;
    assert_eq!(report.sample_count, 21);
    assert!(report.max_power_error < 1e-12);
    assert!((report.min_total_power - 1.0).abs() < 1e-12);
    assert!((report.max_total_power - 1.0).abs() < 1e-12);
    assert!((report.center_left_db - (-3.0103)).abs() < 1e-3);
    assert!((report.center_right_db - (-3.0103)).abs() < 1e-3);
    Ok(())
}

#[test]
fn constant_power_neg4_5_and_neg6_center_attenuation() -> Result<(), PanLawError> {
    let spec_45 = PanLawSpec::constant_power_neg4_5_db("stereo_4_5db");
    let center_45 = evaluate_gains(&spec_45, 0.0)?;
    let left_db_45 = linear_to_db(center_45.left_gain)?;
    assert!((left_db_45 - (-4.5154)).abs() < 1e-3);

    let spec_6 = PanLawSpec::constant_power_neg6_db("stereo_6db");
    let center_6 = evaluate_gains(&spec_6, 0.0)?;
    assert!((center_6.left_gain - 0.5).abs() < 1e-12);
    assert!((center_6.right_gain - 0.5).abs() < 1e-12);
    Ok(())
}

#[test]
fn compensation_to_unity_center_restores_zero_db() -> Result<(), PanLawError> {
    let center_db = theoretical_center_db(PanLawKind::ConstantPowerNeg3Db, 1.0)?;
    let spec = PanLawSpec {
        law_id: "comp_unity".to_owned(),
        kind: PanLawKind::ConstantPowerNeg3Db,
        center_attenuation_db: center_db,
        compensation: CompensationMode::CompensateToUnityCenter,
        makeup_gain_db: -center_db,
        power_tolerance: 1e-6,
        center_db_tolerance: 0.05,
        custom_exponent: 1.0,
    };
    let applied = validate_spec(&spec)?;
    assert!((applied - (-center_db)).abs() < 1e-12);

    let center = evaluate_gains(&spec, 0.0)?;
    assert!((center.left_gain - 1.0).abs() < 1e-12);
    assert!((center.right_gain - 1.0).abs() < 1e-12);

    let expected_power = db_to_linear(-center_db)?.powi(2);
    let metrics = validate_pan_point(&spec, &center)?;
    assert!((metrics.total_power - expected_power).abs() < 1e-12);
    Ok(())
}

#[test]
fn fixed_makeup_and_stereo_sample_application() -> Result<(), PanLawError> {
    let spec = PanLawSpec {
        law_id: "fixed_makeup".to_owned(),
        kind: PanLawKind::ConstantPowerNeg3Db,
        center_attenuation_db: -3.0103,
        compensation: CompensationMode::FixedMakeupDb,
        makeup_gain_db: 1.5,
        power_tolerance: 1e-6,
        center_db_tolerance: 0.05,
        custom_exponent: 1.0,
    };
    let (left, right) = apply_stereo_pan(&spec, 0.0, 0.5)?;
    assert!((left - right).abs() < 1e-12);
    verify_stereo_symmetry(&spec, 0.35)?;
    Ok(())
}

#[test]
fn custom_power_law_validation_and_rejection() -> Result<(), PanLawError> {
    let valid_center = theoretical_center_db(PanLawKind::CustomPowerLaw, 0.5)?;
    let valid_spec = PanLawSpec {
        law_id: "custom_sqrt".to_owned(),
        kind: PanLawKind::CustomPowerLaw,
        center_attenuation_db: valid_center,
        compensation: CompensationMode::Uncompensated,
        makeup_gain_db: 0.0,
        power_tolerance: 1e-6,
        center_db_tolerance: 0.05,
        custom_exponent: 0.5,
    };
    let report = validate_sweep(&valid_spec, 11)?;
    assert_eq!(report.sample_count, 11);

    let bad_spec = PanLawSpec {
        custom_exponent: 5.0,
        ..valid_spec
    };
    let err = validate_spec(&bad_spec);
    assert!(matches!(err, Err(PanLawError::InvalidExponent { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("自定义幂指数"));
    }
    Ok(())
}

#[test]
fn rejects_power_violation_endpoint_and_bad_inputs() {
    let spec = PanLawSpec::constant_power_neg3_db("strict_3db");

    let bad_power = PanPoint {
        pan: 0.0,
        left_gain: 0.5,
        right_gain: 0.5,
    };
    assert!(matches!(
        validate_pan_point(&spec, &bad_power),
        Err(PanLawError::ConstantPowerViolation { .. })
    ));

    let bad_endpoint = PanPoint {
        pan: -1.0,
        left_gain: 1.0,
        right_gain: 0.1,
    };
    assert!(matches!(
        validate_pan_point(&spec, &bad_endpoint),
        Err(PanLawError::EndpointGainMismatch { .. })
    ));

    assert!(matches!(
        evaluate_gains(&spec, 1.5),
        Err(PanLawError::PanOutOfRange { .. })
    ));

    assert!(matches!(
        validate_sweep(&spec, 4),
        Err(PanLawError::InvalidSampleCount { count: 4 })
    ));

    let nan_spec = PanLawSpec {
        center_attenuation_db: f64::NAN,
        ..spec
    };
    assert!(matches!(
        validate_spec(&nan_spec),
        Err(PanLawError::NonFiniteParameter { .. })
    ));
}

#[test]
fn registry_audit_and_duplicate_handling() -> Result<(), PanLawError> {
    let mut registry = PanLawRegistry::new();
    registry.register(PanLawSpec::constant_power_neg3_db("law_a"))?;
    registry.register(PanLawSpec::constant_power_neg4_5_db("law_b"))?;
    registry.register(PanLawSpec::constant_power_neg6_db("law_c"))?;

    let dup_err = registry.register(PanLawSpec::constant_power_neg3_db("law_a"));
    assert!(matches!(dup_err, Err(PanLawError::DuplicateLawId { .. })));

    let ids = registry.registered_ids();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains("law_a"));
    assert!(registry.get("law_b").is_some());

    let point = registry.evaluate("law_a", 1.0)?;
    assert!(point.left_gain < 1e-12);
    assert!((point.right_gain - 1.0).abs() < 1e-12);

    let audit = registry.audit_all(9)?;
    assert_eq!(audit.verified_ids.len(), 3);
    assert_eq!(audit.law_reports.len(), 3);

    let removed = registry.remove("law_c")?;
    assert_eq!(removed.law_id, "law_c");
    assert!(matches!(
        registry.remove("law_c"),
        Err(PanLawError::UnknownLawId { .. })
    ));
    Ok(())
}
