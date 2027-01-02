use super::*;

fn extract_ok<T, E: core::fmt::Debug>(result: Result<T, E>) -> T {
    assert!(result.is_ok());
    if let Ok(value) = result {
        return value;
    }
    loop {}
}

fn assert_approx(actual: f32, expected: f32, tolerance: f32) {
    let diff = abs_f32(actual - expected);
    assert!(diff <= tolerance);
}

fn sine_approx(radians: f32) -> f32 {
    let two_pi = 6.283_185_5_f32;
    let pi = 3.141_592_7_f32;
    let turns = floor_f32((radians + pi) / two_pi);
    let mut x = radians - turns * two_pi;
    if x > 1.570_796_4 {
        x = pi - x;
    } else if x < -1.570_796_4 {
        x = -pi - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 * (0.166_666_67 - x2 * (0.008_333_334 - x2 * 0.000_198_412_7)))
}

#[test]
fn math_primitives_accuracy_and_bounds() {
    assert_approx(abs_f32(-3.25), 3.25, 1.0e-6);
    assert_approx(abs_f32(4.5), 4.5, 1.0e-6);
    assert_approx(min_f32(-1.0, 2.0), -1.0, 1.0e-6);
    assert_approx(max_f32(-1.0, 2.0), 2.0, 1.0e-6);
    assert_approx(clamp_f32(5.0, -1.0, 1.0), 1.0, 1.0e-6);
    assert_approx(clamp_f32(-5.0, -1.0, 1.0), -1.0, 1.0e-6);
    assert_approx(floor_f32(2.9), 2.0, 1.0e-6);
    assert_approx(floor_f32(-2.1), -3.0, 1.0e-6);
    assert_approx(floor_f32(f32::NAN), 0.0, 1.0e-6);

    assert_approx(sqrt_f32(0.0), 0.0, 1.0e-6);
    assert_approx(sqrt_f32(-4.0), 0.0, 1.0e-6);
    assert_approx(sqrt_f32(1.0), 1.0, 1.0e-5);
    assert_approx(sqrt_f32(2.0), 1.414_213_5, 1.0e-5);
    assert_approx(sqrt_f32(144.0), 12.0, 1.0e-4);

    assert_approx(exp2_f32(0.0), 1.0, 1.0e-5);
    assert_approx(exp2_f32(3.0), 8.0, 1.0e-4);
    assert_approx(exp2_f32(-2.0), 0.25, 1.0e-5);
    assert_approx(exp_f32(0.0), 1.0, 1.0e-5);
    assert_approx(exp_f32(1.0), 2.718_281_7, 1.0e-3);
    assert_approx(exp_f32(-1.0), 0.367_879_45, 1.0e-3);

    assert_approx(log2_f32(1.0), 0.0, 1.0e-5);
    assert_approx(log2_f32(8.0), 3.0, 1.0e-4);
    assert_approx(log2_f32(0.25), -2.0, 1.0e-4);
    assert_approx(ln_f32(2.718_281_7), 1.0, 1.0e-3);

    assert_approx(db_to_linear(0.0), 1.0, 1.0e-4);
    assert_approx(db_to_linear(-6.020_6), 0.5, 1.0e-3);
    assert_approx(db_to_linear(6.020_6), 2.0, 2.0e-3);
    assert_approx(db_to_linear(-20.0), 0.1, 1.0e-3);
    assert_approx(db_to_linear(-140.0), 0.0, 1.0e-6);

    assert_approx(linear_to_db(1.0), 0.0, 1.0e-3);
    assert_approx(linear_to_db(0.5), -6.020_6, 2.0e-2);
    assert_approx(linear_to_db(0.1), -20.0, 2.0e-2);
    assert_approx(linear_to_db(0.0), -120.0, 1.0e-4);

    assert_approx(tanh_rational_f32(0.0), 0.0, 1.0e-6);
    assert_approx(tanh_rational_f32(10.0), 1.0, 1.0e-6);
    assert_approx(tanh_rational_f32(-10.0), -1.0, 1.0e-6);
    assert!(tanh_rational_f32(1.0) > 0.7 && tanh_rational_f32(1.0) < 0.8);
}

