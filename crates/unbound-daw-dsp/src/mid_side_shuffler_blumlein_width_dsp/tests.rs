use super::*;

const TEST_SR: f64 = 48_000.0;

fn build_dsp(config: BlumleinShufflerConfig) -> MidSideShufflerBlumleinDsp {
    match MidSideShufflerBlumleinDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "DSP 初始化失败: {}", err);
            loop {}
        }
    }
}

fn measure_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    let mut i = 0;
    while i < samples.len() {
        let v = samples[i] as f64;
        acc += v * v;
        i += 1;
    }
    sqrt_f64(acc / (samples.len() as f64))
}

fn synthesize_sine(freq_hz: f64, sr_hz: f64, amp: f64, phase: f64, n: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let t = (i as f64) / sr_hz;
        let (s, _) = sin_cos_f64(TWO_PI * freq_hz * t + phase);
        out.push((amp * s) as f32);
        i += 1;
    }
    out
}

#[test]
fn elementary_math_accuracy_and_db_roundtrip() {
    let angles = [-10.0, -3.141592653589793, -1.2, 0.0, 0.7, 2.3, 9.5];
    let mut i = 0;
    while i < angles.len() {
        let a = angles[i];
        let (s, c) = sin_cos_f64(a);
        let norm = s * s + c * c;
        assert!(abs_f64(norm - 1.0) < 1.0e-12);
        assert!(abs_f64(s - a.sin()) < 1.0e-11);
        assert!(abs_f64(c - a.cos()) < 1.0e-11);
        i += 1;
    }

    let values = [0.001, 0.125, 0.5, 1.0, 2.718281828459045, 10.0, 123.45];
    let mut j = 0;
    while j < values.len() {
        let v = values[j];
        let rt = exp_f64(ln_f64(v));
        assert!(abs_f64(rt - v) / v < 1.0e-11);
        assert!(abs_f64(sqrt_f64(v) - v.sqrt()) < 1.0e-12);
        j += 1;
    }

    let dbs = [-24.0, -12.0, -6.0, 0.0, 3.0, 6.0, 12.0];
    let mut k = 0;
    while k < dbs.len() {
        let db = dbs[k];
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(abs_f64(back - db) < 1.0e-9);
        k += 1;
    }
}

