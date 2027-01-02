use super::*;

fn sin_approx(phase_rad: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut x = phase_rad % two_pi;
    if x > PI {
        x -= two_pi;
    } else if x < -PI {
        x += two_pi;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1u32;
    while n <= 12 {
        term = -term * x2 / f64::from((2 * n) * (2 * n + 1));
        sum += term;
        n += 1;
    }
    sum
}

#[test]
fn test_math_helpers_accuracy() {
    assert!((atan_f64(0.0)).abs() < 1.0e-15);
    assert!((atan_f64(1.0) - core::f64::consts::FRAC_PI_4).abs() < 1.0e-12);
    assert!((atan_f64(-1.0) + core::f64::consts::FRAC_PI_4).abs() < 1.0e-12);
    assert!((atan_f64(1.0e6) - FRAC_PI_2).abs() < 1.0e-5);
    assert!((atan_f64(-1.0e6) + FRAC_PI_2).abs() < 1.0e-5);

    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-14);
    assert!((ln_f64(1.0)).abs() < 1.0e-14);
    assert!((ln_f64(exp_f64(2.5)) - 2.5).abs() < 1.0e-12);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((linear_to_db(db_to_linear(-6.0)) + 6.0).abs() < 1.0e-9);
    assert!((db_to_linear(-6.020_599_913_279_624) - 0.5).abs() < 1.0e-6);
}

