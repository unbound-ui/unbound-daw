use super::{
    CrossoverBandCount, CrossoverConfig, CrossoverError, Lr4MultibandCrossover, Lr4StereoCrossover,
};

const TEST_SR: f64 = 48_000.0;

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn assert_flat_sum(xover: &Lr4MultibandCrossover, freqs: &[f64], max_err: f64) {
    for &f in freqs {
        let mag = xover.sum_magnitude_at(f);
        assert!(mag.is_ok());
        let val = mag.ok().unwrap_or(0.0);
        assert!((val - 1.0).abs() <= max_err);
    }
}

#[test]
fn two_band_phase_coherent_summation_flat() {
    let config = CrossoverConfig::new(
        TEST_SR,
        CrossoverBandCount::Two,
        [1_000.0, 4_000.0, 8_000.0],
        10.0,
    );
    assert!(config.is_ok());
    let mut xover = Lr4MultibandCrossover::new(config.ok().unwrap_or(CrossoverConfig {
        sample_rate: TEST_SR,
        band_count: CrossoverBandCount::Two,
        crossovers_hz: [1_000.0, 4_000.0, 8_000.0],
        smoothing_ms: 10.0,
    }))
    .ok()
    .unwrap_or_else(|| fallback_xover());
    let freqs = [
        20.0, 50.0, 120.0, 500.0, 1_000.0, 2_000.0, 6_000.0, 12_000.0, 20_000.0,
    ];
    assert_flat_sum(&xover, &freqs, 1e-11);
    let check = xover.verify_impulse_summation(1_024, 1e-11);
    assert!(check.passed);
    assert!(check.max_abs_error <= 1e-11);
    assert!(check.rms_error <= 1e-12);
    let low_at_fc = xover.band_magnitude_at(0, 1_000.0).ok().unwrap_or(0.0);
    let high_at_fc = xover.band_magnitude_at(1, 1_000.0).ok().unwrap_or(0.0);
    assert!((low_at_fc - 0.5).abs() <= 1e-10);
    assert!((high_at_fc - 0.5).abs() <= 1e-10);
}

