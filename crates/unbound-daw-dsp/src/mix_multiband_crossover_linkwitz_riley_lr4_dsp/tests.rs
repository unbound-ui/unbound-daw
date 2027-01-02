use super::{
    BandGains, BiquadCoeffs, CrossoverConfig, CrossoverError, Lr4Crossover, abs_f64, sin_cos_approx,
};
use core::f64::consts::TAU;

fn make_default() -> Lr4Crossover {
    let cfg = CrossoverConfig::new(48_000.0, 250.0, 2_500.0, 0.0).ok();
    match cfg {
        Some(c) => match Lr4Crossover::new(c) {
            Ok(x) => x,
            Err(_) => loop {},
        },
        None => loop {},
    }
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    assert_eq!(
        CrossoverConfig::new(4_000.0, 200.0, 1_500.0, 10.0),
        Err(CrossoverError::InvalidSampleRate)
    );
    assert_eq!(
        CrossoverConfig::new(48_000.0, 10.0, 1_500.0, 10.0),
        Err(CrossoverError::InvalidLowFrequency)
    );
    assert_eq!(
        CrossoverConfig::new(48_000.0, 200.0, 23_000.0, 10.0),
        Err(CrossoverError::InvalidHighFrequency)
    );
    assert_eq!(
        CrossoverConfig::new(48_000.0, 1_000.0, 1_100.0, 10.0),
        Err(CrossoverError::InvalidBandSeparation)
    );
    assert_eq!(
        CrossoverConfig::new(48_000.0, 200.0, 2_000.0, -5.0),
        Err(CrossoverError::InvalidSmoothingTime)
    );
    assert_eq!(
        CrossoverConfig::new(48_000.0, 200.0, 2_000.0, 2_500.0),
        Err(CrossoverError::InvalidSmoothingTime)
    );
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        CrossoverError::InvalidSampleRate,
        CrossoverError::InvalidLowFrequency,
        CrossoverError::InvalidHighFrequency,
        CrossoverError::InvalidBandSeparation,
        CrossoverError::InvalidSmoothingTime,
        CrossoverError::InvalidGain,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn gain_validation_works() {
    assert_eq!(
        BandGains::new(f64::NAN, 1.0, 1.0),
        Err(CrossoverError::InvalidGain)
    );
    assert_eq!(
        BandGains::new(1.0, 65.0, 1.0),
        Err(CrossoverError::InvalidGain)
    );
    let g = BandGains::new(0.5, 1.0, 1.5);
    assert!(g.is_ok());
}

#[test]
fn lr4_sum_magnitude_is_flat_across_spectrum() {
    let xover = make_default();
    let freqs = [
        30.0, 60.0, 125.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 18_000.0,
    ];
    for f in freqs {
        let (_, _, _, sum_db) = xover.magnitude_response_db(f);
        assert!(abs_f64(sum_db) < 0.01);
    }
}

#[test]
fn crossover_points_are_minus_six_db_at_split_frequencies() {
    let xover = make_default();
    let (low_at_250, mid_at_250, _, sum_at_250) = xover.magnitude_response_db(250.0);
    assert!(abs_f64(low_at_250 + 6.0206) < 0.05);
    assert!(abs_f64(mid_at_250 + 6.0206) < 0.15);
    assert!(abs_f64(sum_at_250) < 0.01);

    let (_, mid_at_2500, high_at_2500, sum_at_2500) = xover.magnitude_response_db(2_500.0);
    assert!(abs_f64(mid_at_2500 + 6.0206) < 0.05);
    assert!(abs_f64(high_at_2500 + 6.0206) < 0.05);
    assert!(abs_f64(sum_at_2500) < 0.01);
}

#[test]
fn time_domain_sine_sum_matches_unity_gain() {
    let mut xover = make_default();
    let fs = 48_000.0;
    let freqs = [100.0, 250.0, 1_000.0, 2_500.0, 8_000.0];
    for freq in freqs {
        xover.reset();
        let mut energy_in = 0.0;
        let mut energy_sum = 0.0;
        let mut n = 0_usize;
        while n < 4_800 {
            let (s, _) = sin_cos_approx(TAU * freq * (n as f64) / fs);
            let bands = xover.process_sample(s);
            let summed = bands.sum();
            if n >= 2_400 {
                energy_in += s * s;
                energy_sum += summed * summed;
            }
            n += 1;
        }
        let ratio = energy_sum / energy_in;
        assert!(abs_f64(ratio - 1.0) < 0.005);
    }
}

#[test]
fn smoothing_transitions_crossovers_without_zeroing() {
    let cfg = match CrossoverConfig::new(48_000.0, 200.0, 2_000.0, 20.0) {
        Ok(c) => c,
        Err(_) => loop {},
    };
    let mut xover = match Lr4Crossover::new(cfg) {
        Ok(x) => x,
        Err(_) => loop {},
    };
    assert!(xover.set_crossovers(500.0, 4_000.0).is_ok());
    assert_eq!(xover.current_low_mid_hz(), 200.0);
    assert_eq!(xover.target_low_mid_hz(), 500.0);

    let mut i = 0_usize;
    while i < 200 {
        let _ = xover.process_sample(0.25);
        assert!(xover.current_low_mid_hz() > 199.0 && xover.current_low_mid_hz() < 501.0);
        assert!(xover.current_mid_high_hz() > 1_999.0 && xover.current_mid_high_hz() < 4_001.0);
        i += 1;
    }
    assert!(xover.current_low_mid_hz() > 240.0);
    assert!(xover.current_mid_high_hz() > 2_250.0);

    let mut j = 0_usize;
    while j < 20_000 {
        let _ = xover.process_sample(0.0);
        j += 1;
    }
    assert!(abs_f64(xover.current_low_mid_hz() - 500.0) < 0.01);
    assert!(abs_f64(xover.current_mid_high_hz() - 4_000.0) < 0.01);
}

#[test]
fn allpass_has_unit_magnitude() {
    let ap = BiquadCoeffs::allpass_second_order(48_000.0, 2_500.0);
    let freqs = [20.0, 200.0, 1_000.0, 2_500.0, 8_000.0, 16_000.0];
    for f in freqs {
        let omega = TAU * f / 48_000.0;
        let mag = ap.eval_response(omega).mag();
        assert!(abs_f64(mag - 1.0) < 1.0e-12);
    }
}

#[test]
fn process_block_respects_shortest_slice() {
    let mut xover = make_default();
    let input = [1.0, 0.5, -0.5, -1.0, 0.25];
    let mut out_low = [0.0; 5];
    let mut out_mid = [0.0; 3];
    let mut out_high = [0.0; 5];
    let processed = xover.process_block(&input, &mut out_low, &mut out_mid, &mut out_high);
    assert_eq!(processed, 3);
    assert!(out_low[3] == 0.0 && out_high[3] == 0.0);
}

#[test]
fn non_finite_input_is_sanitized() {
    let mut xover = make_default();
    let bands = xover.process_sample(f64::NAN);
    assert!(bands.low.is_finite());
    assert!(bands.mid.is_finite());
    assert!(bands.high.is_finite());
}