#[test]
fn mid_side_encode_decode_is_orthonormal_roundtrip() {
    let pairs = [
        (0.8_f32, 0.2_f32),
        (-0.5, 0.5),
        (0.9, 0.9),
        (0.0, -0.75),
        (0.33, -0.61),
    ];
    let mut i = 0;
    while i < pairs.len() {
        let (l, r) = pairs[i];
        let (m, s) = encode_mid_side(l, r);
        let (l2, r2) = decode_mid_side(m, s);
        assert!((l2 - l).abs() < 1.0e-6);
        assert!((r2 - r).abs() < 1.0e-6);
        let in_energy = (l as f64) * (l as f64) + (r as f64) * (r as f64);
        let ms_energy = (m as f64) * (m as f64) + (s as f64) * (s as f64);
        assert!(abs_f64(in_energy - ms_energy) < 1.0e-6);
        i += 1;
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let base = BlumleinShufflerConfig::default();
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    let err_sr = bad_sr.validate();
    assert_eq!(err_sr, Err(ShufflerError::InvalidSampleRate));
    if let Err(e) = err_sr {
        let msg = format!("{}", e);
        assert!(msg.contains("采样率"));
    }

    let mut bad_shuf_freq = base;
    bad_shuf_freq.shuffler_freq_hz = 2_000.0;
    assert_eq!(
        bad_shuf_freq.validate(),
        Err(ShufflerError::InvalidShufflerFrequency)
    );

    let mut bad_gain = base;
    bad_gain.shuffler_diff_gain_db = 18.0;
    assert_eq!(bad_gain.validate(), Err(ShufflerError::InvalidShufflerGain));

    let mut bad_slope = base;
    bad_slope.shuffler_slope = 0.1;
    assert_eq!(
        bad_slope.validate(),
        Err(ShufflerError::InvalidShufflerSlope)
    );

    let mut bad_comp = base;
    bad_comp.shuffler_mid_comp_ratio = 1.2;
    assert_eq!(bad_comp.validate(), Err(ShufflerError::InvalidMidCompRatio));

    let mut bad_mono = base;
    bad_mono.mono_maker_freq_hz = 10.0;
    assert_eq!(
        bad_mono.validate(),
        Err(ShufflerError::InvalidMonoMakerFrequency)
    );

    let mut bad_xover = base;
    bad_xover.low_mid_crossover_hz = 2_200.0;
    bad_xover.mid_high_crossover_hz = 2_400.0;
    assert_eq!(
        bad_xover.validate(),
        Err(ShufflerError::InvalidCrossoverFrequencies)
    );

    let mut bad_width = base;
    bad_width.high_width = 3.5;
    assert_eq!(bad_width.validate(), Err(ShufflerError::InvalidBandWidth));

    let mut bad_corr = base;
    bad_corr.correlation_threshold = 0.95;
    assert_eq!(
        bad_corr.validate(),
        Err(ShufflerError::InvalidCorrelationThreshold)
    );

    let mut bad_timing = base;
    bad_timing.protection_attack_ms = 0.1;
    assert_eq!(
        bad_timing.validate(),
        Err(ShufflerError::InvalidProtectionTiming)
    );

    let mut bad_strength = base;
    bad_strength.protection_strength = -0.1;
    assert_eq!(
        bad_strength.validate(),
        Err(ShufflerError::InvalidProtectionStrength)
    );

    let mut bad_mix = base;
    bad_mix.dry_wet = 1.5;
    assert_eq!(bad_mix.validate(), Err(ShufflerError::InvalidMixOrTrim));
}

#[test]
fn transparent_unity_three_band_lr4_preserves_flat_magnitude() {
    let cfg = BlumleinShufflerConfig::transparent_unity(TEST_SR);
    let mut dsp = build_dsp(cfg);

    let test_freqs = [80.0, 250.0, 800.0, 2_500.0, 8_000.0];
    let n = 14_400;
    let steady_start = 4_800;

    let mut f_idx = 0;
    while f_idx < test_freqs.len() {
        dsp.reset();
        let freq = test_freqs[f_idx];
        let mut left = synthesize_sine(freq, TEST_SR, 0.5, 0.0, n);
        let mut right = synthesize_sine(freq, TEST_SR, 0.35, 0.7, n);
        let in_l_rms = measure_rms(&left[steady_start..]);
        let in_r_rms = measure_rms(&right[steady_start..]);

        assert!(dsp.process_block(&mut left, &mut right).is_ok());

        let out_l_rms = measure_rms(&left[steady_start..]);
        let out_r_rms = measure_rms(&right[steady_start..]);
        let diff_l_db = abs_f64(linear_to_db(out_l_rms / in_l_rms));
        let diff_r_db = abs_f64(linear_to_db(out_r_rms / in_r_rms));
        assert!(diff_l_db < 0.08);
        assert!(diff_r_db < 0.08);
        f_idx += 1;
    }
}

#[test]
fn blumlein_shuffler_low_shelf_boosts_low_side_and_compensates_mid() {
    let mut cfg = BlumleinShufflerConfig::transparent_unity(TEST_SR);
    cfg.shuffler_freq_hz = 400.0;
    cfg.shuffler_diff_gain_db = 6.0;
    cfg.shuffler_mid_comp_ratio = 0.5;
    let mut dsp = build_dsp(cfg);

    let side_low_db = dsp.shuffler_side_magnitude_db(60.0);
    let side_high_db = dsp.shuffler_side_magnitude_db(6_000.0);
    let mid_low_db = dsp.shuffler_mid_magnitude_db(60.0);
    let mid_high_db = dsp.shuffler_mid_magnitude_db(6_000.0);

    assert!(abs_f64(side_low_db - 6.0) < 0.4);
    assert!(abs_f64(side_high_db) < 0.15);
    assert!(abs_f64(mid_low_db + 3.0) < 0.3);
    assert!(abs_f64(mid_high_db) < 0.15);

    let n = 8_192;
    let steady = 4_096;
    let base_sig = synthesize_sine(80.0, TEST_SR, 0.25, 0.0, n);
    let mut left = base_sig.clone();
    let mut right: Vec<f32> = base_sig.iter().map(|v| -*v).collect();
    assert!(dsp.process_block(&mut left, &mut right).is_ok());

    let mut side_out = Vec::with_capacity(n - steady);
    let mut i = steady;
    while i < n {
        let (_, s) = encode_mid_side(left[i], right[i]);
        side_out.push(s);
        i += 1;
    }
    let in_side_rms = measure_rms(&base_sig[steady..]) * SQRT_TWO;
    let out_side_rms = measure_rms(&side_out);
    let measured_gain_db = linear_to_db(out_side_rms / in_side_rms);
    assert!(abs_f64(measured_gain_db - 6.0) < 0.6);
}

#[test]
fn mono_maker_focuses_sub_bass_side_without_killing_high_side() {
    let mut cfg = BlumleinShufflerConfig::transparent_unity(TEST_SR);
    cfg.mono_maker_freq_hz = 150.0;
    let mut dsp = build_dsp(cfg);

    let n = 8_192;
    let steady = 4_096;

    let sub = synthesize_sine(45.0, TEST_SR, 0.4, 0.0, n);
    let mut l_sub = sub.clone();
    let mut r_sub: Vec<f32> = sub.iter().map(|v| -*v).collect();
    assert!(dsp.process_block(&mut l_sub, &mut r_sub).is_ok());
    let sub_out_rms = measure_rms(&l_sub[steady..]);
    let sub_in_rms = measure_rms(&sub[steady..]);
    let sub_atten_db = linear_to_db(sub_out_rms / sub_in_rms);
    assert!(sub_atten_db < -18.0);

    dsp.reset();
    let hi = synthesize_sine(3_000.0, TEST_SR, 0.4, 0.0, n);
    let mut l_hi = hi.clone();
    let mut r_hi: Vec<f32> = hi.iter().map(|v| -*v).collect();
    assert!(dsp.process_block(&mut l_hi, &mut r_hi).is_ok());
    let hi_out_rms = measure_rms(&l_hi[steady..]);
    let hi_in_rms = measure_rms(&hi[steady..]);
    let hi_diff_db = abs_f64(linear_to_db(hi_out_rms / hi_in_rms));
    assert!(hi_diff_db < 0.25);
}

#[test]
fn three_band_independent_width_controls_low_mid_high_separately() {
    let mut cfg = BlumleinShufflerConfig::transparent_unity(TEST_SR);
    cfg.low_mid_crossover_hz = 250.0;
    cfg.mid_high_crossover_hz = 2_500.0;
    cfg.low_width = 0.2;
    cfg.mid_width = 1.0;
    cfg.high_width = 2.0;
    let mut dsp = build_dsp(cfg);

    let n = 8_192;
    let steady = 4_096;

    let check_band = |dsp_ref: &mut MidSideShufflerBlumleinDsp, freq: f64| -> f64 {
        dsp_ref.reset();
        let m_sig = synthesize_sine(freq, TEST_SR, 0.3, 0.0, n);
        let s_sig = synthesize_sine(freq, TEST_SR, 0.15, 0.4, n);
        let mut l = Vec::with_capacity(n);
        let mut r = Vec::with_capacity(n);
        let mut i = 0;
        while i < n {
            let (lv, rv) = decode_mid_side(m_sig[i], s_sig[i]);
            l.push(lv);
            r.push(rv);
            i += 1;
        }
        assert!(dsp_ref.process_block(&mut l, &mut r).is_ok());
        let mut s_out = Vec::with_capacity(n - steady);
        let mut j = steady;
        while j < n {
            let (_, sv) = encode_mid_side(l[j], r[j]);
            s_out.push(sv);
            j += 1;
        }
        measure_rms(&s_out) / measure_rms(&s_sig[steady..])
    };

    let low_gain = check_band(&mut dsp, 70.0);
    let mid_gain = check_band(&mut dsp, 900.0);
    let high_gain = check_band(&mut dsp, 8_000.0);

    assert!(abs_f64(low_gain - 0.2) < 0.05);
    assert!(abs_f64(mid_gain - 1.0) < 0.05);
    assert!(abs_f64(high_gain - 2.0) < 0.08);
}

#[test]
fn correlation_guard_limits_overwide_and_antiphase_signals_to_prevent_mono_collapse() {
    let mut cfg = BlumleinShufflerConfig::default();
    cfg.shuffler_diff_gain_db = 0.0;
    cfg.mono_maker_freq_hz = 0.0;
    cfg.low_width = 2.6;
    cfg.mid_width = 2.6;
    cfg.high_width = 2.6;
    cfg.correlation_threshold = 0.2;
    cfg.protection_strength = 1.0;
    cfg.min_protected_width_scale = 0.1;
    cfg.protection_attack_ms = 4.0;
    cfg.protection_release_ms = 80.0;
    cfg.mono_fold_energy_guard = true;

    let mut protected_dsp = build_dsp(cfg);

    let mut unprotected_cfg = cfg;
    unprotected_cfg.protection_strength = 0.0;
    unprotected_cfg.mono_fold_energy_guard = false;
    let mut unprotected_dsp = build_dsp(unprotected_cfg);

    let n = 12_000;
    let steady = 4_000;
    let mid_tone = synthesize_sine(600.0, TEST_SR, 0.25, 0.0, n);
    let side_tone = synthesize_sine(600.0, TEST_SR, 0.30, 0.2, n);

    let mut l_prot = Vec::with_capacity(n);
    let mut r_prot = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let (lv, rv) = decode_mid_side(mid_tone[i], side_tone[i]);
        l_prot.push(lv);
        r_prot.push(rv);
        i += 1;
    }
    let mut l_unprot = l_prot.clone();
    let mut r_unprot = r_prot.clone();

    assert!(
        protected_dsp
            .process_block(&mut l_prot, &mut r_prot)
            .is_ok()
    );
    assert!(
        unprotected_dsp
            .process_block(&mut l_unprot, &mut r_unprot)
            .is_ok()
    );

    let telem = protected_dsp.telemetry();
    assert!(telem.protection_active);
    assert!(telem.protection_width_scale < 0.5);

    let corr_prot = match estimate_correlation_offline(&l_prot[steady..], &r_prot[steady..]) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    let corr_unprot = match estimate_correlation_offline(&l_unprot[steady..], &r_unprot[steady..]) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!(corr_unprot < 0.0);
    assert!(corr_prot > corr_unprot + 0.5);
    assert!(corr_prot > 0.35);

    let fold_prot = match mono_fold_retention_ratio(&l_prot[steady..], &r_prot[steady..]) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    let fold_unprot = match mono_fold_retention_ratio(&l_unprot[steady..], &r_unprot[steady..]) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!(fold_prot > fold_unprot + 0.25);
    assert!(fold_prot > 0.5);
}

