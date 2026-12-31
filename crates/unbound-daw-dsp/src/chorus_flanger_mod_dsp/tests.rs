use super::*;

#[test]
fn config_validation_rejects_out_of_range_and_non_finite() {
    let base = ChorusFlangerConfig::chorus_default();
    assert!(base.validate(48_000.0).is_ok());

    assert_eq!(
        base.validate(f32::NAN),
        Err(ChorusFlangerError::InvalidSampleRate)
    );
    assert_eq!(
        base.validate(1_000.0),
        Err(ChorusFlangerError::InvalidSampleRate)
    );
    assert_eq!(
        base.validate(500_000.0),
        Err(ChorusFlangerError::InvalidSampleRate)
    );

    let mut cfg = base;
    cfg.base_delay_ms = 0.0;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidBaseDelayMs)
    );

    cfg = base;
    cfg.depth_ms = -0.1;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidDepthMs)
    );

    cfg = base;
    cfg.rate_hz = 25.0;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidRateHz)
    );

    cfg = base;
    cfg.feedback = 0.99;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidFeedback)
    );

    cfg = base;
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(48_000.0), Err(ChorusFlangerError::InvalidMix));

    cfg = base;
    cfg.stereo_spread = -0.2;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidStereoSpread)
    );

    cfg = base;
    cfg.stereo_phase_offset_rad = 4.0;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidStereoPhaseOffset)
    );

    cfg = base;
    cfg.voice_count = 0;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidVoiceCount)
    );

    cfg = base;
    cfg.voice_count = 5;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidVoiceCount)
    );

    cfg = base;
    cfg.output_drive = 0.05;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidOutputDrive)
    );

    cfg = base;
    cfg.through_zero_offset_ms = 12.0;
    assert_eq!(
        cfg.validate(48_000.0),
        Err(ChorusFlangerError::InvalidThroughZeroOffsetMs)
    );

    cfg = base;
    cfg.base_delay_ms = 35.0;
    cfg.depth_ms = 15.0;
    assert_eq!(
        cfg.validate(192_000.0),
        Err(ChorusFlangerError::DelayCapacityExceeded)
    );
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    let errors = [
        ChorusFlangerError::InvalidSampleRate,
        ChorusFlangerError::InvalidBaseDelayMs,
        ChorusFlangerError::InvalidDepthMs,
        ChorusFlangerError::InvalidRateHz,
        ChorusFlangerError::InvalidFeedback,
        ChorusFlangerError::InvalidMix,
        ChorusFlangerError::InvalidStereoSpread,
        ChorusFlangerError::InvalidStereoPhaseOffset,
        ChorusFlangerError::InvalidVoiceCount,
        ChorusFlangerError::InvalidOutputDrive,
        ChorusFlangerError::InvalidThroughZeroOffsetMs,
        ChorusFlangerError::DelayCapacityExceeded,
        ChorusFlangerError::ChannelLengthMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert_eq!(ModulationMode::Chorus.label_zh(), "合唱");
    assert_eq!(ModulationMode::Flanger.label_zh(), "镶边");
    assert_eq!(ModulationMode::Vibrato.label_zh(), "颤音");
    assert_eq!(LfoWaveform::Sine.label_zh(), "正弦波");
    assert_eq!(LfoWaveform::Triangle.label_zh(), "三角波");
    assert_eq!(LfoWaveform::Cosine.label_zh(), "余弦波");
}

#[test]
fn core_math_helpers_are_accurate_and_bounded() {
    assert!((sin_approx(0.0)).abs() < 1.0e-5);
    assert!((sin_approx(FRAC_PI_2) - 1.0).abs() < 1.0e-3);
    assert!((sin_approx(-FRAC_PI_2) + 1.0).abs() < 1.0e-3);
    assert!((cos_approx(0.0) - 1.0).abs() < 1.0e-3);
    assert!((cos_approx(PI) + 1.0).abs() < 1.0e-3);
    assert_eq!(sin_approx(f32::NAN), 0.0);
    assert_eq!(sin_approx(f32::INFINITY), 0.0);

    assert!((triangle_from_phase(0.0)).abs() < 1.0e-6);
    assert!((triangle_from_phase(0.25) - 1.0).abs() < 1.0e-6);
    assert!((triangle_from_phase(0.5)).abs() < 1.0e-6);
    assert!((triangle_from_phase(0.75) + 1.0).abs() < 1.0e-6);

    assert!((sqrt_approx(0.0)).abs() < 1.0e-6);
    assert!((sqrt_approx(0.25) - 0.5).abs() < 1.0e-5);
    assert!((sqrt_approx(1.0) - 1.0).abs() < 1.0e-5);
    assert_eq!(sqrt_approx(-1.0), 0.0);
    assert_eq!(sqrt_approx(f32::NAN), 0.0);

    assert_eq!(soft_limit(0.0), 0.0);
    assert_eq!(soft_limit(10.0), 1.0);
    assert_eq!(soft_limit(-10.0), -1.0);
    assert_eq!(soft_limit(f32::NAN), 0.0);
    assert!((soft_limit(0.5) + soft_limit(-0.5)).abs() < 1.0e-6);
}

