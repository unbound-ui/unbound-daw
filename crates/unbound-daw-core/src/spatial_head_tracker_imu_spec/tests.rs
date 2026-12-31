use super::*;

fn still_sample(ts: f64, bias: Vec3) -> ImuSample {
    ImuSample {
        timestamp_sec: ts,
        gyro_rad_s: bias,
        accel_m_s2: Vec3::new(0.0, 0.0, GRAVITY_M_S2),
        mag_ut: None,
    }
}

fn make_calibration_samples(count: usize, start_ts: f64, dt: f64, bias: Vec3) -> Vec<ImuSample> {
    (0..count)
        .map(|i| still_sample(start_ts + (i as f64) * dt, bias))
        .collect()
}

#[test]
fn unit_quat_identity_and_euler_roundtrip() -> Result<(), HeadTrackerError> {
    let q = UnitQuat::from_euler_zyx(0.35, -0.2, 0.15)?;
    let e = q.to_euler_zyx();
    let q2 = UnitQuat::from_euler_zyx(e.yaw, e.pitch, e.roll)?;
    assert!(angular_error_deg(q, q2) < 1.0e-6);

    let inv = q.conjugate().mul(q);
    assert!(angular_error_deg(inv, UnitQuat::identity()) < 1.0e-6);
    Ok(())
}

#[test]
fn unit_quat_rejects_zero_and_non_finite() {
    assert_eq!(
        UnitQuat::from_raw(0.0, 0.0, 0.0, 0.0),
        Err(HeadTrackerError::ZeroNormQuaternion)
    );
    assert!(matches!(
        UnitQuat::from_raw(f64::NAN, 0.0, 0.0, 1.0),
        Err(HeadTrackerError::NonFiniteInput { .. })
    ));
}

#[test]
fn config_validation_checks_bounds() {
    let mut cfg = TrackerConfig::default();
    assert!(cfg.validate().is_ok());
    cfg.sample_rate_hz = 5.0;
    assert!(matches!(
        cfg.validate(),
        Err(HeadTrackerError::InvalidSampleRate { .. })
    ));
    cfg = TrackerConfig::default();
    cfg.smoothing_alpha = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(HeadTrackerError::InvalidParameter { .. })
    ));
}

#[test]
fn calibration_rejects_insufficient_or_moving_samples() -> Result<(), HeadTrackerError> {
    let mut tracker = HeadTrackerProcessor::new(TrackerConfig::default())?;
    let too_few = make_calibration_samples(4, 0.0, 0.01, Vec3::zero());
    assert!(matches!(
        tracker.calibrate_static(&too_few),
        Err(HeadTrackerError::InsufficientCalibrationSamples { .. })
    ));

    let mut moving = make_calibration_samples(12, 0.0, 0.01, Vec3::zero());
    moving[5].gyro_rad_s = Vec3::new(0.25, 0.0, 0.0);
    assert_eq!(
        tracker.calibrate_static(&moving),
        Err(HeadTrackerError::MotionDuringCalibration)
    );
    Ok(())
}

#[test]
fn update_requires_calibration_and_monotonic_timestamps() -> Result<(), HeadTrackerError> {
    let mut tracker = HeadTrackerProcessor::new(TrackerConfig::default())?;
    assert_eq!(
        tracker.update(&still_sample(0.1, Vec3::zero())),
        Err(HeadTrackerError::NotCalibrated)
    );

    let cal_samples = make_calibration_samples(16, 0.0, 0.01, Vec3::new(0.01, -0.005, 0.008));
    let cal = tracker.calibrate_static(&cal_samples)?;
    assert_eq!(cal.sample_count, 16);
    assert_eq!(tracker.status(), CalibrationStatus::Ready);

    assert_eq!(
        tracker.update(&still_sample(0.15, Vec3::zero())),
        Err(HeadTrackerError::NonMonotonicTimestamp)
    );
    assert_eq!(
        tracker.update(&still_sample(2.0, Vec3::zero())),
        Err(HeadTrackerError::TimestampStepExceeded)
    );
    Ok(())
}

#[test]
fn static_bias_compensation_suppresses_yaw_drift() -> Result<(), HeadTrackerError> {
    let mut cfg = TrackerConfig::default();
    cfg.soft_recenter_rate_rad_s = 0.0;
    let mut tracker = HeadTrackerProcessor::new(cfg)?;
    let bias = Vec3::new(0.005, -0.004, 0.012);
    let cal_samples = make_calibration_samples(32, 0.0, 0.01, bias);
    tracker.calibrate_static(&cal_samples)?;

    let mut last = None;
    for i in 1..=200 {
        let s = still_sample(0.31 + (i as f64) * 0.01, bias);
        last = Some(tracker.update(&s)?);
    }
    let out = match last {
        Some(v) => v,
        None => return Err(HeadTrackerError::NotCalibrated),
    };
    assert!(out.euler_deg.yaw.abs() < 0.05);
    assert!(out.metrics.estimated_yaw_drift_deg_per_min < 0.5);
    assert_eq!(out.metrics.status, CalibrationStatus::Ready);
    tracker.validate_drift_budget()?;
    Ok(())
}

