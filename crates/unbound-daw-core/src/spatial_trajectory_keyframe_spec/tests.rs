use super::*;

fn sample_pose(az: f64, el: f64, dist: f64) -> SphericalKeyframePose {
    SphericalKeyframePose {
        azimuth_deg: az,
        elevation_deg: el,
        distance_m: dist,
        spread: 0.25,
        gain_linear: 1.0,
    }
}

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn azimuth_wrap_and_shortest_arc_cross_180() {
    assert!(approx_eq(normalize_azimuth_deg(190.0), -170.0, 1.0e-9));
    assert!(approx_eq(normalize_azimuth_deg(-190.0), 170.0, 1.0e-9));
    assert!(approx_eq(normalize_azimuth_deg(-180.0), 180.0, 1.0e-9));
    assert_eq!(normalize_azimuth_deg(-0.0).to_bits(), 0.0_f64.to_bits());

    let delta_pos = shortest_azimuth_delta_deg(170.0, -170.0);
    assert!(approx_eq(delta_pos, 20.0, 1.0e-9));

    let delta_neg = shortest_azimuth_delta_deg(-170.0, 170.0);
    assert!(approx_eq(delta_neg, -20.0, 1.0e-9));
}

#[test]
fn linear_and_slerp_cross_boundary_shortest_arc() {
    let from = sample_pose(170.0, 0.0, 2.0);
    let to = sample_pose(-170.0, 0.0, 4.0);

    let mid_linear = interpolate_pose(from, to, 0.5, KeyframeInterpolationMode::Linear);
    assert!(mid_linear.is_ok());
    if let Ok(pose) = mid_linear {
        assert!(approx_eq(pose.azimuth_deg.abs(), 180.0, 1.0e-9));
        assert!(approx_eq(pose.elevation_deg, 0.0, 1.0e-9));
        assert!(approx_eq(pose.distance_m, 3.0, 1.0e-9));
    }

    let mid_slerp = interpolate_pose(from, to, 0.5, KeyframeInterpolationMode::SphericalSlerp);
    assert!(mid_slerp.is_ok());
    if let Ok(pose) = mid_slerp {
        assert!(approx_eq(pose.azimuth_deg.abs(), 180.0, 1.0e-6));
        assert!(approx_eq(pose.elevation_deg, 0.0, 1.0e-6));
        assert!(approx_eq(pose.distance_m, 3.0, 1.0e-9));
    }
}

#[test]
fn slerp_elevated_arc_and_antipodal_fallback() {
    let from = sample_pose(175.0, 30.0, 3.0);
    let to = sample_pose(-175.0, 30.0, 3.0);
    let res = interpolate_pose(from, to, 0.5, KeyframeInterpolationMode::SphericalSlerp);
    assert!(res.is_ok());
    if let Ok(pose) = res {
        assert!(approx_eq(pose.azimuth_deg.abs(), 180.0, 1.0e-6));
        assert!(pose.elevation_deg >= 30.0);
    }

    let anti_a = sample_pose(0.0, 0.0, 2.0);
    let anti_b = sample_pose(180.0, 0.0, 2.0);
    let anti = interpolate_pose(
        anti_a,
        anti_b,
        0.5,
        KeyframeInterpolationMode::SphericalSlerp,
    );
    assert!(anti.is_ok());
    if let Ok(pose) = anti {
        assert!(pose.azimuth_deg.is_finite());
        assert!(pose.elevation_deg.is_finite());
    }
}

#[test]
fn step_and_smoothstep_modes_behave_accurately() {
    let from = sample_pose(0.0, 10.0, 1.0);
    let to = sample_pose(90.0, 50.0, 5.0);

    let step_mid = interpolate_pose(from, to, 0.9, KeyframeInterpolationMode::Step);
    assert!(step_mid.is_ok());
    if let Ok(pose) = step_mid {
        assert!(approx_eq(pose.azimuth_deg, 0.0, 1.0e-9));
    }

    let smooth_q = interpolate_pose(from, to, 0.25, KeyframeInterpolationMode::SmoothStep);
    assert!(smooth_q.is_ok());
    if let Ok(pose) = smooth_q {
        let target_u = 0.25 * 0.25 * (3.0 - 2.0 * 0.25);
        assert!(approx_eq(pose.azimuth_deg, 90.0 * target_u, 1.0e-9));
    }
}

