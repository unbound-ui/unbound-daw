use super::{
    EulerAnglesDeg, HeadTrackingFilterState, HeadTrackingSpecError, ImuFilterConfig, ImuRawSample,
    TrackingMode, UnitQuaternion, Vec3, evaluate_tracking_session, stabilize_source_position,
};

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

#[test]
fn quaternion_normalization_and_error_messages_are_chinese() {
    let q = match UnitQuaternion::from_raw(-2.0, 0.0, 0.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };
    assert!(approx_eq(q.w, 1.0, 1e-12));
    assert!(approx_eq(q.x, 0.0, 1e-12));

    let zero_err = UnitQuaternion::from_raw(0.0, 0.0, 0.0, 0.0);
    assert!(matches!(
        zero_err,
        Err(HeadTrackingSpecError::ZeroNormQuaternion)
    ));
    if let Err(err) = zero_err {
        assert!(err.message_zh().contains("四元数模长"));
        assert!(err.to_string().contains("四元数"));
    }

    let nan_err = UnitQuaternion::from_raw(f64::NAN, 0.0, 0.0, 1.0);
    assert!(matches!(
        nan_err,
        Err(HeadTrackingSpecError::NonFiniteInput { .. })
    ));
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限数值"));
    }
}

#[test]
fn euler_zxy_roundtrip_and_gimbal_lock_stability() {
    let target = match EulerAnglesDeg::new(37.5, -22.25, 14.75) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "欧拉角构造失败：{}", err);
            return;
        }
    };
    let q = match UnitQuaternion::from_euler_zxy_deg(target) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "四元数转换失败：{}", err);
            return;
        }
    };
    let recovered = q.to_euler_zxy_deg();
    assert!(approx_eq(recovered.yaw_deg, target.yaw_deg, 1e-9));
    assert!(approx_eq(recovered.pitch_deg, target.pitch_deg, 1e-9));
    assert!(approx_eq(recovered.roll_deg, target.roll_deg, 1e-9));

    let gimbal = match EulerAnglesDeg::new(45.0, 90.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "万向节死锁角构造失败：{}", err);
            return;
        }
    };
    let q_gimbal = match UnitQuaternion::from_euler_zxy_deg(gimbal) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "万向节死锁转换失败：{}", err);
            return;
        }
    };
    let rec_gimbal = q_gimbal.to_euler_zxy_deg();
    assert!(rec_gimbal.yaw_deg.is_finite());
    assert!(approx_eq(rec_gimbal.pitch_deg, 90.0, 1e-6));
    assert!(approx_eq(rec_gimbal.roll_deg, 0.0, 1e-6));
}

#[test]
fn slerp_takes_shortest_path_and_validates_factor() {
    let start = UnitQuaternion::identity();
    let end = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: 90.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "目标姿态构造失败：{}", err);
            return;
        }
    };
    let negated_end = UnitQuaternion {
        w: -end.w,
        x: -end.x,
        y: -end.y,
        z: -end.z,
    };
    let mid = match start.slerp(negated_end, 0.5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "插值失败：{}", err);
            return;
        }
    };
    let mid_euler = mid.to_euler_zxy_deg();
    assert!(approx_eq(mid_euler.yaw_deg, 45.0, 1e-6));

    let bad_factor = start.slerp(end, 1.5);
    assert!(matches!(
        bad_factor,
        Err(HeadTrackingSpecError::InvalidInterpolationFactor { .. })
    ));
}

#[test]
fn binaural_counter_stabilization_rotates_front_source_to_right_ear_when_head_turns_left() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.gyro_complementary_alpha = 0.0;
    cfg.lowpass_cutoff_hz = 49.0;
    cfg.deadzone_deg = 0.0;

    let mut state = match HeadTrackingFilterState::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "滤波器初始化失败：{}", err);
            return;
        }
    };

    let head_turn_left_90 = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: 90.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "左转姿态失败：{}", err);
            return;
        }
    };

    let mut last_frame = None;
    for step in 0..40u64 {
        let sample = ImuRawSample {
            timestamp_ms: step * 10,
            orientation: head_turn_left_90,
            gyro_rad_per_sec: Vec3::zero(),
            confidence: 1.0,
        };
        match state.update(sample) {
            Ok(frame) => last_frame = Some(frame),
            Err(err) => {
                assert!(false, "帧更新失败：{}", err);
                return;
            }
        }
    }

    let frame = match last_frame {
        Some(f) => f,
        None => {
            assert!(false, "缺少输出帧");
            return;
        }
    };
    let front_source = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };
    let head_relative = stabilize_source_position(&frame, front_source);
    assert!(approx_eq(head_relative.x, 1.0, 1e-3));
    assert!(approx_eq(head_relative.y, 0.0, 1e-3));
    assert!(approx_eq(head_relative.z, 0.0, 1e-3));
    assert!(approx_eq(head_relative.norm(), front_source.norm(), 1e-9));
    assert!(approx_eq(
        frame.binaural_counter_euler_deg.yaw_deg,
        -90.0,
        0.5
    ));
}