#[test]
fn polyphase_detector_dc_unity_and_isp_reconstruction() {
    let mut detector = Polyphase4xDetector::new();
    let mut last_frame = PolyphaseSampleFrame {
        aligned_sample: 0.0,
        phases: [0.0; 4],
        true_peak: 0.0,
    };
    let mut step = 0usize;
    while step < 24 {
        last_frame = detector.process_sample(0.75);
        step += 1;
    }
    assert_approx(last_frame.aligned_sample, 0.75, 1.0e-5);
    let mut p = 0usize;
    while p < 4 {
        assert_approx(last_frame.phases[p], 0.75, 1.0e-4);
        p += 1;
    }
    assert_approx(last_frame.true_peak, 0.75, 1.0e-4);

    detector.reset();
    let mut isp_buffer = [0.0_f32; 96];
    let mut idx = 0usize;
    while idx < isp_buffer.len() {
        let angle = 1.570_796_4 * (idx as f32) + 0.785_398_2;
        let fade = if idx < 16 {
            (idx as f32) / 16.0
        } else if idx >= 80 {
            ((96 - idx) as f32) / 16.0
        } else {
            1.0
        };
        isp_buffer[idx] = fade * sine_approx(angle);
        idx += 1;
    }

    let mut sample_peak = 0.0_f32;
    let mut detected_tp = 0.0_f32;
    let mut n = 0usize;
    while n < isp_buffer.len() {
        let s = isp_buffer[n];
        sample_peak = max_f32(sample_peak, abs_f32(s));
        let frame = detector.process_sample(s);
        if n >= 20 && n < 76 {
            detected_tp = max_f32(detected_tp, frame.true_peak);
        }
        n += 1;
    }
    assert!(sample_peak < 0.72);
    assert!(detected_tp > 0.99);
    assert!(detected_tp < 1.01);

    let measured_db = extract_ok(measure_buffer_true_peak_db(&isp_buffer));
    assert!(measured_db > -0.15 && measured_db < 0.15);
}

