use super::*;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn default_spec() -> Result<DirectMonitorMatrixSpec, DirectMonitorValidationError> {
    let mut spec = DirectMonitorMatrixSpec::new(8, 4, true, DirectMonitorMatrixLimits::default())?;
    spec.register_stereo_pair(AsioOutputChannel(0), AsioOutputChannel(1))?;
    spec.register_stereo_pair(AsioOutputChannel(2), AsioOutputChannel(3))?;
    Ok(spec)
}

#[test]
fn pan_laws_center_and_hard_sides() {
    let (l_eq, r_eq) = DirectMonitorPanLaw::EqualPower3Db.coefficients(0.0);
    assert!(approx_eq(l_eq, std::f64::consts::FRAC_1_SQRT_2, 1e-12));
    assert!(approx_eq(r_eq, std::f64::consts::FRAC_1_SQRT_2, 1e-12));
    assert!(approx_eq(l_eq * l_eq + r_eq * r_eq, 1.0, 1e-12));

    let (l_lin, r_lin) = DirectMonitorPanLaw::Linear0Db.coefficients(0.0);
    assert!(approx_eq(l_lin, 1.0, 1e-12));
    assert!(approx_eq(r_lin, 1.0, 1e-12));

    let (l_comp, r_comp) = DirectMonitorPanLaw::Compromise45Db.coefficients(0.0);
    let expected_comp = 0.5_f64.powf(0.75);
    assert!(approx_eq(l_comp, expected_comp, 1e-12));
    assert!(approx_eq(r_comp, expected_comp, 1e-12));

    let (l_6, r_6) = DirectMonitorPanLaw::ConstantGain6Db.coefficients(0.0);
    assert!(approx_eq(l_6, 0.5, 1e-12));
    assert!(approx_eq(r_6, 0.5, 1e-12));

    let (l_hard, r_hard) = DirectMonitorPanLaw::EqualPower3Db.coefficients(-1.0);
    assert!(approx_eq(l_hard, 1.0, 1e-12));
    assert!(approx_eq(r_hard, 0.0, 1e-12));

    let (l_right, r_right) = DirectMonitorPanLaw::ConstantGain6Db.coefficients(1.0);
    assert!(approx_eq(l_right, 0.0, 1e-12));
    assert!(approx_eq(r_right, 1.0, 1e-12));
}

#[test]
fn db_and_linear_roundtrip() {
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1e-12));
    assert!(approx_eq(
        db_to_linear(-6.0),
        0.501_187_233_627_272_2,
        1e-12
    ));
    assert!(approx_eq(linear_to_db(db_to_linear(-12.5)), -12.5, 1e-12));
    assert!(linear_to_db(0.0).is_infinite() && linear_to_db(0.0).is_sign_negative());
}

#[test]
fn stereo_and_mono_routes_validate_and_aggregate() -> Result<(), DirectMonitorValidationError> {
    let mut spec = default_spec()?;
    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: Some(AsioOutputChannel(1)),
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::EqualPower3Db,
    })?;
    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(1),
        output_left: AsioOutputChannel(2),
        output_right: None,
        gain_db: -6.0,
        pan: 0.0,
        muted: false,
        phase_inverted: true,
        pan_law: DirectMonitorPanLaw::Linear0Db,
    })?;
    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(2),
        output_left: AsioOutputChannel(0),
        output_right: Some(AsioOutputChannel(1)),
        gain_db: 3.0,
        pan: -0.5,
        muted: true,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::ConstantGain6Db,
    })?;

    let report = spec.validate()?;
    assert_eq!(report.active_route_count, 2);
    assert_eq!(report.muted_route_count, 1);
    assert_eq!(report.output_fan_in.get(&AsioOutputChannel(0)), Some(&1));
    assert_eq!(report.output_fan_in.get(&AsioOutputChannel(1)), Some(&1));
    assert_eq!(report.output_fan_in.get(&AsioOutputChannel(2)), Some(&1));
    assert!(approx_eq(
        report
            .output_linear_sums
            .get(&AsioOutputChannel(0))
            .copied()
            .unwrap_or(0.0),
        std::f64::consts::FRAC_1_SQRT_2,
        1e-12
    ));
    let summary = spec.output_routing_matrix_summary();
    assert_eq!(
        summary.get(&AsioOutputChannel(0)),
        Some(&vec![AsioInputChannel(0), AsioInputChannel(2)])
    );
    Ok(())
}

#[test]
fn rejects_phase_inverted_effective_gain_sign() -> Result<(), DirectMonitorValidationError> {
    let route = DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: Some(AsioOutputChannel(1)),
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        phase_inverted: true,
        pan_law: DirectMonitorPanLaw::EqualPower3Db,
    };
    let effective = compute_effective_gain(&route, &DirectMonitorMatrixLimits::default())?;
    assert!(effective.left_linear > 0.0);
    assert!(effective.signed_left < 0.0);
    assert!(approx_eq(
        effective.signed_left,
        -effective.left_linear,
        1e-12
    ));
    assert!(approx_eq(
        effective.signed_right,
        -effective.right_linear,
        1e-12
    ));
    Ok(())
}