#[test]
fn pitch_and_roll_counter_stabilization_preserves_distance_and_orientation() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.gyro_complementary_alpha = 0.0;
    cfg.lowpass_cutoff_hz = 49.0;
    cfg.deadzone_deg = 0.0;

    let mut state = match HeadTrackingFilterState::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "滤波器初始化失败：{}", err);
            return;
        }
    };
    let chin_up_45 = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: 0.0,
        pitch_deg: 45.0,
        roll_deg: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "抬头姿态失败：{}", err);
            return;
        }
    };

    let mut latest = None;
    for step in 0..40u64 {
        let sample = ImuRawSample {
            timestamp_ms: step * 10,
            orientation: chin_up_45,
            gyro_rad_per_sec: Vec3::zero(),
            confidence: 1.0,
        };
        if let Ok(frame) = state.update(sample) {
            latest = Some(frame);
        }
    }
    let frame = match latest {
        Some(f) => f,
        None => {
            assert!(false, "未生成稳定帧");
            return;
        }
    };
    let front_source = Vec3 {
        x: 0.0,
        y: 2.0,
        z: 0.0,
    };
    let stabilized = stabilize_source_position(&frame, front_source);
    assert!(approx_eq(stabilized.norm(), front_source.norm(), 1e-9));
    assert!(stabilized.z < -1.35);
    assert!(stabilized.y > 1.35);
    assert!(approx_eq(
        stabilized.dot(front_source),
        2.0 * 2.0_f64.sqrt(),
        1e-2
    ));
}

#[test]
fn neutral_calibration_zeroes_arbitrary_mounting_offset() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.gyro_complementary_alpha = 0.0;
    cfg.lowpass_cutoff_hz = 45.0;
    cfg.deadzone_deg = 0.0;

    let mut state = match HeadTrackingFilterState::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    let mounting_offset = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: -32.0,
        pitch_deg: 11.0,
        roll_deg: -6.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "偏置构造失败：{}", err);
            return;
        }
    };
    state.calibrate_neutral(mounting_offset);

    let frame = match state.update(ImuRawSample {
        timestamp_ms: 10,
        orientation: mounting_offset,
        gyro_rad_per_sec: Vec3::zero(),
        confidence: 1.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "校准后更新失败：{}", err);
            return;
        }
    };
    assert!(approx_eq(frame.head_euler_deg.yaw_deg, 0.0, 1e-6));
    assert!(approx_eq(frame.head_euler_deg.pitch_deg, 0.0, 1e-6));
    assert!(approx_eq(frame.head_euler_deg.roll_deg, 0.0, 1e-6));
    assert_eq!(state.config().mode, TrackingMode::WorldLocked);
    state.reset();
    assert_eq!(state.processed_frames(), 0);
}

#[test]
fn deadzone_suppresses_micro_jitter_and_low_confidence_holds_pose() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.gyro_complementary_alpha = 0.0;
    cfg.lowpass_cutoff_hz = 45.0;
    cfg.deadzone_deg = 1.5;
    cfg.min_confidence_threshold = 0.5;

    let mut state = match HeadTrackingFilterState::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let base_pose = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: 20.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "基础姿态失败：{}", err);
            return;
        }
    };
    let first = match state.update(ImuRawSample {
        timestamp_ms: 0,
        orientation: base_pose,
        gyro_rad_per_sec: Vec3::zero(),
        confidence: 0.95,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "首帧失败：{}", err);
            return;
        }
    };

    let micro_jitter_pose = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: first.head_euler_deg.yaw_deg + 0.25,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "微动姿态失败：{}", err);
            return;
        }
    };
    let second = match state.update(ImuRawSample {
        timestamp_ms: 10,
        orientation: micro_jitter_pose,
        gyro_rad_per_sec: Vec3::zero(),
        confidence: 0.95,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "第二帧失败：{}", err);
            return;
        }
    };
    assert!(second.deadzone_clamped);
    assert_eq!(second.filtered_head_pose, first.filtered_head_pose);
    assert_eq!(state.deadzone_hits(), 1);

    let wild_jump = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: -120.0,
        pitch_deg: 40.0,
        roll_deg: 30.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "跳变姿态失败：{}", err);
            return;
        }
    };
    let third = match state.update(ImuRawSample {
        timestamp_ms: 20,
        orientation: wild_jump,
        gyro_rad_per_sec: Vec3::zero(),
        confidence: 0.1,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "低置信度帧失败：{}", err);
            return;
        }
    };
    assert!(third.low_confidence_hold);
    assert_eq!(third.filtered_head_pose, second.filtered_head_pose);
    assert_eq!(state.low_confidence_frames(), 1);
}

