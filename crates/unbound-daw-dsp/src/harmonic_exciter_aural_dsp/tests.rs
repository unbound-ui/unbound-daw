use super::*;

#[test]
fn core_math_helpers_match_expected_precision() {
    assert!((core_sqrt_f32(9.0) - 3.0).abs() < 1.0e-5);
    assert!((core_sqrt_f32(2.0) - core::f32::consts::SQRT_2).abs() < 1.0e-5);
    assert_eq!(core_sqrt_f32(-4.0), 0.0);

    assert!((core_exp_f32(0.0) - 1.0).abs() < 1.0e-5);
    assert!((core_exp_f32(1.0) - core::f32::consts::E).abs() < 1.0e-4);
    assert!((core_ln_f32(1.0)).abs() < 1.0e-5);
    assert!((core_ln_f32(core::f32::consts::E) - 1.0).abs() < 1.0e-3);

    let (s0, c0) = core_sin_cos_f32(0.0);
    assert!(s0.abs() < 1.0e-5);
    assert!((c0 - 1.0).abs() < 1.0e-5);

    let (sp, cp) = core_sin_cos_f32(core::f32::consts::FRAC_PI_2);
    assert!((sp - 1.0).abs() < 1.0e-4);
    assert!(cp.abs() < 1.0e-4);

    assert!((core_tanh_f32(0.0)).abs() < 1.0e-6);
    assert!(core_tanh_f32(1.5) > 0.89 && core_tanh_f32(1.5) < 0.92);
    assert!((core_tanh_f32(-1.5) + core_tanh_f32(1.5)).abs() < 1.0e-6);

    assert!((db_to_lin(0.0) - 1.0).abs() < 1.0e-5);
    assert!((db_to_lin(6.020_6) - 2.0).abs() < 1.0e-2);
    assert!(lin_to_db(1.0).abs() < 1.0e-3);
}

#[test]
fn param_validation_rejects_invalid_ranges() {
    let mut p = ExciterParams::default();
    assert!(p.validate().is_ok());

    p.sample_rate_hz = 100.0;
    assert_eq!(p.validate(), Err(ExciterError::InvalidSampleRate));
    p.sample_rate_hz = 48_000.0;

    p.drive_db = 30.0;
    assert_eq!(p.validate(), Err(ExciterError::InvalidDrive));
    p.drive_db = 6.0;

    p.mix = 1.5;
    assert_eq!(p.validate(), Err(ExciterError::InvalidMix));
    p.mix = 0.3;

    p.crossover_hz = 25_000.0;
    assert_eq!(p.validate(), Err(ExciterError::InvalidFrequency));
    p.crossover_hz = 3_200.0;

    p.harmonic_balance = -0.1;
    assert_eq!(p.validate(), Err(ExciterError::InvalidHarmonicBalance));
    p.harmonic_balance = 0.5;

    p.output_trim_db = -30.0;
    assert_eq!(p.validate(), Err(ExciterError::InvalidOutputTrim));
    p.output_trim_db = 0.0;

    p.crossover_q = 12.0;
    assert_eq!(p.validate(), Err(ExciterError::InvalidQ));
    p.crossover_q = 0.707_1;

    p.air_tilt_db = 20.0;
    assert_eq!(p.validate(), Err(ExciterError::InvalidTilt));
    p.air_tilt_db = 1.0;

    p.dynamic_attack_ms = 0.01;
    assert_eq!(p.validate(), Err(ExciterError::InvalidAttackRelease));
}

#[test]
fn bypass_passes_input_through_unchanged() {
    let params = ExciterParams {
        bypass: true,
        ..ExciterParams::default()
    };
    let mut exciter = match AuralHarmonicExciter::new(params) {
        Ok(e) => e,
        Err(_) => return,
    };
    let input = [0.0, 0.25, -0.5, 0.75, -0.125];
    let mut buf = input;
    exciter.process_block_mono(&mut buf);
    for (a, b) in input.iter().zip(buf.iter()) {
        assert!((a - b).abs() < 1.0e-6);
    }
    assert_eq!(exciter.telemetry().excited_peak, 0.0);
}

