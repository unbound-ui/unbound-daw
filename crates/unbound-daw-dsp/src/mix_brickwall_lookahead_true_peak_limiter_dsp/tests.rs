use super::{
    BrickwallLookaheadTruePeakLimiter, LimiterConfig, LimiterError, ReleaseHoldEnvelope,
    SlidingMaxDeque, db_to_linear, linear_to_db,
};

#[test]
fn test_math_db_roundtrip() {
    let levels = [-60.0_f32, -24.0, -12.0, -6.0, -1.0, 0.0, 6.0, 12.0];
    for db in levels {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.01);
    }
}

#[test]
fn test_config_validation_chinese_errors() {
    let mut cfg = LimiterConfig::default();
    cfg.sample_rate_hz = 1000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(LimiterError::InvalidSampleRate));
    assert!(
        LimiterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = LimiterConfig::default();
    cfg.ceiling_db = 1.5;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidCeilingDb));

    cfg = LimiterConfig::default();
    cfg.drive_db = 30.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidDriveDb));

    cfg = LimiterConfig::default();
    cfg.lookahead_ms = 20.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidLookaheadMs));

    cfg = LimiterConfig::default();
    cfg.sample_rate_hz = 192000.0;
    cfg.lookahead_ms = 5.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::LookaheadTooLong));

    cfg = LimiterConfig::default();
    cfg.hold_ms = -1.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidHoldMs));

    cfg = LimiterConfig::default();
    cfg.release_ms = 0.2;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidReleaseMs));

    cfg = LimiterConfig::default();
    cfg.stereo_link = 1.2;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidStereoLink));

    cfg = LimiterConfig::default();
    cfg.soft_knee_db = 15.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidSoftKneeDb));
}

#[test]
fn test_sliding_max_deque_monotonic_and_expiry() {
    let mut deque = SlidingMaxDeque::new();
    let inputs = [0.2_f32, 0.9, 0.4, 0.3, 0.1, 0.5, 0.6];
    let expected = [0.2_f32, 0.9, 0.9, 0.9, 0.4, 0.5, 0.6];
    let mut idx = 0usize;
    while idx < inputs.len() {
        let got = deque.push_and_max(idx as u64, inputs[idx], 3);
        assert!((got - expected[idx]).abs() < 1.0e-6);
        assert!(deque.len() <= 3);
        idx += 1;
    }
    deque.reset();
    assert!(deque.is_empty());
}

#[test]
fn test_release_hold_envelope_stages() {
    let mut env = ReleaseHoldEnvelope::new();
    assert!((env.step(0.5, 3, 0.5) - 0.5).abs() < 1.0e-6);
    assert!(env.is_holding());
    assert!((env.step(1.0, 3, 0.5) - 0.5).abs() < 1.0e-6);
    assert!((env.step(1.0, 3, 0.5) - 0.5).abs() < 1.0e-6);
    assert!((env.step(1.0, 3, 0.5) - 0.5).abs() < 1.0e-6);
    assert!(!env.is_holding());
    let rel1 = env.step(1.0, 3, 0.5);
    assert!(rel1 > 0.5 && rel1 < 1.0);
    let rel2 = env.step(1.0, 3, 0.5);
    assert!(rel2 > rel1 && rel2 < 1.0);
}

#[test]
fn test_brickwall_ceiling_enforced_with_lookahead() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48000.0,
        ceiling_db: -1.0,
        drive_db: 6.0,
        lookahead_ms: 1.0,
        hold_ms: 5.0,
        release_ms: 50.0,
        stereo_link: 1.0,
        soft_knee_db: 0.0,
        true_peak_4x: true,
        hard_clip_safety: true,
    };
    let ceil_lin = db_to_linear(cfg.ceiling_db);
    let limiter_res = BrickwallLookaheadTruePeakLimiter::new(cfg);
    assert!(limiter_res.is_ok());
    let mut limiter = match limiter_res {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(limiter.latency_samples(), 48);

    let mut max_out = 0.0_f32;
    let mut i = 0usize;
    while i < 2000 {
        let phase = (i as f32) * 0.13;
        let l = (phase.sin()) * 1.4;
        let r = ((phase * 1.5).cos()) * 1.2;
        let out = match limiter.process_sample(l, r) {
            Ok(v) => v,
            Err(_) => return,
        };
        let al = out.frame.left.abs();
        let ar = out.frame.right.abs();
        if al > max_out {
            max_out = al;
        }
        if ar > max_out {
            max_out = ar;
        }
        assert!(al <= ceil_lin + 1.0e-5);
        assert!(ar <= ceil_lin + 1.0e-5);
        i += 1;
    }
    assert!(max_out > 0.0);
    assert!(limiter.metrics().max_gain_reduction_db > 1.0);
}

#[test]
fn test_intersample_true_peak_detection() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48000.0,
        ceiling_db: -0.5,
        drive_db: 0.0,
        lookahead_ms: 0.5,
        hold_ms: 2.0,
        release_ms: 40.0,
        stereo_link: 1.0,
        soft_knee_db: 0.0,
        true_peak_4x: true,
        hard_clip_safety: false,
    };
    let mut limiter = match BrickwallLookaheadTruePeakLimiter::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let seq = [0.0_f32, 0.99, 0.99, -0.99, -0.99, 0.0];
    let mut max_tp = 0.0_f32;
    for s in seq {
        let out = match limiter.process_sample(s, s) {
            Ok(v) => v,
            Err(_) => return,
        };
        if out.true_peak_linear > max_tp {
            max_tp = out.true_peak_linear;
        }
    }
    assert!(max_tp > 1.0);
}

#[test]
fn test_stereo_link_vs_unlinked() {
    let mut linked = match BrickwallLookaheadTruePeakLimiter::new(LimiterConfig {
        stereo_link: 1.0,
        lookahead_ms: 0.0,
        ceiling_db: -6.0,
        ..LimiterConfig::default()
    }) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut unlinked = match BrickwallLookaheadTruePeakLimiter::new(LimiterConfig {
        stereo_link: 0.0,
        lookahead_ms: 0.0,
        ceiling_db: -6.0,
        ..LimiterConfig::default()
    }) {
        Ok(v) => v,
        Err(_) => return,
    };
    let out_linked = match linked.process_sample(1.0, 0.1) {
        Ok(v) => v,
        Err(_) => return,
    };
    let out_unlinked = match unlinked.process_sample(1.0, 0.1) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(out_linked.frame.right.abs() < out_unlinked.frame.right.abs());
}

#[test]
fn test_block_and_error_handling() {
    let mut limiter = match BrickwallLookaheadTruePeakLimiter::new(LimiterConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut l = [0.1_f32, 0.2, 0.3];
    let mut r = [0.1_f32, 0.2];
    assert_eq!(
        limiter.process_block_in_place(&mut l, &mut r).err(),
        Some(LimiterError::BufferLengthMismatch)
    );
    assert_eq!(
        limiter.process_sample(f32::NAN, 0.0).err(),
        Some(LimiterError::NonFiniteSample)
    );
}
