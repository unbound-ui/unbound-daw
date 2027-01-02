use super::*;

#[test]
fn config_validation_rejects_invalid_parameters() {
    assert_eq!(
        Lr4CrossoverConfig::new(4000.0, 200.0, 2000.0),
        Err(Lr4CrossoverError::InvalidSampleRate)
    );
    assert_eq!(
        Lr4CrossoverConfig::new(48_000.0, 5.0, 2000.0),
        Err(Lr4CrossoverError::InvalidLowFrequency)
    );
    assert_eq!(
        Lr4CrossoverConfig::new(48_000.0, 200.0, 24_500.0),
        Err(Lr4CrossoverError::InvalidHighFrequency)
    );
    assert_eq!(
        Lr4CrossoverConfig::new(48_000.0, 2000.0, 200.0),
        Err(Lr4CrossoverError::FrequencyOrderViolation)
    );
    assert_eq!(
        Lr4CrossoverConfig::new(48_000.0, 1000.0, 1100.0),
        Err(Lr4CrossoverError::FrequencyTooClose)
    );
    let ok = Lr4CrossoverConfig::new(48_000.0, 250.0, 2500.0);
    assert!(ok.is_ok());
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        Lr4CrossoverError::InvalidSampleRate,
        Lr4CrossoverError::InvalidLowFrequency,
        Lr4CrossoverError::InvalidHighFrequency,
        Lr4CrossoverError::FrequencyOrderViolation,
        Lr4CrossoverError::FrequencyTooClose,
        Lr4CrossoverError::BufferLengthMismatch,
        Lr4CrossoverError::NonFiniteInput,
        Lr4CrossoverError::InvalidBandGainDb,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    assert_eq!(BandId::Low.label_zh(), "低频段");
    assert_eq!(BandId::Mid.label_zh(), "中频段");
    assert_eq!(BandId::High.label_zh(), "高频段");
}

#[test]
fn phase_aligned_impulse_sum_matches_reference_allpass_chain() {
    let Ok(cfg) = Lr4CrossoverConfig::new(48_000.0, 220.0, 3200.0) else {
        assert!(false);
        return;
    };
    let Ok(mut xover) = Lr4ThreeBandCrossover::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut reference) = ReferenceAllPassChain::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_err = 0.0f64;
    let mut i = 0usize;
    while i < 2048 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let Ok(frame) = xover.process_frame_f64(x) else {
            assert!(false);
            return;
        };
        let ref_out = reference.process_f64(x);
        let diff = (frame.sum() - ref_out).abs();
        if diff > max_err {
            max_err = diff;
        }
        i += 1;
    }
    assert!(max_err < 1.0e-12);
}

#[test]
fn magnitude_response_is_flat_and_minus_6db_at_crossovers() {
    let Ok(cfg) = Lr4CrossoverConfig::new(48_000.0, 250.0, 4000.0) else {
        assert!(false);
        return;
    };
    let Ok(xover) = Lr4ThreeBandCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    let freqs = [
        20.0, 50.0, 100.0, 250.0, 600.0, 1000.0, 2500.0, 4000.0, 8000.0, 16_000.0, 20_000.0,
    ];
    for f in freqs {
        let resp = xover.eval_frequency_response(f);
        assert!(resp.sum_db.abs() < 1.0e-9);
    }

    let at_low = xover.eval_frequency_response(250.0);
    assert!((at_low.low_db - (-6.020_599_913)).abs() < 0.02);
    assert!((at_low.mid_db - (-6.020_599_913)).abs() < 0.02);

    let at_high = xover.eval_frequency_response(4000.0);
    assert!((at_high.mid_db - (-6.020_599_913)).abs() < 0.02);
    assert!((at_high.high_db - (-6.020_599_913)).abs() < 0.02);
}

