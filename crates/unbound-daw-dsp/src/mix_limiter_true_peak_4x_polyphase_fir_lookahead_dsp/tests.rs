use super::{
    ChannelLinkMode, LimiterConfig, LimiterError, TruePeak4xDetector, TruePeakLookaheadLimiter,
    db_to_linear, itu_bs1770_4x_kernel, linear_to_db, max_lookahead_samples, polyphase_count,
    taps_per_phase,
};

#[test]
fn kernel_dimensions_and_dc_unity() {
    let kernel = itu_bs1770_4x_kernel();
    assert_eq!(kernel.len(), polyphase_count());
    for phase in kernel {
        assert_eq!(phase.len(), taps_per_phase());
        let sum: f64 = phase.iter().copied().sum();
        assert!((sum - 1.0).abs() < 1.0e-12);
    }
}

#[test]
fn kernel_phase_symmetry() {
    let kernel = itu_bs1770_4x_kernel();
    let taps = taps_per_phase();
    for i in 0..taps {
        assert!((kernel[0][i] - kernel[3][taps - 1 - i]).abs() < 1.0e-12);
        assert!((kernel[1][i] - kernel[2][taps - 1 - i]).abs() < 1.0e-12);
    }
}

#[test]
fn db_linear_roundtrip_accuracy() {
    let values = [-60.0, -24.0, -12.0, -6.0, -1.0, 0.0, 6.0, 12.0, 24.0];
    for &db in &values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1.0e-9);
    }
    assert_eq!(db_to_linear(-250.0), 0.0);
    assert_eq!(linear_to_db(0.0), -240.0);
}

#[test]
fn config_validation_and_chinese_errors() {
    let mut bad_sr = LimiterConfig::default();
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(bad_sr.validate(), Err(LimiterError::InvalidSampleRate));
    assert!(
        LimiterError::InvalidSampleRate
            .as_str_zh()
            .contains("采样率")
    );

    let mut bad_ceil = LimiterConfig::default();
    bad_ceil.ceiling_dbtp = 1.0;
    assert_eq!(bad_ceil.validate(), Err(LimiterError::InvalidCeilingDbtp));
    assert!(
        LimiterError::InvalidCeilingDbtp
            .as_str_zh()
            .contains("真峰值")
    );

    let mut bad_gain = LimiterConfig::default();
    bad_gain.input_gain_db = 30.0;
    assert_eq!(bad_gain.validate(), Err(LimiterError::InvalidInputGainDb));
    assert!(
        LimiterError::InvalidInputGainDb
            .as_str_zh()
            .contains("输入增益")
    );

    let mut bad_la = LimiterConfig::default();
    bad_la.lookahead_samples = max_lookahead_samples() + 1;
    assert_eq!(
        bad_la.validate(),
        Err(LimiterError::InvalidLookaheadSamples)
    );
    assert!(
        LimiterError::InvalidLookaheadSamples
            .as_str_zh()
            .contains("前瞻")
    );

    let mut bad_rel = LimiterConfig::default();
    bad_rel.release_ms = 0.2;
    assert_eq!(bad_rel.validate(), Err(LimiterError::InvalidReleaseMs));
    assert!(
        LimiterError::InvalidReleaseMs
            .as_str_zh()
            .contains("释放时间")
    );
}

#[test]
fn detector_catches_intersample_peak() {
    let mut detector = TruePeak4xDetector::new();
    let mut max_tp = 0.0_f64;
    let pattern = [0.9, 0.9, -0.9, -0.9];
    for _ in 0..32 {
        for &s in &pattern {
            let tp = detector.peak_abs(s);
            if tp > max_tp {
                max_tp = tp;
            }
        }
    }
    assert!(max_tp > 0.95);
}

