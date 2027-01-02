use super::*;

fn sine_wave_sample(sample_index: usize, freq_hz: f64, sample_rate_hz: f64, amplitude: f64) -> f32 {
    let phase = 2.0 * core::f64::consts::PI * freq_hz * (sample_index as f64) / sample_rate_hz;
    (amplitude * phase.sin()) as f32
}

fn measure_rms_db(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -240.0;
    }
    let mut sum_sq = 0.0;
    for &s in samples {
        let v = f64::from(s);
        sum_sq += v * v;
    }
    let rms = (sum_sq / (samples.len() as f64)).sqrt();
    if rms < 1.0e-12 {
        -240.0
    } else {
        20.0 * rms.log10()
    }
}

#[test]
fn core_math_approximations_match_reference() {
    let samples = [0.001_f64, 0.25, 0.5, 1.0, 2.5, 10.0, 123.456];
    for x in samples {
        assert!((sqrt_f64(x) - x.sqrt()).abs() < 1.0e-11);
        assert!((ln_f64(x) - x.ln()).abs() < 1.0e-11);
        assert!((log10_f64(x) - x.log10()).abs() < 1.0e-11);
    }

    let exponents = [-12.0_f64, -3.5, -0.5, 0.0, 0.5, 3.5, 10.0];
    for x in exponents {
        let rel_err = (exp_f64(x) - x.exp()).abs() / x.exp().max(1.0e-12);
        assert!(rel_err < 1.0e-11);
    }

    let db_values = [-24.0_f64, -6.0, 0.0, 6.0, 18.0];
    for db in db_values {
        let ref_val = 10.0_f64.powf(db * 0.05);
        let rel_err = (pow10_f64(db * 0.05) - ref_val).abs() / ref_val;
        assert!(rel_err < 1.0e-11);
    }

    let angles = [0.01_f64, 0.2, 0.5, 0.78, 1.0, 1.35, 1.50];
    for a in angles {
        let ref_tan = a.tan();
        let rel_err = (tan_f64(a) - ref_tan).abs() / ref_tan.abs().max(1.0);
        assert!(rel_err < 1.0e-10);
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_diagnostics() {
    let base = DynamicEqBellConfig::default();
    assert!(DynamicEqZeroDelaySvfBell::new(base).is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        DynamicEqZeroDelaySvfBell::new(bad_sr).err(),
        Some(DynamicEqError::InvalidSampleRate)
    );
    assert!(
        DynamicEqError::InvalidSampleRate
            .diagnostic_message()
            .contains("采样率")
    );

    let mut bad_freq = base;
    bad_freq.center_freq_hz = 23_500.0;
    assert_eq!(
        DynamicEqZeroDelaySvfBell::new(bad_freq).err(),
        Some(DynamicEqError::InvalidCenterFrequency)
    );
    assert!(
        DynamicEqError::InvalidCenterFrequency
            .diagnostic_message()
            .contains("中心频率")
    );

    let mut bad_q = base;
    bad_q.q_factor = f64::NAN;
    assert_eq!(
        DynamicEqZeroDelaySvfBell::new(bad_q).err(),
        Some(DynamicEqError::InvalidQFactor)
    );

    let mut bad_ratio = base;
    bad_ratio.ratio = 0.5;
    assert_eq!(
        DynamicEqZeroDelaySvfBell::new(bad_ratio).err(),
        Some(DynamicEqError::InvalidRatio)
    );

    let mut bad_link = base;
    bad_link.stereo_link_amount = 1.5;
    assert_eq!(
        DynamicEqZeroDelaySvfBell::new(bad_link).err(),
        Some(DynamicEqError::InvalidStereoLinkAmount)
    );
}

#[test]
fn static_bell_zero_db_is_transparent_and_boost_cut_are_accurate() {
    let sr = 48_000.0;
    let freq = 1_000.0;
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.center_freq_hz = freq;
    cfg.sidechain_freq_hz = freq;
    cfg.q_factor = 2.0;
    cfg.static_gain_db = 0.0;
    cfg.max_dynamic_range_db = 0.0;

    let mut eq_flat = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };

    for i in 0..2048 {
        let s = sine_wave_sample(i, freq, sr, 0.5);
        let (l, r) = eq_flat.process_stereo_sample(s, s);
        assert!((l - s).abs() < 1.0e-5);
        assert!((r - s).abs() < 1.0e-5);
    }

    cfg.static_gain_db = 6.0;
    let mut eq_boost = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    let mut in_buf = [0.0_f32; 4096];
    let mut out_l = [0.0_f32; 4096];
    let mut out_r = [0.0_f32; 4096];
    for (i, slot) in in_buf.iter_mut().enumerate() {
        *slot = sine_wave_sample(i, freq, sr, 0.25);
    }
    assert!(
        eq_boost
            .process_stereo_block(&in_buf, &in_buf, &mut out_l, &mut out_r)
            .is_ok()
    );
    let in_db = measure_rms_db(&in_buf[2048..]);
    let boost_db = measure_rms_db(&out_l[2048..]);
    assert!((boost_db - in_db - 6.0).abs() < 0.2);

    cfg.static_gain_db = -6.0;
    let mut eq_cut = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    assert!(
        eq_cut
            .process_stereo_block(&in_buf, &in_buf, &mut out_l, &mut out_r)
            .is_ok()
    );
    let cut_db = measure_rms_db(&out_l[2048..]);
    assert!((cut_db - in_db + 6.0).abs() < 0.2);
}

#[test]
fn downward_cut_and_upward_boost_modulate_gain_above_threshold() {
    let sr = 48_000.0;
    let freq = 2_000.0;
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.center_freq_hz = freq;
    cfg.sidechain_freq_hz = freq;
    cfg.q_factor = 1.5;
    cfg.sidechain_q_factor = 1.5;
    cfg.static_gain_db = 0.0;
    cfg.threshold_db = -24.0;
    cfg.ratio = 4.0;
    cfg.knee_width_db = 6.0;
    cfg.max_dynamic_range_db = 12.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 40.0;
    cfg.direction = DynamicDirection::DownwardCut;

    let mut cut_eq = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };

    for i in 0..4800 {
        let quiet = sine_wave_sample(i, freq, sr, 0.01);
        let _ = cut_eq.process_stereo_sample(quiet, quiet);
    }
    let diag_quiet = cut_eq.diagnostics();
    assert!(diag_quiet.dynamic_gain_left_db.abs() < 0.1);
    assert_eq!(diag_quiet.status_label(), "静态均衡待机");

    let mut loud_out = [0.0_f32; 4800];
    let mut loud_in = [0.0_f32; 4800];
    for i in 0..4800 {
        let loud = sine_wave_sample(i, freq, sr, 0.5);
        loud_in[i] = loud;
        let (l, _) = cut_eq.process_stereo_sample(loud, loud);
        loud_out[i] = l;
    }
    let diag_loud = cut_eq.diagnostics();
    assert!(diag_loud.dynamic_active);
    assert_eq!(diag_loud.status_label(), "动态调制激活");
    assert!(diag_loud.dynamic_gain_left_db < -4.0);
    assert!(diag_loud.dynamic_gain_left_db >= -12.01);
    assert!(measure_rms_db(&loud_out[2400..]) < measure_rms_db(&loud_in[2400..]) - 3.5);

    cfg.direction = DynamicDirection::UpwardBoost;
    let mut boost_eq = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    for i in 0..4800 {
        let loud = sine_wave_sample(i, freq, sr, 0.5);
        let _ = boost_eq.process_stereo_sample(loud, loud);
    }
    let diag_boost = boost_eq.diagnostics();
    assert!(diag_boost.dynamic_active);
    assert!(diag_boost.dynamic_gain_left_db > 4.0);
    assert!(diag_boost.dynamic_gain_left_db <= 12.01);
}

