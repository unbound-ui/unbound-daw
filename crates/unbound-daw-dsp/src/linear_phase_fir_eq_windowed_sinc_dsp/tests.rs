use super::*;
use core::f64::consts::TAU;

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "数值断言失败：实际值 {actual}，期望值 {expected}，差值 {diff}，容差 {tol}"
    );
}

#[test]
fn test_window_functions_symmetry_and_endpoints() {
    let taps = 65usize;
    let center = (taps - 1) / 2;
    let windows = [
        WindowFunction::Hann,
        WindowFunction::Hamming,
        WindowFunction::BlackmanHarris,
        WindowFunction::Kaiser { beta: 0.0 },
        WindowFunction::Kaiser { beta: 6.5 },
    ];

    let mut w_idx = 0usize;
    while w_idx < windows.len() {
        let w = windows[w_idx];
        let center_res = evaluate_window_value(w, center, taps);
        assert!(center_res.is_ok());
        if let Ok(center_val) = center_res {
            assert_approx(center_val, 1.0, 1.0e-12);
        }

        let mut i = 0usize;
        while i < taps / 2 {
            let left = evaluate_window_value(w, i, taps);
            let right = evaluate_window_value(w, taps - 1 - i, taps);
            assert!(left.is_ok());
            assert!(right.is_ok());
            if let (Ok(lv), Ok(rv)) = (left, right) {
                assert_approx(lv, rv, 1.0e-12);
                assert!(lv >= -1.0e-12 && lv <= 1.0 + 1.0e-12);
            }
            i += 1;
        }
        w_idx += 1;
    }

    let hann_edge = evaluate_window_value(WindowFunction::Hann, 0, taps);
    assert!(hann_edge.is_ok());
    if let Ok(v) = hann_edge {
        assert_approx(v, 0.0, 1.0e-12);
    }

    let hamming_edge = evaluate_window_value(WindowFunction::Hamming, 0, taps);
    assert!(hamming_edge.is_ok());
    if let Ok(v) = hamming_edge {
        assert_approx(v, 0.08, 1.0e-12);
    }
}

#[test]
fn test_kaiser_parameter_estimation() {
    let beta_low = kaiser_beta_from_stopband_db(15.0);
    assert!(beta_low.is_ok());
    if let Ok(b) = beta_low {
        assert_approx(b, 0.0, 1.0e-12);
    }

    let beta_mid = kaiser_beta_from_stopband_db(40.0);
    assert!(beta_mid.is_ok());
    if let Ok(b) = beta_mid {
        assert!(b > 3.0 && b < 4.0);
    }

    let beta_high = kaiser_beta_from_stopband_db(80.0);
    assert!(beta_high.is_ok());
    if let Ok(b) = beta_high {
        assert_approx(b, 0.1102 * (80.0 - 8.7), 1.0e-10);
    }

    let taps_res = estimate_kaiser_taps(1_000.0, 48_000.0, 60.0);
    assert!(taps_res.is_ok());
    if let Ok(taps) = taps_res {
        assert!(taps % 2 == 1);
        assert!(taps >= min_taps() && taps <= max_taps());
        assert!(taps >= 151 && taps <= 199);
    }
}

#[test]
fn test_lowpass_and_highpass_spectral_inversion() {
    let sr = 48_000.0;
    let taps = 129usize;
    let cutoff = 4_000.0;

    let lp_res = FirKernel::design(FirKernelConfig::low_pass(
        sr,
        taps,
        cutoff,
        WindowFunction::BlackmanHarris,
    ));
    assert!(lp_res.is_ok());
    let Ok(lp) = lp_res else {
        return;
    };

    assert_eq!(lp.group_delay_samples(), 64);
    assert_approx(lp.group_delay_ms(), 64.0 * 1_000.0 / sr, 1.0e-12);
    assert_approx(lp.symmetry_max_error(), 0.0, 1.0e-15);
    assert_approx(lp.dc_gain(), 1.0, 1.0e-12);

    let pass_resp = lp.frequency_response(500.0);
    let stop_resp = lp.frequency_response(12_000.0);
    assert!(pass_resp.is_ok());
    assert!(stop_resp.is_ok());
    if let (Ok(p), Ok(s)) = (pass_resp, stop_resp) {
        assert_approx(p.magnitude, 1.0, 0.01);
        assert!(s.magnitude_db < -60.0);
    }

    let hp_res = FirKernel::design(FirKernelConfig::high_pass(
        sr,
        taps,
        cutoff,
        WindowFunction::BlackmanHarris,
    ));
    assert!(hp_res.is_ok());
    let Ok(hp) = hp_res else {
        return;
    };

    assert_approx(hp.symmetry_max_error(), 0.0, 1.0e-15);
    assert_approx(hp.dc_gain(), 0.0, 1.0e-12);
    assert_approx(hp.nyquist_gain(), 1.0, 1.0e-12);

    let hp_stop = hp.frequency_response(500.0);
    let hp_pass = hp.frequency_response(12_000.0);
    assert!(hp_stop.is_ok());
    assert!(hp_pass.is_ok());
    if let (Ok(s), Ok(p)) = (hp_stop, hp_pass) {
        assert!(s.magnitude_db < -60.0);
        assert_approx(p.magnitude, 1.0, 0.01);
    }

    let mut inverted_lp = lp;
    inverted_lp.spectral_invert();
    assert_approx(inverted_lp.dc_gain(), 0.0, 1.0e-12);
    assert_approx(inverted_lp.symmetry_max_error(), 0.0, 1.0e-15);
}

