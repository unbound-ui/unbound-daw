use super::*;

#[test]
fn degree_weights_basic_maxre_inphase_properties() -> Result<(), DecoderSpecError> {
    let basic = compute_degree_weights(3, WeightingMode::Basic)?;
    assert_eq!(basic.len(), 4);
    for degree in 0..=3 {
        let v = basic.get(&degree).copied().unwrap_or(-1.0);
        assert!((v - 1.0).abs() < 1e-12);
    }

    let max_re = compute_degree_weights(3, WeightingMode::MaxRe)?;
    let g0 = max_re.get(&0).copied().unwrap_or(0.0);
    let g1 = max_re.get(&1).copied().unwrap_or(0.0);
    let g2 = max_re.get(&2).copied().unwrap_or(0.0);
    let g3 = max_re.get(&3).copied().unwrap_or(0.0);
    assert!((g0 - 1.0).abs() < 1e-12);
    assert!(g0 > g1 && g1 > g2 && g2 > g3 && g3 > 0.0);

    let in_phase = compute_degree_weights(3, WeightingMode::InPhase)?;
    let ip0 = in_phase.get(&0).copied().unwrap_or(0.0);
    let ip1 = in_phase.get(&1).copied().unwrap_or(0.0);
    let ip2 = in_phase.get(&2).copied().unwrap_or(0.0);
    let ip3 = in_phase.get(&3).copied().unwrap_or(0.0);
    assert!((ip0 - 1.0).abs() < 1e-12);
    assert!((ip1 - 0.75).abs() < 1e-12);
    assert!((ip2 - 0.3).abs() < 1e-12);
    assert!((ip3 - 0.05).abs() < 1e-12);
    Ok(())
}

#[test]
fn maxre_increases_energy_vector_magnitude_over_basic() -> Result<(), DecoderSpecError> {
    let basic = compute_degree_weights(3, WeightingMode::Basic)?;
    let max_re = compute_degree_weights(3, WeightingMode::MaxRe)?;
    let in_phase = compute_degree_weights(3, WeightingMode::InPhase)?;

    let re_basic = estimate_re_from_weights(3, &basic);
    let re_max = estimate_re_from_weights(3, &max_re);
    let re_ip = estimate_re_from_weights(3, &in_phase);
    assert!(re_max > re_basic);
    assert!(re_max <= 1.0);
    assert!(re_ip > 0.0 && re_ip <= 1.0);

    let rv_basic = estimate_rv_from_weights(3, &basic);
    let rv_max = estimate_rv_from_weights(3, &max_re);
    let rv_ip = estimate_rv_from_weights(3, &in_phase);
    assert!((rv_basic - 1.0).abs() < 1e-12);
    assert!(rv_basic > rv_max && rv_max > rv_ip);
    assert!((rv_ip - 0.75).abs() < 1e-12);
    Ok(())
}

