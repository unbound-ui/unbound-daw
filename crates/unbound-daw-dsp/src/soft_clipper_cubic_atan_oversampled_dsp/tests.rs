use super::{
    AdaaMode, ClipCurve, OversamplingFactor, SoftClipperError, SoftClipperMono, SoftClipperParams,
    SoftClipperStereo, StereoMode, abs_f64, atan_f64, atan_soft_antiderivative, atan_soft_eval,
    clamp_f64, copysign_f64, cos_f64, cubic_soft_knee_antiderivative, cubic_soft_knee_eval,
    db_to_linear, default_sample_rate_hz, estimate_alias_suppression_db, exp_f64, floor_f64,
    linear_to_db, ln_cosh_f64, ln_f64, max_sample_rate_hz, measure_harmonic_energy_ratio_db,
    min_sample_rate_hz, round_f64, sample_transfer_curve, sanitize_f64, silence_floor_db, sin_f64,
    sqrt_f64, tanh_f64,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn pure_core_math_basic_identities() {
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(1.0), 1.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(2.0) * sqrt_f64(2.0), 2.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(144.0), 12.0, 1.0e-12));
    assert!(sqrt_f64(-1.0).is_nan());

    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-12));
    let vals = [-6.0, -2.5, -0.3, 0.0, 0.3, 1.7, 5.2];
    for &x in &vals {
        let roundtrip = ln_f64(exp_f64(x));
        assert!(approx_eq(roundtrip, x, 1.0e-10));
    }

    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(db_to_linear(20.0), 10.0, 1.0e-9));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1.0e-10));
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1.0e-10));
    assert!(approx_eq(linear_to_db(10.0), 20.0, 1.0e-9));
    assert!(approx_eq(linear_to_db(0.0), silence_floor_db(), 1.0e-12));

    assert!(approx_eq(floor_f64(3.9), 3.0, 1.0e-12));
    assert!(approx_eq(floor_f64(-3.1), -4.0, 1.0e-12));
    assert!(approx_eq(round_f64(2.6), 3.0, 1.0e-12));
    assert!(approx_eq(round_f64(-2.6), -3.0, 1.0e-12));
    assert!(approx_eq(copysign_f64(2.5, -1.0), -2.5, 1.0e-12));
    assert!(approx_eq(copysign_f64(-2.5, 1.0), 2.5, 1.0e-12));
    assert!(approx_eq(clamp_f64(f64::NAN, 0.0, 1.0), 0.0, 1.0e-12));
    assert!(approx_eq(sanitize_f64(f64::INFINITY, 0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sanitize_f64(1.0e-30, 1.0), 0.0, 1.0e-12));
}

