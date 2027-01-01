use super::*;

#[test]
fn config_validation_and_chinese_errors() {
    let ok_cfg = BrickwallTruePeakConfig::default_config(48_000.0);
    assert!(ok_cfg.is_ok());

    let bad_sr = BrickwallTruePeakConfig::default_config(1_000.0);
    assert_eq!(bad_sr, Err(BrickwallTruePeakError::InvalidSampleRate));
    if let Err(err) = bad_sr {
        assert!(!err.message_zh().is_empty());
        assert!(err.message_zh().contains("采样率"));
    }

    if let Ok(mut cfg) = BrickwallTruePeakConfig::default_config(48_000.0) {
        cfg.ceiling_dbtp = 0.5;
        assert_eq!(
            cfg.validate(),
            Err(BrickwallTruePeakError::InvalidCeilingDb)
        );

        cfg.ceiling_dbtp = -1.0;
        cfg.fast_release_ms = 120.0;
        cfg.slow_release_ms = 80.0;
        assert_eq!(
            cfg.validate(),
            Err(BrickwallTruePeakError::ReleaseOrderInvalid)
        );
    }

    if let Ok(mut cfg) = BrickwallTruePeakConfig::default_config(192_000.0) {
        cfg.lookahead_ms = 5.0;
        assert_eq!(
            cfg.validate(),
            Err(BrickwallTruePeakError::LookaheadTooLong)
        );
    }
}

#[test]
fn presets_are_valid_and_distinct() {
    let p_stream =
        BrickwallTruePeakConfig::from_preset(LimiterPreset::StreamingMinus1Dbtp, 48_000.0);
    let p_bcast =
        BrickwallTruePeakConfig::from_preset(LimiterPreset::BroadcastMinus2Dbtp, 48_000.0);
    let p_cd = BrickwallTruePeakConfig::from_preset(LimiterPreset::CdMasterMinus03Dbtp, 48_000.0);
    let p_tp = BrickwallTruePeakConfig::from_preset(LimiterPreset::TransparentPeak, 48_000.0);
    assert!(p_stream.is_ok());
    assert!(p_bcast.is_ok());
    assert!(p_cd.is_ok());
    assert!(p_tp.is_ok());
    if let (Ok(s), Ok(b), Ok(c)) = (p_stream, p_bcast, p_cd) {
        assert!(b.ceiling_dbtp < s.ceiling_dbtp);
        assert!(s.ceiling_dbtp < c.ceiling_dbtp);
    }
}

#[test]
fn polyphase_4x_detects_intersample_peak_and_dc_unity() {
    let mut det = Polyphase4xDetector::new();
    let mut dc_tp = 0.0f32;
    for _ in 0..32 {
        dc_tp = det.process_sample(0.5);
    }
    assert!((dc_tp - 0.5).abs() < 1.0e-4);

    det.reset();
    let pattern = [0.707_106_77_f32, 0.707_106_77, -0.707_106_77, -0.707_106_77];
    let mut max_tp = 0.0f32;
    for i in 0..64 {
        let tp = det.process_sample(pattern[i % 4]);
        if i >= 16 && tp > max_tp {
            max_tp = tp;
        }
    }
    assert!(max_tp > 0.99);
    assert!(max_tp < 1.01);
    assert_eq!(det.group_delay_samples(), 5);
}

#[test]
fn lookahead_ring_buffer_exact_delay() {
    let ring = LookaheadRingBuffer::new(4);
    assert!(ring.is_ok());
    if let Ok(mut rb) = ring {
        assert_eq!(rb.delay_samples(), 4);
        assert_eq!(rb.push_pop(1.0), 0.0);
        assert_eq!(rb.push_pop(2.0), 0.0);
        assert_eq!(rb.push_pop(3.0), 0.0);
        assert_eq!(rb.push_pop(4.0), 0.0);
        assert_eq!(rb.push_pop(5.0), 1.0);
        assert_eq!(rb.push_pop(6.0), 2.0);
        rb.reset();
        assert_eq!(rb.push_pop(9.0), 0.0);
    }
}

