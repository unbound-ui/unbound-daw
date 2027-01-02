use super::{
    DelayDiffusionError, DelayTapConfig, DiffusionConfig, FeedbackDampingConfig,
    FeedbackRoutingMode, InterpolationMode, MultiTapPingPongDelayDiffusionDsp,
    PingPongDelayDiffusionConfig, SaturationConfig, SaturationMode, StereoFrame, exp_approx,
    sqrt_approx, tanh_approx,
};

fn assert_ok<T>(res: Result<T, DelayDiffusionError>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期成功但返回错误: {}", err.message());
            loop {}
        }
    }
}

fn assert_err_eq<T>(res: Result<T, DelayDiffusionError>, expected: DelayDiffusionError) {
    match res {
        Ok(_) => assert!(false, "预期返回错误 {:?}", expected),
        Err(actual) => assert_eq!(actual, expected),
    }
}

fn rms_slice(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &s in samples {
        let v = s as f64;
        sum += v * v;
    }
    (sum / (samples.len() as f64)).sqrt() as f32
}

#[test]
fn elementary_math_approximations_stay_accurate() {
    for x in [0.0_f32, 0.25, 0.5, 1.0, 2.0, 9.0, 16.0, 144.0] {
        assert!((sqrt_approx(x) - x.sqrt()).abs() < 1.0e-5);
    }
    for x in [-10.0_f32, -2.5, -0.5, 0.0, 0.5, 1.0, 3.0] {
        let exact = x.exp();
        let rel = (exp_approx(x) - exact).abs() / exact.max(1.0e-6);
        assert!(rel < 1.0e-4);
    }
    for x in [-5.0_f32, -1.5, -0.3, 0.0, 0.3, 1.5, 5.0] {
        assert!((tanh_approx(x) - x.tanh()).abs() < 1.0e-4);
    }
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let all_errors = [
        DelayDiffusionError::InvalidSampleRate,
        DelayDiffusionError::InvalidDelayTime,
        DelayDiffusionError::InvalidFeedback,
        DelayDiffusionError::InvalidCrossFeedback,
        DelayDiffusionError::InvalidInputPingPan,
        DelayDiffusionError::InvalidDampingFrequency,
        DelayDiffusionError::InvalidDiffusionAmount,
        DelayDiffusionError::InvalidDiffusionMix,
        DelayDiffusionError::InvalidDiffusionSizeScale,
        DelayDiffusionError::InvalidStereoWidth,
        DelayDiffusionError::InvalidDryWetMix,
        DelayDiffusionError::InvalidSaturationDrive,
        DelayDiffusionError::InvalidSaturationCeiling,
        DelayDiffusionError::InvalidTapCount,
        DelayDiffusionError::InvalidTapConfig,
        DelayDiffusionError::InvalidChannelBufferLength,
        DelayDiffusionError::InvalidInterleavedBufferLength,
    ];
    for err in all_errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let base = PingPongDelayDiffusionConfig::default_at_sample_rate(48_000.0);
    assert!(MultiTapPingPongDelayDiffusionDsp::validate_config(&base).is_ok());

    let mut cases: [(PingPongDelayDiffusionConfig, DelayDiffusionError); 15] = [
        (base, DelayDiffusionError::InvalidSampleRate),
        (base, DelayDiffusionError::InvalidDelayTime),
        (base, DelayDiffusionError::InvalidFeedback),
        (base, DelayDiffusionError::InvalidCrossFeedback),
        (base, DelayDiffusionError::InvalidInputPingPan),
        (base, DelayDiffusionError::InvalidDampingFrequency),
        (base, DelayDiffusionError::InvalidDiffusionAmount),
        (base, DelayDiffusionError::InvalidDiffusionMix),
        (base, DelayDiffusionError::InvalidDiffusionSizeScale),
        (base, DelayDiffusionError::InvalidStereoWidth),
        (base, DelayDiffusionError::InvalidDryWetMix),
        (base, DelayDiffusionError::InvalidSaturationDrive),
        (base, DelayDiffusionError::InvalidSaturationCeiling),
        (base, DelayDiffusionError::InvalidTapCount),
        (base, DelayDiffusionError::InvalidTapConfig),
    ];
    cases[0].0.sample_rate_hz = 1_000.0;
    cases[1].0.base_delay_left_ms = 500.0;
    cases[2].0.feedback = 1.05;
    cases[3].0.cross_feedback = -0.1;
    cases[4].0.input_ping_pan = 1.5;
    cases[5].0.damping.highpass_hz = 4_000.0;
    cases[5].0.damping.lowpass_hz = 2_000.0;
    cases[6].0.diffusion.amount = 0.95;
    cases[7].0.diffusion.mix = 1.2;
    cases[8].0.diffusion.size_scale = 0.1;
    cases[9].0.stereo_width = 2.5;
    cases[10].0.dry_wet = -0.01;
    cases[11].0.saturation.drive = 20.0;
    cases[12].0.saturation.ceiling = 0.05;
    cases[13].0.tap_count = 9;
    cases[14].0.tap_count = 1;
    cases[14].0.taps[0] = DelayTapConfig::new(10.0, 3.5, 0.0);

    for (cfg, expected) in cases {
        assert_err_eq(MultiTapPingPongDelayDiffusionDsp::new(cfg), expected);
    }
}

