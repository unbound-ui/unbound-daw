use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

#[test]
fn validation_rejects_out_of_range_params_with_zh_messages() {
    let mut p = SvfParams::default();
    p.sample_rate = 4_000.0;
    let err = match ZdfSvfFilter::new(p) {
        Err(e) => e,
        Ok(_) => return assert!(false),
    };
    assert_eq!(err, ZdfSvfError::InvalidSampleRate);
    assert!(err.message().contains("采样率"));

    p = SvfParams::default();
    p.cutoff_hz = 24_500.0;
    let err = match ZdfSvfFilter::new(p) {
        Err(e) => e,
        Ok(_) => return assert!(false),
    };
    assert_eq!(err, ZdfSvfError::InvalidCutoffHz);
    assert!(err.message().contains("截止频率"));

    p = SvfParams::default();
    p.q = 0.01;
    let err = match ZdfSvfFilter::new(p) {
        Err(e) => e,
        Ok(_) => return assert!(false),
    };
    assert_eq!(err, ZdfSvfError::InvalidResonanceQ);
    assert!(err.message().contains("品质因数"));

    p = SvfParams::default();
    p.morph = 1.5;
    let err = match ZdfSvfFilter::new(p) {
        Err(e) => e,
        Ok(_) => return assert!(false),
    };
    assert_eq!(err, ZdfSvfError::InvalidMorphPosition);
    assert!(err.message().contains("变形"));

    p = SvfParams::default();
    p.drive_db = 30.0;
    let err = match ZdfSvfFilter::new(p) {
        Err(e) => e,
        Ok(_) => return assert!(false),
    };
    assert_eq!(err, ZdfSvfError::InvalidDriveDb);
    assert!(err.message().contains("驱动"));
}

#[test]
fn math_primitives_accuracy() {
    assert!(approx_eq(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-12));
    assert!(approx_eq(sqrt_f64(9.0), 3.0, 1.0e-12));
    assert!(approx_eq(tan_f64(QUARTER_PI), 1.0, 1.0e-10));
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(db_to_linear(6.020_599_913_279_624), 2.0, 1.0e-6));
    assert!(approx_eq(linear_to_db(10.0), 20.0, 1.0e-8));
    assert!(approx_eq(floor_f64(-1.2), -2.0, 1.0e-12));
    assert!(approx_eq(floor_f64(3.9), 3.0, 1.0e-12));
    let (s, c) = sin_cos_f64(PI / 6.0);
    assert!(approx_eq(s, 0.5, 1.0e-10));
    assert!(approx_eq(c, sqrt_f64(3.0) * 0.5, 1.0e-10));
}