#[test]
fn protection_releases_smoothly_when_signal_returns_to_in_phase_mono() {
    let mut cfg = BlumleinShufflerConfig::default();
    cfg.protection_attack_ms = 3.0;
    cfg.protection_release_ms = 30.0;
    cfg.correlation_window_ms = 15.0;
    let mut dsp = build_dsp(cfg);

    let n = 6_000;
    let tone = synthesize_sine(500.0, TEST_SR, 0.4, 0.0, n);
    let mut i = 0;
    while i < n {
        let _ = dsp.process_sample(tone[i], -tone[i]);
        i += 1;
    }
    let scale_after_antiphase = dsp.telemetry().protection_width_scale;
    assert!(scale_after_antiphase < 0.4);

    let mut j = 0;
    while j < 18_000 {
        let s = tone[j % n];
        let _ = dsp.process_sample(s, s);
        j += 1;
    }
    let telem = dsp.telemetry();
    assert!(telem.protection_width_scale > 0.95);
    assert!(!telem.protection_active);
    assert!(telem.output_correlation > 0.98);
}

#[test]
fn interleaved_processing_matches_planar_and_validates_lengths() {
    let cfg = BlumleinShufflerConfig::mastering_sub_focus(TEST_SR);
    let mut dsp_planar = build_dsp(cfg);
    let mut dsp_inter = build_dsp(cfg);

    let n = 512;
    let mut l = synthesize_sine(440.0, TEST_SR, 0.35, 0.0, n);
    let mut r = synthesize_sine(660.0, TEST_SR, 0.25, 0.9, n);
    let mut inter = Vec::with_capacity(n * 2);
    let mut i = 0;
    while i < n {
        inter.push(l[i]);
        inter.push(r[i]);
        i += 1;
    }

    assert!(dsp_planar.process_block(&mut l, &mut r).is_ok());
    assert!(dsp_inter.process_interleaved(&mut inter).is_ok());

    let mut j = 0;
    while j < n {
        assert!((l[j] - inter[j * 2]).abs() < 1.0e-7);
        assert!((r[j] - inter[j * 2 + 1]).abs() < 1.0e-7);
        j += 1;
    }

    let mut odd = vec![0.0_f32; 5];
    assert_eq!(
        dsp_inter.process_interleaved(&mut odd),
        Err(ShufflerError::InvalidBufferLength)
    );
    let mut short_r = vec![0.0_f32; 3];
    assert_eq!(
        dsp_planar.process_block(&mut odd, &mut short_r),
        Err(ShufflerError::InvalidBufferLength)
    );
}

