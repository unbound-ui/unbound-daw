use super::*;

const EPS_MATH: f64 = 1.0e-6;

#[test]
fn pure_core_math_accuracy_and_stability() {
    let points = [
        -100.0, -25.0, -10.0, -2.0, -0.5, -0.01, 0.0, 0.01, 0.5, 2.0, 10.0, 25.0, 100.0,
    ];
    for x in points {
        let t = tanh_f64(x);
        assert!(t.is_finite());
        assert!((-1.0..=1.0).contains(&t));
        assert!((t - x.tanh()).abs() < 1.0e-9);

        let lc = ln_cosh_f64(x);
        assert!(lc.is_finite());
        assert!(lc >= 0.0);
        if x.abs() < 50.0 {
            let reference = x.cosh().ln();
            assert!((lc - reference).abs() < 1.0e-9);
        } else {
            let asymptotic = x.abs() - core::f64::consts::LN_2;
            assert!((lc - asymptotic).abs() < 1.0e-9);
        }
    }
}

#[test]
fn adaa_antiderivative_matches_midpoint_and_handles_singularity() {
    let (y_same, fallback_same) = tanh_adaa_antiderivative_sat(0.75, 0.75, 0.0, 1.0e-5);
    assert!(fallback_same);
    assert!((y_same - 0.75_f64.tanh()).abs() < 1.0e-9);

    let (y_tiny, fallback_tiny) = tanh_adaa_antiderivative_sat(0.5 + 1.0e-7, 0.5, 0.0, 1.0e-5);
    assert!(fallback_tiny);
    assert!((y_tiny - (0.5_f64 + 0.5e-7_f64).tanh()).abs() < 1.0e-9);

    let x0 = -0.3;
    let x1 = 0.8;
    let (y_diff, fallback_diff) = tanh_adaa_antiderivative_sat(x1, x0, 0.0, 1.0e-5);
    assert!(!fallback_diff);
    let exact = (x1.cosh().ln() - x0.cosh().ln()) / (x1 - x0);
    assert!((y_diff - exact).abs() < EPS_MATH);
}

#[test]
fn adaa_continuity_across_singularity_boundary() {
    let x0 = 0.4;
    let tol = 1.0e-5;
    let (y_below, fb_below) = tanh_adaa_antiderivative_sat(x0 + tol * 0.5, x0, 0.0, tol);
    let (y_above, fb_above) = tanh_adaa_antiderivative_sat(x0 + tol * 2.0, x0, 0.0, tol);
    assert!(fb_below);
    assert!(!fb_above);
    assert!((y_below - y_above).abs() < 1.0e-4);
}

#[test]
fn validation_rejects_invalid_configs_with_zh_cn_messages() {
    let mut cfg = TanhAdaaConfig::default();
    cfg.sample_rate_hz = 0.0;
    let err = TanhAdaaSaturatorDsp::new(cfg).err();
    assert_eq!(err, Some(TanhAdaaError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.as_str().contains("采样率"));
    }

    let mut cfg = TanhAdaaConfig::default();
    cfg.drive_db = 48.0;
    assert_eq!(
        TanhAdaaSaturatorDsp::new(cfg).err(),
        Some(TanhAdaaError::InvalidDriveDb)
    );

    let mut cfg = TanhAdaaConfig::default();
    cfg.mix = 1.5;
    assert_eq!(
        TanhAdaaSaturatorDsp::new(cfg).err(),
        Some(TanhAdaaError::InvalidMix)
    );

    let mut cfg = TanhAdaaConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(
        TanhAdaaSaturatorDsp::new(cfg).err(),
        Some(TanhAdaaError::InvalidOutputTrimDb)
    );

    let mut cfg = TanhAdaaConfig::default();
    cfg.asymmetry_bias = 0.9;
    assert_eq!(
        TanhAdaaSaturatorDsp::new(cfg).err(),
        Some(TanhAdaaError::InvalidAsymmetryBias)
    );

    let mut cfg = TanhAdaaConfig::default();
    cfg.singularity_tolerance = 0.0;
    assert_eq!(
        TanhAdaaSaturatorDsp::new(cfg).err(),
        Some(TanhAdaaError::InvalidSingularityTolerance)
    );

    let mut cfg = TanhAdaaConfig::default();
    cfg.oversample_factor = 4;
    assert_eq!(
        TanhAdaaSaturatorDsp::new(cfg).err(),
        Some(TanhAdaaError::InvalidOversampleFactor)
    );
}

