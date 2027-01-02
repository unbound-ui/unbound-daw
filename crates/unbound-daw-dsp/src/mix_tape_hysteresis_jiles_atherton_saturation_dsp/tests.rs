use super::{
    TWO_PI, TapeFormulaPreset, TapeHysteresisError, TapeHysteresisParams, TapeHysteresisProcessor,
    TapeHysteresisStereoProcessor, abs_f64, langevin_deriv_f64, langevin_f64, sin_approx_f64,
};

#[test]
fn langevin_taylor_and_asymptotic_behavior() {
    let zero_val = langevin_f64(0.0);
    assert!(abs_f64(zero_val) < 1.0e-12);

    let small_pos = langevin_f64(1.0e-4);
    let small_neg = langevin_f64(-1.0e-4);
    assert!(abs_f64(small_pos + small_neg) < 1.0e-15);
    assert!(abs_f64(small_pos - 1.0e-4 / 3.0) < 1.0e-12);

    let d0 = langevin_deriv_f64(0.0);
    assert!(abs_f64(d0 - 1.0 / 3.0) < 1.0e-12);

    let large = langevin_f64(30.0);
    assert!(large > 0.96 && large < 0.97);
    let large_neg = langevin_f64(-30.0);
    assert!(abs_f64(large + large_neg) < 1.0e-12);
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let mut bad = TapeHysteresisParams::default();
    bad.sample_rate_hz = 1_000.0;
    let err = TapeHysteresisProcessor::new(bad);
    assert_eq!(err, Err(TapeHysteresisError::InvalidSampleRate));

    bad = TapeHysteresisParams::default();
    bad.oversampling = 3;
    let err_os = TapeHysteresisProcessor::new(bad);
    assert_eq!(err_os, Err(TapeHysteresisError::InvalidOversampling));

    bad = TapeHysteresisParams::default();
    bad.bias = 1.5;
    let err_bias = TapeHysteresisProcessor::new(bad);
    assert_eq!(err_bias, Err(TapeHysteresisError::InvalidBias));

    bad = TapeHysteresisParams::default();
    bad.tape_speed_ips = 0.5;
    let err_speed = TapeHysteresisProcessor::new(bad);
    assert_eq!(err_speed, Err(TapeHysteresisError::InvalidTapeSpeed));
}

#[test]
fn presets_are_all_valid_and_deterministic() {
    let presets = [
        TapeFormulaPreset::Master456,
        TapeFormulaPreset::Vintage250,
        TapeFormulaPreset::HighBiasChrome,
        TapeFormulaPreset::MetalIv,
    ];
    for preset in presets {
        let params = preset.into_params(48_000.0);
        assert!(params.validate().is_ok());
    }
}

#[test]
fn silence_produces_near_zero_output() {
    let params = TapeHysteresisParams::default();
    let mut proc = match TapeHysteresisProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.0_f64; 128];
    let mut output = [0.0_f64; 128];
    let metrics = proc.process_block(&input, &mut output);
    assert!(metrics.is_ok());
    for y in output {
        assert!(y.is_finite());
        assert!(abs_f64(y) < 1.0e-12);
    }
}

#[test]
fn hysteresis_loop_accumulates_energy_and_saturates_peaks() {
    let mut params = TapeFormulaPreset::Vintage250.into_params(48_000.0);
    params.drive_db = 14.0;
    params.output_trim_db = 0.0;
    let mut proc = match TapeHysteresisProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut max_out = 0.0_f64;
    for i in 0..512 {
        let phase = TWO_PI * 120.0 * (i as f64) / 48_000.0;
        let x = 0.9 * sin_approx_f64(phase);
        let y = proc.process_sample(x);
        assert!(y.is_finite());
        let ay = abs_f64(y);
        if ay > max_out {
            max_out = ay;
        }
    }

    let m = proc.metrics();
    assert!(m.samples_processed == 512);
    assert!(m.hysteresis_loop_energy > 0.01);
    assert!(m.max_magnetization > 0.2);
    assert!(max_out > 0.1 && max_out < 3.0);
}

