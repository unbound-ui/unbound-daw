use super::*;

fn mono_config(lookahead_samples: usize, ceiling_db: f32) -> LimiterConfig {
    LimiterConfig {
        sample_rate: 48_000.0,
        channels: 1,
        lookahead_samples,
        ceiling_db,
        drive_db: 0.0,
        base_release_ms: 100.0,
        fast_release_ms: 15.0,
        adaptive_strength: 0.7,
        link_channels: true,
        hard_clamp: true,
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = LimiterConfig::default();
    cfg.sample_rate = 100.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidSampleRate)
    );

    let mut cfg = LimiterConfig::default();
    cfg.channels = 0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidChannelCount)
    );

    let mut cfg = LimiterConfig::default();
    cfg.lookahead_samples = 2048;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidLookaheadSamples)
    );

    let mut cfg = LimiterConfig::default();
    cfg.ceiling_db = 1.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidCeilingDb)
    );

    let mut cfg = LimiterConfig::default();
    cfg.drive_db = 30.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidDriveDb)
    );

    let mut cfg = LimiterConfig::default();
    cfg.fast_release_ms = 200.0;
    cfg.base_release_ms = 100.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidReleaseMs)
    );

    let mut cfg = LimiterConfig::default();
    cfg.adaptive_strength = 1.5;
    assert_eq!(
        BrickwallLookaheadLimiter::new(cfg).err(),
        Some(LimiterError::InvalidAdaptiveStrength)
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let all = [
        LimiterError::InvalidSampleRate,
        LimiterError::InvalidChannelCount,
        LimiterError::InvalidLookaheadSamples,
        LimiterError::InvalidCeilingDb,
        LimiterError::InvalidDriveDb,
        LimiterError::InvalidReleaseMs,
        LimiterError::InvalidAdaptiveStrength,
        LimiterError::BufferTooShort,
        LimiterError::NonFiniteInput,
    ];
    for err in all {
        assert!(!err.message_zh().is_empty());
        assert!(
            err.message_zh()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}

#[test]
fn db_conversions_are_consistent() {
    let one = db_to_linear(0.0);
    assert!((one - 1.0).abs() < 1.0e-5);
    let half = db_to_linear(-6.020_599_9);
    assert!((half - 0.5).abs() < 1.0e-4);
    let twice = db_to_linear(6.020_599_9);
    assert!((twice - 2.0).abs() < 1.0e-3);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_db(0.5) + 6.020_599_9).abs() < 1.0e-3);
}

#[test]
fn brickwall_ceiling_never_exceeded_on_transient_spike() {
    let cfg = mono_config(32, -1.0);
    let mut limiter = BrickwallLookaheadLimiter::new(cfg).ok();
    assert!(limiter.is_some());
    if let Some(ref mut lim) = limiter {
        let ceiling = lim.ceiling_linear();
        let mut input = [0.0_f32; 256];
        input[20] = 4.5;
        input[21] = -6.0;
        input[80] = 2.0;
        input[120] = -3.2;
        let mut output = [0.0_f32; 256];
        assert!(lim.process_interleaved(&input, &mut output).is_ok());
        let mut tail = [0.0_f32; 32];
        assert!(lim.flush_tail(&mut tail).is_ok());
        for sample in output.iter().chain(tail.iter()) {
            assert!(sample.abs() <= ceiling + 1.0e-6);
        }
        assert!(lim.metrics().output_peak <= ceiling + 1.0e-6);
        assert!(lim.metrics().max_gain_reduction_db > 10.0);
    }
}

#[test]
fn lookahead_latency_aligns_impulse_output() {
    let lookahead = 16;
    let cfg = mono_config(lookahead, 0.0);
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut input = [0.0_f32; 64];
        input[10] = 0.5;
        let mut output = [0.0_f32; 64];
        assert!(lim.process_interleaved(&input, &mut output).is_ok());
        assert!((output[10 + lookahead] - 0.5).abs() < 1.0e-5);
        for (i, &val) in output.iter().enumerate() {
            if i != 10 + lookahead {
                assert!(val.abs() < 1.0e-6);
            }
        }
    } else {
        assert!(false);
    }
}

