use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

fn sine_wave(freq_hz: f64, sample_rate_hz: f64, amplitude: f64, len: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < len {
        let phase = TAU * freq_hz * (i as f64) / sample_rate_hz;
        out.push(amplitude * sin_cos_f64(phase).0);
        i += 1;
    }
    out
}

fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    for s in samples {
        acc += s * s;
    }
    sqrt_f64(acc / (samples.len() as f64))
}

#[test]
fn core_math_accuracy() {
    assert!(approx_eq(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-12));
    assert!(approx_eq(sqrt_f64(9.0), 3.0, 1.0e-12));
    assert_eq!(sqrt_f64(0.0), 0.0);
    assert_eq!(sqrt_f64(-1.0), 0.0);

    let (s, c) = sin_cos_f64(PI / 6.0);
    assert!(approx_eq(s, 0.5, 1.0e-10));
    assert!(approx_eq(c, sqrt_f64(3.0) * 0.5, 1.0e-10));

    let (s2, c2) = sin_cos_f64(2.5 * PI);
    assert!(approx_eq(s2, 1.0, 1.0e-10));
    assert!(approx_eq(c2, 0.0, 1.0e-10));

    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1.0e-10));
    assert!(approx_eq(linear_to_db(0.1), -20.0, 1.0e-9));
    assert!(approx_eq(linear_to_db(db_to_linear(-6.0)), -6.0, 1.0e-9));
    assert_eq!(db_to_linear(FLOOR_DB), 0.0);
    assert_eq!(linear_to_db(0.0), FLOOR_DB);
}

#[test]
fn config_validation_chinese_errors() {
    let valid = DynamicEqBandConfig::default_at_sample_rate(48_000.0);
    assert!(valid.validate().is_ok());

    let mut bad_sr = valid;
    bad_sr.sample_rate_hz = 1_000.0;
    let err = bad_sr.validate();
    assert_eq!(err, Err(DynamicEqError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(e.message().contains("采样率"));
    }

    let mut bad_freq = valid;
    bad_freq.center_freq_hz = 24_000.0;
    assert_eq!(bad_freq.validate(), Err(DynamicEqError::InvalidCenterFreq));

    let mut bad_q = valid;
    bad_q.q = 0.0;
    assert_eq!(bad_q.validate(), Err(DynamicEqError::InvalidQ));

    let mut bad_sc_q = valid;
    bad_sc_q.sidechain_q = 30.0;
    assert_eq!(bad_sc_q.validate(), Err(DynamicEqError::InvalidSidechainQ));

    let mut bad_ratio = valid;
    bad_ratio.ratio = 0.5;
    assert_eq!(bad_ratio.validate(), Err(DynamicEqError::InvalidRatio));

    let mut bad_knee = valid;
    bad_knee.knee_db = -1.0;
    assert_eq!(bad_knee.validate(), Err(DynamicEqError::InvalidKneeDb));

    let mut bad_gain = valid;
    bad_gain.max_dynamic_gain_db = 30.0;
    assert_eq!(bad_gain.validate(), Err(DynamicEqError::InvalidMaxGainDb));

    let mut bad_attack = valid;
    bad_attack.attack_ms = 0.0;
    assert_eq!(bad_attack.validate(), Err(DynamicEqError::InvalidAttackMs));

    let mut bad_release = valid;
    bad_release.release_ms = 0.2;
    assert_eq!(
        bad_release.validate(),
        Err(DynamicEqError::InvalidReleaseMs)
    );

    let mut bad_smooth = valid;
    bad_smooth.coeff_smoothing_ms = -5.0;
    assert_eq!(
        bad_smooth.validate(),
        Err(DynamicEqError::InvalidSmoothingMs)
    );
}

#[test]
fn soft_knee_dynamic_gain_curve() {
    assert_eq!(
        compute_dynamic_gain_db(-30.0, -18.0, 4.0, 0.0, 12.0, DynamicEqMode::Compress),
        0.0
    );
    let hard_cut = compute_dynamic_gain_db(-10.0, -18.0, 4.0, 0.0, 12.0, DynamicEqMode::Compress);
    assert!(approx_eq(hard_cut, -6.0, 1.0e-12));

    let clamped_cut = compute_dynamic_gain_db(2.0, -18.0, 4.0, 0.0, 10.0, DynamicEqMode::Compress);
    assert!(approx_eq(clamped_cut, -10.0, 1.0e-12));

    let knee_mid = compute_dynamic_gain_db(-18.0, -18.0, 4.0, 6.0, 12.0, DynamicEqMode::Compress);
    assert!(knee_mid < 0.0 && knee_mid > -1.0);
    assert!(approx_eq(knee_mid, -0.5625, 1.0e-12));

    let expand_boost = compute_dynamic_gain_db(-10.0, -18.0, 4.0, 0.0, 12.0, DynamicEqMode::Expand);
    assert!(approx_eq(expand_boost, 6.0, 1.0e-12));
}

#[test]
fn sidechain_bandpass_selectivity_compresses_in_band_only() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::default_at_sample_rate(sr);
    cfg.center_freq_hz = 1_000.0;
    cfg.q = 2.0;
    cfg.sidechain_q = 4.0;
    cfg.threshold_db = -20.0;
    cfg.ratio = 8.0;
    cfg.knee_db = 0.0;
    cfg.max_dynamic_gain_db = 12.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 40.0;
    cfg.coeff_smoothing_ms = 2.0;

    let in_band = sine_wave(1_000.0, sr, 0.8, 4_800);
    let out_of_band = sine_wave(100.0, sr, 0.8, 4_800);
    let mut out_in = vec![0.0; in_band.len()];
    let mut out_off = vec![0.0; out_of_band.len()];

    let mut proc_in = DynamicEqBandProcessor::new(cfg).err().is_none();
    assert!(proc_in);
    let Ok(mut eq_in) = DynamicEqBandProcessor::new(cfg) else {
        return;
    };
    let Ok(mut eq_off) = DynamicEqBandProcessor::new(cfg) else {
        return;
    };

    assert!(eq_in.process_block(&in_band, None, &mut out_in).is_ok());
    assert!(
        eq_off
            .process_block(&out_of_band, None, &mut out_off)
            .is_ok()
    );

    let tel_in = eq_in.telemetry();
    let tel_off = eq_off.telemetry();
    assert!(tel_in.is_active);
    assert!(tel_in.dynamic_gain_db < -3.0);
    assert!(abs_f64(tel_off.dynamic_gain_db) < 0.1);

    let rms_in_out = rms(&out_in[2_400..]);
    let rms_in_src = rms(&in_band[2_400..]);
    assert!(rms_in_out < rms_in_src * 0.75);
    let _ = &mut proc_in;
}

