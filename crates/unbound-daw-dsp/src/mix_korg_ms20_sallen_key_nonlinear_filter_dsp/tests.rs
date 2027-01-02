use super::*;

fn measure_rms_sine(
    filter: &mut Ms20StereoFilter,
    freq_hz: f64,
    amp: f64,
    warmup_samples: usize,
    measure_samples: usize,
) -> f64 {
    let sr = filter.sample_rate_hz();
    let omega = 2.0 * PI * freq_hz / sr;
    let mut phase = 0.0_f64;
    for _ in 0..warmup_samples {
        let sample = amp * sin_approx_test(phase);
        let _ = filter.process_mono(sample);
        phase += omega;
        if phase > 2.0 * PI {
            phase -= 2.0 * PI;
        }
    }
    let mut sum_sq = 0.0_f64;
    for _ in 0..measure_samples {
        let sample = amp * sin_approx_test(phase);
        let out = match filter.process_mono(sample) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        sum_sq += out * out;
        phase += omega;
        if phase > 2.0 * PI {
            phase -= 2.0 * PI;
        }
    }
    sqrt_f64(sum_sq / (measure_samples as f64))
}

fn sin_approx_test(phase: f64) -> f64 {
    let mut x = phase;
    while x > PI {
        x -= 2.0 * PI;
    }
    while x < -PI {
        x += 2.0 * PI;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = abs_f64(x);
    let q = if ax > HALF_PI { PI - ax } else { ax };
    let (s, _) = sin_cos_quarter(q);
    sign * s
}

#[test]
fn validation_rejects_invalid_parameters() {
    let defaults = Ms20FilterParams::default();
    assert_eq!(
        Ms20StereoFilter::new(4_000.0, defaults).err(),
        Some(Ms20FilterError::InvalidSampleRate)
    );
    assert_eq!(
        Ms20StereoFilter::new(f64::NAN, defaults).err(),
        Some(Ms20FilterError::InvalidSampleRate)
    );

    let mut bad_cutoff = defaults;
    bad_cutoff.cutoff_hz = 25_000.0;
    assert_eq!(
        Ms20StereoFilter::new(48_000.0, bad_cutoff).err(),
        Some(Ms20FilterError::InvalidCutoffFrequency)
    );

    let mut bad_res = defaults;
    bad_res.resonance = 1.2;
    assert_eq!(
        Ms20StereoFilter::new(48_000.0, bad_res).err(),
        Some(Ms20FilterError::InvalidResonance)
    );

    let mut bad_drive = defaults;
    bad_drive.drive_db = 30.0;
    assert_eq!(
        Ms20StereoFilter::new(48_000.0, bad_drive).err(),
        Some(Ms20FilterError::InvalidDriveDb)
    );

    let mut bad_mix = defaults;
    bad_mix.mix = -0.1;
    assert_eq!(
        Ms20StereoFilter::new(48_000.0, bad_mix).err(),
        Some(Ms20FilterError::InvalidMix)
    );

    assert_eq!(
        Ms20Oversampling::try_from_factor(3),
        Err(Ms20FilterError::InvalidOversampling)
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errs = [
        Ms20FilterError::InvalidSampleRate,
        Ms20FilterError::InvalidCutoffFrequency,
        Ms20FilterError::InvalidHighPassCutoff,
        Ms20FilterError::InvalidLowPassCutoff,
        Ms20FilterError::InvalidResonance,
        Ms20FilterError::InvalidDriveDb,
        Ms20FilterError::InvalidOutputTrimDb,
        Ms20FilterError::InvalidMix,
        Ms20FilterError::InvalidOversampling,
        Ms20FilterError::NonFiniteInput,
    ];
    for err in errs {
        let mut msg = String::new();
        let _ = fmt::Write::write_fmt(&mut msg, format_args!("{err}"));
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn lowpass_attenuates_high_frequencies() {
    let params = Ms20FilterParams {
        cutoff_hz: 1_000.0,
        resonance: 0.2,
        mode: Ms20FilterMode::LowPass,
        oversampling: Ms20Oversampling::X2,
        ..Ms20FilterParams::default()
    };
    let mut filter = match Ms20StereoFilter::new(48_000.0, params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let rms_low = measure_rms_sine(&mut filter, 120.0, 0.25, 2_000, 4_000);
    filter.reset();
    let rms_high = measure_rms_sine(&mut filter, 8_000.0, 0.25, 2_000, 4_000);
    assert!(rms_low > rms_high * 10.0);
}

#[test]
fn highpass_attenuates_low_frequencies() {
    let params = Ms20FilterParams {
        cutoff_hz: 1_500.0,
        resonance: 0.2,
        mode: Ms20FilterMode::HighPass,
        oversampling: Ms20Oversampling::X2,
        ..Ms20FilterParams::default()
    };
    let mut filter = match Ms20StereoFilter::new(48_000.0, params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let rms_low = measure_rms_sine(&mut filter, 100.0, 0.25, 2_000, 4_000);
    filter.reset();
    let rms_high = measure_rms_sine(&mut filter, 8_000.0, 0.25, 2_000, 4_000);
    assert!(rms_high > rms_low * 10.0);
}

#[test]
fn dual_serial_mode_creates_bandpass_shape() {
    let params = Ms20FilterParams {
        hp_cutoff_hz: 400.0,
        hp_resonance: 0.2,
        cutoff_hz: 2_500.0,
        resonance: 0.2,
        mode: Ms20FilterMode::DualSerialHpLp,
        oversampling: Ms20Oversampling::X2,
        ..Ms20FilterParams::default()
    };
    let mut filter = match Ms20StereoFilter::new(48_000.0, params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let rms_sub = measure_rms_sine(&mut filter, 60.0, 0.2, 2_000, 4_000);
    filter.reset();
    let rms_mid = measure_rms_sine(&mut filter, 1_000.0, 0.2, 2_000, 4_000);
    filter.reset();
    let rms_top = measure_rms_sine(&mut filter, 12_000.0, 0.2, 2_000, 4_000);
    assert!(rms_mid > rms_sub * 8.0);
    assert!(rms_mid > rms_top * 8.0);
}

#[test]
fn diode_models_limit_high_resonance_self_oscillation() {
    let models = [
        Ms20DiodeModel::SiliconAsymmetric,
        Ms20DiodeModel::SiliconSymmetric,
        Ms20DiodeModel::GermaniumSoft,
        Ms20DiodeModel::LedAggressive,
    ];
    for model in models {
        let params = Ms20FilterParams {
            cutoff_hz: 800.0,
            resonance: 0.99,
            drive_db: 12.0,
            mode: Ms20FilterMode::LowPass,
            diode_model: model,
            oversampling: Ms20Oversampling::X2,
            ..Ms20FilterParams::default()
        };
        let mut filter = match Ms20StereoFilter::new(48_000.0, params) {
            Ok(f) => f,
            Err(_) => return,
        };
        assert!(filter.telemetry().is_self_oscillating);
        let mut max_abs = 0.0_f64;
        for i in 0..8_000 {
            let input = if i == 0 { 1.0 } else { 0.0 };
            let out = match filter.process_mono(input) {
                Ok(v) => v,
                Err(_) => f64::NAN,
            };
            assert!(out.is_finite());
            let a = abs_f64(out);
            if a > max_abs {
                max_abs = a;
            }
        }
        assert!(max_abs > 0.05);
        assert!(max_abs < 20.0);
    }
}

#[test]
fn asymmetric_silicon_produces_even_harmonic_dc_shift() {
    let params_asym = Ms20FilterParams {
        cutoff_hz: 900.0,
        resonance: 0.85,
        drive_db: 18.0,
        mode: Ms20FilterMode::LowPass,
        diode_model: Ms20DiodeModel::SiliconAsymmetric,
        oversampling: Ms20Oversampling::X4,
        ..Ms20FilterParams::default()
    };
    let mut filter_asym = match Ms20StereoFilter::new(48_000.0, params_asym) {
        Ok(f) => f,
        Err(_) => return,
    };
    let mut params_sym = params_asym;
    params_sym.diode_model = Ms20DiodeModel::SiliconSymmetric;
    let mut filter_sym = match Ms20StereoFilter::new(48_000.0, params_sym) {
        Ok(f) => f,
        Err(_) => return,
    };

    let omega = 2.0 * PI * 900.0 / 48_000.0;
    let mut sum_asym = 0.0_f64;
    let mut sum_sym = 0.0_f64;
    let total = 4_800;
    for i in 0..total {
        let x = 0.8 * sin_approx_test(omega * (i as f64));
        if i >= 1_600 {
            if let Ok(v) = filter_asym.process_mono(x) {
                sum_asym += v;
            }
            if let Ok(v) = filter_sym.process_mono(x) {
                sum_sym += v;
            }
        } else {
            let _ = filter_asym.process_mono(x);
            let _ = filter_sym.process_mono(x);
        }
    }
    let avg_asym = abs_f64(sum_asym / ((total - 1_600) as f64));
    let avg_sym = abs_f64(sum_sym / ((total - 1_600) as f64));
    assert!(avg_asym > avg_sym * 2.0);
}

#[test]
fn stereo_block_and_dry_mix_behave_correctly() {
    let params = Ms20FilterParams {
        mix: 0.0,
        oversampling: Ms20Oversampling::X1,
        ..Ms20FilterParams::default()
    };
    let mut filter = match Ms20StereoFilter::new(48_000.0, params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let mut left = [0.1, -0.25, 0.5, 0.0];
    let mut right = [-0.2, 0.3, -0.4, 0.15];
    let orig_l = left;
    let orig_r = right;
    assert_eq!(filter.process_block_stereo(&mut left, &mut right), Ok(4));
    for i in 0..4 {
        assert!(abs_f64(left[i] - orig_l[i]) < 1e-12);
        assert!(abs_f64(right[i] - orig_r[i]) < 1e-12);
    }
    assert_eq!(
        filter.process_stereo(f64::INFINITY, 0.0),
        Err(Ms20FilterError::NonFiniteInput)
    );
}

#[test]
fn magnitude_response_matches_topology() {
    let lp_params = Ms20FilterParams {
        cutoff_hz: 1_000.0,
        resonance: 0.25,
        mode: Ms20FilterMode::LowPass,
        ..Ms20FilterParams::default()
    };
    let lp = match Ms20StereoFilter::new(48_000.0, lp_params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let dc_db = match lp.magnitude_response_db(0.0) {
        Ok(v) => v,
        Err(_) => -999.0,
    };
    let hi_db = match lp.magnitude_response_db(10_000.0) {
        Ok(v) => v,
        Err(_) => 999.0,
    };
    assert!(abs_f64(dc_db) < 0.01);
    assert!(hi_db < -35.0);

    let hp_params = Ms20FilterParams {
        cutoff_hz: 1_000.0,
        resonance: 0.25,
        mode: Ms20FilterMode::HighPass,
        ..Ms20FilterParams::default()
    };
    let hp = match Ms20StereoFilter::new(48_000.0, hp_params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let hp_low = match hp.magnitude_response_db(100.0) {
        Ok(v) => v,
        Err(_) => 999.0,
    };
    let hp_hi = match hp.magnitude_response_db(10_000.0) {
        Ok(v) => v,
        Err(_) => -999.0,
    };
    assert!(hp_low < -35.0);
    assert!(abs_f64(hp_hi) < 0.2);
}

#[test]
fn core_math_helpers_are_accurate() {
    assert!(abs_f64(tan_approx(0.0)) < 1e-12);
    assert!(abs_f64(tan_approx(PI * 0.25) - 1.0) < 1e-6);
    assert!(abs_f64(tanh_approx(0.0)) < 1e-12);
    assert!(abs_f64(tanh_approx(10.0) - 1.0) < 1e-12);
    assert!(abs_f64(tanh_approx(-10.0) + 1.0) < 1e-12);
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1e-12);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1e-12);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1e-9);
    assert!(abs_f64(linear_to_db(10.0) - 20.0) < 1e-9);
}
