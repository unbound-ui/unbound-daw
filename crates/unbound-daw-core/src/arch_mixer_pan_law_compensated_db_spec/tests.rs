use super::{
    PanLawError, PanLawKind, PanLawSpec, StereoBalanceMode, check_stereo_balance_symmetry,
    compute_balance_db, db_to_linear, evaluate_pan_law_matrix, linear_to_db, pan_to_bps,
    power_to_db, validate_pan_position,
};

#[test]
fn all_standard_laws_pass_default_spec_raw_and_compensated() -> Result<(), PanLawError> {
    let laws = [
        PanLawKind::Unity0Db,
        PanLawKind::EqualPowerMinus3Db,
        PanLawKind::CompromiseMinus45Db,
        PanLawKind::LinearMinus6Db,
    ];
    let matrix = evaluate_pan_law_matrix(&laws, &[false, true])?;
    assert_eq!(matrix.len(), 8);
    for (key, report) in &matrix {
        assert!(
            report.is_valid(),
            "校验未通过 {}: {:?}",
            key,
            report.violations
        );
        assert_eq!(report.samples.len(), 9);
        assert_eq!(report.checked_points.len(), 9);
    }
    Ok(())
}

#[test]
fn equal_power_law_center_and_power_sum() -> Result<(), PanLawError> {
    let raw = PanLawKind::EqualPowerMinus3Db.compute_gains(0.0, false)?;
    assert!((raw.left_db - (-3.0103)).abs() < 0.02);
    assert!((raw.right_db - (-3.0103)).abs() < 0.02);
    assert!((raw.sum_power - 1.0).abs() < 1e-9);
    assert!(raw.balance_db.abs() < 1e-9);

    let comp = PanLawKind::EqualPowerMinus3Db.compute_gains(0.0, true)?;
    assert!(comp.left_db.abs() < 0.02);
    assert!(comp.right_db.abs() < 0.02);

    let hard_left = PanLawKind::EqualPowerMinus3Db.compute_gains(-1.0, true)?;
    assert!((hard_left.left_db - 3.0).abs() < 1e-6);
    assert_eq!(hard_left.right_linear, 0.0);
    assert!(hard_left.balance_db.is_infinite() && hard_left.balance_db.is_sign_negative());
    Ok(())
}

#[test]
fn linear_minus6db_law_mono_sum_invariance() -> Result<(), PanLawError> {
    for &pan in &[-1.0, -0.6, -0.25, 0.0, 0.25, 0.6, 1.0] {
        let g = PanLawKind::LinearMinus6Db.compute_gains(pan, false)?;
        assert!((g.sum_linear - 1.0).abs() < 1e-12);
    }
    let center_comp = PanLawKind::LinearMinus6Db.compute_gains(0.0, true)?;
    assert!(center_comp.left_db.abs() < 0.03);
    assert!(center_comp.right_db.abs() < 0.03);

    let hard_right = PanLawKind::LinearMinus6Db.compute_gains(1.0, true)?;
    assert!((hard_right.right_db - 6.0).abs() < 1e-6);
    assert_eq!(hard_right.left_linear, 0.0);
    assert!(hard_right.balance_db.is_infinite() && hard_right.balance_db.is_sign_positive());
    Ok(())
}

#[test]
fn compromise_minus45db_center_attenuation() -> Result<(), PanLawError> {
    let raw = PanLawKind::CompromiseMinus45Db.compute_gains(0.0, false)?;
    assert!((raw.left_db - (-4.5154)).abs() < 0.02);
    assert!((raw.right_db - (-4.5154)).abs() < 0.02);
    let comp = PanLawKind::CompromiseMinus45Db.compute_gains(0.0, true)?;
    assert!(comp.left_db.abs() < 0.03);
    assert!(comp.right_db.abs() < 0.03);
    Ok(())
}

#[test]
fn unity_0db_law_keeps_center_at_unity() -> Result<(), PanLawError> {
    let raw = PanLawKind::Unity0Db.compute_gains(0.0, false)?;
    let comp = PanLawKind::Unity0Db.compute_gains(0.0, true)?;
    assert_eq!(raw.left_linear, 1.0);
    assert_eq!(raw.right_linear, 1.0);
    assert_eq!(comp.left_linear, 1.0);
    assert_eq!(comp.right_linear, 1.0);
    assert_eq!(raw.left_db, 0.0);
    assert_eq!(raw.right_db, 0.0);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let nan_res = validate_pan_position(f64::NAN);
    assert!(matches!(nan_res, Err(PanLawError::InvalidPanPosition(_))));

    let oob_res = validate_pan_position(1.5);
    assert!(matches!(oob_res, Err(PanLawError::InvalidPanPosition(_))));

    let tol_res = PanLawSpec::new(
        PanLawKind::EqualPowerMinus3Db,
        false,
        StereoBalanceMode::EqualPower,
        -0.1,
        0.05,
        6.0,
        vec![0.0],
    );
    assert!(matches!(tol_res, Err(PanLawError::InvalidTolerance(_))));

    let empty_res = PanLawSpec::new(
        PanLawKind::Unity0Db,
        false,
        StereoBalanceMode::PeakPreserving,
        0.05,
        0.05,
        6.0,
        Vec::new(),
    );
    assert!(matches!(empty_res, Err(PanLawError::EmptySampleGrid(_))));

    if let Err(err) = empty_res {
        assert!(err.to_string().contains("空采样网格"));
    }
}

#[test]
fn detects_boost_limit_and_ripple_violations() -> Result<(), PanLawError> {
    let strict_boost = PanLawSpec::new(
        PanLawKind::LinearMinus6Db,
        true,
        StereoBalanceMode::MonoSum,
        0.05,
        0.05,
        3.0,
        vec![-1.0, 0.0, 1.0],
    )?;
    let report = strict_boost.validate_all()?;
    assert!(!report.is_valid());
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.code == "BOOST_LIMIT_EXCEEDED")
    );

    let wrong_mode = PanLawSpec::new(
        PanLawKind::LinearMinus6Db,
        false,
        StereoBalanceMode::EqualPower,
        0.05,
        0.05,
        6.0,
        vec![-1.0, 0.0, 1.0],
    )?;
    let ripple_report = wrong_mode.validate_all()?;
    assert!(!ripple_report.is_valid());
    assert!(
        ripple_report
            .violations
            .iter()
            .any(|v| v.code == "EQUAL_POWER_RIPPLE")
    );
    Ok(())
}

#[test]
fn symmetry_and_helper_conversions() -> Result<(), PanLawError> {
    for law in [
        PanLawKind::Unity0Db,
        PanLawKind::EqualPowerMinus3Db,
        PanLawKind::CompromiseMinus45Db,
        PanLawKind::LinearMinus6Db,
    ] {
        for &pan in &[-1.0, -0.7, -0.33, 0.0, 0.33, 0.7, 1.0] {
            check_stereo_balance_symmetry(law, pan, false, 1e-9)?;
            check_stereo_balance_symmetry(law, pan, true, 1e-9)?;
        }
    }
    assert_eq!(pan_to_bps(-0.25)?, -2500);
    assert_eq!(pan_to_bps(0.5)?, 5000);
    assert!((linear_to_db(db_to_linear(-4.5)) - (-4.5)).abs() < 1e-9);
    assert_eq!(linear_to_db(0.0), f64::NEG_INFINITY);
    assert_eq!(power_to_db(0.0), f64::NEG_INFINITY);
    assert_eq!(compute_balance_db(0.0, 0.0), 0.0);
    Ok(())
}
