use core::f32::consts::PI;

use super::{
    AcousticCalibrationEngine, BiquadCoeffs, CalibrationBandSpec, CalibrationDspError,
    CalibrationEngineConfig, CalibrationFilterKind, ChannelAlignmentParams, FractionalDelayLine,
    MAX_CASCADE_BANDS, MAX_DELAY_SAMPLES, SAFETY_CEILING_LINEAR, compute_safe_preamp_db,
    db_to_linear, design_biquad_coeffs, linear_to_db, sample_magnitude_db, sample_phase_rad,
    sanitize_f32, validate_sample_rate,
};

fn find_peak_index(samples: &[f32]) -> (usize, f32) {
    let mut best_idx = 0usize;
    let mut best_val = 0.0_f32;
    for (idx, val) in samples.iter().enumerate() {
        let abs = val.abs();
        if abs > best_val {
            best_val = abs;
            best_idx = idx;
        }
    }
    (best_idx, best_val)
}

#[test]
fn rejects_invalid_sample_rates() {
    for bad in [
        0.0_f32,
        -48_000.0,
        4_000.0,
        500_000.0,
        f32::NAN,
        f32::INFINITY,
    ] {
        let err = validate_sample_rate(bad);
        assert!(matches!(
            err,
            Err(CalibrationDspError::InvalidSampleRate(_))
        ));
    }
    assert!(validate_sample_rate(48_000.0).is_ok());
}

#[test]
fn rejects_invalid_band_count() {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.band_count = MAX_CASCADE_BANDS + 1;
    let err = AcousticCalibrationEngine::try_new(&config);
    assert_eq!(
        err.err(),
        Some(CalibrationDspError::InvalidBandCount(MAX_CASCADE_BANDS + 1))
    );
}

#[test]
fn rejects_delay_out_of_range() {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.left_alignment.delay_samples = MAX_DELAY_SAMPLES as f32;
    let err = AcousticCalibrationEngine::try_new(&config);
    assert!(matches!(
        err,
        Err(CalibrationDspError::DelayOutOfRange { .. })
    ));

    config.left_alignment.delay_samples = -1.0;
    let err2 = AcousticCalibrationEngine::try_new(&config);
    assert!(matches!(
        err2,
        Err(CalibrationDspError::DelayOutOfRange { .. })
    ));
}

#[test]
fn rejects_non_finite_parameters() {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.preamp_linear = f32::NAN;
    assert_eq!(
        AcousticCalibrationEngine::try_new(&config).err(),
        Some(CalibrationDspError::NonFiniteParameter)
    );

    let mut config2 = CalibrationEngineConfig::flat(48_000.0);
    config2.right_alignment.trim_linear = f32::INFINITY;
    assert_eq!(
        AcousticCalibrationEngine::try_new(&config2).err(),
        Some(CalibrationDspError::NonFiniteParameter)
    );
}

#[test]
fn rejects_block_length_mismatch() -> Result<(), CalibrationDspError> {
    let mut engine = AcousticCalibrationEngine::try_new(&CalibrationEngineConfig::flat(48_000.0))?;
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 7];
    let err = engine.process_stereo_block(&mut left, &mut right);
    assert_eq!(
        err,
        Err(CalibrationDspError::BlockLengthMismatch { left: 8, right: 7 })
    );
    Ok(())
}

#[test]
fn rejects_invalid_filter_spec_with_band_index() {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.band_count = 2;
    config.bands[0] = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 1_000.0,
        gain_db: 3.0,
        q: 1.0,
        enabled: true,
    };
    config.bands[1] = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 24_000.0,
        gain_db: 3.0,
        q: 1.0,
        enabled: true,
    };
    assert_eq!(
        AcousticCalibrationEngine::try_new(&config).err(),
        Some(CalibrationDspError::InvalidFilterSpec(1))
    );
}

