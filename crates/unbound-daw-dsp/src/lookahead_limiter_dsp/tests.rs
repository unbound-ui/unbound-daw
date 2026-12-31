use super::*;

#[test]
fn config_validation_reports_chinese_errors() {
    let base = LimiterConfig::default();
    assert_eq!(base.validate(), Ok(()));

    let bad_sr = LimiterConfig {
        sample_rate_hz: 1_000.0_f32,
        ..base
    };
    assert_eq!(bad_sr.validate(), Err(LimiterError::InvalidSampleRate));
    assert!(LimiterError::InvalidSampleRate.as_str().contains("采样率"));

    let bad_ceil = LimiterConfig {
        ceiling_db: 1.0_f32,
        ..base
    };
    assert_eq!(bad_ceil.validate(), Err(LimiterError::InvalidCeilingDb));
    assert!(LimiterError::InvalidCeilingDb.as_str().contains("天花板"));

    let bad_drive = LimiterConfig {
        drive_db: 40.0_f32,
        ..base
    };
    assert_eq!(bad_drive.validate(), Err(LimiterError::InvalidDriveDb));

    let bad_rel = LimiterConfig {
        release_ms: 0.2_f32,
        ..base
    };
    assert_eq!(bad_rel.validate(), Err(LimiterError::InvalidReleaseMs));

    let bad_la = LimiterConfig {
        lookahead_samples: 0,
        ..base
    };
    assert_eq!(
        bad_la.validate(),
        Err(LimiterError::InvalidLookaheadSamples)
    );

    let bad_la_hi = LimiterConfig {
        lookahead_samples: 1024,
        ..base
    };
    assert_eq!(
        bad_la_hi.validate(),
        Err(LimiterError::InvalidLookaheadSamples)
    );

    let bad_link = LimiterConfig {
        stereo_link: 1.5_f32,
        ..base
    };
    assert_eq!(bad_link.validate(), Err(LimiterError::InvalidStereoLink));

    let mut limiter = match LookaheadLimiter::new(base) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };
    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 3];
    assert_eq!(
        limiter.process_stereo_in_place(&mut left, &mut right),
        Err(LimiterError::BufferLengthMismatch)
    );
}

#[test]
fn brickwall_ceiling_never_exceeded_on_transient_burst() {
    let config = LimiterConfig {
        sample_rate_hz: 48_000.0_f32,
        ceiling_db: -3.0_f32,
        drive_db: 6.0_f32,
        release_ms: 40.0_f32,
        lookahead_samples: 64,
        stereo_link: 1.0_f32,
        detection_mode: PeakDetectionMode::TruePeak4xFir,
    };
    let ceiling_lin = db_to_linear(-3.0_f32);
    let mut limiter = match LookaheadLimiter::new(config) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let mut max_out = 0.0_f32;
    let mut i = 0;
    while i < 512 {
        let sample = if i == 100 || i == 101 {
            2.5_f32
        } else if i % 16 == 0 {
            1.4_f32
        } else {
            -0.8_f32
        };
        let (out_l, out_r) = limiter.process_frame(sample, -sample);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        let p = out_l.abs().max(out_r.abs());
        if p > max_out {
            max_out = p;
        }
        i += 1;
    }

    assert!(max_out <= ceiling_lin + 1.0e-5_f32);
    assert!(limiter.meter().limited_samples > 0);
    assert!(limiter.meter().max_gain_reduction_db > 6.0_f32);
}

#[test]
fn stereo_link_matches_expected_coupling() {
    let linked_cfg = LimiterConfig {
        ceiling_db: -6.0_f32,
        release_ms: 80.0_f32,
        lookahead_samples: 16,
        stereo_link: 1.0_f32,
        detection_mode: PeakDetectionMode::SamplePeak,
        ..LimiterConfig::default()
    };
    let unlinked_cfg = LimiterConfig {
        stereo_link: 0.0_f32,
        ..linked_cfg
    };

    let mut linked = match LookaheadLimiter::new(linked_cfg) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };
    let mut unlinked = match LookaheadLimiter::new(unlinked_cfg) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let mut max_linked_r = 0.0_f32;
    let mut max_unlinked_r = 0.0_f32;
    let mut i = 0;
    while i < 64 {
        let in_l = if i == 10 { 2.0_f32 } else { 0.0_f32 };
        let in_r = if i == 10 { 0.25_f32 } else { 0.0_f32 };
        let (_, lr) = linked.process_frame(in_l, in_r);
        let (_, ur) = unlinked.process_frame(in_l, in_r);
        if lr.abs() > max_linked_r {
            max_linked_r = lr.abs();
        }
        if ur.abs() > max_unlinked_r {
            max_unlinked_r = ur.abs();
        }
        i += 1;
    }

    assert!(max_linked_r < max_unlinked_r * 0.5_f32);
    assert!((max_unlinked_r - 0.25_f32).abs() < 1.0e-3_f32);
}

