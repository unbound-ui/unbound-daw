use super::{
    BandParams, BiquadCoeffs, EqBankError, FilterKind, ParametricBellBiquadEqBank, TAU, abs_f64,
    sin_cos_f64,
};

fn assert_near(actual: f64, expected: f64, tol: f64) {
    let diff = abs_f64(actual - expected);
    assert!(
        diff <= tol,
        "数值偏差超出容限: 实际={actual}, 期望={expected}, 偏差={diff}, 容限={tol}"
    );
}

fn measure_steady_sine_gain_db(bank: &mut ParametricBellBiquadEqBank, freq_hz: f64) -> f64 {
    let sr = bank.sample_rate_hz();
    let total = 8192;
    let skip = 4096;
    let mut peak = 0.0;
    let mut i = 0;
    while i < total {
        let (s, _) = sin_cos_f64(TAU * freq_hz * (i as f64) / sr);
        let y = bank.process_sample(s);
        if i >= skip {
            let ay = abs_f64(y);
            if ay > peak {
                peak = ay;
            }
        }
        i += 1;
    }
    super::lin_to_db(peak)
}

#[test]
fn init_and_validation_errors_are_chinese() {
    assert_eq!(
        ParametricBellBiquadEqBank::new(4_000.0).err(),
        Some(EqBankError::InvalidSampleRate)
    );
    assert_eq!(
        EqBankError::InvalidSampleRate.message(),
        "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。"
    );

    let bank_res = ParametricBellBiquadEqBank::new(48_000.0);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        assert_eq!(bank.band_count(), 8);
        assert_eq!(
            bank.set_band_bypass(8, true).err(),
            Some(EqBankError::InvalidBandIndex)
        );
        assert_eq!(
            bank.set_band_params(2, BandParams::new(FilterKind::Bell, -5.0, 1.0, 3.0))
                .err(),
            Some(EqBankError::InvalidFrequency)
        );
        assert_eq!(
            bank.set_band_params(2, BandParams::new(FilterKind::Bell, 1_000.0, 0.05, 3.0))
                .err(),
            Some(EqBankError::InvalidQ)
        );
        assert_eq!(
            bank.set_band_params(2, BandParams::new(FilterKind::Bell, 1_000.0, 1.0, 30.0))
                .err(),
            Some(EqBankError::InvalidGainDb)
        );
        assert_eq!(
            bank.set_smoothing_ms(600.0).err(),
            Some(EqBankError::InvalidSmoothingMs)
        );
    }
}

#[test]
fn bell_response_matches_target_gain_and_sine_measurement() {
    let bank_res = ParametricBellBiquadEqBank::new(48_000.0);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        let mut p = BandParams::new(FilterKind::Bell, 1_000.0, 1.2, 6.0);
        p.proportional_q = false;
        assert!(bank.snap_band_params(2, p).is_ok());

        let resp_res = bank.eval_band_response(2, 1_000.0);
        assert!(resp_res.is_ok());
        if let Ok(resp) = resp_res {
            assert_near(resp.magnitude_db, 6.0, 0.15);
        }

        let measured_db = measure_steady_sine_gain_db(&mut bank, 1_000.0);
        assert_near(measured_db, 6.0, 0.25);

        let far_res = bank.eval_band_response(2, 100.0);
        assert!(far_res.is_ok());
        if let Ok(resp) = far_res {
            assert!(abs_f64(resp.magnitude_db) < 0.25);
        }
    }
}

#[test]
fn shelf_cut_and_notch_behave_as_expected() {
    let bank_res = ParametricBellBiquadEqBank::new(48_000.0);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        let low_cut = BandParams::new(FilterKind::LowCut, 200.0, 0.707, 0.0);
        assert!(bank.snap_band_params(0, low_cut).is_ok());
        if let Ok(r_low) = bank.eval_band_response(0, 40.0) {
            assert!(r_low.magnitude_db < -20.0);
        }
        if let Ok(r_pass) = bank.eval_band_response(0, 2_000.0) {
            assert!(abs_f64(r_pass.magnitude_db) < 0.2);
        }

        let low_shelf = BandParams::new(FilterKind::LowShelf, 150.0, 0.707, 6.0);
        assert!(bank.snap_band_params(1, low_shelf).is_ok());
        if let Ok(r_shelf) = bank.eval_band_response(1, 30.0) {
            assert_near(r_shelf.magnitude_db, 6.0, 0.3);
        }

        let notch = BandParams::new(FilterKind::Notch, 1_000.0, 8.0, 0.0);
        assert!(bank.snap_band_params(3, notch).is_ok());
        if let Ok(r_notch) = bank.eval_band_response(3, 1_000.0) {
            assert!(r_notch.magnitude_db < -40.0);
        }

        let high_shelf = BandParams::new(FilterKind::HighShelf, 6_000.0, 0.707, -6.0);
        assert!(bank.snap_band_params(6, high_shelf).is_ok());
        if let Ok(r_hs) = bank.eval_band_response(6, 18_000.0) {
            assert_near(r_hs.magnitude_db, -6.0, 0.35);
        }

        let high_cut = BandParams::new(FilterKind::HighCut, 4_000.0, 0.707, 0.0);
        assert!(bank.snap_band_params(7, high_cut).is_ok());
        if let Ok(r_hc) = bank.eval_band_response(7, 16_000.0) {
            assert!(r_hc.magnitude_db < -20.0);
        }
    }
}