#[test]
fn exciter_adds_harmonics_above_crossover() {
    let params = ExciterParams {
        sample_rate_hz: 48_000.0,
        crossover_hz: 2_000.0,
        post_highpass_hz: 1_500.0,
        post_lowpass_hz: 18_000.0,
        drive_db: 12.0,
        mix: 0.6,
        dynamic_gate_enabled: false,
        mode: ExciterMode::HybridDual,
        ..ExciterParams::default()
    };
    let mut exciter = match AuralHarmonicExciter::new(params) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut max_diff = 0.0_f32;
    for i in 0..512 {
        let phase = 2.0 * core::f32::consts::PI * 4_000.0 * (i as f32) / 48_000.0;
        let (x, _) = core_sin_cos_f32(phase);
        let y = exciter.process_sample_mono(x * 0.5);
        assert!(y.is_finite());
        let diff = (y - x * 0.5).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 0.05);
    assert!(exciter.telemetry().excited_peak > 0.05);
    assert!(exciter.telemetry().harmonic_rms() > 0.01);
}

#[test]
fn stereo_block_length_mismatch_returns_error() {
    let mut exciter = match AuralHarmonicExciter::new(ExciterParams::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 3];
    assert_eq!(
        exciter.process_block_stereo(&mut left, &mut right),
        Err(ExciterError::BufferLengthMismatch)
    );
}

#[test]
fn non_finite_inputs_are_guarded_without_poisoning_state() {
    let mut exciter = match AuralHarmonicExciter::new(ExciterParams::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let y1 = exciter.process_sample_mono(f32::NAN);
    let y2 = exciter.process_sample_mono(f32::INFINITY);
    let y3 = exciter.process_sample_mono(f32::NEG_INFINITY);
    let y4 = exciter.process_sample_mono(0.2);
    assert!(y1.is_finite() && y2.is_finite() && y3.is_finite() && y4.is_finite());
    assert_eq!(exciter.telemetry().non_finite_guarded, 3);
}

#[test]
fn all_modes_produce_finite_bounded_output() {
    let modes = [
        ExciterMode::WarmEven,
        ExciterMode::AirOdd,
        ExciterMode::HybridDual,
        ExciterMode::FullWaveRect,
    ];
    for mode in modes {
        let params = ExciterParams {
            mode,
            drive_db: 14.0,
            mix: 0.5,
            oversample_2x: true,
            dynamic_gate_enabled: false,
            ..ExciterParams::default()
        };
        let mut exciter = match AuralHarmonicExciter::new(params) {
            Ok(e) => e,
            Err(_) => return,
        };
        let mut peak = 0.0_f32;
        for i in 0..256 {
            let phase = 2.0 * core::f32::consts::PI * 5_000.0 * (i as f32) / 48_000.0;
            let (s, _) = core_sin_cos_f32(phase);
            let out = exciter.process_sample_mono(s * 0.4);
            assert!(out.is_finite());
            peak = peak.max(out.abs());
        }
        assert!(peak > 0.05 && peak < 4.0);
    }
}

#[test]
fn reset_and_update_params_restore_clean_state() {
    let mut exciter = match AuralHarmonicExciter::new(ExciterParams::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut buf = [0.4_f32; 64];
    exciter.process_block_mono(&mut buf);
    assert!(exciter.telemetry().sample_count == 64);

    exciter.reset();
    assert_eq!(exciter.telemetry().sample_count, 0);
    assert_eq!(exciter.telemetry().output_peak, 0.0);

    let next_params = ExciterParams {
        oversample_2x: false,
        drive_db: 9.0,
        ..ExciterParams::default()
    };
    assert!(exciter.update_params(next_params).is_ok());
    assert_eq!(exciter.latency_samples(), 0);
}
