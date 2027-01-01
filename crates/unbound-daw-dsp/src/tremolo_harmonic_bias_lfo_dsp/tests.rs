use super::*;

#[test]
fn config_validation_and_chinese_errors() -> Result<(), TremoloBiasError> {
    let mut cfg = TremoloBiasConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 1_000.0;
    let err = cfg.validate();
    assert_eq!(err, Err(TremoloBiasError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(e.message_zh().contains("采样率"));
    }

    cfg = TremoloBiasConfig::default();
    cfg.crossover_hz = 12_000.0;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidCrossoverFreq));

    cfg = TremoloBiasConfig::default();
    cfg.lfo_rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidLfoRateHz));

    cfg = TremoloBiasConfig::default();
    cfg.depth_low = 1.5;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidDepth));

    cfg = TremoloBiasConfig::default();
    cfg.stereo_phase_deg = -10.0;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidStereoPhaseDeg));

    cfg = TremoloBiasConfig::default();
    cfg.harmonic_phase_skew_deg = 200.0;
    assert_eq!(
        cfg.validate(),
        Err(TremoloBiasError::InvalidHarmonicSkewDeg)
    );

    cfg = TremoloBiasConfig::default();
    cfg.bias_drive = f64::NAN;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidBiasDrive));

    cfg = TremoloBiasConfig::default();
    cfg.bias_asymmetry = -1.2;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidBiasAsymmetry));

    cfg = TremoloBiasConfig::default();
    cfg.pulse_width = 0.99;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidPulseWidth));

    cfg = TremoloBiasConfig::default();
    cfg.band_balance_db = 18.0;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidBandBalanceDb));

    cfg = TremoloBiasConfig::default();
    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidMix));

    cfg = TremoloBiasConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidOutputTrimDb));

    cfg = TremoloBiasConfig::default();
    cfg.smoothing_ms = 0.1;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidSmoothingMs));

    cfg = TremoloBiasConfig::default();
    cfg.tempo_bpm = 500.0;
    assert_eq!(cfg.validate(), Err(TremoloBiasError::InvalidTempoBpm));

    Ok(())
}

#[test]
fn presets_and_labels_are_valid() -> Result<(), TremoloBiasError> {
    let presets = [
        TremoloPreset::ClassicBrownface,
        TremoloPreset::WideOpticalStereo,
        TremoloPreset::WarmTubeBias,
        TremoloPreset::DeepChopperSync,
        TremoloPreset::SubtleMasteringMotion,
    ];
    for preset in presets {
        let mut dsp = TremoloHarmonicBiasLfoDsp::from_preset(preset, 48_000.0)?;
        assert!(!preset.label_zh().is_empty());
        assert!(!dsp.config().topology.label_zh().is_empty());
        assert!(!dsp.config().lfo_shape.label_zh().is_empty());
        assert!(!dsp.config().crossover_slope.label_zh().is_empty());
        assert!(!dsp.config().tempo_sync.label_zh().is_empty());
        let mut left = [0.25f32; 128];
        let mut right = [0.25f32; 128];
        dsp.process_block_stereo_f32(&mut left, &mut right)?;
        assert!(left.iter().all(|v| v.is_finite()));
        assert!(right.iter().all(|v| v.is_finite()));
    }
    Ok(())
}

