use super::*;

#[test]
fn core_math_accuracy_matches_std() {
    let vals = [0.001, 0.125, 0.5, 1.0, 2.5, 10.0, 123.456];
    for &v in &vals {
        assert!((sqrt_f64(v) - v.sqrt()).abs() < 1.0e-12);
        assert!((ln_f64(v) - v.ln()).abs() < 1.0e-12);
        assert!((log10_f64(v) - v.log10()).abs() < 1.0e-12);
    }
    let angles = [-3.0, -1.5, -0.7, 0.0, 0.4, 1.2, 2.8, 5.5];
    for &a in &angles {
        let (s, c) = sin_cos_f64(a);
        assert!((s - a.sin()).abs() < 1.0e-12);
        assert!((c - a.cos()).abs() < 1.0e-12);
        assert!((atan_f64(a) - a.atan()).abs() < 1.0e-12);
    }
    let exps = [-12.0, -2.5, 0.0, 1.3, 6.0];
    for &e in &exps {
        let err = (exp_f64(e) - e.exp()).abs() / e.exp();
        assert!(err < 1.0e-12);
    }
}

#[test]
fn pivot_frequency_is_exact_zero_db_fulcrum() {
    let sr = 48_000.0;
    let pivots = [120.0, 500.0, 1_000.0, 2_500.0, 8_000.0];
    let tilts = [-12.0, -6.0, 0.0, 6.0, 12.0];
    for &pivot in &pivots {
        for &tilt in &tilts {
            let coeffs = match TiltShelfCoeffs::compute(sr, pivot, tilt) {
                Ok(c) => c,
                Err(e) => panic!("{e}"),
            };
            assert!(coeffs.is_stable());
            let pt = match coeffs.evaluate_response(pivot) {
                Ok(p) => p,
                Err(e) => panic!("{e}"),
            };
            assert!(pt.magnitude_db.abs() < 1.0e-9);
        }
    }
}

#[test]
fn complementary_dc_and_nyquist_gains() {
    let sr = 48_000.0;
    let tilt = 9.0;
    let coeffs = match TiltShelfCoeffs::compute(sr, 1_000.0, tilt) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let dc_db = linear_to_db(coeffs.evaluate_dc_gain_linear());
    let nyq_db = linear_to_db(coeffs.evaluate_nyquist_gain_linear());
    assert!((dc_db - (-4.5)).abs() < 1.0e-9);
    assert!((nyq_db - 4.5).abs() < 1.0e-9);
    assert!((dc_db + nyq_db).abs() < 1.0e-9);
    assert!((coeffs.low_gain_db() + coeffs.high_gain_db()).abs() < 1.0e-12);

    let dc_pt = match coeffs.evaluate_response(0.0) {
        Ok(p) => p,
        Err(e) => panic!("{e}"),
    };
    let nyq_pt = match coeffs.evaluate_response(sr * 0.5) {
        Ok(p) => p,
        Err(e) => panic!("{e}"),
    };
    assert!((dc_pt.magnitude_db - (-4.5)).abs() < 1.0e-9);
    assert!((nyq_pt.magnitude_db - 4.5).abs() < 1.0e-9);
}

#[test]
fn analog_prototype_odd_symmetry_around_pivot() {
    let sr = 96_000.0;
    let pivot = 1_000.0;
    let coeffs = match TiltShelfCoeffs::compute(sr, pivot, 8.0) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let ratios = [1.5, 2.0, 4.0, 8.0];
    for &r in &ratios {
        let low = match coeffs.evaluate_analog_complex(pivot / r) {
            Ok(z) => z.magnitude_db(),
            Err(e) => panic!("{e}"),
        };
        let high = match coeffs.evaluate_analog_complex(pivot * r) {
            Ok(z) => z.magnitude_db(),
            Err(e) => panic!("{e}"),
        };
        assert!((low + high).abs() < 1.0e-9);
    }
}