#[test]
fn q_compensation_and_nyquist_clamp_stay_stable() {
    let bank_res = ParametricBellBiquadEqBank::new(48_000.0);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        let mut p_high = BandParams::new(FilterKind::Bell, 30_000.0, 10.0, 18.0);
        p_high.proportional_q = true;
        assert!(bank.snap_band_params(5, p_high).is_ok());

        if let Ok(tel) = bank.band_telemetry(5) {
            assert!(tel.clamped_freq_hz <= 48_000.0 * 0.495 + 1.0e-6);
            assert!(tel.active_coeffs.is_stable());
            assert!(tel.max_pole_radius < 1.0);
            assert!(tel.effective_q < 10.0);
        }
    }
}

#[test]
fn unstable_coefficients_are_clamped_into_unit_circle() {
    let bad = BiquadCoeffs {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: -2.5,
        a2: 1.4,
    };
    assert!(!bad.is_stable());
    let clamped = bad.clamp_stable();
    assert!(clamped.is_stable());
    assert!(clamped.max_pole_radius() < 1.0);

    let nan_coeffs = BiquadCoeffs {
        b0: f64::NAN,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };
    assert!(!nan_coeffs.is_stable());
    assert_eq!(nan_coeffs.clamp_stable(), BiquadCoeffs::identity());
}

#[test]
fn per_sample_smoothing_prevents_instant_jump_and_converges() {
    let bank_res = ParametricBellBiquadEqBank::new(48_000.0);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        assert!(bank.set_smoothing_ms(20.0).is_ok());
        let p = BandParams::new(FilterKind::Bell, 1_000.0, 1.0, 12.0);
        assert!(bank.set_band_params(2, p).is_ok());

        if let Ok(tel_before) = bank.band_telemetry(2) {
            assert!(tel_before.smoothing_remaining);
            assert_near(tel_before.active_coeffs.b0, 1.0, 1.0e-9);
        }

        let _ = bank.process_sample(0.5);
        if let Ok(tel_mid) = bank.band_telemetry(2) {
            assert!(tel_mid.smoothing_remaining);
            assert!(tel_mid.active_coeffs.b0 > 1.0);
            assert!(tel_mid.active_coeffs.is_stable());
        }

        let mut buf = [0.0_f64; 24_576];
        bank.process_mono_block(&mut buf);
        if let Ok(tel_after) = bank.band_telemetry(2) {
            assert!(!tel_after.smoothing_remaining);
            assert!(tel_after.active_coeffs.is_stable());
        }
    }
}

#[test]
fn bypass_reset_stereo_and_non_finite_guard() {
    let bank_res = ParametricBellBiquadEqBank::new(48_000.0);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        assert!(
            bank.snap_band_params(2, BandParams::new(FilterKind::Bell, 1_000.0, 1.0, 9.0))
                .is_ok()
        );
        assert!(bank.set_output_gain_db(3.0).is_ok());

        bank.set_global_bypass(true);
        assert!(bank.is_global_bypass());
        assert_near(bank.process_sample(0.42), 0.42, 1.0e-12);
        assert_near(bank.process_sample(f64::NAN), 0.0, 1.0e-12);

        bank.set_global_bypass(false);
        let (l1, r1) = bank.process_stereo_sample(0.5, -0.5);
        assert_near(l1, -r1, 1.0e-12);
        assert!(l1.is_finite());

        let _ = bank.process_sample(f64::INFINITY);
        assert!(bank.stats().non_finite_resets >= 1);

        bank.reset();
        assert_eq!(bank.stats().processed_samples, 0);
        assert_eq!(bank.stats().non_finite_resets, 0);

        let (l2, r2) = bank.process_stereo_sample(0.5, -0.5);
        assert_near(l2, l1, 1.0e-12);
        assert_near(r2, r1, 1.0e-12);

        assert!(bank.set_band_bypass(2, true).is_ok());
        assert!(bank.set_output_gain_db(0.0).is_ok());
        if let Ok(resp) = bank.eval_response(1_000.0) {
            assert_near(resp.magnitude_db, 0.0, 1.0e-9);
        }
    }
}