#[test]
fn classic_ping_pong_alternates_left_and_right_channels() {
    let sr = 48_000.0;
    let delay_samples = 48usize;
    let delay_ms = (delay_samples as f32) * 1000.0 / sr;
    let mut cfg = PingPongDelayDiffusionConfig::classic_ping_pong(sr, delay_ms);
    cfg.feedback = 0.6;
    cfg.dry_wet = 1.0;
    cfg.damping = FeedbackDampingConfig::bypassed();
    cfg.diffusion = DiffusionConfig::bypassed();
    cfg.saturation = SaturationConfig::bypassed();

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    for idx in 0..256 {
        let inp = if idx == 0 {
            StereoFrame::new(1.0, 0.0)
        } else {
            StereoFrame::silence()
        };
        let out = dsp.process_frame(inp);
        out_l[idx] = out.left;
        out_r[idx] = out.right;
    }

    assert!((out_l[delay_samples] - 1.0).abs() < 1.0e-4);
    assert!(out_r[delay_samples].abs() < 1.0e-5);
    assert!(out_l[delay_samples * 2].abs() < 1.0e-5);
    assert!((out_r[delay_samples * 2] - 0.6).abs() < 1.0e-4);
    assert!((out_l[delay_samples * 3] - 0.36).abs() < 1.0e-4);
    assert!(out_r[delay_samples * 3].abs() < 1.0e-5);
    assert!(out_l[delay_samples * 4].abs() < 1.0e-5);
    assert!((out_r[delay_samples * 4] - 0.216).abs() < 1.0e-4);
}

#[test]
fn fractional_delay_linear_and_cubic_interpolation_match_sub_sample_shift() {
    let sr = 48_000.0;
    let delay_samples = 16.5_f32;
    let delay_ms = delay_samples * 1000.0 / sr;

    let mut cfg_lin = PingPongDelayDiffusionConfig::classic_ping_pong(sr, delay_ms);
    cfg_lin.routing = FeedbackRoutingMode::DualMono;
    cfg_lin.interpolation = InterpolationMode::Linear;
    cfg_lin.feedback = 0.0;
    cfg_lin.input_ping_pan = 0.0;
    cfg_lin.dry_wet = 1.0;
    cfg_lin.damping = FeedbackDampingConfig::bypassed();
    cfg_lin.diffusion = DiffusionConfig::bypassed();
    cfg_lin.saturation = SaturationConfig::bypassed();

    let mut cfg_cub = cfg_lin;
    cfg_cub.interpolation = InterpolationMode::CubicHermite;

    let mut dsp_lin = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg_lin));
    let mut dsp_cub = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg_cub));

    let freq = 1000.0_f32;
    let mut err_lin = 0.0_f32;
    let mut err_cub = 0.0_f32;
    for n in 0..128 {
        let phase = core::f32::consts::TAU * freq * (n as f32) / sr;
        let x = phase.sin();
        let yl = dsp_lin.process_frame(StereoFrame::new(x, x)).left;
        let yc = dsp_cub.process_frame(StereoFrame::new(x, x)).left;
        if n >= 32 {
            let expected_phase = core::f32::consts::TAU * freq * ((n as f32) - delay_samples) / sr;
            let expected = expected_phase.sin();
            err_lin += (yl - expected).abs();
            err_cub += (yc - expected).abs();
        }
    }

    assert!(err_lin < 0.5);
    assert!(err_cub < err_lin);
    assert!(err_cub < 0.05);
}