#[test]
fn config_validation_and_chinese_error_messages() {
    let presets = [
        LimiterConfig::default(),
        LimiterConfig::mastering_streaming(48000.0),
        LimiterConfig::broadcast_ebu_r128(48000.0),
        LimiterConfig::transparent_bus(96000.0),
    ];
    let mut i = 0usize;
    while i < presets.len() {
        assert!(presets[i].validate().is_ok());
        i += 1;
    }

    let invalid_cases = [
        (
            LimiterConfig::default().with_sample_rate(4000.0),
            LimiterError::InvalidSampleRate,
        ),
        (
            LimiterConfig::default().with_ceiling_db(0.5),
            LimiterError::InvalidCeilingDb,
        ),
        (
            LimiterConfig {
                threshold_db: -60.0,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidThresholdDb,
        ),
        (
            LimiterConfig {
                input_gain_db: 40.0,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidInputGainDb,
        ),
        (
            LimiterConfig::default().with_lookahead_ms(12.0),
            LimiterError::InvalidLookaheadMs,
        ),
        (
            LimiterConfig {
                attack_ms: 0.01,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidAttackMs,
        ),
        (
            LimiterConfig {
                fast_release_ms: 1.0,
                slow_release_ms: 200.0,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidFastReleaseMs,
        ),
        (
            LimiterConfig {
                fast_release_ms: 20.0,
                slow_release_ms: 3000.0,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidSlowReleaseMs,
        ),
        (
            LimiterConfig {
                fast_release_ms: 200.0,
                slow_release_ms: 100.0,
                ..LimiterConfig::default()
            },
            LimiterError::ReleaseOrderInvalid,
        ),
        (
            LimiterConfig::default().with_stereo_link(1.2),
            LimiterError::InvalidStereoLink,
        ),
        (
            LimiterConfig {
                auto_release_sensitivity: -0.1,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidAutoReleaseSensitivity,
        ),
        (
            LimiterConfig {
                knee_db: 8.0,
                ..LimiterConfig::default()
            },
            LimiterError::InvalidKneeDb,
        ),
    ];

    let mut idx = 0usize;
    while idx < invalid_cases.len() {
        let (cfg, expected_err) = invalid_cases[idx];
        let res = cfg.validate();
        assert_eq!(res, Err(expected_err));
        let msg = expected_err.message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        idx += 1;
    }

    assert!(!LimiterError::BufferLengthMismatch.message().is_ascii());
    assert!(
        !LimiterError::OddInterleavedBufferLength
            .message()
            .is_ascii()
    );
    assert!(!LimiterError::NonFiniteSample.message().is_ascii());
}

#[test]
fn strict_ceiling_protection_hard_and_soft_modes() {
    let modes = [
        ProtectionMode::HardBrickwall,
        ProtectionMode::SoftSafetyCeiling,
    ];
    let mut m = 0usize;
    while m < modes.len() {
        let cfg = LimiterConfig {
            sample_rate_hz: 48000.0,
            input_gain_db: 18.0,
            threshold_db: -1.0,
            ceiling_db: -1.0,
            lookahead_ms: 2.5,
            attack_ms: 1.0,
            protection: modes[m],
            ..LimiterConfig::default()
        };
        let mut limiter = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));
        let ceiling_lin = limiter.ceiling_linear();

        let mut left = [0.0_f32; 512];
        let mut right = [0.0_f32; 512];
        let mut n = 0usize;
        while n < left.len() {
            let sig = if n == 64 {
                1.0
            } else if n > 120 && n < 260 {
                sine_approx(1.570_796_4 * (n as f32) + 0.785_398_2)
            } else {
                0.85 * sine_approx(0.08 * (n as f32))
            };
            left[n] = sig;
            right[n] = -sig * 0.9;
            n += 1;
        }

        let snap = extract_ok(limiter.process_stereo_block(&mut left, &mut right));
        let mut idx = 0usize;
        while idx < left.len() {
            assert!(abs_f32(left[idx]) <= ceiling_lin + 1.0e-5);
            assert!(abs_f32(right[idx]) <= ceiling_lin + 1.0e-5);
            idx += 1;
        }
        assert!(snap.output_peak_db <= -0.99);
        assert!(snap.max_gain_reduction_db < -10.0);
        m += 1;
    }
}

#[test]
fn lookahead_latency_and_transient_pre_attenuation() {
    let cfg_la = LimiterConfig {
        sample_rate_hz: 48000.0,
        ceiling_db: -1.0,
        threshold_db: -1.0,
        lookahead_ms: 2.0,
        attack_ms: 1.0,
        oversampling: OversamplingMode::FourX,
        ..LimiterConfig::default()
    };
    let mut lim_la = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg_la));
    assert_eq!(
        lim_la.latency_samples(),
        polyphase_group_delay_samples() + cfg_la.lookahead_samples()
    );
    assert!(cfg_la.lookahead_samples() <= max_lookahead_samples_capacity());

    let cfg_zero = cfg_la.with_lookahead_ms(0.0);
    let mut lim_zero = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg_zero));
    assert_eq!(lim_zero.latency_samples(), polyphase_group_delay_samples());

    let mut n = 0usize;
    while n < 400 {
        let sample = if n == 120 { 4.0 } else { 0.0 };
        let _ = lim_la.process_frame(sample, sample);
        let _ = lim_zero.process_frame(sample, sample);
        n += 1;
    }

    let snap_la = lim_la.meter_snapshot();
    let snap_zero = lim_zero.meter_snapshot();
    assert!(snap_la.safety_clip_events <= snap_zero.safety_clip_events);
    assert!(snap_la.output_peak_db <= -0.99);
    assert!(snap_zero.output_peak_db <= -0.99);
}

