use super::{
    HrtfAcousticParams, HrtfDirection, HrtfElevationRing, HrtfGridError, HrtfGridSpec,
    HrtfSamplePoint, angular_distance_deg, flush_denormal, normalize_azimuth_deg,
    standard_ring_azimuths, validate_elevation_deg,
};

fn build_synthetic_grid() -> Result<HrtfGridSpec, HrtfGridError> {
    let elevations = [-30.0_f64, 0.0_f64, 30.0_f64];
    let azimuths = [0.0_f64, 90.0_f64, 180.0_f64, 270.0_f64];
    let mut samples = Vec::new();
    for &el in &elevations {
        for &az in &azimuths {
            let dir = HrtfDirection::new(az, el)?;
            let itd = az / 100.0 + el / 60.0;
            let ild = (az.to_radians().sin()) * 6.0;
            let left = vec![1.0 + el / 100.0, az / 360.0, 0.25, -0.1];
            let right = vec![1.0 - el / 100.0, 1.0 - az / 360.0, -0.25, 0.1];
            samples.push(HrtfSamplePoint {
                direction: dir,
                itd_samples: itd,
                ild_db: ild,
                left_taps: left,
                right_taps: right,
            });
        }
    }
    HrtfGridSpec::new(48_000.0, 4, samples)
}

#[test]
fn test_normalize_azimuth_wraps_and_rejects_non_finite() {
    assert_eq!(normalize_azimuth_deg(-90.0), Ok(270.0));
    assert_eq!(normalize_azimuth_deg(360.0), Ok(0.0));
    assert_eq!(normalize_azimuth_deg(725.5), Ok(5.5));
    assert!(matches!(
        normalize_azimuth_deg(f64::NAN),
        Err(HrtfGridError::NonFiniteAngle { .. })
    ));
    assert!(matches!(
        normalize_azimuth_deg(f64::INFINITY),
        Err(HrtfGridError::NonFiniteAngle { .. })
    ));
}

