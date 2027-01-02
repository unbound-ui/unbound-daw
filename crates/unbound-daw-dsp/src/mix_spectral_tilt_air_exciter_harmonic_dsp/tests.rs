use super::*;

fn sine_sample(sample_rate: f64, freq_hz: f64, idx: usize) -> f64 {
    let phase = 2.0 * PI * freq_hz * (idx as f64) / sample_rate;
    sin_cos_f64(phase).0
}

#[test]
fn rejects_invalid_sample_rate_with_chinese_error() {
    let params = AirExciterParams::default();
    let err = match SpectralTiltAirExciter::new(4_000.0, params) {
        Err(e) => e,
        Ok(_) => return assert!(false),
    };
    assert_eq!(err, AirExciterError::InvalidSampleRate);
    assert!(err.as_str().contains("采样率"));
}

#[test]
fn rejects_invalid_parameters() {
    let sr = 48_000.0;
    let mut p = AirExciterParams::default();
    p.highpass_hz = 24_500.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidHighPassFreq));

    p = AirExciterParams::default();
    p.air_shelf_hz = 24_500.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidAirShelfFreq));

    p = AirExciterParams::default();
    p.sibilance_low_hz = 9_000.0;
    p.sibilance_high_hz = 6_000.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidSibilanceBand));

    p = AirExciterParams::default();
    p.drive_db = 30.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidDrive));

    p = AirExciterParams::default();
    p.air_tilt_db = 20.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidTilt));

    p = AirExciterParams::default();
    p.even_odd_mix = 1.5;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidEvenOddMix));

    p = AirExciterParams::default();
    p.mix = -0.1;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidMix));

    p = AirExciterParams::default();
    p.ceiling_db = 1.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidCeiling));

    p = AirExciterParams::default();
    p.deesser_threshold_db = -70.0;
    assert_eq!(
        p.validate(sr),
        Err(AirExciterError::InvalidDeEsserThreshold)
    );

    p = AirExciterParams::default();
    p.deesser_ratio = 0.5;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidDeEsserRatio));

    p = AirExciterParams::default();
    p.deesser_attack_ms = 0.0;
    assert_eq!(p.validate(sr), Err(AirExciterError::InvalidDeEsserTimes));
}