#[test]
fn multi_tap_panning_produces_expected_stereo_positions() {
    let sr = 48_000.0;
    let mut cfg = PingPongDelayDiffusionConfig::default_at_sample_rate(sr);
    cfg.base_delay_left_ms = 20.0;
    cfg.base_delay_right_ms = 20.0;
    cfg.routing = FeedbackRoutingMode::DualMono;
    cfg.feedback = 0.0;
    cfg.dry_wet = 1.0;
    cfg.damping = FeedbackDampingConfig::bypassed();
    cfg.diffusion = DiffusionConfig::bypassed();
    cfg.saturation = SaturationConfig::bypassed();
    cfg.tap_count = 2;
    cfg.taps[0] = DelayTapConfig::new(5.0, 0.8, -1.0);
    cfg.taps[1] = DelayTapConfig::new(10.0, 0.8, 1.0);

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    let tap0_idx = (5.0_f32 * 0.001 * sr) as usize;
    let tap1_idx = (10.0_f32 * 0.001 * sr) as usize;

    let mut out_l = [0.0_f32; 600];
    let mut out_r = [0.0_f32; 600];
    for idx in 0..600 {
        let inp = if idx == 0 {
            StereoFrame::new(1.0, 1.0)
        } else {
            StereoFrame::silence()
        };
        let out = dsp.process_frame(inp);
        out_l[idx] = out.left;
        out_r[idx] = out.right;
    }

    assert!((out_l[tap0_idx] - 0.8).abs() < 1.0e-3);
    assert!(out_r[tap0_idx].abs() < 1.0e-4);
    assert!(out_l[tap1_idx].abs() < 1.0e-4);
    assert!((out_r[tap1_idx] - 0.8).abs() < 1.0e-3);
}

#[test]
fn feedback_damping_attenuates_high_frequencies_and_dc_offset() {
    let sr = 48_000.0;
    let mut cfg_undamped = PingPongDelayDiffusionConfig::classic_ping_pong(sr, 5.0);
    cfg_undamped.routing = FeedbackRoutingMode::DualMono;
    cfg_undamped.input_ping_pan = 0.0;
    cfg_undamped.feedback = 0.8;
    cfg_undamped.dry_wet = 1.0;
    cfg_undamped.damping = FeedbackDampingConfig::bypassed();
    cfg_undamped.diffusion = DiffusionConfig::bypassed();
    cfg_undamped.saturation = SaturationConfig::bypassed();

    let mut cfg_damped = cfg_undamped;
    cfg_damped.damping = FeedbackDampingConfig {
        highpass_hz: 300.0,
        lowpass_hz: 2_000.0,
        enabled: true,
    };

    let mut dsp_undamped = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg_undamped));
    let mut dsp_damped = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg_damped));

    let mut tail_undamped = [0.0_f32; 1200];
    let mut tail_damped = [0.0_f32; 1200];
    for idx in 0..1200 {
        let hi_sig = if idx < 128 {
            if (idx & 1) == 0 { 0.5 } else { -0.5 }
        } else {
            0.0
        };
        tail_undamped[idx] = dsp_undamped
            .process_frame(StereoFrame::new(hi_sig, hi_sig))
            .left;
        tail_damped[idx] = dsp_damped
            .process_frame(StereoFrame::new(hi_sig, hi_sig))
            .left;
    }

    let rms_undamped = rms_slice(&tail_undamped[480..]);
    let rms_damped = rms_slice(&tail_damped[480..]);
    assert!(rms_damped < rms_undamped * 0.25);

    dsp_damped.reset();
    let mut dc_tail = 0.0_f32;
    for idx in 0..1600 {
        let dc_in = if idx < 240 { 0.5 } else { 0.0 };
        let out = dsp_damped.process_frame(StereoFrame::new(dc_in, dc_in));
        if idx >= 1200 {
            dc_tail += out.left.abs();
        }
    }
    assert!(dc_tail / 400.0 < 0.05);
}

#[test]
fn allpass_diffuser_smears_impulse_into_decorrelated_stereo_tail() {
    let sr = 48_000.0;
    let mut cfg = PingPongDelayDiffusionConfig::classic_ping_pong(sr, 4.0);
    cfg.routing = FeedbackRoutingMode::DualMono;
    cfg.input_ping_pan = 0.0;
    cfg.feedback = 0.0;
    cfg.dry_wet = 1.0;
    cfg.damping = FeedbackDampingConfig::bypassed();
    cfg.saturation = SaturationConfig::bypassed();
    cfg.diffusion = DiffusionConfig {
        amount: 0.7,
        mix: 1.0,
        size_scale: 0.5,
        enabled: true,
    };

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    let mut non_zero_l = 0usize;
    let mut diff_lr_energy = 0.0_f32;
    let mut total_energy_l = 0.0_f32;

    for idx in 0..2048 {
        let inp = if idx == 0 {
            StereoFrame::new(1.0, 1.0)
        } else {
            StereoFrame::silence()
        };
        let out = dsp.process_frame(inp);
        if out.left.abs() > 1.0e-4 {
            non_zero_l += 1;
        }
        diff_lr_energy += (out.left - out.right).abs();
        total_energy_l += out.left * out.left;
    }

    assert!(non_zero_l > 40);
    assert!(diff_lr_energy > 0.5);
    assert!(total_energy_l > 0.5 && total_energy_l < 1.15);
}