#[test]
fn brickwall_zero_overshoot_on_hot_signal() -> Result<(), LimiterError> {
    let cfg = LimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -1.0,
        input_gain_db: 12.0,
        lookahead_samples: 64,
        release_ms: 40.0,
        auto_makeup: false,
        link_mode: ChannelLinkMode::StereoLinked,
    };
    let mut limiter = TruePeakLookaheadLimiter::new(cfg)?;
    let ceiling_lin = limiter.ceiling_lin();
    let mut max_out = 0.0_f64;

    for n in 0..2_048 {
        let phase = (n as f64) * 2.0 * core::f64::consts::PI * 997.0 / 48_000.0;
        let x = phase.sin();
        let (ol, or) = limiter.process_frame(x, -x);
        assert!(ol.is_finite() && or.is_finite());
        assert!(ol.abs() <= ceiling_lin + 1.0e-12);
        assert!(or.abs() <= ceiling_lin + 1.0e-12);
        if ol.abs() > max_out {
            max_out = ol.abs();
        }
        if or.abs() > max_out {
            max_out = or.abs();
        }
    }

    assert!(max_out <= ceiling_lin + 1.0e-12);
    assert!(limiter.telemetry().max_reduction_db < -6.0);
    Ok(())
}

#[test]
fn stereo_link_vs_dual_mono() -> Result<(), LimiterError> {
    let mut linked = TruePeakLookaheadLimiter::new(LimiterConfig {
        ceiling_dbtp: -6.0,
        lookahead_samples: 32,
        link_mode: ChannelLinkMode::StereoLinked,
        ..LimiterConfig::default()
    })?;
    let mut dual = TruePeakLookaheadLimiter::new(LimiterConfig {
        ceiling_dbtp: -6.0,
        lookahead_samples: 32,
        link_mode: ChannelLinkMode::DualMono,
        ..LimiterConfig::default()
    })?;

    let mut linked_quiet_peak = 0.0_f64;
    let mut dual_quiet_peak = 0.0_f64;
    for _ in 0..160 {
        let (_, qr_l) = linked.process_frame(1.0, 0.25);
        let (_, qr_d) = dual.process_frame(1.0, 0.25);
        if qr_l.abs() > linked_quiet_peak {
            linked_quiet_peak = qr_l.abs();
        }
        if qr_d.abs() > dual_quiet_peak {
            dual_quiet_peak = qr_d.abs();
        }
    }

    assert!(linked_quiet_peak < dual_quiet_peak);
    assert!((dual_quiet_peak - 0.25).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn stereo_buffer_mismatch_and_non_finite_sanitization() -> Result<(), LimiterError> {
    let mut limiter = TruePeakLookaheadLimiter::new(LimiterConfig::default())?;
    let mut left = [0.5, f64::NAN, f64::INFINITY, -f64::INFINITY];
    let mut right = [0.5, 0.5];
    assert_eq!(
        limiter.process_stereo(&mut left, &mut right),
        Err(LimiterError::BufferLengthMismatch)
    );
    limiter.process_mono(&mut left)?;
    for &s in &left {
        assert!(s.is_finite());
    }
    Ok(())
}

#[test]
fn setters_and_reset_behavior() -> Result<(), LimiterError> {
    let mut limiter = TruePeakLookaheadLimiter::new(LimiterConfig::default())?;
    limiter.set_ceiling_dbtp(-3.0)?;
    limiter.set_input_gain_db(6.0)?;
    limiter.set_release_ms(120.0)?;
    limiter.set_link_mode(ChannelLinkMode::DualMono);
    limiter.set_lookahead_samples(96)?;
    assert_eq!(limiter.latency_samples(), 96);
    assert_eq!(limiter.telemetry().active_latency_samples, 96);
    assert!((limiter.ceiling_lin() - db_to_linear(-3.0)).abs() < 1.0e-12);

    assert_eq!(
        limiter.set_ceiling_dbtp(2.0),
        Err(LimiterError::InvalidCeilingDbtp)
    );
    assert_eq!(
        limiter.set_input_gain_db(-30.0),
        Err(LimiterError::InvalidInputGainDb)
    );
    assert_eq!(
        limiter.set_release_ms(5_000.0),
        Err(LimiterError::InvalidReleaseMs)
    );
    assert_eq!(
        limiter.set_lookahead_samples(0),
        Err(LimiterError::InvalidLookaheadSamples)
    );

    let (ol, or) = limiter.process_frame(0.8, 0.8);
    assert_eq!(ol, 0.0);
    assert_eq!(or, 0.0);
    limiter.reset();
    assert_eq!(limiter.telemetry().overshoot_clamped_count, 0);
    Ok(())
}
