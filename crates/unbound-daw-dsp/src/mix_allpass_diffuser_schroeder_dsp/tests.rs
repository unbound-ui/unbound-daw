use super::{
    SchroederDiffuserConfig, SchroederDiffuserError, SchroederDiffuserNetwork,
    analyze_prime_ratios, are_pairwise_coprime, compute_prime_delay_schedule, gcd_usize, is_prime,
    next_prime_at_least,
};

#[test]
fn prime_helpers_work_as_expected() {
    assert!(!is_prime(0));
    assert!(!is_prime(1));
    assert!(is_prime(2));
    assert!(is_prime(17));
    assert!(is_prime(347));
    assert!(!is_prime(348));
    assert_eq!(gcd_usize(347, 113), 1);
    assert_eq!(gcd_usize(24, 18), 6);
    assert_eq!(next_prime_at_least(10), Some(11));
    assert_eq!(next_prime_at_least(347), Some(347));
    assert!(are_pairwise_coprime(&[13, 37, 113, 347]));
    assert!(!are_pairwise_coprime(&[12, 18, 25]));
}

#[test]
fn prime_delay_schedule_and_ratio_report_are_valid() {
    let schedule = compute_prime_delay_schedule(97, 4, 1.45);
    assert!(schedule.is_ok());
    let delays = match schedule {
        Ok(value) => value,
        Err(_) => return,
    };
    let report = analyze_prime_ratios(&delays[..4]);
    assert!(report.is_ok());
    if let Ok(info) = report {
        assert_eq!(info.stage_count, 4);
        assert!(info.all_prime);
        assert!(info.pairwise_coprime);
        assert!(info.min_ratio >= 1.2);
        assert!(info.max_ratio >= info.min_ratio);
    }
}

#[test]
fn config_validation_rejects_bad_parameters_with_chinese_errors() {
    let bad_rate = SchroederDiffuserConfig::new_prime_cascade(4_000.0, 4, 97, 1.4, 0.5, 1.0);
    assert_eq!(bad_rate, Err(SchroederDiffuserError::InvalidSampleRate));
    assert!(
        SchroederDiffuserError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let bad_stages = SchroederDiffuserConfig::new_prime_cascade(48_000.0, 0, 97, 1.4, 0.5, 1.0);
    assert_eq!(bad_stages, Err(SchroederDiffuserError::InvalidStageCount));

    let bad_gain = SchroederDiffuserConfig::new_prime_cascade(48_000.0, 4, 97, 1.4, 0.99, 1.0);
    assert_eq!(bad_gain, Err(SchroederDiffuserError::InvalidFeedbackGain));

    let bad_mix = SchroederDiffuserConfig::new_prime_cascade(48_000.0, 4, 97, 1.4, 0.5, 1.2);
    assert_eq!(bad_mix, Err(SchroederDiffuserError::InvalidMix));

    let non_prime = SchroederDiffuserConfig {
        sample_rate_hz: 48_000.0,
        stage_count: 2,
        delays_samples: [100, 101, 0, 0, 0, 0, 0, 0],
        gains: [0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        wet_mix: 1.0,
    };
    assert_eq!(
        non_prime.validate(),
        Err(SchroederDiffuserError::NonPrimeDelay)
    );

    let duplicate = SchroederDiffuserConfig {
        sample_rate_hz: 48_000.0,
        stage_count: 2,
        delays_samples: [101, 101, 0, 0, 0, 0, 0, 0],
        gains: [0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        wet_mix: 1.0,
    };
    assert_eq!(
        duplicate.validate(),
        Err(SchroederDiffuserError::DuplicateDelay)
    );
}

#[test]
fn single_stage_allpass_preserves_impulse_energy() {
    let config = SchroederDiffuserConfig {
        sample_rate_hz: 48_000.0,
        stage_count: 1,
        delays_samples: [37, 0, 0, 0, 0, 0, 0, 0],
        gains: [0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        wet_mix: 1.0,
    };
    let mut net = match SchroederDiffuserNetwork::new(config) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut energy = 0.0_f64;
    let first = net.process_sample(1.0);
    assert!((first - 0.7).abs() < 1.0e-6);
    energy += (first as f64) * (first as f64);

    let mut i = 1usize;
    while i < 1200 {
        let out = net.process_sample(0.0);
        energy += (out as f64) * (out as f64);
        i += 1;
    }

    assert!((energy - 1.0).abs() < 1.0e-4);
}

#[test]
fn cascade_diffuses_impulse_and_resets_cleanly() {
    let config = match SchroederDiffuserConfig::new_prime_cascade(48_000.0, 4, 37, 1.7, 0.65, 1.0) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut net = match SchroederDiffuserNetwork::new(config) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(net.active_stage_count(), 4);
    assert!(net.total_delay_samples() > 150);

    let mut block = [0.0_f32; 4096];
    block[0] = 1.0;
    net.process_block_in_place(&mut block);

    let mut energy = 0.0_f64;
    let mut nonzero_count = 0usize;
    for sample in block.iter() {
        assert!(sample.is_finite());
        let val = *sample as f64;
        energy += val * val;
        if sample.abs() > 1.0e-6 {
            nonzero_count += 1;
        }
    }

    assert!(energy > 0.99 && energy < 1.01);
    assert!(nonzero_count > 100);

    net.reset();
    let silent = net.process_sample(0.0);
    assert_eq!(silent, 0.0);
}

#[test]
fn dry_mix_and_non_finite_inputs_stay_safe() {
    let config = match SchroederDiffuserConfig::new_prime_cascade(48_000.0, 3, 29, 1.5, 0.5, 0.0) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut net = match SchroederDiffuserNetwork::new(config) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(net.process_sample(0.42), 0.42);
    assert_eq!(net.process_sample(f32::NAN), 0.0);
    assert_eq!(net.process_sample(f32::INFINITY), 0.0);
    assert_eq!(net.set_wet_mix(0.5), Ok(()));
    assert_eq!(net.set_stage_gain(0, -0.6), Ok(()));
    assert_eq!(
        net.set_stage_gain(3, 0.5),
        Err(SchroederDiffuserError::InvalidStageIndex)
    );
}
