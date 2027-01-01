use super::{
    VelocityCurveConfig, VelocityCurveKind, VelocityCurveSpecError, digest_fnv1a64, map_batch,
    map_velocity, map_velocity_detail, map_velocity_inverse, validate_config, verify_inverse_error,
};

#[test]
fn linear_curve_identity_mapping() -> Result<(), VelocityCurveSpecError> {
    let cfg = VelocityCurveConfig::default();
    assert_eq!(map_velocity(&cfg, 1)?, 1);
    assert_eq!(map_velocity(&cfg, 64)?, 64);
    assert_eq!(map_velocity(&cfg, 127)?, 127);
    assert_eq!(map_velocity(&cfg, 0)?, 1);
    Ok(())
}

#[test]
fn logarithmic_and_exponential_curves_shape_midpoint() -> Result<(), VelocityCurveSpecError> {
    let log_cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::Logarithmic { strength: 9.0 },
        ..VelocityCurveConfig::default()
    };
    let exp_cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::Exponential { exponent: 2.5 },
        ..VelocityCurveConfig::default()
    };
    let log_mid = map_velocity(&log_cfg, 64)?;
    let exp_mid = map_velocity(&exp_cfg, 64)?;
    assert!(log_mid > 64);
    assert!(exp_mid < 64);
    Ok(())
}

#[test]
fn s_curve_monotonic_and_endpoints_preserved() -> Result<(), VelocityCurveSpecError> {
    let cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::SCurve { steepness: 8.0 },
        ..VelocityCurveConfig::default()
    };
    assert_eq!(map_velocity(&cfg, 1)?, 1);
    assert_eq!(map_velocity(&cfg, 127)?, 127);
    let mut prev = 0u8;
    for v in 1u8..=127u8 {
        let out = map_velocity(&cfg, v)?;
        assert!(out >= prev);
        prev = out;
    }
    Ok(())
}

#[test]
fn range_clamping_scale_and_offset() -> Result<(), VelocityCurveSpecError> {
    let cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::Linear,
        input_min: 10,
        input_max: 110,
        output_min: 20,
        output_max: 100,
        scale: 1.2,
        offset: -10.0,
        deadzone_low: 0,
        deadzone_high: 127,
        fixed_override: None,
    };
    assert_eq!(map_velocity(&cfg, 5)?, 20);
    assert_eq!(map_velocity(&cfg, 120)?, 100);
    let mid = map_velocity(&cfg, 60)?;
    assert!((20..=100).contains(&mid));
    Ok(())
}

#[test]
fn deadzone_low_and_high_short_circuit() -> Result<(), VelocityCurveSpecError> {
    let cfg = VelocityCurveConfig {
        deadzone_low: 16,
        deadzone_high: 112,
        output_min: 8,
        output_max: 120,
        ..VelocityCurveConfig::default()
    };
    let low = map_velocity_detail(&cfg, 10)?;
    assert!(low.in_deadzone);
    assert!(!low.overridden);
    assert_eq!(low.output, 8);
    let high = map_velocity_detail(&cfg, 120)?;
    assert!(high.in_deadzone);
    assert!(!high.overridden);
    assert_eq!(high.output, 120);
    let active = map_velocity_detail(&cfg, 64)?;
    assert!(!active.in_deadzone);
    Ok(())
}

#[test]
fn fixed_velocity_override_clamps_to_output_range() -> Result<(), VelocityCurveSpecError> {
    let cfg = VelocityCurveConfig {
        output_min: 30,
        output_max: 90,
        fixed_override: Some(110),
        ..VelocityCurveConfig::default()
    };
    let sample = map_velocity_detail(&cfg, 12)?;
    assert!(sample.overridden);
    assert!(!sample.in_deadzone);
    assert_eq!(sample.output, 90);
    let err = map_velocity_inverse(&cfg, 90);
    assert_eq!(
        err,
        Err(VelocityCurveSpecError::InverseUnavailableForFixedOverride)
    );
    Ok(())
}