#[test]
fn yaw_rotation_tracks_direction_and_recenters() -> Result<(), HeadTrackerError> {
    let mut cfg = TrackerConfig::default();
    cfg.smoothing_alpha = 1.0;
    cfg.soft_recenter_rate_rad_s = 0.0;
    let mut tracker = HeadTrackerProcessor::new(cfg)?;
    let cal_samples = make_calibration_samples(16, 0.0, 0.01, Vec3::zero());
    tracker.calibrate_static(&cal_samples)?;

    let yaw_rate = 0.5_f64;
    let mut last_ts = 0.15;
    let mut out = tracker.update(&ImuSample {
        timestamp_sec: last_ts + 0.01,
        gyro_rad_s: Vec3::new(0.0, 0.0, yaw_rate),
        accel_m_s2: Vec3::new(0.0, 0.0, GRAVITY_M_S2),
        mag_ut: None,
    })?;
    last_ts += 0.01;
    for _ in 0..99 {
        last_ts += 0.01;
        out = tracker.update(&ImuSample {
            timestamp_sec: last_ts,
            gyro_rad_s: Vec3::new(0.0, 0.0, yaw_rate),
            accel_m_s2: Vec3::new(0.0, 0.0, GRAVITY_M_S2),
            mag_ut: None,
        })?;
    }
    assert!((out.euler_deg.yaw - 0.5_f64.to_degrees()).abs() < 1.5);

    tracker.recenter_now()?;
    assert!(
        tracker
            .current_orientation()
            .angular_distance_deg(UnitQuat::identity())
            < 1.0e-6
    );
    Ok(())
}

#[test]
fn outlier_jump_is_rejected() -> Result<(), HeadTrackerError> {
    let mut cfg = TrackerConfig::default();
    cfg.outlier_jump_deg = 20.0;
    cfg.smoothing_alpha = 1.0;
    let mut tracker = HeadTrackerProcessor::new(cfg)?;
    let cal_samples = make_calibration_samples(16, 0.0, 0.01, Vec3::zero());
    tracker.calibrate_static(&cal_samples)?;

    let first = tracker.update(&still_sample(0.16, Vec3::zero()))?;
    assert!(!first.outlier_rejected);

    let spike = tracker.update(&ImuSample {
        timestamp_sec: 0.17,
        gyro_rad_s: Vec3::new(0.0, 0.0, 120.0),
        accel_m_s2: Vec3::new(0.0, 0.0, GRAVITY_M_S2),
        mag_ut: None,
    })?;
    assert!(spike.outlier_rejected);
    assert_eq!(spike.metrics.rejected_outlier_count, 1);
    assert!(
        spike
            .smoothed_orientation
            .angular_distance_deg(first.smoothed_orientation)
            < 1.0e-6
    );
    Ok(())
}

#[test]
fn chinese_error_messages_are_non_empty() {
    let errors = [
        HeadTrackerError::NonFiniteInput { field: "x" },
        HeadTrackerError::ZeroNormVector { field: "v" },
        HeadTrackerError::ZeroNormQuaternion,
        HeadTrackerError::InvalidSampleRate { hz: 0 },
        HeadTrackerError::InvalidParameter { field: "kp" },
        HeadTrackerError::InsufficientCalibrationSamples {
            count: 1,
            min_required: 8,
        },
        HeadTrackerError::TooManyCalibrationSamples {
            count: 9999,
            max_allowed: 4096,
        },
        HeadTrackerError::NonMonotonicTimestamp,
        HeadTrackerError::TimestampStepExceeded,
        HeadTrackerError::MotionDuringCalibration,
        HeadTrackerError::BatchLimitExceeded {
            count: 70_000,
            max_allowed: 65_536,
        },
        HeadTrackerError::NotCalibrated,
        HeadTrackerError::DriftLimitExceeded,
    ];
    for err in errors {
        assert!(!err.message_zh().is_empty());
        assert_eq!(err.to_string(), err.message_zh());
    }
}

#[test]
fn process_batch_matches_single_updates() -> Result<(), HeadTrackerError> {
    let cal_samples = make_calibration_samples(16, 0.0, 0.01, Vec3::zero());
    let stream: Vec<ImuSample> = (1..=20)
        .map(|i| ImuSample {
            timestamp_sec: 0.15 + (i as f64) * 0.01,
            gyro_rad_s: Vec3::new(0.0, 0.0, 0.1),
            accel_m_s2: Vec3::new(0.0, 0.0, GRAVITY_M_S2),
            mag_ut: Some(Vec3::new(25.0, 0.0, -40.0)),
        })
        .collect();

    let mut t1 = HeadTrackerProcessor::new(TrackerConfig::default())?;
    t1.calibrate_static(&cal_samples)?;
    let batch = t1.process_batch(&stream)?;

    let mut t2 = HeadTrackerProcessor::new(TrackerConfig::default())?;
    t2.calibrate_static(&cal_samples)?;
    for (idx, s) in stream.iter().enumerate() {
        let single = t2.update(s)?;
        assert_eq!(single, batch[idx]);
    }
    Ok(())
}
