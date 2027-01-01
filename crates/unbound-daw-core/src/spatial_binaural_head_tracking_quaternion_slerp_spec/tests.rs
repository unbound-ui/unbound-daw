use super::*;
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

fn assert_near(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "数值偏差超出容差: 实际={actual}, 期望={expected}, 容差={tol}"
    );
}

fn assert_is_simplified_chinese_error(err: &SpecError) {
    let text = err.to_string();
    assert!(!text.is_empty());
    assert!(
        text.chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
    );
    assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
}

#[test]
fn test_unit_quaternion_orthogonality_and_vector_roundtrip() -> Result<(), SpecError> {
    assert_near(slerp_nlerp_dot_threshold(), 0.9995, 1e-12);
    assert_near(gimbal_lock_sin_threshold(), 1.0 - 1e-7, 1e-12);
    assert_near(latency_extrapolation_min_ms(), 5.0, 1e-12);
    assert_near(latency_extrapolation_max_ms(), 30.0, 1e-12);

    let axis = Vec3::new(1.0, 2.0, -3.0)?;
    let q = Quaternion::from_axis_angle(axis, 1.17)?;
    assert_near(q.norm(), 1.0, 1e-12);

    let q_inv = q.inverse()?;
    let prod = q.mul(q_inv)?;
    assert_near(
        prod.angular_distance_rad(Quaternion::identity())?,
        0.0,
        1e-12,
    );

    let mat = q.to_rotation_matrix()?;
    assert!(mat.orthogonality_error() < 1e-12);
    assert_near(mat.determinant(), 1.0, 1e-12);

    let v = Vec3::new(2.5, -1.25, 4.0)?;
    let rv_q = q.rotate_vec3(v)?;
    let rv_m = mat.mul_vec3(v)?;
    assert_near(rv_q.x, rv_m.x, 1e-12);
    assert_near(rv_q.y, rv_m.y, 1e-12);
    assert_near(rv_q.z, rv_m.z, 1e-12);
    assert_near(rv_q.norm(), v.norm(), 1e-12);

    let back = q_inv.rotate_vec3(rv_q)?;
    assert_near(back.x, v.x, 1e-12);
    assert_near(back.y, v.y, 1e-12);
    assert_near(back.z, v.z, 1e-12);

    let zero_v = Vec3::zero();
    assert_near(zero_v.dot(v), 0.0, 1e-12);
    Ok(())
}

#[test]
fn test_euler_yxz_and_zyx_roundtrip_including_gimbal_lock() -> Result<(), SpecError> {
    let cases = [
        EulerAnglesDeg::new(35.0, -22.5, 14.0)?,
        EulerAnglesDeg::new(-145.0, 48.0, -63.0)?,
        EulerAnglesDeg::new(42.0, 90.0, 18.0)?,
        EulerAnglesDeg::new(-73.0, -90.0, 29.0)?,
    ];
    for order in [EulerOrder::Yxz, EulerOrder::Zyx] {
        for deg in cases {
            let q1 = Quaternion::from_euler_deg(deg, order)?;
            let recovered_deg = q1.to_euler_deg(order)?;
            let q2 = Quaternion::from_euler_deg(recovered_deg, order)?;
            assert_near(q1.angular_distance_rad(q2)?, 0.0, 1e-7);

            let sample = Vec3::new(0.7, -1.3, 2.1)?;
            let v1 = q1.rotate_vec3(sample)?;
            let v2 = q2.rotate_vec3(sample)?;
            assert_near(v1.x, v2.x, 1e-7);
            assert_near(v1.y, v2.y, 1e-7);
            assert_near(v1.z, v2.z, 1e-7);
        }
    }

    let rad_case = EulerAnglesRad::new(0.4, FRAC_PI_2, -0.3)?;
    let q_gimbal = Quaternion::from_euler_rad(rad_case, EulerOrder::Yxz)?;
    let extracted = q_gimbal.to_euler_rad(EulerOrder::Yxz)?;
    assert_near(extracted.roll, 0.0, 1e-12);
    assert_near(
        Quaternion::from_euler_rad(extracted, EulerOrder::Yxz)?.angular_distance_rad(q_gimbal)?,
        0.0,
        1e-7,
    );
    Ok(())
}