#[test]
fn crossover_energy_split_is_exact_and_monotonic() -> Result<(), DecoderSpecError> {
    let fc = DualBandCrossoverSpec::recommended_hz_for_order(3)?;
    assert!((250.0..=4_000.0).contains(&fc));
    let xover = DualBandCrossoverSpec::new(fc, 48_000, CrossoverSlope::LinkwitzRiley4)?;

    let (low_at_fc, high_at_fc) = xover.band_energy_split(fc)?;
    assert!((low_at_fc - 0.5).abs() < 1e-12);
    assert!((high_at_fc - 0.5).abs() < 1e-12);

    let (low_lo, high_lo) = xover.band_energy_split(fc * 0.25)?;
    let (low_hi, high_hi) = xover.band_energy_split(fc * 4.0)?;
    assert!((low_lo + high_lo - 1.0).abs() < 1e-12);
    assert!((low_hi + high_hi - 1.0).abs() < 1e-12);
    assert!(low_lo > low_at_fc && low_at_fc > low_hi);
    assert!(high_lo < high_at_fc && high_at_fc < high_hi);

    let (amp_l, amp_h) = xover.band_amplitude_split(fc)?;
    assert!((amp_l * amp_l + amp_h * amp_h - 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn dual_band_matrix_builds_deterministically_for_atmos_layouts() -> Result<(), DecoderSpecError> {
    let speakers = preset_atmos_714_speakers()?;
    let xover = DualBandCrossoverSpec::new(700.0, 48_000, CrossoverSlope::LinkwitzRiley4)?;
    let spec = DualBandDecoderSpec {
        order: 3,
        normalization: HoaNormalization::Sn3d,
        crossover: xover.clone(),
        low_band_profile: BandWeightProfile::Preset(WeightingMode::Basic),
        high_band_profile: BandWeightProfile::Preset(WeightingMode::MaxRe),
        gain_normalization: GainNormalizationMode::GlobalEnergy,
        speakers,
    };

    let matrix_a = build_dual_band_decoder_matrix(&spec)?;
    let matrix_b = build_dual_band_decoder_matrix(&spec)?;
    assert_eq!(matrix_a.channel_count, 16);
    assert_eq!(matrix_a.speaker_count(), 11);
    assert_eq!(
        matrix_a.fingerprint_fnv1a64(),
        matrix_b.fingerprint_fnv1a64()
    );
    assert!((matrix_a.low_metrics.energy_gain - 1.0).abs() < 1e-9);
    assert!((matrix_a.high_metrics.energy_gain - 1.0).abs() < 1e-9);
    assert!(matrix_a.high_metrics.re_magnitude > matrix_a.low_metrics.re_magnitude);

    let blended_low = matrix_a.blended_matrix_at_freq(&xover, 100.0)?;
    let blended_high = matrix_a.blended_matrix_at_freq(&xover, 8_000.0)?;
    assert_eq!(blended_low.len(), matrix_a.low_matrix.len());
    assert_eq!(blended_high.len(), matrix_a.high_matrix.len());
    assert!((blended_low[0] - matrix_a.low_matrix[0]).abs() < 1e-2);
    assert!((blended_high[0] - matrix_a.high_matrix[0]).abs() < 1e-2);

    let blended_weights = matrix_a.blended_degree_weights(&xover, 700.0)?;
    assert_eq!(blended_weights.len(), 4);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() -> Result<(), DecoderSpecError> {
    let err_order = compute_degree_weights(0, WeightingMode::Basic);
    assert_eq!(
        err_order,
        Err(DecoderSpecError::OrderOutOfRange {
            order: 0,
            min_order: 1,
            max_order: 7
        })
    );
    if let Err(err) = err_order {
        assert!(!err.message_zh().is_empty());
    }

    let xover = DualBandCrossoverSpec::new(700.0, 48_000, CrossoverSlope::LinkwitzRiley4)?;
    let spec_fuma = DualBandDecoderSpec {
        order: 5,
        normalization: HoaNormalization::FuMa,
        crossover: xover.clone(),
        low_band_profile: BandWeightProfile::Preset(WeightingMode::Basic),
        high_band_profile: BandWeightProfile::Preset(WeightingMode::InPhase),
        gain_normalization: GainNormalizationMode::None,
        speakers: preset_cube_8_speakers()?,
    };
    assert!(matches!(
        build_dual_band_decoder_matrix(&spec_fuma),
        Err(DecoderSpecError::FuMaOrderUnsupported { order: 5 })
    ));

    let spec_bad_custom = DualBandDecoderSpec {
        order: 3,
        normalization: HoaNormalization::N3d,
        crossover: xover,
        low_band_profile: BandWeightProfile::Custom(vec![1.0, 0.5]),
        high_band_profile: BandWeightProfile::Preset(WeightingMode::MaxRe),
        gain_normalization: GainNormalizationMode::PreserveFrontOnAxis,
        speakers: preset_atmos_916_speakers()?,
    };
    assert!(matches!(
        build_dual_band_decoder_matrix(&spec_bad_custom),
        Err(DecoderSpecError::CustomWeightLengthMismatch {
            actual: 2,
            needed: 4
        })
    ));

    let err_nan = SpeakerDirection::new(1, "非法扬声器", f64::NAN, 0.0);
    assert!(matches!(
        err_nan,
        Err(DecoderSpecError::NonFiniteParameter { .. })
    ));

    let err_nyquist = DualBandCrossoverSpec::new(11_500.0, 44_100, CrossoverSlope::LinkwitzRiley2);
    assert!(err_nyquist.is_ok());
    let err_above = DualBandCrossoverSpec::new(25_000.0, 44_100, CrossoverSlope::LinkwitzRiley2);
    assert!(err_above.is_err());
    Ok(())
}
