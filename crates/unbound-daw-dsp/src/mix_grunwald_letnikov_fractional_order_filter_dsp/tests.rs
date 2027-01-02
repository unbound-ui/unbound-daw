use super::*;

fn sine_steady_state_rms_gain(
    filter: &mut GrunwaldLetnikovMonoFilter,
    freq_hz: f64,
    sample_rate_hz: f64,
    warmup_samples: usize,
    measure_samples: usize,
) -> f64 {
    filter.reset();
    let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
    let mut i = 0usize;
    while i < warmup_samples {
        let (s, _) = sin_cos_f64(omega * (i as f64));
        let _ = filter.process_sample(s);
        i += 1;
    }
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;
    let mut j = 0usize;
    while j < measure_samples {
        let idx = (warmup_samples + j) as f64;
        let (s, _) = sin_cos_f64(omega * idx);
        let y = filter.process_sample(s);
        in_sq += s * s;
        out_sq += y * y;
        j += 1;
    }
    sqrt_f64(out_sq / in_sq)
}

#[test]
fn gl_binomial_weights_match_exact_integer_and_fractional_identities() {
    let mut w1 = [0.0; 16];
    let s1 = compute_grunwald_letnikov_weights(1.0, &mut w1);
    assert!((w1[0] - 1.0).abs() < 1.0e-12);
    assert!((w1[1] + 1.0).abs() < 1.0e-12);
    assert!(w1[2].abs() < 1.0e-12);
    assert!(s1.abs() < 1.0e-12);

    let mut w2 = [0.0; 16];
    let s2 = compute_grunwald_letnikov_weights(2.0, &mut w2);
    assert!((w2[0] - 1.0).abs() < 1.0e-12);
    assert!((w2[1] + 2.0).abs() < 1.0e-12);
    assert!((w2[2] - 1.0).abs() < 1.0e-12);
    assert!(w2[3].abs() < 1.0e-12);
    assert!(s2.abs() < 1.0e-12);

    let mut whalf = [0.0; 65];
    let shalf = compute_grunwald_letnikov_weights(0.5, &mut whalf);
    assert!((whalf[0] - 1.0).abs() < 1.0e-12);
    assert!((whalf[1] + 0.5).abs() < 1.0e-12);
    assert!((whalf[2] + 0.125).abs() < 1.0e-12);
    assert!((whalf[3] + 0.0625).abs() < 1.0e-12);
    assert!(shalf > 0.0 && shalf < 0.2);
}

#[test]
fn continuous_slope_presets_3_4p5_9_db_per_oct_match_theoretical_rolloff() {
    let sr = 96_000.0;
    let cutoff = 30.0;

    let Ok(f3) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        cutoff,
        SlopePreset::Db3PerOct,
        FilterMode::LowPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(slope3) = f3.measured_slope_db_per_oct(2_000.0, 8_000.0) else {
        assert!(false);
        return;
    };
    assert!((slope3 + 3.01).abs() < 0.25);

    let Ok(f45) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        cutoff,
        SlopePreset::Db4Point5PerOct,
        FilterMode::LowPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(slope45) = f45.measured_slope_db_per_oct(2_000.0, 8_000.0) else {
        assert!(false);
        return;
    };
    assert!((slope45 + 4.52).abs() < 0.25);

    let Ok(f9) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        cutoff,
        SlopePreset::Db9PerOct,
        FilterMode::LowPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(slope9) = f9.measured_slope_db_per_oct(2_000.0, 8_000.0) else {
        assert!(false);
        return;
    };
    assert!((slope9 + 9.03).abs() < 0.35);
}

#[test]
fn highpass_fractional_slopes_3_4p5_9_db_per_oct_rise_accurately() {
    let sr = 96_000.0;
    let cutoff = 12_000.0;

    let Ok(hp3) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        cutoff,
        SlopePreset::Db3PerOct,
        FilterMode::HighPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(s3) = hp3.measured_slope_db_per_oct(1_000.0, 2_000.0) else {
        assert!(false);
        return;
    };
    assert!((s3 - 3.01).abs() < 0.55);

    let Ok(hp45) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        cutoff,
        SlopePreset::Db4Point5PerOct,
        FilterMode::HighPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(s45) = hp45.measured_slope_db_per_oct(1_000.0, 2_000.0) else {
        assert!(false);
        return;
    };
    assert!((s45 - 4.52).abs() < 0.65);

    let Ok(hp9) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        cutoff,
        SlopePreset::Db9PerOct,
        FilterMode::HighPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(s9) = hp9.measured_slope_db_per_oct(1_000.0, 2_000.0) else {
        assert!(false);
        return;
    };
    assert!((s9 - 9.03).abs() < 0.75);
}

#[test]
fn time_domain_sine_response_matches_analytical_frequency_response() {
    let sr = 48_000.0;
    let mut filter = match GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        1_000.0,
        SlopePreset::Db4Point5PerOct,
        FilterMode::LowPass,
    ) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let test_freqs = [400.0, 1_000.0, 4_000.0, 8_000.0];
    let mut idx = 0usize;
    while idx < test_freqs.len() {
        let freq = test_freqs[idx];
        let measured_gain = sine_steady_state_rms_gain(&mut filter, freq, sr, 2_048, 2_048);
        let Ok(resp) = filter.frequency_response(freq) else {
            assert!(false);
            return;
        };
        let err_db = (linear_to_db(measured_gain) - resp.magnitude_db).abs();
        assert!(err_db < 0.15);
        idx += 1;
    }
}

