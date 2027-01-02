use super::{
    CytomicSvf, CytomicSvfError, CytomicSvfStereo, SvfCoefficients, SvfMode, SvfParams,
    SvfSmoother, exp_approx_f64, pow10_approx_f64, sqrt_approx_f64, tan_approx_f64,
};
use core::f64::consts::{FRAC_PI_4, PI, TAU};

fn sin_approx_f64(theta: f64) -> f64 {
    let mut x = theta % TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    if x > PI * 0.5 {
        x = PI - x;
    } else if x < -PI * 0.5 {
        x = -PI - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 7 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn measure_steady_state_gain(filter: &mut CytomicSvf, freq_hz: f64) -> f64 {
    filter.reset();
    let sr = filter.sample_rate_hz();
    let warmup = 4_000;
    let measure = 2_000;
    let mut sum_sq_in = 0.0;
    let mut sum_sq_out = 0.0;
    let total = warmup + measure;
    let mut i = 0;
    while i < total {
        let sample = 0.5 * sin_approx_f64(TAU * freq_hz * (i as f64) / sr);
        let out = filter.process_sample_f64(sample);
        if i >= warmup {
            sum_sq_in += sample * sample;
            sum_sq_out += out * out;
        }
        i += 1;
    }
    sqrt_approx_f64(sum_sq_out / sum_sq_in)
}

#[test]
fn pure_core_math_approximations_are_accurate() {
    let t_quarter = tan_approx_f64(FRAC_PI_4);
    assert!((t_quarter - 1.0).abs() < 1.0e-9);

    let t_third = tan_approx_f64(PI / 3.0);
    let sqrt3 = sqrt_approx_f64(3.0);
    assert!((t_third - sqrt3).abs() < 1.0e-8);

    assert!((pow10_approx_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((pow10_approx_f64(1.0) - 10.0).abs() < 1.0e-10);
    assert!((pow10_approx_f64(-1.0) - 0.1).abs() < 1.0e-12);
    assert!((pow10_approx_f64(0.5) - sqrt_approx_f64(10.0)).abs() < 1.0e-10);

    assert!((exp_approx_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((sqrt_approx_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
}

#[test]
fn all_nine_modes_match_analytical_response() {
    let sr = 48_000.0;
    let modes = [
        SvfMode::LowPass,
        SvfMode::HighPass,
        SvfMode::BandPass,
        SvfMode::Notch,
        SvfMode::Peak,
        SvfMode::Bell,
        SvfMode::LowShelf,
        SvfMode::HighShelf,
        SvfMode::Allpass,
    ];
    for mode in modes {
        let params = SvfParams::new(mode, 1_000.0, 1.2, 6.0);
        assert!(params.is_ok());
        if let Ok(p) = params {
            let created = CytomicSvf::new(sr, p);
            assert!(created.is_ok());
            if let Ok(mut svf) = created {
                assert!(svf.coefficients().is_finite());
                let test_freq = 1_000.0;
                let measured = measure_steady_state_gain(&mut svf, test_freq);
                let expected = svf.coefficients().magnitude_response_at(sr, test_freq);
                let diff = (measured - expected).abs();
                assert!(diff < 0.05);
            }
        }
    }
}

#[test]
fn lowpass_and_highpass_attenuate_expected_bands() {
    let sr = 48_000.0;
    if let (Ok(lp_params), Ok(hp_params)) = (
        SvfParams::low_pass(500.0, 0.707_106_78),
        SvfParams::high_pass(2_000.0, 0.707_106_78),
    ) && let (Ok(mut lp), Ok(mut hp)) = (
        CytomicSvf::new(sr, lp_params),
        CytomicSvf::new(sr, hp_params),
    ) {
        let lp_low = lp.coefficients().magnitude_response_at(sr, 50.0);
        let lp_high = lp.coefficients().magnitude_response_at(sr, 10_000.0);
        assert!(lp_low > 0.99);
        assert!(lp_high < 0.01);

        let hp_low = hp.coefficients().magnitude_response_at(sr, 50.0);
        let hp_high = hp.coefficients().magnitude_response_at(sr, 12_000.0);
        assert!(hp_low < 0.01);
        assert!(hp_high > 0.99);

        assert!(measure_steady_state_gain(&mut lp, 50.0) > 0.95);
        assert!(measure_steady_state_gain(&mut hp, 12_000.0) > 0.95);
    } else {
        assert!(false);
    }
}

#[test]
fn bandpass_notch_peak_and_allpass_behave_accurately() {
    let sr = 48_000.0;
    let fc = 1_500.0;
    let q = 4.0;
    if let (Ok(bp_c), Ok(nt_c), Ok(pk_c), Ok(ap_c)) = (
        SvfCoefficients::compute(sr, SvfParams::band_pass(fc, q).unwrap_or_default()),
        SvfCoefficients::compute(sr, SvfParams::notch(fc, q).unwrap_or_default()),
        SvfCoefficients::compute(sr, SvfParams::peak(fc, q).unwrap_or_default()),
        SvfCoefficients::compute(sr, SvfParams::allpass(fc, q).unwrap_or_default()),
    ) {
        assert!((bp_c.magnitude_response_at(sr, fc) - 1.0).abs() < 1.0e-3);
        assert!(bp_c.magnitude_response_at(sr, 40.0) < 0.15);

        assert!(nt_c.magnitude_response_at(sr, fc) < 1.0e-3);
        assert!((nt_c.magnitude_response_at(sr, 40.0) - 1.0).abs() < 0.02);

        assert!((pk_c.magnitude_response_at(sr, 20.0) - 1.0).abs() < 0.02);
        assert!(pk_c.magnitude_response_at(sr, fc) > 5.0);

        for f in [50.0, 400.0, 1_500.0, 5_000.0, 18_000.0] {
            assert!((ap_c.magnitude_response_at(sr, f) - 1.0).abs() < 1.0e-3);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn bell_and_shelves_hit_target_gains() {
    let sr = 48_000.0;
    let target_boost = pow10_approx_f64(9.0 / 20.0);
    let target_cut = pow10_approx_f64(-9.0 / 20.0);

    if let (Ok(bell_p), Ok(ls_p), Ok(hs_p)) = (
        SvfParams::bell(1_200.0, 1.5, 9.0),
        SvfParams::low_shelf(300.0, 0.707_106_78, -9.0),
        SvfParams::high_shelf(4_000.0, 0.707_106_78, 9.0),
    ) && let (Ok(bell_c), Ok(ls_c), Ok(hs_c)) = (
        SvfCoefficients::compute(sr, bell_p),
        SvfCoefficients::compute(sr, ls_p),
        SvfCoefficients::compute(sr, hs_p),
    ) {
        assert!((bell_c.magnitude_response_at(sr, 1_200.0) - target_boost).abs() < 1.0e-2);
        assert!((bell_c.magnitude_response_at(sr, 20.0) - 1.0).abs() < 2.0e-2);

        assert!((ls_c.magnitude_response_at(sr, 10.0) - target_cut).abs() < 1.0e-2);
        assert!((ls_c.magnitude_response_at(sr, 18_000.0) - 1.0).abs() < 2.0e-2);

        assert!((hs_c.magnitude_response_at(sr, 20.0) - 1.0).abs() < 2.0e-2);
        assert!((hs_c.magnitude_response_at(sr, 22_000.0) - target_boost).abs() < 0.05);
    } else {
        assert!(false);
    }
}

#[test]
fn fast_audio_rate_modulation_stays_bounded_and_finite() {
    let sr = 48_000.0;
    let params = match SvfParams::low_pass(1_000.0, 12.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut svf = match CytomicSvf::new(sr, params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut block = [0.0f32; 512];
    let mut cutoffs = [0.0f32; 512];
    let mut q_vals = [0.0f32; 512];
    let mut gains = [0.0f32; 512];
    let mut i = 0;
    while i < 512 {
        let phase = (i as f64) * 0.23;
        block[i] = (0.6 * sin_approx_f64(phase)) as f32;
        cutoffs[i] = (120.0 + 18_000.0 * (0.5 + 0.5 * sin_approx_f64(phase * 1.7))) as f32;
        q_vals[i] = (0.5 + 25.0 * (0.5 + 0.5 * sin_approx_f64(phase * 0.9))) as f32;
        gains[i] = (18.0 * sin_approx_f64(phase * 1.3)) as f32;
        i += 1;
    }

    let res = svf.process_full_modulated_block(&mut block, &cutoffs, &q_vals, &gains);
    assert!(res.is_ok());
    for &sample in block.iter() {
        assert!(sample.is_finite());
        assert!(sample.abs() < 20.0);
    }

    let (s1, s2) = svf.state();
    assert!(s1.is_finite());
    assert!(s2.is_finite());
}

#[test]
fn non_finite_inputs_clear_state_to_zero() {
    let sr = 48_000.0;
    let params = match SvfParams::low_pass(1_000.0, 2.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut svf = match CytomicSvf::new(sr, params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let _ = svf.process_sample(0.8);
    let out_nan = svf.process_sample(f32::NAN);
    assert_eq!(out_nan, 0.0);
    assert_eq!(svf.state(), (0.0, 0.0));

    let _ = svf.process_sample(-0.7);
    let out_inf = svf.process_sample(f32::INFINITY);
    assert_eq!(out_inf, 0.0);
    assert_eq!(svf.state(), (0.0, 0.0));

    let _ = svf.process_sample_f64(0.5);
    let out_neg_inf = svf.process_sample_f64(f64::NEG_INFINITY);
    assert_eq!(out_neg_inf, 0.0);
    assert_eq!(svf.state(), (0.0, 0.0));
}

#[test]
fn stereo_and_copy_block_validation_and_chinese_errors() {
    let sr_err = SvfCoefficients::compute(0.0, SvfParams::default());
    assert_eq!(sr_err, Err(CytomicSvfError::InvalidSampleRate(0.0)));

    let q_err = SvfParams::low_pass(1_000.0, 0.0);
    assert_eq!(q_err, Err(CytomicSvfError::InvalidQ(0.0)));

    let fc_err = SvfParams::low_pass(-10.0, 0.707);
    assert_eq!(fc_err, Err(CytomicSvfError::InvalidCutoff(-10.0)));

    let gain_err = SvfParams::bell(1_000.0, 1.0, 99.0);
    assert_eq!(gain_err, Err(CytomicSvfError::InvalidGainDb(99.0)));

    let mut stereo = match CytomicSvfStereo::new(48_000.0, SvfParams::default()) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.5f32; 16];
    let mut right = [0.5f32; 16];
    assert!(stereo.process_block(&mut left, &mut right).is_ok());
    assert_eq!(left, right);

    let mut short_right = [0.0f32; 8];
    let mismatch = stereo.process_block(&mut left, &mut short_right);
    assert_eq!(
        mismatch,
        Err(CytomicSvfError::BufferLengthMismatch { left: 16, right: 8 })
    );

    let mut smoother = match SvfSmoother::new(48_000.0, 5.0, 500.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut last = 500.0;
    let mut i = 0;
    while i < 1_000 {
        last = smoother.next(2_000.0);
        i += 1;
    }
    assert!(last > 1_900.0 && last <= 2_000.0);

    let bad_smooth = SvfSmoother::new(48_000.0, -1.0, 100.0);
    assert_eq!(
        bad_smooth.err(),
        Some(CytomicSvfError::InvalidSmoothingTime(-1.0))
    );
}
