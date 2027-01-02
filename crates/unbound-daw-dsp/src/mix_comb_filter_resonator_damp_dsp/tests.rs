use super::*;

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    let diff = abs_f64(actual - expected);
    assert!(
        diff <= tolerance,
        "数值偏差超出容差: actual={actual}, expected={expected}, diff={diff}, tol={tolerance}"
    );
}

#[test]
fn default_config_is_valid_and_rejects_bad_parameters() -> Result<(), CombError> {
    let cfg = CombConfig::default_for_sample_rate(48_000.0)?;
    cfg.validate()?;

    assert_eq!(
        CombConfig::default_for_sample_rate(0.0),
        Err(CombError::InvalidSampleRate)
    );
    assert_eq!(
        CombConfig::default_for_sample_rate(f64::NAN),
        Err(CombError::InvalidSampleRate)
    );

    let mut bad_fb = cfg;
    bad_fb.feedback = 1.0;
    assert_eq!(bad_fb.validate(), Err(CombError::InvalidFeedback));

    let mut bad_damp = cfg;
    bad_damp.damping = 1.2;
    assert_eq!(bad_damp.validate(), Err(CombError::InvalidDamping));

    let mut bad_mix = cfg;
    bad_mix.wet_mix = -0.1;
    assert_eq!(bad_mix.validate(), Err(CombError::InvalidMix));

    let mut bad_smooth = cfg;
    bad_smooth.smoothing_coeff = 1.5;
    assert_eq!(bad_smooth.validate(), Err(CombError::InvalidSmoothingCoeff));

    let mut bad_delay = cfg;
    bad_delay.delay_samples = 0.5;
    assert_eq!(bad_delay.validate(), Err(CombError::InvalidDelaySamples));

    Ok(())
}

#[test]
fn error_messages_are_chinese_and_display_matches() {
    let errors = [
        CombError::InvalidSampleRate,
        CombError::InvalidDelaySamples,
        CombError::InvalidDelayMs,
        CombError::InvalidFeedback,
        CombError::InvalidDamping,
        CombError::InvalidMix,
        CombError::InvalidFrequency,
        CombError::InvalidDecayTime,
        CombError::InvalidSmoothingCoeff,
        CombError::NonFiniteInput,
        CombError::BufferLengthMismatch,
        CombError::CapacityExceeded,
    ];
    for err in errors {
        let text = err.as_str();
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
        assert_eq!(format!("{err}"), text);
    }
}

#[test]
fn impulse_response_decays_with_feedback_and_damping() -> Result<(), CombError> {
    let cfg = CombConfig {
        sample_rate: 48_000.0,
        delay_samples: 8.0,
        feedback: 0.7,
        damping: 0.0,
        wet_mix: 1.0,
        interpolation: InterpolationMode::Linear,
        smoothing_coeff: 0.0,
        polarity_invert: false,
    };
    let mut comb: CombFilterResonator<64> = CombFilterResonator::new(cfg)?;
    let mut out = [0.0; 32];
    let mut input = [0.0; 32];
    input[0] = 1.0;

    comb.process_block(&input, &mut out)?;
    assert_close(out[8], 1.0, 1.0e-12);
    assert_close(out[16], 0.7, 1.0e-12);
    assert_close(out[24], 0.49, 1.0e-12);

    let mut damped_cfg = cfg;
    damped_cfg.damping = 0.5;
    let mut damped: CombFilterResonator<64> = CombFilterResonator::new(damped_cfg)?;
    let mut damped_out = [0.0; 32];
    damped.process_block(&input, &mut damped_out)?;
    assert_close(damped_out[8], 1.0, 1.0e-12);
    assert!(damped_out[16] < out[16]);
    assert!(damped_out[16] > 0.0);

    Ok(())
}

#[test]
fn interpolation_modes_produce_fractional_delay_output() -> Result<(), CombError> {
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::Allpass,
        InterpolationMode::Cubic,
    ];
    for mode in modes {
        let cfg = CombConfig {
            sample_rate: 48_000.0,
            delay_samples: 10.35,
            feedback: 0.65,
            damping: 0.2,
            wet_mix: 1.0,
            interpolation: mode,
            smoothing_coeff: 0.0,
            polarity_invert: false,
        };
        let mut comb: CombFilterResonator<64> = CombFilterResonator::new(cfg)?;
        let mut buffer = [0.0; 48];
        buffer[0] = 1.0;
        comb.process_block_in_place(&mut buffer)?;

        let energy: f64 = buffer.iter().map(|x| x * x).sum();
        assert!(energy > 0.5);
        assert!(buffer.iter().all(|x| x.is_finite()));
        assert!(comb.stats().processed_samples == 48);
        assert!(comb.stats().peak_output > 0.0);
    }
    Ok(())
}