#[test]
fn test_bandpass_and_bandstop_complementary_response() {
    let sr = 48_000.0;
    let taps = 193usize;
    let low = 2_000.0;
    let high = 8_000.0;
    let win = WindowFunction::Kaiser { beta: 7.0 };

    let bp_res = FirKernel::design(FirKernelConfig::band_pass(sr, taps, low, high, win));
    let bs_res = FirKernel::design(FirKernelConfig::band_stop(sr, taps, low, high, win));
    assert!(bp_res.is_ok());
    assert!(bs_res.is_ok());
    let (Ok(bp), Ok(bs)) = (bp_res, bs_res) else {
        return;
    };

    assert_approx(bp.dc_gain(), 0.0, 1.0e-12);
    assert_approx(bs.dc_gain(), 1.0, 1.0e-12);
    assert_approx(bp.symmetry_max_error(), 0.0, 1.0e-15);
    assert_approx(bs.symmetry_max_error(), 0.0, 1.0e-15);

    if let (Ok(bp_low), Ok(bp_mid), Ok(bp_high)) = (
        bp.frequency_response(200.0),
        bp.frequency_response(5_000.0),
        bp.frequency_response(16_000.0),
    ) {
        assert!(bp_low.magnitude_db < -50.0);
        assert_approx(bp_mid.magnitude, 1.0, 0.02);
        assert!(bp_high.magnitude_db < -50.0);
    }

    if let (Ok(bs_low), Ok(bs_mid), Ok(bs_high)) = (
        bs.frequency_response(200.0),
        bs.frequency_response(5_000.0),
        bs.frequency_response(16_000.0),
    ) {
        assert_approx(bs_low.magnitude, 1.0, 0.02);
        assert!(bs_mid.magnitude_db < -50.0);
        assert_approx(bs_high.magnitude, 1.0, 0.02);
    }
}

#[test]
fn test_linear_phase_impulse_and_group_delay_alignment() {
    let sr = 48_000.0;
    let taps = 65usize;
    let delay = (taps - 1) / 2;
    let cfg = FirKernelConfig::low_pass(sr, taps, 6_000.0, WindowFunction::Hamming);
    let conv_res = LinearPhaseFirConvolver::from_config(cfg);
    assert!(conv_res.is_ok());
    let Ok(mut conv) = conv_res else {
        return;
    };

    let mut impulse_out = [0.0; 65];
    let mut n = 0usize;
    while n < taps {
        let x = if n == 0 { 1.0 } else { 0.0 };
        impulse_out[n] = conv.process_sample(x);
        n += 1;
    }

    let coeffs = conv.kernel().coefficients();
    n = 0;
    while n < taps {
        assert_approx(impulse_out[n], coeffs[n], 1.0e-12);
        n += 1;
    }

    let mut max_idx = 0usize;
    let mut max_val = -1.0;
    n = 0;
    while n < taps {
        if impulse_out[n].abs() > max_val {
            max_val = impulse_out[n].abs();
            max_idx = n;
        }
        n += 1;
    }
    assert_eq!(max_idx, delay);

    let comp_res = GroupDelayCompensator::new(delay);
    assert!(comp_res.is_ok());
    let Ok(mut comp) = comp_res else {
        return;
    };
    n = 0;
    while n < taps {
        let x = if n == 0 { 1.0 } else { 0.0 };
        let y = comp.process_sample(x);
        if n == delay {
            assert_approx(y, 1.0, 1.0e-12);
        } else {
            assert_approx(y, 0.0, 1.0e-12);
        }
        n += 1;
    }
}