#[test]
fn lowpass_highpass_bandpass_notch_frequency_responses() {
    let mut lp_params = SvfParams::default();
    lp_params.mode = SvfMode::LowPass;
    lp_params.cutoff_hz = 1_000.0;
    let lp = match ZdfSvfFilter::new(lp_params) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let dc_resp = match lp.frequency_response(20.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let fc_resp = match lp.frequency_response(1_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let hi_resp = match lp.frequency_response(10_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(dc_resp.magnitude_db, 0.0, 0.05));
    assert!(approx_eq(fc_resp.magnitude_db, -3.01, 0.1));
    assert!(hi_resp.magnitude_db < -35.0);

    let mut hp_params = lp_params;
    hp_params.mode = SvfMode::HighPass;
    let hp = match ZdfSvfFilter::new(hp_params) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let hp_lo = match hp.frequency_response(50.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let hp_hi = match hp.frequency_response(10_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(hp_lo.magnitude_db < -45.0);
    assert!(approx_eq(hp_hi.magnitude_db, 0.0, 0.05));

    let mut bp_params = lp_params;
    bp_params.mode = SvfMode::BandPassNormalized;
    bp_params.q = 4.0;
    let bp = match ZdfSvfFilter::new(bp_params) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let bp_fc = match bp.frequency_response(1_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(bp_fc.magnitude_db, 0.0, 0.05));

    let mut notch_params = lp_params;
    notch_params.mode = SvfMode::Notch;
    notch_params.q = 5.0;
    let notch = match ZdfSvfFilter::new(notch_params) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let notch_fc = match notch.frequency_response(1_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(notch_fc.magnitude_db < -60.0);
}

#[test]
fn bell_and_shelf_gain_responses() {
    let mut bell_params = SvfParams::default();
    bell_params.mode = SvfMode::Bell;
    bell_params.cutoff_hz = 2_000.0;
    bell_params.q = 1.5;
    bell_params.gain_db = 9.0;
    let bell = match ZdfSvfFilter::new(bell_params) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let at_fc = match bell.frequency_response(2_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let far = match bell.frequency_response(40.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(at_fc.magnitude_db, 9.0, 0.1));
    assert!(approx_eq(far.magnitude_db, 0.0, 0.15));

    let mut ls_params = bell_params;
    ls_params.mode = SvfMode::LowShelf;
    ls_params.cutoff_hz = 200.0;
    ls_params.gain_db = -6.0;
    let ls = match ZdfSvfFilter::new(ls_params) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let ls_low = match ls.frequency_response(20.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let ls_high = match ls.frequency_response(10_000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(ls_low.magnitude_db, -6.0, 0.15));
    assert!(approx_eq(ls_high.magnitude_db, 0.0, 0.1));
}

#[test]
fn continuous_morph_endpoints_and_wrap() {
    let k = 1.0 / 0.707;
    let w0 = compute_morph_weights(0.0, k, MorphCurve::EqualPower);
    let w25 = compute_morph_weights(0.25, k, MorphCurve::Linear);
    let w50 = compute_morph_weights(0.5, k, MorphCurve::SCurve);
    let w75 = compute_morph_weights(0.75, k, MorphCurve::EqualPower);
    let w100 = compute_morph_weights(1.0, k, MorphCurve::EqualPower);
    assert!(approx_eq(w0.m0, 0.0, 1.0e-12) && approx_eq(w0.m2, 1.0, 1.0e-12));
    assert!(approx_eq(w25.m1, k, 1.0e-12) && approx_eq(w25.m2, 0.0, 1.0e-12));
    assert!(approx_eq(w50.m0, 1.0, 1.0e-12) && approx_eq(w50.m2, -1.0, 1.0e-12));
    assert!(approx_eq(w75.m0, 1.0, 1.0e-12) && approx_eq(w75.m2, 0.0, 1.0e-12));
    assert!(approx_eq(w100.m0, w0.m0, 1.0e-12) && approx_eq(w100.m2, w0.m2, 1.0e-12));
}

#[test]
fn simultaneous_multi_outputs_satisfy_svf_identity() {
    let mut p = SvfParams::default();
    p.mode = SvfMode::AllPass;
    p.cutoff_hz = 1_500.0;
    p.q = 2.0;
    let mut f = match ZdfSvfFilter::new(p) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let mut i = 0;
    while i < 64 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let out = f.process_sample_multi(x);
        assert!(approx_eq(out.low_pass + out.high_pass, out.notch, 1.0e-12));
        assert!(approx_eq(out.morphed, out.all_pass, 1.0e-12));
        i += 1;
    }
}

#[test]
fn nan_inf_and_denormal_guard_recovers_cleanly() {
    let p = SvfParams::default();
    let mut f = match ZdfSvfFilter::new(p) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let out_nan = f.process_sample(f64::NAN);
    let out_inf = f.process_sample(f64::INFINITY);
    let out_den = f.process_sample(1.0e-300);
    assert_eq!(out_nan, 0.0);
    assert_eq!(out_inf, 0.0);
    assert_eq!(out_den, 0.0);
    let snap = f.diagnostic_snapshot();
    assert_eq!(snap.non_finite_recovery_count, 2);
    assert!(snap.denormal_flush_count >= 1);
    assert!(f.state().is_settled(DENORMAL_THRESHOLD_F64));
}

#[test]
fn saturation_models_bound_resonant_peaks() {
    let mut p_lin = SvfParams::default();
    p_lin.mode = SvfMode::LowPass;
    p_lin.cutoff_hz = 1_200.0;
    p_lin.q = 12.0;
    p_lin.drive_db = 12.0;
    p_lin.saturation = SaturationModel::Linear;

    let mut p_sat = p_lin;
    p_sat.saturation = SaturationModel::SoftTanh;

    let mut flin = match ZdfSvfFilter::new(p_lin) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let mut fsat = match ZdfSvfFilter::new(p_sat) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    let mut peak_lin = 0.0;
    let mut peak_sat = 0.0;
    let mut i = 0;
    while i < 256 {
        let (s, _) = sin_cos_f64(TWO_PI * 1_200.0 * (i as f64) / 48_000.0);
        let yl = abs_f64(flin.process_sample(s));
        let ys = abs_f64(fsat.process_sample(s));
        if yl > peak_lin {
            peak_lin = yl;
        }
        if ys > peak_sat {
            peak_sat = ys;
        }
        i += 1;
    }
    assert!(peak_sat < peak_lin);
    assert!(peak_sat <= 2.5);
}

#[test]
fn smoothed_sweep_and_block_processing_are_stable() {
    let mut p = SvfParams::default();
    p.mode = SvfMode::Morph;
    p.cutoff_hz = 400.0;
    p.morph = 0.0;
    let mut f = match ZdfSvfFilter::new(p) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    assert!(f.set_smoothing_ms(10.0).is_ok());
    assert!(f.set_cutoff_hz(4_000.0).is_ok());
    assert!(f.set_morph(0.5).is_ok());

    let mut input = [0.0f64; 128];
    let mut output = [0.0f64; 128];
    input[0] = 1.0;
    assert!(f.process_block(&input, &mut output).is_ok());
    let mut i = 0;
    while i < output.len() {
        assert!(output[i].is_finite());
        i += 1;
    }
    let mismatch = f.process_block(&input, &mut output[..64]);
    assert_eq!(mismatch, Err(ZdfSvfError::BufferLengthMismatch));
}

#[test]
fn stereo_mid_side_and_spread_processing() {
    let mut p = SvfParams::default();
    p.mode = SvfMode::LowPass;
    p.cutoff_hz = 1_000.0;
    let mut st = match StereoZdfSvf::new(p, StereoRouting::MidSide) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    assert!(st.set_spread_octaves(0.5).is_ok());
    assert!(st.left().coefficients().cutoff_hz < st.right().coefficients().cutoff_hz);
    let in_l = [0.5, 0.2, -0.1, 0.0];
    let in_r = [0.5, 0.2, -0.1, 0.0];
    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 4];
    assert!(
        st.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    let mut i = 0;
    while i < 4 {
        assert!(approx_eq(out_l[i], out_r[i], 1.0e-12));
        i += 1;
    }
    assert_eq!(
        st.process_stereo_block(&in_l, &in_r, &mut out_l[..2], &mut out_r),
        Err(ZdfSvfError::StereoBufferMismatch)
    );
}

#[test]
fn cascaded_butterworth_24db_lowpass() {
    let mut p = SvfParams::default();
    p.mode = SvfMode::LowPass;
    p.cutoff_hz = 1_000.0;
    let mut cas = match CascadedZdfSvf::new_butterworth(p, 2) {
        Ok(x) => x,
        Err(_) => return assert!(false),
    };
    assert_eq!(cas.active_stages(), 2);
    assert_eq!(cas.slope_db_per_octave(), 24);
    let fc_db = match cas.cascade_magnitude_db(1_000.0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let oct_db = match cas.cascade_magnitude_db(2_000.0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(fc_db, -3.01, 0.15));
    assert!(oct_db < -20.0);
    let mut buf = [0.0f64; 32];
    buf[0] = 1.0;
    cas.process_block_in_place(&mut buf);
    assert!(buf[0].is_finite() && abs_f64(buf[0]) > 0.0);
    assert!(cas.stage(2) == Err(ZdfSvfError::StageIndexOutOfBounds));
    assert!(CascadedZdfSvf::new_butterworth(p, 5) == Err(ZdfSvfError::InvalidCascadeStages));
}