#[test]
fn flat_tilt_is_bit_accurate_unity_response() {
    let sr = 48_000.0;
    let params = TiltShelfPreset::Flat.to_params();
    let mut mono = match TiltShelfMono::new(sr, params) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    for i in 0..256 {
        let x = ((i as f64) * 0.13).sin() * 0.7;
        let y = mono.process_sample(x);
        assert!((y - x).abs() < 1.0e-12);
    }
}

#[test]
fn smoothing_ramp_avoids_instant_jump_and_converges() {
    let sr = 48_000.0;
    let mut mono = match TiltShelfMono::from_preset(sr, TiltShelfPreset::Flat) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    let target = TiltShelfParams {
        pivot_hz: 1_000.0,
        tilt_db: 12.0,
        output_gain_db: 0.0,
        mix: 1.0,
        smoothing_ms: 20.0,
        bypass: false,
    };
    assert!(mono.set_params(target).is_ok());
    let _ = mono.process_sample(0.25);
    let early_tilt = mono.coeffs().tilt_db;
    assert!(early_tilt > 0.0 && early_tilt < 0.5);

    let mut buf = [0.1; 16_384];
    mono.process_block(&mut buf);
    assert!((mono.coeffs().tilt_db - 12.0).abs() < 1.0e-4);
}

#[test]
fn sine_steady_state_matches_analytical_response() {
    let sr = 48_000.0;
    let pivot = 1_000.0;
    let tilt = 6.0;
    let params = TiltShelfParams {
        pivot_hz: pivot,
        tilt_db: tilt,
        output_gain_db: 0.0,
        mix: 1.0,
        smoothing_ms: 0.0,
        bypass: false,
    };
    let freqs = [125.0, pivot, 8_000.0];
    for &freq in &freqs {
        let mut mono = match TiltShelfMono::new(sr, params) {
            Ok(m) => m,
            Err(e) => panic!("{e}"),
        };
        let expected_db = match mono.evaluate_response(freq) {
            Ok(p) => p.magnitude_db,
            Err(e) => panic!("{e}"),
        };
        let mut sum_sq_in = 0.0_f64;
        let mut sum_sq_out = 0.0_f64;
        let measure_start = 9_600;
        let total = 19_200;
        for n in 0..total {
            let x = (TAU_F64 * freq * (n as f64) / sr).sin();
            let y = mono.process_sample(x);
            if n >= measure_start {
                sum_sq_in += x * x;
                sum_sq_out += y * y;
            }
        }
        let measured_db = linear_to_db(sqrt_f64(sum_sq_out / sum_sq_in));
        assert!((measured_db - expected_db).abs() < 0.01);
    }
}

#[test]
fn stereo_processing_matches_mono_and_checks_length() {
    let sr = 48_000.0;
    let params = TiltShelfPreset::WarmDark.to_params();
    let mut mono = match TiltShelfMono::new(sr, params) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    let mut stereo = match TiltShelfStereo::new(sr, params) {
        Ok(s) => s,
        Err(e) => panic!("{e}"),
    };
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    for i in 0..128 {
        let v = ((i as f64) * 0.21).cos() * 0.5;
        left[i] = v;
        right[i] = v;
    }
    let mut mono_buf = left;
    mono.process_block(&mut mono_buf);
    assert!(stereo.process_blocks(&mut left, &mut right).is_ok());
    for i in 0..128 {
        assert!((left[i] - mono_buf[i]).abs() < 1.0e-12);
        assert!((right[i] - mono_buf[i]).abs() < 1.0e-12);
    }
    let mut short = [0.0; 64];
    let err = stereo.process_blocks(&mut left, &mut short);
    assert!(matches!(
        err,
        Err(TiltShelfError::InvalidBufferLength {
            left_len: 128,
            right_len: 64
        })
    ));
}

