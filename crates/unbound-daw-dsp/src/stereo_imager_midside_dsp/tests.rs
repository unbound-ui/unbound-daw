use super::{
    LowMonoConfig, MonoConvergenceMode, StereoImagerConfig, StereoImagerDsp, StereoImagerError,
};

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, frame: usize) -> f32 {
    let phase = core::f64::consts::TAU * freq_hz * (frame as f64) / sample_rate_hz;
    super::sin_f64(phase) as f32
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn config_validation_rejects_invalid_values_with_zh_errors() {
    let mut cfg = StereoImagerConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(StereoImagerError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(contains_cjk(e.as_zh()));
        assert!(contains_cjk(&e.to_string()));
    }

    cfg = StereoImagerConfig::default();
    cfg.crossover_hz = [120.0, 120.0, 4_000.0];
    let err = cfg.validate().err();
    assert_eq!(err, Some(StereoImagerError::NonMonotonicCrossover(1)));
    if let Some(e) = err {
        assert!(contains_cjk(e.as_zh()));
    }

    cfg = StereoImagerConfig::default();
    cfg.crossover_hz[2] = 24_000.0;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::CrossoverNearNyquist(2))
    );

    cfg = StereoImagerConfig::default();
    cfg.bands[2].width = 3.5;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidBandWidth(2))
    );

    cfg = StereoImagerConfig::default();
    cfg.bands[1].mid_gain_db = f32::NAN;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidBandGainDb(1))
    );

    cfg = StereoImagerConfig::default();
    cfg.bands[0].pan = -1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidBandPan(0))
    );

    cfg = StereoImagerConfig::default();
    cfg.low_mono.cutoff_hz = 800.0;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidLowMonoCutoff)
    );

    cfg = StereoImagerConfig::default();
    cfg.low_mono.amount = 1.2;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidLowMonoAmount)
    );

    cfg = StereoImagerConfig::default();
    cfg.smoothing_ms = -1.0;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidSmoothingMs)
    );

    cfg = StereoImagerConfig::default();
    cfg.meter_window_ms = 5.0;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidMeterWindowMs)
    );

    cfg = StereoImagerConfig::default();
    cfg.output_gain_db = 18.0;
    assert_eq!(
        cfg.validate().err(),
        Some(StereoImagerError::InvalidOutputGainDb)
    );
}

#[test]
fn unity_crossover_preserves_flat_magnitude_for_all_bands() {
    let mut cfg = StereoImagerConfig::default();
    cfg.low_mono.enabled = false;
    cfg.smoothing_ms = 0.0;
    let Ok(mut dsp) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let test_freqs = [50.0, 120.0, 300.0, 600.0, 1_500.0, 4_000.0, 10_000.0];
    let sr = 48_000.0;
    for &freq in &test_freqs {
        dsp.reset();
        let mut in_energy = 0.0_f64;
        let mut out_energy = 0.0_f64;
        for n in 0..4_800 {
            let s = 0.5 * sine_sample(freq, sr, n);
            let (out_l, out_r) = dsp.process_frame(s, s);
            assert!(out_l.is_finite() && out_r.is_finite());
            if n >= 2_400 {
                in_energy += f64::from(s * s);
                out_energy += f64::from(out_l * out_l);
            }
        }
        let ratio = out_energy / in_energy;
        assert!((ratio - 1.0).abs() < 0.05, "freq={freq}, ratio={ratio}");
    }
}

#[test]
fn low_frequency_elliptical_mono_convergence_attenuates_sub_side() {
    let mut cfg = StereoImagerConfig::default();
    cfg.low_mono = LowMonoConfig {
        enabled: true,
        cutoff_hz: 150.0,
        amount: 1.0,
        mode: MonoConvergenceMode::EllipticalFilter,
    };
    cfg.smoothing_ms = 0.0;
    let Ok(mut dsp) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let sr = 48_000.0;
    let mut sub_side_energy = 0.0_f64;
    let mut sub_in_side_energy = 0.0_f64;
    for n in 0..6_000 {
        let s = 0.5 * sine_sample(45.0, sr, n);
        let (out_l, out_r) = dsp.process_frame(s, -s);
        if n >= 3_000 {
            let out_side = 0.5 * f64::from(out_l - out_r);
            sub_side_energy += out_side * out_side;
            sub_in_side_energy += f64::from(s * s);
        }
    }
    assert!(sub_side_energy < sub_in_side_energy * 0.02);

    dsp.reset();
    let mut high_side_energy = 0.0_f64;
    let mut high_in_side_energy = 0.0_f64;
    for n in 0..6_000 {
        let s = 0.5 * sine_sample(3_000.0, sr, n);
        let (out_l, out_r) = dsp.process_frame(s, -s);
        if n >= 3_000 {
            let out_side = 0.5 * f64::from(out_l - out_r);
            high_side_energy += out_side * out_side;
            high_in_side_energy += f64::from(s * s);
        }
    }
    assert!(high_side_energy > high_in_side_energy * 0.90);
}

