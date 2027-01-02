use super::{
    DetectionMode, HybridEnvError, HybridEnvelopeConfig, HybridEnvelopeFollower, exp_f64,
    linear_to_db, ln_f64, sqrt_f64,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn core_math_accuracy() {
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(4.0), 2.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(2.0), 1.414_213_562_373_095_1, 1.0e-12));
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(exp_f64(1.0), core::f64::consts::E, 1.0e-10));
    assert!(approx_eq(
        exp_f64(-1.0),
        1.0 / core::f64::consts::E,
        1.0e-10
    ));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_f64(core::f64::consts::E), 1.0, 1.0e-10));
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1.0e-6));
    assert!(approx_eq(linear_to_db(0.5), -6.020_599_9, 1.0e-4));
}

#[test]
fn validation_rejects_bad_configs_with_zh_messages() {
    let err = HybridEnvelopeConfig::default_mix_bus(0.0);
    assert_eq!(err, Err(HybridEnvError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg = match HybridEnvelopeConfig::default_mix_bus(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(HybridEnvError::InvalidAttackMs));
    cfg.attack_ms = 5.0;

    cfg.release_ms = f64::NAN;
    assert_eq!(cfg.validate(), Err(HybridEnvError::InvalidReleaseMs));
    cfg.release_ms = 50.0;

    cfg.rms_window_samples = 0;
    assert_eq!(cfg.validate(), Err(HybridEnvError::InvalidWindowSamples));
    cfg.rms_window_samples = 4097;
    assert_eq!(cfg.validate(), Err(HybridEnvError::InvalidWindowSamples));
    cfg.rms_window_samples = 128;

    cfg.peak_blend = 1.5;
    assert_eq!(cfg.validate(), Err(HybridEnvError::InvalidPeakBlend));
    cfg.peak_blend = 0.5;

    cfg.hold_ms = -1.0;
    assert_eq!(cfg.validate(), Err(HybridEnvError::InvalidHoldMs));
}

#[test]
fn rms_window_and_peak_step_response() -> Result<(), HybridEnvError> {
    let cfg = HybridEnvelopeConfig {
        sample_rate_hz: 48_000.0,
        attack_ms: 0.1,
        release_ms: 20.0,
        rms_window_samples: 16,
        peak_blend: 0.5,
        hold_ms: 0.0,
        mode: DetectionMode::HybridBlend,
    };
    let mut env = HybridEnvelopeFollower::new(cfg)?;
    let mut last = env.process_sample(0.0)?;
    let mut i = 0;
    while i < 16 {
        last = env.process_sample(1.0)?;
        i += 1;
    }
    assert!(approx_eq(env.current_rms_window(), 1.0, 1.0e-9));
    assert!(last.hybrid_env > 0.7);
    assert!(last.is_attacking);

    let after_silence = env.process_sample(0.0)?;
    assert!(!after_silence.is_attacking);
    assert!(after_silence.hybrid_env < last.hybrid_env);
    Ok(())
}

#[test]
fn hold_freezes_release_until_expired() -> Result<(), HybridEnvError> {
    let cfg = HybridEnvelopeConfig {
        sample_rate_hz: 1_000.0,
        attack_ms: 0.05,
        release_ms: 5.0,
        rms_window_samples: 4,
        peak_blend: 1.0,
        hold_ms: 3.0,
        mode: DetectionMode::PeakOnly,
    };
    let mut env = HybridEnvelopeFollower::new(cfg)?;
    assert_eq!(env.hold_samples(), 3);
    let peak = env.process_sample(1.0)?;
    assert!(peak.is_attacking);

    let h1 = env.process_sample(0.0)?;
    let h2 = env.process_sample(0.0)?;
    let h3 = env.process_sample(0.0)?;
    assert!(h1.in_hold);
    assert!(h2.in_hold);
    assert!(h3.in_hold);
    assert!(approx_eq(h1.hybrid_env, peak.hybrid_env, 1.0e-12));
    assert!(approx_eq(h3.hybrid_env, peak.hybrid_env, 1.0e-12));

    let rel = env.process_sample(0.0)?;
    assert!(!rel.in_hold);
    assert!(rel.hybrid_env < peak.hybrid_env);
    Ok(())
}

#[test]
fn hybrid_max_and_crest_factor_and_block_processing() -> Result<(), HybridEnvError> {
    let cfg = HybridEnvelopeConfig {
        sample_rate_hz: 48_000.0,
        attack_ms: 0.2,
        release_ms: 10.0,
        rms_window_samples: 64,
        peak_blend: 0.2,
        hold_ms: 0.0,
        mode: DetectionMode::HybridMax,
    };
    let mut env = HybridEnvelopeFollower::new(cfg)?;
    let input = [0.0_f64, 1.0, 0.0, 0.0, 0.5, -0.5, 0.25, 0.0];
    let mut output = [0.0_f64; 8];
    env.process_block(&input, &mut output)?;
    assert!(output[1] > output[0]);
    assert!(output[4] > output[3]);

    let stereo = env.process_stereo_linked(-0.8, 0.2)?;
    assert!(stereo.peak_env > 0.0);
    assert!(stereo.crest_factor_db >= 0.0);

    let in32 = [0.25_f32, 0.5, -0.5, 0.0];
    let mut out32 = [0.0_f32; 4];
    env.process_block_f32(&in32, &mut out32)?;
    assert!(out32[1] > 0.0);

    let mut short_out = [0.0_f64; 2];
    assert_eq!(
        env.process_block(&input, &mut short_out),
        Err(HybridEnvError::BufferLengthMismatch)
    );
    assert_eq!(
        env.process_sample(f64::INFINITY),
        Err(HybridEnvError::InvalidInputSample)
    );

    env.reset();
    assert!(approx_eq(env.current_hybrid(), 0.0, 1.0e-12));
    Ok(())
}