#[test]
fn dual_stage_release_envelope_hold_and_monotonic_recovery() {
    let env_res = DualStageReleaseEnvelope::new(48_000.0, 10.0, 150.0, 0.5, 1.0);
    assert!(env_res.is_ok());
    if let Ok(mut env) = env_res {
        let g0 = env.update_gain(0.25, 0.0);
        assert!((g0 - 0.25).abs() < 1.0e-6);
        assert!(env.hold_remaining() > 0);

        let g_hold = env.update_gain(1.0, 0.0);
        assert!((g_hold - 0.25).abs() < 1.0e-6);

        let mut prev = g_hold;
        for _ in 0..500 {
            let cur = env.update_gain(1.0, 0.0);
            assert!(cur >= prev - 1.0e-7);
            prev = cur;
        }
        assert!(env.fast_gain() > env.slow_gain());
        assert!(env.current_gain() > env.slow_gain());
        assert!(env.current_gain() < env.fast_gain());
    }
}

#[test]
fn absolute_ceiling_clamp_holds_for_hot_signal() {
    let limiter_res =
        BrickwallTruePeakLimiter::from_preset(LimiterPreset::StreamingMinus1Dbtp, 48_000.0);
    assert!(limiter_res.is_ok());
    if let Ok(mut limiter) = limiter_res {
        let ceiling = limiter.config().ceiling_linear();
        let mut left = [0.0f32; 256];
        let mut right = [0.0f32; 256];
        for i in 0..256 {
            let sign = if (i / 2) % 2 == 0 { 1.0 } else { -1.0 };
            left[i] = sign * 2.5;
            right[i] = -sign * 1.8;
        }
        let res = limiter.process_stereo_block(&mut left, &mut right);
        assert!(res.is_ok());
        for i in 0..256 {
            assert!(left[i].is_finite());
            assert!(right[i].is_finite());
            assert!(left[i].abs() <= ceiling + 1.0e-6);
            assert!(right[i].abs() <= ceiling + 1.0e-6);
        }
        let tel = limiter.telemetry();
        assert_eq!(tel.frames_processed, 256);
        assert!(tel.max_gain_reduction_db < -3.0);
        assert!(tel.output_sample_peak <= ceiling + 1.0e-6);
    }
}

#[test]
fn stereo_link_modes_and_interleaved_processing() {
    let cfg_res = BrickwallTruePeakConfig::default_config(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.lookahead_ms = 0.5;
        cfg.hold_ms = 0.0;
        cfg.stereo_link_mode = StereoLinkMode::LinkedMax;
        if let Ok(mut linked) = BrickwallTruePeakLimiter::new(cfg) {
            let mut out_l = 0.0f32;
            let mut out_r = 0.0f32;
            for _ in 0..48 {
                let (l, r) = linked.process_frame(2.0, 0.2);
                out_l = l;
                out_r = r;
            }
            assert!(out_l.abs() <= cfg.ceiling_linear() + 1.0e-6);
            assert!(out_r.abs() < 0.15);
        }

        cfg.stereo_link_mode = StereoLinkMode::Independent;
        if let Ok(mut indep) = BrickwallTruePeakLimiter::new(cfg) {
            let mut out_r = 0.0f32;
            for _ in 0..48 {
                let (_, r) = indep.process_frame(2.0, 0.2);
                out_r = r;
            }
            assert!((out_r - 0.2).abs() < 0.02);
        }

        if let Ok(mut lim) = BrickwallTruePeakLimiter::new(cfg) {
            let mut odd = [0.1f32, 0.2, 0.3];
            assert_eq!(
                lim.process_interleaved_stereo(&mut odd),
                Err(BrickwallTruePeakError::OddInterleavedBuffer)
            );
            let mut even = [0.2f32, -0.2, 1.5, -1.5];
            assert!(lim.process_interleaved_stereo(&mut even).is_ok());
            assert_eq!(lim.telemetry().frames_processed, 2);
        }
    }
}

#[test]
fn non_finite_and_denormal_sanitization() {
    let limiter_res =
        BrickwallTruePeakLimiter::from_preset(LimiterPreset::StreamingMinus1Dbtp, 48_000.0);
    assert!(limiter_res.is_ok());
    if let Ok(mut limiter) = limiter_res {
        let (l1, r1) = limiter.process_frame(f32::NAN, f32::INFINITY);
        assert!(l1.is_finite());
        assert!(r1.is_finite());
        let (l2, r2) = limiter.process_frame(1.0e-30, -1.0e-30);
        assert_eq!(l2, 0.0);
        assert_eq!(r2, 0.0);
        let tel = limiter.telemetry();
        assert_eq!(tel.non_finite_sanitized, 2);
        assert_eq!(tel.denormal_flushed, 2);
    }
}