#[test]
fn band_gain_mute_solo_and_phase_invert_behave_correctly() {
    let Ok(cfg) = Lr4CrossoverConfig::new(48_000.0, 300.0, 3000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut xover) = Lr4ThreeBandCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    assert_eq!(
        xover.set_band_gain_db(BandId::Mid, 30.0),
        Err(Lr4CrossoverError::InvalidBandGainDb)
    );
    assert_eq!(
        xover.set_band_gain_db(BandId::Low, f64::NAN),
        Err(Lr4CrossoverError::InvalidBandGainDb)
    );
    assert!(xover.set_band_gain_db(BandId::Low, -6.0).is_ok());

    xover.set_band_mute(BandId::Low, true);
    let Ok(muted) = xover.process_frame_f64(0.5) else {
        assert!(false);
        return;
    };
    assert_eq!(muted.low, 0.0);

    xover.reset();
    xover.set_band_mute(BandId::Low, false);
    xover.set_band_solo(BandId::High, true);
    let Ok(soloed) = xover.process_frame_f64(0.5) else {
        assert!(false);
        return;
    };
    assert_eq!(soloed.low, 0.0);
    assert_eq!(soloed.mid, 0.0);
    assert!(soloed.high != 0.0);

    xover.reset();
    xover.set_band_solo(BandId::High, false);
    let Ok(normal) = xover.process_frame_f64(0.5) else {
        assert!(false);
        return;
    };
    xover.reset();
    xover.set_band_phase_invert(BandId::High, true);
    let Ok(inverted) = xover.process_frame_f64(0.5) else {
        assert!(false);
        return;
    };
    assert!((normal.high + inverted.high).abs() < 1.0e-12);
}

#[test]
fn non_finite_input_and_buffer_mismatch_return_errors() {
    let Ok(cfg) = Lr4CrossoverConfig::new(44_100.0, 180.0, 2400.0) else {
        assert!(false);
        return;
    };
    let Ok(mut xover) = Lr4ThreeBandCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    assert_eq!(
        xover.process_sample(f32::NAN),
        Err(Lr4CrossoverError::NonFiniteInput)
    );
    assert_eq!(
        xover.process_frame_f64(f64::INFINITY),
        Err(Lr4CrossoverError::NonFiniteInput)
    );

    let inp = [0.1f32, 0.2, 0.3, 0.4];
    let mut low = [0.0f32; 4];
    let mut mid = [0.0f32; 3];
    let mut high = [0.0f32; 4];
    assert_eq!(
        xover.process_split_block(&inp, &mut low, &mut mid, &mut high),
        Err(Lr4CrossoverError::BufferLengthMismatch)
    );

    let mut out = [0.0f32; 3];
    assert_eq!(
        xover.process_sum_block(&inp, &mut out),
        Err(Lr4CrossoverError::BufferLengthMismatch)
    );
}

#[test]
fn split_and_sum_block_match_and_reset_restores_determinism() {
    let Ok(cfg) = Lr4CrossoverConfig::new(48_000.0, 200.0, 2000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut xover) = Lr4ThreeBandCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    let mut inp = [0.0f32; 64];
    let mut i = 0usize;
    while i < 64 {
        inp[i] = sin_cos_f64(0.17 * (i as f64)).0 as f32;
        i += 1;
    }
    let mut low = [0.0f32; 64];
    let mut mid = [0.0f32; 64];
    let mut high = [0.0f32; 64];
    let mut sum = [0.0f32; 64];

    assert!(
        xover
            .process_split_block(&inp, &mut low, &mut mid, &mut high)
            .is_ok()
    );
    xover.reset();
    assert!(xover.process_sum_block(&inp, &mut sum).is_ok());

    i = 0;
    while i < 64 {
        assert!((low[i] + mid[i] + high[i] - sum[i]).abs() < 1.0e-6);
        i += 1;
    }
}

#[test]
fn stereo_wrapper_and_dynamic_crossover_update_work() {
    let Ok(cfg) = Lr4CrossoverConfig::new(96_000.0, 300.0, 5000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut stereo) = StereoLr4ThreeBandCrossover::new(cfg) else {
        assert!(false);
        return;
    };

    let Ok((l1, r1)) = stereo.process_stereo_sample(0.5, -0.5) else {
        assert!(false);
        return;
    };
    assert!((l1.low + r1.low).abs() < 1.0e-6);
    assert!((l1.mid + r1.mid).abs() < 1.0e-6);
    assert!((l1.high + r1.high).abs() < 1.0e-6);

    assert!(stereo.set_crossover_frequencies(400.0, 4000.0).is_ok());
    assert_eq!(stereo.config().low_crossover_hz, 400.0);
    assert_eq!(stereo.config().high_crossover_hz, 4000.0);
    assert_eq!(
        stereo.set_crossover_frequencies(4000.0, 400.0),
        Err(Lr4CrossoverError::FrequencyOrderViolation)
    );

    let l_in = [0.25f32; 16];
    let r_in = [-0.25f32; 16];
    let mut l_out = [0.0f32; 16];
    let mut r_out = [0.0f32; 16];
    stereo.reset();
    assert!(
        stereo
            .process_stereo_sum_block(&l_in, &r_in, &mut l_out, &mut r_out)
            .is_ok()
    );
    let mut i = 0usize;
    while i < 16 {
        assert!((l_out[i] + r_out[i]).abs() < 1.0e-6);
        i += 1;
    }
}