#[test]
fn test_shortest_arc_slerp_double_cover_and_nlerp_fallback() -> Result<(), SpecError> {
    let q_start = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 0.0)?;
    let q_end = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 0.8 * PI)?;
    let q_end_neg = q_end.negate();

    for step in 0..=10 {
        let t = f64::from(step) / 10.0;
        let a = shortest_arc_slerp(q_start, q_end, t)?;
        let b = shortest_arc_slerp(q_start, q_end_neg, t)?;
        assert_near(a.angular_distance_rad(b)?, 0.0, 1e-12);
        assert_near(a.angular_distance_rad(q_start)?, t * 0.8 * PI, 1e-10);
    }

    let q_close = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 0.005)?;
    let mid_close = shortest_arc_slerp(q_start, q_close, 0.5)?;
    assert_near(mid_close.angular_distance_rad(q_start)?, 0.0025, 1e-6);
    assert_near(mid_close.norm(), 1.0, 1e-12);
    Ok(())
}

#[test]
fn test_tare_recenter_and_drift_filter_stationary_vs_active() -> Result<(), SpecError> {
    let initial_raw =
        Quaternion::from_euler_deg(EulerAnglesDeg::new(28.0, -11.0, 6.0)?, EulerOrder::Yxz)?;
    let mut tare = TareCalibration::identity();
    tare.tare(initial_raw)?;
    let zeroed = tare.apply(initial_raw)?;
    assert_near(
        zeroed.angular_distance_deg(Quaternion::identity())?,
        0.0,
        1e-10,
    );

    let drift_cfg = AutoRecenterDriftConfig::new(5.0, 15.0, 4.0, 2.0)?;
    let mut filter = AutoRecenterDriftFilter::new(drift_cfg, tare);

    let drifted_raw =
        Quaternion::from_euler_deg(EulerAnglesDeg::new(31.0, -11.0, 6.0)?, EulerOrder::Yxz)?;
    let mut prev_offset = filter
        .tare_calibration()
        .reference_pose()
        .angular_distance_deg(drifted_raw)?;
    for _ in 0..10 {
        let out = filter.update(drifted_raw, 0.1)?;
        assert_eq!(out.motion_state, HeadMotionState::Stationary);
        assert!(out.drift_correction_applied_deg > 0.0);
        let next_offset = filter
            .tare_calibration()
            .reference_pose()
            .angular_distance_deg(drifted_raw)?;
        assert!(next_offset < prev_offset);
        prev_offset = next_offset;
    }

    let ref_before_turn = filter.tare_calibration().reference_pose();
    let active_turn_raw =
        Quaternion::from_euler_deg(EulerAnglesDeg::new(75.0, -11.0, 6.0)?, EulerOrder::Yxz)?;
    let active_out = filter.update(active_turn_raw, 0.05)?;
    assert_eq!(active_out.motion_state, HeadMotionState::ActiveTurn);
    assert_near(active_out.drift_correction_applied_deg, 0.0, 1e-12);
    assert_near(
        filter
            .tare_calibration()
            .reference_pose()
            .angular_distance_deg(ref_before_turn)?,
        0.0,
        1e-12,
    );

    filter.recenter_now(active_turn_raw)?;
    assert_near(
        filter
            .tare_calibration()
            .apply(active_turn_raw)?
            .angular_distance_deg(Quaternion::identity())?,
        0.0,
        1e-10,
    );
    Ok(())
}

#[test]
fn test_slew_rate_limit_monotonic_convergence() -> Result<(), SpecError> {
    let target = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 90.0_f64.to_radians())?;
    let mut current = Quaternion::identity();
    let mut prev_remaining = current.angular_distance_deg(target)?;

    for step_idx in 0..5 {
        let res = apply_angular_slew_rate_limit(current, target, 0.1, 180.0)?;
        if step_idx < 4 {
            assert!(res.clamped);
            assert_near(res.applied_angle_deg, 18.0, 1e-7);
        } else {
            assert!(!res.clamped);
        }
        let remaining = res.pose.angular_distance_deg(target)?;
        assert!(remaining < prev_remaining);
        prev_remaining = remaining;
        current = res.pose;
    }
    assert_near(current.angular_distance_deg(target)?, 0.0, 1e-9);
    Ok(())
}

