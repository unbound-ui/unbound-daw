use super::{
    LimiterConfig, LimiterError, LimiterMeterSnapshot, TruePeakBrickwallLimiter,
    TruePeakDetector4x, db_to_linear, linear_to_db,
};

fn approx_eq(actual: f32, expected: f32, tolerance: f32) -> bool {
    let diff = if actual > expected {
        actual - expected
    } else {
        expected - actual
    };
    diff <= tolerance
}

fn build_limiter(config: LimiterConfig) -> TruePeakBrickwallLimiter {
    match TruePeakBrickwallLimiter::new(config) {
        Ok(limiter) => limiter,
        Err(err) => {
            assert!(false, "初始化限制器失败：{}", err.message());
            loop {}
        }
    }
}

#[test]
fn db_and_linear_conversion_accuracy() {
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-5));
    assert!(approx_eq(db_to_linear(-6.020_6), 0.5, 5.0e-4));
    assert!(approx_eq(db_to_linear(6.020_6), 2.0, 5.0e-4));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1.0e-5));
    assert!(approx_eq(db_to_linear(-140.0), 0.0, 1.0e-6));

    assert!(approx_eq(linear_to_db(1.0), 0.0, 1.0e-4));
    assert!(approx_eq(linear_to_db(0.5), -6.020_6, 1.0e-3));
    assert!(approx_eq(linear_to_db(2.0), 6.020_6, 1.0e-3));
    assert!(approx_eq(linear_to_db(0.0), -140.0, 1.0e-4));
    assert!(approx_eq(linear_to_db(-1.0), 0.0, 1.0e-4));
    assert!(approx_eq(linear_to_db(f32::NAN), -140.0, 1.0e-4));
    assert!(approx_eq(db_to_linear(f32::INFINITY), 0.0, 1.0e-6));
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let base = LimiterConfig::default();
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(LimiterError::InvalidSampleRate));
    assert!(LimiterError::InvalidSampleRate.message().contains("采样率"));

    let mut bad_gain = base;
    bad_gain.input_gain_db = 48.0;
    assert_eq!(bad_gain.validate(), Err(LimiterError::InvalidInputGain));
    assert!(
        LimiterError::InvalidInputGain
            .message()
            .contains("输入增益")
    );

    let mut bad_ceiling = base;
    bad_ceiling.ceiling_dbtp = 0.5;
    assert_eq!(bad_ceiling.validate(), Err(LimiterError::InvalidCeiling));
    assert!(LimiterError::InvalidCeiling.message().contains("天花板"));

    let mut bad_lookahead = base;
    bad_lookahead.lookahead_ms = -1.0;
    assert_eq!(
        bad_lookahead.validate(),
        Err(LimiterError::InvalidLookahead)
    );

    let mut overflow_lookahead = base;
    overflow_lookahead.sample_rate_hz = 192_000.0;
    overflow_lookahead.lookahead_ms = 10.0;
    assert_eq!(
        overflow_lookahead.validate(),
        Err(LimiterError::LookaheadExceedsCapacity)
    );
    assert!(
        LimiterError::LookaheadExceedsCapacity
            .message()
            .contains("前瞻样本数")
    );

    let mut bad_release = base;
    bad_release.fast_release_ms = 300.0;
    bad_release.slow_release_ms = 100.0;
    assert_eq!(
        bad_release.validate(),
        Err(LimiterError::InvalidReleaseRange)
    );

    let mut bad_auto = base;
    bad_auto.auto_release_amount = 1.5;
    assert_eq!(
        bad_auto.validate(),
        Err(LimiterError::InvalidAutoReleaseAmount)
    );

    let mut bad_link = base;
    bad_link.stereo_link = -0.1;
    assert_eq!(bad_link.validate(), Err(LimiterError::InvalidStereoLink));

    let mut bad_meter = base;
    bad_meter.meter_release_ms = 5.0;
    assert_eq!(bad_meter.validate(), Err(LimiterError::InvalidMeterRelease));
}