#[test]
fn clamp_pose_safety_bounds_and_flags() {
    let bounds = TrajectoryConstraintBounds {
        min_elevation_deg: -45.0,
        max_elevation_deg: 60.0,
        min_distance_m: 0.5,
        max_distance_m: 12.0,
        ..TrajectoryConstraintBounds::default()
    };
    let raw = SphericalKeyframePose {
        azimuth_deg: 210.0,
        elevation_deg: 88.0,
        distance_m: 0.1,
        spread: 1.8,
        gain_linear: -0.5,
    };
    let res = clamp_pose_to_bounds(raw, bounds);
    assert!(res.is_ok());
    if let Ok(clamped) = res {
        assert!(clamped.azimuth_wrapped);
        assert!(clamped.elevation_clamped);
        assert!(clamped.distance_clamped);
        assert!(clamped.spread_clamped);
        assert!(clamped.gain_clamped);
        assert!(approx_eq(clamped.pose.azimuth_deg, -150.0, 1.0e-9));
        assert!(approx_eq(clamped.pose.elevation_deg, 60.0, 1.0e-9));
        assert!(approx_eq(clamped.pose.distance_m, 0.5, 1.0e-9));
        assert!(approx_eq(clamped.pose.spread, 1.0, 1.0e-9));
        assert!(approx_eq(clamped.pose.gain_linear, 0.0, 1.0e-9));
    }
}

#[test]
fn rate_limits_pass_and_reject_excessive_velocity() {
    let bounds = TrajectoryConstraintBounds {
        max_azimuth_deg_per_sec: 180.0,
        max_elevation_deg_per_sec: 90.0,
        max_distance_m_per_sec: 10.0,
        ..TrajectoryConstraintBounds::default()
    };
    let prev = TrajectoryKeyframeSpec {
        tick: 0,
        pose: sample_pose(170.0, 0.0, 2.0),
        mode: KeyframeInterpolationMode::Linear,
    };
    let ok_next = TrajectoryKeyframeSpec {
        tick: 1000,
        pose: sample_pose(-170.0, 30.0, 5.0),
        mode: KeyframeInterpolationMode::Linear,
    };
    let metrics = check_segment_rate_limits(prev, ok_next, 1000.0, bounds);
    assert!(metrics.is_ok());
    if let Ok(m) = metrics {
        assert!(approx_eq(m.azimuth_deg_per_sec, 20.0, 1.0e-9));
        assert!(approx_eq(m.elevation_deg_per_sec, 30.0, 1.0e-9));
        assert!(approx_eq(m.distance_m_per_sec, 3.0, 1.0e-9));
    }

    let fast_next = TrajectoryKeyframeSpec {
        tick: 100,
        pose: sample_pose(-120.0, 0.0, 2.0),
        mode: KeyframeInterpolationMode::Linear,
    };
    let err = check_segment_rate_limits(prev, fast_next, 1000.0, bounds);
    assert!(matches!(
        err,
        Err(SpatialTrajectoryError::AzimuthRateExceeded { .. })
    ));
}