#[test]
fn dc_step_converges_to_exact_unity_for_lp_and_zero_for_hp() {
    let sr = 48_000.0;
    let Ok(mut lp) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        800.0,
        SlopePreset::Db3PerOct,
        FilterMode::LowPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(mut hp) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        800.0,
        SlopePreset::Db3PerOct,
        FilterMode::HighPass,
    ) else {
        assert!(false);
        return;
    };

    let mut y_lp = 0.0;
    let mut y_hp = 0.0;
    let mut i = 0usize;
    while i < 8_192 {
        y_lp = lp.process_sample(1.0);
        y_hp = hp.process_sample(1.0);
        i += 1;
    }
    assert!((y_lp - 1.0).abs() < 1.0e-3);
    assert!(y_hp.abs() < 1.0e-3);
}

#[test]
fn complementary_lp_plus_hp_reconstructs_input_for_fractional_order_le_1() {
    let sr = 48_000.0;
    let Ok(mut lp) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        1_200.0,
        SlopePreset::Db4Point5PerOct,
        FilterMode::LowPass,
    ) else {
        assert!(false);
        return;
    };
    let Ok(mut hp) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        1_200.0,
        SlopePreset::Db4Point5PerOct,
        FilterMode::HighPass,
    ) else {
        assert!(false);
        return;
    };

    let mut i = 0usize;
    while i < 512 {
        let (s1, _) = sin_cos_f64(0.11 * (i as f64));
        let (_, c2) = sin_cos_f64(0.73 * (i as f64));
        let x = 0.6 * s1 + 0.4 * c2;
        let sum = lp.process_sample(x) + hp.process_sample(x);
        assert!((sum - x).abs() < 1.0e-12);
        i += 1;
    }
}

#[test]
fn bandpass_shelf_tilt_and_differentiator_modes_behave_consistently() {
    let sr = 48_000.0;
    let mut bp_cfg =
        GlFilterConfig::from_preset(sr, 400.0, SlopePreset::Db9PerOct, FilterMode::BandPass);
    bp_cfg.high_cutoff_hz = 4_000.0;
    let Ok(bp) = GrunwaldLetnikovMonoFilter::new(bp_cfg) else {
        assert!(false);
        return;
    };
    let Ok(bp_low) = bp.frequency_response(60.0) else {
        assert!(false);
        return;
    };
    let Ok(bp_mid) = bp.frequency_response(1_200.0) else {
        assert!(false);
        return;
    };
    let Ok(bp_high) = bp.frequency_response(16_000.0) else {
        assert!(false);
        return;
    };
    assert!(bp_mid.magnitude_db > bp_low.magnitude_db + 12.0);
    assert!(bp_mid.magnitude_db > bp_high.magnitude_db + 12.0);

    let mut tilt_cfg =
        GlFilterConfig::from_preset(sr, 1_000.0, SlopePreset::Db3PerOct, FilterMode::Tilt);
    tilt_cfg.shelf_gain_db = 6.0;
    let Ok(tilt) = GrunwaldLetnikovMonoFilter::new(tilt_cfg) else {
        assert!(false);
        return;
    };
    let Ok(t_low) = tilt.frequency_response(40.0) else {
        assert!(false);
        return;
    };
    let Ok(t_high) = tilt.frequency_response(16_000.0) else {
        assert!(false);
        return;
    };
    assert!(t_high.magnitude_db > t_low.magnitude_db + 3.0);

    let Ok(diff) = GrunwaldLetnikovMonoFilter::from_preset(
        sr,
        2_000.0,
        SlopePreset::Db3PerOct,
        FilterMode::FractionalDifferentiator,
    ) else {
        assert!(false);
        return;
    };
    let Ok(d_at_fc) = diff.frequency_response(2_000.0) else {
        assert!(false);
        return;
    };
    assert!(d_at_fc.magnitude_db.abs() < 0.35);
}

#[test]
fn stereo_mid_side_and_linked_modes_preserve_channel_symmetry_and_energy() {
    let sr = 48_000.0;
    let mut cfg =
        GlFilterConfig::from_preset(sr, 1_500.0, SlopePreset::Db9PerOct, FilterMode::LowPass);
    cfg.stereo_mode = StereoProcessingMode::MidSide;
    let Ok(mut st_ms) = GrunwaldLetnikovStereoFilter::new(cfg) else {
        assert!(false);
        return;
    };
    cfg.stereo_mode = StereoProcessingMode::LinkedStereo;
    let Ok(mut st_lr) = GrunwaldLetnikovStereoFilter::new(cfg) else {
        assert!(false);
        return;
    };

    let mut l_ms = [0.0; 128];
    let mut r_ms = [0.0; 128];
    let mut l_lr = [0.0; 128];
    let mut r_lr = [0.0; 128];
    let mut i = 0usize;
    while i < 128 {
        let (s1, _) = sin_cos_f64(0.15 * (i as f64));
        let (s2, _) = sin_cos_f64(0.37 * (i as f64));
        l_ms[i] = s1;
        r_ms[i] = s2;
        l_lr[i] = s1;
        r_lr[i] = s2;
        i += 1;
    }
    assert!(st_ms.process_stereo_in_place(&mut l_ms, &mut r_ms).is_ok());
    assert!(st_lr.process_stereo_in_place(&mut l_lr, &mut r_lr).is_ok());

    let mut k = 0usize;
    while k < 128 {
        assert!((l_ms[k] - l_lr[k]).abs() < 1.0e-12);
        assert!((r_ms[k] - r_lr[k]).abs() < 1.0e-12);
        k += 1;
    }
}