#[test]
fn oversampler_4x_detects_inter_sample_true_peak() {
    let mut detector = TruePeakDetector4x::new();
    let mut max_sample_peak = 0.0_f32;
    let mut max_true_peak = 0.0_f32;

    let mut idx = 0;
    while idx < 128 {
        let phase = (idx as f32) * core::f32::consts::FRAC_PI_2 + core::f32::consts::FRAC_PI_4;
        let sample = phase.sin();
        let abs_sample = if sample < 0.0 { -sample } else { sample };
        if abs_sample > max_sample_peak {
            max_sample_peak = abs_sample;
        }
        let result = detector.process_sample(sample);
        if idx >= 16 && result.true_peak_linear > max_true_peak {
            max_true_peak = result.true_peak_linear;
        }
        idx += 1;
    }

    assert!(max_sample_peak < 0.72);
    assert!(max_true_peak > 0.99);
    assert!(approx_eq(max_true_peak, 1.0, 0.02));
}

#[test]
fn oversampler_4x_dc_gain_is_unity() {
    let mut detector = TruePeakDetector4x::new();
    let mut last = detector.process_sample(0.0);
    let mut idx = 0;
    while idx < 32 {
        last = detector.process_sample(0.75);
        idx += 1;
    }
    assert!(approx_eq(last.true_peak_linear, 0.75, 1.0e-5));
    let mut p = 0;
    while p < LimiterConfig::oversample_factor() {
        assert!(approx_eq(last.phase_samples[p], 0.75, 1.0e-5));
        p += 1;
    }
}

#[test]
fn brickwall_limiter_enforces_ceiling_on_hot_transients() {
    let mut cfg = LimiterConfig::mastering_streaming_default(48_000.0);
    cfg.ceiling_dbtp = -1.0;
    cfg.input_gain_db = 9.0;
    cfg.lookahead_ms = 2.0;

    let mut limiter = build_limiter(cfg);
    let ceiling_linear = db_to_linear(cfg.ceiling_dbtp);
    let mut peak_out = 0.0_f32;

    let mut idx = 0;
    while idx < 4_800 {
        let env = if (idx % 600) < 40 { 1.0 } else { 0.15 };
        let t = (idx as f32) * 2.0 * core::f32::consts::PI * 1_000.0 / 48_000.0;
        let sample = env * t.sin();
        let (out_l, out_r) = limiter.process_frame(sample, sample);
        let mag_l = if out_l < 0.0 { -out_l } else { out_l };
        let mag_r = if out_r < 0.0 { -out_r } else { out_r };
        if mag_l > peak_out {
            peak_out = mag_l;
        }
        if mag_r > peak_out {
            peak_out = mag_r;
        }
        idx += 1;
    }

    assert!(peak_out <= ceiling_linear + 1.0e-5);
    let snapshot = limiter.meter_snapshot();
    assert!(snapshot.max_gain_reduction_db < -5.0);
    assert!(snapshot.max_output_true_peak_dbtp <= cfg.ceiling_dbtp + 0.15);
}

#[test]
fn brickwall_limiter_catches_inter_sample_peaks_above_ceiling() {
    let mut cfg = LimiterConfig::mastering_streaming_default(48_000.0);
    cfg.ceiling_dbtp = -1.0;
    cfg.input_gain_db = 0.0;
    cfg.lookahead_ms = 2.0;

    let mut limiter = build_limiter(cfg);
    let mut idx = 0;
    while idx < 1_024 {
        let phase = (idx as f32) * core::f32::consts::FRAC_PI_2 + core::f32::consts::FRAC_PI_4;
        let sample = 0.99 * phase.sin();
        let _ = limiter.process_frame(sample, sample);
        idx += 1;
    }

    let snapshot = limiter.meter_snapshot();
    assert!(snapshot.max_gain_reduction_db < -0.5);
    assert!(snapshot.max_output_true_peak_dbtp <= cfg.ceiling_dbtp + 0.15);
}

