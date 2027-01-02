use core::f64::consts::PI;
use std::collections::BTreeMap;

use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_spec_accessors_and_numeric_sanitization() -> Result<(), String> {
    assert_eq!(spec_version(), "spatial-w99-v1");
    assert_eq!(max_tracked_sources(), 128);
    assert_eq!(sanitize_f64(-0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(sanitize_f64(1e-25), 0.0);
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert!(approx_eq(wrap_azimuth_deg(190.0), -170.0, 1e-9));
    assert!(approx_eq(wrap_azimuth_deg(-180.0), 180.0, 1e-9));
    assert_eq!(wrap_azimuth_deg(f64::NAN), 0.0);
    assert_eq!(clamp_elevation_deg(120.0), 90.0);
    assert_eq!(clamp_elevation_deg(-120.0), -90.0);
    assert_eq!(clamp_elevation_deg(f64::INFINITY), 0.0);
    Ok(())
}

#[test]
fn test_vec3_and_spherical_projection_and_zenith() -> Result<(), String> {
    let a = Vec3::new(1.0, 2.0, 3.0).map_err(|e| e.to_string())?;
    let b = Vec3::new(-1.0, 0.5, 2.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(a.dot(b), 6.0, 1e-9));
    let c = Vec3::right().cross(Vec3::forward());
    assert!(approx_eq(c.z, 1.0, 1e-9));
    assert!(
        Vec3::new(0.0, 0.0, 0.0)
            .map_err(|e| e.to_string())?
            .normalize()
            .is_err()
    );

    let (az, el, dist, polar) = Vec3::new(1.0, 1.0, 0.0)
        .map_err(|e| e.to_string())?
        .to_spherical()
        .map_err(|e| e.to_string())?;
    assert!(!polar);
    assert!(approx_eq(az, 45.0, 1e-6));
    assert!(approx_eq(el, 0.0, 1e-6));
    assert!(approx_eq(dist, 2.0_f64.sqrt(), 1e-6));

    let (z_az, z_el, _, is_polar) = Vec3::new(0.0, 0.0, 3.0)
        .map_err(|e| e.to_string())?
        .to_spherical()
        .map_err(|e| e.to_string())?;
    assert!(is_polar);
    assert_eq!(z_az, 0.0);
    assert!(approx_eq(z_el, 90.0, 1e-6));

    let (_, _, origin_dist, origin_polar) = Vec3::new(0.0, 0.0, 0.0)
        .map_err(|e| e.to_string())?
        .to_spherical()
        .map_err(|e| e.to_string())?;
    assert!(!origin_polar);
    assert_eq!(origin_dist, 0.0);
    Ok(())
}

#[test]
fn test_quaternion_normalize_conjugate_inverse_and_rotation() -> Result<(), String> {
    let unit = UnitQuaternion::from_raw(2.0, 0.0, 0.0, 2.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(unit.norm(), 1.0, 1e-12));

    let zero_err = UnitQuaternion::from_raw(0.0, 0.0, 0.0, 0.0);
    assert!(matches!(
        zero_err,
        Err(HeadTrackingError::ZeroNormQuaternion(_))
    ));

    let yaw_right_90 = UnitQuaternion::from_euler_deg(
        EulerAnglesDeg::new(90.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let rotated_forward = yaw_right_90.rotate_vec3(Vec3::forward());
    assert!(approx_eq(rotated_forward.x, 1.0, 1e-9));
    assert!(approx_eq(rotated_forward.y, 0.0, 1e-9));
    assert!(approx_eq(rotated_forward.z, 0.0, 1e-9));

    let inv_back = yaw_right_90.inverse_rotate_vec3(rotated_forward);
    assert!(approx_eq(inv_back.x, 0.0, 1e-9));
    assert!(approx_eq(inv_back.y, 1.0, 1e-9));

    let id = yaw_right_90.multiply(yaw_right_90.inverse());
    assert!(approx_eq(
        id.angular_distance_deg(UnitQuaternion::identity()),
        0.0,
        1e-9
    ));

    let euler_back = yaw_right_90.to_euler_deg();
    assert!(approx_eq(euler_back.yaw_deg, 90.0, 1e-6));
    assert!(approx_eq(euler_back.pitch_deg, 0.0, 1e-6));
    assert!(approx_eq(euler_back.roll_deg, 0.0, 1e-6));
    Ok(())
}

#[test]
fn test_slerp_shortest_path_double_cover_and_smoothing() -> Result<(), String> {
    let q0 = UnitQuaternion::identity();
    let q1 = UnitQuaternion::from_axis_angle(Vec3::up(), PI * 0.5).map_err(|e| e.to_string())?;
    let c = q1.components();
    let q1_neg = UnitQuaternion::from_raw(-c[0], -c[1], -c[2], -c[3]).map_err(|e| e.to_string())?;

    let mid_a = q0.slerp(q1, 0.5).map_err(|e| e.to_string())?;
    let mid_b = q0.slerp(q1_neg, 0.5).map_err(|e| e.to_string())?;
    assert!(approx_eq(mid_a.angular_distance_deg(mid_b), 0.0, 1e-9));
    assert!(approx_eq(mid_a.angular_distance_deg(q0), 45.0, 1e-6));
    assert!(approx_eq(mid_a.angular_distance_deg(q1), 45.0, 1e-6));

    let near = UnitQuaternion::from_axis_angle(Vec3::up(), 0.001).map_err(|e| e.to_string())?;
    let near_mid = q0.slerp(near, 0.5).map_err(|e| e.to_string())?;
    assert!(approx_eq(
        near_mid.angular_distance_deg(q0).to_radians(),
        0.0005,
        1e-6
    ));
    assert!(q0.slerp(q1, 1.5).is_err());

    let cfg = SlerpSmoothingConfig::studio_default();
    cfg.validate().map_err(|e| e.to_string())?;
    let step = cfg.step_slerp(q0, q1, 10.0).map_err(|e| e.to_string())?;
    assert!(!step.within_deadband);
    assert!(step.angular_delta_deg > 0.0);
    assert!(step.slew_clamped);
    assert!(step.angular_delta_deg <= cfg.max_angular_velocity_deg_per_sec * 0.01 + 1e-6);

    let tiny = UnitQuaternion::from_axis_angle(Vec3::up(), 0.01_f64.to_radians())
        .map_err(|e| e.to_string())?;
    let dead_step = cfg.step_slerp(q0, tiny, 10.0).map_err(|e| e.to_string())?;
    assert!(dead_step.within_deadband);
    assert_eq!(dead_step.angular_delta_deg, 0.0);
    Ok(())
}

#[test]
fn test_recenter_instant_and_smooth_ramp_modes() -> Result<(), String> {
    let raw_turned = UnitQuaternion::from_euler_deg(
        EulerAnglesDeg::new(40.0, 15.0, 0.0).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let mut instant_3dof =
        RecenterController::new(RecenterMode::InstantFull3Dof, 0.0).map_err(|e| e.to_string())?;
    instant_3dof.trigger_recenter(raw_turned);
    assert_eq!(instant_3dof.recenter_count(), 1);
    assert!(!instant_3dof.is_ramping());
    let rel_3dof = instant_3dof.apply_relative_pose(raw_turned);
    assert!(approx_eq(
        rel_3dof.angular_distance_deg(UnitQuaternion::identity()),
        0.0,
        1e-6
    ));

    let mut smooth_yaw = RecenterController::new(RecenterMode::SmoothRampYawOnly, 250.0)
        .map_err(|e| e.to_string())?;
    smooth_yaw.trigger_recenter(raw_turned);
    assert!(smooth_yaw.is_ramping());
    smooth_yaw.advance(125.0).map_err(|e| e.to_string())?;
    assert!(smooth_yaw.is_ramping());
    smooth_yaw.advance(125.0).map_err(|e| e.to_string())?;
    assert!(!smooth_yaw.is_ramping());
    let rel_yaw = smooth_yaw.apply_relative_pose(raw_turned);
    let rel_euler = rel_yaw.to_euler_deg();
    assert!(approx_eq(rel_euler.yaw_deg, 0.0, 1e-4));
    assert!(approx_eq(rel_euler.pitch_deg, 15.0, 1e-3));
    assert!(smooth_yaw.origin_offset().norm() > 0.999);

    smooth_yaw.reset_origin();
    assert!(approx_eq(
        smooth_yaw
            .origin_offset()
            .angular_distance_deg(UnitQuaternion::identity()),
        0.0,
        1e-9
    ));
    Ok(())
}

#[test]
fn test_gyro_drift_auto_center_thresholds_and_large_angle_guard() -> Result<(), String> {
    let mut cfg = GyroDriftConfig::studio_default();
    cfg.auto_center_dwell_ms = 1_000.0;
    cfg.pullback_rate_deg_per_sec = 5.0;
    cfg.max_auto_center_angle_deg = 30.0;
    let mut comp = GyroDriftCompensator::new(cfg).map_err(|e| e.to_string())?;

    let drifted_10 = UnitQuaternion::from_euler_deg(
        EulerAnglesDeg::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let (_, r1) = comp.step(drifted_10, 500.0).map_err(|e| e.to_string())?;
    assert_eq!(r1.phase, AutoCenterPhase::DwellCountdown);
    assert_eq!(r1.applied_correction_deg, 0.0);

    let (pose_after, r2) = comp.step(drifted_10, 600.0).map_err(|e| e.to_string())?;
    assert_eq!(r2.phase, AutoCenterPhase::PullingTowardOrigin);
    assert!(r2.applied_correction_deg > 0.0);
    assert!(r2.cumulative_drift_corrected_deg > 0.0);
    assert!(pose_after.to_euler_deg().yaw_deg < 10.0);
    assert!(
        comp.drift_offset()
            .angular_distance_deg(UnitQuaternion::identity())
            > 0.0
    );

    comp.reset();
    let large_turn = UnitQuaternion::from_euler_deg(
        EulerAnglesDeg::new(60.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let (_, r_large) = comp.step(large_turn, 2_000.0).map_err(|e| e.to_string())?;
    assert_eq!(r_large.phase, AutoCenterPhase::PausedLargeAngle);
    assert_eq!(r_large.applied_correction_deg, 0.0);

    let mut disabled_cfg = cfg;
    disabled_cfg.enabled = false;
    let mut disabled_comp = GyroDriftCompensator::new(disabled_cfg).map_err(|e| e.to_string())?;
    let (_, r_dis) = disabled_comp
        .step(drifted_10, 1_000.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(r_dis.phase, AutoCenterPhase::Disabled);
    Ok(())
}

#[test]
fn test_sensor_disconnect_smooth_fallback_and_reconnect_blend() -> Result<(), String> {
    let cfg = DisconnectFallbackConfig {
        stale_timeout_ms: 50.0,
        disconnect_timeout_ms: 200.0,
        fallback_duration_ms: 1_000.0,
        reconnect_blend_ms: 200.0,
        curve: FallbackCurve::Smoothstep,
    };
    let mut fb = SensorDisconnectFallback::new(cfg).map_err(|e| e.to_string())?;
    let pose_60 = UnitQuaternion::from_euler_deg(
        EulerAnglesDeg::new(60.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let o0 = fb.on_packet(pose_60, 0).map_err(|e| e.to_string())?;
    assert_eq!(o0.status, SensorLinkStatus::Connected);

    let o_stale = fb.on_tick(100_000).map_err(|e| e.to_string())?;
    assert_eq!(o_stale.status, SensorLinkStatus::StaleGracePeriod);
    assert!(approx_eq(
        o_stale.pose.angular_distance_deg(pose_60),
        0.0,
        1e-6
    ));

    let o_mid = fb.on_tick(700_000).map_err(|e| e.to_string())?;
    assert_eq!(o_mid.status, SensorLinkStatus::DisconnectedFallingBack);
    assert!(o_mid.fallback_progress > 0.4 && o_mid.fallback_progress < 0.6);
    assert!(o_mid.pose.angular_distance_deg(UnitQuaternion::identity()) < 60.0);

    let o_done = fb.on_tick(1_300_000).map_err(|e| e.to_string())?;
    assert_eq!(o_done.status, SensorLinkStatus::FallbackAtFront);
    assert!(approx_eq(
        o_done.pose.angular_distance_deg(UnitQuaternion::identity()),
        0.0,
        1e-6
    ));

    let o_rec0 = fb
        .on_packet(pose_60, 1_350_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(o_rec0.status, SensorLinkStatus::ReconnectingBlend);
    let o_rec1 = fb
        .on_packet(pose_60, 1_450_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(o_rec1.status, SensorLinkStatus::ReconnectingBlend);
    assert!(o_rec1.pose.angular_distance_deg(UnitQuaternion::identity()) > 10.0);
    let o_rec2 = fb
        .on_packet(pose_60, 1_600_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(o_rec2.status, SensorLinkStatus::Connected);
    assert!(approx_eq(
        o_rec2.pose.angular_distance_deg(pose_60),
        0.0,
        1e-6
    ));

    assert!(approx_eq(FallbackCurve::Linear.evaluate(0.5), 0.5, 1e-9));
    assert!(FallbackCurve::ExponentialDecay.evaluate(0.5) > 0.5);
    assert_eq!(FallbackCurve::ExponentialDecay.evaluate(1.0), 1.0);
    Ok(())
}

#[test]
fn test_source_reprojection_and_head_locked_bypass() -> Result<(), String> {
    let listener_right_90 = UnitQuaternion::from_euler_deg(
        EulerAnglesDeg::new(90.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let front_world = WorldAudioSource::new(
        1,
        Vec3::new(0.0, 2.0, 0.0).map_err(|e| e.to_string())?,
        10.0,
        false,
    )
    .map_err(|e| e.to_string())?;
    let locked_front = WorldAudioSource::new(
        2,
        Vec3::new(0.0, 2.0, 0.0).map_err(|e| e.to_string())?,
        0.0,
        true,
    )
    .map_err(|e| e.to_string())?;

    let mut map = BTreeMap::new();
    map.insert(1, front_world);
    map.insert(2, locked_front);

    let projected = SourceReprojectionContract::reproject_batch(listener_right_90, &map)
        .map_err(|e| e.to_string())?;
    let p1 = projected.get(&1).ok_or_else(|| "缺少声源 1".to_string())?;
    assert!(approx_eq(p1.azimuth_deg, -90.0, 1e-6));
    assert!(!p1.polar_near_zenith);

    let p2 = projected.get(&2).ok_or_else(|| "缺少声源 2".to_string())?;
    assert!(approx_eq(p2.azimuth_deg, 0.0, 1e-6));
    assert!(p2.head_locked);

    let empty = BTreeMap::new();
    assert!(matches!(
        SourceReprojectionContract::reproject_batch(listener_right_90, &empty),
        Err(HeadTrackingError::EmptyBatchInput)
    ));
    Ok(())
}

#[test]
fn test_woodworth_itd_lagrange4_and_slew_rate_limiting() -> Result<(), String> {
    let mut cfg = ItdCompensationConfig::studio_default(48_000).map_err(|e| e.to_string())?;
    cfg.max_slew_us_per_sec = 5_000.0;
    let mut comp = ItdCompensator::new(cfg).map_err(|e| e.to_string())?;

    let itd_front = comp.compute_woodworth_itd_us(0.0, 0.0);
    assert!(approx_eq(itd_front, 0.0, 1e-9));

    let itd_right = comp.compute_woodworth_itd_us(90.0, 0.0);
    let max_theo = cfg.max_theoretical_itd_us();
    assert!(approx_eq(itd_right, max_theo, 1e-6));
    assert!(itd_right > 600.0 && itd_right < 720.0);

    let itd_left = comp.compute_woodworth_itd_us(-90.0, 0.0);
    assert!(approx_eq(itd_left, -itd_right, 1e-9));

    let pose_center = ReprojectedSourcePose {
        source_id: 7,
        relative_vec: Vec3::forward(),
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        distance_m: 1.0,
        polar_near_zenith: false,
        head_locked: false,
    };
    let d0 = comp
        .compensate_source(pose_center, 128)
        .map_err(|e| e.to_string())?;
    assert!(!d0.slew_limited);
    assert!(approx_eq(d0.left_tap.coeff_sum(), 1.0, 1e-12));

    let pose_hard_right = ReprojectedSourcePose {
        source_id: 7,
        relative_vec: Vec3::right(),
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        distance_m: 1.0,
        polar_near_zenith: false,
        head_locked: false,
    };
    let d1 = comp
        .compensate_source(pose_hard_right, 128)
        .map_err(|e| e.to_string())?;
    assert!(d1.slew_limited);
    assert!(d1.compensated_itd_us < d1.raw_target_itd_us);
    assert!(d1.left_delay_us > 0.0);
    assert_eq!(d1.right_delay_us, 0.0);
    assert!(approx_eq(d1.left_tap.coeff_sum(), 1.0, 1e-12));
    assert!(d1.head_shadow_ild_db > 5.0);

    let tap1 = FractionalDelayTap::from_delay_samples(3.25, 1).map_err(|e| e.to_string())?;
    assert!(approx_eq(tap1.coeff_sum(), 1.0, 1e-12));
    let tap3 = FractionalDelayTap::from_delay_samples(3.25, 3).map_err(|e| e.to_string())?;
    assert!(approx_eq(tap3.coeff_sum(), 1.0, 1e-12));
    assert!(FractionalDelayTap::from_delay_samples(3.25, 2).is_err());
    Ok(())
}

#[test]
fn test_engine_end_to_end_and_determinism() -> Result<(), String> {
    let cfg = HeadTrackingSpecConfig::studio_reference(48_000, 128).map_err(|e| e.to_string())?;
    let mut engine_a = HeadTrackingEngine::new(cfg).map_err(|e| e.to_string())?;
    let mut engine_b = HeadTrackingEngine::new(cfg).map_err(|e| e.to_string())?;

    let src1 = WorldAudioSource::new(
        10,
        Vec3::new(1.0, 1.0, 0.2).map_err(|e| e.to_string())?,
        15.0,
        false,
    )
    .map_err(|e| e.to_string())?;
    let src2 = WorldAudioSource::new(
        20,
        Vec3::new(-1.5, 0.5, 0.0).map_err(|e| e.to_string())?,
        5.0,
        false,
    )
    .map_err(|e| e.to_string())?;

    engine_a.register_source(src1).map_err(|e| e.to_string())?;
    engine_a.register_source(src2).map_err(|e| e.to_string())?;
    engine_b.register_source(src2).map_err(|e| e.to_string())?;
    engine_b.register_source(src1).map_err(|e| e.to_string())?;
    assert_eq!(engine_a.source_ids(), engine_b.source_ids());

    let raw_turn = [0.9238795, 0.0, 0.0, -0.3826834];
    let out_a = engine_a
        .process_sensor_sample(raw_turn, 10_000)
        .map_err(|e| e.to_string())?;
    let out_b = engine_b
        .process_sensor_sample(raw_turn, 10_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(out_a.state_fingerprint, out_b.state_fingerprint);
    assert!(out_a.crossfeed_auto_bypassed);
    assert_eq!(out_a.reprojected_sources.len(), 2);
    assert_eq!(out_a.ear_delays.len(), 2);

    engine_a.trigger_recenter();
    let out_tick = engine_a
        .process_tick_without_sensor(20_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(out_tick.timestamp_us, 20_000);
    assert_eq!(engine_a.processed_frames(), 2);
    assert_eq!(engine_a.recenter_count(), 1);
    assert_eq!(engine_a.link_status(), SensorLinkStatus::Connected);

    let removed = engine_a.remove_source(20).map_err(|e| e.to_string())?;
    assert_eq!(removed.source_id, 20);
    engine_a.reset_origin();
    Ok(())
}

#[test]
fn test_all_error_variants_have_chinese_messages() -> Result<(), String> {
    let errors = [
        HeadTrackingError::NonFiniteInput("x"),
        HeadTrackingError::ZeroNormQuaternion(0.0),
        HeadTrackingError::ParameterOutOfRange {
            field: "tau",
            value: -1.0,
            min: 0.0,
            max: 100.0,
        },
        HeadTrackingError::NonMonotonicTimestamp {
            previous_us: 200,
            current_us: 100,
        },
        HeadTrackingError::SourceLimitExceeded {
            current: 129,
            max_allowed: 128,
        },
        HeadTrackingError::SourceNotFound(99),
        HeadTrackingError::DuplicateSourceId(1),
        HeadTrackingError::InvalidItdDelayBudget {
            delay_samples: 100.0,
            max_samples: 64.0,
        },
        HeadTrackingError::InvalidLagrangeOrder(2),
        HeadTrackingError::EmptyBatchInput,
    ];
    for err in &errors {
        assert!(!err.code().is_empty());
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(err.to_string().contains(err.code()));
    }
    Ok(())
}