#[test]
fn bypass_and_non_finite_input_sanitization() {
    let sr = 48_000.0;
    let mut params = TiltShelfPreset::BroadcastPresence.to_params();
    params.bypass = true;
    let mut mono = match TiltShelfMono::new(sr, params) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(mono.process_sample(0.42), 0.42);
    assert_eq!(mono.process_sample(f64::NAN), 0.0);
    assert_eq!(mono.process_sample(f64::INFINITY), 0.0);
    assert_eq!(mono.stats().processed_samples, 3);
    assert_eq!(mono.stats().sanitized_inputs, 2);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad_sr = TiltShelfCoeffs::compute(1_000.0, 100.0, 0.0);
    assert!(matches!(bad_sr, Err(TiltShelfError::InvalidSampleRate(_))));
    if let Err(e) = bad_sr {
        assert!(format!("{e}").contains("采样率无效"));
    }

    let bad_pivot = TiltShelfCoeffs::compute(48_000.0, 30_000.0, 0.0);
    assert!(matches!(
        bad_pivot,
        Err(TiltShelfError::InvalidPivotHz { .. })
    ));
    if let Err(e) = bad_pivot {
        assert!(format!("{e}").contains("枢轴频率无效"));
    }

    let bad_tilt = TiltShelfCoeffs::compute(48_000.0, 1_000.0, 40.0);
    assert!(matches!(bad_tilt, Err(TiltShelfError::InvalidTiltDb(_))));
    if let Err(e) = bad_tilt {
        assert!(format!("{e}").contains("倾斜增益无效"));
    }
}

#[test]
fn group_delay_matches_numerical_phase_derivative() {
    let sr = 48_000.0;
    let df = 0.05;
    let d_omega = TAU_F64 * df / sr;
    let pos = match TiltShelfCoeffs::compute(sr, 1_000.0, 6.0) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let neg = match TiltShelfCoeffs::compute(sr, 1_000.0, -6.0) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    for &f in &[100.0, 500.0, 1_000.0, 4_000.0, 16_000.0] {
        let pt_pos = match pos.evaluate_response(f) {
            Ok(p) => p,
            Err(e) => panic!("{e}"),
        };
        let pt_neg = match neg.evaluate_response(f) {
            Ok(p) => p,
            Err(e) => panic!("{e}"),
        };
        let p_lo = match pos.evaluate_response(f - df) {
            Ok(p) => p.phase_rad,
            Err(e) => panic!("{e}"),
        };
        let p_hi = match pos.evaluate_response(f + df) {
            Ok(p) => p.phase_rad,
            Err(e) => panic!("{e}"),
        };
        let mut d_phase = p_hi - p_lo;
        if d_phase > PI_F64 {
            d_phase -= TAU_F64;
        } else if d_phase < -PI_F64 {
            d_phase += TAU_F64;
        }
        let numerical_gd = -d_phase / (2.0 * d_omega);
        assert!(pt_pos.group_delay_samples.is_finite());
        assert!((pt_pos.group_delay_samples - numerical_gd).abs() < 1.0e-5);
        assert!((pt_pos.group_delay_samples + pt_neg.group_delay_samples).abs() < 1.0e-9);
    }
    let pivot_pt = match pos.evaluate_response(1_000.0) {
        Ok(p) => p,
        Err(e) => panic!("{e}"),
    };
    assert!(pivot_pt.group_delay_samples.abs() < 1.0e-9);
}

#[test]
fn all_presets_validate_and_stay_stable() {
    let presets = [
        TiltShelfPreset::Flat,
        TiltShelfPreset::WarmDark,
        TiltShelfPreset::BrightAir,
        TiltShelfPreset::VocalClarity,
        TiltShelfPreset::MasteringTiltGentle,
        TiltShelfPreset::BroadcastPresence,
    ];
    for preset in presets {
        let params = preset.to_params();
        assert!(params.validate(48_000.0).is_ok());
        let coeffs = match TiltShelfCoeffs::compute(48_000.0, params.pivot_hz, params.tilt_db) {
            Ok(c) => c,
            Err(e) => panic!("{e}"),
        };
        assert!(coeffs.is_stable());
    }
}