#[test]
fn bypass_band_is_identity() -> Result<(), CalibrationDspError> {
    let spec = CalibrationBandSpec::bypass();
    let c = design_biquad_coeffs(spec, 48_000.0)?;
    assert_eq!(c, BiquadCoeffs::identity());
    assert!(sample_magnitude_db(&[c], 1_000.0, 48_000.0).abs() < 1.0e-5);
    assert!(sample_phase_rad(&[c], 1_000.0, 48_000.0).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn peak_filter_center_dc_and_nyquist_accuracy() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0_f32;
    let spec = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 1_000.0,
        gain_db: 6.0,
        q: 2.0,
        enabled: true,
    };
    let c = design_biquad_coeffs(spec, sr)?;
    let dc_db = sample_magnitude_db(&[c], 0.0, sr);
    let center_db = sample_magnitude_db(&[c], 1_000.0, sr);
    let nyq_db = sample_magnitude_db(&[c], sr * 0.5, sr);

    assert!(dc_db.abs() < 0.05, "dc_db={dc_db}");
    assert!((center_db - 6.0).abs() < 0.05, "center_db={center_db}");
    assert!(nyq_db.abs() < 0.05, "nyq_db={nyq_db}");
    Ok(())
}

#[test]
fn low_shelf_and_high_shelf_gains_match_spec() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0_f32;
    let low_shelf = CalibrationBandSpec {
        kind: CalibrationFilterKind::LowShelf,
        freq_hz: 200.0,
        gain_db: -4.5,
        q: 0.707_106_77,
        enabled: true,
    };
    let high_shelf = CalibrationBandSpec {
        kind: CalibrationFilterKind::HighShelf,
        freq_hz: 8_000.0,
        gain_db: 5.0,
        q: 0.707_106_77,
        enabled: true,
    };
    let ls = design_biquad_coeffs(low_shelf, sr)?;
    let hs = design_biquad_coeffs(high_shelf, sr)?;
    assert!((sample_magnitude_db(&[ls], 0.0, sr) - (-4.5)).abs() < 0.05);
    assert!(sample_magnitude_db(&[ls], sr * 0.5, sr).abs() < 0.05);
    assert!(sample_magnitude_db(&[hs], 0.0, sr).abs() < 0.05);
    assert!((sample_magnitude_db(&[hs], sr * 0.5, sr) - 5.0).abs() < 0.05);
    Ok(())
}

#[test]
fn low_pass_and_high_pass_responses_behave_properly() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0_f32;
    let lp = CalibrationBandSpec {
        kind: CalibrationFilterKind::LowPass,
        freq_hz: 2_000.0,
        gain_db: 0.0,
        q: 0.707_106_77,
        enabled: true,
    };
    let hp = CalibrationBandSpec {
        kind: CalibrationFilterKind::HighPass,
        freq_hz: 2_000.0,
        gain_db: 0.0,
        q: 0.707_106_77,
        enabled: true,
    };
    let lp_c = design_biquad_coeffs(lp, sr)?;
    let hp_c = design_biquad_coeffs(hp, sr)?;
    assert!(sample_magnitude_db(&[lp_c], 0.0, sr).abs() < 0.05);
    assert!((sample_magnitude_db(&[lp_c], 2_000.0, sr) - (-3.010_3)).abs() < 0.05);
    assert!(sample_magnitude_db(&[lp_c], 20_000.0, sr) < -30.0);
    assert!(sample_magnitude_db(&[hp_c], sr * 0.5, sr).abs() < 0.05);
    assert!((sample_magnitude_db(&[hp_c], 2_000.0, sr) - (-3.010_3)).abs() < 0.05);
    assert!(sample_magnitude_db(&[hp_c], 20.0, sr) < -60.0);
    Ok(())
}

#[test]
fn sine_steady_state_gain_matches_sampled_magnitude() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0_f32;
    let freq = 1_500.0_f32;
    let mut config = CalibrationEngineConfig::flat(sr);
    config.band_count = 1;
    config.bands[0] = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: freq,
        gain_db: 4.0,
        q: 1.5,
        enabled: true,
    };
    config.safety_limiter_enabled = false;
    let mut engine = AcousticCalibrationEngine::try_new(&config)?;
    let expected_db = engine.sample_response_db(freq);

    let total_frames = 4096usize;
    let mut peak_steady = 0.0_f32;
    for i in 0..total_frames {
        let s = 0.25 * (2.0 * PI * freq * (i as f32) / sr).sin();
        let (out_l, _out_r, _san, _lim) = engine.process_sample_pair(s, s);
        if i >= 2048 {
            peak_steady = peak_steady.max(out_l.abs());
        }
    }
    let measured_db = linear_to_db(peak_steady / 0.25);
    assert!(
        (measured_db - expected_db).abs() < 0.1,
        "measured_db={measured_db}, expected_db={expected_db}"
    );
    Ok(())
}