#[test]
fn dual_stage_adaptive_release_responds_to_sustained_vs_transient() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48000.0,
        threshold_db: -6.0,
        ceiling_db: -1.0,
        lookahead_ms: 1.0,
        fast_release_ms: 10.0,
        slow_release_ms: 600.0,
        auto_release_sensitivity: 1.0,
        oversampling: OversamplingMode::Off,
        ..LimiterConfig::default()
    };

    let mut lim_transient = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));
    let mut lim_sustained = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));

    let mut n = 0usize;
    while n < 2400 {
        let t_in = if (200..216).contains(&n) { 2.0 } else { 0.0 };
        let _ = lim_transient.process_frame(t_in, t_in);
        n += 1;
    }
    let transient_blend_after_burst = {
        let mut probe = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));
        let mut k = 0usize;
        while k < 220 {
            let s = if (200..216).contains(&k) { 2.0 } else { 0.0 };
            let _ = probe.process_frame(s, s);
            k += 1;
        }
        probe.meter_snapshot().release_blend
    };

    let mut m = 0usize;
    while m < 4000 {
        let s_in = if m < 3200 { 2.0 } else { 0.0 };
        let _ = lim_sustained.process_frame(s_in, s_in);
        m += 1;
    }
    let sustained_blend_after_drive = {
        let mut probe = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));
        let mut k = 0usize;
        while k < 3200 {
            let _ = probe.process_frame(2.0, 2.0);
            k += 1;
        }
        probe.meter_snapshot().release_blend
    };

    assert!(sustained_blend_after_drive > transient_blend_after_burst + 0.35);

    let mut lim_a = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));
    let mut lim_b = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));
    let mut k = 0usize;
    while k < 16 {
        let _ = lim_a.process_frame(2.5, 2.5);
        k += 1;
    }
    let mut j = 0usize;
    while j < 4800 {
        let _ = lim_b.process_frame(2.5, 2.5);
        j += 1;
    }
    let mut r = 0usize;
    while r < 960 {
        let _ = lim_a.process_frame(0.0, 0.0);
        let _ = lim_b.process_frame(0.0, 0.0);
        r += 1;
    }
    assert!(lim_b.current_gain_reduction_db() < lim_a.current_gain_reduction_db());
}

#[test]
fn stereo_link_coupled_vs_unlinked_behavior() {
    let linked_cfg = LimiterConfig {
        sample_rate_hz: 48000.0,
        threshold_db: -6.0,
        ceiling_db: -1.0,
        lookahead_ms: 1.0,
        stereo_link: 1.0,
        oversampling: OversamplingMode::Off,
        ..LimiterConfig::default()
    };
    let unlinked_cfg = linked_cfg.with_stereo_link(0.0);

    let mut lim_linked = extract_ok(TruePeakBrickwallLookaheadLimiter::new(linked_cfg));
    let mut lim_unlinked = extract_ok(TruePeakBrickwallLookaheadLimiter::new(unlinked_cfg));

    let mut linked_right_out = 0.0_f32;
    let mut unlinked_right_out = 0.0_f32;
    let mut n = 0usize;
    while n < 400 {
        let (_, r_l) = lim_linked.process_frame(2.0, 0.2);
        let (_, r_u) = lim_unlinked.process_frame(2.0, 0.2);
        linked_right_out = r_l;
        unlinked_right_out = r_u;
        n += 1;
    }

    assert!(abs_f32(unlinked_right_out - 0.2) < 0.01);
    assert!(linked_right_out < 0.12);
}

