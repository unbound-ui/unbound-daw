use super::*;

#[test]
fn default_config_is_valid_and_initializes_zero_state() -> Result<(), TapeHysteresisError> {
    let cfg = TapeHysteresisConfig::default();
    cfg.validate()?;
    let proc = TapeHysteresisProcessor::new(cfg)?;
    let (ml, mr) = proc.magnetization_pair();
    assert_eq!(ml, 0.0);
    assert_eq!(mr, 0.0);
    assert_eq!(proc.telemetry().mean_abs_magnetization, 0.0);
    Ok(())
}

#[test]
fn validation_rejects_out_of_range_parameters_with_chinese_messages() {
    let mut cfg = TapeHysteresisConfig::default();

    cfg.sample_rate_hz = 4_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(TapeHysteresisError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(format!("{e}").contains("采样率"));
    }

    cfg = TapeHysteresisConfig::default();
    cfg.drive_db = 30.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(TapeHysteresisError::InvalidDrive));
    if let Some(e) = err {
        assert!(format!("{e}").contains("驱动增益"));
    }

    cfg = TapeHysteresisConfig::default();
    cfg.saturation_m_s = 0.0;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidSaturation));

    cfg = TapeHysteresisConfig::default();
    cfg.domain_width_a = -1.0;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidDomainWidth));

    cfg = TapeHysteresisConfig::default();
    cfg.pinning_k = 5.0;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidPinning));

    cfg = TapeHysteresisConfig::default();
    cfg.reversibility_c = 1.0;
    assert_eq!(
        cfg.validate(),
        Err(TapeHysteresisError::InvalidReversibility)
    );

    cfg = TapeHysteresisConfig::default();
    cfg.coupling_alpha = 0.8;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidAlpha));

    cfg = TapeHysteresisConfig::default();
    cfg.dc_bias = 0.9;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidBias));

    cfg = TapeHysteresisConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidMix));

    cfg = TapeHysteresisConfig::default();
    cfg.output_gain_db = -30.0;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidOutputGain));

    cfg = TapeHysteresisConfig::default();
    cfg.stereo_link = -0.1;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidStereoLink));

    cfg = TapeHysteresisConfig::default();
    cfg.oversampling = 3;
    assert_eq!(
        cfg.validate(),
        Err(TapeHysteresisError::InvalidOversampling)
    );
}

#[test]
fn non_finite_input_and_mismatched_lengths_return_errors() -> Result<(), TapeHysteresisError> {
    let mut proc = TapeHysteresisProcessor::new(TapeHysteresisConfig::default())?;
    assert_eq!(
        proc.process_sample_pair(f32::NAN, 0.0),
        Err(TapeHysteresisError::NonFiniteInput)
    );
    assert_eq!(
        proc.process_sample_pair(0.0, f32::INFINITY),
        Err(TapeHysteresisError::NonFiniteInput)
    );

    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 3];
    assert_eq!(
        proc.process_block_in_place(&mut left, &mut right),
        Err(TapeHysteresisError::MismatchedChannelLength)
    );
    Ok(())
}

#[test]
fn hysteresis_loop_shows_nonzero_remanence_and_stays_bounded() -> Result<(), TapeHysteresisError> {
    let cfg = TapeHysteresisConfig {
        drive_db: 12.0,
        saturation_m_s: 1.0,
        domain_width_a: 0.35,
        pinning_k: 0.35,
        reversibility_c: 0.1,
        coupling_alpha: 0.02,
        oversampling: 4,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = TapeHysteresisProcessor::new(cfg)?;

    let total = 256_usize;
    let mut mag_up = 0.0_f64;
    let mut mag_down = 0.0_f64;
    for i in 0..total {
        let phase = (i as f64) / (total as f64);
        let x = if phase < 0.25 {
            phase * 4.0
        } else if phase < 0.75 {
            1.0 - (phase - 0.25) * 4.0
        } else {
            -1.0 + (phase - 0.75) * 4.0
        };
        let (out_l, out_r) = proc.process_sample_pair(x as f32, x as f32)?;
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!(out_l.abs() <= 2.0 && out_r.abs() <= 2.0);
        let (ml, mr) = proc.magnetization_pair();
        assert!(ml.abs() <= cfg.saturation_m_s);
        assert!(mr.abs() <= cfg.saturation_m_s);
        if i == 0 {
            mag_up = ml;
        }
        if i == 128 {
            mag_down = ml;
        }
    }

    assert!((mag_down - mag_up).abs() > 0.05);
    proc.reset();
    assert_eq!(proc.magnetization_pair(), (0.0, 0.0));
    Ok(())
}

#[test]
fn stereo_link_zero_keeps_channels_independent() -> Result<(), TapeHysteresisError> {
    let cfg = TapeHysteresisConfig {
        drive_db: 6.0,
        stereo_link: 0.0,
        dc_bias: 0.0,
        oversampling: 2,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = TapeHysteresisProcessor::new(cfg)?;
    let (out_l, out_r) = proc.process_sample_pair(0.6, 0.0)?;
    assert!(out_l.abs() > 0.0);
    assert_eq!(out_r, 0.0);
    assert!(proc.telemetry().stereo_flux_delta > 0.0);
    Ok(())
}

#[test]
fn stereo_link_full_couples_right_channel_from_left_input() -> Result<(), TapeHysteresisError> {
    let cfg = TapeHysteresisConfig {
        drive_db: 6.0,
        stereo_link: 1.0,
        mix: 1.0,
        oversampling: 2,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = TapeHysteresisProcessor::new(cfg)?;
    let (out_l, out_r) = proc.process_sample_pair(0.8, 0.0)?;
    assert!((out_l - out_r).abs() < 1.0e-6);
    assert!(proc.telemetry().stereo_flux_delta < 1.0e-12);
    Ok(())
}

#[test]
fn dc_bias_produces_asymmetric_even_harmonic_magnetization() -> Result<(), TapeHysteresisError> {
    let cfg = TapeHysteresisConfig {
        drive_db: 6.0,
        dc_bias: 0.25,
        oversampling: 4,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = TapeHysteresisProcessor::new(cfg)?;
    let mut sum_ml = 0.0_f64;
    let mut sum_mr = 0.0_f64;
    for i in 0..64 {
        let s = if i % 2 == 0 { 0.4_f32 } else { -0.4_f32 };
        let _ = proc.process_sample_pair(s, s)?;
        let (ml, mr) = proc.magnetization_pair();
        sum_ml += ml;
        sum_mr += mr;
    }
    let mean_ml = sum_ml / 64.0;
    let mean_mr = sum_mr / 64.0;
    assert!(mean_ml > 0.0);
    assert!((mean_ml - mean_mr).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn dry_mix_zero_passes_input_through_unchanged() -> Result<(), TapeHysteresisError> {
    let cfg = TapeHysteresisConfig {
        drive_db: 18.0,
        mix: 0.0,
        output_gain_db: 0.0,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = TapeHysteresisProcessor::new(cfg)?;
    let (out_l, out_r) = proc.process_sample_pair(0.35, -0.72)?;
    assert!((out_l - 0.35).abs() < 1.0e-6);
    assert!((out_r + 0.72).abs() < 1.0e-6);
    Ok(())
}