#[test]
fn validation_rejects_invalid_params_with_simplified_chinese_messages() {
    let mut cfg = GlFilterConfig::from_preset(
        48_000.0,
        1_000.0,
        SlopePreset::Db3PerOct,
        FilterMode::LowPass,
    );
    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        GrunwaldLetnikovMonoFilter::new(cfg).err(),
        Some(GlFilterError::InvalidSampleRate)
    );
    assert!(
        GlFilterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg.sample_rate_hz = 48_000.0;
    cfg.cutoff_hz = 30_000.0;
    assert_eq!(
        GrunwaldLetnikovMonoFilter::new(cfg).err(),
        Some(GlFilterError::InvalidCutoffFrequency)
    );

    cfg.cutoff_hz = 1_000.0;
    cfg.slope_db_per_oct = 0.1;
    assert_eq!(
        GrunwaldLetnikovMonoFilter::new(cfg).err(),
        Some(GlFilterError::InvalidSlopeDbPerOct)
    );

    cfg.slope_db_per_oct = 4.5;
    cfg.memory_order = 4;
    assert_eq!(
        GrunwaldLetnikovMonoFilter::new(cfg).err(),
        Some(GlFilterError::InvalidMemoryOrder)
    );

    cfg.memory_order = 128;
    cfg.dry_wet = 1.5;
    assert_eq!(
        GrunwaldLetnikovMonoFilter::new(cfg).err(),
        Some(GlFilterError::InvalidDryWet)
    );

    cfg.dry_wet = 1.0;
    cfg.mode = FilterMode::BandPass;
    cfg.high_cutoff_hz = 500.0;
    assert_eq!(
        GrunwaldLetnikovMonoFilter::new(cfg).err(),
        Some(GlFilterError::InvalidBandPassRange)
    );
}

#[test]
fn non_finite_inputs_are_sanitized_and_bypass_passes_cleanly() {
    let mut cfg = GlFilterConfig::from_preset(
        48_000.0,
        1_000.0,
        SlopePreset::Db9PerOct,
        FilterMode::LowPass,
    );
    let Ok(mut f) = GrunwaldLetnikovMonoFilter::new(cfg) else {
        assert!(false);
        return;
    };
    let y_nan = f.process_sample(f64::NAN);
    let y_inf = f.process_sample(f64::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert_eq!(f.telemetry().non_finite_sanitized_count, 2);

    cfg.bypass = true;
    assert!(f.reconfigure(cfg).is_ok());
    let y_bypass = f.process_sample(0.42);
    assert!((y_bypass - 0.42).abs() < 1.0e-12);
    let Ok(resp) = f.frequency_response(2_000.0) else {
        assert!(false);
        return;
    };
    assert!((resp.magnitude_linear - 1.0).abs() < 1.0e-12);
}

#[test]
fn preset_and_bound_accessors_report_expected_values() {
    assert!((db_per_oct_per_order() - 6.020_599_913_279_624).abs() < 1.0e-12);
    assert!((min_sample_rate_hz() - 8_000.0).abs() < 1.0e-12);
    assert!((max_sample_rate_hz() - 384_000.0).abs() < 1.0e-12);
    assert!((min_cutoff_hz() - 5.0).abs() < 1.0e-12);
    assert!((min_slope_db_per_oct() - 0.6).abs() < 1.0e-12);
    assert!(max_slope_db_per_oct() > 18.0);
    assert_eq!(min_memory_order(), 8);
    assert_eq!(max_memory_order(), 256);
    assert_eq!(default_memory_order(), 128);
    assert!((SlopePreset::Db3PerOct.fractional_order() - 0.5).abs() < 1.0e-12);
    assert!((SlopePreset::Db4Point5PerOct.fractional_order() - 0.75).abs() < 1.0e-12);
    assert!((SlopePreset::Db9PerOct.fractional_order() - 1.5).abs() < 1.0e-12);
    assert!(
        (order_to_slope_db_per_oct(1.5) - SlopePreset::Db9PerOct.slope_db_per_oct()).abs()
            < 1.0e-12
    );
    assert!(!SlopePreset::Db3PerOct.label_zh().is_empty());
    assert!(!FilterMode::LowPass.label_zh().is_empty());
    assert!(!StereoProcessingMode::MidSide.label_zh().is_empty());
}