#[test]
fn test_params_validation_and_chinese_messages() {
    let valid = ClipperParams::default();
    assert!(valid.validate().is_ok());

    let mut bad_sr = valid;
    bad_sr.sample_rate_hz = 100.0;
    let err = bad_sr.validate();
    assert_eq!(err, Err(ClipperError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(e.message().contains("采样率"));
    }

    let mut bad_drive = valid;
    bad_drive.drive_db = 48.0;
    assert_eq!(bad_drive.validate(), Err(ClipperError::InvalidDriveDb));

    let mut bad_thresh = valid;
    bad_thresh.threshold_db = 2.0;
    assert_eq!(bad_thresh.validate(), Err(ClipperError::InvalidThresholdDb));

    let mut bad_knee = valid;
    bad_knee.knee_width = 1.5;
    assert_eq!(bad_knee.validate(), Err(ClipperError::InvalidKneeWidth));

    let mut bad_blend = valid;
    bad_blend.curve_blend = -0.1;
    assert_eq!(bad_blend.validate(), Err(ClipperError::InvalidCurveBlend));

    let mut bad_dc = valid;
    bad_dc.dc_cutoff_hz = 0.2;
    assert_eq!(bad_dc.validate(), Err(ClipperError::InvalidDcCutoffHz));

    let mut bad_bias = valid;
    bad_bias.bias = 0.9;
    assert_eq!(bad_bias.validate(), Err(ClipperError::InvalidBias));

    let mut bad_mix = valid;
    bad_mix.mix = 1.2;
    assert_eq!(bad_mix.validate(), Err(ClipperError::InvalidMix));

    let mut bad_trim = valid;
    bad_trim.output_trim_db = -30.0;
    assert_eq!(bad_trim.validate(), Err(ClipperError::InvalidOutputTrimDb));
}

#[test]
fn test_odd_symmetry_and_bounds() {
    let thresh = 0.8;
    let knee = 0.4;
    let samples = [0.0, 0.1, 0.45, 0.65, 0.9, 1.2, 2.5, 10.0];
    for mode in [
        ClipCurveMode::Cubic,
        ClipCurveMode::Arctan,
        ClipCurveMode::Hybrid,
    ] {
        for &x in &samples {
            let pos = shape_sample(x, thresh, knee, mode, 0.5);
            let neg = shape_sample(-x, thresh, knee, mode, 0.5);
            assert!((pos + neg).abs() < 1.0e-12);
            assert!(pos.abs() <= thresh + 1.0e-12);
            assert!(neg.abs() <= thresh + 1.0e-12);
        }
    }
}

#[test]
fn test_linear_region_and_knee_continuity() {
    let thresh = 1.0;
    let knee = 0.5;
    let knee_start = 0.5;
    for mode in [
        ClipCurveMode::Cubic,
        ClipCurveMode::Arctan,
        ClipCurveMode::Hybrid,
    ] {
        let low = shape_sample(0.25, thresh, knee, mode, 0.5);
        assert!((low - 0.25).abs() < 1.0e-12);

        let just_below = shape_sample(knee_start - 1.0e-6, thresh, knee, mode, 0.5);
        let just_above = shape_sample(knee_start + 1.0e-6, thresh, knee, mode, 0.5);
        assert!((just_above - just_below).abs() < 1.0e-5);
        let slope = (just_above - just_below) / 2.0e-6;
        assert!((slope - 1.0).abs() < 1.0e-3);
    }
}

#[test]
fn test_monotonicity_across_range() {
    let thresh = 0.9;
    let knee = 0.4;
    for mode in [
        ClipCurveMode::Cubic,
        ClipCurveMode::Arctan,
        ClipCurveMode::Hybrid,
    ] {
        let mut prev = -1.0;
        let mut i = -200i32;
        while i <= 200 {
            let x = f64::from(i) * 0.02;
            let y = shape_sample(x, thresh, knee, mode, 0.4);
            assert!(y >= prev - 1.0e-12);
            prev = y;
            i += 1;
        }
    }
}

#[test]
fn test_dc_blocker_removes_constant_offset() {
    let mut params = ClipperParams::default();
    params.sample_rate_hz = 48_000.0;
    params.dc_block_enabled = true;
    params.dc_block_topology = DcBlockTopology::FirstOrder;
    params.dc_cutoff_hz = 20.0;
    params.threshold_db = 0.0;

    let mut ch = match SoftClipperChannel::new(params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut last = 0.0;
    for _ in 0..8_000 {
        last = ch.process_sample(0.4);
    }
    assert!(last.abs() < 0.01);

    params.dc_block_topology = DcBlockTopology::SecondOrder;
    assert!(ch.set_params(params).is_ok());
    ch.reset();
    let mut last_2nd = 0.0;
    for _ in 0..8_000 {
        last_2nd = ch.process_sample(0.4);
    }
    assert!(last_2nd.abs() < 0.002);
}

#[test]
fn test_sine_processing_and_telemetry() {
    let mut params = ClipperParams::default();
    params.drive_db = 9.0;
    params.threshold_db = -1.5;
    params.knee_width = 0.4;
    params.curve_mode = ClipCurveMode::Hybrid;
    params.curve_blend = 0.6;
    params.dc_block_enabled = true;
    params.bias = 0.1;

    let mut ch = match SoftClipperChannel::new(params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let freq = 1000.0;
    let sr = params.sample_rate_hz;
    let mut buf = [0.0f64; 2048];
    for (i, s) in buf.iter_mut().enumerate() {
        *s = 0.6 * sin_approx(2.0 * PI * freq * (i as f64) / sr);
    }
    ch.process_block(&mut buf);

    for &s in &buf {
        assert!(s.is_finite());
        assert!(s.abs() < 1.5);
    }

    let tel = ch.telemetry();
    assert_eq!(tel.total_samples, 2048);
    assert!(tel.knee_active_samples > 0);
    assert!(tel.max_gain_reduction_db > 0.0);
    assert!(tel.input_peak > 0.5);
}

#[test]
fn test_stereo_processor_and_channel_mismatch() {
    let params = ClipperParams::default();
    let mut stereo = match StereoSoftClipper::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (l, r) = stereo.process_frame(0.3, -0.3);
    assert!((l + r).abs() < 1.0e-12);

    let mut left_buf = [0.2f64; 16];
    let mut right_short = [0.2f64; 15];
    assert_eq!(
        stereo.process_block(&mut left_buf, &mut right_short),
        Err(ClipperError::ChannelMismatch)
    );

    let mut right_ok = [-0.2f64; 16];
    assert!(stereo.process_block(&mut left_buf, &mut right_ok).is_ok());
    assert_eq!(stereo.left_telemetry().total_samples, 17);
    assert_eq!(stereo.right_telemetry().total_samples, 17);
}