#[test]
fn sidechain_bandpass_rejects_out_of_band_signal() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.center_freq_hz = 4_000.0;
    cfg.sidechain_freq_hz = 4_000.0;
    cfg.q_factor = 4.0;
    cfg.sidechain_q_factor = 4.0;
    cfg.threshold_db = -20.0;
    cfg.ratio = 4.0;
    cfg.knee_width_db = 0.0;
    cfg.max_dynamic_range_db = 12.0;
    cfg.attack_ms = 2.0;

    let mut eq_out_of_band = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    for i in 0..4800 {
        let low_tone = sine_wave_sample(i, 120.0, sr, 0.5);
        let _ = eq_out_of_band.process_stereo_sample(low_tone, low_tone);
    }
    assert!(eq_out_of_band.diagnostics().dynamic_gain_left_db.abs() < 0.05);

    let mut eq_in_band = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    for i in 0..4800 {
        let high_tone = sine_wave_sample(i, 4_000.0, sr, 0.5);
        let _ = eq_in_band.process_stereo_sample(high_tone, high_tone);
    }
    assert!(eq_in_band.diagnostics().dynamic_gain_left_db < -4.0);
}

#[test]
fn stereo_link_and_dual_mono_behave_distinctly() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.center_freq_hz = 1_500.0;
    cfg.sidechain_freq_hz = 1_500.0;
    cfg.threshold_db = -24.0;
    cfg.ratio = 4.0;
    cfg.attack_ms = 2.0;
    cfg.stereo_link_mode = StereoLinkMode::LinkedMax;

    let mut linked = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    for i in 0..4800 {
        let loud = sine_wave_sample(i, 1_500.0, sr, 0.6);
        let quiet = sine_wave_sample(i, 1_500.0, sr, 0.005);
        let _ = linked.process_stereo_sample(loud, quiet);
    }
    let d_linked = linked.diagnostics();
    assert!((d_linked.dynamic_gain_left_db - d_linked.dynamic_gain_right_db).abs() < 1.0e-6);
    assert!(d_linked.dynamic_gain_right_db < -4.0);

    cfg.stereo_link_mode = StereoLinkMode::DualMono;
    let mut dual = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };
    for i in 0..4800 {
        let loud = sine_wave_sample(i, 1_500.0, sr, 0.6);
        let quiet = sine_wave_sample(i, 1_500.0, sr, 0.005);
        let _ = dual.process_stereo_sample(loud, quiet);
    }
    let d_dual = dual.diagnostics();
    assert!(d_dual.dynamic_gain_left_db < -4.0);
    assert!(d_dual.dynamic_gain_right_db.abs() < 0.05);
}