#[test]
fn yaw_only_and_off_modes_enforce_axis_constraints() {
    let mut yaw_cfg = ImuFilterConfig::default_studio_config();
    yaw_cfg.mode = TrackingMode::YawOnlyHorizontal;
    yaw_cfg.gyro_complementary_alpha = 0.0;
    yaw_cfg.lowpass_cutoff_hz = 45.0;
    yaw_cfg.deadzone_deg = 0.0;

    let mut yaw_state = match HeadTrackingFilterState::new(yaw_cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "水平模式初始化失败：{}", err);
            return;
        }
    };
    let tilted = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: 35.0,
        pitch_deg: 25.0,
        roll_deg: -18.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "倾斜姿态失败：{}", err);
            return;
        }
    };
    let yaw_frame = match yaw_state.update(ImuRawSample {
        timestamp_ms: 10,
        orientation: tilted,
        gyro_rad_per_sec: Vec3::zero(),
        confidence: 1.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "水平模式更新失败：{}", err);
            return;
        }
    };
    assert!(yaw_frame.head_euler_deg.yaw_deg > 10.0);
    assert!(approx_eq(yaw_frame.head_euler_deg.pitch_deg, 0.0, 1e-9));
    assert!(approx_eq(yaw_frame.head_euler_deg.roll_deg, 0.0, 1e-9));

    let mut off_cfg = ImuFilterConfig::default_studio_config();
    off_cfg.mode = TrackingMode::Off;
    let mut off_state = match HeadTrackingFilterState::new(off_cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "关闭模式初始化失败：{}", err);
            return;
        }
    };
    let off_frame = match off_state.update(ImuRawSample {
        timestamp_ms: 10,
        orientation: tilted,
        gyro_rad_per_sec: Vec3::zero(),
        confidence: 1.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "关闭模式更新失败：{}", err);
            return;
        }
    };
    assert_eq!(off_frame.filtered_head_pose, UnitQuaternion::identity());
    assert_eq!(
        off_frame.inverse_binaural_rotation,
        UnitQuaternion::identity()
    );
}

#[test]
fn auto_recentering_mode_gradually_decays_sustained_yaw_offset() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.mode = TrackingMode::AutoRecentering;
    cfg.gyro_complementary_alpha = 0.0;
    cfg.lowpass_cutoff_hz = 45.0;
    cfg.deadzone_deg = 0.0;
    cfg.yaw_recenter_rate_deg_per_sec = 20.0;

    let mut state = match HeadTrackingFilterState::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "自动回中初始化失败：{}", err);
            return;
        }
    };
    let held_yaw = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
        yaw_deg: 30.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "偏航姿态失败：{}", err);
            return;
        }
    };

    let mut first_yaw = 0.0;
    let mut final_yaw = 0.0;
    for step in 0..200u64 {
        let frame = match state.update(ImuRawSample {
            timestamp_ms: step * 10,
            orientation: held_yaw,
            gyro_rad_per_sec: Vec3::zero(),
            confidence: 1.0,
        }) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "回中更新失败：{}", err);
                return;
            }
        };
        if step == 1 {
            first_yaw = frame.head_euler_deg.yaw_deg.abs();
        }
        final_yaw = frame.head_euler_deg.yaw_deg.abs();
    }
    assert!(first_yaw > 10.0);
    assert!(final_yaw < 2.0);
}