#[test]
fn mid_only_mono_convergence_zeroes_side_at_full_amount() {
    let mut cfg = StereoImagerConfig::default();
    cfg.low_mono = LowMonoConfig {
        enabled: true,
        cutoff_hz: 120.0,
        amount: 1.0,
        mode: MonoConvergenceMode::MidOnly,
    };
    cfg.smoothing_ms = 0.0;
    let Ok(mut dsp) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    for n in 0..1_024 {
        let l = 0.4 * sine_sample(1_000.0, 48_000.0, n);
        let r = -0.3 * sine_sample(1_000.0, 48_000.0, n);
        let (out_l, out_r) = dsp.process_frame(l, r);
        assert!((out_l - out_r).abs() < 1.0e-5);
    }
}

#[test]
fn band_width_zero_collapses_high_band_to_mono_and_wide_boosts_side() {
    let mut cfg_mono = StereoImagerConfig::default();
    cfg_mono.low_mono.enabled = false;
    cfg_mono.smoothing_ms = 0.0;
    cfg_mono.bands[3].width = 0.0;

    let mut cfg_wide = cfg_mono;
    cfg_wide.bands[3].width = 2.0;

    let Ok(mut dsp_mono) = StereoImagerDsp::new(cfg_mono) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_wide) = StereoImagerDsp::new(cfg_wide) else {
        assert!(false);
        return;
    };

    let mut side_mono = 0.0_f64;
    let mut side_wide = 0.0_f64;
    for n in 0..4_800 {
        let l = 0.4 * sine_sample(8_000.0, 48_000.0, n);
        let r = -0.4 * sine_sample(8_000.0, 48_000.0, n);
        let (ml, mr) = dsp_mono.process_frame(l, r);
        let (wl, wr) = dsp_wide.process_frame(l, r);
        if n >= 2_400 {
            let sm = 0.5 * f64::from(ml - mr);
            let sw = 0.5 * f64::from(wl - wr);
            side_mono += sm * sm;
            side_wide += sw * sw;
        }
    }
    assert!(side_mono < side_wide * 0.01);
    assert!(side_wide > 100.0);
}

#[test]
fn solo_and_bypass_and_side_solo_work_as_expected() {
    let mut cfg = StereoImagerConfig::default();
    cfg.low_mono.enabled = false;
    cfg.smoothing_ms = 0.0;
    cfg.bypass = true;
    let Ok(mut dsp) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let (l, r) = dsp.process_frame(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-6);
    assert!((r + 0.5).abs() < 1.0e-6);

    cfg.bypass = false;
    cfg.bands[2].solo = true;
    cfg.bands[2].solo_side = true;
    assert!(dsp.set_config(cfg).is_ok());
    dsp.reset();
    let (sl, sr) = dsp.process_frame(0.5, 0.5);
    assert!(sl.abs() < 1.0e-6 && sr.abs() < 1.0e-6);
}

#[test]
fn block_processing_validates_lengths_and_sanitizes_non_finite_samples() {
    let cfg = StereoImagerConfig::default();
    let Ok(mut dsp) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left_short = [0.1_f32; 4];
    let mut right_long = [0.1_f32; 8];
    let mismatch = dsp.process_block(&mut left_short, &mut right_long);
    assert_eq!(
        mismatch.err(),
        Some(StereoImagerError::ChannelLengthMismatch {
            left_len: 4,
            right_len: 8,
        })
    );

    let mut left = [f32::NAN, f32::INFINITY, 0.2, -0.2];
    let mut right = [f32::NEG_INFINITY, 0.1, -0.2, 0.2];
    assert!(dsp.process_block(&mut left, &mut right).is_ok());
    for idx in 0..left.len() {
        assert!(left[idx].is_finite());
        assert!(right[idx].is_finite());
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 4);
    assert!(tel.sanitized_samples >= 3);
}

#[test]
fn telemetry_reports_anti_phase_and_correlation_and_is_deterministic() {
    let mut cfg = StereoImagerConfig::default();
    cfg.low_mono.enabled = false;
    cfg.smoothing_ms = 0.0;
    let Ok(mut dsp_a) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_b) = StereoImagerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    for n in 0..4_800 {
        let s = 0.5 * sine_sample(1_000.0, 48_000.0, n);
        let a = dsp_a.process_frame(s, -s);
        let b = dsp_b.process_frame(s, -s);
        assert_eq!(a.0.to_bits(), b.0.to_bits());
        assert_eq!(a.1.to_bits(), b.1.to_bits());
    }

    let tel = dsp_a.telemetry();
    assert!(tel.correlation < -0.9);
    assert!(!tel.mono_compatible);
    assert!(tel.anti_phase_frames > 0);
    assert!(tel.width_estimate > 0.9);
    assert_eq!(StereoImagerConfig::band_count(), 4);
    assert!(contains_cjk(MonoConvergenceMode::MidOnly.label_zh()));
    assert!(contains_cjk(
        MonoConvergenceMode::EllipticalFilter.label_zh()
    ));
}
