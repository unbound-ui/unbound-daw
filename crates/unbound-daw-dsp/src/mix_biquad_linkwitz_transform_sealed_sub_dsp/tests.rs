use super::{
    ExcursionConfig, LinkwitzError, LinkwitzSealedSubProcessor, LinkwitzTransformParams,
    SubsonicFilterParams, SubsonicSlope, abs_f64, compute_displacement_model_coeffs,
    compute_linkwitz_transform_coeffs, compute_subsonic_hp_coeffs, cos_f64, db_to_linear, exp_f64,
    linear_to_db, ln_f64, log10_f64, pow10_f64, sin_f64, sqrt_f64, tan_f64, tanh_f64,
};

fn analog_linkwitz_mag_db(f: f64, f0: f64, q0: f64, fp: f64, qp: f64) -> f64 {
    let w = f;
    let num_re = f0 * f0 - w * w;
    let num_im = (f0 / q0) * w;
    let den_re = fp * fp - w * w;
    let den_im = (fp / qp) * w;
    let num = sqrt_f64(num_re * num_re + num_im * num_im);
    let den = sqrt_f64(den_re * den_re + den_im * den_im);
    linear_to_db(num / den)
}

#[test]
fn math_helpers_accuracy() {
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(sin_f64(core::f64::consts::FRAC_PI_2) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(core::f64::consts::PI) + 1.0) < 1.0e-10);
    assert!(abs_f64(tan_f64(core::f64::consts::FRAC_PI_4) - 1.0) < 1.0e-10);
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(2.5)) - 2.5) < 1.0e-10);
    assert!(abs_f64(log10_f64(1000.0) - 3.0) < 1.0e-10);
    assert!(abs_f64(pow10_f64(2.0) - 100.0) < 1.0e-9);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1.0e-9);
    assert!(abs_f64(linear_to_db(10.0) - 20.0) < 1.0e-9);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(25.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(-25.0) + 1.0) < 1.0e-12);
}