#[test]
fn drive_compensation_keeps_hot_signal_bounded() {
    let mut cfg_low = TanhAdaaConfig::default();
    cfg_low.drive_db = 0.0;
    cfg_low.enable_drive_compensation = true;
    cfg_low.oversample_factor = 2;

    let mut cfg_high = cfg_low;
    cfg_high.drive_db = 18.0;

    let mut dsp_low = match TanhAdaaSaturatorDsp::new(cfg_low) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut dsp_high = match TanhAdaaSaturatorDsp::new(cfg_high) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut peak_low = 0.0_f32;
    let mut peak_high = 0.0_f32;
    for i in 0..512 {
        let phase = (i as f32) * 0.17;
        let x = phase.sin();
        let y_low = dsp_low.process_sample(x).abs();
        let y_high = dsp_high.process_sample(x).abs();
        if y_low > peak_low {
            peak_low = y_low;
        }
        if y_high > peak_high {
            peak_high = y_high;
        }
    }

    assert!(peak_high.is_finite());
    assert!(peak_high <= 1.05);
    assert!((peak_high - peak_low).abs() < 0.25);
    assert!(dsp_high.metrics().compensation_linear < dsp_low.metrics().compensation_linear);
}

#[test]
fn dry_mix_zero_is_transparent() {
    let mut cfg = TanhAdaaConfig::default();
    cfg.drive_db = 24.0;
    cfg.mix = 0.0;
    cfg.output_trim_db = 0.0;
    let mut dsp = match TanhAdaaSaturatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    for i in 0..64 {
        let x = ((i as f32) * 0.25).sin() * 0.8;
        let y = dsp.process_sample(x);
        assert!((y - x).abs() < 1.0e-6);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let mut dsp = match TanhAdaaSaturatorDsp::with_sample_rate(48_000.0) {
        Ok(d) => d,
        Err(_) => return,
    };

    assert!(dsp.process_sample(f32::NAN).is_finite());
    assert!(dsp.process_sample(f32::INFINITY).is_finite());
    assert!(dsp.process_sample(f32::NEG_INFINITY).is_finite());

    let y = dsp.process_sample(0.5);
    assert!(y.is_finite());
    assert!(y.abs() <= 1.5);
}

#[test]
fn asymmetry_bias_and_dc_blocker_settle_near_zero() {
    let mut cfg = TanhAdaaConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.drive_db = 12.0;
    cfg.asymmetry_bias = 0.35;
    cfg.mix = 1.0;
    cfg.enable_drive_compensation = true;

    let mut dsp = match TanhAdaaSaturatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut last = 0.0_f32;
    for _ in 0..16_000 {
        last = dsp.process_sample(0.0);
    }
    assert!(last.abs() < 1.0e-4);
}

#[test]
fn stereo_wrapper_and_latency_behave_consistently() {
    let mut cfg = TanhAdaaConfig::default();
    cfg.oversample_factor = 2;
    let mut stereo = match StereoTanhAdaaSaturatorDsp::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(stereo.latency_samples(), 1);

    let mut left = [0.0_f32, 0.2, 0.5, -0.4, -0.8, 0.1];
    let mut right = [0.0_f32, 0.2, 0.5, -0.4, -0.8, 0.1];
    let n = stereo.process_stereo_blocks(&mut left, &mut right);
    assert_eq!(n, 6);
    for i in 0..n {
        assert!((left[i] - right[i]).abs() < 1.0e-6);
    }
    assert_eq!(stereo.left_metrics().processed_samples, 6);
    assert_eq!(stereo.right_metrics().processed_samples, 6);

    cfg.oversample_factor = 1;
    assert!(stereo.set_config(cfg).is_ok());
    assert_eq!(stereo.latency_samples(), 0);
}

#[test]
fn repeated_silence_triggers_singularity_fallback_counter() {
    let mut cfg = TanhAdaaConfig::default();
    cfg.oversample_factor = 1;
    let mut dsp = match TanhAdaaSaturatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    for _ in 0..16 {
        let y = dsp.process_sample(0.0);
        assert!(y.abs() < 1.0e-9);
    }
    let m = dsp.metrics();
    assert_eq!(m.processed_samples, 16);
    assert_eq!(m.singularity_fallbacks, 16);
    assert!(m.last_sample_used_fallback);
}

#[test]
fn display_trait_outputs_chinese_text() {
    let err = TanhAdaaError::InvalidDriveDb;
    let text = format!("{err}");
    assert!(text.contains("驱动增益"));
}
