use super::*;

#[test]
fn rejects_insufficient_points() {
    let cfg = ThinningConfig::default();
    let err = thin_automation_lane(&[], &cfg).err();
    assert_eq!(err, Some(ThinningError::InsufficientPoints { count: 0 }));
    if let Some(inner) = err {
        assert!(inner.to_string().contains("点数不足"));
    }
}

#[test]
fn rejects_non_finite_and_unsorted_points() {
    let cfg = ThinningConfig::default();
    let nan_pts = [
        AutoPoint {
            time: 0.0,
            value: 0.0,
        },
        AutoPoint {
            time: 1.0,
            value: f64::NAN,
        },
    ];
    assert_eq!(
        thin_automation_lane(&nan_pts, &cfg).err(),
        Some(ThinningError::NonFinitePoint { index: 1 })
    );
    let bad_time = [
        AutoPoint {
            time: 0.0,
            value: 0.0,
        },
        AutoPoint {
            time: 2.0,
            value: 0.5,
        },
        AutoPoint {
            time: 2.0,
            value: 1.0,
        },
    ];
    assert_eq!(
        thin_automation_lane(&bad_time, &cfg).err(),
        Some(ThinningError::UnsortedTime {
            index: 2,
            prev: 2.0,
            curr: 2.0,
        })
    );
}

#[test]
fn rejects_invalid_config_values() {
    let pts = [
        AutoPoint {
            time: 0.0,
            value: 0.0,
        },
        AutoPoint {
            time: 1.0,
            value: 1.0,
        },
    ];
    let bad_tol = ThinningConfig {
        tolerance_norm: -0.1,
        ..ThinningConfig::default()
    };
    assert_eq!(
        thin_automation_lane(&pts, &bad_tol).err(),
        Some(ThinningError::InvalidTolerance { value: -0.1 })
    );
    let bad_span = ThinningConfig {
        time_span: Some(0.0),
        ..ThinningConfig::default()
    };
    assert_eq!(
        thin_automation_lane(&pts, &bad_span).err(),
        Some(ThinningError::InvalidSpan {
            field: "时间跨度",
            value: 0.0,
        })
    );
}

#[test]
fn collinear_curve_reduces_to_endpoints() -> Result<(), ThinningError> {
    let pts: Vec<AutoPoint> = (0..11)
        .map(|i| AutoPoint {
            time: i as f64,
            value: i as f64 * 0.5,
        })
        .collect();
    let res = thin_automation_lane(&pts, &ThinningConfig::default())?;
    assert_eq!(res.retained_indices, vec![0, 10]);
    assert_eq!(res.stats.original_count, 11);
    assert_eq!(res.stats.retained_count, 2);
    assert_eq!(res.stats.removed_count, 9);
    assert_eq!(res.stats.forced_endpoint_count, 2);
    assert_eq!(res.stats.forced_inflection_count, 0);
    assert!((res.stats.compression_ratio - 5.5).abs() < 1e-12);
    assert!((res.stats.max_perp_error_norm).abs() < 1e-12);
    assert!((res.stats.max_value_error).abs() < 1e-12);
    Ok(())
}

#[test]
fn preserves_inflection_points_even_with_large_tolerance() -> Result<(), ThinningError> {
    let pts = [
        AutoPoint {
            time: 0.0,
            value: 0.0,
        },
        AutoPoint {
            time: 1.0,
            value: 0.25,
        },
        AutoPoint {
            time: 2.0,
            value: 0.5,
        },
        AutoPoint {
            time: 3.0,
            value: 0.25,
        },
        AutoPoint {
            time: 4.0,
            value: 0.0,
        },
        AutoPoint {
            time: 5.0,
            value: 0.2,
        },
        AutoPoint {
            time: 6.0,
            value: 0.4,
        },
    ];
    let cfg = ThinningConfig {
        tolerance_norm: 10.0,
        keep_inflections: true,
        ..ThinningConfig::default()
    };
    let res = thin_automation_lane(&pts, &cfg)?;
    assert_eq!(res.retained_indices, vec![0, 2, 4, 6]);
    assert_eq!(res.stats.forced_inflection_count, 2);
    Ok(())
}

#[test]
fn enforces_error_bound_and_determinism() -> Result<(), ThinningError> {
    let pts = [
        AutoPoint {
            time: 0.0,
            value: 0.0,
        },
        AutoPoint {
            time: 1.0,
            value: 0.4,
        },
        AutoPoint {
            time: 2.0,
            value: 0.5,
        },
        AutoPoint {
            time: 3.0,
            value: 0.9,
        },
        AutoPoint {
            time: 4.0,
            value: 1.0,
        },
    ];
    let loose = ThinningConfig {
        tolerance_norm: 0.5,
        keep_inflections: false,
        max_error_bound: Some(0.01),
        ..ThinningConfig::default()
    };
    let bound_err = thin_automation_lane(&pts, &loose).err();
    match bound_err {
        Some(ThinningError::ErrorBoundExceeded { actual, bound }) => {
            assert!(actual > bound);
        }
        other => {
            return Err(ThinningError::InvalidTolerance {
                value: f64::from(other.is_some()),
            });
        }
    }
    let tight = ThinningConfig {
        tolerance_norm: 0.02,
        keep_inflections: true,
        max_error_bound: Some(0.05),
        ..ThinningConfig::default()
    };
    let first = thin_automation_lane(&pts, &tight)?;
    let second = thin_automation_lane(&pts, &tight)?;
    assert_eq!(first, second);
    assert!(first.stats.max_perp_error_norm <= 0.05);
    assert_ne!(first.stats.digest_fnv1a64, 0);
    Ok(())
}

#[test]
fn handles_plateau_extremum_retention() -> Result<(), ThinningError> {
    let pts = [
        AutoPoint {
            time: 0.0,
            value: 0.0,
        },
        AutoPoint {
            time: 1.0,
            value: 1.0,
        },
        AutoPoint {
            time: 2.0,
            value: 1.0,
        },
        AutoPoint {
            time: 3.0,
            value: 1.0,
        },
        AutoPoint {
            time: 4.0,
            value: 0.0,
        },
    ];
    let cfg = ThinningConfig {
        tolerance_norm: 5.0,
        keep_inflections: true,
        ..ThinningConfig::default()
    };
    let res = thin_automation_lane(&pts, &cfg)?;
    assert_eq!(res.retained_indices, vec![0, 1, 3, 4]);
    Ok(())
}
