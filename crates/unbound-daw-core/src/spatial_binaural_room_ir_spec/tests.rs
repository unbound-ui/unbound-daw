use super::*;

fn sample_profile(id: &str) -> RoomIrProfile {
    RoomIrProfile {
        id: id.to_string(),
        name: "标准混音控制室脉冲响应".to_string(),
        sample_rate_hz: 48_000,
        ir_length_samples: 4_096,
        partition_size: 256,
        convolution_mode: ConvolutionMode::UniformPartitioned,
        rt60_seconds: 0.45,
        pre_delay_ms: 4.0,
        early_reflection_ratio: 0.35,
    }
}

fn sample_tracking() -> HeadTrackingConfig {
    HeadTrackingConfig {
        enabled: true,
        smoothing_alpha: 1.0,
        drift_clamp_deg_per_sec: 120.0,
        sensor_latency_ms: 3.5,
        prediction_horizon_ms: 10.0,
        max_yaw_deg: 180.0,
        max_pitch_deg: 85.0,
        max_roll_deg: 45.0,
        recenter_offset: HeadPoseEuler::identity(),
    }
}

fn sample_spec() -> BinauralRoomIrSpec {
    let mut profiles = BTreeMap::new();
    profiles.insert("room-a".to_string(), sample_profile("room-a"));

    let mut routes = BTreeMap::new();
    routes.insert(
        "src-front".to_string(),
        BinauralRouteNode {
            source_id: "src-front".to_string(),
            profile_id: "room-a".to_string(),
            coord: SphericalCoord {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance_m: 1.0,
            },
            trim_gain_db: 0.0,
            crossfeed_ratio: 0.1,
            muted: false,
            bypass_head_tracking: false,
        },
    );

    BinauralRoomIrSpec {
        spec_id: "w39-spec-01".to_string(),
        sample_rate_hz: 48_000,
        block_size: 256,
        latency_budget_ms: 20.0,
        head_tracking: sample_tracking(),
        profiles,
        routes,
    }
}