#[test]
fn biquad_coefficient_smoothing_moves_gradually() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::default_at_sample_rate(sr);
    cfg.center_freq_hz = 2_000.0;
    cfg.threshold_db = -30.0;
    cfg.ratio = 10.0;
    cfg.knee_db = 0.0;
    cfg.attack_ms = 0.5;
    cfg.coeff_smoothing_ms = 20.0;

    let Ok(mut eq) = DynamicEqBandProcessor::new(cfg) else {
        return;
    };
    let initial = eq.telemetry().current_coeffs;
    let impulse = sine_wave(2_000.0, sr, 0.9, 64);
    let mut out = vec![0.0; 64];
    assert!(eq.process_block(&impulse, None, &mut out).is_ok());

    let mid = eq.telemetry();
    let dist_current = abs_f64(mid.current_coeffs.b0 - initial.b0);
    let dist_target = abs_f64(mid.target_coeffs.b0 - initial.b0);
    assert!(dist_target > 1.0e-3);
    assert!(dist_current < dist_target);
}

#[test]
fn external_sidechain_and_listen_and_bypass() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::default_at_sample_rate(sr);
    cfg.sidechain_source = SidechainSource::External;
    cfg.threshold_db = -24.0;
    cfg.ratio = 6.0;
    cfg.knee_db = 0.0;
    cfg.attack_ms = 1.0;
    cfg.coeff_smoothing_ms = 1.0;

    let main_sig = sine_wave(1_000.0, sr, 0.5, 2_400);
    let sc_quiet = vec![0.0; 2_400];
    let sc_loud = sine_wave(1_000.0, sr, 0.9, 2_400);
    let mut out_quiet = vec![0.0; 2_400];
    let mut out_loud = vec![0.0; 2_400];

    let Ok(mut eq) = DynamicEqBandProcessor::new(cfg) else {
        return;
    };
    assert!(
        eq.process_block(&main_sig, Some(&sc_quiet), &mut out_quiet)
            .is_ok()
    );
    assert!(approx_eq(eq.telemetry().dynamic_gain_db, 0.0, 1.0e-6));

    assert!(
        eq.process_block(&main_sig, Some(&sc_loud), &mut out_loud)
            .is_ok()
    );
    assert!(eq.telemetry().dynamic_gain_db < -3.0);

    cfg.bypass = true;
    assert!(eq.set_config(cfg).is_ok());
    let bypassed = eq.process_sample(0.321, Some(0.9));
    assert!(approx_eq(bypassed, 0.321, 1.0e-12));

    cfg.bypass = false;
    cfg.sidechain_listen = true;
    assert!(eq.set_config(cfg).is_ok());
    let sc_only = eq.process_sample(0.0, Some(0.8));
    assert!(sc_only.is_finite());
}

#[test]
fn stereo_linked_and_shelf_modes_and_nan_safety() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::default_at_sample_rate(sr);
    cfg.band_kind = FilterBandKind::HighShelf;
    cfg.center_freq_hz = 4_000.0;
    cfg.mode = DynamicEqMode::Expand;
    cfg.detector_kind = DetectorKind::Rms;
    cfg.threshold_db = -24.0;
    cfg.ratio = 4.0;
    cfg.max_dynamic_gain_db = 9.0;

    let Ok(mut eq) = DynamicEqBandProcessor::new(cfg) else {
        return;
    };
    let left = sine_wave(4_000.0, sr, 0.7, 2_048);
    let right = vec![0.0; 2_048];
    let mut left_out = vec![0.0; 2_048];
    let mut right_out = vec![0.0; 2_048];
    assert!(
        eq.process_stereo_block(&left, &right, None, None, &mut left_out, &mut right_out)
            .is_ok()
    );
    assert!(eq.telemetry().dynamic_gain_db > 0.0);

    let (nan_l, nan_r) = eq.process_stereo_frame(f64::NAN, f64::INFINITY, None, None);
    assert!(nan_l.is_finite());
    assert!(nan_r.is_finite());

    eq.reset();
    assert_eq!(eq.telemetry().dynamic_gain_db, 0.0);
    assert_eq!(eq.telemetry().sidechain_level_db, FLOOR_DB);

    let bad_len = vec![0.0; 10];
    assert_eq!(
        eq.process_block(&left, None, &mut vec![0.0; 16]),
        Err(DynamicEqError::BufferLengthMismatch)
    );
    assert_eq!(
        eq.process_stereo_block(&left, &bad_len, None, None, &mut left_out, &mut right_out),
        Err(DynamicEqError::BufferLengthMismatch)
    );
}
