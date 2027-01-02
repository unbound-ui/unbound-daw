use super::{
    CoordinateHandedness, DriftCorrectionPolicy, DriftCorrector, DriftState, EulerAnglesDeg,
    HeadTrackerError, HeadTrackerPose, HeadTrackerProfile, HeadTrackerRegistry, InterpolationMode,
    Quaternion, RecenterMode, SensorSource, SlerpPathPolicy, Vec3, ZeroReferenceFrame,
    compute_angular_velocity_rad_per_sec, interpolate_orientation, nlerp, sample_slerp_trajectory,
    slerp, slerp_audio_block,
};

const TOL: f64 = 1.0e-5;

fn assert_near(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn quaternion_euler_and_rotation_roundtrip() {
    let euler = match EulerAnglesDeg::new(35.0, -15.0, 10.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let q = match Quaternion::from_euler_deg(euler) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(q.norm(), 1.0, TOL);

    let back = match q.to_euler_deg() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(back.yaw_deg, euler.yaw_deg, 1.0e-3);
    assert_near(back.pitch_deg, euler.pitch_deg, 1.0e-3);
    assert_near(back.roll_deg, euler.roll_deg, 1.0e-3);

    let axis = match Vec3::new(0.0, 1.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let q90 = match Quaternion::from_axis_angle(axis, std::f64::consts::FRAC_PI_2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let forward = match Vec3::new(0.0, 0.0, 1.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let rotated = match q90.rotate_vec3(forward) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(rotated.x, 1.0, TOL);
    assert_near(rotated.y, 0.0, TOL);
    assert_near(rotated.z, 0.0, TOL);

    let mat = match q90.to_rotation_matrix_3x3() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(mat[0][2], 1.0, TOL);
    assert_near(mat[2][0], -1.0, TOL);
}

#[test]
fn slerp_shortest_arc_and_small_angle_fallback() {
    let start = Quaternion::identity();
    let end = match Quaternion::from_axis_angle(
        Vec3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        std::f64::consts::FRAC_PI_2,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let negated_end = end.negate();

    let mid_pos = match slerp(start, end, 0.5, SlerpPathPolicy::ShortestArc) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let mid_neg = match slerp(start, negated_end, 0.5, SlerpPathPolicy::ShortestArc) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let dist = match mid_pos.angular_distance_deg(mid_neg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(dist, 0.0, TOL);

    let angle_from_start = match start.angular_distance_deg(mid_pos) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(angle_from_start, 45.0, 1.0e-3);

    let tiny = match Quaternion::from_axis_angle(
        Vec3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        0.001,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let s_tiny = match slerp(start, tiny, 0.5, SlerpPathPolicy::ShortestArc) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let n_tiny = match nlerp(start, tiny, 0.5, SlerpPathPolicy::ShortestArc) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let tiny_diff = match s_tiny.angular_distance_deg(n_tiny) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(tiny_diff, 0.0, TOL);
}

#[test]
fn trajectory_and_audio_block_interpolation() {
    let start = Quaternion::identity();
    let end = match Quaternion::from_euler_deg(EulerAnglesDeg {
        yaw_deg: 90.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let traj = match sample_slerp_trajectory(
        start,
        end,
        5,
        InterpolationMode::Slerp,
        SlerpPathPolicy::ShortestArc,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(traj.len(), 5);
    let mid_deg = match start.angular_distance_deg(traj[2]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(mid_deg, 45.0, 1.0e-3);

    let block = match slerp_audio_block(
        start,
        end,
        64,
        InterpolationMode::LinearClamped,
        SlerpPathPolicy::ShortestArc,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(block.len(), 64);
    let last_dist = match block[63].angular_distance_deg(end) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(last_dist, 0.0, 1.0e-3);

    let vel = match compute_angular_velocity_rad_per_sec(start, end, 0.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(vel, std::f64::consts::PI, 1.0e-3);

    let interp_err = interpolate_orientation(
        start,
        end,
        1.5,
        InterpolationMode::Slerp,
        SlerpPathPolicy::ShortestArc,
    );
    assert!(matches!(
        interp_err,
        Err(HeadTrackerError::InvalidInterpolationFactor { .. })
    ));
}

#[test]
fn zero_reference_recenter_modes() {
    let raw = match Quaternion::from_euler_deg(EulerAnglesDeg {
        yaw_deg: 40.0,
        pitch_deg: 15.0,
        roll_deg: -10.0,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let full = match ZeroReferenceFrame::from_raw_pose(raw, 1000, RecenterMode::Full3D) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let rel_full = match full.apply(raw) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let dist_full = match rel_full.angular_distance_deg(Quaternion::identity()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(dist_full, 0.0, 1.0e-3);

    let yaw_only = match ZeroReferenceFrame::from_raw_pose(raw, 2000, RecenterMode::YawOnly) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let rel_yaw = match yaw_only.apply(raw) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let euler_rel = match rel_yaw.to_euler_deg() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_near(euler_rel.yaw_deg, 0.0, 1.0e-2);
    assert_near(euler_rel.pitch_deg, 15.0, 0.2);
}

#[test]
fn drift_corrector_lifecycle_and_auto_recenter() {
    let mut policy = DriftCorrectionPolicy::balanced_default();
    policy.auto_recenter_hold_ms = 200;
    policy.recenter_gain = 0.5;
    policy.max_correction_step_deg = 5.0;

    let mut corrector = match DriftCorrector::new(
        policy,
        InterpolationMode::Slerp,
        SlerpPathPolicy::ShortestArc,
        RecenterMode::Full3D,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let drifted = match Quaternion::from_euler_deg(EulerAnglesDeg {
        yaw_deg: 6.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let p1 = match HeadTrackerPose::new(100_000, drifted, 0.01, 0.9, SensorSource::Imu6Dof) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let r1 = match corrector.process_pose(p1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(r1.state, DriftState::Stable);

    let p2 = match HeadTrackerPose::new(350_000, drifted, 0.01, 0.9, SensorSource::Imu6Dof) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let r2 = match corrector.process_pose(p2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(r2.state, DriftState::Recentering);
    assert!(r2.correction_applied_deg > 0.0);
    assert_eq!(corrector.recenter_count(), 1);

    let p_low_conf = match HeadTrackerPose::new(400_000, drifted, 0.01, 0.1, SensorSource::Imu6Dof)
    {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let r_low = match corrector.process_pose(p_low_conf) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(r_low.state, DriftState::LowConfidenceHold);

    let p_back = match HeadTrackerPose::new(300_000, drifted, 0.01, 0.9, SensorSource::Imu6Dof) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let err_back = corrector.process_pose(p_back);
    assert!(matches!(
        err_back,
        Err(HeadTrackerError::InvalidTimeStep { .. })
    ));

    corrector.reset();
    assert_eq!(corrector.total_samples(), 0);
    assert!(corrector.telemetry().is_empty());
}

#[test]
fn registry_determinism_and_chinese_errors() {
    let mut reg_a = HeadTrackerRegistry::new();
    let mut reg_b = HeadTrackerRegistry::new();

    let prof1 = HeadTrackerProfile {
        device_id: "ht-imu-01".to_string(),
        display_name: "主监听耳机追踪器".to_string(),
        interpolation_mode: InterpolationMode::Slerp,
        path_policy: SlerpPathPolicy::ShortestArc,
        recenter_mode: RecenterMode::Full3D,
        drift_policy: DriftCorrectionPolicy::balanced_default(),
        sample_rate_hz: 250.0,
        handedness: CoordinateHandedness::RightHandedYUp,
    };
    let prof2 = HeadTrackerProfile {
        device_id: "ht-opt-02".to_string(),
        display_name: "混合光学追踪器".to_string(),
        interpolation_mode: InterpolationMode::Nlerp,
        path_policy: SlerpPathPolicy::ShortestArc,
        recenter_mode: RecenterMode::YawOnly,
        drift_policy: DriftCorrectionPolicy::balanced_default(),
        sample_rate_hz: 500.0,
        handedness: CoordinateHandedness::RightHandedZUp,
    };

    assert!(reg_a.register(prof1.clone()).is_ok());
    assert!(reg_a.register(prof2.clone()).is_ok());
    assert!(reg_b.register(prof2).is_ok());
    assert!(reg_b.register(prof1).is_ok());

    assert!(reg_a.set_active("ht-imu-01", true).is_ok());
    assert!(reg_b.set_active("ht-imu-01", true).is_ok());
    assert!(reg_a.set_alerted("ht-opt-02", true).is_ok());
    assert!(reg_b.set_alerted("ht-opt-02", true).is_ok());

    let sum_a = reg_a.summary();
    let sum_b = reg_b.summary();
    assert_eq!(sum_a, sum_b);
    assert!(sum_a.fingerprint.starts_with("htq-v1:"));

    let dup_err = reg_a.register(HeadTrackerProfile {
        device_id: "ht-imu-01".to_string(),
        display_name: "重复".to_string(),
        interpolation_mode: InterpolationMode::Slerp,
        path_policy: SlerpPathPolicy::ShortestArc,
        recenter_mode: RecenterMode::Full3D,
        drift_policy: DriftCorrectionPolicy::balanced_default(),
        sample_rate_hz: 250.0,
        handedness: CoordinateHandedness::RightHandedYUp,
    });
    match dup_err {
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.contains("已存在"), "msg={msg}");
        }
        Ok(()) => assert!(false, "预期重复注册报错"),
    }

    let zero_q_err = Quaternion::new_normalized(0.0, 0.0, 0.0, 0.0);
    match zero_q_err {
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.contains("范数过小"), "msg={msg}");
        }
        Ok(_) => assert!(false, "预期零四元数报错"),
    }
}
