use super::*;

#[test]
fn config_validation_rejects_out_of_range_and_uses_chinese_errors() {
    let mut cfg = KarplusExciterConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidSampleRate));
    assert!(
        MixKarplusError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = KarplusExciterConfig::default();
    cfg.freq_hz = 5.0;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidFrequency));
    assert!(MixKarplusError::InvalidFrequency.message().contains("基频"));

    cfg = KarplusExciterConfig::default();
    cfg.pluck_position = 0.01;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidPluckPosition));
    assert!(
        MixKarplusError::InvalidPluckPosition
            .message()
            .contains("拨弦")
    );

    cfg = KarplusExciterConfig::default();
    cfg.damping = 1.2;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidDamping));
    assert!(MixKarplusError::InvalidDamping.message().contains("阻尼"));

    cfg = KarplusExciterConfig::default();
    cfg.stiffness = 0.99;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidStiffness));
    assert!(MixKarplusError::InvalidStiffness.message().contains("色散"));

    cfg = KarplusExciterConfig::default();
    cfg.decay_seconds = 0.01;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidDecaySeconds));
    assert!(
        MixKarplusError::InvalidDecaySeconds
            .message()
            .contains("衰减")
    );

    cfg = KarplusExciterConfig::default();
    cfg.body_mix = 1.5;
    assert_eq!(cfg.validate(), Err(MixKarplusError::InvalidBodyMix));
    assert!(MixKarplusError::InvalidBodyMix.message().contains("共鸣体"));
}

#[test]
fn core_math_helpers_match_expected_accuracy() {
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(2.0) - 1.414_213_562_373_095_1) < 1.0e-12);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(PI * 0.5) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(PI) + 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(1.75)) - 1.75) < 1.0e-11);
    assert!(abs_f64(pow_f64(2.0, 3.0) - 8.0) < 1.0e-10);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(tanh_f64(10.0) > 0.9999);
    assert!(tanh_f64(-10.0) < -0.9999);
    assert!(abs_f64(midi_note_to_hz(69.0, 440.0) - 440.0) < 1.0e-9);
    assert!(abs_f64(midi_note_to_hz(57.0, 440.0) - 220.0) < 1.0e-9);
}

#[test]
fn pluck_generates_bounded_decaying_energy() -> Result<(), MixKarplusError> {
    let cfg = KarplusExciterConfig {
        sample_rate_hz: 48_000.0,
        freq_hz: 220.0,
        decay_seconds: 0.6,
        damping: 0.4,
        stiffness: 0.2,
        body_mix: 0.35,
        ..KarplusExciterConfig::default()
    };
    let mut engine = KarplusWaveguideEngine::new(cfg)?;
    engine.trigger_pluck(57.0, 0.9)?;

    let mut early_energy = 0.0;
    let mut late_energy = 0.0;
    let mut i = 0;
    while i < 24_000 {
        let s = engine.process_sample(0.0);
        assert!(s.is_finite());
        assert!(s.abs() <= 4.0);
        let e = (s * s) as f64;
        if i < 2_400 {
            early_energy += e;
        } else if i >= 21_600 {
            late_energy += e;
        }
        i += 1;
    }

    assert!(early_energy > 1.0);
    assert!(late_energy < early_energy * 0.45);
    assert_eq!(engine.telemetry().total_samples, 24_000);
    Ok(())
}

#[test]
fn dispersion_allpass_is_unit_magnitude_stable() {
    let mut ap = DispersionAllpass::new(0.55);
    let mut energy_in = 0.0;
    let mut energy_out = 0.0;
    let mut i = 0;
    while i < 512 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = ap.process(x);
        assert!(y.is_finite());
        energy_in += x * x;
        energy_out += y * y;
        i += 1;
    }
    assert!(abs_f64(energy_out - energy_in) < 1.0e-6);
}

#[test]
fn damping_filter_attenuates_high_frequencies() {
    let mut lp = DampingFilter::new(0.75);
    let mut energy_low = 0.0;
    let mut energy_high = 0.0;
    let mut i = 0;
    while i < 1024 {
        let x = sin_f64(TAU * 100.0 * (i as f64) / 48_000.0);
        let y = lp.process(x);
        if i >= 256 {
            energy_low += y * y;
        }
        i += 1;
    }
    lp.reset();
    i = 0;
    while i < 1024 {
        let x = sin_f64(TAU * 14_000.0 * (i as f64) / 48_000.0);
        let y = lp.process(x);
        if i >= 256 {
            energy_high += y * y;
        }
        i += 1;
    }
    assert!(energy_low > energy_high * 5.0);
}

#[test]
fn pluck_comb_filter_notches_target_harmonic() {
    let mut comb = PluckCombFilter::new(4, 0.25, 1.0);
    let mut energy_dc = 0.0;
    let mut energy_notch = 0.0;
    let mut i = 0;
    while i < 128 {
        let y = comb.process(1.0);
        if i >= 16 {
            energy_dc += y * y;
        }
        i += 1;
    }
    comb.reset();
    i = 0;
    while i < 128 {
        let x = sin_f64(TAU * (i as f64) / 4.0);
        let y = comb.process(x);
        if i >= 16 {
            energy_notch += y * y;
        }
        i += 1;
    }
    assert!(energy_dc < 1.0e-12);
    assert!(energy_notch < 1.0e-12);
}

