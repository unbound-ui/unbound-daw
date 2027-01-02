use super::*;

fn rms_energy(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in samples {
        sum += s * s;
    }
    (sum / samples.len() as f64).sqrt()
}

fn measure_sine_rms(
    filter: &mut Ms20SallenKeyFilter,
    freq_hz: f64,
    amp: f64,
    sr: f64,
    settle_samples: usize,
    measure_samples: usize,
) -> f64 {
    let mut phase = 0.0_f64;
    let inc = core::f64::consts::TAU * freq_hz / sr;
    let mut i = 0;
    while i < settle_samples {
        let x = amp * phase.sin();
        let _ = filter.process_sample(x);
        phase += inc;
        i += 1;
    }
    let mut acc = 0.0;
    let mut m = 0;
    while m < measure_samples {
        let x = amp * phase.sin();
        let y = filter.process_sample(x);
        assert!(y.is_finite());
        acc += y * y;
        phase += inc;
        m += 1;
    }
    (acc / measure_samples as f64).sqrt()
}

#[test]
fn config_validation_and_chinese_errors() {
    let err_sr = Ms20FilterConfig::new(4_000.0);
    assert_eq!(err_sr, Err(Ms20FilterError::InvalidSampleRate));
    if let Err(e) = err_sr {
        assert!(format!("{e}").contains("采样率"));
    }

    let mut cfg = match Ms20FilterConfig::new(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.cutoff_hz = 24_500.0;
    assert_eq!(cfg.validate(), Err(Ms20FilterError::InvalidCutoffHz));
    if let Err(e) = cfg.validate() {
        assert!(format!("{e}").contains("截止频率"));
    }

    cfg.cutoff_hz = 1_000.0;
    cfg.resonance = 4.5;
    assert_eq!(cfg.validate(), Err(Ms20FilterError::InvalidResonance));
    if let Err(e) = cfg.validate() {
        assert!(format!("{e}").contains("共振"));
    }

    cfg.resonance = 1.0;
    cfg.drive = 0.01;
    assert_eq!(cfg.validate(), Err(Ms20FilterError::InvalidDrive));

    cfg.drive = 1.0;
    cfg.output_gain_db = 30.0;
    assert_eq!(cfg.validate(), Err(Ms20FilterError::InvalidOutputGainDb));

    cfg.output_gain_db = 0.0;
    cfg.dry_wet = 1.5;
    assert_eq!(cfg.validate(), Err(Ms20FilterError::InvalidDryWet));

    cfg.dry_wet = 1.0;
    cfg.smooth_ms = -1.0;
    assert_eq!(cfg.validate(), Err(Ms20FilterError::InvalidSmoothMs));

    assert_eq!(
        DiodeClipParams::new(DiodeClipModel::SymmetricSilicon, 0.01, 0.0),
        Err(Ms20FilterError::InvalidDiodeThreshold)
    );
    assert_eq!(
        DiodeClipParams::new(DiodeClipModel::AsymmetricGermanium, 0.7, 0.9),
        Err(Ms20FilterError::InvalidAsymmetry)
    );
}

#[test]
fn math_helpers_accuracy() {
    let g_zero = db_to_linear(0.0);
    assert!((g_zero - 1.0).abs() < 1.0e-7);

    let g_minus_6 = db_to_linear(-6.0205999);
    assert!((g_minus_6 - 0.5).abs() < 1.0e-5);

    let db_back = linear_to_db(0.25);
    assert!((db_back - (-12.0412)).abs() < 1.0e-3);

    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-9);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-9);
    assert!((tan_f64(FRAC_PI_4_F64) - 1.0).abs() < 1.0e-9);
    assert!(tanh_f64(20.0) == 1.0);
    assert!(tanh_f64(-20.0) == -1.0);
}

