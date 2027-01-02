use super::{
    EulerAnglesDeg, HeadPoseSample, HeadQuaternion, HeadTrackCalibrationRegistry,
    HeadTrackQuatError, ZeroPointCalibration,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn euler_normalization_wraps_and_clamps_limits() {
    let e = EulerAnglesDeg::new(195.0, 120.0, -210.0);
    assert!(e.is_ok());
    let norm = e
        .map_err(|_| ())
        .and_then(|v| v.normalized().map_err(|_| ()));
    assert!(norm.is_ok());
    if let Ok(n) = norm {
        assert!(n.yaw_deg > -180.0 && n.yaw_deg <= 180.0);
        assert!(n.pitch_deg >= -90.0 && n.pitch_deg <= 90.0);
        assert!(n.roll_deg > -180.0 && n.roll_deg <= 180.0);
        assert!(approx_eq(n.pitch_deg, 60.0, 1e-9));
        let clamped = n.clamp_limits((-90.0, 90.0), (-45.0, 45.0), (-30.0, 30.0));
        assert!(clamped.is_ok());
        if let Ok(c) = clamped {
            assert!(approx_eq(c.pitch_deg, 45.0, 1e-9));
        }
    }
}

#[test]
fn euler_and_quaternion_roundtrip_preserves_orientation() {
    let input = EulerAnglesDeg::new(35.0, -18.0, 12.0);
    assert!(input.is_ok());
    if let Ok(e) = input {
        let q = HeadQuaternion::from_euler_ypr_deg(e);
        assert!(q.is_ok());
        if let Ok(quat) = q {
            assert!(approx_eq(quat.norm(), 1.0, 1e-12));
            let back = quat.to_euler_ypr_deg();
            assert!(back.is_ok());
            if let Ok(b) = back {
                assert!(approx_eq(b.yaw_deg, 35.0, 1e-9));
                assert!(approx_eq(b.pitch_deg, -18.0, 1e-9));
                assert!(approx_eq(b.roll_deg, 12.0, 1e-9));
            }
        }
    }
}

#[test]
fn slerp_takes_shortest_path_and_keeps_unit_norm() {
    let q0 = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 0.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    let q1 = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 90.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    assert!(q0.is_ok() && q1.is_ok());
    if let (Ok(a), Ok(b)) = (q0, q1) {
        let negated_b = HeadQuaternion {
            w: -b.w,
            x: -b.x,
            y: -b.y,
            z: -b.z,
        };
        let mid = a.slerp(&negated_b, 0.5);
        assert!(mid.is_ok());
        if let Ok(m) = mid {
            assert!(approx_eq(m.norm(), 1.0, 1e-12));
            let e = m.to_euler_ypr_deg();
            assert!(e.is_ok());
            if let Ok(angles) = e {
                assert!(approx_eq(angles.yaw_deg, 45.0, 1e-9));
                assert!(approx_eq(angles.pitch_deg, 0.0, 1e-9));
                assert!(approx_eq(angles.roll_deg, 0.0, 1e-9));
            }
        }
    }
}

#[test]
fn slerp_handles_near_identical_quaternions_and_rejects_bad_t() {
    let a = HeadQuaternion::identity();
    let b = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 0.02,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    assert!(b.is_ok());
    if let Ok(target) = b {
        let mid = a.slerp(&target, 0.5);
        assert!(mid.is_ok());
        if let Ok(m) = mid {
            assert!(approx_eq(m.norm(), 1.0, 1e-12));
            let dist = a.angular_distance_deg(&m);
            assert!(dist.is_ok());
            if let Ok(d) = dist {
                assert!(approx_eq(d, 0.01, 1e-4));
            }
        }
        assert_eq!(
            a.slerp(&target, -0.1),
            Err(HeadTrackQuatError::InvalidInterpolationParam)
        );
        assert_eq!(
            a.slerp(&target, 1.2),
            Err(HeadTrackQuatError::InvalidInterpolationParam)
        );
    }
}

#[test]
fn zero_point_calibration_removes_reference_offset_and_detects_drift() {
    let ref_q = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 30.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    let sample_q = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 45.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    assert!(ref_q.is_ok() && sample_q.is_ok());
    if let (Ok(rq), Ok(sq)) = (ref_q, sample_q) {
        let cal = ZeroPointCalibration::new("studio_front", rq, 10.0);
        assert!(cal.is_ok());
        if let Ok(c) = cal {
            let applied = c.apply(&sq);
            assert!(applied.is_ok());
            if let Ok(rel) = applied {
                let e = rel.to_euler_ypr_deg();
                assert!(e.is_ok());
                if let Ok(angles) = e {
                    assert!(approx_eq(angles.yaw_deg, 15.0, 1e-9));
                }
            }
            let drift = c.needs_recalibration(&sq);
            assert_eq!(drift, Ok(true));
        }
    }
}

#[test]
fn registry_interpolates_track_and_recenters_average() {
    let mut reg = HeadTrackCalibrationRegistry::new();
    let cal = ZeroPointCalibration::new("default", HeadQuaternion::identity(), 5.0);
    assert!(cal.is_ok());
    if let Ok(c) = cal {
        assert!(reg.register_profile(c).is_ok());
    }
    assert!(reg.profile_names().contains("default"));

    let q0 = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 10.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    let q1 = HeadQuaternion::from_euler_ypr_deg(EulerAnglesDeg {
        yaw_deg: 50.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    });
    assert!(q0.is_ok() && q1.is_ok());
    if let (Ok(a), Ok(b)) = (q0, q1) {
        let s0 = HeadPoseSample::new(100.0, a);
        let s1 = HeadPoseSample::new(200.0, b);
        assert!(s0.is_ok() && s1.is_ok());
        if let (Ok(p0), Ok(p1)) = (s0, s1) {
            let mid = reg.interpolate_track("default", &p0, &p1, 150.0);
            assert!(mid.is_ok());
            if let Ok(m) = mid {
                let e = m.to_euler_ypr_deg();
                assert!(e.is_ok());
                if let Ok(angles) = e {
                    assert!(approx_eq(angles.yaw_deg, 30.0, 1e-9));
                }
            }
            assert_eq!(
                reg.interpolate_track("default", &p1, &p0, 150.0),
                Err(HeadTrackQuatError::InvalidSampleTimestamp)
            );
        }

        let avg = reg.recenter_average("default", &[a, b]);
        assert!(avg.is_ok());
        if let Ok(center) = avg {
            let e = center.to_euler_ypr_deg();
            assert!(e.is_ok());
            if let Ok(angles) = e {
                assert!(approx_eq(angles.yaw_deg, 30.0, 1e-9));
            }
        }
    }
}

#[test]
fn error_paths_return_chinese_messages_and_handle_degeneracy() {
    let zero = HeadQuaternion {
        w: 0.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let err = zero.normalized();
    assert_eq!(err, Err(HeadTrackQuatError::DegenerateNorm));
    if let Err(e) = err {
        assert!(!e.to_string().is_empty());
        assert!(e.to_string().contains("范数"));
    }

    let nan_res = HeadQuaternion::new(f64::NAN, 0.0, 0.0, 0.0);
    assert_eq!(nan_res, Err(HeadTrackQuatError::NonFiniteComponent));

    let bad_cal = ZeroPointCalibration::new("   ", HeadQuaternion::identity(), 5.0);
    assert_eq!(bad_cal, Err(HeadTrackQuatError::InvalidCalibrationPose));

    let bad_drift = ZeroPointCalibration::new("front", HeadQuaternion::identity(), 0.0);
    assert_eq!(bad_drift, Err(HeadTrackQuatError::InvalidDriftThreshold));

    let mut reg = HeadTrackCalibrationRegistry::new();
    assert_eq!(
        reg.get_profile("unknown"),
        Err(HeadTrackQuatError::MissingCalibrationPose)
    );
    assert_eq!(
        reg.remove_profile("unknown"),
        Err(HeadTrackQuatError::MissingCalibrationPose)
    );
}
