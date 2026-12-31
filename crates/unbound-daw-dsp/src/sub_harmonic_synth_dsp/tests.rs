use super::*;

fn sine_wave(freq_hz: f32, sample_rate_hz: f32, index: usize) -> f32 {
    let phase = TAU * freq_hz * (index as f32) / sample_rate_hz;
    sin_f32(phase)
}

fn dft_magnitude(samples: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    for (i, &s) in samples.iter().enumerate() {
        let angle = TAU * freq_hz * (i as f32) / sample_rate_hz;
        re += s * cos_f32(angle);
        im -= s * sin_f32(angle);
    }
    let mag_sq = re * re + im * im;
    sqrt_local(mag_sq) / (samples.len() as f32)
}

fn sqrt_local(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x * 0.5;
    if g < 1.0e-6 {
        g = 1.0;
    }
    for _ in 0..16 {
        g = 0.5 * (g + x / g);
    }
    g
}

fn default_params() -> Result<SubHarmonicSynthParams, SubHarmonicSynthError> {
    SubHarmonicSynthParams::new_default(48_000.0)
}

#[test]
fn test_default_params_validate_and_construct() {
    let Ok(params) = default_params() else {
        assert!(false);
        return;
    };
    assert!(params.validate().is_ok());
    let dsp = SubHarmonicSynthDsp::new(params);
    assert!(dsp.is_ok());
}

#[test]
fn test_param_validation_rejects_invalid_values() {
    let Ok(base) = default_params() else {
        assert!(false);
        return;
    };

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        bad_sr.validate(),
        Err(SubHarmonicSynthError::InvalidSampleRate)
    );
    assert!(
        SubHarmonicSynthError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_cut = base;
    bad_cut.low_cutoff_hz = 200.0;
    bad_cut.high_cutoff_hz = 100.0;
    assert_eq!(
        bad_cut.validate(),
        Err(SubHarmonicSynthError::InvalidCutoffRange)
    );

    let mut bad_nyquist = base;
    bad_nyquist.high_cutoff_hz = 25_000.0;
    assert_eq!(
        bad_nyquist.validate(),
        Err(SubHarmonicSynthError::InvalidCutoffRange)
    );

    let mut bad_hp = base;
    bad_hp.highpass_hz = 2.0;
    assert_eq!(
        bad_hp.validate(),
        Err(SubHarmonicSynthError::InvalidHighpassHz)
    );

    let mut bad_gain = base;
    bad_gain.wet_gain = f32::NAN;
    assert_eq!(
        bad_gain.validate(),
        Err(SubHarmonicSynthError::InvalidMixGain)
    );

    let mut bad_drive = base;
    bad_drive.drive = 1.5;
    assert_eq!(
        bad_drive.validate(),
        Err(SubHarmonicSynthError::InvalidDrive)
    );

    let mut bad_env = base;
    bad_env.release_ms = 1.0;
    assert_eq!(
        bad_env.validate(),
        Err(SubHarmonicSynthError::InvalidEnvelopeTime)
    );

    let mut bad_gate = base;
    bad_gate.gate_threshold_db = 0.0;
    assert_eq!(
        bad_gate.validate(),
        Err(SubHarmonicSynthError::InvalidGateThreshold)
    );

    let mut bad_hyst = base;
    bad_hyst.hysteresis = -0.01;
    assert_eq!(
        bad_hyst.validate(),
        Err(SubHarmonicSynthError::InvalidHysteresis)
    );
}

#[test]
fn test_zero_crossing_divider_generates_sub_octave_energy() {
    let Ok(mut params) = default_params() else {
        assert!(false);
        return;
    };
    params.dry_gain = 0.0;
    params.wet_gain = 1.0;
    params.sub_one_octave_gain = 1.0;
    params.sub_two_octave_gain = 0.0;
    params.drive = 0.0;
    params.mode = SubHarmonicMode::OctaveDown;

    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    let sr = 48_000.0_f32;
    let mut out = [0.0_f32; 9_600];
    for (i, sample) in out.iter_mut().enumerate() {
        *sample = dsp.process_sample(sine_wave(100.0, sr, i) * 0.8);
    }

    let tel = dsp.telemetry();
    assert!(tel.gate_open);
    assert!(tel.zero_crossing_count >= 15);
    assert_eq!(tel.sub1_flip_count, tel.zero_crossing_count);
    assert!(tel.sub2_flip_count <= tel.sub1_flip_count / 2 + 1);

    let analysis = &out[4_800..];
    let mag_50 = dft_magnitude(analysis, 50.0, sr);
    let mag_100 = dft_magnitude(analysis, 100.0, sr);
    assert!(mag_50 > 0.05);
    assert!(mag_50 > mag_100 * 3.0);
}

