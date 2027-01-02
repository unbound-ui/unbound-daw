use super::*;

fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    for &s in samples {
        acc += s * s;
    }
    (acc / (samples.len() as f64)).sqrt()
}

fn measure_sine_gain_db(eliminator: &mut HumHarmonicEliminator, freq_hz: f64, sr: f64) -> f64 {
    eliminator.reset();
    let total = (sr * 3.0) as usize;
    let warmup = (sr * 2.5) as usize;
    let mut out_samples = Vec::with_capacity(total - warmup);

    for i in 0..total {
        let x = (TAU_F64 * freq_hz * (i as f64) / sr).sin();
        let (y, _) = eliminator.process_sample_f64(x, x);
        if i >= warmup {
            out_samples.push(y);
        }
    }

    let in_rms = (0.5_f64).sqrt();
    let out_rms = rms(&out_samples).max(1.0e-12);
    20.0 * (out_rms / in_rms).log10()
}

fn check_invalid_sr() -> Result<HumHarmonicEliminator, HumEliminatorError> {
    HumHarmonicEliminator::with_50hz_default(100.0)
}

#[test]
fn validates_presets_and_error_messages_in_simplified_chinese() {
    assert_eq!(MainsPreset::Hz50.frequency_hz(), 50.0);
    assert_eq!(MainsPreset::Hz60.frequency_hz(), 60.0);

    let err_sr = check_invalid_sr();
    assert_eq!(
        err_sr.as_ref().err(),
        Some(&HumEliminatorError::InvalidSampleRate)
    );
    if let Err(err) = err_sr {
        assert!(err.message().contains("采样率"));
    }

    let mut cfg = HumEliminatorConfig::preset_50hz(48_000.0);
    cfg.fundamental_hz = 40.0;
    assert_eq!(
        cfg.validate(),
        Err(HumEliminatorError::InvalidFundamentalHz)
    );
    if let Err(err) = cfg.validate() {
        assert!(err.message().contains("基频"));
    }

    cfg.fundamental_hz = 50.0;
    cfg.harmonic_count = 9;
    assert_eq!(
        cfg.validate(),
        Err(HumEliminatorError::InvalidHarmonicCount)
    );

    cfg.harmonic_count = 8;
    cfg.q = 5.0;
    assert_eq!(cfg.validate(), Err(HumEliminatorError::InvalidQ));

    cfg.q = 100.0;
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(HumEliminatorError::InvalidDepth));
}

#[test]
fn attenuates_50hz_all_harmonics_and_preserves_midband() {
    let sr = 48_000.0;
    let Ok(mut elim) = HumHarmonicEliminator::with_50hz_default(sr) else {
        assert!(false);
        return;
    };
    assert_eq!(elim.active_harmonic_count(), 8);
    assert_eq!(elim.active_stage_count(), 8);

    let gain_50 = measure_sine_gain_db(&mut elim, 50.0, sr);
    let gain_150 = measure_sine_gain_db(&mut elim, 150.0, sr);
    let gain_400 = measure_sine_gain_db(&mut elim, 400.0, sr);
    let gain_1000 = measure_sine_gain_db(&mut elim, 1000.0, sr);

    assert!(gain_50 < -25.0);
    assert!(gain_150 < -25.0);
    assert!(gain_400 < -25.0);
    assert!(gain_1000 > -0.5);
}