#[test]
fn nan_inf_inputs_and_presets_remain_finite_and_stable() {
    let presets = [
        BlumleinShufflerConfig::default(),
        BlumleinShufflerConfig::blumlein_classic(44_100.0),
        BlumleinShufflerConfig::mastering_sub_focus(96_000.0),
        BlumleinShufflerConfig::transparent_unity(48_000.0),
    ];
    let mut p = 0;
    while p < presets.len() {
        let mut dsp = build_dsp(presets[p]);
        let (o1, o2) = dsp.process_sample(f32::NAN, f32::INFINITY);
        assert!(o1.is_finite());
        assert!(o2.is_finite());
        let (o3, o4) = dsp.process_sample(f32::NEG_INFINITY, 0.25);
        assert!(o3.is_finite());
        assert!(o4.is_finite());
        let mut k = 0;
        while k < 256 {
            let (a, b) = dsp.process_sample(0.1, -0.05);
            assert!(a.is_finite());
            assert!(b.is_finite());
            k += 1;
        }
        assert_eq!(dsp.telemetry().samples_processed, 258);
        p += 1;
    }
}

#[test]
fn update_config_dry_wet_and_reset_behave_deterministically() {
    let mut cfg = BlumleinShufflerConfig::default();
    cfg.dry_wet = 0.0;
    cfg.output_trim_db = 0.0;
    let mut dsp = build_dsp(cfg);

    let (ol, or) = dsp.process_sample(0.42, -0.31);
    assert!((ol - 0.42).abs() < 1.0e-6);
    assert!((or + 0.31).abs() < 1.0e-6);

    let mut next_cfg = cfg;
    next_cfg.dry_wet = 1.0;
    next_cfg.output_trim_db = -6.0;
    assert!(dsp.update_config(next_cfg).is_ok());
    assert_eq!(dsp.config().output_trim_db, -6.0);

    dsp.reset();
    let telem = dsp.telemetry();
    assert_eq!(telem.samples_processed, 0);
    assert_eq!(telem.peak_output_linear, 0.0);
    assert_eq!(telem.protection_width_scale, 1.0);
    assert!(!telem.protection_active);
}