#[test]
fn silence_stays_silent_and_finite() {
    let params = AirExciterParams::default();
    let mut dsp = match SpectralTiltAirExciter::new(48_000.0, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut i = 0;
    while i < 256 {
        let out = dsp.process_frame_metrics(0.0, 0.0);
        assert!(out.left.is_finite());
        assert!(out.right.is_finite());
        assert!(abs_f64(out.left) < 1.0e-12);
        assert!(abs_f64(out.right) < 1.0e-12);
        assert!(out.sibilance_reduction_db < 1.0e-12);
        assert!(!out.soft_limited);
        i += 1;
    }
}

#[test]
fn non_finite_inputs_are_sanitized() {
    let params = AirExciterParams::default();
    let mut dsp = match SpectralTiltAirExciter::new(48_000.0, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let (l, r) = dsp.process_sample(f64::NAN, f64::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    let (l2, r2) = dsp.process_sample(f64::NEG_INFINITY, 0.25);
    assert!(l2.is_finite());
    assert!(r2.is_finite());
}

#[test]
fn generates_high_frequency_harmonic_energy() {
    let sr = 48_000.0;
    let mut params = AirExciterParams::default();
    params.mix = 0.8;
    params.drive_db = 12.0;
    params.even_odd_mix = 0.5;
    let mut dsp = match SpectralTiltAirExciter::new(sr, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let mut total_energy = 0.0;
    let mut i = 0;
    while i < 1024 {
        let x = 0.35 * sine_sample(sr, 6_000.0, i);
        let frame = dsp.process_frame_metrics(x, x);
        if i >= 256 {
            total_energy += frame.harmonic_energy;
        }
        i += 1;
    }
    assert!(total_energy / 768.0 > 0.02);
}

#[test]
fn sibilance_protector_ducks_loud_sibilant_tone() {
    let sr = 48_000.0;
    let mut params = AirExciterParams::default();
    params.sibilance_low_hz = 5_000.0;
    params.sibilance_high_hz = 9_000.0;
    params.deesser_threshold_db = -30.0;
    params.deesser_ratio = 6.0;
    params.deesser_attack_ms = 1.0;
    let mut dsp = match SpectralTiltAirExciter::new(sr, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let mut max_reduction = 0.0;
    let mut i = 0;
    while i < 2048 {
        let x = 0.6 * sine_sample(sr, 6_800.0, i);
        let frame = dsp.process_frame_metrics(x, x);
        if frame.sibilance_reduction_db > max_reduction {
            max_reduction = frame.sibilance_reduction_db;
        }
        i += 1;
    }
    assert!(max_reduction > 3.0);
}

#[test]
fn soft_limiter_strictly_bounds_output_to_ceiling() {
    let sr = 48_000.0;
    let mut params = AirExciterParams::default();
    params.ceiling_db = -3.0;
    params.drive_db = 18.0;
    params.mix = 1.0;
    let ceiling_lin = db_to_linear(-3.0);
    let mut dsp = match SpectralTiltAirExciter::new(sr, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let mut saw_limited = false;
    let mut i = 0;
    while i < 1024 {
        let x = 3.5 * sine_sample(sr, 4_000.0, i);
        let frame = dsp.process_frame_metrics(x, -x);
        assert!(abs_f64(frame.left) <= ceiling_lin + 1.0e-12);
        assert!(abs_f64(frame.right) <= ceiling_lin + 1.0e-12);
        if frame.soft_limited {
            saw_limited = true;
        }
        i += 1;
    }
    assert!(saw_limited);
}

#[test]
fn stereo_block_validates_lengths_and_matches_sample_processing() {
    let sr = 48_000.0;
    let params = AirExciterParams::default();
    let mut dsp_a = match SpectralTiltAirExciter::new(sr, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut dsp_b = match SpectralTiltAirExciter::new(sr, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let mut bad_l = [0.0; 8];
    let mut bad_r = [0.0; 4];
    assert_eq!(
        dsp_a.process_stereo_block(&mut bad_l, &mut bad_r),
        Err(AirExciterError::InvalidBufferLength)
    );

    let mut l = [0.0; 64];
    let mut r = [0.0; 64];
    let mut i = 0;
    while i < 64 {
        l[i] = 0.25 * sine_sample(sr, 1_500.0, i);
        r[i] = -0.25 * sine_sample(sr, 7_500.0, i);
        i += 1;
    }

    assert_eq!(dsp_a.process_stereo_block(&mut l, &mut r), Ok(()));

    let mut j = 0;
    while j < 64 {
        let sl = 0.25 * sine_sample(sr, 1_500.0, j);
        let sr_v = -0.25 * sine_sample(sr, 7_500.0, j);
        let (ol, or) = dsp_b.process_sample(sl, sr_v);
        assert!(abs_f64(l[j] - ol) < 1.0e-12);
        assert!(abs_f64(r[j] - or) < 1.0e-12);
        j += 1;
    }
}

#[test]
fn reset_restores_deterministic_initial_state() {
    let sr = 48_000.0;
    let params = AirExciterParams::default();
    let mut dsp = match SpectralTiltAirExciter::new(sr, params) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let first = dsp.process_sample(0.4, -0.2);
    let mut i = 0;
    while i < 128 {
        let _ = dsp.process_sample(sine_sample(sr, 5_500.0, i), sine_sample(sr, 9_200.0, i));
        i += 1;
    }
    dsp.reset();
    let second = dsp.process_sample(0.4, -0.2);
    assert!(abs_f64(first.0 - second.0) < 1.0e-12);
    assert!(abs_f64(first.1 - second.1) < 1.0e-12);
}

#[test]
fn adaa_odd_and_even_exciters_handle_tiny_deltas_cleanly() {
    let mut exc = AdaaHarmonicExciter::new(0.6);
    let _ = exc.process(0.5, 2.0, 0.5);
    let a = exc.process(0.5, 2.0, 0.5);
    let b = exc.process(0.5 + 1.0e-7, 2.0, 0.5);
    assert!(a.is_finite());
    assert!(b.is_finite());
    assert!(abs_f64(a - b) < 1.0e-5);
}
