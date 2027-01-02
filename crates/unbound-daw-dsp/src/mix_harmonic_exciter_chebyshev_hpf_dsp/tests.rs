use super::{
    ExciterConfig, ExciterError, HarmonicExciter, abs_f64, chebyshev_t, cos_f64, db_to_linear,
    exp_f64, harmonic_nyquist_gain, linear_to_db, ln_f64, sin_f64, sqrt_f64, tanh_f64,
};
use core::f64::consts::PI;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

#[test]
fn config_default_is_valid() {
    let cfg = ExciterConfig::default();
    assert!(cfg.validate().is_ok());
    let exciter = HarmonicExciter::new(cfg);
    assert!(exciter.is_ok());
}

#[test]
fn config_validation_rejects_invalid_fields() {
    let mut cfg = ExciterConfig::default();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidSampleRate));

    cfg = ExciterConfig::default();
    cfg.crossover_hz = 50.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidCrossoverFreq));

    cfg = ExciterConfig::default();
    cfg.drive_db = 48.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidDriveDb));

    cfg = ExciterConfig::default();
    cfg.even_amount = 1.5;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidHarmonicLevel));

    cfg = ExciterConfig::default();
    cfg.odd_amount = -0.1;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidHarmonicLevel));

    cfg = ExciterConfig::default();
    cfg.even_order_tilt = f64::NAN;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidTilt));

    cfg = ExciterConfig::default();
    cfg.band_limit_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidBandLimitFreq));

    cfg = ExciterConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidOutputTrimDb));

    cfg = ExciterConfig::default();
    cfg.dry_wet = 1.2;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidDryWet));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        ExciterError::InvalidSampleRate,
        ExciterError::InvalidCrossoverFreq,
        ExciterError::InvalidDriveDb,
        ExciterError::InvalidHarmonicLevel,
        ExciterError::InvalidTilt,
        ExciterError::InvalidBandLimitFreq,
        ExciterError::InvalidOutputTrimDb,
        ExciterError::InvalidDryWet,
        ExciterError::InvalidOrder,
        ExciterError::InvalidBuffer,
    ];
    let mut idx = 0usize;
    while idx < errors.len() {
        let msg = errors[idx].message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        idx += 1;
    }
}

#[test]
fn math_helpers_accuracy() {
    assert!(approx_eq(sin_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sin_f64(0.5 * PI), 1.0, 1.0e-10));
    assert!(approx_eq(cos_f64(0.0), 1.0, 1.0e-10));
    assert!(approx_eq(cos_f64(PI), -1.0, 1.0e-10));
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(ln_f64(exp_f64(2.5)), 2.5, 1.0e-9));
    assert!(approx_eq(sqrt_f64(9.0), 3.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(0.25), 0.5, 1.0e-12));
    assert!(approx_eq(tanh_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(tanh_f64(30.0), 1.0, 1.0e-12));
    assert!(approx_eq(tanh_f64(-30.0), -1.0, 1.0e-12));
    assert!(approx_eq(linear_to_db(db_to_linear(-6.0)), -6.0, 1.0e-8));
}

#[test]
fn chebyshev_polynomial_values_and_bounds() {
    assert_eq!(chebyshev_t(0, 0.3), Ok(1.0));
    assert_eq!(chebyshev_t(1, 0.3), Ok(0.3));
    if let Ok(v2) = chebyshev_t(2, 0.5) {
        assert!(approx_eq(v2, -0.5, 1.0e-12));
    } else {
        assert!(false);
    }
    if let Ok(v3) = chebyshev_t(3, 0.5) {
        assert!(approx_eq(v3, -1.0, 1.0e-12));
    } else {
        assert!(false);
    }
    if let Ok(v4) = chebyshev_t(4, 0.0) {
        assert!(approx_eq(v4, 1.0, 1.0e-12));
    } else {
        assert!(false);
    }
    if let Ok(v5) = chebyshev_t(5, 1.0) {
        assert!(approx_eq(v5, 1.0, 1.0e-12));
    } else {
        assert!(false);
    }
    assert_eq!(chebyshev_t(6, 0.2), Err(ExciterError::InvalidOrder));
}

#[test]
fn even_odd_harmonic_symmetry() {
    let mut cfg = ExciterConfig::default();
    cfg.crossover_hz = 1000.0;
    cfg.band_limit_hz = 20000.0;
    cfg.sample_rate_hz = 48000.0;
    cfg.even_amount = 1.0;
    cfg.odd_amount = 1.0;
    let exciter = match HarmonicExciter::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (even_pos, odd_pos) = exciter.shape_static(0.4);
    let (even_neg, odd_neg) = exciter.shape_static(-0.4);
    assert!(approx_eq(even_pos, even_neg, 1.0e-12));
    assert!(approx_eq(odd_pos, -odd_neg, 1.0e-12));
}