#[test]
fn test_two_octaves_down_mode_generates_quarter_frequency() {
    let Ok(mut params) = default_params() else {
        assert!(false);
        return;
    };
    params.dry_gain = 0.0;
    params.wet_gain = 1.0;
    params.sub_one_octave_gain = 0.0;
    params.sub_two_octave_gain = 1.0;
    params.highpass_hz = 10.0;
    params.drive = 0.0;
    params.mode = SubHarmonicMode::TwoOctavesDown;

    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    let sr = 48_000.0_f32;
    let mut out = [0.0_f32; 19_200];
    for (i, sample) in out.iter_mut().enumerate() {
        *sample = dsp.process_sample(sine_wave(100.0, sr, i) * 0.8);
    }

    let analysis = &out[9_600..];
    let mag_25 = dft_magnitude(analysis, 25.0, sr);
    let mag_50 = dft_magnitude(analysis, 50.0, sr);
    assert!(mag_25 > 0.03);
    assert!(mag_25 > mag_50 * 2.0);
}

#[test]
fn test_half_wave_rectified_mode_is_finite_and_active() {
    let Ok(mut params) = default_params() else {
        assert!(false);
        return;
    };
    params.dry_gain = 0.0;
    params.wet_gain = 1.0;
    params.detection = DetectionMode::HalfWaveRectified;
    params.mode = SubHarmonicMode::DualSubBlend;

    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    let mut peak = 0.0_f32;
    for i in 0..4_800 {
        let y = dsp.process_sample(sine_wave(80.0, 48_000.0, i) * 0.7);
        assert!(is_finite_f32(y));
        peak = max_f32(peak, abs_f32(y));
    }
    assert!(peak > 0.02);
}

#[test]
fn test_gate_blocks_low_level_noise() {
    let Ok(mut params) = default_params() else {
        assert!(false);
        return;
    };
    params.dry_gain = 0.0;
    params.wet_gain = 1.0;
    params.gate_threshold_db = -30.0;

    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    for i in 0..2_000 {
        let y = dsp.process_sample(sine_wave(80.0, 48_000.0, i) * 0.001);
        assert_eq!(y, 0.0);
    }
    assert!(!dsp.telemetry().gate_open);
    assert_eq!(dsp.telemetry().zero_crossing_count, 0);
}

#[test]
fn test_bypass_passes_dry_signal() {
    let Ok(mut params) = default_params() else {
        assert!(false);
        return;
    };
    params.bypass = true;
    params.dry_gain = 0.2;
    params.wet_gain = 2.0;

    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    let x = 0.42_f32;
    assert_eq!(dsp.process_sample(x), x);
    assert_eq!(dsp.process_stereo_frame(0.3, -0.5), (0.3, -0.5));
}

#[test]
fn test_sanitizes_non_finite_inputs() {
    let Ok(params) = default_params() else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    let y_nan = dsp.process_sample(f32::NAN);
    let y_inf = dsp.process_sample(f32::INFINITY);
    let y_neg = dsp.process_sample(f32::NEG_INFINITY);
    assert!(is_finite_f32(y_nan));
    assert!(is_finite_f32(y_inf));
    assert!(is_finite_f32(y_neg));
    assert_eq!(dsp.telemetry().sanitized_non_finite_count, 3);
}

#[test]
fn test_stereo_in_place_and_length_mismatch() {
    let Ok(params) = default_params() else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };

    let mut left = [0.5_f32; 8];
    let mut right = [0.5_f32; 7];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right),
        Err(SubHarmonicSynthError::InvalidChannelLayout)
    );

    let mut l_ok = [0.0_f32; 64];
    let mut r_ok = [0.0_f32; 64];
    for i in 0..64 {
        let s = sine_wave(90.0, 48_000.0, i) * 0.6;
        l_ok[i] = s;
        r_ok[i] = s;
    }
    assert!(dsp.process_stereo_in_place(&mut l_ok, &mut r_ok).is_ok());
    for i in 0..64 {
        assert_eq!(l_ok[i], r_ok[i]);
    }
}

#[test]
fn test_reset_clears_state_and_telemetry() {
    let Ok(params) = default_params() else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = SubHarmonicSynthDsp::new(params) else {
        assert!(false);
        return;
    };
    for i in 0..2_000 {
        let _ = dsp.process_sample(sine_wave(100.0, 48_000.0, i) * 0.8);
    }
    assert!(dsp.telemetry().zero_crossing_count > 0);
    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.zero_crossing_count, 0);
    assert_eq!(tel.sub1_flip_count, 0);
    assert_eq!(tel.sub2_flip_count, 0);
    assert_eq!(tel.output_peak, 0.0);
    assert!(!tel.gate_open);
}

#[test]
fn test_pure_core_math_accuracy() {
    assert!(abs_f32(sin_f32(0.0)) < 1.0e-5);
    assert!(abs_f32(sin_f32(PI * 0.5) - 1.0) < 1.0e-5);
    assert!(abs_f32(cos_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(exp_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(tanh_f32(0.0)) < 1.0e-5);
    assert!(abs_f32(db_to_linear_f32(0.0) - 1.0) < 1.0e-4);
    assert!(abs_f32(db_to_linear_f32(-6.0) - 0.501_187) < 2.0e-3);
}
