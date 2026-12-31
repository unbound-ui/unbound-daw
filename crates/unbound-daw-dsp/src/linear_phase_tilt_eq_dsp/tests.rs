use super::*;

#[test]
fn rejects_invalid_sample_rate_and_returns_chinese_error() {
    let params = TiltEqParams::default();
    let err = SymmetricTiltEqDsp::new(0.0, params).err();
    assert_eq!(err, Some(TiltEqError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.as_str().contains("采样率无效"));
    }

    assert_eq!(
        SymmetricTiltEqDsp::new(f64::NAN, params).err(),
        Some(TiltEqError::InvalidSampleRate)
    );
    assert_eq!(
        SymmetricTiltEqDsp::new(1_000_000.0, params).err(),
        Some(TiltEqError::InvalidSampleRate)
    );
}

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let base = TiltEqParams::default();

    let mut bad_pivot = base;
    bad_pivot.pivot_hz = 10.0;
    assert_eq!(
        SymmetricTiltEqDsp::new(48_000.0, bad_pivot).err(),
        Some(TiltEqError::InvalidPivotFrequency)
    );

    let mut high_pivot = base;
    high_pivot.pivot_hz = 4_000.0;
    assert_eq!(
        SymmetricTiltEqDsp::new(8_000.0, high_pivot).err(),
        Some(TiltEqError::InvalidPivotFrequency)
    );

    let mut bad_tilt = base;
    bad_tilt.tilt_db = 18.0;
    assert_eq!(
        SymmetricTiltEqDsp::new(48_000.0, bad_tilt).err(),
        Some(TiltEqError::InvalidTiltGain)
    );

    let mut bad_slope = base;
    bad_slope.slope = 2.0;
    assert_eq!(
        SymmetricTiltEqDsp::new(48_000.0, bad_slope).err(),
        Some(TiltEqError::InvalidSlope)
    );

    let mut bad_trim = base;
    bad_trim.output_trim_db = f64::INFINITY;
    assert_eq!(
        SymmetricTiltEqDsp::new(48_000.0, bad_trim).err(),
        Some(TiltEqError::InvalidOutputTrim)
    );

    let mut bad_smooth = base;
    bad_smooth.smoothing_ms = 0.0;
    assert_eq!(
        SymmetricTiltEqDsp::new(48_000.0, bad_smooth).err(),
        Some(TiltEqError::InvalidSmoothingTime)
    );

    let mut bad_fade = base;
    bad_fade.bypass_fade_ms = 500.0;
    assert_eq!(
        SymmetricTiltEqDsp::new(48_000.0, bad_fade).err(),
        Some(TiltEqError::InvalidBypassFadeTime)
    );

    let all_errors = [
        TiltEqError::InvalidSampleRate,
        TiltEqError::InvalidPivotFrequency,
        TiltEqError::InvalidTiltGain,
        TiltEqError::InvalidSlope,
        TiltEqError::InvalidOutputTrim,
        TiltEqError::InvalidSmoothingTime,
        TiltEqError::InvalidBypassFadeTime,
        TiltEqError::ChannelMismatch,
    ];
    for item in all_errors {
        assert!(!item.as_str().is_empty());
        assert!(item.as_str().bytes().any(|b| b >= 0x80));
    }
}