#[test]
fn pure_core_trig_and_hyperbolic_identities() {
    let angles = [-3.0, -1.5, -0.7, 0.0, 0.4, 1.2, 2.7, 5.1];
    for &theta in &angles {
        let s = sin_f64(theta);
        let c = cos_f64(theta);
        assert!(approx_eq(s * s + c * c, 1.0, 1.0e-11));
    }
    assert!(approx_eq(sin_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(cos_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(atan_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(
        atan_f64(1.0),
        core::f64::consts::FRAC_PI_4,
        1.0e-11
    ));
    assert!(approx_eq(
        atan_f64(-1.0),
        -core::f64::consts::FRAC_PI_4,
        1.0e-11
    ));
    assert!(approx_eq(
        atan_f64(1000.0) + atan_f64(0.001),
        core::f64::consts::FRAC_PI_2,
        1.0e-11
    ));

    assert!(approx_eq(tanh_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(tanh_f64(50.0), 1.0, 1.0e-12));
    assert!(approx_eq(tanh_f64(-50.0), -1.0, 1.0e-12));
    assert!(approx_eq(tanh_f64(-0.8), -tanh_f64(0.8), 1.0e-12));
    assert!(approx_eq(ln_cosh_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_cosh_f64(-1.5), ln_cosh_f64(1.5), 1.0e-12));
}

#[test]
fn antiderivatives_match_finite_difference_derivatives() {
    let h = 1.0e-6;
    let points = [
        -2.5, -1.6, -1.1, -0.7, -0.25, -0.02, 0.0, 0.02, 0.25, 0.7, 1.1, 1.6, 2.5,
    ];
    let knees = [0.0, 0.2, 0.5, 0.8, 1.0];

    for &k in &knees {
        for &x in &points {
            let num = (cubic_soft_knee_antiderivative(x + h, k)
                - cubic_soft_knee_antiderivative(x - h, k))
                / (2.0 * h);
            let exact = cubic_soft_knee_eval(x, k);
            assert!(approx_eq(num, exact, 1.0e-5));
        }
    }

    for &x in &points {
        let num_atan =
            (atan_soft_antiderivative(x + h) - atan_soft_antiderivative(x - h)) / (2.0 * h);
        assert!(approx_eq(num_atan, atan_soft_eval(x), 1.0e-5));

        let num_tanh = (ln_cosh_f64(x + h) - ln_cosh_f64(x - h)) / (2.0 * h);
        assert!(approx_eq(num_tanh, tanh_f64(x), 1.0e-5));
    }
}

#[test]
fn waveshaper_curves_are_odd_monotonic_and_bounded() {
    let curves = [ClipCurve::Cubic, ClipCurve::Atan, ClipCurve::Tanh];
    for &curve in &curves {
        let mut prev = -2.0;
        let mut i = -60_i32;
        while i <= 60 {
            let x = (i as f64) * 0.05;
            let y = curve.eval_unit(x, 0.6);
            let yn = curve.eval_unit(-x, 0.6);
            assert!(approx_eq(y, -yn, 1.0e-11));
            assert!(y >= prev - 1.0e-12);
            assert!(abs_f64(y) <= 1.0 + 1.0e-12);
            prev = y;
            i += 1;
        }
        assert!(approx_eq(curve.eval_unit(0.0, 0.6), 0.0, 1.0e-12));
    }
    assert!(approx_eq(cubic_soft_knee_eval(1.5, 1.0), 1.0, 1.0e-12));
    assert!(approx_eq(cubic_soft_knee_eval(5.0, 0.4), 1.0, 1.0e-12));
    assert!(approx_eq(cubic_soft_knee_eval(0.2, 0.5), 0.2, 1.0e-12));
}

#[test]
fn parameter_validation_and_chinese_error_messages() {
    assert!(min_sample_rate_hz() < default_sample_rate_hz());
    assert!(default_sample_rate_hz() < max_sample_rate_hz());

    let errors = [
        SoftClipperError::InvalidSampleRate,
        SoftClipperError::InvalidDriveDb,
        SoftClipperError::InvalidCeilingDb,
        SoftClipperError::InvalidOutputTrimDb,
        SoftClipperError::InvalidKneeWidth,
        SoftClipperError::InvalidMix,
        SoftClipperError::InvalidBias,
        SoftClipperError::InvalidDcCutoffHz,
        SoftClipperError::InvalidSmoothingMs,
        SoftClipperError::InvalidStereoLink,
        SoftClipperError::MismatchedBufferLengths,
    ];
    for &err in &errors {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(contains_cjk(msg));
    }

    let ok = SoftClipperParams::default();
    assert!(ok.validate().is_ok());

    let bad_sr = SoftClipperMono::new(1000.0, ok);
    assert_eq!(bad_sr.err(), Some(SoftClipperError::InvalidSampleRate));

    let mut bad_drive = ok;
    bad_drive.drive_db = 48.0;
    assert_eq!(
        bad_drive.validate().err(),
        Some(SoftClipperError::InvalidDriveDb)
    );

    let mut bad_ceil = ok;
    bad_ceil.ceiling_db = f64::NAN;
    assert_eq!(
        bad_ceil.validate().err(),
        Some(SoftClipperError::InvalidCeilingDb)
    );

    let mut bad_trim = ok;
    bad_trim.output_trim_db = -30.0;
    assert_eq!(
        bad_trim.validate().err(),
        Some(SoftClipperError::InvalidOutputTrimDb)
    );

    let mut bad_knee = ok;
    bad_knee.knee_width = 1.5;
    assert_eq!(
        bad_knee.validate().err(),
        Some(SoftClipperError::InvalidKneeWidth)
    );

    let mut bad_mix = ok;
    bad_mix.mix = -0.1;
    assert_eq!(bad_mix.validate().err(), Some(SoftClipperError::InvalidMix));

    let mut bad_bias = ok;
    bad_bias.bias = 0.9;
    assert_eq!(
        bad_bias.validate().err(),
        Some(SoftClipperError::InvalidBias)
    );

    let mut bad_dc = ok;
    bad_dc.dc_cutoff_hz = 200.0;
    assert_eq!(
        bad_dc.validate().err(),
        Some(SoftClipperError::InvalidDcCutoffHz)
    );

    let mut bad_smooth = ok;
    bad_smooth.smoothing_ms = -1.0;
    assert_eq!(
        bad_smooth.validate().err(),
        Some(SoftClipperError::InvalidSmoothingMs)
    );

    let mut bad_link = ok;
    bad_link.stereo_link = 2.0;
    assert_eq!(
        bad_link.validate().err(),
        Some(SoftClipperError::InvalidStereoLink)
    );
}

#[test]
fn presets_and_labels_are_valid_chinese_metadata() {
    let presets = [
        SoftClipperParams::mastering_transparent(),
        SoftClipperParams::warm_tape_bias(),
        SoftClipperParams::aggressive_drum_bus(),
    ];
    for p in &presets {
        assert!(p.validate().is_ok());
        assert!(contains_cjk(p.curve.label_zh()));
        assert!(contains_cjk(p.oversampling.label_zh()));
        assert!(contains_cjk(p.adaa.label_zh()));
        assert!(contains_cjk(p.stereo_mode.label_zh()));
    }
    assert_eq!(OversamplingFactor::X1.ratio(), 1);
    assert_eq!(OversamplingFactor::X2.ratio(), 2);
    assert_eq!(OversamplingFactor::X4.ratio(), 4);
}

#[test]
fn bypass_and_dry_mix_preserve_signal_exactly() {
    let mut params = SoftClipperParams {
        drive_db: 18.0,
        ceiling_db: -6.0,
        mix: 0.0,
        dc_block_enabled: false,
        ..SoftClipperParams::default()
    };
    let mut clipper = match SoftClipperMono::new(48_000.0, params) {
        Ok(c) => c,
        Err(_) => return,
    };
    clipper.snap_parameters();

    let mut i = 0_usize;
    while i < 64 {
        let x = 0.5 * sin_f64(0.1 * (i as f64));
        let y = clipper.process_sample(x);
        assert!(approx_eq(y, x, 1.0e-12));
        i += 1;
    }

    params.mix = 1.0;
    params.bypassed = true;
    assert!(clipper.set_params(params).is_ok());
    clipper.snap_parameters();

    let mut j = 0_usize;
    while j < 64 {
        let x = 0.8 * cos_f64(0.15 * (j as f64));
        let y = clipper.process_sample(x);
        assert!(approx_eq(y, x, 1.0e-12));
        j += 1;
    }
}

#[test]
fn oversampled_dc_gain_unity_without_dc_blocker() {
    let modes = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    for &os in &modes {
        let params = SoftClipperParams {
            curve: ClipCurve::Cubic,
            oversampling: os,
            adaa: AdaaMode::FirstOrder,
            drive_db: 0.0,
            ceiling_db: 0.0,
            output_trim_db: 0.0,
            knee_width: 0.2,
            mix: 1.0,
            bias: 0.0,
            dc_block_enabled: false,
            ..SoftClipperParams::default()
        };
        let mut clipper = match SoftClipperMono::new(48_000.0, params) {
            Ok(c) => c,
            Err(_) => return,
        };
        clipper.snap_parameters();

        let target_dc = 0.35;
        let mut last = 0.0;
        let mut n = 0_usize;
        while n < 512 {
            last = clipper.process_sample(target_dc);
            n += 1;
        }
        assert!(approx_eq(last, target_dc, 1.0e-3));
    }
}

#[test]
fn dc_blocker_attenuates_steady_dc_offset() {
    let params = SoftClipperParams {
        curve: ClipCurve::Tanh,
        oversampling: OversamplingFactor::X4,
        adaa: AdaaMode::FirstOrder,
        drive_db: 0.0,
        ceiling_db: 0.0,
        output_trim_db: 0.0,
        bias: 0.0,
        dc_block_enabled: true,
        dc_cutoff_hz: 40.0,
        ..SoftClipperParams::default()
    };
    let mut clipper = match SoftClipperMono::new(48_000.0, params) {
        Ok(c) => c,
        Err(_) => return,
    };
    clipper.snap_parameters();

    let mut last = 0.0;
    let mut n = 0_usize;
    while n < 4096 {
        last = clipper.process_sample(0.4);
        n += 1;
    }
    assert!(abs_f64(last) < 0.01);
}

#[test]
fn adaa_handles_degenerate_tiny_deltas_and_non_finite_inputs() {
    let params = SoftClipperParams {
        curve: ClipCurve::Cubic,
        oversampling: OversamplingFactor::X4,
        adaa: AdaaMode::FirstOrder,
        drive_db: 12.0,
        ceiling_db: -0.5,
        knee_width: 0.5,
        dc_block_enabled: false,
        ..SoftClipperParams::default()
    };
    let mut clipper = match SoftClipperMono::new(48_000.0, params) {
        Ok(c) => c,
        Err(_) => return,
    };
    clipper.snap_parameters();

    let inputs = [
        0.5,
        0.5,
        0.5 + 1.0e-9,
        0.5 - 1.0e-9,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-30,
        0.0,
    ];
    for &x in &inputs {
        let y = clipper.process_sample(x);
        assert!(y.is_finite());
        assert!(abs_f64(y) <= 1.2);
    }
}

#[test]
fn ceiling_limits_heavy_driven_signal_and_updates_meters() {
    let params = SoftClipperParams {
        curve: ClipCurve::Cubic,
        oversampling: OversamplingFactor::X4,
        adaa: AdaaMode::FirstOrder,
        drive_db: 18.0,
        ceiling_db: -3.0,
        output_trim_db: 0.0,
        knee_width: 0.4,
        mix: 1.0,
        bias: 0.0,
        dc_block_enabled: false,
        ..SoftClipperParams::default()
    };
    let ceiling_lin = db_to_linear(-3.0);
    let mut clipper = match SoftClipperMono::new(48_000.0, params) {
        Ok(c) => c,
        Err(_) => return,
    };
    clipper.snap_parameters();

    let mut max_out = 0.0;
    let mut n = 0_usize;
    while n < 1024 {
        let x = 0.9 * sin_f64(2.0 * core::f64::consts::PI * 440.0 * (n as f64) / 48_000.0);
        let y = clipper.process_sample(x);
        let mag = abs_f64(y);
        if mag > max_out {
            max_out = mag;
        }
        n += 1;
    }

    assert!(max_out <= ceiling_lin * 1.08);
    let snap = clipper.meter_snapshot();
    assert_eq!(snap.processed_samples, 1024);
    assert!(snap.clipped_samples > 0);
    assert!(snap.max_peak_reduction_db > 6.0);
    assert!(snap.input_peak_linear > 0.8);
    assert!(snap.output_peak_linear > 0.4);
    assert!(snap.crest_factor_db >= 0.0);

    clipper.reset_meters();
    assert_eq!(clipper.meter_snapshot().processed_samples, 0);
}

#[test]
fn asymmetric_bias_introduces_even_second_harmonic() {
    let (h2_sym, _h3_sym) =
        measure_harmonic_energy_ratio_db(ClipCurve::Tanh, 10.0, 0.0, 48_000.0, 500.0);
    let (h2_asym, _h3_asym) =
        measure_harmonic_energy_ratio_db(ClipCurve::Tanh, 10.0, 0.25, 48_000.0, 500.0);
    assert!(h2_asym > h2_sym + 6.0);
}

#[test]
fn stereo_modes_and_buffer_length_checks() {
    let modes = [
        StereoMode::StereoLinked,
        StereoMode::DualMono,
        StereoMode::MidSide,
    ];
    for &mode in &modes {
        let params = SoftClipperParams {
            curve: ClipCurve::Atan,
            oversampling: OversamplingFactor::X2,
            adaa: AdaaMode::FirstOrder,
            stereo_mode: mode,
            drive_db: 6.0,
            ceiling_db: -0.5,
            stereo_link: 0.6,
            ..SoftClipperParams::default()
        };
        let mut stereo = match SoftClipperStereo::new(48_000.0, params) {
            Ok(s) => s,
            Err(_) => return,
        };
        stereo.snap_parameters();

        let mut left = [0.0_f64; 128];
        let mut right = [0.0_f64; 128];
        let mut i = 0_usize;
        while i < 128 {
            left[i] = 0.7 * sin_f64(0.08 * (i as f64));
            right[i] = 0.35 * sin_f64(0.08 * (i as f64));
            i += 1;
        }
        assert!(
            stereo
                .process_stereo_block_in_place(&mut left, &mut right)
                .is_ok()
        );
        for &v in &left {
            assert!(v.is_finite());
        }
        for &v in &right {
            assert!(v.is_finite());
        }

        let mut short_right = [0.0_f64; 64];
        assert_eq!(
            stereo
                .process_stereo_block_in_place(&mut left, &mut short_right)
                .err(),
            Some(SoftClipperError::MismatchedBufferLengths)
        );

        let diag = stereo.diagnostics();
        assert_eq!(diag.oversampling_ratio, 2);
        assert!(diag.meter.processed_samples == 256);
        assert!(contains_cjk(diag.curve_label));
    }
}

#[test]
fn stereo_f32_and_mono_copy_block_apis() {
    let mut mono = SoftClipperMono::from_defaults();
    let input = [0.0_f64, 0.25, -0.25, 0.5, -0.5, 0.8, -0.8, 0.0];
    let mut output = [0.0_f64; 8];
    let count = mono.process_block_copy(&input, &mut output);
    assert_eq!(count, 8);
    for &y in &output {
        assert!(y.is_finite());
    }

    let mut f32_buf = [0.0_f32, 0.2, -0.2, 0.6, -0.6];
    mono.process_block_f32_in_place(&mut f32_buf);
    for &y in &f32_buf {
        assert!(y.is_finite());
    }

    let mut stereo = SoftClipperStereo::from_defaults();
    let mut l32 = [0.1_f32, 0.4, -0.4, 0.8];
    let mut r32 = [-0.1_f32, 0.2, -0.2, 0.5];
    assert!(
        stereo
            .process_stereo_block_f32_in_place(&mut l32, &mut r32)
            .is_ok()
    );
    let mut bad_r32 = [0.0_f32; 2];
    assert_eq!(
        stereo
            .process_stereo_block_f32_in_place(&mut l32, &mut bad_r32)
            .err(),
        Some(SoftClipperError::MismatchedBufferLengths)
    );
}

#[test]
fn transfer_curve_and_alias_diagnostic_helpers_work() {
    let params = SoftClipperParams::mastering_transparent();
    let p0 = sample_transfer_curve(&params, 0.0);
    let p1 = sample_transfer_curve(&params, 0.5);
    assert!(approx_eq(p0.output_linear, 0.0, 1.0e-9));
    assert!(p1.output_linear > 0.0);
    assert!(p1.slope > 0.0);
    assert!(p1.harmonic_distortion_proxy >= 0.0);

    let sup_x1 = estimate_alias_suppression_db(
        ClipCurve::Cubic,
        AdaaMode::Bypass,
        OversamplingFactor::X1,
        48_000.0,
        12.0,
        5_000.0,
    );
    let sup_x4 = estimate_alias_suppression_db(
        ClipCurve::Cubic,
        AdaaMode::FirstOrder,
        OversamplingFactor::X4,
        48_000.0,
        12.0,
        5_000.0,
    );
    assert!(sup_x1.is_finite());
    assert!(sup_x4.is_finite());
    assert!(sup_x4 > 0.0);
}

#[test]
fn reset_and_sample_rate_update_keep_state_clean() {
    let mut clipper = SoftClipperMono::from_defaults();
    assert!(clipper.set_sample_rate(96_000.0).is_ok());
    assert!(approx_eq(clipper.sample_rate_hz(), 96_000.0, 1.0e-9));
    assert_eq!(
        clipper.set_sample_rate(400_000.0).err(),
        Some(SoftClipperError::InvalidSampleRate)
    );

    let mut i = 0_usize;
    while i < 64 {
        let _ = clipper.process_sample(0.6);
        i += 1;
    }
    clipper.reset();
    assert_eq!(clipper.meter_snapshot().processed_samples, 0);
    let zero_out = clipper.process_sample(0.0);
    assert!(approx_eq(zero_out, 0.0, 1.0e-12));

    let mut stereo = SoftClipperStereo::from_defaults();
    assert!(stereo.set_sample_rate(88_200.0).is_ok());
    assert!(approx_eq(stereo.sample_rate_hz(), 88_200.0, 1.0e-9));
    stereo.reset();
    let (ol, or) = stereo.process_frame(0.0, 0.0);
    assert!(approx_eq(ol, 0.0, 1.0e-12));
    assert!(approx_eq(or, 0.0, 1.0e-12));
}
