use super::{
    AxisConvention, DriftZeroState, EulerDeg, FusionConfig, HeadTrackerError,
    HeadTrackerFusionEngine, ImuSample, OscMappingConfig, Quat, TrackerProtocol,
    TrackerSourceHealth, Vec3,
};
use std::collections::BTreeMap;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_euler_and_quat_roundtrip() {
    let input = EulerDeg::new(35.0, -18.0, 12.0);
    let q = Quat::from_euler_ypr_deg(&input);
    assert!(q.is_ok());
    let q = match q {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let back = q.to_euler_ypr_deg();
    assert!(back.is_ok());
    let back = match back {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(back.yaw_deg, 35.0, 1.0e-5));
    assert!(approx_eq(back.pitch_deg, -18.0, 1.0e-5));
    assert!(approx_eq(back.roll_deg, 12.0, 1.0e-5));
}

#[test]
fn test_euler_delta_shortest_wrap() {
    let a = EulerDeg::new(170.0, 0.0, 0.0);
    let b = EulerDeg::new(-170.0, 5.0, -5.0);
    let d = a.delta_shortest(&b);
    assert!(d.is_ok());
    let d = match d {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(d.yaw_deg, 20.0, 1.0e-6));
    assert!(approx_eq(d.pitch_deg, 5.0, 1.0e-6));
    assert!(approx_eq(d.roll_deg, -5.0, 1.0e-6));
}

#[test]
fn test_vec3_operations_and_zero_norm_error() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let b = Vec3::new(0.0, 1.0, 0.0);
    let c = a.cross(&b);
    assert!(approx_eq(c.z, 1.0, 1.0e-9));
    assert!(approx_eq(a.dot(&b), 0.0, 1.0e-9));
    assert!(matches!(
        Vec3::zero().normalized(),
        Err(HeadTrackerError::InvalidValue(_))
    ));
}

