use super::{
    CartesianCoord, CoordinateBounds, InterpolationMode, SphericalCoord, TrajectoryKeyframe,
    TrajectorySpecError, TrajectoryTrack, cartesian_to_spherical, clamp_spherical,
    evaluate_trajectory, evaluate_trajectory_with_bounds, from_json_str, interpolate_azimuth_deg,
    normalize_azimuth_deg, shortest_azimuth_delta_deg, spherical_to_cartesian,
    spherical_to_unit_cartesian, to_json_string,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn spherical_cartesian_roundtrip_is_lossless() -> Result<(), TrajectorySpecError> {
    let samples = [
        (0.0, 0.0, 1.0),
        (30.0, 0.0, 2.5),
        (-30.0, 15.0, 4.0),
        (90.0, -20.0, 6.25),
        (-90.0, 45.0, 12.0),
        (135.0, 30.0, 0.5),
        (-135.0, -45.0, 20.0),
        (180.0, 0.0, 30.0),
        (0.0, 90.0, 5.0),
        (0.0, -90.0, 0.25),
    ];

    for (az, el, dist) in samples {
        let orig = SphericalCoord::new(az, el, dist)?;
        let unit = spherical_to_unit_cartesian(orig)?;
        assert!(approx_eq(unit.norm(), 1.0, 1e-12));

        let cart = spherical_to_cartesian(orig)?;
        let back = cartesian_to_spherical(cart)?;
        assert!(approx_eq(back.elevation_deg, orig.elevation_deg, 1e-10));
        assert!(approx_eq(back.distance_m, orig.distance_m, 1e-10));
        if orig.elevation_deg.abs() < 89.9 {
            let delta = shortest_azimuth_delta_deg(orig.azimuth_deg, back.azimuth_deg)?;
            assert!(delta.abs() <= 1e-10);
        } else {
            assert_eq!(back.azimuth_deg, 0.0);
        }
    }
    Ok(())
}

#[test]
fn zero_vector_returns_chinese_error() {
    let err = cartesian_to_spherical(CartesianCoord::new(0.0, 0.0, 0.0));
    assert!(matches!(err, Err(TrajectorySpecError::ZeroVector)));
    if let Err(e) = err {
        assert!(e.message_zh().contains("零向量"));
    }
}

#[test]
fn azimuth_shortest_path_crosses_plus_minus_180() -> Result<(), TrajectorySpecError> {
    assert!(approx_eq(
        shortest_azimuth_delta_deg(170.0, -170.0)?,
        20.0,
        1e-12
    ));
    assert!(approx_eq(
        shortest_azimuth_delta_deg(-170.0, 170.0)?,
        -20.0,
        1e-12
    ));
    assert!(approx_eq(
        interpolate_azimuth_deg(170.0, -170.0, 0.5)?,
        180.0,
        1e-12
    ));
    assert!(approx_eq(
        interpolate_azimuth_deg(170.0, -170.0, 0.75)?,
        -175.0,
        1e-12
    ));
    assert!(approx_eq(normalize_azimuth_deg(540.0)?, 180.0, 1e-12));
    assert!(approx_eq(normalize_azimuth_deg(-190.0)?, 170.0, 1e-12));
    Ok(())
}

#[test]
fn elevation_and_distance_clamping_reports_flags() -> Result<(), TrajectorySpecError> {
    let bounds = CoordinateBounds {
        min_elevation_deg: -45.0,
        max_elevation_deg: 60.0,
        min_distance_m: 1.0,
        max_distance_m: 15.0,
    };
    let clamped = clamp_spherical(
        SphericalCoord {
            azimuth_deg: 200.0,
            elevation_deg: 80.0,
            distance_m: 0.4,
        },
        bounds,
    )?;
    assert!(clamped.azimuth_wrapped);
    assert!(clamped.elevation_clamped);
    assert!(clamped.distance_clamped);
    assert!(approx_eq(clamped.coord.azimuth_deg, -160.0, 1e-12));
    assert!(approx_eq(clamped.coord.elevation_deg, 60.0, 1e-12));
    assert!(approx_eq(clamped.coord.distance_m, 1.0, 1e-12));

    let bad_bounds = CoordinateBounds {
        min_elevation_deg: 30.0,
        max_elevation_deg: 10.0,
        min_distance_m: 1.0,
        max_distance_m: 10.0,
    };
    let err = bad_bounds.validate();
    assert!(matches!(
        err,
        Err(TrajectorySpecError::InvalidBounds { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("边界配置"));
    }
    Ok(())
}

#[test]
fn interpolation_modes_linear_step_and_catmull_rom() -> Result<(), TrajectorySpecError> {
    let track = TrajectoryTrack::new(
        7,
        vec![
            TrajectoryKeyframe {
                time_tick: 0,
                position: SphericalCoord::new(170.0, 0.0, 2.0)?,
                spread: 0.1,
                gain_linear: 1.0,
                mode: InterpolationMode::Linear,
            },
            TrajectoryKeyframe {
                time_tick: 100,
                position: SphericalCoord::new(-170.0, 20.0, 6.0)?,
                spread: 0.5,
                gain_linear: 0.5,
                mode: InterpolationMode::Step,
            },
            TrajectoryKeyframe {
                time_tick: 200,
                position: SphericalCoord::new(-150.0, 40.0, 10.0)?,
                spread: 0.8,
                gain_linear: 1.0,
                mode: InterpolationMode::CatmullRom,
            },
            TrajectoryKeyframe {
                time_tick: 300,
                position: SphericalCoord::new(-120.0, 50.0, 12.0)?,
                spread: 0.9,
                gain_linear: 1.2,
                mode: InterpolationMode::CatmullRom,
            },
        ],
    )?;

    let mid_linear = evaluate_trajectory(&track, 50)?;
    assert!(approx_eq(
        mid_linear.position.azimuth_deg.abs(),
        180.0,
        1e-9
    ));
    assert!(approx_eq(mid_linear.position.elevation_deg, 10.0, 1e-9));
    assert!(approx_eq(mid_linear.position.distance_m, 4.0, 1e-9));
    assert!(approx_eq(mid_linear.spread, 0.3, 1e-9));

    let mid_step = evaluate_trajectory(&track, 150)?;
    assert!(approx_eq(mid_step.position.azimuth_deg, -170.0, 1e-9));
    assert!(approx_eq(mid_step.position.distance_m, 6.0, 1e-9));

    let bounded = evaluate_trajectory_with_bounds(
        &track,
        250,
        CoordinateBounds {
            min_elevation_deg: -30.0,
            max_elevation_deg: 35.0,
            min_distance_m: 1.0,
            max_distance_m: 8.0,
        },
    )?;
    assert!(approx_eq(bounded.position.elevation_deg, 35.0, 1e-9));
    assert!(approx_eq(bounded.position.distance_m, 8.0, 1e-9));
    Ok(())
}

#[test]
fn catmull_rom_crosses_plus_minus_180_without_jump() -> Result<(), TrajectorySpecError> {
    let track = TrajectoryTrack::new(
        11,
        vec![
            TrajectoryKeyframe {
                time_tick: 0,
                position: SphericalCoord::new(150.0, 0.0, 3.0)?,
                spread: 0.0,
                gain_linear: 1.0,
                mode: InterpolationMode::CatmullRom,
            },
            TrajectoryKeyframe {
                time_tick: 100,
                position: SphericalCoord::new(170.0, 0.0, 3.0)?,
                spread: 0.0,
                gain_linear: 1.0,
                mode: InterpolationMode::CatmullRom,
            },
            TrajectoryKeyframe {
                time_tick: 200,
                position: SphericalCoord::new(-170.0, 0.0, 3.0)?,
                spread: 0.0,
                gain_linear: 1.0,
                mode: InterpolationMode::CatmullRom,
            },
            TrajectoryKeyframe {
                time_tick: 300,
                position: SphericalCoord::new(-150.0, 0.0, 3.0)?,
                spread: 0.0,
                gain_linear: 1.0,
                mode: InterpolationMode::CatmullRom,
            },
        ],
    )?;

    let p = evaluate_trajectory(&track, 150)?;
    assert!(approx_eq(p.position.azimuth_deg.abs(), 180.0, 1e-9));
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_validation() -> Result<(), TrajectorySpecError> {
    let track = TrajectoryTrack::new(
        42,
        vec![
            TrajectoryKeyframe {
                time_tick: 0,
                position: SphericalCoord::new(-0.0, -0.0, 1.5)?,
                spread: 0.25,
                gain_linear: 1.0,
                mode: InterpolationMode::Linear,
            },
            TrajectoryKeyframe {
                time_tick: 480,
                position: SphericalCoord::new(-175.25, 32.5, 8.75)?,
                spread: 0.5,
                gain_linear: 0.8,
                mode: InterpolationMode::CatmullRom,
            },
        ],
    )?;

    let json_a = to_json_string(&track)?;
    let json_b = to_json_string(&track)?;
    assert_eq!(json_a, json_b);

    let parsed = from_json_str(&json_a)?;
    assert_eq!(parsed, track);

    let json_c = to_json_string(&parsed)?;
    assert_eq!(json_a, json_c);

    let bad_ver = from_json_str("{\"schema_version\":99,\"object_id\":1,\"keyframes\":[]}");
    assert!(matches!(
        bad_ver,
        Err(TrajectorySpecError::UnsupportedSchemaVersion { .. })
    ));

    let bad_field =
        from_json_str("{\"schema_version\":1,\"object_id\":1,\"extra\":true,\"keyframes\":[]}");
    assert!(matches!(
        bad_field,
        Err(TrajectorySpecError::UnknownField { .. })
    ));
    Ok(())
}

#[test]
fn rejects_empty_unsorted_and_duplicate_keyframes() -> Result<(), TrajectorySpecError> {
    let empty = TrajectoryTrack::new(1, vec![]);
    assert!(matches!(empty, Err(TrajectorySpecError::EmptyKeyframes)));

    let k1 = TrajectoryKeyframe {
        time_tick: 100,
        position: SphericalCoord::new(0.0, 0.0, 1.0)?,
        spread: 0.0,
        gain_linear: 1.0,
        mode: InterpolationMode::Linear,
    };
    let k2 = TrajectoryKeyframe {
        time_tick: 50,
        ..k1
    };
    let unsorted = TrajectoryTrack::new(1, vec![k1, k2]);
    assert!(matches!(
        unsorted,
        Err(TrajectorySpecError::UnsortedKeyframes { .. })
    ));

    let dup = TrajectoryTrack::new(1, vec![k1, k1]);
    assert!(matches!(
        dup,
        Err(TrajectorySpecError::DuplicateKeyframeTick { .. })
    ));
    Ok(())
}
