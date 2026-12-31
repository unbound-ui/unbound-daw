use super::*;

#[test]
fn constants_and_error_messages_are_zh() {
    assert_eq!(MAX_ATMOS_TOTAL_CHANNELS, 128);
    assert_eq!(MAX_SPEAKER_CHANNELS, 16);
    assert_eq!(MAX_SPATIAL_OBJECTS, 16);
    assert_eq!(MAX_TRAJECTORY_POINTS, 16);
    assert_eq!(ITD_DELAY_CAPACITY, 256);

    let errors = [
        SpatialObjectBinauralError::InvalidSampleRate { value: 0.0 },
        SpatialObjectBinauralError::InvalidHeadRadius { value: 0.01 },
        SpatialObjectBinauralError::InvalidSpeedOfSound { value: 100.0 },
        SpatialObjectBinauralError::InvalidSmoothingTauMs { value: 0.0 },
        SpatialObjectBinauralError::InvalidAzimuthDeg { value: 200.0 },
        SpatialObjectBinauralError::InvalidElevationDeg { value: 120.0 },
        SpatialObjectBinauralError::InvalidDistanceM { value: 0.1 },
        SpatialObjectBinauralError::InvalidCartesianCoord {
            axis: "x",
            value: 2.0,
        },
        SpatialObjectBinauralError::InvalidSpread { value: 1.5 },
        SpatialObjectBinauralError::InvalidGain { value: 5.0 },
        SpatialObjectBinauralError::InvalidTrajectoryCount { count: 0 },
        SpatialObjectBinauralError::NonMonotonicTrajectoryTime {
            index: 1,
            value: 0.1,
        },
        SpatialObjectBinauralError::ObjectSlotOutOfRange {
            slot: 20,
            max_slots: MAX_SPATIAL_OBJECTS,
        },
        SpatialObjectBinauralError::BufferLengthMismatch {
            left_len: 4,
            right_len: 8,
        },
    ];
    for err in &errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn coordinate_roundtrip_and_zero_normalization() {
    let front = SphericalCoord::new(-0.0, -0.0, 1.0);
    let validated = match front.validate() {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(validated.azimuth_deg.to_bits(), 0.0_f64.to_bits());
    assert_eq!(validated.elevation_deg.to_bits(), 0.0_f64.to_bits());

    let cases = [
        SphericalCoord::new(0.0, 0.0, 1.0),
        SphericalCoord::new(45.0, 15.0, 2.5),
        SphericalCoord::new(-90.0, 30.0, 4.0),
        SphericalCoord::new(135.0, -20.0, 1.5),
        SphericalCoord::new(-160.0, 0.0, 8.0),
    ];
    for c in cases {
        let cart = c.to_cartesian();
        assert!(cart.validate().is_ok());
        let back = cart.to_spherical(c.distance_m);
        assert!((back.azimuth_deg - c.azimuth_deg).abs() < 1e-6);
        assert!((back.elevation_deg - c.elevation_deg).abs() < 1e-6);
        assert!((back.distance_m - c.distance_m).abs() < 1e-9);
    }

    assert!(
        CartesianCoord {
            x: 1.5,
            y: 0.0,
            z: 0.0
        }
        .validate()
        .is_err()
    );
    assert!(
        CartesianCoord {
            x: 0.0,
            y: f64::NAN,
            z: 0.0
        }
        .validate()
        .is_err()
    );
    assert!(
        CartesianCoord {
            x: 0.0,
            y: 0.0,
            z: -1.1
        }
        .validate()
        .is_err()
    );
    assert!(SphericalCoord::new(181.0, 0.0, 1.0).validate().is_err());
    assert!(SphericalCoord::new(0.0, -91.0, 1.0).validate().is_err());
    assert!(SphericalCoord::new(0.0, 0.0, 0.1).validate().is_err());
    assert_eq!(CartesianCoord::default().y, 1.0);
}

#[test]
fn itd_ild_polarity_and_symmetry() {
    let config = BinauralParamsConfig::default();
    assert!(config.validate().is_ok());
    let sr = 48_000.0;

    let center = compute_binaural_cues(
        SphericalCoord::new(0.0, 0.0, 1.0),
        0.0,
        1.0,
        BinauralDistanceMode::Near,
        sr,
        &config,
    );
    assert!((center.itd_seconds).abs() < 1e-12);
    assert!((center.delay_samples_l - center.delay_samples_r).abs() < 1e-12);
    assert!((center.gain_l - center.gain_r).abs() < 1e-12);

    let right = compute_binaural_cues(
        SphericalCoord::new(60.0, 0.0, 1.0),
        0.0,
        1.0,
        BinauralDistanceMode::Near,
        sr,
        &config,
    );
    assert!(right.itd_seconds > 0.0);
    assert!(right.delay_samples_l > right.delay_samples_r);
    assert!(right.gain_r > right.gain_l);

    let left = compute_binaural_cues(
        SphericalCoord::new(-60.0, 0.0, 1.0),
        0.0,
        1.0,
        BinauralDistanceMode::Near,
        sr,
        &config,
    );
    assert!((left.itd_seconds + right.itd_seconds).abs() < 1e-12);
    assert!((left.delay_samples_r - right.delay_samples_l).abs() < 1e-12);
    assert!((left.gain_l - right.gain_r).abs() < 1e-12);

    assert!(
        BinauralDistanceMode::Off.crossfeed_blend() > BinauralDistanceMode::Near.crossfeed_blend()
    );
    assert!(
        BinauralDistanceMode::Far.air_damping_coeff()
            > BinauralDistanceMode::Mid.air_damping_coeff()
    );
}

#[test]
fn trajectory_interpolation_and_wraparound() {
    let kf = [
        TrajectoryKeyframe {
            time_norm: 0.0,
            coord: SphericalCoord::new(170.0, 0.0, 1.0),
            spread: 0.0,
            gain_linear: 1.0,
        },
        TrajectoryKeyframe {
            time_norm: 1.0,
            coord: SphericalCoord::new(-170.0, 20.0, 3.0),
            spread: 0.4,
            gain_linear: 0.5,
        },
    ];
    let traj = match SpatialTrajectory::from_slice(&kf) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(traj.len(), 2);
    assert!(!traj.is_empty());

    let mid = traj.sample_at(0.5);
    assert!(mid.coord.azimuth_deg.abs() > 179.9);
    assert!((mid.coord.elevation_deg - 10.0).abs() < 1e-9);
    assert!((mid.coord.distance_m - 2.0).abs() < 1e-9);
    assert!((mid.spread - 0.2).abs() < 1e-9);
    assert!((mid.gain_linear - 0.75).abs() < 1e-9);

    let single = SpatialTrajectory::default();
    assert_eq!(single.len(), 1);
    assert_eq!(single.sample_at(0.5).coord.azimuth_deg, 0.0);

    assert!(SpatialTrajectory::from_slice(&[]).is_err());
    let non_mono = [
        TrajectoryKeyframe {
            time_norm: 0.6,
            coord: SphericalCoord::default(),
            spread: 0.0,
            gain_linear: 1.0,
        },
        TrajectoryKeyframe {
            time_norm: 0.4,
            coord: SphericalCoord::default(),
            spread: 0.0,
            gain_linear: 1.0,
        },
    ];
    assert!(SpatialTrajectory::from_slice(&non_mono).is_err());
}

#[test]
fn nan_inf_denormal_sanitization_and_recovery() {
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f64::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(1e-25), 0.0);
    assert_eq!(sanitize_sample(-0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(sanitize_f32_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_f32_sample(1e-25_f32), 0.0);

    let mut voice = match SpatialObjectBinauralVoice::new(48_000.0, BinauralParamsConfig::default())
    {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let dirty = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e-30,
        -1e-30,
        0.5,
        -0.5,
        0.0,
    ];
    for x in dirty {
        let (l, r) = voice.process_sample(x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() <= 8.0);
        assert!(r.abs() <= 8.0);
    }
    voice.reset();
    let (sl, sr) = voice.process_sample(0.0);
    assert_eq!(sl, 0.0);
    assert_eq!(sr, 0.0);
}

#[test]
fn multi_sample_rate_determinism_and_smoothing() {
    let sample_rates = [44_100.0, 48_000.0, 96_000.0];
    for sr in sample_rates {
        let mut v1 = match SpatialObjectBinauralVoice::new(sr, BinauralParamsConfig::default()) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut v2 = match SpatialObjectBinauralVoice::new(sr, BinauralParamsConfig::default()) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        v1.set_mode(BinauralDistanceMode::Mid);
        v2.set_mode(BinauralDistanceMode::Mid);
        assert!(
            v1.set_target(SphericalCoord::new(45.0, 10.0, 1.5), 0.1, 0.9)
                .is_ok()
        );
        assert!(
            v2.set_target(SphericalCoord::new(45.0, 10.0, 1.5), 0.1, 0.9)
                .is_ok()
        );

        let input: [f32; 64] = core::array::from_fn(|i| ((i as f32) * 0.2).sin() * 0.5);
        let mut out_l1 = [0.0_f32; 64];
        let mut out_r1 = [0.0_f32; 64];
        let mut out_l2 = [0.0_f32; 64];
        let mut out_r2 = [0.0_f32; 64];

        assert!(
            v1.process_block_f32(&input, &mut out_l1, &mut out_r1)
                .is_ok()
        );
        assert!(
            v2.process_block_f32(&input, &mut out_l2, &mut out_r2)
                .is_ok()
        );

        for i in 0..64 {
            assert_eq!(out_l1[i].to_bits(), out_l2[i].to_bits());
            assert_eq!(out_r1[i].to_bits(), out_r2[i].to_bits());
            assert!(out_l1[i].is_finite());
            assert!(out_r1[i].is_finite());
        }

        let (dl, dr) = v1.current_delays();
        assert!(dl > dr);
        let (gl, gr) = v1.current_gains();
        assert!(gr > gl);
        assert!(v1.target_cues().itd_seconds > 0.0);

        assert!(v1.set_sample_rate(48_000.0).is_ok());
        v1.set_muted(true);
        let (ml, mr) = v1.process_sample(0.8);
        assert!(ml.is_finite());
        assert!(mr.is_finite());
    }
}

#[test]
fn trajectory_block_and_object_pool_sum() {
    let mut voice = match SpatialObjectBinauralVoice::new(48_000.0, BinauralParamsConfig::default())
    {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let traj = match SpatialTrajectory::from_slice(&[
        TrajectoryKeyframe {
            time_norm: 0.0,
            coord: SphericalCoord::new(-60.0, 0.0, 1.0),
            spread: 0.0,
            gain_linear: 1.0,
        },
        TrajectoryKeyframe {
            time_norm: 1.0,
            coord: SphericalCoord::new(60.0, 0.0, 1.0),
            spread: 0.0,
            gain_linear: 1.0,
        },
    ]) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.25_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    assert!(
        voice
            .process_trajectory_block_f32(&traj, 0.0, 1.0, &input, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));

    let mut mismatch_r = [0.0_f32; 64];
    assert!(
        voice
            .process_block_f32(&input, &mut out_l, &mut mismatch_r)
            .is_err()
    );

    let mut pool = match SpatialObjectBinauralPool::new(48_000.0, BinauralParamsConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(pool.set_voice_active(0, true).is_ok());
    assert!(pool.set_voice_active(1, true).is_ok());
    assert!(pool.set_voice_active(MAX_SPATIAL_OBJECTS, true).is_err());
    if let Ok(v0) = pool.voice_mut(0) {
        assert!(
            v0.set_target(SphericalCoord::new(-45.0, 0.0, 1.0), 0.0, 0.5)
                .is_ok()
        );
        v0.snap_smoothers();
    }
    if let Ok(v1) = pool.voice_mut(1) {
        assert!(
            v1.set_target(SphericalCoord::new(45.0, 0.0, 1.0), 0.0, 0.5)
                .is_ok()
        );
        v1.snap_smoothers();
    }
    let src0 = [0.3_f32; 32];
    let src1 = [0.3_f32; 32];
    let mut sum_l = [0.0_f32; 32];
    let mut sum_r = [0.0_f32; 32];
    assert!(
        pool.process_sum_block_f32(&[&src0, &src1], &mut sum_l, &mut sum_r)
            .is_ok()
    );
    assert!(sum_l[31].abs() > 0.01);
    assert!((sum_l[31] - sum_r[31]).abs() < 1e-5);
    pool.reset_all();
    assert!(pool.voice_mut(MAX_SPATIAL_OBJECTS).is_err());
}

#[test]
fn invalid_config_and_parameters_rejected() {
    assert!(validate_sample_rate(1_000.0).is_err());
    assert!(validate_sample_rate(f64::NAN).is_err());
    assert!(
        BinauralParamsConfig {
            head_radius_m: 0.01,
            ..BinauralParamsConfig::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        BinauralParamsConfig {
            speed_of_sound_mps: 100.0,
            ..BinauralParamsConfig::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        BinauralParamsConfig {
            smoothing_tau_ms: 0.01,
            ..BinauralParamsConfig::default()
        }
        .validate()
        .is_err()
    );
    match SpatialObjectBinauralVoice::new(48_000.0, BinauralParamsConfig::default()) {
        Ok(mut v) => assert!(v.set_target(SphericalCoord::default(), 2.0, 1.0).is_err()),
        Err(_) => assert!(false),
    }
}
