use super::{
    PolyphaseFirDetector4x, TruePeakLimiterConfig, TruePeakLimiterError, TruePeakOversampleLimiter,
    db_to_linear, linear_to_db, sanitize_sample,
};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = TruePeakLimiterConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(TruePeakLimiterError::InvalidSampleRate));
    assert!(!TruePeakLimiterError::InvalidSampleRate.as_str().is_empty());

    cfg = TruePeakLimiterConfig::default();
    cfg.lookahead_samples = 0;
    assert_eq!(
        cfg.validate(),
        Err(TruePeakLimiterError::InvalidLookaheadSamples)
    );

    cfg = TruePeakLimiterConfig::default();
    cfg.ceiling_dbtp = 2.0;
    assert_eq!(
        cfg.validate(),
        Err(TruePeakLimiterError::InvalidCeilingDbtp)
    );

    cfg = TruePeakLimiterConfig::default();
    cfg.drive_db = 40.0;
    assert_eq!(cfg.validate(), Err(TruePeakLimiterError::InvalidDriveDb));

    cfg = TruePeakLimiterConfig::default();
    cfg.attack_ms = 0.01;
    assert_eq!(cfg.validate(), Err(TruePeakLimiterError::InvalidAttackMs));

    cfg = TruePeakLimiterConfig::default();
    cfg.release_ms = 5_000.0;
    assert_eq!(cfg.validate(), Err(TruePeakLimiterError::InvalidReleaseMs));

    cfg = TruePeakLimiterConfig::default();
    cfg.stereo_link = 1.5;
    assert_eq!(cfg.validate(), Err(TruePeakLimiterError::InvalidStereoLink));
}

#[test]
fn db_and_linear_roundtrip_accuracy() {
    let cases = [-24.0_f32, -12.0, -6.0, -1.0, 0.0, 6.0, 12.0];
    let mut i = 0;
    while i < cases.len() {
        let db = cases[i];
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.02);
        i += 1;
    }
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-5);
}

#[test]
fn detector_catches_inter_sample_peak_fs_over_4() {
    let mut detector = PolyphaseFirDetector4x::new();
    let pattern = [0.707_106_8_f32, -0.707_106_8, -0.707_106_8, 0.707_106_8];
    let mut max_isp = 0.0_f32;
    let mut n = 0;
    while n < 64 {
        let s = pattern[n % 4];
        let peak = detector.push_and_detect(s);
        if peak > max_isp {
            max_isp = peak;
        }
        n += 1;
    }
    assert!(max_isp > 0.98);
    assert!(max_isp < 1.05);
}

#[test]
fn brickwall_ceiling_and_stereo_link_hold() {
    let cfg = TruePeakLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -1.0,
        drive_db: 6.0,
        lookahead_samples: 32,
        attack_ms: 0.5,
        release_ms: 20.0,
        stereo_link: 1.0,
    };
    let mut limiter = match TruePeakOversampleLimiter::new(cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ceiling_lin = db_to_linear(-1.0);
    assert_eq!(limiter.latency_samples(), 32);

    let mut max_out = 0.0_f32;
    let mut i = 0;
    while i < 256 {
        let (out_l, out_r) = limiter.process_frame(0.9, 0.2);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        if out_l.abs() > max_out {
            max_out = out_l.abs();
        }
        if out_r.abs() > max_out {
            max_out = out_r.abs();
        }
        i += 1;
    }
    assert!(max_out <= ceiling_lin + 1.0e-5);
    let m = limiter.metrics();
    assert!((m.last_gain_l - m.last_gain_r).abs() < 1.0e-5);
    assert!(m.max_gain_reduction_db > 5.0);
}

#[test]
fn unlinked_stereo_preserves_quiet_channel() {
    let cfg = TruePeakLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -1.0,
        drive_db: 0.0,
        lookahead_samples: 16,
        attack_ms: 0.5,
        release_ms: 10.0,
        stereo_link: 0.0,
    };
    let mut limiter = match TruePeakOversampleLimiter::new(cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < 128 {
        let _ = limiter.process_frame(1.5, 0.1);
        i += 1;
    }
    let m = limiter.metrics();
    assert!(m.last_gain_l < 0.7);
    assert!(m.last_gain_r > 0.99);
}

#[test]
fn nan_inf_and_denormal_protection_and_reset() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-35), 0.0);

    let cfg = TruePeakLimiterConfig::default();
    let mut limiter = match TruePeakOversampleLimiter::new(cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let bad_inputs = [
        (f32::NAN, 0.5),
        (f32::INFINITY, f32::NEG_INFINITY),
        (1.0e-38, -1.0e-38),
        (3.5, -3.5),
    ];
    let mut i = 0;
    while i < 128 {
        let (l, r) = bad_inputs[i % bad_inputs.len()];
        let (out_l, out_r) = limiter.process_frame(l, r);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        i += 1;
    }
    assert!(limiter.is_valid_finite_state());

    limiter.reset();
    let m = limiter.metrics();
    assert_eq!(m.clamp_events, 0);
    assert_eq!(m.max_gain_reduction_db, 0.0);
    assert_eq!(m.last_gain_l, 1.0);
    assert_eq!(m.last_gain_r, 1.0);
}

#[test]
fn buffer_apis_and_length_mismatch_error() {
    let cfg = TruePeakLimiterConfig {
        lookahead_samples: 8,
        ..TruePeakLimiterConfig::default()
    };
    let mut limiter = match TruePeakOversampleLimiter::new(cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = [0.5_f32; 4];
    let mut right = [0.5_f32; 3];
    assert_eq!(
        limiter.process_stereo_buffer(&mut left, &mut right),
        Err(TruePeakLimiterError::BufferLengthMismatch)
    );

    let mut odd = [0.5_f32; 5];
    assert_eq!(
        limiter.process_interleaved_stereo(&mut odd),
        Err(TruePeakLimiterError::BufferLengthMismatch)
    );

    let mut even = [0.2_f32; 8];
    assert_eq!(limiter.process_interleaved_stereo(&mut even), Ok(()));
    assert!(limiter.is_valid_finite_state());
}

#[test]
fn lookahead_latency_exact_delay_on_impulse() {
    let cfg = TruePeakLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: 0.0,
        drive_db: 0.0,
        lookahead_samples: 12,
        attack_ms: 0.5,
        release_ms: 10.0,
        stereo_link: 1.0,
    };
    let mut limiter = match TruePeakOversampleLimiter::new(cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut peak_index = 0usize;
    let mut peak_val = 0.0_f32;
    let mut i = 0usize;
    while i < 32 {
        let sample = if i == 0 { 0.5 } else { 0.0 };
        let (out_l, _) = limiter.process_frame(sample, sample);
        if out_l.abs() > peak_val {
            peak_val = out_l.abs();
            peak_index = i;
        }
        i += 1;
    }
    assert_eq!(peak_index, 12);
    assert!((peak_val - 0.5).abs() < 1.0e-5);
}
