use super::*;

const TEST_SR: f64 = 48_000.0;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

#[test]
fn constants_and_bounds_are_consistent() {
    assert_eq!(min_taps(), 5);
    assert_eq!(max_taps(), 513);
    assert!(max_taps() > min_taps());
    assert_eq!(max_bands(), 8);
    assert_eq!(max_channels(), 2);
    assert!(min_sample_rate() < max_sample_rate());
    assert!(max_kaiser_beta() >= 12.0);
}

#[test]
fn math_helpers_accuracy() {
    assert!(approx_eq(sin_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sin_f64(HALF_PI), 1.0, 1.0e-12));
    assert!(approx_eq(sin_f64(PI), 0.0, 1.0e-12));
    assert!(approx_eq(cos_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(cos_f64(HALF_PI), 0.0, 1.0e-12));
    assert!(approx_eq(cos_f64(PI), -1.0, 1.0e-12));
    assert!(approx_eq(sinc_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(sinc_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(sinc_f64(0.5), 2.0 / PI, 1.0e-12));
    assert!(approx_eq(sqrt_f64(9.0), 3.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-12));
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_f64(exp_f64(2.5)), 2.5, 1.0e-10));
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1.0e-10));
    assert!(approx_eq(linear_to_db(10.0), 20.0, 1.0e-9));
    assert!(approx_eq(atan2_f64(1.0, 1.0), QUARTER_PI, 1.0e-10));
}