#[test]
fn stereo_link_and_dual_mono_behave_distinctly() {
    let mut linked_cfg = LimiterConfig::mastering_streaming_default(48_000.0);
    linked_cfg.ceiling_dbtp = -6.0;
    linked_cfg.stereo_link = 1.0;
    linked_cfg.lookahead_ms = 1.0;

    let mut unlinked_cfg = linked_cfg;
    unlinked_cfg.stereo_link = 0.0;

    let mut linked = build_limiter(linked_cfg);
    let mut unlinked = build_limiter(unlinked_cfg);

    let mut linked_r_peak = 0.0_f32;
    let mut unlinked_r_peak = 0.0_f32;

    let mut idx = 0;
    while idx < 1_200 {
        let t = (idx as f32) * 2.0 * core::f32::consts::PI * 500.0 / 48_000.0;
        let left_in = 0.95 * t.sin();
        let right_in = 0.20 * t.sin();

        let (_, l_out_r) = linked.process_frame(left_in, right_in);
        let (_, u_out_r) = unlinked.process_frame(left_in, right_in);

        if idx > 200 {
            let abs_lr = if l_out_r < 0.0 { -l_out_r } else { l_out_r };
            let abs_ur = if u_out_r < 0.0 { -u_out_r } else { u_out_r };
            if abs_lr > linked_r_peak {
                linked_r_peak = abs_lr;
            }
            if abs_ur > unlinked_r_peak {
                unlinked_r_peak = abs_ur;
            }
        }
        idx += 1;
    }

    assert!(approx_eq(unlinked_r_peak, 0.20, 0.02));
    assert!(linked_r_peak < unlinked_r_peak * 0.65);

    let snap_linked = linked.meter_snapshot();
    let snap_unlinked = unlinked.meter_snapshot();
    assert!(approx_eq(
        snap_linked.gain_reduction_db_l,
        snap_linked.gain_reduction_db_r,
        0.05
    ));
    assert!(snap_unlinked.gain_reduction_db_l < -3.0);
    assert!(approx_eq(snap_unlinked.gain_reduction_db_r, 0.0, 0.05));
}

#[test]
fn program_dependent_auto_release_adapts_between_transient_and_sustained() {
    let mut cfg = LimiterConfig::mastering_streaming_default(48_000.0);
    cfg.ceiling_dbtp = -6.0;
    cfg.fast_release_ms = 20.0;
    cfg.slow_release_ms = 400.0;
    cfg.auto_release_amount = 1.0;
    cfg.lookahead_ms = 1.0;

    let mut transient_limiter = build_limiter(cfg);
    let mut idx = 0;
    while idx < 64 {
        let _ = transient_limiter.process_frame(1.0, 1.0);
        idx += 1;
    }
    let transient_rel = transient_limiter.meter_snapshot().effective_release_ms;

    let mut sustained_limiter = build_limiter(cfg);
    let mut s_idx = 0;
    while s_idx < 8_000 {
        let _ = sustained_limiter.process_frame(1.0, 1.0);
        s_idx += 1;
    }
    let sustained_rel = sustained_limiter.meter_snapshot().effective_release_ms;

    assert!(sustained_rel > transient_rel + 120.0);
    assert!(transient_rel < 120.0);
    assert!(sustained_rel > 250.0);
}

#[test]
fn bypass_preserves_latency_alignment_and_zeroes_gr_meter() {
    let mut cfg = LimiterConfig::mastering_streaming_default(48_000.0);
    cfg.ceiling_dbtp = -6.0;
    cfg.lookahead_ms = 1.0;

    let mut limiter = build_limiter(cfg);
    limiter.set_bypass(true);
    assert!(limiter.is_bypassed());

    let latency = limiter.latency_samples();
    assert_eq!(
        latency,
        cfg.lookahead_samples() + LimiterConfig::fir_group_delay_samples()
    );

    let mut impulse_hit = None;
    let mut idx = 0;
    while idx < latency + 32 {
        let input = if idx == 0 { 0.9 } else { 0.0 };
        let (out_l, out_r) = limiter.process_frame(input, input);
        if out_l > 0.5 && out_r > 0.5 {
            impulse_hit = Some(idx);
        }
        idx += 1;
    }

    assert_eq!(impulse_hit, Some(latency));
    let snapshot = limiter.meter_snapshot();
    assert!(!snapshot.is_limiting);
    assert!(approx_eq(snapshot.gain_reduction_db, 0.0, 1.0e-5));
}