#[test]
fn loop_and_ping_pong_closure_validation() {
    let bounds = TrajectoryConstraintBounds::default();
    let tol = ClosureTolerance::default();

    let closed_loop = [
        TrajectoryKeyframeSpec {
            tick: 0,
            pose: sample_pose(179.9, 10.0, 3.0),
            mode: KeyframeInterpolationMode::SphericalSlerp,
        },
        TrajectoryKeyframeSpec {
            tick: 1000,
            pose: sample_pose(0.0, 20.0, 4.0),
            mode: KeyframeInterpolationMode::SphericalSlerp,
        },
        TrajectoryKeyframeSpec {
            tick: 2000,
            pose: sample_pose(-179.9, 10.0, 3.0),
            mode: KeyframeInterpolationMode::SphericalSlerp,
        },
    ];
    let report =
        validate_trajectory_closure(&closed_loop, TrajectoryLoopMode::Loop, tol, 1000.0, bounds);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert!(rep.is_closed);
        assert!(approx_eq(rep.seam_azimuth_delta_deg, 0.2, 1.0e-6));
    }

    let open_loop = [
        TrajectoryKeyframeSpec {
            tick: 0,
            pose: sample_pose(0.0, 0.0, 2.0),
            mode: KeyframeInterpolationMode::Linear,
        },
        TrajectoryKeyframeSpec {
            tick: 1000,
            pose: sample_pose(45.0, 0.0, 2.0),
            mode: KeyframeInterpolationMode::Linear,
        },
    ];
    let loop_err =
        validate_trajectory_closure(&open_loop, TrajectoryLoopMode::Loop, tol, 1000.0, bounds);
    assert!(matches!(
        loop_err,
        Err(SpatialTrajectoryError::LoopClosureFailed {
            axis: "azimuth_deg",
            ..
        })
    ));

    let ping_pong_ok = validate_trajectory_closure(
        &open_loop,
        TrajectoryLoopMode::PingPong,
        tol,
        1000.0,
        bounds,
    );
    assert!(ping_pong_ok.is_ok());
}

#[test]
fn ping_pong_and_loop_export_is_deterministic_with_stable_fnv1a64() {
    let bounds = TrajectoryConstraintBounds::default();
    let keyframes = [
        TrajectoryKeyframeSpec {
            tick: 0,
            pose: sample_pose(170.0, 0.0, 2.0),
            mode: KeyframeInterpolationMode::SphericalSlerp,
        },
        TrajectoryKeyframeSpec {
            tick: 100,
            pose: sample_pose(-170.0, 15.0, 4.0),
            mode: KeyframeInterpolationMode::SphericalSlerp,
        },
    ];
    let req = TrajectorySamplingRequest {
        start_tick: 0,
        end_tick: 200,
        step_ticks: 50,
        ticks_per_second: 100.0,
        loop_mode: TrajectoryLoopMode::PingPong,
        clamp_to_bounds: true,
    };

    let export_a = export_sampled_trajectory(&keyframes, req, bounds);
    let export_b = export_sampled_trajectory(&keyframes, req, bounds);
    assert!(export_a.is_ok());
    assert!(export_b.is_ok());

    if let (Ok(a), Ok(b)) = (export_a, export_b) {
        assert_eq!(a.points.len(), 5);
        assert_eq!(a.fingerprint_fnv1a64, b.fingerprint_fnv1a64);
        assert_eq!(a.points, b.points);
        assert!(approx_eq(a.points[0].pose.azimuth_deg, 170.0, 1.0e-6));
        assert!(approx_eq(a.points[2].pose.azimuth_deg, -170.0, 1.0e-6));
        assert!(approx_eq(a.points[4].pose.azimuth_deg, 170.0, 1.0e-6));
    }
}

#[test]
fn rejects_non_finite_and_invalid_inputs_with_zh_messages() {
    let nan_pose = sample_pose(f64::NAN, 0.0, 2.0);
    let res = validate_pose_finite(nan_pose);
    assert!(matches!(
        res,
        Err(SpatialTrajectoryError::NonFiniteValue { .. })
    ));
    if let Err(err) = res {
        assert!(!err.message_zh().is_empty());
        assert!(err.to_string().contains("非有限数值"));
    }

    let bounds = TrajectoryConstraintBounds::default();
    let req = TrajectorySamplingRequest {
        start_tick: 100,
        end_tick: 50,
        step_ticks: 10,
        ticks_per_second: 480.0,
        loop_mode: TrajectoryLoopMode::OneShot,
        clamp_to_bounds: true,
    };
    let keyframes = [TrajectoryKeyframeSpec {
        tick: 0,
        pose: sample_pose(0.0, 0.0, 2.0),
        mode: KeyframeInterpolationMode::Linear,
    }];
    let bad_win = export_sampled_trajectory(&keyframes, req, bounds);
    assert!(matches!(
        bad_win,
        Err(SpatialTrajectoryError::InvalidSamplingWindow { .. })
    ));
}