#[test]
fn zero_tilt_is_bit_accurate_unity_response() {
    let params = TiltEqParams {
        pivot_hz: 1_000.0,
        tilt_db: 0.0,
        slope: 1.0,
        output_trim_db: 0.0,
        ..TiltEqParams::default()
    };
    let dsp = match SymmetricTiltEqDsp::new(48_000.0, params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    assert_eq!(dsp.low_shelf_coeffs(), BiquadCoeffs::identity());
    assert_eq!(dsp.high_shelf_coeffs(), BiquadCoeffs::identity());

    let freqs = [60.0, 250.0, 1_000.0, 4_000.0, 12_000.0];
    for freq in freqs {
        assert!(abs_f64(dsp.magnitude_response_db(freq)) < 1.0e-9);
    }
}

#[test]
fn positive_and_negative_tilt_are_symmetric_around_pivot() {
    let pos_params = TiltEqParams {
        pivot_hz: 1_000.0,
        tilt_db: 6.0,
        slope: 1.0,
        output_trim_db: 0.0,
        ..TiltEqParams::default()
    };
    let neg_params = TiltEqParams {
        tilt_db: -6.0,
        ..pos_params
    };

    let pos = match SymmetricTiltEqDsp::new(48_000.0, pos_params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };
    let neg = match SymmetricTiltEqDsp::new(48_000.0, neg_params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let pivot_pos_db = pos.magnitude_response_db(1_000.0);
    let pivot_neg_db = neg.magnitude_response_db(1_000.0);
    assert!(abs_f64(pivot_pos_db) < 0.05);
    assert!(abs_f64(pivot_neg_db) < 0.05);

    let low_pos = pos.magnitude_response_db(100.0);
    let high_pos = pos.magnitude_response_db(10_000.0);
    assert!(low_pos < -2.0);
    assert!(high_pos > 2.0);

    let freqs = [
        63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
    ];
    for freq in freqs {
        let sum = pos.magnitude_response_db(freq) + neg.magnitude_response_db(freq);
        assert!(abs_f64(sum) < 1.0e-6);
    }
}

#[test]
fn adjustable_pivot_shifts_unity_crossover_frequency() {
    let low_pivot = TiltEqParams {
        pivot_hz: 400.0,
        tilt_db: 8.0,
        ..TiltEqParams::default()
    };
    let high_pivot = TiltEqParams {
        pivot_hz: 4_000.0,
        tilt_db: 8.0,
        ..TiltEqParams::default()
    };

    let eq_low = match SymmetricTiltEqDsp::new(48_000.0, low_pivot) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };
    let eq_high = match SymmetricTiltEqDsp::new(48_000.0, high_pivot) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    assert!(abs_f64(eq_low.magnitude_response_db(400.0)) < 0.05);
    assert!(abs_f64(eq_high.magnitude_response_db(4_000.0)) < 0.05);
    assert!(eq_low.magnitude_response_db(1_000.0) > eq_high.magnitude_response_db(1_000.0));
}

#[test]
fn gain_smoothing_ramps_gradually_without_instant_jump() {
    let params = TiltEqParams {
        pivot_hz: 1_000.0,
        tilt_db: 0.0,
        smoothing_ms: 20.0,
        ..TiltEqParams::default()
    };
    let mut dsp = match SymmetricTiltEqDsp::new(48_000.0, params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    assert_eq!(dsp.set_tilt_db(10.0), Ok(()));
    assert_eq!(dsp.telemetry().current_tilt_db, 0.0);

    let _ = dsp.process_sample(0, 0.5);
    let after_one = dsp.telemetry().current_tilt_db;
    assert!(after_one > 0.0 && after_one < 1.0);

    let mut idx = 0;
    while idx < 16_000 {
        let _ = dsp.process_sample(0, 0.0);
        idx += 1;
    }
    let settled = dsp.telemetry().current_tilt_db;
    assert!(abs_f64(settled - 10.0) < 0.01);
}

#[test]
fn bypass_crossfade_ramps_cleanly_to_dry_and_back() {
    let params = TiltEqParams {
        pivot_hz: 1_000.0,
        tilt_db: 12.0,
        output_trim_db: -6.0,
        bypass_fade_ms: 5.0,
        bypassed: false,
        ..TiltEqParams::default()
    };
    let mut dsp = match SymmetricTiltEqDsp::new(48_000.0, params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    assert_eq!(dsp.telemetry().bypass_mix, 0.0);
    dsp.set_bypassed(true);

    let mut idx = 0;
    while idx < 120 {
        let _ = dsp.process_sample(0, 0.25);
        idx += 1;
    }
    let mid_mix = dsp.telemetry().bypass_mix;
    assert!(mid_mix > 0.2 && mid_mix < 0.8);

    idx = 0;
    while idx < 240 {
        let _ = dsp.process_sample(0, 0.25);
        idx += 1;
    }
    assert_eq!(dsp.telemetry().bypass_mix, 1.0);
    let dry_out = dsp.process_sample(0, 0.375);
    assert!(abs_f32(dry_out - 0.375) < 1.0e-6);

    dsp.set_bypassed(false);
    idx = 0;
    while idx < 400 {
        let _ = dsp.process_sample(0, 0.25);
        idx += 1;
    }
    assert_eq!(dsp.telemetry().bypass_mix, 0.0);
}

#[test]
fn sanitizes_nan_inf_and_denormal_inputs() {
    let params = TiltEqParams {
        pivot_hz: 1_000.0,
        tilt_db: 6.0,
        ..TiltEqParams::default()
    };
    let mut dsp = match SymmetricTiltEqDsp::new(48_000.0, params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let samples = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30_f32,
        -1.0e-30_f32,
        0.5_f32,
        0.0_f32,
    ];
    for sample in samples {
        let out = dsp.process_sample(0, sample);
        assert!(out.is_finite());
    }
    assert!(dsp.telemetry().sanitized_input_events >= 3);
    assert_eq!(flush_denormal_f32(1.0e-30_f32), 0.0);
    assert_eq!(flush_denormal_f64(1.0e-30_f64), 0.0);
}

#[test]
fn stereo_in_place_checks_channel_lengths_and_processes_symmetrically() {
    let params = TiltEqParams {
        pivot_hz: 1_200.0,
        tilt_db: -4.0,
        ..TiltEqParams::default()
    };
    let mut dsp = match SymmetricTiltEqDsp::new(48_000.0, params) {
        Ok(instance) => instance,
        Err(_) => return assert!(false),
    };

    let mut left_short = [0.1_f32; 4];
    let mut right_long = [0.1_f32; 8];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left_short, &mut right_long),
        Err(TiltEqError::ChannelMismatch)
    );

    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 64];
    left[0] = 0.8;
    right[0] = 0.8;
    assert_eq!(dsp.process_stereo_in_place(&mut left, &mut right), Ok(()));

    let mut idx = 0;
    while idx < left.len() {
        assert!(abs_f32(left[idx] - right[idx]) < 1.0e-7);
        assert!(left[idx].is_finite());
        idx += 1;
    }
}

#[test]
fn core_math_helpers_match_expected_values() {
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-12);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-12);
    assert!(abs_f64(pow10_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(pow10_f64(1.0) - 10.0) < 1.0e-11);
    let (s, c) = sin_cos_f64(PI * 0.5);
    assert!(abs_f64(s - 1.0) < 1.0e-12);
    assert!(abs_f64(c) < 1.0e-12);
}
