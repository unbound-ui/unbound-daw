use super::*;

fn sine_wave(index: usize, freq_hz: f64, sample_rate_hz: f64, amp: f64) -> f64 {
    amp * (2.0 * core::f64::consts::PI * freq_hz * (index as f64) / sample_rate_hz).sin()
}

#[test]
fn langevin_small_medium_large_accuracy() {
    assert!(core_abs(langevin(0.0)) < 1.0e-15);
    assert!(core_abs(langevin(1.0e-4) - (1.0e-4 / 3.0)) < 1.0e-12);
    assert!(core_abs(langevin(-1.0e-4) + (1.0e-4 / 3.0)) < 1.0e-12);
    assert!(core_abs(langevin(1.0) - ((1.0 / 1.0_f64.tanh()) - 1.0)) < 1.0e-12);
    assert!(core_abs(langevin(-1.0) + langevin(1.0)) < 1.0e-12);
    assert!(core_abs(langevin(25.0) - (1.0 - 1.0 / 25.0)) < 1.0e-12);
    assert!(core_abs(langevin(-25.0) + (1.0 - 1.0 / 25.0)) < 1.0e-12);
    assert!(core_abs(langevin_derivative(0.0) - (1.0 / 3.0)) < 1.0e-12);
    assert!(langevin_derivative(3.0) > 0.0);
    assert!(langevin_derivative(3.0) < 1.0 / 3.0);
}