#[test]
fn modal_body_bank_presets_and_custom_modes() -> Result<(), MixKarplusError> {
    let mut bank = ModalBodyBank::new(48_000.0, BodyPreset::AcousticGuitar);
    assert_eq!(bank.active_modes(), 8);
    assert_eq!(bank.preset(), BodyPreset::AcousticGuitar);

    let y_impulse = bank.process_mono(1.0);
    assert!(y_impulse.is_finite());
    assert!(abs_f64(y_impulse) > 1.0e-4);

    bank.apply_preset(BodyPreset::MetallicPlate);
    assert_eq!(bank.preset(), BodyPreset::MetallicPlate);
    let (l, r) = bank.process_stereo(0.8);
    assert!(l.is_finite() && r.is_finite());

    let custom = ModalModeSpec {
        freq_hz: 512.0,
        q: 12.0,
        gain: 0.75,
        pan: -0.5,
    };
    bank.set_mode(0, custom)?;
    assert_eq!(bank.preset(), BodyPreset::Custom);

    let err_idx = bank.set_mode(99, custom);
    assert_eq!(err_idx, Err(MixKarplusError::InvalidModeIndex));
    assert!(MixKarplusError::InvalidModeIndex.message().contains("越界"));
    Ok(())
}

#[test]
fn pitch_estimator_tracks_pure_sine_wave() {
    let sr = 48_000.0;
    let target_hz = 330.0;
    let mut est = PitchEstimator::new(sr);
    let mut i = 0;
    while i < 1024 {
        let s = sin_f64(TAU * target_hz * (i as f64) / sr);
        est.push(s);
        i += 1;
    }
    let detected = est.compute_estimate();
    assert!(abs_f64(detected - target_hz) < 5.0);
}

#[test]
fn stereo_block_processing_and_glide_update_cleanly() -> Result<(), MixKarplusError> {
    let cfg = KarplusExciterConfig {
        sample_rate_hz: 48_000.0,
        freq_hz: 196.0,
        interpolation: InterpolationMode::Linear,
        excitation_shape: ExcitationShape::TriangularPluck,
        ..KarplusExciterConfig::default()
    };
    let mut engine = KarplusWaveguideEngine::new(cfg)?;
    engine.trigger_pluck_hz(196.0, 0.85)?;
    engine.set_glide_ms(12.0);
    engine.set_pitch_hz(293.66)?;

    let input = [0.0f32; 256];
    let mut left = [0.0f32; 256];
    let mut right = [0.0f32; 256];
    engine.process_block_stereo(&input, &mut left, &mut right);

    let mut diff_sum = 0.0f32;
    let mut i = 0;
    while i < 256 {
        assert!(left[i].is_finite() && right[i].is_finite());
        diff_sum += (left[i] - right[i]).abs();
        i += 1;
    }
    assert!(diff_sum > 0.01);
    let tel = engine.telemetry();
    assert!(tel.smoothed_freq_hz > 196.0);
    assert!(tel.smoothed_freq_hz < 294.0);
    Ok(())
}

#[test]
fn engine_handles_nan_and_inf_external_input_safely() -> Result<(), MixKarplusError> {
    let mut engine = KarplusWaveguideEngine::new(KarplusExciterConfig::default())?;
    let mut out = [0.0f32; 8];
    let bad = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        100.0,
        -100.0,
        0.0,
        0.5,
        -0.5,
    ];
    engine.process_block(&bad, &mut out);
    let mut i = 0;
    while i < out.len() {
        assert!(out[i].is_finite());
        assert!(out[i].abs() <= 4.0);
        i += 1;
    }
    engine.reset();
    let t = engine.telemetry();
    assert!(t.rms_energy < 1.0e-12);
    assert!(t.peak_level < 1.0e-12);
    Ok(())
}

#[test]
fn runtime_setters_validate_and_reject_invalid_values() -> Result<(), MixKarplusError> {
    let mut engine = KarplusWaveguideEngine::new(KarplusExciterConfig::default())?;
    assert_eq!(
        engine.set_pitch_hz(f64::NAN),
        Err(MixKarplusError::InvalidFrequency)
    );
    assert_eq!(
        engine.set_pluck_position(0.8),
        Err(MixKarplusError::InvalidPluckPosition)
    );
    assert_eq!(
        engine.set_damping(-0.1),
        Err(MixKarplusError::InvalidDamping)
    );
    assert_eq!(
        engine.set_stiffness(1.1),
        Err(MixKarplusError::InvalidStiffness)
    );
    assert_eq!(
        engine.set_decay_seconds(100.0),
        Err(MixKarplusError::InvalidDecaySeconds)
    );
    assert_eq!(
        engine.set_body_mix(-0.2),
        Err(MixKarplusError::InvalidBodyMix)
    );
    assert_eq!(
        engine.trigger_pluck(200.0, 0.5),
        Err(MixKarplusError::InvalidMidiNote)
    );
    assert_eq!(
        engine.trigger_pluck_hz(220.0, 2.0),
        Err(MixKarplusError::InvalidVelocity)
    );
    engine.set_body_preset(BodyPreset::CelloChamber);
    assert_eq!(engine.telemetry().active_modes, 8);
    Ok(())
}
