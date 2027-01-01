use super::*;

#[test]
fn config_validation_rejects_invalid_values_with_zh_messages() {
    let base = ThroughZeroFlangerConfig::from_preset(48_000.0, ThroughZeroPreset::ClassicTapeTz);
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(
        bad.validate(),
        Err(ThroughZeroFlangerError::InvalidSampleRate)
    );
    assert!(
        ThroughZeroFlangerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_fb = base;
    bad_fb.feedback = 1.05;
    assert_eq!(
        bad_fb.validate(),
        Err(ThroughZeroFlangerError::InvalidFeedback)
    );
    assert!(
        ThroughZeroFlangerError::InvalidFeedback
            .message_zh()
            .contains("反馈")
    );

    let mut bad_range = base;
    bad_range.sample_rate_hz = 96_000.0;
    bad_range.center_delay_ms = 18.0;
    bad_range.depth_ms = 6.0;
    assert_eq!(
        bad_range.validate(),
        Err(ThroughZeroFlangerError::DelayRangeExceedsBuffer)
    );
}

#[test]
fn all_presets_initialize_and_report_valid_latency() -> Result<(), ThroughZeroFlangerError> {
    let presets = [
        ThroughZeroPreset::ClassicTapeTz,
        ThroughZeroPreset::DeepNegativeJet,
        ThroughZeroPreset::WideStereoRibbon,
        ThroughZeroPreset::SubtleAutoDouble,
    ];
    for preset in presets {
        let dsp = FlangerThroughZeroTapeDsp::from_preset(48_000.0, preset)?;
        assert!(dsp.latency_samples() > 0);
        assert!(dsp.latency_samples() < 2048);
    }
    Ok(())
}

#[test]
fn through_zero_sweep_records_zero_crossings() -> Result<(), ThroughZeroFlangerError> {
    let mut cfg = ThroughZeroFlangerConfig::from_preset(48_000.0, ThroughZeroPreset::ClassicTapeTz);
    cfg.rate_hz = 4.0;
    cfg.depth_ms = 2.0;
    cfg.manual_offset_ms = 0.0;
    cfg.stereo_phase_deg = 90.0;

    let mut dsp = FlangerThroughZeroTapeDsp::new(cfg)?;
    let mut i = 0;
    while i < 24_000 {
        let x = 0.35 * sin_unit(wrap_phase_unit((i as f64) * 440.0 / 48_000.0));
        let (l, r) = dsp.process_stereo(x, x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        i += 1;
    }

    let tele = dsp.telemetry();
    assert!(tele.through_zero_crossings_l >= 2);
    assert!(tele.through_zero_crossings_r >= 2);
    assert!(tele.peak_output_abs > 0.05);
    Ok(())
}

#[test]
fn inverted_polarity_cancels_at_exact_zero_point() -> Result<(), ThroughZeroFlangerError> {
    let mut cfg = ThroughZeroFlangerConfig::from_preset(48_000.0, ThroughZeroPreset::ClassicTapeTz);
    cfg.depth_ms = 0.0;
    cfg.manual_offset_ms = 0.0;
    cfg.feedback = 0.0;
    cfg.cross_feedback = 0.0;
    cfg.polarity = PolarityMode::Inverted;
    cfg.mix_law = MixLaw::Linear;
    cfg.mix = 0.5;
    cfg.interpolation = InterpolationMode::Lagrange4;

    let mut dsp = FlangerThroughZeroTapeDsp::new(cfg)?;
    let mut max_abs = 0.0;
    let mut i = 0;
    while i < 1024 {
        let x = 0.5 * sin_unit(wrap_phase_unit((i as f64) * 1_000.0 / 48_000.0));
        let out = dsp.process_mono(x);
        if abs_f64(out) > max_abs {
            max_abs = abs_f64(out);
        }
        i += 1;
    }
    assert!(max_abs < 1.0e-9);
    assert!(dsp.telemetry().at_zero_point_l);
    Ok(())
}

#[test]
fn soft_limited_feedback_remains_bounded_under_high_regeneration()
-> Result<(), ThroughZeroFlangerError> {
    let mut cfg =
        ThroughZeroFlangerConfig::from_preset(48_000.0, ThroughZeroPreset::DeepNegativeJet);
    cfg.feedback = 0.96;
    cfg.cross_feedback = 0.45;
    cfg.saturation_drive = 3.5;
    cfg.soft_limit_ceiling = 0.85;
    cfg.rate_hz = 2.0;

    let mut dsp = FlangerThroughZeroTapeDsp::new(cfg)?;
    let mut i = 0;
    while i < 16_000 {
        let x = if i < 200 {
            1.2
        } else {
            0.25 * sin_unit(wrap_phase_unit((i as f64) * 0.015))
        };
        let (l, r) = dsp.process_stereo(x, -x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(abs_f64(l) < 8.0);
        assert!(abs_f64(r) < 8.0);
        i += 1;
    }
    let tele = dsp.telemetry();
    assert!(tele.peak_feedback_abs <= cfg.soft_limit_ceiling + 1.0e-6);
    assert!(tele.limiter_clamp_count > 0);
    Ok(())
}

#[test]
fn interpolation_modes_produce_clean_finite_outputs() -> Result<(), ThroughZeroFlangerError> {
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::CubicHermite,
        InterpolationMode::Lagrange4,
    ];
    for mode in modes {
        let mut cfg =
            ThroughZeroFlangerConfig::from_preset(48_000.0, ThroughZeroPreset::ClassicTapeTz);
        cfg.interpolation = mode;
        cfg.manual_offset_ms = 0.37;
        cfg.depth_ms = 1.1;
        let mut dsp = FlangerThroughZeroTapeDsp::new(cfg)?;
        let mut i = 0;
        while i < 2048 {
            let x = 0.4 * sin_unit(wrap_phase_unit((i as f64) * 523.25 / 48_000.0));
            let (l, r) = dsp.process_stereo(x, x);
            assert!(l.is_finite());
            assert!(r.is_finite());
            i += 1;
        }
    }
    Ok(())
}

#[test]
fn non_finite_inputs_are_sanitized_and_reset_is_deterministic()
-> Result<(), ThroughZeroFlangerError> {
    let cfg = ThroughZeroFlangerConfig::from_preset(48_000.0, ThroughZeroPreset::WideStereoRibbon);
    let mut dsp = FlangerThroughZeroTapeDsp::new(cfg)?;

    let (l0, r0) = dsp.process_stereo(f64::NAN, f64::INFINITY);
    assert!(l0.is_finite());
    assert!(r0.is_finite());
    assert_eq!(dsp.telemetry().non_finite_sanitized_count, 2);

    let mut left_a = [0.25_f64; 256];
    let mut right_a = [-0.25_f64; 256];
    dsp.reset();
    dsp.process_block_stereo(&mut left_a, &mut right_a)?;

    let mut left_b = [0.25_f64; 256];
    let mut right_b = [-0.25_f64; 256];
    dsp.reset();
    dsp.process_block_stereo(&mut left_b, &mut right_b)?;

    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);
    assert_eq!(dsp.telemetry().non_finite_sanitized_count, 0);
    Ok(())
}

#[test]
fn block_processing_rejects_mismatched_lengths() -> Result<(), ThroughZeroFlangerError> {
    let mut dsp =
        FlangerThroughZeroTapeDsp::from_preset(48_000.0, ThroughZeroPreset::SubtleAutoDouble)?;
    let mut left = [0.0_f64; 16];
    let mut right = [0.0_f64; 15];
    assert_eq!(
        dsp.process_block_stereo(&mut left, &mut right),
        Err(ThroughZeroFlangerError::MismatchedBlockLengths)
    );
    Ok(())
}