#[test]
fn test_validate_elevation_bounds_and_chinese_errors() {
    assert_eq!(validate_elevation_deg(-90.0), Ok(-90.0));
    assert_eq!(validate_elevation_deg(90.0), Ok(90.0));
    assert_eq!(validate_elevation_deg(-0.0), Ok(0.0));
    let err = validate_elevation_deg(95.0);
    assert!(matches!(
        err,
        Err(HrtfGridError::ElevationOutOfRange { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("仰角"));
        assert!(e.to_string().contains("95.000"));
    }
}

#[test]
fn test_direction_vector_and_great_circle_distance() {
    let Ok(front) = HrtfDirection::new(0.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(right) = HrtfDirection::new(90.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(top) = HrtfDirection::new(0.0, 90.0) else {
        assert!(false);
        return;
    };
    let v_front = front.to_unit_vector();
    assert!((v_front[0]).abs() < 1e-12);
    assert!((v_front[1] - 1.0).abs() < 1e-12);
    assert!((v_front[2]).abs() < 1e-12);

    assert!((front.great_circle_distance_deg(&right) - 90.0).abs() < 1e-9);
    assert!((front.great_circle_distance_deg(&top) - 90.0).abs() < 1e-9);
    assert!((angular_distance_deg(350.0, 10.0) - 20.0).abs() < 1e-9);
}

#[test]
fn test_standard_ring_azimuths_and_invalid_step() {
    let Ok(azs) = standard_ring_azimuths(90.0) else {
        assert!(false);
        return;
    };
    assert_eq!(azs, vec![0.0, 90.0, 180.0, 270.0]);
    assert!(matches!(
        standard_ring_azimuths(0.0),
        Err(HrtfGridError::InvalidGridSpacing { .. })
    ));
    assert!(matches!(
        standard_ring_azimuths(400.0),
        Err(HrtfGridError::InvalidGridSpacing { .. })
    ));
}

#[test]
fn test_acoustic_params_woodworth_itd_symmetry() {
    let Ok(params) = HrtfAcousticParams::default_for_rate(48_000.0) else {
        assert!(false);
        return;
    };
    assert!((params.head_radius_m() - 0.0875).abs() < 1e-12);
    assert!((params.speed_of_sound_mps() - 343.0).abs() < 1e-12);
    assert!((params.sample_rate_hz() - 48_000.0).abs() < 1e-12);

    let Ok(front) = HrtfDirection::new(0.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(left) = HrtfDirection::new(270.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(right) = HrtfDirection::new(90.0, 0.0) else {
        assert!(false);
        return;
    };
    assert!(params.woodworth_itd_seconds(front).abs() < 1e-12);
    let itd_l = params.woodworth_itd_samples(left);
    let itd_r = params.woodworth_itd_samples(right);
    assert!(itd_r > 0.0);
    assert!((itd_l + itd_r).abs() < 1e-9);

    assert!(matches!(
        HrtfAcousticParams::new(-0.1, 343.0, 48_000.0),
        Err(HrtfGridError::InvalidHeadRadius { .. })
    ));
    assert!(matches!(
        HrtfAcousticParams::new(0.0875, 0.0, 48_000.0),
        Err(HrtfGridError::InvalidSpeedOfSound { .. })
    ));
    assert!(matches!(
        HrtfAcousticParams::new(0.0875, 343.0, -48_000.0),
        Err(HrtfGridError::InvalidSampleRate { .. })
    ));
}

#[test]
fn test_grid_validation_errors() {
    let Ok(dir) = HrtfDirection::new(0.0, 0.0) else {
        assert!(false);
        return;
    };
    let sample = HrtfSamplePoint {
        direction: dir,
        itd_samples: 0.0,
        ild_db: 0.0,
        left_taps: vec![1.0, 0.0],
        right_taps: vec![1.0, 0.0],
    };
    assert!(matches!(
        HrtfGridSpec::new(48_000.0, 0, vec![sample.clone()]),
        Err(HrtfGridError::ZeroTapCount)
    ));
    assert!(matches!(
        HrtfGridSpec::new(48_000.0, 2, vec![]),
        Err(HrtfGridError::EmptyElevationRing)
    ));
    assert!(matches!(
        HrtfGridSpec::new(48_000.0, 4, vec![sample.clone()]),
        Err(HrtfGridError::TapCountMismatch { .. })
    ));
    assert!(matches!(
        HrtfGridSpec::new(48_000.0, 2, vec![sample.clone(), sample.clone()]),
        Err(HrtfGridError::DuplicateAzimuth { .. })
    ));
    let mut bad_sample = sample.clone();
    bad_sample.left_taps[1] = f64::NAN;
    assert!(matches!(
        HrtfGridSpec::new(48_000.0, 2, vec![bad_sample]),
        Err(HrtfGridError::NonFiniteTapValue { .. })
    ));
    let empty_ring = HrtfElevationRing {
        elevation_deg: 0.0,
        points: Vec::new(),
    };
    assert!(matches!(
        HrtfGridSpec::from_rings(48_000.0, 2, vec![empty_ring]),
        Err(HrtfGridError::EmptyAzimuthRing { .. })
    ));
    let ring = HrtfElevationRing {
        elevation_deg: 0.0,
        points: vec![sample],
    };
    assert!(matches!(
        HrtfGridSpec::from_rings(48_000.0, 2, vec![ring.clone(), ring]),
        Err(HrtfGridError::DuplicateElevation { .. })
    ));
}

#[test]
fn test_bilinear_interpolation_exact_midpoint_and_wrap() {
    let Ok(grid) = build_synthetic_grid() else {
        assert!(false);
        return;
    };
    assert_eq!(grid.ring_count(), 3);
    assert_eq!(grid.total_points(), 12);
    assert_eq!(grid.tap_count(), 4);
    assert!((grid.sample_rate_hz() - 48_000.0).abs() < 1e-12);
    assert_eq!(grid.rings().len(), 3);

    let Ok(mid) = HrtfDirection::new(45.0, 15.0) else {
        assert!(false);
        return;
    };
    let Ok(interp) = grid.interpolate(mid) else {
        assert!(false);
        return;
    };
    assert!(interp.weights.is_normalized(1e-12));
    assert_eq!(interp.weights.lower_ring_index, 1);
    assert_eq!(interp.weights.upper_ring_index, 2);
    assert!((interp.weights.elevation_t - 0.5).abs() < 1e-12);
    assert!((interp.weights.lower_az_t - 0.5).abs() < 1e-12);
    assert!((interp.weights.upper_az_t - 0.5).abs() < 1e-12);

    let expected_itd = 0.25 * ((0.0 + 0.0) + (0.9 + 0.0) + (0.0 + 0.5) + (0.9 + 0.5));
    assert!((interp.itd_samples - expected_itd).abs() < 1e-12);
    assert!((interp.ild_db - 3.0).abs() < 1e-12);
    assert!((interp.left_taps[0] - 1.15).abs() < 1e-12);
    assert!((interp.right_taps[0] - 0.85).abs() < 1e-12);

    let fp1 = interp.fingerprint_fnv1a64();
    let Ok(interp2) = grid.interpolate(mid) else {
        assert!(false);
        return;
    };
    assert_eq!(fp1, interp2.fingerprint_fnv1a64());

    let Ok(wrap_q) = HrtfDirection::new(315.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(wrap_w) = grid.locate_bilinear(wrap_q) else {
        assert!(false);
        return;
    };
    assert_eq!(wrap_w.lower_az_left, 3);
    assert_eq!(wrap_w.lower_az_right, 0);
    assert!((wrap_w.lower_az_t - 0.5).abs() < 1e-12);
    assert!(wrap_w.is_normalized(1e-12));
}

#[test]
fn test_elevation_clamping_and_denormal_flush() {
    let Ok(grid) = build_synthetic_grid() else {
        assert!(false);
        return;
    };
    let Ok(low) = HrtfDirection::new(0.0, -75.0) else {
        assert!(false);
        return;
    };
    let Ok(high) = HrtfDirection::new(0.0, 85.0) else {
        assert!(false);
        return;
    };
    let Ok(w_low) = grid.locate_bilinear(low) else {
        assert!(false);
        return;
    };
    let Ok(w_high) = grid.locate_bilinear(high) else {
        assert!(false);
        return;
    };
    assert_eq!(w_low.lower_ring_index, 0);
    assert_eq!(w_low.upper_ring_index, 0);
    assert_eq!(w_high.lower_ring_index, 2);
    assert_eq!(w_high.upper_ring_index, 2);

    assert_eq!(flush_denormal(1e-25), 0.0);
    assert_eq!(flush_denormal(f64::NAN), 0.0);
    assert_eq!(flush_denormal(0.5), 0.5);
}
