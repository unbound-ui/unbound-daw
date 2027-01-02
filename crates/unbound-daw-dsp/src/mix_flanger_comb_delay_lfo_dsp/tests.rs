use super::*;

#[test]
fn config_validation_rejects_invalid_parameters_with_zh_messages() {
    let mut cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidSampleRate));
    assert!(
        FlangerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.base_delay_ms = 0.05;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidBaseDelayMs));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.depth_ms = 12.0;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidDepthMs));

    cfg = FlangerConfig::default_for_sample_rate(384_000.0);
    cfg.base_delay_ms = 15.0;
    cfg.depth_ms = 10.0;
    cfg.topology = CombTopology::ThroughZero;
    assert_eq!(cfg.validate(), Err(FlangerError::DelayRangeExceeded));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.lfo_rate_hz = 25.0;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidLfoRateHz));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.feedback_amount = 0.99;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidFeedbackAmount));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidMix));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.stereo_phase_offset_turns = -0.1;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidStereoPhaseOffset));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.damping_cutoff_hz = 100.0;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidDampingCutoffHz));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.smoothing_ms = 250.0;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidSmoothingMs));

    cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.feedback_drive = 5.0;
    assert_eq!(cfg.validate(), Err(FlangerError::InvalidFeedbackDrive));
}

#[test]
fn lfo_waveforms_are_bounded_and_symmetric() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::Parabolic,
    ];
    for wf in waveforms {
        let mut min_v = 2.0_f64;
        let mut max_v = -2.0_f64;
        let mut idx = 0_usize;
        while idx < 1000 {
            let phase = (idx as f64) / 1000.0;
            let v = evaluate_lfo(phase, wf);
            assert!(v.is_finite());
            assert!((-1.000_001..=1.000_001).contains(&v));
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
            idx += 1;
        }
        assert!(max_v > 0.99);
        assert!(min_v < -0.99);
    }

    assert!(evaluate_lfo(0.0, LfoWaveform::Sine).abs() < 1.0e-6);
    assert!((evaluate_lfo(0.25, LfoWaveform::Sine) - 1.0).abs() < 1.0e-6);
    assert!((evaluate_lfo(0.75, LfoWaveform::Sine) + 1.0).abs() < 1.0e-6);
    assert!((evaluate_lfo(0.25, LfoWaveform::Triangle) - 1.0).abs() < 1.0e-6);
    assert!((evaluate_lfo(0.75, LfoWaveform::Triangle) + 1.0).abs() < 1.0e-6);
    assert!((evaluate_lfo(0.25, LfoWaveform::Parabolic) - 1.0).abs() < 1.0e-6);
    assert!((evaluate_lfo(0.75, LfoWaveform::Parabolic) + 1.0).abs() < 1.0e-6);
}

#[test]
fn positive_vs_negative_feedback_produce_distinct_comb_responses() {
    let delay_ms = 2.0;
    let fundamental_hz = 500.0;
    let half_hz = 250.0;

    let Ok(pos_at_fund) = comb_magnitude_response(
        delay_ms,
        0.7,
        FeedbackPolarity::Positive,
        0.5,
        fundamental_hz,
    ) else {
        assert!(false);
        return;
    };
    let Ok(pos_at_half) =
        comb_magnitude_response(delay_ms, 0.7, FeedbackPolarity::Positive, 0.5, half_hz)
    else {
        assert!(false);
        return;
    };
    assert!(pos_at_fund > pos_at_half * 2.0);

    let Ok(neg_at_fund) = comb_magnitude_response(
        delay_ms,
        0.7,
        FeedbackPolarity::Negative,
        0.5,
        fundamental_hz,
    ) else {
        assert!(false);
        return;
    };
    let Ok(neg_at_half) =
        comb_magnitude_response(delay_ms, 0.7, FeedbackPolarity::Negative, 0.5, half_hz)
    else {
        assert!(false);
        return;
    };
    assert!(neg_at_half > neg_at_fund * 1.4);

    let Ok(neg_wet_fund) = comb_magnitude_response(
        delay_ms,
        0.7,
        FeedbackPolarity::Negative,
        1.0,
        fundamental_hz,
    ) else {
        assert!(false);
        return;
    };
    let Ok(neg_wet_half) =
        comb_magnitude_response(delay_ms, 0.7, FeedbackPolarity::Negative, 1.0, half_hz)
    else {
        assert!(false);
        return;
    };
    assert!(neg_wet_half > neg_wet_fund * 5.0);

    let (pos_notch, pos_peak) = comb_primary_frequencies(delay_ms, FeedbackPolarity::Positive);
    assert!((pos_notch - 250.0).abs() < 1.0e-6);
    assert!((pos_peak - 500.0).abs() < 1.0e-6);

    let (neg_notch, neg_peak) = comb_primary_frequencies(delay_ms, FeedbackPolarity::Negative);
    assert!((neg_notch - 500.0).abs() < 1.0e-6);
    assert!((neg_peak - 250.0).abs() < 1.0e-6);
}