#[test]
fn rapid_modulation_and_parameter_sweep_stay_click_free_and_stable() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.center_freq_hz = 250.0;
    cfg.sidechain_freq_hz = 250.0;
    cfg.q_factor = 3.0;
    cfg.static_gain_db = -6.0;
    cfg.threshold_db = -26.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 15.0;
    cfg.smoothing_ms = 5.0;

    let mut eq = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };

    let mut prev_l = 0.0_f32;
    let mut max_step = 0.0_f32;
    for i in 0..4800 {
        if i % 400 == 0 {
            let step = (i / 400) as f64;
            cfg.center_freq_hz = 250.0 + step * 600.0;
            cfg.sidechain_freq_hz = cfg.center_freq_hz;
            cfg.static_gain_db = if (i / 400) % 2 == 0 { 8.0 } else { -8.0 };
            assert!(eq.update_config(cfg).is_ok());
        }
        let s = sine_wave_sample(i, 600.0, sr, 0.35);
        let (l, r) = eq.process_stereo_sample(s, s);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() < 4.0);
        if i > 0 {
            let diff = (l - prev_l).abs();
            if diff > max_step {
                max_step = diff;
            }
        }
        prev_l = l;
    }
    assert!(max_step < 0.8);
}

#[test]
fn non_finite_and_denormal_inputs_are_sanitized_and_recover() {
    let mut cfg = DynamicEqBellConfig::default();
    cfg.static_gain_db = 4.0;
    let mut eq = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };

    let bad_samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-40_f32];
    for &b in &bad_samples {
        let (l, r) = eq.process_stereo_sample(b, b);
        assert!(l.is_finite());
        assert!(r.is_finite());
    }
    assert!(eq.diagnostics().sanitized_sample_count >= 16);

    for i in 0..512 {
        let s = sine_wave_sample(i, 1_000.0, cfg.sample_rate_hz, 0.25);
        let (l, r) = eq.process_stereo_sample(s, s);
        assert!(l.is_finite());
        assert!(r.is_finite());
    }

    eq.reset();
    assert_eq!(eq.diagnostics().dynamic_gain_left_db, 0.0);
}

#[test]
fn external_sidechain_and_buffer_length_mismatch_are_handled() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.center_freq_hz = 1_000.0;
    cfg.sidechain_freq_hz = 1_000.0;
    cfg.threshold_db = -24.0;
    cfg.ratio = 4.0;
    cfg.attack_ms = 2.0;

    let mut eq = match DynamicEqZeroDelaySvfBell::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.diagnostic_message(), "");
            return;
        }
    };

    let in_l = [0.0_f32; 4];
    let in_r = [0.0_f32; 3];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    assert_eq!(
        eq.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(DynamicEqError::BufferLengthMismatch)
    );

    let mut main_in = [0.0_f32; 4800];
    let mut sc_in = [0.0_f32; 4800];
    let mut main_out_l = [0.0_f32; 4800];
    let mut main_out_r = [0.0_f32; 4800];
    for i in 0..4800 {
        main_in[i] = sine_wave_sample(i, 1_000.0, sr, 0.05);
        sc_in[i] = sine_wave_sample(i, 1_000.0, sr, 0.7);
    }
    assert!(
        eq.process_stereo_block_with_sidechain(
            &main_in,
            &main_in,
            &sc_in,
            &sc_in,
            &mut main_out_l,
            &mut main_out_r,
        )
        .is_ok()
    );
    assert!(eq.diagnostics().dynamic_gain_left_db < -5.0);
    assert!(measure_rms_db(&main_out_l[2400..]) < measure_rms_db(&main_in[2400..]) - 4.0);
}