#[test]
fn dual_band_harmonic_phase_opposition() -> Result<(), TremoloBiasError> {
    let mut cfg = TremoloBiasConfig::default();
    cfg.topology = TremoloTopology::HarmonicDualBand;
    cfg.depth_low = 0.8;
    cfg.depth_high = 0.8;
    cfg.stereo_phase_deg = 0.0;
    cfg.harmonic_phase_skew_deg = 0.0;
    cfg.bias_drive = 0.0;
    cfg.lfo_rate_hz = 4.0;
    let mut dsp = TremoloHarmonicBiasLfoDsp::new(cfg)?;
    dsp.set_lfo_phase(0.25);
    let _ = dsp.process_sample_stereo(0.3, 0.3);
    let t = dsp.telemetry();
    assert!(t.low_gain_l > 0.95);
    assert!(t.high_gain_l < 0.25);
    assert!((t.low_gain_l - t.low_gain_r).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn stereo_phase_creates_spatial_modulation() -> Result<(), TremoloBiasError> {
    let mut cfg = TremoloBiasConfig::default();
    cfg.topology = TremoloTopology::AmplitudeClassic;
    cfg.stereo_phase_deg = 180.0;
    cfg.depth_low = 1.0;
    cfg.bias_drive = 0.0;
    cfg.lfo_rate_hz = 2.0;
    let mut dsp = TremoloHarmonicBiasLfoDsp::new(cfg)?;
    dsp.set_lfo_phase(0.25);
    let (ol, or) = dsp.process_sample_stereo(0.5, 0.5);
    let t = dsp.telemetry();
    assert!(t.low_gain_l > 0.95);
    assert!(t.low_gain_r < 0.05);
    assert!(ol.abs() >= or.abs());
    Ok(())
}

#[test]
fn reset_is_bit_exact_and_deterministic() -> Result<(), TremoloBiasError> {
    let cfg = TremoloBiasConfig::from_preset(TremoloPreset::WarmTubeBias, 48_000.0);
    let mut dsp = TremoloHarmonicBiasLfoDsp::new(cfg)?;
    let mut l1 = [0.0f64; 256];
    let mut r1 = [0.0f64; 256];
    let mut i = 0;
    while i < 256 {
        let s = (i as f64 * 0.07).sin() * 0.5;
        l1[i] = s;
        r1[i] = -s * 0.8;
        i += 1;
    }
    let mut l2 = l1;
    let mut r2 = r1;
    dsp.process_block_stereo_f64(&mut l1, &mut r1)?;
    let fp1 = dsp.state_fingerprint_fnv1a64();
    dsp.reset();
    dsp.process_block_stereo_f64(&mut l2, &mut r2)?;
    let fp2 = dsp.state_fingerprint_fnv1a64();
    assert_eq!(fp1, fp2);
    let mut k = 0;
    while k < 256 {
        assert_eq!(l1[k].to_bits(), l2[k].to_bits());
        assert_eq!(r1[k].to_bits(), r2[k].to_bits());
        k += 1;
    }
    Ok(())
}

#[test]
fn nan_sanitization_and_interleaved_guards() -> Result<(), TremoloBiasError> {
    let cfg = TremoloBiasConfig::default();
    let mut dsp = TremoloHarmonicBiasLfoDsp::new(cfg)?;
    let (ol, or) = dsp.process_sample_stereo(f64::NAN, f64::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert!(dsp.telemetry().sanitized_samples >= 2);

    let mut bad_ch = [0.0f32; 4];
    assert_eq!(
        dsp.process_interleaved_f32(&mut bad_ch, 1),
        Err(TremoloBiasError::InvalidChannelCount)
    );
    let mut bad_len = [0.0f32; 3];
    assert_eq!(
        dsp.process_interleaved_f32(&mut bad_len, 2),
        Err(TremoloBiasError::BufferLengthMismatch)
    );
    let mut good = [0.2f32, -0.2f32, 0.3f32, -0.3f32];
    dsp.process_interleaved_f32(&mut good, 2)?;
    assert!(good.iter().all(|v| v.is_finite()));
    Ok(())
}

#[test]
fn tempo_sync_and_bypass_transition() -> Result<(), TremoloBiasError> {
    let mut cfg = TremoloBiasConfig::default();
    cfg.tempo_sync = TempoSyncDivision::Eighth;
    cfg.tempo_bpm = 120.0;
    assert!((cfg.effective_rate_hz() - 4.0).abs() < 1.0e-9);

    cfg.bypassed = true;
    cfg.smoothing_ms = 2.0;
    let mut dsp = TremoloHarmonicBiasLfoDsp::new(cfg)?;
    let (ol, or) = dsp.process_sample_stereo(0.4, -0.2);
    assert!((ol - 0.4).abs() < 1.0e-9);
    assert!((or + 0.2).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn dc_blocker_suppresses_asymmetric_bias_dc() -> Result<(), TremoloBiasError> {
    let mut cfg = TremoloBiasConfig::from_preset(TremoloPreset::WarmTubeBias, 48_000.0);
    cfg.bias_drive = 0.85;
    cfg.bias_asymmetry = 0.75;
    let mut dsp = TremoloHarmonicBiasLfoDsp::new(cfg)?;
    let mut sum = 0.0;
    let mut i = 0;
    while i < 8_000 {
        let (ol, _) = dsp.process_sample_stereo(0.0, 0.0);
        if i >= 4_000 {
            sum += ol;
        }
        i += 1;
    }
    let avg_dc = sum / 4_000.0;
    assert!(avg_dc.abs() < 0.01);
    Ok(())
}