#[test]
fn bessel_i0_reference_values() {
    assert!(approx_eq(bessel_i0_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(bessel_i0_f64(1.0), 1.266065877752, 1.0e-9));
    assert!(approx_eq(bessel_i0_f64(2.0), 2.279585302336, 1.0e-9));
    assert!(approx_eq(bessel_i0_f64(5.0), 27.239871823604, 1.0e-8));
    assert!(approx_eq(bessel_i0_f64(-5.0), 27.239871823604, 1.0e-8));
    assert!(approx_eq(bessel_i0_ratio_f64(8.0, 8.0), 1.0, 1.0e-12));
    assert!(approx_eq(
        bessel_i0_ratio_f64(0.0, 8.0),
        1.0 / bessel_i0_f64(8.0),
        1.0e-10
    ));
    let large_ratio = bessel_i0_ratio_f64(10.0, 12.0);
    assert!(large_ratio > 0.0 && large_ratio < 1.0 && large_ratio.is_finite());
}

#[test]
fn kaiser_beta_and_tap_estimation() {
    let beta_low = estimate_kaiser_beta(20.0);
    assert!(beta_low.is_ok());
    if let Ok(b) = beta_low {
        assert_eq!(b, 0.0);
    }
    let beta_mid = estimate_kaiser_beta(40.0);
    assert!(beta_mid.is_ok());
    if let Ok(b) = beta_mid {
        assert!(b > 3.0 && b < 4.0);
    }
    let beta_hi = estimate_kaiser_beta(80.0);
    assert!(beta_hi.is_ok());
    if let Ok(b) = beta_hi {
        assert!(approx_eq(b, 0.1102 * (80.0 - 8.7), 1.0e-9));
    }
    assert!(estimate_kaiser_beta(5.0).is_err());
    assert!(estimate_kaiser_beta(200.0).is_err());
    assert!(estimate_kaiser_beta(f64::NAN).is_err());
    let taps = estimate_tap_count(TEST_SR, 1000.0, 80.0);
    assert!(taps.is_ok());
    if let Ok(t) = taps {
        assert!(t >= min_taps() && t <= max_taps());
        assert!(!t.is_multiple_of(2));
    }
    assert!(estimate_tap_count(TEST_SR, 0.0, 80.0).is_err());
    assert!(estimate_tap_count(TEST_SR, 30_000.0, 80.0).is_err());
}

#[test]
fn kaiser_window_symmetry_and_metrics() {
    let win_res = KaiserWindowBuffer::from_attenuation(129, 80.0);
    assert!(win_res.is_ok());
    let Ok(win) = win_res else {
        return;
    };
    assert_eq!(win.tap_count(), 129);
    assert!(approx_eq(win.sample_at(64), 1.0, 1.0e-12));
    assert!(win.sample_at(0) < win.sample_at(32));
    assert!(win.sample_at(32) < win.sample_at(64));
    let m = win.metrics();
    assert_eq!(m.center_index, 64);
    assert!(m.symmetry_error < 1.0e-14);
    assert!(m.coherent_gain > 0.0 && m.coherent_gain < 1.0);
    assert!(m.noise_bandwidth_bins > 1.0);
    assert!(m.estimated_sidelobe_db < -70.0);
    assert_ne!(m.checksum, 0);
}

#[test]
fn all_window_kinds_are_symmetric() {
    let kinds = [
        WindowKind::Kaiser,
        WindowKind::Hann,
        WindowKind::BlackmanHarris,
        WindowKind::Hamming,
        WindowKind::Rectangular,
    ];
    let mut i = 0usize;
    while i < kinds.len() {
        let kind = kinds[i];
        assert!(!kind.label_zh().is_empty());
        let res = KaiserWindowBuffer::build(kind, 65, 5.0);
        assert!(res.is_ok());
        if let Ok(buf) = res {
            let m = buf.metrics();
            assert!(m.symmetry_error < 1.0e-12);
        }
        i += 1;
    }
}

#[test]
fn delta_kernel_has_unit_response_and_exact_delay() {
    let k_res = FirKernel::design_delta(TEST_SR, 129);
    assert!(k_res.is_ok());
    let Ok(kernel) = k_res else {
        return;
    };
    assert!(kernel.is_initialized());
    assert!(approx_eq(kernel.magnitude_at_freq(100.0), 1.0, 1.0e-12));
    assert!(approx_eq(kernel.magnitude_at_freq(1_000.0), 1.0, 1.0e-12));
    assert!(approx_eq(kernel.magnitude_at_freq(12_000.0), 1.0, 1.0e-12));
    let m = kernel.metrics();
    assert!(approx_eq(m.dc_gain, 1.0, 1.0e-12));
    assert!(approx_eq(m.symmetry_error, 0.0, 1.0e-15));
    let gd_res = kernel.group_delay_report();
    assert!(gd_res.is_ok());
    if let Ok(gd) = gd_res {
        assert_eq!(gd.delay_samples_int, 64);
        assert!(approx_eq(gd.delay_samples_exact, 64.0, 1.0e-12));
        assert!(!gd.is_half_sample_delay);
        assert!(approx_eq(gd.delay_ms, 64.0 * 1000.0 / TEST_SR, 1.0e-9));
        assert_eq!(gd.latency_compensation_samples, 64);
    }
}

#[test]
fn lowpass_and_highpass_kernel_attenuation() {
    let lp_spec = EqBandSpec::low_pass(3_000.0);
    let lp_res = FirKernel::design_single_band(TEST_SR, 129, WindowKind::Kaiser, 7.5, &lp_spec);
    assert!(lp_res.is_ok());
    if let Ok(lp) = lp_res {
        assert!(lp.metrics().symmetry_error < 1.0e-14);
        let pass_db = lp.magnitude_db_at_freq(500.0);
        let stop_db = lp.magnitude_db_at_freq(12_000.0);
        assert!(abs_f64(pass_db) < 0.5);
        assert!(stop_db < -50.0);
    }

    let hp_spec = EqBandSpec::high_pass(3_000.0);
    let hp_res = FirKernel::design_single_band(TEST_SR, 129, WindowKind::Kaiser, 7.5, &hp_spec);
    assert!(hp_res.is_ok());
    if let Ok(hp) = hp_res {
        assert!(hp.metrics().symmetry_error < 1.0e-14);
        let stop_db = hp.magnitude_db_at_freq(300.0);
        let pass_db = hp.magnitude_db_at_freq(12_000.0);
        assert!(stop_db < -40.0);
        assert!(abs_f64(pass_db) < 0.5);
    }
}

#[test]
fn bandpass_and_bandstop_kernels() {
    let bp_spec = EqBandSpec::band_pass(1_500.0, 5_000.0);
    let bp_res = FirKernel::design_single_band(TEST_SR, 257, WindowKind::Kaiser, 8.0, &bp_spec);
    assert!(bp_res.is_ok());
    if let Ok(bp) = bp_res {
        assert!(bp.magnitude_db_at_freq(3_000.0) > -1.0);
        assert!(bp.magnitude_db_at_freq(200.0) < -40.0);
        assert!(bp.magnitude_db_at_freq(18_000.0) < -40.0);
    }

    let bs_spec = EqBandSpec::band_stop(2_000.0, 6_000.0);
    let bs_res = FirKernel::design_single_band(TEST_SR, 257, WindowKind::Kaiser, 8.0, &bs_spec);
    assert!(bs_res.is_ok());
    if let Ok(bs) = bs_res {
        assert!(abs_f64(bs.magnitude_db_at_freq(300.0)) < 0.5);
        assert!(bs.magnitude_db_at_freq(3_800.0) < -40.0);
        assert!(abs_f64(bs.magnitude_db_at_freq(16_000.0)) < 0.5);
    }
}

#[test]
fn multiband_parametric_eq_kernel_design() {
    let cfg_res = EqBandDesignConfig::from_preset(TEST_SR, QualityPreset::Mastering257);
    assert!(cfg_res.is_ok());
    let Ok(mut cfg) = cfg_res else {
        return;
    };
    assert!(
        cfg.set_band(0, EqBandSpec::low_shelf(120.0, 3.0, 0.8))
            .is_ok()
    );
    assert!(
        cfg.set_band(1, EqBandSpec::peaking(1_000.0, -4.0, 2.0))
            .is_ok()
    );
    assert!(
        cfg.set_band(2, EqBandSpec::high_shelf(10_000.0, 2.5, 0.8))
            .is_ok()
    );
    let k_res = FirKernel::design_from_config(&cfg);
    assert!(k_res.is_ok());
    if let Ok(kernel) = k_res {
        assert!(kernel.metrics().symmetry_error < 1.0e-13);
        assert!(kernel.magnitude_db_at_freq(60.0) > 1.5);
        assert!(kernel.magnitude_db_at_freq(1_000.0) < -2.0);
        assert!(kernel.magnitude_db_at_freq(16_000.0) > 1.0);
    }
}

#[test]
fn impulse_response_matches_kernel_coefficients() {
    let mut cfg = match EqBandDesignConfig::default_flat(TEST_SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.tap_count = 65;
    assert!(cfg.set_band(0, EqBandSpec::low_pass(4_000.0)).is_ok());
    let kernel = match FirKernel::design_from_config(&cfg) {
        Ok(k) => k,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dsp = match LinearPhaseFirEqDsp::from_config(&cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0usize;
    while i < 65 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let out = dsp.process_mono_sample(inp);
        assert!(approx_eq(out, kernel.coeff_at(i), 1.0e-12));
        i += 1;
    }
}

#[test]
fn stereo_processing_and_nan_sanitization() {
    let mut dsp = match LinearPhaseFirEqDsp::new(TEST_SR, 33) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let in_l = [0.0, 0.5, f64::NAN, -0.5, 0.25, f64::INFINITY, 0.0, 0.0];
    let in_r = [0.1, -0.2, 0.3, -0.4, 0.5, -0.6, 0.7, -0.8];
    let mut out_l = [0.0; 8];
    let mut out_r = [0.0; 8];
    assert!(
        dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    let mut i = 0usize;
    while i < 8 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
        i += 1;
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 8);
    assert!(tel.nan_sanitized_count >= 2);
}

#[test]
fn dual_kernel_crossfade_switching() {
    let mut dsp = match LinearPhaseFirEqDsp::new(TEST_SR, 65) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(dsp.set_crossfade_samples(16).is_ok());
    let lp_spec = EqBandSpec::low_pass(2_500.0);
    let lp_kernel =
        match FirKernel::design_single_band(TEST_SR, 65, WindowKind::Kaiser, 6.0, &lp_spec) {
            Ok(k) => k,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert!(dsp.schedule_kernel_crossfade(lp_kernel).is_ok());
    assert_eq!(dsp.telemetry().active_slot, 1);
    assert!(dsp.telemetry().crossfade_progress < 0.01);
    let mut i = 0usize;
    while i < 16 {
        let out = dsp.process_mono_sample(0.25);
        assert!(out.is_finite());
        i += 1;
    }
    assert!(approx_eq(dsp.telemetry().crossfade_progress, 1.0, 1.0e-12));
}

#[test]
fn pre_ringing_hybrid_and_adaptive_modes() {
    let mut dsp = match LinearPhaseFirEqDsp::new(TEST_SR, 129) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hp_spec = EqBandSpec::high_pass(120.0);
    let hp_kernel =
        match FirKernel::design_single_band(TEST_SR, 129, WindowKind::Kaiser, 7.0, &hp_spec) {
            Ok(k) => k,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert!(dsp.apply_kernel_immediate(hp_kernel).is_ok());
    let mut cfg = PreRingingControlConfig::default_linear();
    cfg.mode = PhaseBlendMode::HybridLowFreqMinPhase;
    cfg.crossover_hz = 180.0;
    cfg.blend_ratio = 0.65;
    assert!(dsp.set_pre_ringing_control(cfg).is_ok());
    let mut i = 0usize;
    while i < 256 {
        let sample = if i == 100 { 0.9 } else { 0.0 };
        let out = dsp.process_mono_sample(sample);
        assert!(out.is_finite());
        i += 1;
    }
    let tel = dsp.telemetry();
    assert!(approx_eq(tel.pre_ringing_blend, 0.65, 1.0e-12));

    cfg.mode = PhaseBlendMode::AdaptiveTransientBlend;
    assert!(dsp.set_pre_ringing_control(cfg).is_ok());
    let out_t = dsp.process_mono_sample(0.95);
    assert!(out_t.is_finite());
    assert!(dsp.telemetry().transient_activity >= 0.0);
}

#[test]
fn bypass_and_gain_and_wet_mix() {
    let mut dsp = match LinearPhaseFirEqDsp::new(TEST_SR, 33) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    dsp.set_bypass(true);
    let mut i = 0usize;
    while i < 16 {
        let _ = dsp.process_mono_sample(0.0);
        i += 1;
    }
    let impulse_out = dsp.process_mono_sample(0.8);
    assert!(approx_eq(impulse_out, 0.0, 1.0e-12));
    let mut j = 0usize;
    while j < 15 {
        let _ = dsp.process_mono_sample(0.0);
        j += 1;
    }
    let delayed = dsp.process_mono_sample(0.0);
    assert!(approx_eq(delayed, 0.8, 1.0e-12));
    dsp.set_bypass(false);
    assert!(dsp.set_output_gain_db(6.0).is_ok());
    assert!(dsp.set_wet_mix(0.5).is_ok());
    assert!(dsp.set_wet_mix(1.5).is_err());
    assert!(dsp.set_output_gain_db(40.0).is_err());
}

#[test]
fn preset_builders_and_checksum_determinism() {
    let sub_a = build_mastering_sub_control_config(TEST_SR);
    let sub_b = build_mastering_sub_control_config(TEST_SR);
    assert!(sub_a.is_ok() && sub_b.is_ok());
    if let (Ok(ca), Ok(cb)) = (sub_a, sub_b) {
        let ka = FirKernel::design_from_config(&ca);
        let kb = FirKernel::design_from_config(&cb);
        assert!(ka.is_ok() && kb.is_ok());
        if let (Ok(a), Ok(b)) = (ka, kb) {
            assert_eq!(a.checksum_u64(), b.checksum_u64());
        }
    }
    let voc = build_vocal_clean_config(TEST_SR);
    assert!(voc.is_ok());
    if let Ok(cv) = voc {
        assert!(FirKernel::design_from_config(&cv).is_ok());
    }
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        FirEqError::InvalidSampleRate,
        FirEqError::InvalidTapCount,
        FirEqError::TapCountMustBeOdd,
        FirEqError::InvalidFrequency,
        FirEqError::FrequencyAboveNyquist,
        FirEqError::InvalidGainDb,
        FirEqError::InvalidQ,
        FirEqError::InvalidKaiserBeta,
        FirEqError::InvalidAttenuationDb,
        FirEqError::InvalidTransitionWidth,
        FirEqError::InvalidBandIndex,
        FirEqError::InvalidBandCount,
        FirEqError::InvalidBlendRatio,
        FirEqError::InvalidCrossoverFrequency,
        FirEqError::InvalidSlopeOrder,
        FirEqError::InvalidChannelCount,
        FirEqError::InvalidBufferSize,
        FirEqError::InvalidCrossfadeSamples,
        FirEqError::NonFiniteParameter,
        FirEqError::InvalidTimeConstant,
        FirEqError::UninitializedKernel,
    ];
    let mut i = 0usize;
    while i < errs.len() {
        let msg = errs[i].message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        i += 1;
    }
}

#[test]
fn validation_rejects_invalid_inputs() {
    assert!(FirKernel::design_delta(1_000.0, 65).is_err());
    assert!(FirKernel::design_delta(TEST_SR, 64).is_err());
    assert!(FirKernel::design_delta(TEST_SR, 3).is_err());
    assert!(FirKernel::design_delta(TEST_SR, 515).is_err());
    assert!(GroupDelayReport::compute(64, TEST_SR).is_ok());
    if let Ok(gd_even) = GroupDelayReport::compute(64, TEST_SR) {
        assert!(gd_even.is_half_sample_delay);
        assert!(approx_eq(gd_even.delay_samples_exact, 31.5, 1.0e-12));
    }
    let bad_bp = EqBandSpec::band_pass(4_000.0, 2_000.0);
    assert!(bad_bp.validate(TEST_SR).is_err());
    let mut bad_dsp = match LinearPhaseFirEqDsp::new(TEST_SR, 33) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        bad_dsp
            .apply_kernel_immediate(FirKernel::uninitialized())
            .is_err()
    );
    let mut out = [0.0; 4];
    assert!(bad_dsp.process_mono_block(&[1.0, 2.0], &mut out).is_err());
    assert!(bad_dsp.process_mono_block(&[], &mut []).is_err());
}
