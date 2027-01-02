use super::*;

#[test]
fn config_validation_accepts_defaults_and_rejects_out_of_range() -> Result<(), &'static str> {
    LimiterConfig::default_mastering()
        .validate()
        .map_err(|e| e.message_zh())?;
    LimiterConfig::default_broadcast()
        .validate()
        .map_err(|e| e.message_zh())?;
    LimiterConfig::default_transparent()
        .validate()
        .map_err(|e| e.message_zh())?;

    let mut bad = LimiterConfig::default_mastering();
    bad.sample_rate_hz = 0.0;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidSampleRate));

    bad = LimiterConfig::default_mastering();
    bad.channels = 0;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidChannelCount));

    bad = LimiterConfig::default_mastering();
    bad.channels = 9;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidChannelCount));

    bad = LimiterConfig::default_mastering();
    bad.lookahead_ms = 0.01;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidLookahead));

    bad = LimiterConfig::default_mastering();
    bad.ceiling_dbtp = 1.0;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidCeiling));

    bad = LimiterConfig::default_mastering();
    bad.threshold_db = 2.0;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidThreshold));

    bad = LimiterConfig::default_mastering();
    bad.input_drive_db = 30.0;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidInputDrive));

    bad = LimiterConfig::default_mastering();
    bad.release_ms = 0.2;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidRelease));

    bad = LimiterConfig::default_mastering();
    bad.hold_ms = 100.0;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidHold));

    bad = LimiterConfig::default_mastering();
    bad.stereo_link = 1.5;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidStereoLink));

    bad = LimiterConfig::default_mastering();
    bad.auto_release_blend = -0.1;
    assert_eq!(bad.validate(), Err(LimiterError::InvalidAutoReleaseBlend));

    assert_eq!(
        OversampleFactor::try_from_u8(3),
        Err(LimiterError::InvalidOversampleFactor)
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        LimiterError::InvalidSampleRate,
        LimiterError::InvalidChannelCount,
        LimiterError::InvalidLookahead,
        LimiterError::InvalidCeiling,
        LimiterError::InvalidThreshold,
        LimiterError::InvalidInputDrive,
        LimiterError::InvalidRelease,
        LimiterError::InvalidHold,
        LimiterError::InvalidStereoLink,
        LimiterError::InvalidAutoReleaseBlend,
        LimiterError::InvalidOversampleFactor,
        LimiterError::BufferLengthMismatch,
        LimiterError::NonFiniteInput,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn brickwall_ceiling_never_exceeded_on_hot_step_impulse() -> Result<(), &'static str> {
    let mut cfg = LimiterConfig::default_mastering();
    cfg.ceiling_dbtp = -1.0;
    cfg.threshold_db = -1.0;
    cfg.input_drive_db = 12.0;
    cfg.lookahead_ms = 2.0;
    cfg.dc_block_enabled = false;
    let ceiling_lin = db_to_linear(cfg.ceiling_dbtp);

    let mut limiter = LookaheadBrickwallTruePeakLimiter::new(cfg).map_err(|e| e.message_zh())?;
    let mut max_out = 0.0_f32;
    let mut out = [0.0_f32; 2];

    for i in 0..512 {
        let s = if i == 10 || i == 100 {
            1.5
        } else if i > 100 && i < 200 {
            -0.9
        } else {
            0.05
        };
        limiter
            .process_frame(&[s, -s * 0.8], &mut out)
            .map_err(|e| e.message_zh())?;
        for v in out {
            assert!(v.is_finite());
            let a = abs_f32(v);
            if a > max_out {
                max_out = a;
            }
        }
    }

    assert!(max_out <= ceiling_lin + 1.0e-6);
    let tel = limiter.telemetry();
    assert!(tel.max_gain_reduction_db > 10.0);
    assert!(tel.limited_sample_count > 0);
    Ok(())
}

