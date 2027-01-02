use super::{
    EulerConversionConfig, GimbalLockState, HeadTrackerSpecError, Quaternion, RecenterCalibration,
    UnitQuaternion, build_default_profiles, euler_zyx_to_quaternion, process_pose_sequence,
    quaternion_to_euler_zyx, register_channel_priority, resolve_profile, wrap_angle_deg,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn normalize_and_canonicalize_hemisphere() {
    let q = Quaternion::new(-2.0, 0.0, 0.0, 0.0);
    assert!(q.is_ok());
    if let Ok(raw) = q {
        let unit = raw.normalize(1e-9);
        assert!(unit.is_ok());
        if let Ok(u) = unit {
            assert!(approx_eq(u.w(), 1.0, 1e-12));
            assert!(approx_eq(u.x(), 0.0, 1e-12));
            assert!(approx_eq(u.y(), 0.0, 1e-12));
            assert!(approx_eq(u.z(), 0.0, 1e-12));
        }
    }
}

#[test]
fn reject_zero_and_non_finite_quaternion() {
    let zero = Quaternion {
        w: 0.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let err = zero.normalize(1e-9);
    assert!(matches!(
        err,
        Err(HeadTrackerSpecError::NearZeroNorm { .. })
    ));

    let nan_res = Quaternion::new(f64::NAN, 0.0, 0.0, 0.0);
    assert!(matches!(
        nan_res,
        Err(HeadTrackerSpecError::NonFiniteComponent { field: "w", .. })
    ));
}

#[test]
fn recenter_single_and_multi_sample() {
    let yaw45 = UnitQuaternion::from_axis_angle([0.0, 0.0, 1.0], 45.0_f64.to_radians(), 1e-9);
    assert!(yaw45.is_ok());
    if let Ok(ref_q) = yaw45 {
        let cal = RecenterCalibration::from_single_sample(ref_q);
        let centered = cal.apply(&ref_q);
        assert!(approx_eq(centered.w(), 1.0, 1e-12));
        assert!(approx_eq(centered.z(), 0.0, 1e-12));

        let neg_ref = Quaternion {
            w: -ref_q.w(),
            x: -ref_q.x(),
            y: -ref_q.y(),
            z: -ref_q.z(),
        }
        .normalize(1e-9);
        assert!(neg_ref.is_ok());
        if let Ok(n_q) = neg_ref {
            let avg = RecenterCalibration::from_samples(&[ref_q, n_q], 1e-9);
            assert!(avg.is_ok());
            if let Ok(c) = avg {
                assert_eq!(c.sample_count, 2);
                assert!(c.max_deviation_deg < 1e-9);
            }
        }
    }
}

#[test]
fn euler_round_trip_clear_zone() {
    let cfg = EulerConversionConfig::default();
    let q = euler_zyx_to_quaternion(35.0, -22.5, 14.0);
    assert!(q.is_ok());
    if let Ok(unit) = q {
        let e = quaternion_to_euler_zyx(&unit, GimbalLockState::Clear, 0.0, &cfg);
        assert!(e.is_ok());
        if let Ok(angles) = e {
            assert_eq!(angles.gimbal_state, GimbalLockState::Clear);
            assert_eq!(angles.pole_sign, 0);
            assert!(approx_eq(angles.yaw_deg, 35.0, 1e-6));
            assert!(approx_eq(angles.pitch_deg, -22.5, 1e-6));
            assert!(approx_eq(angles.roll_deg, 14.0, 1e-6));
        }
    }
}

#[test]
fn gimbal_lock_hysteresis_and_clamp() {
    let cfg = EulerConversionConfig::default();
    let near_pole = euler_zyx_to_quaternion(20.0, 89.9, 12.0);
    assert!(near_pole.is_ok());
    if let Ok(q_lock) = near_pole {
        let e_lock = quaternion_to_euler_zyx(&q_lock, GimbalLockState::Clear, 15.0, &cfg);
        assert!(e_lock.is_ok());
        if let Ok(angles) = e_lock {
            assert_eq!(angles.gimbal_state, GimbalLockState::Locked);
            assert_eq!(angles.pole_sign, 1);
            assert!(approx_eq(angles.pitch_deg, cfg.lock_clamp_deg, 1e-9));
            assert!(approx_eq(angles.roll_deg, 0.0, 1e-12));
        }
    }

    let between = euler_zyx_to_quaternion(10.0, 82.0, 0.0);
    assert!(between.is_ok());
    if let Ok(q_mid) = between {
        let stay_locked = quaternion_to_euler_zyx(&q_mid, GimbalLockState::Locked, 10.0, &cfg);
        assert!(stay_locked.is_ok());
        if let Ok(a1) = stay_locked {
            assert_eq!(a1.gimbal_state, GimbalLockState::Locked);
        }
        let approaching = quaternion_to_euler_zyx(&q_mid, GimbalLockState::Clear, 10.0, &cfg);
        assert!(approaching.is_ok());
        if let Ok(a2) = approaching {
            assert_eq!(a2.gimbal_state, GimbalLockState::Approaching);
        }
    }
}

#[test]
fn slerp_shortest_path_and_vector_rotation() {
    let q0 = UnitQuaternion::identity();
    let q1 = UnitQuaternion::from_axis_angle([0.0, 0.0, 1.0], 90.0_f64.to_radians(), 1e-9);
    assert!(q1.is_ok());
    if let Ok(target) = q1 {
        let mid = q0.slerp(&target, 0.5);
        assert!(mid.is_ok());
        if let Ok(m) = mid {
            let rotated = m.rotate_vector([1.0, 0.0, 0.0]);
            assert!(rotated.is_ok());
            if let Ok(v) = rotated {
                let inv_sqrt2 = core::f64::consts::FRAC_1_SQRT_2;
                assert!(approx_eq(v[0], inv_sqrt2, 1e-9));
                assert!(approx_eq(v[1], inv_sqrt2, 1e-9));
                assert!(approx_eq(v[2], 0.0, 1e-9));
            }
        }
        let bad_t = q0.slerp(&target, 1.5);
        assert!(matches!(
            bad_t,
            Err(HeadTrackerSpecError::OutOfRange { field: "t", .. })
        ));
    }
}

#[test]
fn pose_sequence_and_profiles() {
    let cfg = EulerConversionConfig::default();
    let q_ref = euler_zyx_to_quaternion(30.0, 0.0, 0.0);
    let q_turn = euler_zyx_to_quaternion(60.0, 10.0, 0.0);
    assert!(q_ref.is_ok() && q_turn.is_ok());
    if let (Ok(r), Ok(t)) = (q_ref, q_turn) {
        let cal = RecenterCalibration::from_single_sample(r);
        let seq = process_pose_sequence(&[r.as_quaternion(), t.as_quaternion()], &cal, &cfg, 20);
        assert!(seq.is_ok());
        if let Ok(items) = seq {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].timestamp_ms, 0);
            assert_eq!(items[1].timestamp_ms, 20);
            assert!(approx_eq(items[0].euler.yaw_deg, 0.0, 1e-6));
            assert!(approx_eq(items[1].euler.yaw_deg, 30.0, 1e-6));
        }
    }

    let profiles = build_default_profiles();
    assert!(resolve_profile(&profiles, "studio_binaural").is_ok());
    assert!(matches!(
        resolve_profile(&profiles, "missing_id"),
        Err(HeadTrackerSpecError::UnknownProfileId { .. })
    ));

    if let Ok(mut profile) = resolve_profile(&profiles, "studio_binaural") {
        let dup = register_channel_priority(&mut profile.channel_priorities, "head_yaw", 5);
        assert!(matches!(
            dup,
            Err(HeadTrackerSpecError::DuplicateChannelId { .. })
        ));
    }

    let wrapped = wrap_angle_deg(195.0);
    assert!(wrapped.is_ok());
    if let Ok(w) = wrapped {
        assert!(approx_eq(w, -165.0, 1e-9));
    }
}

#[test]
fn invalid_config_threshold_order_rejected() {
    let bad = EulerConversionConfig {
        min_norm: 1e-9,
        gimbal_enter_deg: 75.0,
        gimbal_exit_deg: 80.0,
        lock_clamp_deg: 89.0,
    };
    assert!(matches!(
        bad.validate(),
        Err(HeadTrackerSpecError::InvalidThresholdOrder { .. })
    ));
}

#[test]
fn empty_sequence_rejected_in_chinese() {
    let cfg = EulerConversionConfig::default();
    let cal = RecenterCalibration::identity();
    let err = process_pose_sequence(&[], &cal, &cfg, 10);
    assert!(matches!(err, Err(HeadTrackerSpecError::EmptySequence)));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("不能为空"));
    }
}
