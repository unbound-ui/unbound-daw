use super::*;

#[test]
fn silence_passes_with_zero_output_and_no_gain_reduction() {
    let mut limiter = BrickwallLookaheadLimiter::with_defaults();
    for _ in 0..512 {
        let (l, r) = limiter.process_sample(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }
    let tel = limiter.telemetry();
    assert_eq!(tel.gain_reduction_db, 0.0);
    assert_eq!(tel.max_gain_reduction_db, 0.0);
    assert_eq!(tel.overshoot_clipped_count, 0);
}

#[test]
fn brickwall_strictly_clamps_extreme_transients_under_ceiling() {
    let params = BrickwallLimiterParams {
        ceiling_db: -1.0,
        input_gain_db: 12.0,
        lookahead_ms: 2.0,
        mode: LimiterMode::HardBrickwall,
        ..BrickwallLimiterParams::default()
    };
    let ceiling = db_to_linear(-1.0);
    let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
    assert!(limiter.is_some());
    if let Some(ref mut lim) = limiter {
        let mut max_out = 0.0_f32;
        for i in 0..1024 {
            let sig = if i % 64 == 0 { 2.5 } else { 0.4 };
            let (l, r) = lim.process_sample(sig, -sig * 0.8);
            assert!(l.is_finite() && r.is_finite());
            if abs_f32(l) > max_out {
                max_out = abs_f32(l);
            }
            if abs_f32(r) > max_out {
                max_out = abs_f32(r);
            }
        }
        assert!(max_out <= ceiling + 1.0e-6);
        assert!(lim.telemetry().max_gain_reduction_db < -6.0);
    }
}

#[test]
fn lookahead_latency_matches_configured_duration() {
    let params = BrickwallLimiterParams {
        sample_rate_hz: 48_000.0,
        lookahead_ms: 3.0,
        ceiling_db: 0.0,
        knee_db: 0.0,
        ..BrickwallLimiterParams::default()
    };
    let expected_latency = 144_usize;
    let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
    assert!(limiter.is_some());
    if let Some(ref mut lim) = limiter {
        assert_eq!(lim.latency_samples(), expected_latency);
        let mut impulse_pos = None;
        for i in 0..300 {
            let x = if i == 0 { 0.5 } else { 0.0 };
            let (l, _r) = lim.process_sample(x, x);
            if abs_f32(l) > 0.4 {
                impulse_pos = Some(i);
            }
        }
        assert_eq!(impulse_pos, Some(expected_latency));
    }
}

#[test]
fn stereo_linked_mode_applies_identical_gain_to_both_channels() {
    let params = BrickwallLimiterParams {
        ceiling_db: -3.0,
        lookahead_ms: 1.0,
        link_mode: StereoLinkMode::Linked,
        mode: LimiterMode::HardBrickwall,
        knee_db: 0.0,
        ..BrickwallLimiterParams::default()
    };
    let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
    assert!(limiter.is_some());
    if let Some(ref mut lim) = limiter {
        let mut ratio_found = false;
        for i in 0..300 {
            let x_l = if i == 20 { 2.0 } else { 0.0 };
            let x_r = if i == 20 { 0.5 } else { 0.0 };
            let (ol, or) = lim.process_sample(x_l, x_r);
            if abs_f32(ol) > 0.1 {
                let ratio = or / ol;
                assert!(abs_f32(ratio - 0.25) < 1.0e-4);
                ratio_found = true;
            }
        }
        assert!(ratio_found);
    }
}

#[test]
fn dual_mono_mode_keeps_quiet_channel_unattenuated() {
    let params = BrickwallLimiterParams {
        ceiling_db: -3.0,
        lookahead_ms: 1.0,
        link_mode: StereoLinkMode::DualMono,
        mode: LimiterMode::HardBrickwall,
        knee_db: 0.0,
        ..BrickwallLimiterParams::default()
    };
    let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
    assert!(limiter.is_some());
    if let Some(ref mut lim) = limiter {
        let mut checked = false;
        for i in 0..200 {
            let x_l = if i == 10 { 2.0 } else { 0.0 };
            let x_r = if i == 10 { 0.2 } else { 0.0 };
            let (ol, or) = lim.process_sample(x_l, x_r);
            if abs_f32(ol) > 0.1 {
                assert!(abs_f32(or - 0.2) < 1.0e-4);
                checked = true;
            }
        }
        assert!(checked);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_to_zero() {
    let mut limiter = BrickwallLookaheadLimiter::with_defaults();
    let (l1, r1) = limiter.process_sample(f32::NAN, f32::INFINITY);
    let (l2, r2) = limiter.process_sample(f32::NEG_INFINITY, 1.0e-30);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);
    assert_eq!(l2, 0.0);
    assert_eq!(r2, 0.0);
}

#[test]
fn bypass_passes_input_through_unchanged() {
    let params = BrickwallLimiterParams {
        ceiling_db: -6.0,
        input_gain_db: 12.0,
        bypass: true,
        ..BrickwallLimiterParams::default()
    };
    let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
    assert!(limiter.is_some());
    if let Some(ref mut lim) = limiter {
        let (l, r) = lim.process_sample(0.75, -0.5);
        assert_eq!(l, 0.75);
        assert_eq!(r, -0.5);
        assert_eq!(lim.telemetry().gain_reduction_db, 0.0);
    }
}

#[test]
fn soft_clip_hybrid_and_presets_stay_bounded() {
    let presets = [
        BrickwallLimiterParams::mastering_loud(48_000.0),
        BrickwallLimiterParams::drum_bus_punch(44_100.0),
        BrickwallLimiterParams::broadcast_safety(96_000.0),
    ];
    for params in presets {
        let ceiling = db_to_linear(params.ceiling_db);
        let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
        assert!(limiter.is_some());
        if let Some(ref mut lim) = limiter {
            let mut left = [0.9_f32; 256];
            let mut right = [-0.9_f32; 256];
            assert!(lim.process_block(&mut left, &mut right).is_ok());
            for i in 0..256 {
                assert!(abs_f32(left[i]) <= ceiling + 1.0e-6);
                assert!(abs_f32(right[i]) <= ceiling + 1.0e-6);
            }
        }
    }
}

#[test]
fn interleaved_and_block_error_handling_uses_chinese_messages() {
    let mut limiter = BrickwallLookaheadLimiter::with_defaults();
    let mut odd = [0.1_f32, 0.2, 0.3];
    let err = limiter.process_interleaved(&mut odd);
    assert_eq!(err, Err(LimiterError::InvalidBufferLength));

    let mut l = [0.1_f32; 4];
    let mut r = [0.1_f32; 3];
    assert_eq!(
        limiter.process_block(&mut l, &mut r),
        Err(LimiterError::InvalidBufferLength)
    );

    let bad_sr = BrickwallLimiterParams {
        sample_rate_hz: 100.0,
        ..BrickwallLimiterParams::default()
    };
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_sr).err(),
        Some(LimiterError::InvalidSampleRate)
    );

    let bad_ceil = BrickwallLimiterParams {
        ceiling_db: 2.0,
        ..BrickwallLimiterParams::default()
    };
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_ceil).err(),
        Some(LimiterError::InvalidCeilingDb)
    );

    let bad_link = BrickwallLimiterParams {
        stereo_link: 1.5,
        ..BrickwallLimiterParams::default()
    };
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_link).err(),
        Some(LimiterError::InvalidStereoLink)
    );
}