#[test]
fn fractional_delay_impulse_arrival_and_interpolation() {
    let mut dl = FractionalDelayLine::new();
    let mut out_int = [0.0_f32; 32];
    for (i, slot) in out_int.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (y, _san) = dl.process_sample(x, 12.0);
        *slot = y;
    }
    let (peak_idx, peak_val) = find_peak_index(&out_int);
    assert_eq!(peak_idx, 12);
    assert!((peak_val - 1.0).abs() < 1.0e-6);

    dl.reset();
    let mut out_frac = [0.0_f32; 32];
    for (i, slot) in out_frac.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (y, _san) = dl.process_sample(x, 7.25);
        *slot = y;
    }
    assert!((out_frac[7] - 0.75).abs() < 1.0e-6);
    assert!((out_frac[8] - 0.25).abs() < 1.0e-6);
    let weighted_pos = 7.0 * out_frac[7] + 8.0 * out_frac[8];
    assert!((weighted_pos - 7.25).abs() < 0.01);
}

#[test]
fn phase_inversion_and_channel_trim_apply_independently() -> Result<(), CalibrationDspError> {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.left_alignment = ChannelAlignmentParams {
        delay_samples: 0.0,
        phase_invert: true,
        trim_linear: 0.5,
    };
    config.right_alignment = ChannelAlignmentParams {
        delay_samples: 0.0,
        phase_invert: false,
        trim_linear: 0.25,
    };
    let mut engine = AcousticCalibrationEngine::try_new(&config)?;
    let (out_l, out_r, san, lim) = engine.process_sample_pair(0.8, 0.8);
    assert!(!san);
    assert!(!lim);
    assert!((out_l - (-0.4)).abs() < 1.0e-6);
    assert!((out_r - 0.2).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn sanitizes_nan_inf_and_denormal_inputs() -> Result<(), CalibrationDspError> {
    let mut engine = AcousticCalibrationEngine::try_new(&CalibrationEngineConfig::flat(48_000.0))?;
    let mut left = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.0];
    let mut right = [0.25, 0.0, 0.25, -1.0e-30, 0.5];
    let tel = engine.process_stereo_block(&mut left, &mut right)?;
    for s in left.iter().chain(right.iter()) {
        assert!(s.is_finite());
    }
    assert_eq!(left[0], 0.0);
    assert_eq!(left[1], 0.0);
    assert_eq!(left[2], 0.0);
    assert_eq!(left[3], 0.0);
    assert_eq!(right[3], 0.0);
    assert_eq!(tel.sanitized_count, 4);

    let (cleaned, flagged) = sanitize_f32(0.0);
    assert_eq!(cleaned, 0.0);
    assert!(!flagged);
    Ok(())
}

#[test]
fn safety_limiter_clamps_overload_samples() -> Result<(), CalibrationDspError> {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.preamp_linear = 4.0;
    config.safety_limiter_enabled = true;
    let mut engine = AcousticCalibrationEngine::try_new(&config)?;
    let mut left = [0.5_f32, -0.5, 0.1, 0.9];
    let mut right = [0.1_f32, 0.1, -0.8, 0.1];
    let tel = engine.process_stereo_block(&mut left, &mut right)?;
    for s in left.iter().chain(right.iter()) {
        assert!(s.abs() <= SAFETY_CEILING_LINEAR);
    }
    assert_eq!(tel.limited_samples, 4);
    assert!((tel.peak_out - SAFETY_CEILING_LINEAR).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn global_bypass_passes_through_clean_signal() -> Result<(), CalibrationDspError> {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.global_bypass = true;
    config.preamp_linear = 2.0;
    config.band_count = 1;
    config.bands[0] = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 1_000.0,
        gain_db: 12.0,
        q: 1.0,
        enabled: true,
    };
    config.left_alignment = ChannelAlignmentParams {
        delay_samples: 10.0,
        phase_invert: true,
        trim_linear: 0.1,
    };
    let mut engine = AcousticCalibrationEngine::try_new(&config)?;
    let mut left = [0.1_f32, -0.25, 0.75, 0.0];
    let mut right = [-0.4_f32, 0.3, -0.1, 0.5];
    let orig_l = left;
    let orig_r = right;
    let tel = engine.process_stereo_block(&mut left, &mut right)?;
    for i in 0..left.len() {
        assert!((left[i] - orig_l[i]).abs() < 1.0e-6);
        assert!((right[i] - orig_r[i]).abs() < 1.0e-6);
    }
    assert_eq!(tel.limited_samples, 0);
    assert_eq!(engine.sample_response_db(1_000.0), 0.0);
    Ok(())
}

#[test]
fn reset_state_yields_bit_exact_determinism() -> Result<(), CalibrationDspError> {
    let mut config = CalibrationEngineConfig::flat(48_000.0);
    config.band_count = 2;
    config.bands[0] = CalibrationBandSpec {
        kind: CalibrationFilterKind::LowShelf,
        freq_hz: 120.0,
        gain_db: 3.5,
        q: 0.707_106_77,
        enabled: true,
    };
    config.bands[1] = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 3_500.0,
        gain_db: -4.0,
        q: 2.5,
        enabled: true,
    };
    config.left_alignment.delay_samples = 3.5;
    config.right_alignment.delay_samples = 5.25;
    let mut engine = AcousticCalibrationEngine::try_new(&config)?;

    let input_l: [f32; 64] = core::array::from_fn(|i| (i as f32 * 0.13).sin() * 0.5);
    let input_r: [f32; 64] = core::array::from_fn(|i| (i as f32 * 0.21).cos() * 0.5);

    let mut run1_l = input_l;
    let mut run1_r = input_r;
    let mut run2_l = input_l;
    let mut run2_r = input_r;

    engine.process_stereo_block(&mut run1_l, &mut run1_r)?;
    engine.reset_state();
    engine.process_stereo_block(&mut run2_l, &mut run2_r)?;

    for i in 0..64 {
        assert_eq!(run1_l[i].to_bits(), run2_l[i].to_bits());
        assert_eq!(run1_r[i].to_bits(), run2_r[i].to_bits());
    }
    Ok(())
}

#[test]
fn compute_safe_preamp_db_prevents_boost_clipping() -> Result<(), CalibrationDspError> {
    let bands = [
        CalibrationBandSpec {
            kind: CalibrationFilterKind::LowShelf,
            freq_hz: 100.0,
            gain_db: 5.5,
            q: 0.707_106_77,
            enabled: true,
        },
        CalibrationBandSpec {
            kind: CalibrationFilterKind::Peak,
            freq_hz: 4_000.0,
            gain_db: -3.0,
            q: 2.0,
            enabled: true,
        },
    ];
    let preamp_db = compute_safe_preamp_db(&bands, 48_000.0)?;
    assert!(preamp_db <= 0.0);
    assert!(preamp_db >= -24.0);
    assert!((preamp_db - (-5.5)).abs() < 0.25, "preamp_db={preamp_db}");

    let cut_only = [CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 2_000.0,
        gain_db: -6.0,
        q: 1.0,
        enabled: true,
    }];
    assert_eq!(compute_safe_preamp_db(&cut_only, 48_000.0), Ok(0.0));
    Ok(())
}

#[test]
fn apply_config_updates_engine_live_and_preserves_on_error() -> Result<(), CalibrationDspError> {
    let mut engine = AcousticCalibrationEngine::try_new(&CalibrationEngineConfig::flat(48_000.0))?;
    let mut next = CalibrationEngineConfig::flat(48_000.0);
    next.band_count = 1;
    next.bands[0] = CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz: 2_000.0,
        gain_db: 3.0,
        q: 1.0,
        enabled: true,
    };
    engine.apply_config(&next)?;
    assert!((engine.sample_response_db(2_000.0) - 3.0).abs() < 0.05);

    let mut invalid = next.clone();
    invalid.band_count = MAX_CASCADE_BANDS + 5;
    assert!(engine.apply_config(&invalid).is_err());
    assert!((engine.sample_response_db(2_000.0) - 3.0).abs() < 0.05);
    Ok(())
}

#[test]
fn db_and_linear_helpers_roundtrip() {
    for db in [-18.0_f32, -6.0, 0.0, 3.0, 9.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1.0e-4, "db={db}, back={back}");
    }
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), -240.0);
}