#[test]
fn stereo_link_keeps_channel_balance() {
    let cfg = LimiterConfig {
        channels: 2,
        lookahead_samples: 8,
        ceiling_db: -3.0,
        link_channels: true,
        ..LimiterConfig::default()
    };
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut buf = [0.0_f32; 128];
        buf[20] = 2.0;
        buf[21] = 0.5;
        assert!(lim.process_in_place_interleaved(&mut buf).is_ok());
        let out_l = buf[20 + 16];
        let out_r = buf[21 + 16];
        assert!(out_l > 0.0 && out_r > 0.0);
        let ratio = out_l / out_r;
        assert!((ratio - 4.0).abs() < 1.0e-3);
        assert!(out_l <= lim.ceiling_linear() + 1.0e-6);
    } else {
        assert!(false);
    }
}

#[test]
fn unlinked_stereo_processes_channels_independently() {
    let cfg = LimiterConfig {
        channels: 2,
        lookahead_samples: 8,
        ceiling_db: -3.0,
        link_channels: false,
        ..LimiterConfig::default()
    };
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut buf = [0.0_f32; 128];
        buf[20] = 3.0;
        buf[21] = 0.25;
        assert!(lim.process_in_place_interleaved(&mut buf).is_ok());
        let out_l = buf[20 + 16];
        let out_r = buf[21 + 16];
        assert!(out_l <= lim.ceiling_linear() + 1.0e-6);
        assert!((out_r - 0.25).abs() < 1.0e-4);
    } else {
        assert!(false);
    }
}

#[test]
fn adaptive_release_shortens_time_under_heavy_reduction() {
    let cfg = LimiterConfig {
        sample_rate: 48_000.0,
        channels: 1,
        lookahead_samples: 4,
        ceiling_db: -6.0,
        drive_db: 0.0,
        base_release_ms: 200.0,
        fast_release_ms: 10.0,
        adaptive_strength: 1.0,
        link_channels: true,
        hard_clamp: true,
    };
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut out = [0.0_f32; 1];
        for _ in 0..8 {
            assert!(lim.process_frame(&[4.0], &mut out).is_ok());
        }
        for _ in 0..10 {
            assert!(lim.process_frame(&[0.0], &mut out).is_ok());
        }
        assert!(lim.metrics().effective_release_ms < cfg.base_release_ms);
        assert!(lim.metrics().last_adaptive_factor > 0.5);
    } else {
        assert!(false);
    }
}

#[test]
fn non_finite_input_and_short_buffer_return_errors() {
    let cfg = mono_config(8, -1.0);
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut out = [0.0_f32; 1];
        assert_eq!(
            lim.process_frame(&[f32::NAN], &mut out),
            Err(LimiterError::NonFiniteInput)
        );
        assert_eq!(
            lim.process_frame(&[f32::INFINITY], &mut out),
            Err(LimiterError::NonFiniteInput)
        );
        let mut empty = [];
        assert_eq!(
            lim.process_frame(&[0.1], &mut empty),
            Err(LimiterError::BufferTooShort)
        );
    } else {
        assert!(false);
    }
}

#[test]
fn reset_and_runtime_param_updates_work() {
    let cfg = mono_config(16, -1.0);
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut out = [0.0_f32; 1];
        assert!(lim.process_frame(&[3.0], &mut out).is_ok());
        assert!(lim.metrics().frames_processed == 1);
        lim.reset();
        assert_eq!(lim.metrics().frames_processed, 0);
        assert_eq!(lim.metrics().input_peak, 0.0);
        assert_eq!(lim.metrics().output_peak, 0.0);
        assert!(lim.set_ceiling_db(-3.0).is_ok());
        assert!(lim.set_drive_db(6.0).is_ok());
        assert!(lim.set_release_ms(150.0, 20.0).is_ok());
        assert!(lim.set_adaptive_strength(0.5).is_ok());
        assert_eq!(lim.set_ceiling_db(2.0), Err(LimiterError::InvalidCeilingDb));
        assert_eq!(lim.set_drive_db(50.0), Err(LimiterError::InvalidDriveDb));
        assert_eq!(
            lim.set_release_ms(20.0, 100.0),
            Err(LimiterError::InvalidReleaseMs)
        );
        assert_eq!(
            lim.set_adaptive_strength(-0.1),
            Err(LimiterError::InvalidAdaptiveStrength)
        );
    } else {
        assert!(false);
    }
}

#[test]
fn zero_lookahead_mode_still_clamps_hard() {
    let cfg = mono_config(0, -1.0);
    if let Ok(mut lim) = BrickwallLookaheadLimiter::new(cfg) {
        let mut out = [0.0_f32; 1];
        assert!(lim.process_frame(&[5.0], &mut out).is_ok());
        assert!(out[0].abs() <= lim.ceiling_linear() + 1.0e-6);
    } else {
        assert!(false);
    }
}
