use super::*;

#[test]
fn two_way_perfect_reconstruction_impulse() {
    let cfg = KaiserCrossoverConfig::new_two_way(48_000.0, 127, 1_000.0, 8.0, 1)
        .ok()
        .or_else(|| None);
    let Some(cfg) = cfg else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = KaiserLinearPhaseCrossover::new(cfg) else {
        assert!(false);
        return;
    };
    let delay = dsp.group_delay_samples();
    assert_eq!(delay, 63);
    assert!(dsp.kernel_sum_peak_error() < 1e-6);

    let mut input = [0.0f32; 256];
    input[0] = 1.0;
    let mut output = [0.0f32; 256];
    assert!(dsp.process_block_sum(0, &input, &mut output).is_ok());

    for (i, &sample) in output.iter().enumerate() {
        let target = if i == delay { 1.0 } else { 0.0 };
        assert!((sample - target).abs() < 1e-6);
    }
}

#[test]
fn three_way_and_four_way_symmetry_and_flat_sum() {
    let Ok(cfg3) = KaiserCrossoverConfig::new_three_way(48_000.0, 129, 250.0, 4_000.0, 7.5, 2)
    else {
        assert!(false);
        return;
    };
    let Ok(dsp3) = KaiserLinearPhaseCrossover::new(cfg3) else {
        assert!(false);
        return;
    };
    assert!(dsp3.kernel_sum_peak_error() < 1e-6);
    for b in 0..3 {
        let Ok(sym_err) = dsp3.kernel_symmetry_peak_error(b) else {
            assert!(false);
            return;
        };
        assert!(sym_err < 1e-6);
    }
    for &f in &[30.0f32, 250.0, 1_000.0, 4_000.0, 12_000.0, 20_000.0] {
        let Ok(sum_mag) = dsp3.sum_magnitude_response(f) else {
            assert!(false);
            return;
        };
        assert!((sum_mag - 1.0).abs() < 1e-4);
    }

    let Ok(cfg4) =
        KaiserCrossoverConfig::new_four_way(96_000.0, 151, 180.0, 1_200.0, 6_000.0, 9.0, 2)
    else {
        assert!(false);
        return;
    };
    let Ok(dsp4) = KaiserLinearPhaseCrossover::new(cfg4) else {
        assert!(false);
        return;
    };
    assert!(dsp4.kernel_sum_peak_error() < 1e-6);
    for b in 0..4 {
        let Ok(sym_err) = dsp4.kernel_symmetry_peak_error(b) else {
            assert!(false);
            return;
        };
        assert!(sym_err < 1e-6);
    }
}