#[test]
fn true_peak_4x_detects_inter_sample_peaks() -> Result<(), &'static str> {
    let mut cfg = LimiterConfig::default_mastering();
    cfg.ceiling_dbtp = -1.0;
    cfg.threshold_db = -1.0;
    cfg.oversample = OversampleFactor::X4;
    cfg.dc_block_enabled = false;
    let ceiling_lin = db_to_linear(cfg.ceiling_dbtp);

    let mut limiter = LookaheadBrickwallTruePeakLimiter::new(cfg).map_err(|e| e.message_zh())?;
    let pattern = [0.85_f32, 0.85_f32, -0.85_f32, -0.85_f32];
    let mut out = [0.0_f32; 2];
    let mut max_out = 0.0_f32;

    for i in 0..400 {
        let s = pattern[i % 4];
        limiter
            .process_frame(&[s, s], &mut out)
            .map_err(|e| e.message_zh())?;
        for v in out {
            let a = abs_f32(v);
            if a > max_out {
                max_out = a;
            }
        }
    }

    let tel = limiter.telemetry();
    assert!(tel.inter_sample_peak_detected);
    assert!(tel.input_peak_dbtp > -0.5);
    assert!(max_out <= ceiling_lin + 1.0e-6);
    Ok(())
}

#[test]
fn quiet_signal_passes_through_without_gain_reduction() -> Result<(), &'static str> {
    let mut cfg = LimiterConfig::default_transparent();
    cfg.dc_block_enabled = false;
    cfg.lookahead_ms = 1.0;
    let latency = ms_to_samples(cfg.lookahead_ms, cfg.sample_rate_hz).max(1);

    let mut limiter = LookaheadBrickwallTruePeakLimiter::new(cfg).map_err(|e| e.message_zh())?;
    assert_eq!(limiter.latency_samples(), latency);

    let mut input = [0.0_f32; 160];
    for (i, item) in input.iter_mut().enumerate() {
        *item = if i % 4 == 0 { 0.1 } else { -0.05 };
    }

    let mut out = [0.0_f32; 2];
    for (i, &s) in input.iter().enumerate() {
        limiter
            .process_frame(&[s, -s], &mut out)
            .map_err(|e| e.message_zh())?;
        if i >= latency {
            let delayed_in = input[i - latency];
            assert!(abs_f32(out[0] - delayed_in) < 1.0e-5);
            assert!(abs_f32(out[1] + delayed_in) < 1.0e-5);
        }
    }

    let tel = limiter.telemetry();
    assert_eq!(tel.limited_sample_count, 0);
    assert!(tel.max_gain_reduction_db < 1.0e-4);
    Ok(())
}

#[test]
fn stereo_link_controls_channel_coupling() -> Result<(), &'static str> {
    let mut cfg_linked = LimiterConfig::default_mastering();
    cfg_linked.stereo_link = 1.0;
    cfg_linked.dc_block_enabled = false;
    cfg_linked.lookahead_ms = 1.0;

    let mut cfg_unlinked = cfg_linked;
    cfg_unlinked.stereo_link = 0.0;

    let mut linked =
        LookaheadBrickwallTruePeakLimiter::new(cfg_linked).map_err(|e| e.message_zh())?;
    let mut unlinked =
        LookaheadBrickwallTruePeakLimiter::new(cfg_unlinked).map_err(|e| e.message_zh())?;

    let mut out_l = [0.0_f32; 2];
    let mut out_u = [0.0_f32; 2];
    let latency = linked.latency_samples();

    for i in 0..(latency + 20) {
        let left = if i < 10 { 2.0 } else { 0.1 };
        let right = 0.2;
        linked
            .process_frame(&[left, right], &mut out_l)
            .map_err(|e| e.message_zh())?;
        unlinked
            .process_frame(&[left, right], &mut out_u)
            .map_err(|e| e.message_zh())?;
    }

    assert!(abs_f32(out_l[1]) < abs_f32(out_u[1]));
    Ok(())
}