#[test]
fn rejects_hardware_unsupported_and_invalid_parameters() {
    let spec = DirectMonitorMatrixSpec::new(4, 2, false, DirectMonitorMatrixLimits::default());
    assert!(spec.is_ok());
    if let Ok(mut unsupported) = spec {
        let err = unsupported.upsert_route(DirectMonitorRoute {
            input: AsioInputChannel(0),
            output_left: AsioOutputChannel(0),
            output_right: None,
            gain_db: 0.0,
            pan: 0.0,
            muted: false,
            phase_inverted: false,
            pan_law: DirectMonitorPanLaw::EqualPower3Db,
        });
        assert_eq!(err, Err(DirectMonitorValidationError::HardwareUnsupported));
        if let Err(e) = err {
            assert!(e.to_string().contains("不支持硬件零延迟直通监听"));
        }
    }

    let limits = DirectMonitorMatrixLimits::default();
    let bad_pan = DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: Some(AsioOutputChannel(1)),
        gain_db: 0.0,
        pan: 1.5,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::EqualPower3Db,
    };
    assert_eq!(
        compute_effective_gain(&bad_pan, &limits),
        Err(DirectMonitorValidationError::PanOutOfRange { pan: 1.5 })
    );

    let mono_pan = DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: None,
        gain_db: 0.0,
        pan: 0.25,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::EqualPower3Db,
    };
    assert_eq!(
        compute_effective_gain(&mono_pan, &limits),
        Err(DirectMonitorValidationError::MonoRouteWithNonZeroPan {
            input: 0,
            pan: 0.25
        })
    );

    let nan_gain = DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: None,
        gain_db: f64::NAN,
        pan: 0.0,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::EqualPower3Db,
    };
    assert_eq!(
        compute_effective_gain(&nan_gain, &limits),
        Err(DirectMonitorValidationError::NonFiniteParameter { field: "gain_db" })
    );
}

#[test]
fn rejects_overlapping_and_unregistered_stereo_pairs() -> Result<(), DirectMonitorValidationError> {
    let mut spec = default_spec()?;
    let overlap = spec.register_stereo_pair(AsioOutputChannel(1), AsioOutputChannel(2));
    assert_eq!(
        overlap,
        Err(DirectMonitorValidationError::OverlappingStereoPair { output: 1 })
    );

    let dup = spec.register_stereo_pair(AsioOutputChannel(0), AsioOutputChannel(0));
    assert_eq!(
        dup,
        Err(DirectMonitorValidationError::DuplicateStereoOutputChannel { output: 0 })
    );

    let unregistered = spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: Some(AsioOutputChannel(2)),
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::EqualPower3Db,
    });
    assert_eq!(
        unregistered,
        Err(DirectMonitorValidationError::UnregisteredStereoPair { left: 0, right: 2 })
    );
    Ok(())
}

#[test]
fn rejects_output_headroom_and_fan_in_overflow() -> Result<(), DirectMonitorValidationError> {
    let limits = DirectMonitorMatrixLimits {
        max_output_sum_linear: 1.5,
        max_routes_per_output: 2,
        ..DirectMonitorMatrixLimits::default()
    };
    let mut spec = DirectMonitorMatrixSpec::new(4, 2, true, limits)?;
    spec.register_stereo_pair(AsioOutputChannel(0), AsioOutputChannel(1))?;

    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(0),
        output_left: AsioOutputChannel(0),
        output_right: None,
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::Linear0Db,
    })?;
    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(1),
        output_left: AsioOutputChannel(0),
        output_right: None,
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::Linear0Db,
    })?;

    let headroom_err = spec.validate();
    assert!(matches!(
        headroom_err,
        Err(DirectMonitorValidationError::OutputHeadroomExceeded { output: 0, .. })
    ));

    spec.limits.max_output_sum_linear = 5.0;
    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(2),
        output_left: AsioOutputChannel(0),
        output_right: None,
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::Linear0Db,
    })?;
    assert_eq!(
        spec.validate(),
        Err(DirectMonitorValidationError::OutputFanInExceeded {
            output: 0,
            count: 3,
            max: 2
        })
    );
    Ok(())
}

#[test]
fn remove_route_updates_matrix_cleanly() -> Result<(), DirectMonitorValidationError> {
    let mut spec = default_spec()?;
    spec.upsert_route(DirectMonitorRoute {
        input: AsioInputChannel(3),
        output_left: AsioOutputChannel(0),
        output_right: Some(AsioOutputChannel(1)),
        gain_db: -3.0,
        pan: 0.25,
        muted: false,
        phase_inverted: false,
        pan_law: DirectMonitorPanLaw::Compromise45Db,
    })?;
    assert!(
        spec.remove_route(AsioInputChannel(3), AsioOutputChannel(0))
            .is_some()
    );
    assert!(
        spec.remove_route(AsioInputChannel(3), AsioOutputChannel(0))
            .is_none()
    );
    let report = spec.validate()?;
    assert_eq!(report.active_route_count, 0);
    assert_eq!(report.muted_route_count, 0);
    assert!(approx_eq(report.max_output_sum_linear, 0.0, 1e-12));
    Ok(())
}