#[test]
fn odd_only_mode_notches_odd_and_preserves_even_harmonics() {
    let sr = 48_000.0;
    let mut cfg = HumEliminatorConfig::preset_60hz(sr);
    cfg.harmonic_mode = HarmonicMode::OddOnly;
    cfg.q = 50.0;

    let Ok(mut elim) = HumHarmonicEliminator::new(cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(elim.active_harmonic_count(), 4);
    assert!(elim.is_harmonic_active(0));
    assert!(!elim.is_harmonic_active(1));
    assert!(elim.is_harmonic_active(2));
    assert!(!elim.is_harmonic_active(3));
    assert_eq!(elim.harmonic_frequency_hz(2), Some(180.0));
    assert_eq!(elim.harmonic_frequency_hz(1), None);

    let gain_60 = measure_sine_gain_db(&mut elim, 60.0, sr);
    let gain_120 = measure_sine_gain_db(&mut elim, 120.0, sr);
    let gain_180 = measure_sine_gain_db(&mut elim, 180.0, sr);

    assert!(gain_60 < -25.0);
    assert!(gain_120 > -0.5);
    assert!(gain_180 < -25.0);
}

#[test]
fn automatically_disables_harmonics_above_nyquist() {
    let sr = 500.0;
    let Ok(elim) = HumHarmonicEliminator::with_60hz_default(sr) else {
        assert!(false);
        return;
    };
    assert_eq!(elim.active_harmonic_count(), 4);
    assert!(elim.is_harmonic_active(3));
    assert!(!elim.is_harmonic_active(4));
    assert_eq!(elim.harmonic_frequency_hz(3), Some(240.0));
    assert_eq!(elim.harmonic_frequency_hz(4), None);
}

#[test]
fn depth_and_slope_control_attenuation() {
    let sr = 48_000.0;
    let Ok(mut elim) = HumHarmonicEliminator::with_50hz_default(sr) else {
        assert!(false);
        return;
    };

    assert_eq!(elim.set_depth(0.0), Ok(()));
    let bypass_gain = measure_sine_gain_db(&mut elim, 50.0, sr);
    assert!(bypass_gain.abs() < 0.05);

    assert_eq!(elim.set_depth_db(20.0), Ok(()));
    let mild_gain = measure_sine_gain_db(&mut elim, 50.0, sr);
    assert!(mild_gain < -10.0 && mild_gain > -25.0);

    assert_eq!(elim.set_depth(1.0), Ok(()));
    elim.set_slope(NotchSlope::Steep);
    assert_eq!(elim.active_stage_count(), 16);
    let steep_gain = measure_sine_gain_db(&mut elim, 50.0, sr);
    assert!(steep_gain < -35.0);
}

#[test]
fn listen_removed_hum_mode_returns_exact_residual() {
    let sr = 48_000.0;
    let Ok(mut elim_clean) = HumHarmonicEliminator::with_60hz_default(sr) else {
        assert!(false);
        return;
    };
    let Ok(mut elim_hum) = HumHarmonicEliminator::with_60hz_default(sr) else {
        assert!(false);
        return;
    };
    elim_hum.set_listen_removed_hum(true);

    for i in 0..2048 {
        let hum = (TAU_F64 * 60.0 * (i as f64) / sr).sin();
        let tone = 0.5 * (TAU_F64 * 1000.0 * (i as f64) / sr).sin();
        let x = hum + tone;
        let (clean_l, _) = elim_clean.process_sample_f64(x, x);
        let (res_l, _) = elim_hum.process_sample_f64(x, x);
        assert!(((clean_l + res_l) - x).abs() < 1.0e-12);
    }
}

#[test]
fn stereo_block_processing_and_denormal_suppression() {
    let sr = 48_000.0;
    let Ok(mut elim) = HumHarmonicEliminator::with_50hz_default(sr) else {
        assert!(false);
        return;
    };

    let mut left = [1.0e-30_f32; 64];
    let mut right = [1.0e-30_f32; 64];
    assert_eq!(elim.process_stereo_block(&mut left, &mut right), Ok(()));
    assert!(elim.denormal_flush_count() > 0);
    for &s in &left {
        assert!(s.is_finite());
    }

    let mut short = [0.0_f32; 16];
    let err = elim.process_stereo_block(&mut left, &mut short);
    assert_eq!(err, Err(HumEliminatorError::BufferLengthMismatch));
}

#[test]
fn trig_helpers_match_std_reference() {
    let mut angle = -20.0_f64;
    while angle <= 20.0_f64 {
        let (s, c) = sin_cos_f64(angle);
        assert!((s - angle.sin()).abs() < 1.0e-12);
        assert!((c - angle.cos()).abs() < 1.0e-12);
        angle += 0.37;
    }

    for &db in &[0.0_f64, 6.0, 20.0, 40.0, 60.0] {
        let approx = pow10_neg_f64(db / 20.0);
        let exact = 10.0_f64.powf(-db / 20.0);
        assert!((approx - exact).abs() < 1.0e-12);
    }
}