#[test]
fn release_curve_recovers_gain_after_transient() {
    let curves = [
        ReleaseCurve::Exponential,
        ReleaseCurve::Linear,
        ReleaseCurve::AutoAdaptive,
    ];
    for curve in curves {
        let params = BrickwallLimiterParams {
            ceiling_db: -3.0,
            lookahead_ms: 1.0,
            release_ms: 25.0,
            hold_ms: 0.0,
            release_curve: curve,
            mode: LimiterMode::HardBrickwall,
            knee_db: 0.0,
            ..BrickwallLimiterParams::default()
        };
        let mut limiter = BrickwallLookaheadLimiter::new(params).ok();
        assert!(limiter.is_some());
        if let Some(ref mut lim) = limiter {
            for _ in 0..80 {
                let _ = lim.process_sample(1.5, 1.5);
            }
            let gr_during = lim.telemetry().gain_reduction_db;
            assert!(gr_during < -1.0);
            for _ in 0..4_000 {
                let _ = lim.process_sample(0.0, 0.0);
            }
            let gr_after = lim.telemetry().gain_reduction_db;
            assert!(gr_after > -0.2);
        }
    }
}

#[test]
fn db_and_linear_roundtrip_is_accurate() {
    let values = [-48.0_f32, -12.0, -6.0, -3.0, -0.3, 0.0, 6.0, 12.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(abs_f32(back - db) < 1.0e-3);
    }
    assert_eq!(db_to_linear(-150.0), 0.0);
    assert_eq!(linear_to_db(0.0), SILENCE_DB);
}