#[test]
fn inverse_error_report_within_tolerance_for_all_curves() -> Result<(), VelocityCurveSpecError> {
    let inputs: Vec<u8> = (1u8..=127u8).collect();
    let cases = [
        (VelocityCurveKind::Linear, 0u8),
        (VelocityCurveKind::Logarithmic { strength: 6.0 }, 1u8),
        (VelocityCurveKind::Exponential { exponent: 2.0 }, 7u8),
        (VelocityCurveKind::SCurve { steepness: 6.0 }, 1u8),
    ];
    for (kind, tol) in cases {
        let cfg = VelocityCurveConfig {
            kind,
            ..VelocityCurveConfig::default()
        };
        let report = verify_inverse_error(&cfg, &inputs, tol)?;
        assert_eq!(report.sample_count, 127);
        assert!(report.within_tolerance);
        assert!(report.max_abs_error <= tol);
        assert!(report.mean_abs_error < 1.0);
    }
    Ok(())
}

#[test]
fn validation_rejects_invalid_configs_with_zh_messages() {
    let bad_curve = VelocityCurveConfig {
        kind: VelocityCurveKind::Exponential { exponent: f64::NAN },
        ..VelocityCurveConfig::default()
    };
    let err_curve = validate_config(&bad_curve);
    assert_eq!(
        err_curve,
        Err(VelocityCurveSpecError::InvalidCurveParameter)
    );

    let bad_in = VelocityCurveConfig {
        input_min: 80,
        input_max: 80,
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        validate_config(&bad_in),
        Err(VelocityCurveSpecError::InvalidInputRange)
    );

    let bad_out = VelocityCurveConfig {
        output_min: 100,
        output_max: 50,
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        validate_config(&bad_out),
        Err(VelocityCurveSpecError::InvalidOutputRange)
    );

    let bad_scale = VelocityCurveConfig {
        scale: 5.0,
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        validate_config(&bad_scale),
        Err(VelocityCurveSpecError::InvalidScaleFactor)
    );

    let bad_offset = VelocityCurveConfig {
        offset: -200.0,
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        validate_config(&bad_offset),
        Err(VelocityCurveSpecError::InvalidOffsetValue)
    );

    let bad_dz = VelocityCurveConfig {
        deadzone_low: 90,
        deadzone_high: 20,
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        validate_config(&bad_dz),
        Err(VelocityCurveSpecError::InvalidDeadzone)
    );

    let bad_fixed = VelocityCurveConfig {
        fixed_override: Some(128),
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        validate_config(&bad_fixed),
        Err(VelocityCurveSpecError::InvalidFixedOverride)
    );

    let msg = VelocityCurveSpecError::InvalidCurveParameter.to_string();
    assert!(msg.contains("力度曲线"));
}

#[test]
fn batch_mapping_and_digest_are_deterministic() -> Result<(), VelocityCurveSpecError> {
    let cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::SCurve { steepness: 5.0 },
        ..VelocityCurveConfig::default()
    };
    let empty_err = map_batch(&cfg, &[]);
    assert_eq!(empty_err, Err(VelocityCurveSpecError::EmptyBatch));
    let inputs = [1u8, 24, 48, 64, 96, 127];
    let first = map_batch(&cfg, &inputs)?;
    let second = map_batch(&cfg, &inputs)?;
    assert_eq!(first, second);
    let d1 = digest_fnv1a64(&first);
    let d2 = digest_fnv1a64(&second);
    assert_eq!(d1, d2);
    assert_ne!(d1, 0);
    Ok(())
}

#[test]
fn inverse_rejects_zero_scale_and_out_of_range_velocity() {
    let zero_scale = VelocityCurveConfig {
        scale: 0.0,
        ..VelocityCurveConfig::default()
    };
    assert_eq!(
        map_velocity_inverse(&zero_scale, 64),
        Err(VelocityCurveSpecError::InverseUnavailableForZeroScale)
    );
    let cfg = VelocityCurveConfig::default();
    assert_eq!(
        map_velocity(&cfg, 128),
        Err(VelocityCurveSpecError::VelocityOutOfMidiRange)
    );
    assert_eq!(
        map_velocity_inverse(&cfg, 128),
        Err(VelocityCurveSpecError::VelocityOutOfMidiRange)
    );
}