#[test]
fn soft_saturation_prevents_runaway_self_oscillation() {
    let sr = 48_000.0;
    let mut cfg = PingPongDelayDiffusionConfig::classic_ping_pong(sr, 3.0);
    cfg.feedback = 0.995;
    cfg.input_ping_pan = 0.0;
    cfg.dry_wet = 1.0;
    cfg.damping = FeedbackDampingConfig::bypassed();
    cfg.diffusion = DiffusionConfig::bypassed();
    cfg.saturation = SaturationConfig {
        mode: SaturationMode::SoftTanh,
        drive: 4.0,
        ceiling: 0.85,
    };

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    for idx in 0..4096 {
        let burst = if idx < 512 { 1.5 } else { 0.0 };
        let out = dsp.process_frame(StereoFrame::new(burst, -burst));
        assert!(out.left.is_finite() && out.right.is_finite());
        assert!(out.left.abs() <= 0.86);
        assert!(out.right.abs() <= 0.86);
    }

    let telemetry = dsp.telemetry();
    assert_eq!(telemetry.processed_frames, 4096);
    assert!(telemetry.saturation_engaged_frames > 0);
    assert!(telemetry.peak_left <= 0.86);
    assert!(telemetry.peak_right <= 0.86);
}

#[test]
fn asymmetric_warm_saturation_stays_bounded_and_stable() {
    let sr = 48_000.0;
    let mut cfg = PingPongDelayDiffusionConfig::diffused_ambient_taps(sr);
    cfg.feedback = 0.95;
    cfg.saturation = SaturationConfig {
        mode: SaturationMode::AsymmetricWarm,
        drive: 5.0,
        ceiling: 0.9,
    };

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    for idx in 0..2048 {
        let s = if idx < 256 {
            ((idx as f32) * 0.13).sin() * 1.4
        } else {
            0.0
        };
        let out = dsp.process_frame(StereoFrame::new(s, -s));
        assert!(out.left.is_finite() && out.right.is_finite());
        assert!(out.left.abs() < 3.5);
        assert!(out.right.abs() < 3.5);
    }
    assert!(dsp.telemetry().saturation_engaged_frames > 0);
}

#[test]
fn stereo_width_zero_collapses_wet_signal_to_mono() {
    let sr = 48_000.0;
    let mut cfg = PingPongDelayDiffusionConfig::classic_ping_pong(sr, 5.0);
    cfg.stereo_width = 0.0;
    cfg.dry_wet = 1.0;
    cfg.diffusion = DiffusionConfig::default_config();

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    for idx in 0..1024 {
        let inp = if idx == 0 {
            StereoFrame::new(1.0, 0.0)
        } else {
            StereoFrame::silence()
        };
        let out = dsp.process_frame(inp);
        assert!((out.left - out.right).abs() < 1.0e-5);
    }
}

#[test]
fn cross_matrix_feedback_blends_direct_and_opposite_channels() {
    let sr = 48_000.0;
    let delay_samples = 48usize;
    let delay_ms = (delay_samples as f32) * 1000.0 / sr;
    let mut cfg = PingPongDelayDiffusionConfig::classic_ping_pong(sr, delay_ms);
    cfg.routing = FeedbackRoutingMode::CrossMatrix;
    cfg.feedback = 0.8;
    cfg.cross_feedback = 0.25;
    cfg.input_ping_pan = 0.0;
    cfg.dry_wet = 1.0;
    cfg.damping = FeedbackDampingConfig::bypassed();
    cfg.diffusion = DiffusionConfig::bypassed();
    cfg.saturation = SaturationConfig::bypassed();

    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    let mut out_l = [0.0_f32; 160];
    let mut out_r = [0.0_f32; 160];
    for idx in 0..160 {
        let inp = if idx == 0 {
            StereoFrame::new(1.0, 0.0)
        } else {
            StereoFrame::silence()
        };
        let out = dsp.process_frame(inp);
        out_l[idx] = out.left;
        out_r[idx] = out.right;
    }

    assert!((out_l[delay_samples] - 1.0).abs() < 1.0e-4);
    assert!(out_r[delay_samples].abs() < 1.0e-5);
    assert!((out_l[delay_samples * 2] - 0.6).abs() < 1.0e-4);
    assert!((out_r[delay_samples * 2] - 0.2).abs() < 1.0e-4);
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let sr = 48_000.0;
    let cfg = PingPongDelayDiffusionConfig::default_at_sample_rate(sr);
    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));

    for frame in [
        StereoFrame::new(f32::NAN, 0.5),
        StereoFrame::new(f32::INFINITY, f32::NEG_INFINITY),
        StereoFrame::new(0.25, f32::NAN),
    ] {
        let out = dsp.process_frame(frame);
        assert!(out.left.is_finite() && out.right.is_finite());
    }
    for _ in 0..512 {
        let out = dsp.process_frame(StereoFrame::new(0.1, -0.1));
        assert!(out.left.is_finite() && out.right.is_finite());
    }
}