#[test]
fn config_validation_rejects_out_of_range_parameters() {
    let base = ImuFilterConfig::default_studio_config();

    let mut bad_rate = base;
    bad_rate.sample_rate_hz = 2.0;
    assert!(matches!(
        bad_rate.validate(),
        Err(HeadTrackingSpecError::InvalidSampleRate { .. })
    ));

    let mut bad_cutoff = base;
    bad_cutoff.lowpass_cutoff_hz = 60.0;
    assert!(matches!(
        bad_cutoff.validate(),
        Err(HeadTrackingSpecError::InvalidCutoffFrequency { .. })
    ));

    let mut bad_alpha = base;
    bad_alpha.gyro_complementary_alpha = 1.5;
    assert!(matches!(
        bad_alpha.validate(),
        Err(HeadTrackingSpecError::InvalidFusionWeight { .. })
    ));

    let mut bad_deadzone = base;
    bad_deadzone.deadzone_deg = -1.0;
    assert!(matches!(
        bad_deadzone.validate(),
        Err(HeadTrackingSpecError::InvalidDeadzone { .. })
    ));

    let mut bad_drift = base;
    bad_drift.yaw_recenter_rate_deg_per_sec = -2.0;
    assert!(matches!(
        bad_drift.validate(),
        Err(HeadTrackingSpecError::InvalidDriftRate { .. })
    ));

    let mut bad_pitch = base;
    bad_pitch.max_pitch_deg = 95.0;
    assert!(matches!(
        bad_pitch.validate(),
        Err(HeadTrackingSpecError::InvalidLimitRange { .. })
    ));

    let mut bad_roll = base;
    bad_roll.max_roll_deg = 1.0;
    assert!(matches!(
        bad_roll.validate(),
        Err(HeadTrackingSpecError::InvalidLimitRange { .. })
    ));

    let mut bad_conf = base;
    bad_conf.min_confidence_threshold = 1.2;
    assert!(matches!(
        bad_conf.validate(),
        Err(HeadTrackingSpecError::InvalidConfidence { .. })
    ));

    let mut bad_latency = base;
    bad_latency.max_latency_budget_ms = 0.0;
    assert!(matches!(
        bad_latency.validate(),
        Err(HeadTrackingSpecError::InvalidLatencyBudget { .. })
    ));
}

#[test]
fn session_audit_is_deterministic_and_reports_chinese_diagnostics() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.sample_rate_hz = 200.0;
    cfg.lowpass_cutoff_hz = 20.0;
    cfg.max_latency_budget_ms = 20.0;

    let empty_res = evaluate_tracking_session(cfg, &[], None);
    assert!(matches!(
        empty_res,
        Err(HeadTrackingSpecError::EmptyTelemetryBatch)
    ));

    let mut samples = Vec::new();
    for step in 0..16u64 {
        let yaw = (step as f64) * 3.0;
        let q = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
            yaw_deg: yaw,
            pitch_deg: 5.0,
            roll_deg: -3.0,
        }) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "采样构造失败：{}", err);
                return;
            }
        };
        samples.push(ImuRawSample {
            timestamp_ms: step * 5,
            orientation: q,
            gyro_rad_per_sec: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.4,
            },
            confidence: if step == 10 { 0.2 } else { 0.95 },
        });
    }

    let audit_a = match evaluate_tracking_session(cfg, &samples, None) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "首次审计失败：{}", err);
            return;
        }
    };
    let audit_b = match evaluate_tracking_session(cfg, &samples, None) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "二次审计失败：{}", err);
            return;
        }
    };

    assert_eq!(
        audit_a.trajectory_fingerprint,
        audit_b.trajectory_fingerprint
    );
    assert_eq!(audit_a.total_frames, 16);
    assert_eq!(audit_a.low_confidence_holds, 1);
    assert!(audit_a.latency_budget_passed);
    assert!(audit_a.diagnostic_flags.contains("延迟预算通过"));
    assert!(audit_a.diagnostic_flags.contains("存在低置信度姿态保持"));
    assert!(audit_a.metrics.contains_key("峰值偏航角_度"));

    let summary = audit_a.summary_zh();
    assert!(summary.contains("世界声场反向锁定"));
    assert!(summary.contains("延迟预算合规"));
}

#[test]
fn gyro_complementary_fusion_tracks_angular_velocity_smoothly() {
    let mut cfg = ImuFilterConfig::default_studio_config();
    cfg.sample_rate_hz = 100.0;
    cfg.lowpass_cutoff_hz = 20.0;
    cfg.gyro_complementary_alpha = 0.8;
    cfg.deadzone_deg = 0.0;

    let mut state = match HeadTrackingFilterState::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "融合滤波器初始化失败：{}", err);
            return;
        }
    };

    let mut last_vel = 0.0;
    for step in 0..25u64 {
        let yaw_deg = (step as f64) * 1.0;
        let q = match UnitQuaternion::from_euler_zxy_deg(EulerAnglesDeg {
            yaw_deg,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "姿态构造失败：{}", err);
                return;
            }
        };
        let frame = match state.update(ImuRawSample {
            timestamp_ms: step * 10,
            orientation: q,
            gyro_rad_per_sec: Vec3 {
                x: 0.0,
                y: 0.0,
                z: core::f64::consts::PI / 1.8,
            },
            confidence: 0.98,
        }) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "融合更新失败：{}", err);
                return;
            }
        };
        last_vel = frame.angular_velocity_deg_per_sec;
    }
    assert!(last_vel > 20.0);
    assert!(last_vel.is_finite());
}