#[test]
fn interleaved_and_planar_match_frame_processing() -> Result<(), &'static str> {
    let cfg = LimiterConfig::default_broadcast();
    let mut lim_frame = LookaheadBrickwallTruePeakLimiter::new(cfg).map_err(|e| e.message_zh())?;
    let mut lim_inter = LookaheadBrickwallTruePeakLimiter::new(cfg).map_err(|e| e.message_zh())?;
    let mut lim_planar = LookaheadBrickwallTruePeakLimiter::new(cfg).map_err(|e| e.message_zh())?;

    let frames = 64_usize;
    let mut l_in = [0.0_f32; 64];
    let mut r_in = [0.0_f32; 64];
    let mut interleaved_in = [0.0_f32; 128];
    for i in 0..frames {
        let phase = (i as f32) * 0.21;
        l_in[i] = ((phase - 3.0).max(-1.0).min(1.0)) * 0.9;
        r_in[i] = ((i % 7) as f32 - 3.0) * 0.35;
        interleaved_in[i * 2] = l_in[i];
        interleaved_in[i * 2 + 1] = r_in[i];
    }

    let mut frame_out = [0.0_f32; 128];
    for i in 0..frames {
        lim_frame
            .process_frame(&[l_in[i], r_in[i]], &mut frame_out[i * 2..i * 2 + 2])
            .map_err(|e| e.message_zh())?;
    }

    let mut inter_out = [0.0_f32; 128];
    lim_inter
        .process_interleaved(&interleaved_in, &mut inter_out)
        .map_err(|e| e.message_zh())?;

    let mut l_out = [0.0_f32; 64];
    let mut r_out = [0.0_f32; 64];
    let in_slices: [&[f32]; 2] = [&l_in, &r_in];
    let mut out_slices: [&mut [f32]; 2] = [&mut l_out, &mut r_out];
    lim_planar
        .process_planar(&in_slices, &mut out_slices)
        .map_err(|e| e.message_zh())?;

    for i in 0..frames {
        assert!(abs_f32(frame_out[i * 2] - inter_out[i * 2]) < 1.0e-7);
        assert!(abs_f32(frame_out[i * 2 + 1] - inter_out[i * 2 + 1]) < 1.0e-7);
        assert!(abs_f32(frame_out[i * 2] - l_out[i]) < 1.0e-7);
        assert!(abs_f32(frame_out[i * 2 + 1] - r_out[i]) < 1.0e-7);
    }
    Ok(())
}

#[test]
fn non_finite_and_length_mismatch_return_errors() -> Result<(), &'static str> {
    let mut limiter = LookaheadBrickwallTruePeakLimiter::new(LimiterConfig::default_mastering())
        .map_err(|e| e.message_zh())?;
    let mut out = [0.0_f32; 2];

    assert_eq!(
        limiter.process_frame(&[f32::NAN, 0.0], &mut out),
        Err(LimiterError::NonFiniteInput)
    );
    assert_eq!(
        limiter.process_frame(&[f32::INFINITY, 0.0], &mut out),
        Err(LimiterError::NonFiniteInput)
    );
    assert_eq!(
        limiter.process_frame(&[0.0], &mut out),
        Err(LimiterError::BufferLengthMismatch)
    );
    assert_eq!(
        limiter.process_interleaved(&[0.0, 0.0, 0.0], &mut [0.0, 0.0, 0.0]),
        Err(LimiterError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn reset_and_update_config_work_cleanly() -> Result<(), &'static str> {
    let mut limiter = LookaheadBrickwallTruePeakLimiter::new(LimiterConfig::default_mastering())
        .map_err(|e| e.message_zh())?;
    let mut out = [0.0_f32; 2];
    for _ in 0..200 {
        limiter
            .process_frame(&[1.4, -1.4], &mut out)
            .map_err(|e| e.message_zh())?;
    }
    assert!(limiter.telemetry().processed_frames == 200);
    assert!(limiter.telemetry().max_gain_reduction_db > 0.0);

    limiter.reset();
    let tel = limiter.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.limited_sample_count, 0);
    assert_eq!(tel.max_gain_reduction_db, 0.0);

    let mut next_cfg = LimiterConfig::default_broadcast();
    next_cfg.channels = 4;
    limiter
        .update_config(next_cfg)
        .map_err(|e| e.message_zh())?;
    assert_eq!(limiter.config().channels, 4);

    let mut quad_out = [0.0_f32; 4];
    limiter
        .process_frame(&[0.2, -0.2, 0.3, -0.3], &mut quad_out)
        .map_err(|e| e.message_zh())?;
    limiter
        .flush_frame(&mut quad_out)
        .map_err(|e| e.message_zh())?;
    Ok(())
}

#[test]
fn math_helpers_accuracy_and_stability() {
    assert!(abs_f32(db_to_linear(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_linear(-6.020_6) - 0.5) < 1.0e-4);
    assert!(abs_f32(db_to_linear(6.020_6) - 2.0) < 1.0e-3);
    assert!(abs_f32(linear_to_db(1.0)) < 1.0e-4);
    assert!(abs_f32(linear_to_db(0.5) + 6.020_6) < 1.0e-2);
    assert_eq!(db_to_linear(-200.0), 0.0);
    assert_eq!(linear_to_db(0.0), FLOOR_DB);
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
}