#[test]
fn linkwitz_transform_dc_boost_matches_theory() {
    let params = LinkwitzTransformParams {
        sample_rate_hz: 48000.0,
        f0_hz: 60.0,
        q0: 0.85,
        fp_hz: 30.0,
        qp: 0.7071067811865476,
        headroom_trim_db: 0.0,
        auto_headroom: false,
    };
    let coeffs = match compute_linkwitz_transform_coeffs(&params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(coeffs.is_stable());
    let dc_db = linear_to_db(coeffs.dc_gain());
    let expected_db = params.theoretical_dc_boost_db();
    assert!(abs_f64(expected_db - 12.0411998) < 0.01);
    assert!(abs_f64(dc_db - expected_db) < 0.05);
}

#[test]
fn linkwitz_transform_response_matches_analog_prototype() {
    let params = LinkwitzTransformParams {
        sample_rate_hz: 96000.0,
        f0_hz: 55.0,
        q0: 0.9,
        fp_hz: 25.0,
        qp: 0.7071067811865476,
        headroom_trim_db: 0.0,
        auto_headroom: false,
    };
    let coeffs = match compute_linkwitz_transform_coeffs(&params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let test_freqs = [15.0, 25.0, 37.08, 55.0, 120.0, 500.0];
    for f in test_freqs {
        let dig = coeffs.magnitude_db(params.sample_rate_hz, f);
        let ana = analog_linkwitz_mag_db(f, params.f0_hz, params.q0, params.fp_hz, params.qp);
        assert!(abs_f64(dig - ana) < 0.2);
    }
    let hf = coeffs.magnitude_db(params.sample_rate_hz, 4000.0);
    assert!(abs_f64(hf) < 0.15);
}

#[test]
fn subsonic_hp_attenuates_subbass_and_passes_passband() {
    let sr = 48000.0;
    let sub12 = SubsonicFilterParams::butterworth_12db(20.0);
    let c12 = match compute_subsonic_hp_coeffs(sr, &sub12) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(c12.is_stable());
    assert!(abs_f64(c12.magnitude_db(sr, 20.0) + 3.01) < 0.15);
    assert!(c12.magnitude_db(sr, 10.0) < -11.0);
    assert!(c12.magnitude_db(sr, 100.0) > -0.1);

    let sub24 = SubsonicFilterParams::butterworth_24db(20.0);
    let lt = LinkwitzTransformParams {
        sample_rate_hz: sr,
        f0_hz: 40.0,
        q0: 0.7071067811865476,
        fp_hz: 40.0,
        qp: 0.7071067811865476,
        headroom_trim_db: 0.0,
        auto_headroom: false,
    };
    let proc = match LinkwitzSealedSubProcessor::new(1, lt, sub24, ExcursionConfig::disabled()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(proc.frequency_response_db(20.0) + 6.02) < 0.2);
    assert!(proc.frequency_response_db(10.0) < -23.0);
    assert!(proc.frequency_response_db(120.0) > -0.1);
}

#[test]
fn auto_headroom_offsets_low_frequency_boost() {
    let sr = 48000.0;
    let lt = LinkwitzTransformParams::sealed_sub_default(sr);
    let proc = match LinkwitzSealedSubProcessor::new(
        1,
        lt,
        SubsonicFilterParams::disabled(),
        ExcursionConfig::disabled(),
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let dc_db = proc.frequency_response_db(0.5);
    assert!(abs_f64(dc_db) < 0.25);
    let hf_db = proc.frequency_response_db(500.0);
    assert!(abs_f64(hf_db + lt.theoretical_dc_boost_db()) < 0.3);
}

#[test]
fn displacement_model_is_stable_and_low_pass() {
    let sr = 48000.0;
    let disp = match compute_displacement_model_coeffs(sr, 28.0, 0.7071067811865476) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(disp.is_stable());
    assert!(abs_f64(disp.magnitude_db(sr, 1.0)) < 0.1);
    assert!(disp.magnitude_db(sr, 200.0) < -30.0);
}

#[test]
fn excursion_limiter_protects_high_level_subbass() {
    let sr = 48000.0;
    let lt = LinkwitzTransformParams {
        sample_rate_hz: sr,
        f0_hz: 55.0,
        q0: 0.85,
        fp_hz: 28.0,
        qp: 0.7071067811865476,
        headroom_trim_db: 0.0,
        auto_headroom: false,
    };
    let cfg = ExcursionConfig {
        enabled: true,
        max_excursion_mm: 8.0,
        full_scale_excursion_mm: 10.0,
        threshold_ratio: 0.8,
        attack_ms: 1.0,
        release_ms: 80.0,
        ceiling_linear: 0.98,
        soft_clip_enabled: true,
    };
    let mut proc = match LinkwitzSealedSubProcessor::new(
        1,
        lt,
        SubsonicFilterParams::butterworth_24db(18.0),
        cfg,
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut i = 0;
    while i < 8000 {
        let t = (i as f64) / sr;
        let mut frame = [0.65 * sin_f64(core::f64::consts::TAU * 28.0 * t)];
        let res = proc.process_frame(&mut frame);
        assert!(res.is_ok());
        assert!(frame[0].is_finite());
        assert!(abs_f64(frame[0]) <= 0.981);
        i += 1;
    }

    let tel = proc.telemetry();
    assert!(tel.protected_samples > 0);
    assert!(tel.max_gain_reduction_db > 1.0);
    assert!(tel.peak_excursion_mm > 6.4);
}

#[test]
fn stereo_linked_processing_keeps_channels_balanced() {
    let sr = 48000.0;
    let lt = LinkwitzTransformParams::sealed_sub_default(sr);
    let mut proc = match LinkwitzSealedSubProcessor::new(
        2,
        lt,
        SubsonicFilterParams::butterworth_12db(20.0),
        ExcursionConfig::default_sealed_sub(),
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut buf = [0.0; 2000];
    let mut i = 0;
    while i < 1000 {
        let t = (i as f64) / sr;
        let s = 0.9 * sin_f64(core::f64::consts::TAU * 30.0 * t);
        buf[i * 2] = s;
        buf[i * 2 + 1] = s;
        i += 1;
    }
    assert!(proc.process_interleaved(&mut buf).is_ok());
    i = 0;
    while i < 1000 {
        assert!(abs_f64(buf[i * 2] - buf[i * 2 + 1]) < 1.0e-12);
        i += 1;
    }
}

#[test]
fn bypass_and_reset_behavior() {
    let sr = 48000.0;
    let lt = LinkwitzTransformParams::sealed_sub_default(sr);
    let mut proc = match LinkwitzSealedSubProcessor::new(
        1,
        lt,
        SubsonicFilterParams::butterworth_24db(20.0),
        ExcursionConfig::default_sealed_sub(),
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut samples = [0.5, -0.4, 0.3, -0.2];
    let original = samples;
    proc.set_bypass(true);
    assert!(proc.is_bypassed());
    assert!(proc.process_mono_in_place(&mut samples).is_ok());
    assert_eq!(samples, original);

    proc.set_bypass(false);
    assert!(proc.process_mono_in_place(&mut samples).is_ok());
    proc.reset();
    let tel = proc.telemetry();
    assert_eq!(tel.protected_samples, 0);
    assert_eq!(tel.clipped_samples, 0);
    assert!(abs_f64(tel.peak_excursion_mm) < 1.0e-12);
    assert!(abs_f64(tel.current_gain_linear - 1.0) < 1.0e-12);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad_sr = LinkwitzTransformParams {
        sample_rate_hz: -48000.0,
        f0_hz: 55.0,
        q0: 0.8,
        fp_hz: 28.0,
        qp: 0.707,
        headroom_trim_db: 0.0,
        auto_headroom: false,
    };
    assert_eq!(bad_sr.validate(), Err(LinkwitzError::InvalidSampleRate));
    assert_eq!(
        LinkwitzError::InvalidSampleRate.to_string(),
        "采样率无效，必须为正有限数"
    );

    let bad_f0 = LinkwitzTransformParams {
        sample_rate_hz: 48000.0,
        f0_hz: 25000.0,
        q0: 0.8,
        fp_hz: 28.0,
        qp: 0.707,
        headroom_trim_db: 0.0,
        auto_headroom: false,
    };
    assert_eq!(
        bad_f0.validate(),
        Err(LinkwitzError::InvalidNaturalFrequency)
    );

    let bad_sub = SubsonicFilterParams {
        slope: SubsonicSlope::Slope24DbPerOct,
        cutoff_hz: 0.0,
        q: 0.707,
    };
    assert_eq!(
        bad_sub.validate(48000.0),
        Err(LinkwitzError::InvalidSubsonicFrequency)
    );

    let lt = LinkwitzTransformParams::sealed_sub_default(48000.0);
    let mut proc = match LinkwitzSealedSubProcessor::new(
        2,
        lt,
        SubsonicFilterParams::disabled(),
        ExcursionConfig::disabled(),
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut bad_buf = [0.1];
    assert_eq!(
        proc.process_frame(&mut bad_buf),
        Err(LinkwitzError::BufferLengthMismatch)
    );
    let mut nan_buf = [f64::NAN, 0.0];
    assert_eq!(
        proc.process_frame(&mut nan_buf),
        Err(LinkwitzError::NonFiniteSample)
    );
}