#[test]
fn test_circular_convolution_steady_state_sine_phase_and_amplitude() {
    let sr = 48_000.0;
    let taps = 129usize;
    let delay = (taps - 1) / 2;
    let freq_hz = 1_000.0;
    let cfg = FirKernelConfig::low_pass(sr, taps, 5_000.0, WindowFunction::Hann);
    let conv_res = LinearPhaseFirConvolver::from_config(cfg);
    assert!(conv_res.is_ok());
    let Ok(mut conv) = conv_res else {
        return;
    };

    let mut max_err = 0.0;
    let mut n = 0usize;
    while n < 512 {
        let x = sin_approx_for_test(TAU * freq_hz * (n as f64) / sr);
        let y = conv.process_sample(x);
        if n >= taps + 16 {
            let expected = sin_approx_for_test(TAU * freq_hz * ((n - delay) as f64) / sr);
            let err = (y - expected).abs();
            if err > max_err {
                max_err = err;
            }
        }
        n += 1;
    }
    assert!(max_err < 0.01);
}

#[test]
fn test_multi_band_linear_phase_eq_and_dc_normalization() {
    let sr = 48_000.0;
    let taps = 161usize;
    let mut eq_cfg = LinearPhaseFirEqConfig::new(sr, taps, WindowFunction::Kaiser { beta: 6.0 });
    assert!(
        eq_cfg
            .add_band(FirEqBandConfig {
                enabled: true,
                shape: EqBandShape::LowShelf {
                    cutoff_hz: 1_000.0,
                    gain_db: 6.0,
                },
            })
            .is_ok()
    );
    assert!(
        eq_cfg
            .add_band(FirEqBandConfig {
                enabled: true,
                shape: EqBandShape::BandPeak {
                    low_cutoff_hz: 3_000.0,
                    high_cutoff_hz: 6_000.0,
                    gain_db: -6.0,
                },
            })
            .is_ok()
    );
    assert!(
        eq_cfg
            .add_band(FirEqBandConfig {
                enabled: true,
                shape: EqBandShape::HighShelf {
                    cutoff_hz: 10_000.0,
                    gain_db: 3.0,
                },
            })
            .is_ok()
    );

    let kernel_res = FirKernel::design_multi_band_eq(&eq_cfg);
    assert!(kernel_res.is_ok());
    let Ok(mut kernel) = kernel_res else {
        return;
    };

    assert_eq!(kernel.group_delay_samples(), 80);
    assert_approx(kernel.symmetry_max_error(), 0.0, 1.0e-15);

    if let (Ok(low), Ok(mid), Ok(high)) = (
        kernel.frequency_response(200.0),
        kernel.frequency_response(4_500.0),
        kernel.frequency_response(16_000.0),
    ) {
        assert!(low.magnitude_db > 5.0 && low.magnitude_db < 7.0);
        assert!(mid.magnitude_db < -5.0 && mid.magnitude_db > -7.0);
        assert!(high.magnitude_db > 2.0 && high.magnitude_db < 4.0);
    }

    let scale_res = kernel.normalize_dc_gain();
    assert!(scale_res.is_ok());
    assert_approx(kernel.dc_gain(), 1.0, 1.0e-12);
}

#[test]
fn test_stereo_bypass_alignment_and_non_finite_protection() {
    let sr = 48_000.0;
    let taps = 33usize;
    let delay = (taps - 1) / 2;
    let eq_res = StereoLinearPhaseFirEq::from_config(FirKernelConfig::low_pass(
        sr,
        taps,
        4_000.0,
        WindowFunction::Hann,
    ));
    assert!(eq_res.is_ok());
    let Ok(mut eq) = eq_res else {
        return;
    };

    eq.set_bypass(true);
    let mut n = 0usize;
    while n < 40 {
        let l_in = if n == 0 { 1.0 } else { 0.0 };
        let r_in = if n == 0 { -0.5 } else { 0.0 };
        let (l_out, r_out) = eq.process_stereo_sample(l_in, r_in);
        if n == delay {
            assert_approx(l_out, 1.0, 1.0e-12);
            assert_approx(r_out, -0.5, 1.0e-12);
        } else {
            assert_approx(l_out, 0.0, 1.0e-12);
            assert_approx(r_out, 0.0, 1.0e-12);
        }
        n += 1;
    }

    eq.reset();
    eq.set_bypass(false);
    assert!(eq.set_wet_mix(0.5).is_ok());
    let (l_nan, r_inf) = eq.process_stereo_sample(f64::NAN, f64::INFINITY);
    assert!(l_nan.is_finite());
    assert!(r_inf.is_finite());
    assert_approx(l_nan, 0.0, 1.0e-12);
    assert_approx(r_inf, 0.0, 1.0e-12);

    let left_in = [0.25, 0.5, -0.25, 0.0];
    let right_in = [-0.25, 0.0, 0.5, 0.25];
    let mut left_out = [0.0; 4];
    let mut right_out = [0.0; 4];
    assert!(
        eq.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out)
            .is_ok()
    );
    let mut bad_right = [0.0; 3];
    assert!(matches!(
        eq.process_stereo_block(&left_in, &right_in, &mut left_out, &mut bad_right),
        Err(FirEqError::BufferLengthMismatch {
            expected: 4,
            actual: 3
        })
    ));
}