#[test]
fn dc_blocker_bypass_and_runtime_reconfiguration() {
    let dc_cfg = LimiterConfig {
        sample_rate_hz: 48000.0,
        threshold_db: 0.0,
        ceiling_db: 0.0,
        lookahead_ms: 0.5,
        dc_blocker_enabled: true,
        oversampling: OversamplingMode::Off,
        ..LimiterConfig::default()
    };
    let mut lim = extract_ok(TruePeakBrickwallLookaheadLimiter::new(dc_cfg));

    let mut last_out = 0.0_f32;
    let mut n = 0usize;
    while n < 4800 {
        let (out_l, _) = lim.process_frame(0.5, 0.5);
        last_out = out_l;
        n += 1;
    }
    assert!(abs_f32(last_out) < 0.05);

    let bypass_cfg = dc_cfg.with_bypass(true);
    extract_ok(lim.update_config(bypass_cfg));
    assert_eq!(lim.latency_samples(), 0);
    let (bp_l, bp_r) = lim.process_frame(1.75, -1.25);
    assert_approx(bp_l, 1.75, 1.0e-6);
    assert_approx(bp_r, -1.25, 1.0e-6);
    assert_approx(lim.current_gain_reduction_db(), 0.0, 1.0e-6);

    let bad_cfg = dc_cfg.with_sample_rate(-10.0);
    assert_eq!(
        lim.update_config(bad_cfg),
        Err(LimiterError::InvalidSampleRate)
    );
    assert_eq!(lim.config(), bypass_cfg);
}

#[test]
fn block_processing_error_handling_and_reset_semantics() {
    let cfg = LimiterConfig::mastering_streaming(48000.0);
    let mut lim = extract_ok(TruePeakBrickwallLookaheadLimiter::new(cfg));

    let mut short_l = [0.0_f32; 4];
    let mut long_r = [0.0_f32; 6];
    assert_eq!(
        lim.process_stereo_block(&mut short_l, &mut long_r),
        Err(LimiterError::BufferLengthMismatch)
    );

    let mut odd_interleaved = [0.0_f32; 5];
    assert_eq!(
        lim.process_interleaved_stereo(&mut odd_interleaved),
        Err(LimiterError::OddInterleavedBufferLength)
    );

    assert_eq!(
        lim.process_frame_checked(f32::NAN, 0.0),
        Err(LimiterError::NonFiniteSample)
    );
    assert_eq!(
        lim.process_frame_checked(0.0, f32::INFINITY),
        Err(LimiterError::NonFiniteSample)
    );

    let (safe_l, safe_r) = lim.process_frame(f32::NAN, f32::NEG_INFINITY);
    assert!(safe_l.is_finite());
    assert!(safe_r.is_finite());

    let mut interleaved = [0.0_f32; 128];
    let mut idx = 0usize;
    while idx < interleaved.len() {
        interleaved[idx] = 1.5 * sine_approx(0.12 * (idx as f32));
        idx += 1;
    }
    let snap = extract_ok(lim.process_interleaved_stereo(&mut interleaved));
    assert!(snap.processed_frames >= 64);
    let ceil_lin = lim.ceiling_linear();
    let mut k = 0usize;
    while k < interleaved.len() {
        assert!(abs_f32(interleaved[k]) <= ceil_lin + 1.0e-5);
        k += 1;
    }

    let mut mono = [1.8_f32; 64];
    let mono_snap = extract_ok(lim.process_mono_block(&mut mono));
    assert!(mono_snap.output_peak_db <= cfg.ceiling_db + 0.05);

    let mut tail_l = [0.0_f32; 160];
    let mut tail_r = [0.0_f32; 160];
    extract_ok(lim.flush_tail(&mut tail_l, &mut tail_r));

    lim.reset_peak_hold();
    let after_peak_reset = lim.meter_snapshot();
    assert_approx(after_peak_reset.max_gain_reduction_db, 0.0, 1.0e-5);
    assert_eq!(after_peak_reset.safety_clip_events, 0);
    assert!(after_peak_reset.processed_frames > 0);

    lim.reset();
    let after_full_reset = lim.meter_snapshot();
    assert_eq!(after_full_reset.processed_frames, 0);
    assert_approx(after_full_reset.gain_reduction_db, 0.0, 1.0e-5);
    assert_approx(after_full_reset.input_peak_db, -120.0, 1.0e-3);
}