#[test]
fn nyquist_band_limit_attenuates_high_order_harmonics() {
    let g2 = harmonic_nyquist_gain(2, 4_000.0, 16_000.0, 48_000.0);
    let g5 = harmonic_nyquist_gain(5, 4_000.0, 16_000.0, 48_000.0);
    assert!(approx_eq(g2, 1.0, 1.0e-9));
    assert!(g5 < g2);
    let g5_high = harmonic_nyquist_gain(5, 8_000.0, 16_000.0, 48_000.0);
    assert!(approx_eq(g5_high, 0.0, 1.0e-12));
}

#[test]
fn hpf_crossover_suppresses_low_frequency_excitation() {
    let mut cfg = ExciterConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.crossover_hz = 3_000.0;
    cfg.dry_wet = 1.0;
    let mut exciter_low = match HarmonicExciter::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut exciter_high = match HarmonicExciter::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut i = 0usize;
    while i < 2048 {
        let t = (i as f64) / cfg.sample_rate_hz;
        let low = 0.5 * sin_f64(2.0 * PI * 80.0 * t);
        let high = 0.5 * sin_f64(2.0 * PI * 4_500.0 * t);
        let _ = exciter_low.process_sample(low);
        let _ = exciter_high.process_sample(high);
        i += 1;
    }

    assert!(exciter_high.telemetry().hpf_energy_sq > exciter_low.telemetry().hpf_energy_sq * 50.0);
    assert!(exciter_high.telemetry().wet_peak_abs > exciter_low.telemetry().wet_peak_abs * 10.0);
}

#[test]
fn dry_wet_zero_passes_dry_signal() {
    let mut cfg = ExciterConfig::default();
    cfg.dry_wet = 0.0;
    let mut exciter = match HarmonicExciter::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.0, 0.25, -0.5, 0.75, -0.1];
    let mut output = [0.0; 5];
    assert_eq!(exciter.process_block(&input, &mut output), Ok(()));
    let mut idx = 0usize;
    while idx < input.len() {
        assert!(approx_eq(input[idx], output[idx], 1.0e-12));
        idx += 1;
    }
}

#[test]
fn sanitization_and_reset_determinism() {
    let mut exciter = match HarmonicExciter::new(ExciterConfig::default()) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let y_nan = exciter.process_sample(f64::NAN);
    let y_inf = exciter.process_sample(f64::INFINITY);
    let y_ninf = exciter.process_sample(f64::NEG_INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(y_ninf.is_finite());

    exciter.reset();
    let mut first = [0.1, 0.4, -0.3, 0.2, -0.5, 0.35];
    exciter.process_block_in_place(&mut first);
    exciter.reset();
    let mut second = [0.1, 0.4, -0.3, 0.2, -0.5, 0.35];
    exciter.process_block_in_place(&mut second);

    let mut idx = 0usize;
    while idx < first.len() {
        assert_eq!(first[idx], second[idx]);
        idx += 1;
    }
    assert_eq!(exciter.telemetry().samples_processed, 6);
}

#[test]
fn buffer_mismatch_and_f32_block_processing() {
    let mut exciter = match HarmonicExciter::new(ExciterConfig::default()) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input_f64 = [0.1, 0.2, 0.3];
    let mut output_short = [0.0; 2];
    assert_eq!(
        exciter.process_block(&input_f64, &mut output_short),
        Err(ExciterError::InvalidBuffer)
    );

    let input_f32 = [0.1_f32, -0.2_f32, 0.3_f32, -0.4_f32];
    let mut output_f32 = [0.0_f32; 4];
    assert_eq!(
        exciter.process_block_f32(&input_f32, &mut output_f32),
        Ok(())
    );
    let mut idx = 0usize;
    while idx < output_f32.len() {
        assert!(output_f32[idx].is_finite());
        idx += 1;
    }
}

#[test]
fn update_config_refreshes_attenuation_gains() {
    let mut exciter = match HarmonicExciter::new(ExciterConfig::default()) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let initial_gains = exciter.harmonic_attenuation_gains();
    let mut cfg = *exciter.config();
    cfg.crossover_hz = 7_000.0;
    cfg.band_limit_hz = 12_000.0;
    assert_eq!(exciter.update_config(cfg), Ok(()));
    let updated_gains = exciter.harmonic_attenuation_gains();
    assert!(updated_gains[3] <= initial_gains[3]);
    assert!(exciter.telemetry().alias_attenuation_db <= 0.001);
}