#[test]
fn delay_line_lagrange4_interpolates_linear_ramp_accurately() {
    let mut dl = FixedDelayLine::new();
    for i in 0..64 {
        dl.push((i as f32) * 0.01);
    }
    let read_int = dl.read_lagrange4(10.0);
    let read_frac = dl.read_lagrange4(10.35);
    assert!(read_int.is_finite());
    assert!(read_frac.is_finite());
    assert!((read_int - 0.54).abs() < 1.0e-4);
    assert!((read_frac - 0.5365).abs() < 1.0e-4);
}

#[test]
fn quadrature_lfo_maintains_90_degree_phase_relationships() {
    let mut lfo = QuadratureLfo::new();
    lfo.set_rate(1.0, 48_000.0);
    let q = lfo.tick_quadrature(LfoWaveform::Sine);
    assert!((q[0] - 0.0).abs() < 1.0e-3);
    assert!((q[1] - 1.0).abs() < 1.0e-3);
    assert!((q[2] - 0.0).abs() < 1.0e-3);
    assert!((q[3] + 1.0).abs() < 1.0e-3);
}

#[test]
fn chorus_produces_stereo_spread_on_mono_input() {
    let cfg = ChorusFlangerConfig::chorus_default();
    let Ok(mut dsp) = StereoChorusFlangerDsp::new(48_000.0, cfg) else {
        assert_eq!(1, 2);
        return;
    };
    let mut max_diff = 0.0_f32;
    for i in 0..4096 {
        let s = sin_approx((i as f32) * TAU * 220.0 / 48_000.0) * 0.35;
        let (out_l, out_r) = dsp.process_frame(s, s);
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!(out_l.abs() <= 1.0 && out_r.abs() <= 1.0);
        let diff = (out_l - out_r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 0.02);
    assert_eq!(dsp.telemetry().processed_frames, 4096);
}

#[test]
fn flanger_with_high_feedback_stays_bounded_and_stable() {
    let mut cfg = ChorusFlangerConfig::flanger_default();
    cfg.feedback = MAX_FEEDBACK_ABS;
    cfg.output_drive = 2.0;
    let Ok(mut dsp) = StereoChorusFlangerDsp::new(48_000.0, cfg) else {
        assert_eq!(1, 2);
        return;
    };
    for i in 0..8192 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (out_l, out_r) = dsp.process_frame(inp, -inp);
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!(out_l.abs() <= 1.0 && out_r.abs() <= 1.0);
    }
    assert!(dsp.telemetry().feedback_peak <= 1.0);
    assert!(dsp.telemetry().output_peak <= 1.0);
}

#[test]
fn through_zero_flanger_and_vibrato_modes_run_cleanly() {
    let tz = ChorusFlangerConfig::through_zero_flanger();
    let Ok(mut tz_dsp) = StereoChorusFlangerDsp::new(48_000.0, tz) else {
        assert_eq!(1, 2);
        return;
    };
    let mut l_buf = [0.0_f32; 256];
    let mut r_buf = [0.0_f32; 256];
    for i in 0..256 {
        let s = sin_approx((i as f32) * TAU * 440.0 / 48_000.0) * 0.4;
        l_buf[i] = s;
        r_buf[i] = s;
    }
    assert!(tz_dsp.process_block(&mut l_buf, &mut r_buf).is_ok());
    for i in 0..256 {
        assert!(l_buf[i].is_finite() && r_buf[i].is_finite());
    }

    let vib = ChorusFlangerConfig::vibrato_default();
    let Ok(mut vib_dsp) = StereoChorusFlangerDsp::new(48_000.0, vib) else {
        assert_eq!(1, 2);
        return;
    };
    let (vl, vr) = vib_dsp.process_frame(0.5, 0.5);
    assert!(vl.is_finite() && vr.is_finite());
    assert!(vl.abs() < 1.0e-6 && vr.abs() < 1.0e-6);
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized_without_poisoning_state() {
    let Ok(mut dsp) = StereoChorusFlangerDsp::new(48_000.0, ChorusFlangerConfig::chorus_default())
    else {
        assert_eq!(1, 2);
        return;
    };
    let poison = [
        (f32::NAN, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NAN),
        (1.0e-30, -1.0e-35),
    ];
    for (il, ir) in poison {
        let (ol, or) = dsp.process_frame(il, ir);
        assert!(ol.is_finite() && or.is_finite());
        assert_eq!(ol, 0.0);
        assert_eq!(or, 0.0);
    }
    assert!(dsp.telemetry().sanitized_event_count >= 6);

    for _ in 0..1024 {
        let (ol, or) = dsp.process_frame(0.25, -0.25);
        assert!(ol.is_finite() && or.is_finite());
    }
}

#[test]
fn process_block_detects_length_mismatch_and_reset_clears_state() {
    let Ok(mut dsp) = StereoChorusFlangerDsp::new(48_000.0, ChorusFlangerConfig::chorus_default())
    else {
        assert_eq!(1, 2);
        return;
    };
    let mut left = [0.25_f32; 8];
    let mut right = [0.25_f32; 4];
    assert_eq!(
        dsp.process_block(&mut left, &mut right),
        Err(ChorusFlangerError::ChannelLengthMismatch)
    );

    let mut l_eq = [0.25_f32; 64];
    let mut r_eq = [0.25_f32; 64];
    assert!(dsp.process_block(&mut l_eq, &mut r_eq).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 64);

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().output_peak, 0.0);
    assert_eq!(dsp.telemetry().feedback_peak, 0.0);
    assert_eq!(dsp.telemetry().sanitized_event_count, 0);
}