#[test]
fn test_quat_slerp_and_angular_distance() {
    let q0 = Quat::identity();
    let q1 = match Quat::from_euler_ypr_deg(&EulerDeg::new(90.0, 0.0, 0.0)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mid = match q0.slerp(&q1, 0.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let dist_total = match q0.angular_distance_deg(&q1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let dist_half = match q0.angular_distance_deg(&mid) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(dist_total, 90.0, 1.0e-5));
    assert!(approx_eq(dist_half, 45.0, 1.0e-5));
}

#[test]
fn test_osc_mapping_validation_and_axis_inversion() {
    let mut cfg = OscMappingConfig::default_spec();
    cfg.axis = AxisConvention {
        yaw_sign: -1.0,
        pitch_sign: 1.0,
        roll_sign: -1.0,
        yaw_offset_deg: 5.0,
        pitch_offset_deg: 0.0,
        roll_offset_deg: 0.0,
    };
    cfg.order_indices = [2, 1, 0];
    let mapped = match cfg.map_osc_ypr(&[10.0, 20.0, 30.0]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(mapped.yaw_deg, -25.0, 1.0e-6));
    assert!(approx_eq(mapped.pitch_deg, 20.0, 1.0e-6));
    assert!(approx_eq(mapped.roll_deg, -10.0, 1.0e-6));

    cfg.address_ypr = "invalid_no_slash".to_string();
    assert!(matches!(
        cfg.validate(),
        Err(HeadTrackerError::InvalidAddress(_))
    ));
}

#[test]
fn test_osc_quat_and_missing_fields() {
    let cfg = OscMappingConfig::default_spec();
    assert!(matches!(
        cfg.map_osc_ypr(&[1.0, 2.0]),
        Err(HeadTrackerError::MissingField(_))
    ));
    assert!(matches!(
        cfg.map_osc_quat(&[1.0, 0.0, 0.0]),
        Err(HeadTrackerError::MissingField(_))
    ));
    let q = match cfg.map_osc_quat(&[1.0, 0.0, 0.0, 0.0]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(q.w, 1.0, 1.0e-9));
}

#[test]
fn test_fusion_config_validation_rejects_bad_ranges() {
    let mut cfg = FusionConfig::default_spec();
    cfg.complementary_alpha = 1.5;
    assert!(matches!(
        cfg.validate(),
        Err(HeadTrackerError::InvalidValue(_))
    ));

    cfg = FusionConfig::default_spec();
    cfg.stale_timeout_ms = 50;
    cfg.max_dt_ms = 100;
    assert!(matches!(
        cfg.validate(),
        Err(HeadTrackerError::InvalidValue(_))
    ));
}

#[test]
fn test_drift_zero_calibration_and_recenter() {
    let mut drift = DriftZeroState::initial();
    assert!(matches!(
        drift.calibrate_bias(&[]),
        Err(HeadTrackerError::CalibrationEmpty)
    ));
    let samples = [
        ImuSample {
            timestamp_ms: 10,
            gyro_dps: Vec3::new(0.2, 1.0, -0.4),
            accel_g: Vec3::new(0.0, 1.0, 0.0),
            mag_ut: None,
        },
        ImuSample {
            timestamp_ms: 20,
            gyro_dps: Vec3::new(0.4, 1.4, -0.2),
            accel_g: Vec3::new(0.0, 1.0, 0.0),
            mag_ut: None,
        },
    ];
    let bias = match drift.calibrate_bias(&samples) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(bias.x, 0.3, 1.0e-6));
    assert!(approx_eq(bias.y, 1.2, 1.0e-6));
    assert!(approx_eq(bias.z, -0.3, 1.0e-6));

    let base = match Quat::from_euler_ypr_deg(&EulerDeg::new(40.0, 0.0, 0.0)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(drift.recenter(base, 100).is_ok());
    assert_eq!(drift.recenter_count, 1);
    let rel = match drift.apply_relative(base) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let euler = match rel.to_euler_ypr_deg() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(euler.yaw_deg, 0.0, 1.0e-5));
}

#[test]
fn test_engine_imu_osc_fusion_recenter_and_binaural_rotation() {
    let mut cfg = FusionConfig::default_spec();
    cfg.slerp_smoothing = 1.0;
    cfg.osc_blend_weight = 1.0;
    let osc_cfg = OscMappingConfig::default_spec();
    let mut engine = match HeadTrackerFusionEngine::new(cfg, osc_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    assert!(engine.register_source("osc_main").is_ok());
    assert!(engine.register_source("imu_usb").is_ok());
    assert_eq!(engine.active_source_count(), 2);

    let f0 = match engine.ingest_osc_ypr("osc_main", 100, &[90.0, 0.0, 0.0], 1.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(f0.source_protocol, TrackerProtocol::OscUdp);
    assert!(approx_eq(f0.relative_euler_deg.yaw_deg, 90.0, 1.0e-4));

    let mut scene = BTreeMap::new();
    scene.insert("前声源".to_string(), Vec3::new(0.0, 0.0, 1.0));
    let rotated = match engine.rotate_scene_sources(&scene) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let front_in_head = rotated.get("前声源");
    assert!(front_in_head.is_some());
    if let Some(dir) = front_in_head {
        assert!(approx_eq(dir.x, -1.0, 1.0e-4));
        assert!(approx_eq(dir.z, 0.0, 1.0e-4));
    }

    assert!(engine.recenter_now(110).is_ok());
    assert_eq!(engine.recenter_count(), 1);

    let sample = ImuSample {
        timestamp_ms: 120,
        gyro_dps: Vec3::new(0.0, 0.0, 0.0),
        accel_g: Vec3::new(0.0, 1.0, 0.0),
        mag_ut: Some(Vec3::new(-1.0, 0.0, 0.0)),
    };
    assert!(engine.calibrate_gyro_bias(&[sample]).is_ok());
    assert!(approx_eq(engine.bias_dps().y, 0.0, 1.0e-6));

    let f1 = match engine.ingest_imu("imu_usb", sample) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(f1.source_protocol, TrackerProtocol::CombinedOscImu);
    assert_eq!(engine.total_frames(), 2);
    assert!(engine.current_frame().is_some());
}

#[test]
fn test_engine_osc_quat_mute_timeout_and_error_language() {
    let mut cfg = FusionConfig::default_spec();
    cfg.stale_timeout_ms = 500;
    cfg.slerp_smoothing = 1.0;
    let osc_cfg = OscMappingConfig::default_spec();
    let mut engine = match HeadTrackerFusionEngine::new(cfg, osc_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(engine.register_source("head_osc").is_ok());
    let f = match engine.ingest_osc_quat("head_osc", 1000, &[1.0, 0.0, 0.0, 0.0], 0.8) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(f.timestamp_ms, 1000);

    assert!(engine.set_source_muted("head_osc", true).is_ok());
    let muted_err = engine.ingest_osc_ypr("head_osc", 1010, &[0.0, 0.0, 0.0], 1.0);
    assert!(matches!(muted_err, Err(HeadTrackerError::SourceMuted(_))));
    if let Err(err) = muted_err {
        assert!(err.to_string().contains("静音"));
    }
    assert!(engine.set_source_muted("head_osc", false).is_ok());

    let order_err = engine.ingest_osc_ypr("head_osc", 900, &[0.0, 0.0, 0.0], 1.0);
    assert!(matches!(
        order_err,
        Err(HeadTrackerError::SampleOrder { .. })
    ));

    let timeout_err = engine.ingest_osc_ypr("head_osc", 2000, &[0.0, 0.0, 0.0], 1.0);
    assert!(matches!(timeout_err, Err(HeadTrackerError::Timeout { .. })));

    let stale = match engine.check_timeout(2000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(stale, vec!["head_osc".to_string()]);
    assert_eq!(
        engine.source_health("head_osc"),
        Some(TrackerSourceHealth::Stale)
    );
}
