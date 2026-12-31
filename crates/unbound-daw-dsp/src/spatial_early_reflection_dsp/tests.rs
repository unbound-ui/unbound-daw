use super::*;

fn default_dsp(
    sample_rate_hz: f64,
) -> Result<SpatialEarlyReflectionDsp, SpatialEarlyReflectionError> {
    let config = SpatialRoomConfig {
        sample_rate_hz,
        ..SpatialRoomConfig::default()
    };
    SpatialEarlyReflectionDsp::new(config)
}

#[test]
fn validates_config_and_returns_zh_errors() {
    let bad_sr = SpatialRoomConfig {
        sample_rate_hz: f64::NAN,
        ..SpatialRoomConfig::default()
    };
    let err = SpatialEarlyReflectionDsp::new(bad_sr);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("采样率"));
        assert_eq!(e.to_string(), e.message_zh());
    }

    let bad_room = SpatialRoomConfig {
        room: RoomGeometry {
            width_m: 1.0,
            depth_m: 8.0,
            height_m: 3.0,
        },
        ..SpatialRoomConfig::default()
    };
    let err = SpatialEarlyReflectionDsp::new(bad_room);
    assert!(matches!(
        err,
        Err(SpatialEarlyReflectionError::InvalidRoomDimension { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("房间尺寸"));
    }

    let bad_speed = SpatialRoomConfig {
        speed_of_sound_mps: 500.0,
        ..SpatialRoomConfig::default()
    };
    let err = SpatialEarlyReflectionDsp::new(bad_speed);
    assert!(matches!(
        err,
        Err(SpatialEarlyReflectionError::InvalidSpeedOfSound { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("声速"));
    }

    let bad_abs = SpatialRoomConfig {
        absorption: WallAbsorption::uniform(0.999),
        ..SpatialRoomConfig::default()
    };
    let err = SpatialEarlyReflectionDsp::new(bad_abs);
    assert!(matches!(
        err,
        Err(SpatialEarlyReflectionError::InvalidWallAbsorption { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("吸声系数"));
    }

    let bad_wet = SpatialRoomConfig {
        wet_mix: -0.1,
        ..SpatialRoomConfig::default()
    };
    let err = SpatialEarlyReflectionDsp::new(bad_wet);
    assert!(matches!(
        err,
        Err(SpatialEarlyReflectionError::InvalidWetMix { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("干湿比"));
    }

    let bad_late = SpatialRoomConfig {
        late_send_scale: 1.5,
        ..SpatialRoomConfig::default()
    };
    let err = SpatialEarlyReflectionDsp::new(bad_late);
    assert!(matches!(
        err,
        Err(SpatialEarlyReflectionError::InvalidLateSendScale { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("后期混响"));
    }
}

#[test]
fn channel_length_mismatch_returns_zh_error() -> Result<(), SpatialEarlyReflectionError> {
    let mut dsp = default_dsp(48_000.0)?;
    let mut left_f64 = [0.0_f64; 16];
    let mut right_f64 = [0.0_f64; 8];
    let err_f64 = dsp.process_block(&mut left_f64, &mut right_f64);
    assert!(matches!(
        err_f64,
        Err(SpatialEarlyReflectionError::ChannelLengthMismatch {
            left_len: 16,
            right_len: 8
        })
    ));
    if let Err(e) = err_f64 {
        assert!(e.message_zh().contains("缓冲长度不一致"));
    }

    let mut left_f32 = [0.0_f32; 4];
    let mut right_f32 = [0.0_f32; 6];
    let err_f32 = dsp.process_block_f32(&mut left_f32, &mut right_f32);
    assert!(matches!(
        err_f32,
        Err(SpatialEarlyReflectionError::ChannelLengthMismatch {
            left_len: 4,
            right_len: 6
        })
    ));
    Ok(())
}

#[test]
fn room_geometry_and_absorption_drive_taps_and_decay() -> Result<(), SpatialEarlyReflectionError> {
    let small_dead = SpatialRoomConfig {
        sample_rate_hz: 48_000.0,
        room: RoomGeometry {
            width_m: 3.5,
            depth_m: 4.5,
            height_m: 2.6,
        },
        absorption: WallAbsorption::uniform(0.75),
        ..SpatialRoomConfig::default()
    };
    let large_live = SpatialRoomConfig {
        sample_rate_hz: 48_000.0,
        room: RoomGeometry {
            width_m: 14.0,
            depth_m: 20.0,
            height_m: 8.0,
        },
        absorption: WallAbsorption::uniform(0.18),
        ..SpatialRoomConfig::default()
    };

    let dsp_small = SpatialEarlyReflectionDsp::new(small_dead)?;
    let dsp_large = SpatialEarlyReflectionDsp::new(large_live)?;

    assert!(dsp_large.decay_schedule().rt60_seconds > dsp_small.decay_schedule().rt60_seconds);
    assert!(dsp_large.decay_schedule().late_send_gain > dsp_small.decay_schedule().late_send_gain);
    assert!(
        dsp_small.decay_schedule().high_damping_ratio
            > dsp_large.decay_schedule().high_damping_ratio
    );
    assert!(dsp_large.taps()[0].delay_samples > dsp_small.taps()[0].delay_samples);
    assert!(dsp_large.taps()[0].gain_left.abs() > dsp_small.taps()[0].gain_left.abs());
    Ok(())
}

#[test]
fn impulse_response_hits_expected_tap_delays() -> Result<(), SpatialEarlyReflectionError> {
    let mut dsp = default_dsp(48_000.0)?;
    let taps = *dsp.taps();
    let max_delay = taps.iter().map(|t| t.delay_samples).max().unwrap_or(0);
    let len = max_delay + 64;
    let mut left = vec![0.0_f64; len];
    let mut right = vec![0.0_f64; len];
    left[0] = 1.0;
    right[0] = 1.0;

    let telemetry = dsp.process_block(&mut left, &mut right)?;
    assert_eq!(telemetry.processed_frames, len);
    assert_eq!(telemetry.active_tap_count, EARLY_REFLECTION_TAP_COUNT);
    assert!((left[0] - 1.0).abs() <= 1.0e-12);
    assert!((right[0] - 1.0).abs() <= 1.0e-12);

    let mut non_zero_reflections = 0_usize;
    for sample in &left[1..] {
        if sample.abs() > 1.0e-12 {
            non_zero_reflections += 1;
        }
    }
    assert!(non_zero_reflections >= 4);
    assert!(non_zero_reflections <= EARLY_REFLECTION_TAP_COUNT);

    for tap in &taps {
        assert!(left[tap.delay_samples].abs() > 1.0e-4);
        assert!(right[tap.delay_samples].abs() > 1.0e-4);
    }
    Ok(())
}

#[test]
fn sanitizes_nan_inf_and_denormals_in_f64_and_f32() -> Result<(), SpatialEarlyReflectionError> {
    let mut dsp = default_dsp(48_000.0)?;
    let mut left = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-30,
        -1.0e-25,
        -0.0,
        10.0,
        -10.0,
    ];
    let mut right = [
        f64::INFINITY,
        f64::NAN,
        -1.0e-28,
        0.5,
        f64::NEG_INFINITY,
        -0.0,
        8.0,
        -8.0,
    ];

    let telemetry = dsp.process_block(&mut left, &mut right)?;
    assert!(telemetry.sanitized_non_finite_count >= 6);
    assert!(telemetry.flushed_denormal_count >= 3);
    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() <= MAX_ABS_SAMPLE_F64);
        assert!(r.abs() <= MAX_ABS_SAMPLE_F64);
        assert!(!(l != 0.0 && l.abs() < DENORMAL_THRESHOLD_F64));
        assert!(!(r != 0.0 && r.abs() < DENORMAL_THRESHOLD_F64));
    }

    dsp.reset();
    let mut left_f32 = [f32::NAN, f32::INFINITY, 1.0e-30_f32, 0.25_f32];
    let mut right_f32 = [f32::NEG_INFINITY, f32::NAN, -1.0e-30_f32, -0.25_f32];
    let _tel32 = dsp.process_block_f32(&mut left_f32, &mut right_f32)?;
    for (&l, &r) in left_f32.iter().zip(right_f32.iter()) {
        assert!(l.is_finite());
        assert!(r.is_finite());
    }
    Ok(())
}

#[test]
fn multi_sample_rate_determinism_and_scaling() -> Result<(), SpatialEarlyReflectionError> {
    let rates = [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0];
    let mut base_fingerprint: Option<u64> = None;
    let mut delay_48k = 0_usize;
    let mut delay_96k = 0_usize;

    for rate in rates {
        let dsp_a = default_dsp(rate)?;
        let dsp_b = default_dsp(rate)?;
        assert_eq!(dsp_a.config_fingerprint(), dsp_b.config_fingerprint());
        assert_eq!(dsp_a.sample_rate_hz(), rate);

        let fp = dsp_a.config_fingerprint();
        match base_fingerprint {
            None => base_fingerprint = Some(fp),
            Some(expected) => assert_eq!(fp, expected),
        }

        if (rate - 48_000.0).abs() < 1.0 {
            delay_48k = dsp_a.taps()[0].delay_samples;
        }
        if (rate - 96_000.0).abs() < 1.0 {
            delay_96k = dsp_a.taps()[0].delay_samples;
        }
    }

    assert!(delay_96k > delay_48k);
    let ratio = delay_96k as f64 / delay_48k as f64;
    assert!((ratio - 2.0).abs() <= 0.02);
    Ok(())
}

#[test]
fn block_processing_matches_sample_by_sample() -> Result<(), SpatialEarlyReflectionError> {
    let total_frames = 2_048_usize;
    let mut src_l = vec![0.0_f64; total_frames];
    let mut src_r = vec![0.0_f64; total_frames];
    for i in 0..total_frames {
        let t = i as f64 / 48_000.0;
        src_l[i] = (t * 220.0 * std::f64::consts::TAU).sin() * 0.4;
        src_r[i] = (t * 330.0 * std::f64::consts::TAU).cos() * 0.35;
    }

    let mut dsp_single = default_dsp(48_000.0)?;
    let mut single_l = src_l.clone();
    let mut single_r = src_r.clone();
    for i in 0..total_frames {
        let (ol, or) = dsp_single.process_sample(single_l[i], single_r[i]);
        single_l[i] = ol;
        single_r[i] = or;
    }

    let mut dsp_chunked = default_dsp(48_000.0)?;
    let mut chunk_l = src_l;
    let mut chunk_r = src_r;
    let block_size = 128_usize;
    let mut pos = 0_usize;
    while pos < total_frames {
        let end = (pos + block_size).min(total_frames);
        dsp_chunked.process_block(&mut chunk_l[pos..end], &mut chunk_r[pos..end])?;
        pos = end;
    }

    let mut max_err = 0.0_f64;
    for i in 0..total_frames {
        let err_l = (single_l[i] - chunk_l[i]).abs();
        let err_r = (single_r[i] - chunk_r[i]).abs();
        if err_l > max_err {
            max_err = err_l;
        }
        if err_r > max_err {
            max_err = err_r;
        }
    }
    assert!(max_err <= 1.0e-12);
    Ok(())
}

#[test]
fn distance_mode_and_budget_degrade_work() -> Result<(), SpatialEarlyReflectionError> {
    let mut dsp = default_dsp(96_000.0)?;
    dsp.set_distance_mode(BinauralDistanceMode::Off);
    assert_eq!(dsp.decay_schedule().late_send_gain, 0.0);
    let mut dry_l = vec![0.0_f64; 4_096];
    let mut dry_r = vec![0.0_f64; 4_096];
    dry_l[0] = 0.8;
    dry_r[0] = -0.6;
    dsp.process_block(&mut dry_l, &mut dry_r)?;
    assert!((dry_l[0] - 0.8).abs() <= 1.0e-12);
    for &sample in &dry_l[1..] {
        assert_eq!(sample, 0.0);
    }

    dsp.reset();
    dsp.set_distance_mode(BinauralDistanceMode::Near);
    let near_late = dsp.decay_schedule().late_send_gain;
    dsp.set_distance_mode(BinauralDistanceMode::Far);
    let far_late = dsp.decay_schedule().late_send_gain;
    assert!(far_late > near_late);

    let budget_96_64 = COMMERCIAL_EARLY_REFLECTION_BUDGETS[3];
    assert_eq!(budget_96_64.sample_rate_hz, 96_000);
    assert_eq!(budget_96_64.block_frames, 64);

    assert_eq!(dsp.quality_mode(), EarlyReflectionQuality::FullSixWall);
    let stayed = dsp.apply_budget_degrade(40, budget_96_64.early_reflection_micros);
    assert_eq!(stayed, EarlyReflectionQuality::FullSixWall);
    let degraded = dsp.apply_budget_degrade(45, budget_96_64.early_reflection_micros);
    assert_eq!(degraded, EarlyReflectionQuality::ReducedBilateral);

    dsp.reset();
    let mut l_deg = vec![0.0_f64; 4_096];
    let mut r_deg = vec![0.0_f64; 4_096];
    l_deg[0] = 1.0;
    r_deg[0] = 1.0;
    let tel = dsp.process_block(&mut l_deg, &mut r_deg)?;
    assert_eq!(tel.active_tap_count, 2);
    assert_eq!(tel.quality_mode, EarlyReflectionQuality::ReducedBilateral);
    Ok(())
}

#[test]
fn reset_and_update_config_are_repeatable() -> Result<(), SpatialEarlyReflectionError> {
    let mut dsp = default_dsp(48_000.0)?;
    let mut run1_l = vec![0.0_f64; 2_048];
    let mut run1_r = vec![0.0_f64; 2_048];
    run1_l[0] = 0.75;
    run1_r[0] = 0.5;
    dsp.process_block(&mut run1_l, &mut run1_r)?;

    dsp.reset();
    let mut run2_l = vec![0.0_f64; 2_048];
    let mut run2_r = vec![0.0_f64; 2_048];
    run2_l[0] = 0.75;
    run2_r[0] = 0.5;
    dsp.process_block(&mut run2_l, &mut run2_r)?;
    assert_eq!(run1_l, run2_l);
    assert_eq!(run1_r, run2_r);

    let updated = SpatialRoomConfig {
        sample_rate_hz: 48_000.0,
        room: RoomGeometry {
            width_m: 10.0,
            depth_m: 12.0,
            height_m: 4.5,
        },
        ..SpatialRoomConfig::default()
    };
    let old_fp = dsp.config_fingerprint();
    dsp.update_config(updated)?;
    assert_ne!(old_fp, dsp.config_fingerprint());
    assert_eq!(dsp.config().room.width_m, 10.0);
    Ok(())
}