#[test]
fn test_compile_plan_front_center() -> Result<(), BinauralRoomIrError> {
    let spec = sample_spec();
    let plan = spec.compile_plan(
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
    )?;
    assert_eq!(plan.total_active_sources, 1);
    assert_eq!(plan.total_partitions, 16);
    let route = match plan.routes.get("src-front") {
        Some(r) => r,
        None => return Err(BinauralRoomIrError::EmptyRoutes),
    };
    assert!((route.ear_gain.left_gain - route.ear_gain.right_gain).abs() < 1e-6);
    assert!(route.ear_gain.itd_samples.abs() < 1e-6);
    assert!(route.active);
    assert!((route.effective_latency_ms - (256.0 / 48.0 + 4.0 + 3.5)).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_head_turn_right_shifts_front_source_left() -> Result<(), BinauralRoomIrError> {
    let spec = sample_spec();
    let pose = HeadPoseEuler {
        yaw_deg: 30.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    let plan = spec.compile_plan(pose, pose, HeadPoseEuler::identity())?;
    let route = match plan.routes.get("src-front") {
        Some(r) => r,
        None => return Err(BinauralRoomIrError::EmptyRoutes),
    };
    assert!((route.compensated_coord.azimuth_deg - (-30.0)).abs() < 1e-4);
    assert!(route.ear_gain.itd_samples < 0.0);
    assert!(route.ear_gain.left_gain > route.ear_gain.right_gain);
    Ok(())
}

#[test]
fn test_muted_and_bypass_routes() -> Result<(), BinauralRoomIrError> {
    let mut spec = sample_spec();
    spec.routes.insert(
        "src-muted".to_string(),
        BinauralRouteNode {
            source_id: "src-muted".to_string(),
            profile_id: "room-a".to_string(),
            coord: SphericalCoord {
                azimuth_deg: 45.0,
                elevation_deg: 0.0,
                distance_m: 2.0,
            },
            trim_gain_db: 0.0,
            crossfeed_ratio: 0.0,
            muted: true,
            bypass_head_tracking: false,
        },
    );
    spec.routes.insert(
        "src-bypass".to_string(),
        BinauralRouteNode {
            source_id: "src-bypass".to_string(),
            profile_id: "room-a".to_string(),
            coord: SphericalCoord {
                azimuth_deg: 45.0,
                elevation_deg: 0.0,
                distance_m: 2.0,
            },
            trim_gain_db: -3.0,
            crossfeed_ratio: 0.2,
            muted: false,
            bypass_head_tracking: true,
        },
    );
    let pose = HeadPoseEuler {
        yaw_deg: 25.0,
        pitch_deg: 5.0,
        roll_deg: 0.0,
    };
    let plan = spec.compile_plan(pose, pose, HeadPoseEuler::identity())?;
    assert_eq!(plan.total_active_sources, 2);

    let muted = match plan.routes.get("src-muted") {
        Some(r) => r,
        None => return Err(BinauralRoomIrError::EmptyRoutes),
    };
    assert!(!muted.active);
    assert_eq!(muted.partition_count, 0);
    assert_eq!(muted.ear_gain.left_gain, 0.0);

    let bypass = match plan.routes.get("src-bypass") {
        Some(r) => r,
        None => return Err(BinauralRoomIrError::EmptyRoutes),
    };
    assert!((bypass.compensated_coord.azimuth_deg - 45.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_non_uniform_and_direct_modes() -> Result<(), BinauralRoomIrError> {
    let mut non_uniform = sample_profile("nu");
    non_uniform.convolution_mode = ConvolutionMode::NonUniformPartitioned;
    non_uniform.ir_length_samples = 4096;
    non_uniform.partition_size = 256;
    non_uniform.validate(256)?;
    assert!(non_uniform.partition_count() < 16);

    let mut direct = sample_profile("dir");
    direct.convolution_mode = ConvolutionMode::DirectTimeDomain;
    direct.ir_length_samples = 128;
    direct.partition_size = 1;
    direct.validate(256)?;
    assert_eq!(direct.partition_count(), 1);
    assert!((direct.algorithmic_latency_ms() - 4.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_digest_determinism() -> Result<(), BinauralRoomIrError> {
    let spec = sample_spec();
    let p1 = spec.compile_plan(
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
    )?;
    let p2 = spec.compile_plan(
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
    )?;
    assert_eq!(p1.digest_fnv1a64, p2.digest_fnv1a64);
    Ok(())
}

#[test]
fn test_latency_budget_exceeded() {
    let mut spec = sample_spec();
    spec.latency_budget_ms = 5.0;
    let err = spec.compile_plan(
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
        HeadPoseEuler::identity(),
    );
    assert!(matches!(
        err,
        Err(BinauralRoomIrError::BudgetExceeded { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("超出预算"));
    }
}

#[test]
fn test_validation_errors_chinese_messages() {
    let mut spec = sample_spec();
    spec.sample_rate_hz = 1000;
    if let Err(e) = spec.validate() {
        assert!(e.to_string().contains("采样率无效"));
    }

    let mut bad_q = HeadQuaternion {
        w: 0.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        bad_q.normalized(),
        Err(BinauralRoomIrError::InvalidQuaternion)
    );
    bad_q.w = f64::NAN;
    assert_eq!(
        bad_q.normalized(),
        Err(BinauralRoomIrError::InvalidQuaternion)
    );

    let bad_pose = HeadPoseEuler {
        yaw_deg: 200.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    assert!(bad_pose.validate().is_err());

    let err = BinauralRoomIrError::UnknownProfileId("missing".to_string());
    assert!(err.to_string().contains("未找到"));
}

#[test]
fn test_quaternion_and_prediction_recenter() -> Result<(), BinauralRoomIrError> {
    let mut tracking = sample_tracking();
    tracking.recenter_offset = HeadPoseEuler {
        yaw_deg: 10.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    let raw = HeadPoseEuler {
        yaw_deg: 15.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    let vel = HeadPoseEuler {
        yaw_deg: 100.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    let compensated = tracking.compensate_pose(raw, raw, vel)?;
    assert!((compensated.yaw_deg - 6.0).abs() < 1e-6);

    let q = HeadQuaternion::from_euler(&compensated)?;
    let v = q.rotate_vector([0.0, 0.0, 1.0]);
    let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    assert!((norm - 1.0).abs() < 1e-9);
    Ok(())
}