#[test]
fn test_latency_extrapolation_direction_and_clamp() -> Result<(), SpecError> {
    let prev = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 10.0_f64.to_radians())?;
    let curr = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 15.0_f64.to_radians())?;
    let cfg = LatencyExtrapolationConfig::new(20.0, 25.0)?;
    let extrap = extrapolate_head_pose(prev, curr, 0.01, cfg)?;
    assert!(!extrap.clamped);
    assert_near(extrap.angular_velocity_deg_per_sec, 500.0, 1e-6);
    assert_near(extrap.extrapolated_angle_deg, 10.0, 1e-6);

    let euler = extrap.predicted_pose.to_euler_deg(EulerOrder::Yxz)?;
    assert_near(euler.yaw, 25.0, 1e-6);

    let tight_cfg = LatencyExtrapolationConfig::new(30.0, 8.0)?;
    let clamped = extrapolate_head_pose(prev, curr, 0.01, tight_cfg)?;
    assert!(clamped.clamped);
    assert_near(clamped.extrapolated_angle_deg, 8.0, 1e-6);
    let clamped_euler = clamped.predicted_pose.to_euler_deg(EulerOrder::Yxz)?;
    assert_near(clamped_euler.yaw, 23.0, 1e-6);
    Ok(())
}

#[test]
fn test_world_to_head_local_projection_and_trajectory_digest() -> Result<(), SpecError> {
    let listener = Vec3::new(0.0, 1.7, 0.0)?;
    let front_source = Vec3::new(0.0, 1.7, -3.0)?;
    let head_turn_left_90 =
        Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, 90.0_f64.to_radians())?;
    let proj = world_to_head_local(front_source, listener, head_turn_left_90)?;
    assert_near(proj.spherical.azimuth_deg, 90.0, 1e-9);
    assert_near(proj.spherical.elevation_deg, 0.0, 1e-9);
    assert_near(proj.spherical.distance, 3.0, 1e-12);
    assert!(proj.norm_invariance_error < 1e-12);

    let reconstructed = proj.spherical.to_unit_direction()?;
    assert_near(reconstructed.x, 1.0, 1e-12);
    assert_near(reconstructed.y, 0.0, 1e-12);
    assert_near(reconstructed.z, 0.0, 1e-12);

    let mut sources = BTreeMap::new();
    sources.insert(String::from("front_vocal"), front_source);
    sources.insert(String::from("overhead_pad"), Vec3::new(1.5, 4.7, -1.5)?);

    let cfg = HeadTrackingPipelineConfig::new(
        AutoRecenterDriftConfig::new(4.0, 12.0, 5.0, 1.5)?,
        LatencyExtrapolationConfig::new(15.0, 12.0)?,
        360.0,
        listener,
    )?;

    let samples = [
        ImuPoseSample {
            timestamp_ms: 0.0,
            raw_pose: Quaternion::identity(),
        },
        ImuPoseSample {
            timestamp_ms: 10.0,
            raw_pose: Quaternion::from_axis_angle(
                Vec3::new(0.0, 1.0, 0.0)?,
                0.01_f64.to_radians(),
            )?,
        },
        ImuPoseSample {
            timestamp_ms: 20.0,
            raw_pose: Quaternion::from_axis_angle(
                Vec3::new(0.0, 1.0, 0.0)?,
                25.0_f64.to_radians(),
            )?,
        },
        ImuPoseSample {
            timestamp_ms: 30.0,
            raw_pose: Quaternion::from_axis_angle(
                Vec3::new(0.0, 1.0, 0.0)?,
                30.0_f64.to_radians(),
            )?,
        },
    ];

    let report_a = evaluate_head_tracking_trajectory(&samples, &sources, &cfg, None)?;
    let report_b = evaluate_head_tracking_trajectory(&samples, &sources, &cfg, None)?;
    assert_eq!(report_a.digest_fnv1a64, report_b.digest_fnv1a64);
    assert_eq!(report_a.frames.len(), 4);
    assert_eq!(report_a.source_names.len(), 2);
    assert!(report_a.max_norm_invariance_error < 1e-11);
    assert!(report_a.max_orthogonality_error < 1e-11);
    assert!(report_a.slew_clamped_frames >= 1);
    assert!(report_a.stationary_frames >= 1);
    assert!(report_a.active_turn_frames >= 1);

    let flipped_samples = [
        samples[0],
        ImuPoseSample {
            timestamp_ms: samples[1].timestamp_ms,
            raw_pose: samples[1].raw_pose.negate(),
        },
        ImuPoseSample {
            timestamp_ms: samples[2].timestamp_ms,
            raw_pose: samples[2].raw_pose.negate(),
        },
        samples[3],
    ];
    let report_flipped = evaluate_head_tracking_trajectory(&flipped_samples, &sources, &cfg, None)?;
    assert_eq!(report_a.digest_fnv1a64, report_flipped.digest_fnv1a64);
    Ok(())
}