#[test]
fn frequency_selectivity_two_way_low_and_high() {
    let Ok(cfg) = KaiserCrossoverConfig::new_two_way(48_000.0, 255, 2_000.0, 8.5, 1) else {
        assert!(false);
        return;
    };
    let Ok(dsp) = KaiserLinearPhaseCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    let Ok(low_at_dc) = dsp.magnitude_response(0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(high_at_dc) = dsp.magnitude_response(1, 0.0) else {
        assert!(false);
        return;
    };
    assert!((low_at_dc - 1.0).abs() < 1e-5);
    assert!(high_at_dc < 1e-5);

    let Ok(low_at_high_db) = dsp.magnitude_response_db(0, 10_000.0) else {
        assert!(false);
        return;
    };
    let Ok(high_at_high_db) = dsp.magnitude_response_db(1, 10_000.0) else {
        assert!(false);
        return;
    };
    assert!(low_at_high_db < -60.0);
    assert!(high_at_high_db.abs() < 0.05);

    let Ok(low_at_low_db) = dsp.magnitude_response_db(0, 200.0) else {
        assert!(false);
        return;
    };
    let Ok(high_at_low_db) = dsp.magnitude_response_db(1, 200.0) else {
        assert!(false);
        return;
    };
    assert!(low_at_low_db.abs() < 0.05);
    assert!(high_at_low_db < -60.0);
}

#[test]
fn kaiser_beta_and_tap_estimation_from_attenuation() {
    let Ok(beta_low) = kaiser_beta_from_attenuation(21.0) else {
        assert!(false);
        return;
    };
    assert!(beta_low.abs() < 1e-5);

    let Ok(beta_mid) = kaiser_beta_from_attenuation(40.0) else {
        assert!(false);
        return;
    };
    assert!(beta_mid > 3.0 && beta_mid < 4.0);

    let Ok(beta_high) = kaiser_beta_from_attenuation(80.0) else {
        assert!(false);
        return;
    };
    assert!((beta_high - 7.857_26).abs() < 1e-3);

    let Ok(taps) = estimate_taps(48_000.0, 1_500.0, 70.0) else {
        assert!(false);
        return;
    };
    assert!(taps >= 15 && taps <= 255 && taps % 2 == 1);

    let Ok(cfg) =
        KaiserCrossoverConfig::from_attenuation(48_000.0, 2, &[1_500.0], 1_500.0, 70.0, 2)
    else {
        assert!(false);
        return;
    };
    assert_eq!(cfg.tap_count, taps);
    assert_eq!(cfg.band_count, 2);
}

#[test]
fn band_gain_mute_solo_and_stereo_isolation() {
    let Ok(cfg) = KaiserCrossoverConfig::new_three_way(48_000.0, 63, 400.0, 3_000.0, 6.0, 2) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = KaiserLinearPhaseCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    assert!(dsp.set_band_gain(1, 0.5).is_ok());
    assert!(dsp.set_band_muted(0, true).is_ok());
    assert_eq!(dsp.effective_band_gain(0), Ok(0.0));
    assert_eq!(dsp.effective_band_gain(1), Ok(0.5));
    assert_eq!(dsp.effective_band_gain(2), Ok(1.0));

    assert!(dsp.set_band_solo(2, true).is_ok());
    assert_eq!(dsp.effective_band_gain(0), Ok(0.0));
    assert_eq!(dsp.effective_band_gain(1), Ok(0.0));
    assert_eq!(dsp.effective_band_gain(2), Ok(1.0));

    assert!(dsp.set_band_solo(2, false).is_ok());
    assert!(dsp.set_band_muted(0, false).is_ok());
    assert!(dsp.set_band_gain(1, 1.0).is_ok());

    let mut ch0_bands = [0.0f32; 3];
    let mut ch1_bands = [0.0f32; 3];
    assert!(dsp.process_sample_split(0, 1.0, &mut ch0_bands).is_ok());
    assert!(dsp.process_sample_split(1, 0.0, &mut ch1_bands).is_ok());
    for &v in &ch1_bands {
        assert_eq!(v, 0.0);
    }

    dsp.reset();
    let mut after_reset = [0.0f32; 3];
    assert!(dsp.process_sample_split(0, 0.0, &mut after_reset).is_ok());
    for &v in &after_reset {
        assert_eq!(v, 0.0);
    }
}

#[test]
fn validation_and_error_messages_are_simplified_chinese() {
    assert_eq!(
        KaiserCrossoverConfig::new_two_way(4_000.0, 63, 500.0, 6.0, 1),
        Err(CrossoverError::InvalidSampleRate)
    );
    assert_eq!(
        KaiserCrossoverConfig::new_two_way(48_000.0, 64, 500.0, 6.0, 1),
        Err(CrossoverError::InvalidTapCount)
    );
    assert_eq!(
        KaiserCrossoverConfig::new_three_way(48_000.0, 63, 2_000.0, 1_000.0, 6.0, 1),
        Err(CrossoverError::NonIncreasingCutoffs)
    );
    assert_eq!(
        KaiserCrossoverConfig::new_two_way(48_000.0, 63, 25_000.0, 6.0, 1),
        Err(CrossoverError::InvalidCutoffFrequency)
    );
    assert_eq!(
        KaiserCrossoverConfig::new_two_way(48_000.0, 63, 1_000.0, 20.0, 1),
        Err(CrossoverError::InvalidBeta)
    );
    assert_eq!(
        KaiserCrossoverConfig::new_two_way(48_000.0, 63, 1_000.0, 6.0, 3),
        Err(CrossoverError::InvalidChannelCount)
    );
    assert!(kaiser_beta_from_attenuation(10.0).is_err());
    assert!(estimate_taps(48_000.0, 0.0, 60.0).is_err());

    let errs = [
        CrossoverError::InvalidSampleRate,
        CrossoverError::InvalidTapCount,
        CrossoverError::InvalidBandCount,
        CrossoverError::InvalidChannelCount,
        CrossoverError::InvalidCutoffFrequency,
        CrossoverError::NonIncreasingCutoffs,
        CrossoverError::InvalidBeta,
        CrossoverError::InvalidAttenuation,
        CrossoverError::InvalidTransitionWidth,
        CrossoverError::InvalidBandIndex,
        CrossoverError::InvalidChannelIndex,
        CrossoverError::InvalidGain,
        CrossoverError::BufferLengthMismatch,
        CrossoverError::NonFiniteSample,
    ];
    for err in errs {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn kaiser_window_is_symmetric_and_peaks_at_center() {
    let Ok(cfg) = KaiserCrossoverConfig::new_two_way(48_000.0, 65, 1_000.0, 8.0, 1) else {
        assert!(false);
        return;
    };
    let Ok(dsp) = KaiserLinearPhaseCrossover::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(center_val) = dsp.kaiser_window_sample(32) else {
        assert!(false);
        return;
    };
    assert!((center_val - 1.0).abs() < 1e-6);
    for i in 0..32 {
        let Ok(left) = dsp.kaiser_window_sample(i) else {
            assert!(false);
            return;
        };
        let Ok(right) = dsp.kaiser_window_sample(64 - i) else {
            assert!(false);
            return;
        };
        assert!((left - right).abs() < 1e-6);
        assert!(left <= center_val + 1e-6);
    }
}