#[test]
fn test_error_validation_and_chinese_messages() {
    let even_taps = FirKernel::design(FirKernelConfig::low_pass(
        48_000.0,
        64,
        2_000.0,
        WindowFunction::Hann,
    ));
    assert!(matches!(
        even_taps,
        Err(FirEqError::InvalidTapCount { taps: 64 })
    ));

    let bad_sr = FirKernel::design(FirKernelConfig::low_pass(
        1_000.0,
        33,
        400.0,
        WindowFunction::Hann,
    ));
    assert!(matches!(bad_sr, Err(FirEqError::InvalidSampleRate { .. })));

    let bad_cutoff = FirKernel::design(FirKernelConfig::low_pass(
        48_000.0,
        33,
        24_000.0,
        WindowFunction::Hann,
    ));
    assert!(matches!(
        bad_cutoff,
        Err(FirEqError::InvalidCutoffFrequency { .. })
    ));

    let bad_band = FirKernel::design(FirKernelConfig::band_pass(
        48_000.0,
        33,
        5_000.0,
        3_000.0,
        WindowFunction::Hann,
    ));
    assert!(matches!(bad_band, Err(FirEqError::InvalidBandRange { .. })));

    let bad_beta = FirKernel::design(FirKernelConfig::low_pass(
        48_000.0,
        33,
        2_000.0,
        WindowFunction::Kaiser { beta: -1.0 },
    ));
    assert!(matches!(
        bad_beta,
        Err(FirEqError::InvalidKaiserBeta { .. })
    ));

    let bad_delay = GroupDelayCompensator::new(max_group_delay_samples() + 1);
    assert!(matches!(
        bad_delay,
        Err(FirEqError::InvalidGroupDelay { .. })
    ));

    let hp_dc_norm = FirKernel::design(FirKernelConfig {
        sample_rate_hz: 48_000.0,
        taps: 33,
        topology: FilterTopology::HighPass { cutoff_hz: 2_000.0 },
        window: WindowFunction::Hann,
        normalization: NormalizationMode::UnityDcGain,
        output_gain_db: 0.0,
    });
    assert!(matches!(hp_dc_norm, Err(FirEqError::ZeroReferenceGain)));

    assert!(compute_group_delay_samples(64).is_err());
    assert_eq!(compute_group_delay_samples(65), Ok(32));

    let empty_eq = LinearPhaseFirEqConfig::new(48_000.0, 65, WindowFunction::Hann);
    assert!(matches!(
        FirKernel::design_multi_band_eq(&empty_eq),
        Err(FirEqError::InvalidBandCount { band_count: 0 })
    ));

    let mut formatter_buf = FixedDisplayBuffer::new();
    if let Err(err) = even_taps {
        assert!(core::fmt::write(&mut formatter_buf, format_args!("{err}")).is_ok());
        assert!(formatter_buf.as_str().contains("滤波器抽头数无效"));
    }
}

struct FixedDisplayBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedDisplayBuffer {
    fn new() -> Self {
        Self {
            bytes: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl core::fmt::Write for FixedDisplayBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let copy_len = if src.len() < avail { src.len() } else { avail };
        let mut i = 0usize;
        while i < copy_len {
            self.bytes[self.len + i] = src[i];
            i += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

fn sin_approx_for_test(x: f64) -> f64 {
    let mut r = x % TAU;
    if r > core::f64::consts::PI {
        r -= TAU;
    } else if r < -core::f64::consts::PI {
        r += TAU;
    }
    let reduced = if r > core::f64::consts::FRAC_PI_2 {
        core::f64::consts::PI - r
    } else if r < -core::f64::consts::FRAC_PI_2 {
        -core::f64::consts::PI - r
    } else {
        r
    };
    let x2 = reduced * reduced;
    let mut term = reduced;
    let mut sum = reduced;
    let mut k = 1usize;
    while k <= 12 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term = -term * x2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}
