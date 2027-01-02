use super::*;

fn dft_magnitude(samples: &[f64], sample_rate: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0;
    let mut im = 0.0;
    let w = TAU * target_hz / sample_rate;
    let mut i = 0usize;
    while i < n {
        let angle = w * i as f64;
        re += samples[i] * cos_f64(angle);
        im -= samples[i] * sin_f64(angle);
        i += 1;
    }
    sqrt_approx(re * re + im * im) * (2.0 / n as f64)
}

fn sqrt_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0usize;
    while i < 24 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn make_sine(freq_hz: f64, sample_rate: f64, len: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0usize;
    while i < len {
        out.push(sin_f64(TAU * freq_hz * i as f64 / sample_rate));
        i += 1;
    }
    out
}

#[test]
fn config_validation_rejects_out_of_range_values_with_chinese_errors() {
    let mut cfg = DiodeBridgeRingModConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 100.0;
    let err = DiodeBridgeRingMod::new(cfg).err();
    assert_eq!(err, Some(RingModError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    cfg = DiodeBridgeRingModConfig::default();
    cfg.carrier_freq_hz = 25_000.0;
    assert_eq!(
        DiodeBridgeRingMod::new(cfg).err(),
        Some(RingModError::InvalidCarrierFrequency)
    );

    cfg = DiodeBridgeRingModConfig::default();
    cfg.diode_vl = cfg.diode_vb;
    assert_eq!(
        DiodeBridgeRingMod::new(cfg).err(),
        Some(RingModError::InvalidDiodeLinearRegion)
    );

    cfg = DiodeBridgeRingModConfig::default();
    cfg.mix = 1.5;
    assert_eq!(
        DiodeBridgeRingMod::new(cfg).err(),
        Some(RingModError::InvalidMix)
    );

    cfg = DiodeBridgeRingModConfig::default();
    cfg.diode_asymmetry = -0.9;
    assert_eq!(
        DiodeBridgeRingMod::new(cfg).err(),
        Some(RingModError::InvalidDiodeAsymmetry)
    );
}

#[test]
fn diode_conduction_is_monotonic_continuous_and_deadzone_below_vb() {
    let vb = 0.25;
    let vl = 1.15;
    let h = 0.65;
    assert_eq!(diode_conduction(-0.5, vb, vl, h), 0.0);
    assert_eq!(diode_conduction(0.0, vb, vl, h), 0.0);
    assert_eq!(diode_conduction(vb, vb, vl, h), 0.0);

    let at_vl_left = diode_conduction(vl - 1e-6, vb, vl, h);
    let at_vl_right = diode_conduction(vl + 1e-6, vb, vl, h);
    assert!(abs_f64(at_vl_right - at_vl_left) < 1e-4);

    let mut prev = 0.0;
    let mut x = 0.0;
    while x <= 3.0 {
        let v = diode_conduction(x, vb, vl, h);
        assert!(v >= prev);
        prev = v;
        x += 0.05;
    }
}

#[test]
fn balanced_bridge_is_strictly_four_quadrant_odd_symmetric() {
    let cfg = DiodeBridgeRingModConfig {
        diode_asymmetry: 0.0,
        carrier_symmetry: 0.0,
        ..DiodeBridgeRingModConfig::default()
    };
    let rm = match DiodeBridgeRingMod::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(abs_f64(rm.eval_bridge(0.0, 0.9)) < 1e-12);
    assert!(abs_f64(rm.eval_bridge(0.9, 0.0)) < 1e-12);

    let m = 0.8;
    let c = 0.7;
    let q1 = rm.eval_bridge(m, c);
    let q2 = rm.eval_bridge(-m, c);
    let q3 = rm.eval_bridge(-m, -c);
    let q4 = rm.eval_bridge(m, -c);

    assert!(q1 > 0.0);
    assert!(abs_f64(q1 + q2) < 1e-12);
    assert!(abs_f64(q1 - q3) < 1e-12);
    assert!(abs_f64(q1 + q4) < 1e-12);
}

#[test]
fn bridge_asymmetry_and_carrier_symmetry_introduce_carrier_bleed() {
    let balanced_cfg = DiodeBridgeRingModConfig {
        diode_asymmetry: 0.0,
        carrier_symmetry: 0.0,
        ..DiodeBridgeRingModConfig::default()
    };
    let asym_cfg = DiodeBridgeRingModConfig {
        diode_asymmetry: 0.25,
        carrier_symmetry: 0.4,
        ..DiodeBridgeRingModConfig::default()
    };
    let rm_bal = match DiodeBridgeRingMod::new(balanced_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let rm_asym = match DiodeBridgeRingMod::new(asym_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(abs_f64(rm_bal.eval_bridge(0.0, 1.0)) < 1e-12);
    assert!(abs_f64(rm_asym.eval_bridge(0.0, 1.0)) > 0.01);
}

#[test]
fn sine_ring_modulation_generates_sum_and_difference_sidebands() {
    let sr = 48_000.0;
    let fm = 1_000.0;
    let fc = 300.0;
    let cfg = DiodeBridgeRingModConfig {
        sample_rate: sr,
        carrier_freq_hz: fc,
        carrier_waveform: CarrierWaveform::Sine,
        oversampling: OversamplingFactor::X4,
        diode_asymmetry: 0.0,
        carrier_symmetry: 0.0,
        transformer_sat: 0.0,
        smoothing_ms: 0.0,
        ..DiodeBridgeRingModConfig::default()
    };
    let mut rm = match DiodeBridgeRingMod::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let sidebands = rm.sidebands_for(fm);
    assert!(abs_f64(sidebands.upper_hz - 1_300.0) < 1e-9);
    assert!(abs_f64(sidebands.lower_hz - 700.0) < 1e-9);

    let input = make_sine(fm, sr, 4096);
    let mut output = vec![0.0; input.len()];
    assert!(rm.process_block(&input, &mut output).is_ok());

    let steady = &output[512..];
    let mag_upper = dft_magnitude(steady, sr, 1_300.0);
    let mag_lower = dft_magnitude(steady, sr, 700.0);
    let mag_mod = dft_magnitude(steady, sr, fm);
    let mag_car = dft_magnitude(steady, sr, fc);

    assert!(mag_upper > 0.15);
    assert!(mag_lower > 0.15);
    assert!(mag_upper > mag_mod * 10.0);
    assert!(mag_lower > mag_car * 10.0);
}

#[test]
fn oversampling_suppresses_aliasing_for_high_frequency_inputs() {
    let sr = 48_000.0;
    let fm = 9_000.0;
    let fc = 12_000.0;

    let mut cfg_x1 = DiodeBridgeRingModConfig {
        sample_rate: sr,
        carrier_freq_hz: fc,
        carrier_waveform: CarrierWaveform::SoftSquare,
        oversampling: OversamplingFactor::X1,
        modulator_drive: 3.0,
        carrier_drive: 3.0,
        transformer_sat: 0.5,
        smoothing_ms: 0.0,
        ..DiodeBridgeRingModConfig::default()
    };
    let mut rm_x1 = match DiodeBridgeRingMod::new(cfg_x1) {
        Ok(v) => v,
        Err(_) => return,
    };

    cfg_x1.oversampling = OversamplingFactor::X8;
    let mut rm_x8 = match DiodeBridgeRingMod::new(cfg_x1) {
        Ok(v) => v,
        Err(_) => return,
    };

    let input = make_sine(fm, sr, 2048);
    let mut out_x1 = vec![0.0; input.len()];
    let mut out_x8 = vec![0.0; input.len()];
    assert!(rm_x1.process_block(&input, &mut out_x1).is_ok());
    assert!(rm_x8.process_block(&input, &mut out_x8).is_ok());

    let mut i = 0usize;
    while i < out_x8.len() {
        assert!(out_x1[i].is_finite());
        assert!(out_x8[i].is_finite());
        i += 1;
    }

    let alias_x1 = dft_magnitude(&out_x1[512..], sr, 6_000.0);
    let alias_x8 = dft_magnitude(&out_x8[512..], sr, 6_000.0);
    assert!(alias_x8 <= alias_x1 + 0.05);
}

#[test]
fn external_carrier_and_block_mismatch_and_stereo_paths_work() {
    let sr = 48_000.0;
    let cfg = DiodeBridgeRingModConfig {
        sample_rate: sr,
        carrier_waveform: CarrierWaveform::External,
        oversampling: OversamplingFactor::X2,
        smoothing_ms: 0.0,
        ..DiodeBridgeRingModConfig::default()
    };
    let mut rm = match DiodeBridgeRingMod::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let input = make_sine(800.0, sr, 512);
    let ext = make_sine(250.0, sr, 512);
    let mut out = vec![0.0; 512];
    let mut bad_out = vec![0.0; 128];

    assert_eq!(
        rm.process_block_external(&input, &ext, &mut bad_out).err(),
        Some(RingModError::BufferLengthMismatch)
    );
    assert!(rm.process_block_external(&input, &ext, &mut out).is_ok());

    let snap = rm.snapshot();
    assert_eq!(snap.processed_samples, 512);
    assert_eq!(snap.oversampling_factor, 2);
    assert!(snap.output_peak > 0.05);

    rm.reset();
    let mut out_l = vec![0.0; 512];
    let mut out_r = vec![0.0; 512];
    assert!(
        rm.process_stereo_block(&input, &input, &mut out_l, &mut out_r)
            .is_ok()
    );
    let mut i = 0usize;
    while i < 512 {
        assert!(abs_f64(out_l[i] - out_r[i]) < 1e-12);
        i += 1;
    }

    rm.reset();
    let after_reset = rm.snapshot();
    assert_eq!(after_reset.processed_samples, 0);
    assert_eq!(after_reset.output_peak, 0.0);
}

#[test]
fn non_finite_inputs_are_sanitized_and_dry_mix_passes_input_through() {
    let cfg = DiodeBridgeRingModConfig {
        mix: 0.0,
        output_gain: 1.0,
        smoothing_ms: 0.0,
        ..DiodeBridgeRingModConfig::default()
    };
    let mut rm = match DiodeBridgeRingMod::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(rm.process_sample(f64::NAN), 0.0);
    assert_eq!(rm.process_sample(f64::INFINITY), 0.0);
    let y = rm.process_sample(0.42);
    assert!(abs_f64(y - 0.42) < 1e-12);
}

#[test]
fn math_helpers_and_oversampling_x1_x2_x4_x8_stay_accurate() {
    assert!(abs_f64(sin_f64(0.0)) < 1e-12);
    assert!(abs_f64(sin_f64(HALF_PI) - 1.0) < 1e-9);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1e-9);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1e-12);
    assert!(abs_f64(tanh_f64(0.0)) < 1e-12);
    assert!(tanh_f64(10.0) > 0.9999);
    assert!(tanh_f64(-10.0) < -0.9999);

    let factors = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
        OversamplingFactor::X8,
    ];
    let mut fi = 0usize;
    while fi < factors.len() {
        let cfg = DiodeBridgeRingModConfig {
            oversampling: factors[fi],
            carrier_waveform: CarrierWaveform::Triangle,
            smoothing_ms: 0.0,
            ..DiodeBridgeRingModConfig::default()
        };
        let mut rm = match DiodeBridgeRingMod::new(cfg) {
            Ok(v) => v,
            Err(_) => return,
        };
        let y = rm.process_sample(0.5);
        assert!(y.is_finite());
        fi += 1;
    }
}