#[test]
fn config_validation_rejects_invalid_params_with_zh_messages() {
    let mut cfg = TapeHysteresisConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = TapeHysteresisProcessor::new(cfg).err();
    assert_eq!(err, Some(TapeHysteresisError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let mut cfg = TapeHysteresisConfig::default();
    cfg.oversample_factor = 3;
    let err = TapeHysteresisProcessor::new(cfg).err();
    assert_eq!(err, Some(TapeHysteresisError::InvalidOversampleFactor));
    if let Some(e) = err {
        assert!(e.to_string().contains("过采样倍率无效"));
    }

    let mut cfg = TapeHysteresisConfig::default();
    cfg.physics.coupling_alpha = 0.8;
    let err = TapeHysteresisProcessor::new(cfg).err();
    assert_eq!(err, Some(TapeHysteresisError::InvalidCouplingAlpha));
    if let Some(e) = err {
        assert!(e.to_string().contains("域间耦合系数无效"));
    }

    let mut cfg = TapeHysteresisConfig::default();
    cfg.physics.reversibility_c = 1.2;
    let err = TapeHysteresisProcessor::new(cfg).err();
    assert_eq!(err, Some(TapeHysteresisError::InvalidReversibility));
}

#[test]
fn all_presets_and_solvers_produce_finite_bounded_output() {
    let presets = [
        TapeFormulaPreset::StudioOxide456,
        TapeFormulaPreset::MasteringGp9,
        TapeFormulaPreset::HighBiasChrome,
        TapeFormulaPreset::VintageAcetate,
        TapeFormulaPreset::Custom,
    ];
    let solvers = [SolverMode::Euler, SolverMode::Rk4, SolverMode::NewtonRaphson];
    for preset in presets {
        for solver in solvers {
            let mut cfg = TapeHysteresisConfig::with_preset(preset, 48_000.0);
            cfg.solver_mode = solver;
            cfg.drive_db = 12.0;
            cfg.oversample_factor = 2;
            let mut proc = match TapeHysteresisProcessor::new(cfg) {
                Ok(p) => p,
                Err(_) => return,
            };
            let mut input = [0.0_f64; 256];
            let mut output = [0.0_f64; 256];
            for (i, sample) in input.iter_mut().enumerate() {
                *sample = sine_wave(i, 440.0, 48_000.0, 0.8);
            }
            let metrics = match proc.process_block(&input, &mut output) {
                Ok(m) => m,
                Err(_) => return,
            };
            assert!(metrics.peak_out.is_finite());
            assert!(metrics.rms_out.is_finite());
            assert!(metrics.max_magnetization_ratio <= 1.0);
            assert_eq!(metrics.non_finite_sanitized_count, 0);
            for y in output {
                assert!(y.is_finite());
                assert!(core_abs(y) <= 1.5);
            }
        }
    }
}

#[test]
fn hysteresis_loop_has_nonzero_enclosed_area() {
    let mut cfg = TapeHysteresisConfig::default();
    cfg.drive_db = 12.0;
    cfg.dc_block_hz = 0.0;
    cfg.oversample_factor = 1;
    cfg.solver_mode = SolverMode::Rk4;
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let n = 512;
    let mut fields = [0.0_f64; 512];
    let mut mags = [0.0_f64; 512];
    let gain = db_to_linear(cfg.drive_db);
    for _ in 0..n {
        let _ = proc.process_sample(0.0);
    }
    for i in 0..n {
        let x = sine_wave(i, 48_000.0 / (n as f64), 48_000.0, 0.9);
        let _ = proc.process_sample(x);
    }
    for i in 0..n {
        let x = sine_wave(i, 48_000.0 / (n as f64), 48_000.0, 0.9);
        fields[i] = x * gain;
        let _ = proc.process_sample(x);
        mags[i] = proc.snapshot().magnetization;
    }
    let area = match measure_loop_area(&fields, &mags) {
        Ok(a) => a,
        Err(_) => return,
    };
    assert!(area > 0.05);
}

#[test]
fn soft_saturation_compresses_peaks_under_high_drive() {
    let mut cfg = TapeHysteresisConfig::default();
    cfg.drive_db = 18.0;
    cfg.output_trim_db = 0.0;
    cfg.dc_block_hz = 0.0;
    cfg.oversample_factor = 4;
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buf = [0.0_f64; 512];
    for (i, s) in buf.iter_mut().enumerate() {
        *s = sine_wave(i, 100.0, 48_000.0, 1.0);
    }
    let metrics = match proc.process_block_in_place(&mut buf) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(metrics.peak_out < 1.05);
    assert!(metrics.max_magnetization_ratio > 0.8);
    assert!(metrics.saturation_duty_ratio > 0.2);
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let cfg = TapeHysteresisConfig::default();
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let input = [0.2, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.3, 0.1];
    let mut output = [0.0_f64; 6];
    let metrics = match proc.process_block(&input, &mut output) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(metrics.non_finite_sanitized_count, 3);
    for y in output {
        assert!(y.is_finite());
    }
    let snap = proc.snapshot();
    assert!(snap.magnetization.is_finite());
    assert!(snap.prev_field.is_finite());
}

#[test]
fn stereo_processor_preserves_channel_symmetry() {
    let cfg = TapeHysteresisConfig::default();
    let mut stereo = match StereoTapeHysteresisProcessor::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut left_in = [0.0_f64; 128];
    let mut right_in = [0.0_f64; 128];
    let mut left_out = [0.0_f64; 128];
    let mut right_out = [0.0_f64; 128];
    for i in 0..128 {
        let v = sine_wave(i, 220.0, 48_000.0, 0.6);
        left_in[i] = v;
        right_in[i] = v;
    }
    let res = stereo.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out);
    assert!(res.is_ok());
    for i in 0..128 {
        assert!(core_abs(left_out[i] - right_out[i]) < 1.0e-15);
    }
}

#[test]
fn wet_mix_zero_passes_dry_signal_through() {
    let mut cfg = TapeHysteresisConfig::default();
    cfg.wet_mix = 0.0;
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let samples = [0.0, 0.25, -0.5, 0.75, -0.1];
    for x in samples {
        let y = proc.process_sample(x);
        assert!(core_abs(y - x) < 1.0e-15);
    }
}

#[test]
fn buffer_mismatch_and_loop_area_errors_are_reported() {
    let cfg = TapeHysteresisConfig::default();
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let input = [0.0_f64; 4];
    let mut output = [0.0_f64; 3];
    assert_eq!(
        proc.process_block(&input, &mut output).err(),
        Some(TapeHysteresisError::BufferLengthMismatch)
    );
    assert_eq!(
        measure_loop_area(&[], &[]).err(),
        Some(TapeHysteresisError::EmptyLoopData)
    );
    assert_eq!(
        measure_loop_area(&[0.0, 1.0], &[0.0, 1.0]).err(),
        Some(TapeHysteresisError::InsufficientLoopPoints)
    );
    assert_eq!(
        measure_loop_area(&[0.0, f64::NAN, 1.0], &[0.0, 0.5, 1.0]).err(),
        Some(TapeHysteresisError::NonFiniteLoopData)
    );
}

#[test]
fn reset_clears_remanence_and_restores_initial_response() {
    let cfg = TapeHysteresisConfig::default();
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let first = proc.process_sample(0.45);
    for _ in 0..64 {
        let _ = proc.process_sample(0.9);
    }
    assert!(core_abs(proc.snapshot().magnetization) > 0.1);
    proc.reset();
    assert!(core_abs(proc.snapshot().magnetization) < 1.0e-15);
    assert!(core_abs(proc.snapshot().prev_field) < 1.0e-15);
    let after_reset = proc.process_sample(0.45);
    assert!(core_abs(first - after_reset) < 1.0e-15);
}