#[test]
fn polarity_inversion_flips_echo_sign_and_dc_gain() -> Result<(), CombError> {
    let base = CombConfig {
        sample_rate: 48_000.0,
        delay_samples: 6.0,
        feedback: 0.5,
        damping: 0.0,
        wet_mix: 1.0,
        interpolation: InterpolationMode::Linear,
        smoothing_coeff: 0.0,
        polarity_invert: false,
    };
    let mut pos: CombFilterResonator<32> = CombFilterResonator::new(base)?;
    let mut neg_cfg = base;
    neg_cfg.polarity_invert = true;
    let mut neg: CombFilterResonator<32> = CombFilterResonator::new(neg_cfg)?;

    assert_close(pos.dc_gain(), 2.0, 1.0e-12);
    assert_close(neg.dc_gain(), 2.0 / 3.0, 1.0e-12);

    let mut input = [0.0; 16];
    input[0] = 1.0;
    let mut out_pos = [0.0; 16];
    let mut out_neg = [0.0; 16];
    pos.process_block(&input, &mut out_pos)?;
    neg.process_block(&input, &mut out_neg)?;
    assert_close(out_pos[12], 0.5, 1.0e-12);
    assert_close(out_neg[12], -0.5, 1.0e-12);
    Ok(())
}

#[test]
fn rt60_roundtrip_and_frequency_tuning_are_accurate() -> Result<(), CombError> {
    let sr = 48_000.0;
    let delay = frequency_to_delay_samples(sr, 440.0)?;
    assert_close(delay, 48_000.0 / 440.0, 1.0e-9);

    let target_rt60 = 1.25;
    let fb = rt60_to_feedback(sr, delay, target_rt60)?;
    let cfg = CombConfig::default_for_sample_rate(sr)?
        .with_frequency(440.0)?
        .with_decay_rt60(target_rt60)?;
    assert_close(cfg.feedback, fb, 1.0e-12);

    let comb: CombFilterResonator<512> = CombFilterResonator::new(cfg)?;
    assert_close(comb.estimate_rt60_seconds(), target_rt60, 1.0e-3);

    assert_eq!(
        frequency_to_delay_samples(sr, 24_000.0),
        Err(CombError::InvalidFrequency)
    );
    assert_eq!(
        rt60_to_feedback(sr, delay, 0.0),
        Err(CombError::InvalidDecayTime)
    );
    Ok(())
}

#[test]
fn smoothing_transitions_delay_gradually_and_reset_clears_state() -> Result<(), CombError> {
    let mut cfg = CombConfig::default_for_sample_rate(48_000.0)?;
    cfg.delay_samples = 10.0;
    cfg.smoothing_coeff = 0.9;
    let mut comb: CombFilterResonator<128> = CombFilterResonator::new(cfg)?;

    comb.set_delay_samples(30.0)?;
    let _ = comb.process_sample(0.5)?;
    let mid_delay = comb.stats().last_delay_samples;
    assert!(mid_delay > 10.0 && mid_delay < 30.0);

    comb.reset();
    assert_eq!(comb.stats().processed_samples, 0);
    assert_close(comb.stats().last_delay_samples, 30.0, 1.0e-12);
    assert_close(comb.stats().peak_output, 0.0, 1.0e-12);
    Ok(())
}

#[test]
fn stereo_spread_and_runtime_guards() -> Result<(), CombError> {
    let mut cfg = CombConfig::default_for_sample_rate(48_000.0)?;
    cfg.delay_samples = 12.0;
    cfg.wet_mix = 1.0;
    let mut stereo: StereoCombResonator<64> = StereoCombResonator::new_with_spread(cfg, 4.0)?;

    let (l0, r0) = stereo.process_frame(1.0, 1.0)?;
    assert_close(l0, 0.0, 1.0e-12);
    assert_close(r0, 0.0, 1.0e-12);

    let mut left_in = [0.0; 24];
    let mut right_in = [0.0; 24];
    let mut left_out = [0.0; 24];
    let mut right_out = [0.0; 24];
    left_in[0] = 0.0;
    right_in[0] = 0.0;
    stereo.process_stereo_blocks(&left_in, &right_in, &mut left_out, &mut right_out)?;
    assert!(stereo.left().stats().peak_output > 0.0);
    assert!(stereo.right().stats().peak_output > 0.0);

    assert_eq!(
        stereo.left_mut().process_sample(f64::INFINITY),
        Err(CombError::NonFiniteInput)
    );
    let short_out = [0.0; 4];
    let mut mut_short = short_out;
    assert_eq!(
        stereo.left_mut().process_block(&left_in, &mut mut_short),
        Err(CombError::BufferLengthMismatch)
    );
    assert_eq!(
        stereo.left_mut().set_delay_samples(100.0),
        Err(CombError::CapacityExceeded)
    );
    Ok(())
}