#[test]
fn impulse_response_positive_and_negative_feedback_polarity_verified() {
    let mut cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.base_delay_ms = 1.0;
    cfg.depth_ms = 0.0;
    cfg.feedback_amount = 0.6;
    cfg.feedback_polarity = FeedbackPolarity::Positive;
    cfg.mix = 1.0;
    cfg.damping_cutoff_hz = 20_000.0;
    cfg.feedback_drive = 0.0;
    cfg.smoothing_ms = 0.0;
    cfg.manual_mode = true;
    cfg.interpolation = InterpolationMode::Linear;

    let Ok(mut pos_dsp) = FlangerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    cfg.feedback_polarity = FeedbackPolarity::Negative;
    let Ok(mut neg_dsp) = FlangerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut pos_out = [0.0_f32; 160];
    let mut neg_out = [0.0_f32; 160];
    let mut impulse = [0.0_f32; 160];
    impulse[0] = 1.0;

    assert!(pos_dsp.process_block_mono(&impulse, &mut pos_out).is_ok());
    assert!(neg_dsp.process_block_mono(&impulse, &mut neg_out).is_ok());

    assert!(pos_out[48] > 0.9);
    assert!(pos_out[96] > 0.35);
    assert!(neg_out[48] > 0.9);
    assert!(neg_out[96] < -0.35);
}

#[test]
fn through_zero_flanger_cancels_at_zero_crossing_with_inverted_dry() {
    let mut cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.base_delay_ms = 1.0;
    cfg.depth_ms = 1.0;
    cfg.feedback_amount = 0.0;
    cfg.mix = 0.5;
    cfg.smoothing_ms = 0.0;
    cfg.topology = CombTopology::ThroughZero;
    cfg.dry_invert = true;
    cfg.manual_mode = true;
    cfg.interpolation = InterpolationMode::CubicHermite;

    let Ok(mut dsp) = FlangerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut idx = 0_usize;
    let mut tail_max = 0.0_f32;
    while idx < 300 {
        let x = if idx % 20 < 10 { 0.5_f32 } else { -0.5_f32 };
        let Ok(y) = dsp.process_sample_mono(x) else {
            assert!(false);
            return;
        };
        if idx >= 150 && y.abs() > tail_max {
            tail_max = y.abs();
        }
        idx += 1;
    }
    assert!(tail_max < 1.0e-5);
}

#[test]
fn stereo_quadrature_modulation_diverges_left_and_right_channels() {
    let mut cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.base_delay_ms = 1.0;
    cfg.depth_ms = 3.0;
    cfg.lfo_rate_hz = 2.0;
    cfg.stereo_phase_offset_turns = 0.25;
    cfg.feedback_amount = 0.4;
    cfg.mix = 0.7;
    cfg.smoothing_ms = 0.0;

    let Ok(mut dsp) = FlangerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut in_l = [0.0_f32; 512];
    let mut in_r = [0.0_f32; 512];
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];

    let mut i = 0_usize;
    while i < 512 {
        let s = evaluate_lfo((i as f64) * 440.0 / 48_000.0, LfoWaveform::Sine) as f32 * 0.5;
        in_l[i] = s;
        in_r[i] = s;
        i += 1;
    }

    assert!(
        dsp.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut diff_energy = 0.0_f64;
    let mut j = 128_usize;
    while j < 512 {
        let d = (out_l[j] - out_r[j]) as f64;
        diff_energy += d * d;
        j += 1;
    }
    assert!(diff_energy > 0.05);

    let tele = dsp.telemetry();
    assert_eq!(tele.samples_processed, 512);
    assert!((tele.current_delay_ms_left - tele.current_delay_ms_right).abs() > 0.1);
}

#[test]
fn high_feedback_with_drive_remains_bounded_and_finite() {
    let mut cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    cfg.base_delay_ms = 0.5;
    cfg.depth_ms = 2.0;
    cfg.lfo_rate_hz = 1.5;
    cfg.feedback_amount = 0.95;
    cfg.feedback_polarity = FeedbackPolarity::Positive;
    cfg.feedback_drive = 2.0;
    cfg.mix = 0.6;
    cfg.damping_cutoff_hz = 6_000.0;

    let Ok(mut dsp) = FlangerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut i = 0_usize;
    while i < 4_800 {
        let x = if i < 64 { 0.9_f32 } else { 0.0_f32 };
        let Ok(y) = dsp.process_sample_mono(x) else {
            assert!(false);
            return;
        };
        assert!(y.is_finite());
        assert!(y.abs() < 4.0);
        i += 1;
    }
    let tele = dsp.telemetry();
    assert!(tele.peak_output_abs.is_finite());
    assert!(tele.peak_output_abs > 0.1);
}

#[test]
fn runtime_error_handling_and_reset_reproducibility() {
    let cfg = FlangerConfig::default_for_sample_rate(48_000.0);
    let Ok(mut dsp) = FlangerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    assert_eq!(
        dsp.process_sample_mono(f32::NAN),
        Err(FlangerError::NonFiniteInput)
    );
    assert_eq!(
        dsp.process_sample_stereo(0.0, f32::INFINITY),
        Err(FlangerError::NonFiniteInput)
    );

    let in_short = [0.1_f32; 4];
    let mut out_long = [0.0_f32; 8];
    assert_eq!(
        dsp.process_block_mono(&in_short, &mut out_long),
        Err(FlangerError::BufferLengthMismatch)
    );

    let input = [0.5_f32, -0.25, 0.75, -0.5, 0.25, 0.0, -0.1, 0.3];
    let mut run_a = [0.0_f32; 8];
    let mut run_b = [0.0_f32; 8];

    dsp.reset();
    assert!(dsp.process_block_mono(&input, &mut run_a).is_ok());

    dsp.reset();
    assert!(dsp.process_block_mono(&input, &mut run_b).is_ok());

    assert_eq!(run_a, run_b);
    assert_eq!(dsp.config(), cfg);
}
