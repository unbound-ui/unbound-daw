use super::*;

fn base_spec() -> Result<EnvelopeBallisticsSpec, EnvelopeBallisticsError> {
    EnvelopeBallisticsSpec::default_for_sample_rate(48_000.0)
}

#[test]
fn test_default_spec_and_coefficients_mapping() -> Result<(), String> {
    let spec = base_spec().map_err(|e| e.to_string())?;
    let coeffs = spec.compile_coefficients().map_err(|e| e.to_string())?;
    assert!(coeffs.attack_coeff > 0.0 && coeffs.attack_coeff < 1.0);
    assert!(coeffs.release_coeff > coeffs.attack_coeff);
    assert!(coeffs.rms_coeff > 0.0 && coeffs.rms_coeff < 1.0);
    assert_eq!(coeffs.hold_samples, 960);
    assert!((coeffs.effective_rms_weight - 0.5).abs() < 1.0e-12);
    assert!((coeffs.effective_peak_weight - 0.5).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_validation_rejects_invalid_bounds_in_zh() -> Result<(), String> {
    let mut bad_sr = base_spec().map_err(|e| e.to_string())?;
    bad_sr.sample_rate_hz = 1_000.0;
    let err = bad_sr.validate().err().ok_or("应当拒绝无效采样率")?;
    assert_eq!(err, EnvelopeBallisticsError::InvalidSampleRate);
    assert!(err.message_zh().contains("采样率"));

    let mut bad_attack = base_spec().map_err(|e| e.to_string())?;
    bad_attack.attack_ms = 0.0;
    assert_eq!(
        bad_attack.validate().err(),
        Some(EnvelopeBallisticsError::InvalidAttackMs)
    );

    let mut bad_hyst = base_spec().map_err(|e| e.to_string())?;
    bad_hyst.dead_zone_threshold = 0.05;
    bad_hyst.hysteresis_width = 0.1;
    assert_eq!(
        bad_hyst.validate().err(),
        Some(EnvelopeBallisticsError::InvalidHysteresisWidth)
    );

    let mut bad_pair = base_spec().map_err(|e| e.to_string())?;
    bad_pair.detection_mode = DetectionMode::Peak;
    bad_pair.rms_weight = 0.2;
    assert_eq!(
        bad_pair.validate().err(),
        Some(EnvelopeBallisticsError::InvalidModeWeightPairing)
    );

    let mut bad_range = base_spec().map_err(|e| e.to_string())?;
    bad_range.output_min = 1.0;
    bad_range.output_max = 0.5;
    assert_eq!(
        bad_range.validate().err(),
        Some(EnvelopeBallisticsError::InvalidRangeBounds)
    );
    Ok(())
}

#[test]
fn test_peak_vs_rms_detection_weights() -> Result<(), String> {
    let mut peak_spec = base_spec().map_err(|e| e.to_string())?;
    peak_spec.detection_mode = DetectionMode::Peak;
    peak_spec.rms_weight = 0.0;
    peak_spec.attack_ms = 0.5;

    let mut rms_spec = base_spec().map_err(|e| e.to_string())?;
    rms_spec.detection_mode = DetectionMode::Rms;
    rms_spec.rms_weight = 1.0;
    rms_spec.attack_ms = 0.5;

    let mut impulse = vec![0.0_f64; 256];
    impulse[0] = 1.0;

    let (_, peak_summary) = peak_spec
        .process_block(&impulse)
        .map_err(|e| e.to_string())?;
    let (_, rms_summary) = rms_spec
        .process_block(&impulse)
        .map_err(|e| e.to_string())?;
    assert!(peak_summary.peak_detected > rms_summary.peak_detected);

    let delta = peak_spec
        .compare_response_summary(&rms_spec, &impulse)
        .map_err(|e| e.to_string())?;
    let peak_delta = delta
        .get("peak_detected_delta")
        .copied()
        .ok_or("缺少峰值差值字段")?;
    assert!(peak_delta < 0.0);
    Ok(())
}

#[test]
fn test_hold_phase_preserves_envelope_before_release() -> Result<(), String> {
    let mut spec = base_spec().map_err(|e| e.to_string())?;
    spec.detection_mode = DetectionMode::Peak;
    spec.rms_weight = 0.0;
    spec.attack_ms = 0.1;
    spec.hold_ms = 1.0;
    spec.release_ms = 10.0;

    let mut samples = vec![0.0_f64; 200];
    samples[0] = 1.0;

    let (trace, summary) = spec.process_block(&samples).map_err(|e| e.to_string())?;
    assert_eq!(summary.hold_samples_used, 48);
    let at_hold_start = trace[1].envelope_raw;
    let during_hold = trace[20].envelope_raw;
    let after_hold = trace[120].envelope_raw;
    assert!((during_hold - at_hold_start).abs() < 1.0e-12);
    assert!(after_hold < during_hold);
    Ok(())
}

#[test]
fn test_polarity_inversion_and_bipolar_mapping() -> Result<(), String> {
    let mut normal = base_spec().map_err(|e| e.to_string())?;
    normal.dead_zone_threshold = 0.1;
    normal.hysteresis_width = 0.02;
    normal.output_range = OutputRangeMode::Unipolar;
    normal.output_min = 0.0;
    normal.output_max = 1.0;

    let mut inverted = normal.clone();
    inverted.polarity = OutputPolarity::Inverted;

    let out_norm = normal.map_output(0.55, true).map_err(|e| e.to_string())?;
    let out_inv = inverted.map_output(0.55, true).map_err(|e| e.to_string())?;
    assert!((out_norm + out_inv - 1.0).abs() < 1.0e-12);

    let mut bipolar = normal;
    bipolar.output_range = OutputRangeMode::Bipolar;
    bipolar.output_min = -1.0;
    bipolar.output_max = 1.0;
    assert!((bipolar.map_output(0.0, false).map_err(|e| e.to_string())? - (-1.0)).abs() < 1.0e-12);
    assert!((bipolar.map_output(1.0, true).map_err(|e| e.to_string())? - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_dead_zone_hysteresis_and_digest_determinism() -> Result<(), String> {
    let mut spec = base_spec().map_err(|e| e.to_string())?;
    spec.detection_mode = DetectionMode::Peak;
    spec.rms_weight = 0.0;
    spec.dead_zone_threshold = 0.3;
    spec.hysteresis_width = 0.1;
    spec.hold_ms = 0.0;
    spec.attack_ms = 0.05;
    spec.release_ms = 5.0;

    let samples = vec![0.05, 0.1, 0.2, 0.8, 0.8, 0.25, 0.25, 0.0, 0.0];
    let (trace1, sum1) = spec.process_block(&samples).map_err(|e| e.to_string())?;
    let (_, sum2) = spec.process_block(&samples).map_err(|e| e.to_string())?;
    assert_eq!(sum1.digest_fnv1a64, sum2.digest_fnv1a64);
    assert!(!trace1[0].gate_active);
    assert!(sum1.active_samples > 0);

    let err_empty = spec.process_block(&[]).err().ok_or("应当拒绝空输入块")?;
    assert_eq!(err_empty, EnvelopeBallisticsError::EmptySignalBlock);

    let err_nan = spec
        .process_block(&[f64::NAN])
        .err()
        .ok_or("应当拒绝非有限采样")?;
    assert_eq!(err_nan, EnvelopeBallisticsError::InvalidSignalSample);
    Ok(())
}