#[test]
fn butterworth_lpf_exact_minus_3db_and_rolloff() {
    let sr = 48_000.0;
    let cfg = match Ms20FilterConfig::clean_butterworth_lp(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut filter = match Ms20SallenKeyFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let expected_at_fc = filter.linear_magnitude_response(1_000.0);
    assert!((expected_at_fc - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-6);

    let in_rms = 0.5 * core::f64::consts::FRAC_1_SQRT_2;

    filter.reset();
    let low_rms = measure_sine_rms(&mut filter, 100.0, 0.5, sr, 2_000, 2_400);
    assert!((low_rms / in_rms - 1.0).abs() < 0.03);

    filter.reset();
    let fc_rms = measure_sine_rms(&mut filter, 1_000.0, 0.5, sr, 2_000, 2_400);
    assert!((fc_rms / in_rms - core::f64::consts::FRAC_1_SQRT_2).abs() < 0.03);

    filter.reset();
    let high_rms = measure_sine_rms(&mut filter, 8_000.0, 0.5, sr, 2_000, 2_400);
    assert!(high_rms < in_rms * 0.05);
}

#[test]
fn highpass_and_bandpass_modes_response() {
    let sr = 48_000.0;
    let mut hp_cfg = match Ms20FilterConfig::clean_butterworth_lp(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    hp_cfg.mode = FilterMode::HighPass;
    hp_cfg.cutoff_hz = 2_000.0;
    let mut hp = match Ms20SallenKeyFilter::new(hp_cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let low_hp = measure_sine_rms(&mut hp, 150.0, 0.5, sr, 2_000, 2_400);
    hp.reset();
    let high_hp = measure_sine_rms(&mut hp, 8_000.0, 0.5, sr, 2_000, 2_400);
    assert!(high_hp > low_hp * 20.0);

    let mut bp_cfg = hp_cfg;
    bp_cfg.mode = FilterMode::BandPass;
    bp_cfg.cutoff_hz = 1_500.0;
    bp_cfg.resonance = 1.6;
    let mut bp = match Ms20SallenKeyFilter::new(bp_cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let low_bp = measure_sine_rms(&mut bp, 120.0, 0.5, sr, 2_000, 2_400);
    bp.reset();
    let mid_bp = measure_sine_rms(&mut bp, 1_500.0, 0.5, sr, 2_000, 2_400);
    bp.reset();
    let high_bp = measure_sine_rms(&mut bp, 10_000.0, 0.5, sr, 2_000, 2_400);
    assert!(mid_bp > low_bp * 5.0);
    assert!(mid_bp > high_bp * 5.0);
}

#[test]
fn diode_clipping_self_oscillation_stays_bounded() {
    let sr = 48_000.0;
    let mut cfg = match Ms20FilterConfig::acid_squelch(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.resonance = 3.2;
    cfg.cutoff_hz = 800.0;
    cfg.drive = 6.0;
    let mut filter = match Ms20SallenKeyFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut buf = [0.0_f64; 4_096];
    buf[0] = 0.25;
    filter.process_block(&mut buf);

    let mut max_abs = 0.0_f64;
    for &y in &buf {
        assert!(y.is_finite());
        let a = y.abs();
        if a > max_abs {
            max_abs = a;
        }
    }
    let tail_rms = rms_energy(&buf[2_048..]);
    assert!(tail_rms > 0.05);
    assert!(max_abs < 12.0);
    assert!(filter.telemetry().max_nr_iterations >= 1);
    assert!(filter.telemetry().max_feedback_abs > 0.0);
}

#[test]
fn asymmetric_germanium_introduces_even_asymmetry() {
    let params = match DiodeClipParams::new(DiodeClipModel::AsymmetricGermanium, 0.6, 0.4) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let pos = params.eval(1.2);
    let neg = params.eval(-1.2).abs();
    assert!(pos > neg * 1.15);

    let si = match DiodeClipParams::new(DiodeClipModel::SymmetricSilicon, 0.6, 0.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((si.eval(1.2) + si.eval(-1.2)).abs() < 1.0e-12);

    let alg = match DiodeClipParams::new(DiodeClipModel::AlgebraicSoftClip, 0.8, 0.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((alg.eval(0.5) + alg.eval(-0.5)).abs() < 1.0e-12);
    assert!(alg.eval_and_deriv(0.5).1 > 0.0);
}

#[test]
fn dual_series_hplp_and_presets_smoke() {
    let sr = 48_000.0;
    let presets = [
        Ms20FilterConfig::acid_squelch(sr),
        Ms20FilterConfig::aggressive_hp_scream(sr),
        Ms20FilterConfig::dual_band_formant(sr),
        Ms20FilterConfig::clean_butterworth_lp(sr),
        Ms20FilterConfig::warm_bass_lp(sr),
    ];

    for p in presets {
        let cfg = match p {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let mut f = match Ms20SallenKeyFilter::new(cfg) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let y = f.process_sample(0.3);
        assert!(y.is_finite());
    }

    let dual_cfg = match Ms20FilterConfig::dual_band_formant(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut dual = match Ms20SallenKeyFilter::new(dual_cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let sub = measure_sine_rms(&mut dual, 40.0, 0.3, sr, 2_000, 2_400);
    dual.reset();
    let pass = measure_sine_rms(&mut dual, 1_000.0, 0.3, sr, 2_000, 2_400);
    dual.reset();
    let ultra = measure_sine_rms(&mut dual, 12_000.0, 0.3, sr, 2_000, 2_400);
    assert!(pass > sub * 5.0);
    assert!(pass > ultra * 5.0);
}

#[test]
fn sanitize_nan_inf_and_dc_block() {
    let sr = 48_000.0;
    let mut cfg = match Ms20FilterConfig::new(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.dc_block_enabled = true;
    let mut f = match Ms20SallenKeyFilter::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let y_nan = f.process_sample(f64::NAN);
    let y_inf = f.process_sample(f64::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(f.telemetry().sanitized_samples >= 2);

    let mut dc_out = 0.0;
    let mut i = 0;
    while i < 8_000 {
        dc_out = f.process_sample(0.4);
        i += 1;
    }
    assert!(dc_out.abs() < 0.05);
}

#[test]
fn stereo_spread_and_multichannel_bank() {
    let sr = 48_000.0;
    let cfg = match Ms20FilterConfig::new(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        StereoMs20Filter::new(cfg, 30.0).err(),
        Some(Ms20FilterError::InvalidStereoSpread)
    );

    let mut stereo = match StereoMs20Filter::new(cfg, 7.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((stereo.spread_semitones() - 7.0).abs() < 1.0e-12);
    let (l0, r0) = stereo.process_frame(0.5, 0.5);
    assert!(l0.is_finite() && r0.is_finite());
    assert!((l0 - r0).abs() > 1.0e-4);

    let mut left = [0.2; 64];
    let mut right = [0.2; 64];
    assert!(stereo.process_stereo_blocks(&mut left, &mut right).is_ok());
    let mut short = [0.2; 32];
    assert_eq!(
        stereo.process_stereo_blocks(&mut left, &mut short),
        Err(Ms20FilterError::BufferLengthMismatch)
    );
    assert_eq!(stereo.combined_telemetry().processed_samples, 130);

    assert_eq!(
        MultiChannelMs20Filter::new(cfg, 0).err(),
        Some(Ms20FilterError::InvalidChannelCount)
    );
    assert_eq!(
        MultiChannelMs20Filter::new(cfg, 9).err(),
        Some(Ms20FilterError::InvalidChannelCount)
    );
    let mut bank = match MultiChannelMs20Filter::new(cfg, 4) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(bank.channel_count(), 4);
    assert!(bank.channel(0).is_some());
    assert!(bank.channel(4).is_none());

    let mut bad_buf = [0.1; 10];
    assert_eq!(
        bank.process_interleaved(&mut bad_buf),
        Err(Ms20FilterError::BufferLengthMismatch)
    );
    let mut good_buf = [0.1; 16];
    assert!(bank.process_interleaved(&mut good_buf).is_ok());
    bank.reset();
}

#[test]
fn oversampling_factors_and_dry_wet_mix() {
    let sr = 48_000.0;
    for os in [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
        OversamplingFactor::X8,
    ] {
        let mut cfg = match Ms20FilterConfig::new(sr) {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        cfg.oversampling = os;
        cfg.dry_wet = 0.0;
        let mut f = match Ms20SallenKeyFilter::new(cfg) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let dry_out = f.process_sample(0.42);
        assert!((dry_out - 0.42).abs() < 1.0e-12);
        let y_f32 = f.process_sample_f32(0.25_f32);
        assert!((y_f32 - 0.25_f32).abs() < 1.0e-6);
    }
}

#[test]
fn block_into_and_parameter_setters() {
    let sr = 48_000.0;
    let cfg = match Ms20FilterConfig::new(sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut f = match Ms20SallenKeyFilter::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(f.set_cutoff_hz(900.0).is_ok());
    assert!(f.set_resonance(1.4).is_ok());
    assert!(f.set_hpf_cutoff_hz(120.0).is_ok());
    assert!(f.set_hpf_resonance(0.6).is_ok());
    assert!(f.set_drive(2.5).is_ok());
    assert!(f.set_output_gain_db(-1.5).is_ok());
    assert!(f.set_dry_wet(0.8).is_ok());
    f.set_mode(FilterMode::LowPass);
    f.set_oversampling(OversamplingFactor::X2);
    f.set_dc_block_enabled(true);
    f.snap_parameters();

    let inp = [0.1, 0.2, -0.1, -0.2, 0.3, -0.3, 0.0, 0.15];
    let mut out = [0.0; 8];
    assert!(f.process_block_into(&inp, &mut out).is_ok());
    assert!(out.iter().all(|v| v.is_finite()));

    let mut short_out = [0.0; 4];
    assert_eq!(
        f.process_block_into(&inp, &mut short_out),
        Err(Ms20FilterError::BufferLengthMismatch)
    );

    assert!(f.set_sample_rate(96_000.0).is_ok());
    assert_eq!(f.config().sample_rate, 96_000.0);
    f.reset_telemetry();
    assert_eq!(f.telemetry().processed_samples, 0);
}