#[test]
fn smooth_release_recovers_monotonically_after_peak() {
    let config = LimiterConfig {
        sample_rate_hz: 48_000.0_f32,
        ceiling_db: -6.0_f32,
        drive_db: 0.0_f32,
        release_ms: 20.0_f32,
        lookahead_samples: 8,
        stereo_link: 1.0_f32,
        detection_mode: PeakDetectionMode::SamplePeak,
    };
    let mut limiter = match LookaheadLimiter::new(config) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let mut i = 0;
    while i < 16 {
        let x = if i == 4 { 2.0_f32 } else { 0.0_f32 };
        let _ = limiter.process_frame(x, x);
        i += 1;
    }

    let mut prev_gain = limiter.meter().current_gain_linear;
    assert!(prev_gain < 0.9_f32);

    let mut j = 0;
    while j < 400 {
        let _ = limiter.process_frame(0.0_f32, 0.0_f32);
        let g = limiter.meter().current_gain_linear;
        assert!(g >= prev_gain - 1.0e-6_f32);
        assert!(g <= 1.0_f32);
        prev_gain = g;
        j += 1;
    }
    assert!(prev_gain > 0.5_f32);
}

#[test]
fn true_peak_estimation_detects_intersample_overshoot() {
    let tp = estimate_true_peak_4x_cubic(-0.8_f32, 0.95_f32, 0.95_f32, -0.8_f32);
    assert!(tp > 1.0_f32);

    let headroom = estimate_headroom_db(tp, db_to_linear(-1.0_f32));
    assert!(headroom < -1.0_f32);
}

#[test]
fn non_finite_and_subnormal_samples_are_sanitized() {
    let mut limiter = match LookaheadLimiter::new(LimiterConfig {
        lookahead_samples: 4,
        ..LimiterConfig::default()
    }) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let inputs = [
        (f32::NAN, 0.1_f32),
        (f32::INFINITY, f32::NEG_INFINITY),
        (1.0e-40_f32, -1.0e-40_f32),
        (0.0_f32, 0.0_f32),
        (0.0_f32, 0.0_f32),
        (0.0_f32, 0.0_f32),
        (0.0_f32, 0.0_f32),
        (0.0_f32, 0.0_f32),
    ];

    for (l, r) in inputs {
        let (out_l, out_r) = limiter.process_frame(l, r);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        assert!(!out_l.is_subnormal());
        assert!(!out_r.is_subnormal());
    }
    assert!(limiter.meter().sanitized_non_finite_samples >= 3);
}

#[test]
fn db_linear_roundtrip_is_accurate() {
    let levels = [-24.0_f32, -12.0_f32, -6.0_f32, -1.0_f32, 0.0_f32];
    for db in levels {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.05_f32);
    }
    assert_eq!(db_to_linear(f32::NAN), 0.0_f32);
    assert_eq!(db_to_linear(f32::INFINITY), 0.0_f32);
}

#[test]
fn latency_matches_lookahead_and_reset_clears_state() {
    let mut limiter = match LookaheadLimiter::new(LimiterConfig {
        lookahead_samples: 8,
        ceiling_db: 0.0_f32,
        detection_mode: PeakDetectionMode::SamplePeak,
        ..LimiterConfig::default()
    }) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };
    assert_eq!(limiter.latency_samples(), 8);

    let (first_l, _) = limiter.process_frame(0.5_f32, 0.5_f32);
    assert_eq!(first_l, 0.0_f32);

    let mut i = 0;
    let mut seen = 0.0_f32;
    while i < 8 {
        let (out_l, _) = limiter.process_frame(0.0_f32, 0.0_f32);
        if out_l.abs() > seen {
            seen = out_l.abs();
        }
        i += 1;
    }
    assert!((seen - 0.5_f32).abs() < 1.0e-5_f32);

    limiter.reset();
    assert_eq!(limiter.meter(), LimiterMeter::default());
    let (after_reset_l, after_reset_r) = limiter.process_frame(0.0_f32, 0.0_f32);
    assert_eq!(after_reset_l, 0.0_f32);
    assert_eq!(after_reset_r, 0.0_f32);
}