fn fallback_xover() -> Lr4MultibandCrossover {
    let cfg = CrossoverConfig {
        sample_rate: TEST_SR,
        band_count: CrossoverBandCount::Two,
        crossovers_hz: [1_000.0, 4_000.0, 8_000.0],
        smoothing_ms: 10.0,
    };
    match Lr4MultibandCrossover::new(cfg) {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

#[test]
fn three_band_phase_coherent_summation_flat() {
    let cfg = CrossoverConfig::default_for(TEST_SR, CrossoverBandCount::Three);
    assert!(cfg.is_ok());
    let mut xover = match cfg.and_then(Lr4MultibandCrossover::new) {
        Ok(v) => v,
        Err(_) => fallback_xover(),
    };
    let freqs = [
        20.0, 60.0, 120.0, 250.0, 600.0, 1_200.0, 3_500.0, 7_000.0, 14_000.0, 20_000.0,
    ];
    assert_flat_sum(&xover, &freqs, 1e-10);
    let check = xover.verify_impulse_summation(2_048, 1e-10);
    assert!(check.passed);
    assert!(check.max_abs_error <= 1e-10);
    let b0_dc = xover.band_magnitude_at(0, 20.0).ok().unwrap_or(0.0);
    let b2_dc = xover.band_magnitude_at(2, 20.0).ok().unwrap_or(1.0);
    assert!(b0_dc > 0.99);
    assert!(b2_dc < 1e-5);
}

#[test]
fn four_band_phase_coherent_summation_flat() {
    let cfg = CrossoverConfig::default_for(TEST_SR, CrossoverBandCount::Four);
    assert!(cfg.is_ok());
    let mut xover = match cfg.and_then(Lr4MultibandCrossover::new) {
        Ok(v) => v,
        Err(_) => fallback_xover(),
    };
    let freqs = [
        20.0, 45.0, 80.0, 160.0, 400.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 18_000.0, 20_000.0,
    ];
    assert_flat_sum(&xover, &freqs, 1e-10);
    let check = xover.verify_impulse_summation(2_048, 1e-10);
    assert!(check.passed);
    assert!(check.max_abs_error <= 1e-10);
    let b0_high = xover.band_magnitude_at(0, 16_000.0).ok().unwrap_or(1.0);
    let b3_high = xover.band_magnitude_at(3, 16_000.0).ok().unwrap_or(0.0);
    assert!(b0_high < 1e-5);
    assert!(b3_high > 0.99);
}

#[test]
fn cutoff_smoothing_prevents_clicks_and_converges() {
    let cfg = match CrossoverConfig::new(
        TEST_SR,
        CrossoverBandCount::Two,
        [400.0, 2_000.0, 6_000.0],
        20.0,
    ) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut xover = match Lr4MultibandCrossover::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut i = 0;
    while i < 512 {
        let _ = xover.process_sample(0.25);
        i += 1;
    }
    let res = xover.set_crossovers_hz([2_400.0, 5_000.0, 8_000.0]);
    assert!(res.is_ok());
    assert!(xover.is_smoothing());
    let before = xover.process_sample(0.25);
    let after_first = xover.current_crossovers_hz()[0];
    assert!(after_first > 400.0);
    assert!(after_first < 2_400.0);
    let mut prev_low = before[0];
    let mut max_step = 0.0;
    let mut n = 0;
    while n < 20_000 {
        let out = xover.process_sample(0.25);
        let step = (out[0] - prev_low).abs();
        if step > max_step {
            max_step = step;
        }
        prev_low = out[0];
        assert!(out[0].is_finite());
        assert!(out[1].is_finite());
        n += 1;
    }
    assert!(max_step < 0.05);
    assert!(!xover.is_smoothing());
    assert!((xover.current_crossovers_hz()[0] - 2_400.0).abs() <= 1e-3);
}

#[test]
fn sanitizes_nan_inf_and_denormals() {
    let mut xover = match Lr4MultibandCrossover::with_defaults(TEST_SR, CrossoverBandCount::Four) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let bad_inputs = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-30, -1e-28];
    for &sample in &bad_inputs {
        let out = xover.process_sample(sample);
        let mut b = 0;
        while b < 4 {
            assert!(out[b].is_finite());
            b += 1;
        }
    }
    let tel = xover.telemetry();
    assert_eq!(tel.sanitized_samples, 3);
    assert!(tel.flushed_denormals >= 2);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errs = [
        CrossoverError::InvalidSampleRate,
        CrossoverError::NonFiniteFrequency,
        CrossoverError::FrequencyOutOfRange,
        CrossoverError::FrequenciesNotAscending,
        CrossoverError::InvalidSmoothingTime,
        CrossoverError::BufferLengthMismatch,
        CrossoverError::BandOutputMissing,
        CrossoverError::InvalidBandIndex,
    ];
    for &err in &errs {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(contains_cjk(msg));
    }
}

#[test]
fn rejects_invalid_configurations_and_buffers() {
    assert_eq!(
        CrossoverConfig::new(
            100.0,
            CrossoverBandCount::Two,
            [1_000.0, 2_000.0, 4_000.0],
            10.0
        ),
        Err(CrossoverError::InvalidSampleRate)
    );
    assert_eq!(
        CrossoverConfig::new(
            TEST_SR,
            CrossoverBandCount::Two,
            [f64::NAN, 2_000.0, 4_000.0],
            10.0
        ),
        Err(CrossoverError::NonFiniteFrequency)
    );
    assert_eq!(
        CrossoverConfig::new(
            TEST_SR,
            CrossoverBandCount::Two,
            [10.0, 2_000.0, 4_000.0],
            10.0
        ),
        Err(CrossoverError::FrequencyOutOfRange)
    );
    assert_eq!(
        CrossoverConfig::new(
            TEST_SR,
            CrossoverBandCount::Three,
            [1_000.0, 1_000.0, 4_000.0],
            10.0
        ),
        Err(CrossoverError::FrequenciesNotAscending)
    );
    assert_eq!(
        CrossoverConfig::new(
            TEST_SR,
            CrossoverBandCount::Four,
            [200.0, 1_000.0, 1_010.0],
            10.0
        ),
        Err(CrossoverError::FrequenciesNotAscending)
    );
    assert_eq!(
        CrossoverConfig::new(
            TEST_SR,
            CrossoverBandCount::Two,
            [1_000.0, 2_000.0, 4_000.0],
            999.0
        ),
        Err(CrossoverError::InvalidSmoothingTime)
    );

    let mut xover = match Lr4MultibandCrossover::with_defaults(TEST_SR, CrossoverBandCount::Three) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let input = [0.1, 0.2, 0.3, 0.4];
    let mut b0 = [0.0; 4];
    let mut b1 = [0.0; 4];
    assert_eq!(
        xover.process_block(&input, &mut [&mut b0, &mut b1]),
        Err(CrossoverError::BandOutputMissing)
    );
    let mut b2 = [0.0; 3];
    assert_eq!(
        xover.process_block(&input, &mut [&mut b0, &mut b1, &mut b2]),
        Err(CrossoverError::BufferLengthMismatch)
    );
    assert_eq!(
        xover.band_magnitude_at(3, 1_000.0),
        Err(CrossoverError::InvalidBandIndex)
    );
}

#[test]
fn block_and_stereo_processing_match_sample_path() {
    let cfg = match CrossoverConfig::default_for(TEST_SR, CrossoverBandCount::Four) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut single = match Lr4MultibandCrossover::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut block_xover = single;
    let mut stereo = match Lr4StereoCrossover::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let input = [1.0, -0.5, 0.25, 0.0, 0.75, -0.25, 0.125, -0.125];
    let mut b0 = [0.0; 8];
    let mut b1 = [0.0; 8];
    let mut b2 = [0.0; 8];
    let mut b3 = [0.0; 8];
    let res = block_xover.process_block(&input, &mut [&mut b0, &mut b1, &mut b2, &mut b3]);
    assert!(res.is_ok());
    let mut i = 0;
    while i < input.len() {
        let s = single.process_sample(input[i]);
        let (sl, sr) = stereo.process_stereo(input[i], input[i]);
        assert!((s[0] - b0[i]).abs() <= 1e-15);
        assert!((s[1] - b1[i]).abs() <= 1e-15);
        assert!((s[2] - b2[i]).abs() <= 1e-15);
        assert!((s[3] - b3[i]).abs() <= 1e-15);
        assert!((s[0] - sl[0]).abs() <= 1e-15);
        assert!((s[3] - sr[3]).abs() <= 1e-15);
        i += 1;
    }
}

#[test]
fn sample_rate_and_band_count_switch_works() {
    let mut xover = match Lr4MultibandCrossover::with_defaults(44_100.0, CrossoverBandCount::Two) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!(xover.set_sample_rate(96_000.0).is_ok());
    assert_eq!(xover.sample_rate(), 96_000.0);
    assert!(
        xover
            .set_band_count(CrossoverBandCount::Four, [120.0, 900.0, 6_000.0])
            .is_ok()
    );
    assert_eq!(xover.band_count(), CrossoverBandCount::Four);
    let check = xover.verify_impulse_summation(2_048, 1e-10);
    assert!(check.passed);
    let f32_out = xover.process_sample_f32(0.5_f32);
    assert!(f32_out[0].is_finite());
    assert!(f32_out[3].is_finite());
}