#[test]
fn test_invalid_inputs_return_simplified_chinese_errors() {
    let errors: Vec<SpecError> = vec![
        Quaternion::from_raw(f64::NAN, 0.0, 0.0, 0.0).err(),
        Quaternion::from_raw(0.0, 0.0, 0.0, 0.0).err(),
        Vec3::new(f64::INFINITY, 0.0, 0.0).err(),
        Quaternion::from_axis_angle(Vec3::zero(), 1.0).err(),
        Quaternion::from_axis_angle(
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            f64::NAN,
        )
        .err(),
        shortest_arc_slerp(Quaternion::identity(), Quaternion::identity(), 1.5).err(),
        apply_angular_slew_rate_limit(Quaternion::identity(), Quaternion::identity(), 0.0, 90.0)
            .err(),
        apply_angular_slew_rate_limit(Quaternion::identity(), Quaternion::identity(), 0.01, -10.0)
            .err(),
        LatencyExtrapolationConfig::new(2.0, 15.0).err(),
        LatencyExtrapolationConfig::new(35.0, 15.0).err(),
        LatencyExtrapolationConfig::new(15.0, 0.0).err(),
        AutoRecenterDriftConfig::new(-1.0, 10.0, 2.0, 1.0).err(),
    ]
    .into_iter()
    .flatten()
    .collect();

    assert_eq!(errors.len(), 12);
    for err in &errors {
        assert_is_simplified_chinese_error(err);
    }

    let valid_cfg = match (
        AutoRecenterDriftConfig::new(4.0, 12.0, 5.0, 1.5),
        LatencyExtrapolationConfig::new(15.0, 12.0),
    ) {
        (Ok(drift), Ok(extrap)) => {
            HeadTrackingPipelineConfig::new(drift, extrap, 360.0, Vec3::zero())
        }
        _ => Err(SpecError::InvalidDriftConfig),
    };
    if let Ok(cfg) = valid_cfg {
        let mut sources = BTreeMap::new();
        sources.insert(
            String::from("src"),
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
        );
        if let Err(err) = evaluate_head_tracking_trajectory(&[], &sources, &cfg, None) {
            assert_is_simplified_chinese_error(&err);
        } else {
            assert!(false);
        }

        let empty_sources = BTreeMap::new();
        let bad_ts = [
            ImuPoseSample {
                timestamp_ms: 20.0,
                raw_pose: Quaternion::identity(),
            },
            ImuPoseSample {
                timestamp_ms: 10.0,
                raw_pose: Quaternion::identity(),
            },
        ];
        if let Err(err) = evaluate_head_tracking_trajectory(&bad_ts, &empty_sources, &cfg, None) {
            assert_is_simplified_chinese_error(&err);
        } else {
            assert!(false);
        }
        if let Err(err) = evaluate_head_tracking_trajectory(&bad_ts, &sources, &cfg, None) {
            assert_is_simplified_chinese_error(&err);
        } else {
            assert!(false);
        }

        let mut blank_name_sources = BTreeMap::new();
        blank_name_sources.insert(
            String::from("   "),
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
        );
        if let Err(err) =
            evaluate_head_tracking_trajectory(&bad_ts[..1], &blank_name_sources, &cfg, None)
        {
            assert_is_simplified_chinese_error(&err);
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }
}