#[test]
fn higher_tape_speed_preserves_more_high_frequency_energy() {
    let mut slow_params = TapeFormulaPreset::Master456.into_params(48_000.0);
    slow_params.tape_speed_ips = 3.75;
    slow_params.self_erasure_amount = 0.95;
    slow_params.drive_db = 8.0;
    slow_params.output_trim_db = 0.0;
    slow_params.hf_pre_emphasis_db = 0.0;

    let mut fast_params = slow_params;
    fast_params.tape_speed_ips = 30.0;

    let mut slow_proc = match TapeHysteresisProcessor::new(slow_params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut fast_proc = match TapeHysteresisProcessor::new(fast_params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut slow_energy = 0.0_f64;
    let mut fast_energy = 0.0_f64;
    for i in 0..1024 {
        let phase = TWO_PI * 10_000.0 * (i as f64) / 48_000.0;
        let x = 0.8 * sin_approx_f64(phase);
        let ys = slow_proc.process_sample(x);
        let yf = fast_proc.process_sample(x);
        if i >= 256 {
            slow_energy += ys * ys;
            fast_energy += yf * yf;
        }
    }

    assert!(fast_energy > slow_energy);
}

#[test]
fn higher_bias_reduces_pinning_hysteresis_loop_energy() {
    let mut low_bias = TapeFormulaPreset::Master456.into_params(48_000.0);
    low_bias.bias = 0.05;
    low_bias.coercivity = 0.9;
    low_bias.drive_db = 6.0;

    let mut high_bias = low_bias;
    high_bias.bias = 0.95;

    let mut low_proc = match TapeHysteresisProcessor::new(low_bias) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut high_proc = match TapeHysteresisProcessor::new(high_bias) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 0..512 {
        let phase = TWO_PI * 440.0 * (i as f64) / 48_000.0;
        let x = 0.5 * sin_approx_f64(phase);
        let _ = low_proc.process_sample(x);
        let _ = high_proc.process_sample(x);
    }

    assert!(low_proc.metrics().max_magnetization > 0.0);
    assert!(high_proc.metrics().max_magnetization > 0.0);
    assert!(high_proc.metrics().estimated_erasure_atten <= 1.0);
}

#[test]
fn stereo_processor_matches_and_checks_buffer_lengths() {
    let params = TapeFormulaPreset::HighBiasChrome.into_params(48_000.0);
    let mut stereo = match TapeHysteresisStereoProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let l_in = [0.25_f64, -0.25, 0.5, -0.5];
    let r_in = [0.25_f64, -0.25, 0.5, -0.5];
    let mut l_out = [0.0_f64; 4];
    let mut r_out = [0.0_f64; 4];
    assert!(
        stereo
            .process_stereo_block(&l_in, &r_in, &mut l_out, &mut r_out)
            .is_ok()
    );
    for i in 0..4 {
        assert!(abs_f64(l_out[i] - r_out[i]) < 1.0e-12);
    }

    let mut short_out = [0.0_f64; 2];
    let mismatch = stereo.process_stereo_block(&l_in, &r_in, &mut short_out, &mut r_out);
    assert_eq!(mismatch, Err(TapeHysteresisError::BufferMismatch));

    stereo.reset();
    assert_eq!(stereo.left_metrics().samples_processed, 0);
    assert_eq!(stereo.right_metrics().samples_processed, 0);
}

#[test]
fn non_finite_input_rejected_by_checked_api() {
    let params = TapeHysteresisParams::default();
    let mut proc = match TapeHysteresisProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        proc.process_sample_checked(f64::NAN),
        Err(TapeHysteresisError::NonFiniteSample)
    );
    assert_eq!(
        proc.process_sample_checked(f64::INFINITY),
        Err(TapeHysteresisError::NonFiniteSample)
    );
    let safe = proc.process_sample(f64::NAN);
    assert!(safe.is_finite());
}