#[test]
fn buffer_and_interleaved_apis_match_frame_processing_and_validate_lengths() {
    let sr = 48_000.0;
    let cfg = PingPongDelayDiffusionConfig::default_at_sample_rate(sr);

    let mut dsp_frame = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    let mut dsp_buf = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));
    let mut dsp_inter = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));

    let mut left = [0.0_f32; 128];
    let mut right = [0.0_f32; 128];
    let mut interleaved = [0.0_f32; 256];
    let mut expected_l = [0.0_f32; 128];
    let mut expected_r = [0.0_f32; 128];

    for idx in 0..128 {
        let l = ((idx as f32) * 0.11).sin() * 0.4;
        let r = ((idx as f32) * 0.07).cos() * 0.3;
        left[idx] = l;
        right[idx] = r;
        interleaved[idx * 2] = l;
        interleaved[idx * 2 + 1] = r;
        let out = dsp_frame.process_frame(StereoFrame::new(l, r));
        expected_l[idx] = out.left;
        expected_r[idx] = out.right;
    }

    assert!(
        dsp_buf
            .process_stereo_buffers(&mut left, &mut right)
            .is_ok()
    );
    assert!(dsp_inter.process_interleaved(&mut interleaved).is_ok());

    for idx in 0..128 {
        assert!((left[idx] - expected_l[idx]).abs() < 1.0e-6);
        assert!((right[idx] - expected_r[idx]).abs() < 1.0e-6);
        assert!((interleaved[idx * 2] - expected_l[idx]).abs() < 1.0e-6);
        assert!((interleaved[idx * 2 + 1] - expected_r[idx]).abs() < 1.0e-6);
    }

    let mut short_r = [0.0_f32; 16];
    assert_err_eq(
        dsp_buf.process_stereo_buffers(&mut left, &mut short_r),
        DelayDiffusionError::InvalidChannelBufferLength,
    );
    let mut odd_buf = [0.0_f32; 5];
    assert_err_eq(
        dsp_inter.process_interleaved(&mut odd_buf),
        DelayDiffusionError::InvalidInterleavedBufferLength,
    );
}

#[test]
fn reset_and_update_config_restore_clean_state() {
    let sr = 48_000.0;
    let cfg = PingPongDelayDiffusionConfig::diffused_ambient_taps(sr);
    let mut dsp = assert_ok(MultiTapPingPongDelayDiffusionDsp::new(cfg));

    for idx in 0..512 {
        let s = if idx < 32 { 0.8 } else { 0.0 };
        let _ = dsp.process_frame(StereoFrame::new(s, -s));
    }
    assert_eq!(dsp.telemetry().processed_frames, 512);
    assert!(dsp.telemetry().peak_left > 0.0);

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().peak_left, 0.0);
    assert_eq!(dsp.telemetry().peak_right, 0.0);

    let silent = dsp.process_frame(StereoFrame::silence());
    assert_eq!(silent.left, 0.0);
    assert_eq!(silent.right, 0.0);

    let mut next_cfg = cfg;
    next_cfg.dry_wet = 0.0;
    assert!(dsp.update_config(next_cfg).is_ok());
    assert_eq!(dsp.config().dry_wet, 0.0);
    let dry_out = dsp.process_frame(StereoFrame::new(0.42, -0.37));
    assert!((dry_out.left - 0.42).abs() < 1.0e-6);
    assert!((dry_out.right + 0.37).abs() < 1.0e-6);

    let min_ms = assert_ok(MultiTapPingPongDelayDiffusionDsp::min_delay_ms_for_sample_rate(sr));
    let max_ms = assert_ok(MultiTapPingPongDelayDiffusionDsp::max_delay_ms_for_sample_rate(sr));
    assert!(min_ms > 0.0 && max_ms > min_ms);
}