#[test]
fn block_and_interleaved_apis_validate_lengths_and_match_frame_processing() {
    let cfg = LimiterConfig::transparent_bus_default(48_000.0);
    let mut lim_a = build_limiter(cfg);
    let mut lim_b = build_limiter(cfg);
    let mut lim_c = build_limiter(cfg);

    let mut bad_l = [0.0_f32; 4];
    let mut bad_r = [0.0_f32; 3];
    assert_eq!(
        lim_a.process_block_in_place(&mut bad_l, &mut bad_r),
        Err(LimiterError::MismatchedChannelBuffers)
    );

    let mut bad_interleaved = [0.0_f32; 5];
    assert_eq!(
        lim_a.process_interleaved_in_place(&mut bad_interleaved),
        Err(LimiterError::InvalidInterleavedLength)
    );

    let mut in_l = [0.0_f32; 64];
    let mut in_r = [0.0_f32; 64];
    let mut interleaved = [0.0_f32; 128];
    let mut idx = 0;
    while idx < 64 {
        let v_l = ((idx as f32) * 0.2).sin() * 1.2;
        let v_r = ((idx as f32) * 0.31).cos() * 1.1;
        in_l[idx] = v_l;
        in_r[idx] = v_r;
        interleaved[idx * 2] = v_l;
        interleaved[idx * 2 + 1] = v_r;
        idx += 1;
    }

    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    assert!(
        lim_a
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert!(lim_b.process_block_in_place(&mut ip_l, &mut ip_r).is_ok());
    assert!(lim_c.process_interleaved_in_place(&mut interleaved).is_ok());

    let mut check = 0;
    while check < 64 {
        assert!(approx_eq(out_l[check], ip_l[check], 1.0e-6));
        assert!(approx_eq(out_r[check], ip_r[check], 1.0e-6));
        assert!(approx_eq(out_l[check], interleaved[check * 2], 1.0e-6));
        assert!(approx_eq(out_r[check], interleaved[check * 2 + 1], 1.0e-6));
        check += 1;
    }
}

#[test]
fn handles_non_finite_inputs_and_supports_reset_and_live_updates() {
    let cfg = LimiterConfig::aggressive_loudness_default(48_000.0);
    let mut limiter = build_limiter(cfg);

    let (l1, r1) = limiter.process_frame(f32::NAN, f32::INFINITY);
    let (l2, r2) = limiter.process_frame(f32::NEG_INFINITY, 0.5);
    assert!(l1.is_finite());
    assert!(r1.is_finite());
    assert!(l2.is_finite());
    assert!(r2.is_finite());

    assert!(limiter.set_ceiling_dbtp(-2.0).is_ok());
    assert!(limiter.set_input_gain_db(2.0).is_ok());
    assert!(limiter.set_stereo_link(0.5).is_ok());
    assert!(limiter.set_auto_release_amount(0.4).is_ok());
    assert_eq!(
        limiter.set_ceiling_dbtp(1.0),
        Err(LimiterError::InvalidCeiling)
    );

    limiter.reset_peak_hold();
    limiter.reset();
    let silent = limiter.meter_snapshot();
    assert_eq!(silent.safety_clamp_events, 0);
    assert!(approx_eq(silent.gain_reduction_db, 0.0, 1.0e-6));
    assert_eq!(LimiterMeterSnapshot::silent().max_gain_reduction_db, 0.0);
}
