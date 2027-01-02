use super::*;

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let err = CrossoverConfig::new(4_000.0, 200.0, 2_000.0);
    assert_eq!(err, Err(CrossoverError::InvalidSampleRate));
    assert!(
        CrossoverError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let err = CrossoverConfig::new(48_000.0, 0.0, 2_000.0);
    assert_eq!(err, Err(CrossoverError::InvalidLowMidFrequency));

    let err = CrossoverConfig::new(48_000.0, 200.0, 24_000.0);
    assert_eq!(err, Err(CrossoverError::InvalidMidHighFrequency));

    let err = CrossoverConfig::new(48_000.0, 2_000.0, 2_000.0);
    assert_eq!(err, Err(CrossoverError::InvalidFrequencyOrder));

    let mut cfg = CrossoverConfig::new(48_000.0, 200.0, 2_000.0).ok();
    assert!(cfg.is_some());
    if let Some(ref mut c) = cfg {
        c.low_gain = f64::NAN;
        assert_eq!(c.validate(), Err(CrossoverError::InvalidBandGain));
    }
}

#[test]
fn math_helpers_preserve_identities() {
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1e-12);
    assert!((sqrt_f64(0.0)).abs() < 1e-15);
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1e-12);

    let angles = [
        -TAU, -2.3, -FRAC_PI_2, -0.7, 0.0, 0.35, FRAC_PI_4, 1.1, FRAC_PI_2, 2.7, PI, 5.0,
    ];
    for a in angles {
        let (s, c) = sin_cos_f64(a);
        assert!((s * s + c * c - 1.0).abs() < 1e-12);
    }
}

#[test]
fn analytical_summed_magnitude_is_flat_across_spectrum() {
    let cfg = match CrossoverConfig::new(48_000.0, 250.0, 2_500.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let xover = match Lr4Crossover3Way::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let freqs = [
        20.0, 50.0, 125.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 18_000.0, 22_000.0,
    ];
    for f in freqs {
        let mag = xover.summed_magnitude_response(f);
        assert!((mag - 1.0).abs() < 1e-9);
    }
}

#[test]
fn crossover_frequencies_hit_minus_6db_and_stopband_attenuates() {
    let cfg = match CrossoverConfig::new(48_000.0, 200.0, 2_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let xover = match Lr4Crossover3Way::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };

    let at_low_mid = xover.magnitude_response_sq(200.0);
    assert!((sqrt_f64(at_low_mid.low) - 0.5).abs() < 1e-6);

    let at_mid_high = xover.magnitude_response_sq(2_000.0);
    assert!((sqrt_f64(at_mid_high.high) - 0.5).abs() < 1e-4);
    assert!((sqrt_f64(at_mid_high.high) - sqrt_f64(at_mid_high.mid)).abs() < 1e-12);

    let low_stop = sqrt_f64(xover.magnitude_response_sq(2_000.0).low);
    assert!(low_stop < 0.001);

    let high_stop = sqrt_f64(xover.magnitude_response_sq(200.0).high);
    assert!(high_stop < 0.001);

    let one_oct_above = sqrt_f64(xover.magnitude_response_sq(400.0).low);
    assert!(one_oct_above < 0.07);
}

#[test]
fn time_domain_sine_sum_matches_unity_rms() {
    let sr = 48_000.0;
    let cfg = match CrossoverConfig::new(sr, 250.0, 2_500.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut xover = match Lr4Crossover3Way::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let test_freqs = [80.0, 250.0, 1_000.0, 2_500.0, 8_000.0];
    for f in test_freqs {
        xover.reset();
        let mut in_sq = 0.0_f64;
        let mut out_sq = 0.0_f64;
        let mut count = 0_usize;
        for n in 0..9_600 {
            let (s, _) = sin_cos_f64(TAU * f * (n as f64) / sr);
            let out = xover.process_sample_summed(s);
            if n >= 7_200 {
                in_sq += s * s;
                out_sq += out * out;
                count += 1;
            }
        }
        let in_rms = sqrt_f64(in_sq / (count as f64));
        let out_rms = sqrt_f64(out_sq / (count as f64));
        assert!((out_rms - in_rms).abs() < 1e-4);
    }
}

#[test]
fn mute_solo_and_gain_controls_work_as_expected() {
    let cfg = match CrossoverConfig::new(48_000.0, 250.0, 2_500.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut xover = match Lr4Crossover3Way::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    xover.set_band_solos(false, true, false);
    let b = xover.process_sample(1.0);
    assert_eq!(b.low, 0.0);
    assert_eq!(b.high, 0.0);

    xover.set_band_solos(false, false, false);
    xover.set_band_mutes(true, false, true);
    let b2 = xover.process_sample(1.0);
    assert_eq!(b2.low, 0.0);
    assert_eq!(b2.high, 0.0);

    xover.set_band_mutes(false, false, false);
    assert!(xover.set_band_gains(2.0, 0.5, 1.5).is_ok());
    assert_eq!(
        xover.set_band_gains(f64::INFINITY, 1.0, 1.0),
        Err(CrossoverError::InvalidBandGain)
    );
    assert_eq!(xover.config().low_gain, 2.0);
}

#[test]
fn reset_and_dynamic_updates_keep_state_clean() {
    let cfg = match CrossoverConfig::new(48_000.0, 200.0, 2_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut xover = match Lr4Crossover3Way::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let first = xover.process_sample(1.0);
    let _ = xover.process_sample(0.5);
    xover.reset();
    let second = xover.process_sample(1.0);
    assert_eq!(first, second);

    assert_eq!(
        xover.set_frequencies(3_000.0, 1_000.0),
        Err(CrossoverError::InvalidFrequencyOrder)
    );
    assert_eq!(xover.config().low_mid_hz, 200.0);
    assert!(xover.set_frequencies(300.0, 3_000.0).is_ok());
    assert!(xover.set_sample_rate(96_000.0).is_ok());
    assert!((xover.summed_magnitude_response(1_500.0) - 1.0).abs() < 1e-9);
}

#[test]
fn block_processing_and_stereo_symmetry() {
    let cfg = match CrossoverConfig::new(48_000.0, 250.0, 2_500.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut mono = match Lr4Crossover3Way::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let input = [1.0, 0.0, -0.5, 0.25];
    let mut low = [0.0; 4];
    let mut mid = [0.0; 4];
    let mut high = [0.0; 3];
    assert_eq!(
        mono.process_block(&input, &mut low, &mut mid, &mut high),
        Err(CrossoverError::BufferLengthMismatch)
    );
    let mut high_ok = [0.0; 4];
    assert!(
        mono.process_block(&input, &mut low, &mut mid, &mut high_ok)
            .is_ok()
    );

    let mut out_sum = [0.0; 4];
    mono.reset();
    assert!(mono.process_block_summed(&input, &mut out_sum).is_ok());
    for i in 0..4 {
        assert!((out_sum[i] - (low[i] + mid[i] + high_ok[i])).abs() < 1e-12);
    }

    assert_eq!(
        mono.process_sample_checked(f64::NAN),
        Err(CrossoverError::InvalidInputSample)
    );

    let mut stereo = match Lr4Crossover3WayStereo::new(cfg) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let mut left_out = [0.0; 4];
    let mut right_out = [0.0; 4];
    assert!(
        stereo
            .process_stereo_block(&input, &input, &mut left_out, &mut right_out)
            .is_ok()
    );
    for i in 0..4 {
        assert!((left_out[i] - right_out[i]).abs() < 1e-15);
        assert!((left_out[i] - out_sum[i]).abs() < 1e-15);
    }
}
