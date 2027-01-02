use super::*;

#[test]
fn test_math_helpers_accuracy() {
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-12);
    let (s, c) = sin_cos_f64(PI / 6.0);
    assert!((s - 0.5).abs() < 1.0e-12);
    assert!((c - 0.866_025_403_784_438_6).abs() < 1.0e-12);
    assert!((pow10_f64(1.0) - 10.0).abs() < 1.0e-10);
    assert!((log10_f64(100.0) - 2.0).abs() < 1.0e-10);
    assert!((atan2_f64(1.0, 1.0) - FRAC_PI_4).abs() < 1.0e-10);
}

#[test]
fn test_error_messages_are_chinese() {
    let errors = [
        BiquadDf2tError::InvalidSampleRate,
        BiquadDf2tError::InvalidFrequency,
        BiquadDf2tError::InvalidQ,
        BiquadDf2tError::InvalidGainDb,
        BiquadDf2tError::InvalidSmoothTime,
        BiquadDf2tError::InvalidSlope,
        BiquadDf2tError::InvalidStageIndex,
        BiquadDf2tError::InvalidStageCount,
        BiquadDf2tError::InvalidCoefficients,
        BiquadDf2tError::UnstableCoefficients,
        BiquadDf2tError::ChannelCountMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
    }
}

#[test]
fn test_filter_mode_labels_chinese() {
    let modes = [
        BiquadFilterMode::Bypass,
        BiquadFilterMode::LowPass,
        BiquadFilterMode::HighPass,
        BiquadFilterMode::BandPassConstantSkirt,
        BiquadFilterMode::BandPassConstantPeak,
        BiquadFilterMode::Notch,
        BiquadFilterMode::AllPass,
        BiquadFilterMode::Peaking,
        BiquadFilterMode::LowShelf,
        BiquadFilterMode::HighShelf,
    ];
    for mode in modes {
        let label = mode.label_zh();
        assert!(!label.is_empty());
        assert!(label.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
    }
}

#[test]
fn test_design_lowpass_response() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let c = BiquadCoeffs::design(BiquadFilterMode::LowPass, sr, 1_000.0, INV_SQRT_2, 0.0, 1.0)?;
    assert!(c.is_stable());
    let dc_db = c.magnitude_db(10.0, sr);
    let cutoff_db = c.magnitude_db(1_000.0, sr);
    let high_db = c.magnitude_db(10_000.0, sr);
    assert!(dc_db.abs() < 0.05);
    assert!((cutoff_db + 3.01).abs() < 0.15);
    assert!(high_db < -35.0);
    Ok(())
}

#[test]
fn test_design_highpass_response() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let c = BiquadCoeffs::design(
        BiquadFilterMode::HighPass,
        sr,
        1_000.0,
        INV_SQRT_2,
        0.0,
        1.0,
    )?;
    assert!(c.is_stable());
    let low_db = c.magnitude_db(50.0, sr);
    let cutoff_db = c.magnitude_db(1_000.0, sr);
    let high_db = c.magnitude_db(15_000.0, sr);
    assert!(low_db < -45.0);
    assert!((cutoff_db + 3.01).abs() < 0.15);
    assert!(high_db.abs() < 0.1);
    Ok(())
}

#[test]
fn test_design_peaking_and_shelves() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let pk = BiquadCoeffs::design(BiquadFilterMode::Peaking, sr, 1_000.0, 2.0, 6.0, 1.0)?;
    assert!((pk.magnitude_db(1_000.0, sr) - 6.0).abs() < 0.15);
    assert!(pk.magnitude_db(20.0, sr).abs() < 0.1);

    let ls = BiquadCoeffs::design(BiquadFilterMode::LowShelf, sr, 200.0, INV_SQRT_2, 6.0, 1.0)?;
    assert!((ls.magnitude_db(20.0, sr) - 6.0).abs() < 0.2);
    assert!(ls.magnitude_db(15_000.0, sr).abs() < 0.2);

    let hs = BiquadCoeffs::design(
        BiquadFilterMode::HighShelf,
        sr,
        4_000.0,
        INV_SQRT_2,
        -6.0,
        1.0,
    )?;
    assert!(hs.magnitude_db(20.0, sr).abs() < 0.2);
    assert!((hs.magnitude_db(18_000.0, sr) + 6.0).abs() < 0.3);
    Ok(())
}

#[test]
fn test_design_notch_allpass_bandpass() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let notch = BiquadCoeffs::design(BiquadFilterMode::Notch, sr, 1_000.0, 4.0, 0.0, 1.0)?;
    assert!(notch.magnitude_db(1_000.0, sr) < -40.0);
    assert!(notch.magnitude_db(100.0, sr).abs() < 0.2);

    let ap = BiquadCoeffs::design(BiquadFilterMode::AllPass, sr, 1_000.0, 1.0, 0.0, 1.0)?;
    assert!(ap.magnitude_db(50.0, sr).abs() < 0.01);
    assert!(ap.magnitude_db(1_000.0, sr).abs() < 0.01);
    assert!(ap.magnitude_db(10_000.0, sr).abs() < 0.01);

    let bp = BiquadCoeffs::design(
        BiquadFilterMode::BandPassConstantPeak,
        sr,
        1_000.0,
        2.0,
        0.0,
        1.0,
    )?;
    assert!(bp.magnitude_db(1_000.0, sr).abs() < 0.1);
    assert!(bp.magnitude_db(100.0, sr) < -15.0);

    let bp_bw = BiquadCoeffs::design_with_bandwidth_oct(
        BiquadFilterMode::BandPassConstantPeak,
        sr,
        1_000.0,
        1.0,
        0.0,
    )?;
    assert!(bp_bw.is_stable());
    assert!(bp_bw.magnitude_db(1_000.0, sr).abs() < 0.1);
    Ok(())
}

#[test]
fn test_validation_rejects_invalid_params() {
    assert_eq!(
        BiquadCoeffs::design(BiquadFilterMode::LowPass, 100.0, 50.0, 0.707, 0.0, 1.0),
        Err(BiquadDf2tError::InvalidSampleRate)
    );
    assert_eq!(
        BiquadCoeffs::design(
            BiquadFilterMode::LowPass,
            48_000.0,
            24_000.0,
            0.707,
            0.0,
            1.0
        ),
        Err(BiquadDf2tError::InvalidFrequency)
    );
    assert_eq!(
        BiquadCoeffs::design(BiquadFilterMode::LowPass, 48_000.0, 1_000.0, 0.01, 0.0, 1.0),
        Err(BiquadDf2tError::InvalidQ)
    );
    assert_eq!(
        BiquadCoeffs::design(BiquadFilterMode::Peaking, 48_000.0, 1_000.0, 1.0, 90.0, 1.0),
        Err(BiquadDf2tError::InvalidGainDb)
    );
    assert_eq!(
        BiquadCoeffs::from_raw(1.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        Err(BiquadDf2tError::InvalidCoefficients)
    );
    assert_eq!(
        BiquadCoeffs::from_raw(1.0, 0.0, 0.0, 1.0, 0.0, 1.5),
        Err(BiquadDf2tError::UnstableCoefficients)
    );
}

#[test]
fn test_linear_ramp_smoothing_converges() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut stage = SmoothBiquadStage::bypass(sr)?;
    let cfg = BiquadStageConfig::new(
        BiquadFilterMode::LowPass,
        1_200.0,
        INV_SQRT_2,
        0.0,
        1.0,
        SmoothingMode::LinearRamp,
        10.0,
    );
    stage.set_config(cfg)?;
    assert!(stage.is_smoothing());
    assert_eq!(stage.remaining_ramp_samples(), 480);

    let mut mid_diff = 0.0;
    for i in 0..480 {
        let _ = stage.process_sample_mono(0.25);
        if i == 240 {
            mid_diff = stage.current_coeffs().max_abs_diff(stage.target_coeffs());
        }
    }
    assert!(mid_diff > 0.0);
    assert!(!stage.is_smoothing());
    assert!(stage.current_coeffs().max_abs_diff(stage.target_coeffs()) < 1.0e-12);
    Ok(())
}

#[test]
fn test_one_pole_exponential_smoothing_converges() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut stage = SmoothBiquadStage::bypass(sr)?;
    let cfg = BiquadStageConfig::new(
        BiquadFilterMode::Peaking,
        2_000.0,
        1.5,
        9.0,
        1.0,
        SmoothingMode::OnePoleExponential,
        5.0,
    );
    stage.set_config(cfg)?;
    assert!(stage.is_smoothing());
    let initial_diff = stage.current_coeffs().max_abs_diff(stage.target_coeffs());
    for _ in 0..240 {
        let _ = stage.process_sample_mono(0.1);
    }
    let after_tau_diff = stage.current_coeffs().max_abs_diff(stage.target_coeffs());
    assert!(after_tau_diff < initial_diff * 0.5);
    for _ in 0..10_000 {
        let _ = stage.process_sample_mono(0.0);
    }
    assert!(!stage.is_smoothing());
    assert!(stage.current_coeffs().max_abs_diff(stage.target_coeffs()) < 1.0e-10);
    Ok(())
}

#[test]
fn test_denormal_protection_and_non_finite_guard() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut stage = SmoothBiquadStage::new(
        sr,
        BiquadStageConfig::new(
            BiquadFilterMode::LowPass,
            1_000.0,
            INV_SQRT_2,
            0.0,
            1.0,
            SmoothingMode::Instant,
            0.0,
        ),
    )?;
    let tiny = 1.0e-30;
    for _ in 0..16 {
        let y = stage.process_sample_mono(tiny);
        assert!(y.is_finite());
        assert_eq!(y, 0.0);
    }
    assert!(stage.denormal_flushed_total() > 0);
    let y_nan = stage.process_sample_mono(f64::NAN);
    assert_eq!(y_nan, 0.0);
    let y_inf = stage.process_sample_mono(f64::INFINITY);
    assert_eq!(y_inf, 0.0);
    Ok(())
}

#[test]
fn test_cascade_butterworth_4th_order_response() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut cascade = BiquadDf2tCascade::new(sr, 2)?;
    cascade.configure_butterworth(
        BiquadFilterMode::LowPass,
        1_000.0,
        2,
        SmoothingMode::Instant,
        0.0,
    )?;
    let dc_db = cascade.combined_response(10.0).magnitude_db;
    let fc_db = cascade.combined_response(1_000.0).magnitude_db;
    let stop_db = cascade.combined_response(4_000.0).magnitude_db;
    assert!(dc_db.abs() < 0.05);
    assert!((fc_db + 3.01).abs() < 0.25);
    assert!(stop_db < -45.0);
    Ok(())
}

#[test]
fn test_cascade_linkwitz_riley_lr4_response() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut lp = BiquadDf2tCascade::new(sr, 2)?;
    lp.configure_linkwitz_riley_lr4(
        BiquadFilterMode::LowPass,
        1_000.0,
        SmoothingMode::Instant,
        0.0,
    )?;
    let mut hp = BiquadDf2tCascade::new(sr, 2)?;
    hp.configure_linkwitz_riley_lr4(
        BiquadFilterMode::HighPass,
        1_000.0,
        SmoothingMode::Instant,
        0.0,
    )?;
    let lp_fc_db = lp.combined_response(1_000.0).magnitude_db;
    let hp_fc_db = hp.combined_response(1_000.0).magnitude_db;
    assert!((lp_fc_db + 6.02).abs() < 0.25);
    assert!((hp_fc_db + 6.02).abs() < 0.25);
    Ok(())
}

#[test]
fn test_stereo_processing_and_mismatch_error() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut cascade = BiquadDf2tCascade::new(sr, 2)?;
    cascade.configure_stage(
        0,
        BiquadStageConfig::new(
            BiquadFilterMode::Peaking,
            1_000.0,
            1.0,
            3.0,
            1.0,
            SmoothingMode::Instant,
            0.0,
        ),
    )?;
    let mut left = [1.0, 0.0, 0.0, 0.0];
    let mut right = [1.0, 0.0, 0.0, 0.0];
    cascade.process_block_stereo(&mut left, &mut right)?;
    assert_eq!(left, right);
    assert!(left[0] > 1.0);

    let mut short_r = [0.0, 0.0];
    let err = cascade.process_block_stereo(&mut left, &mut short_r);
    assert_eq!(err, Err(BiquadDf2tError::ChannelCountMismatch));

    let tel = cascade.telemetry();
    assert_eq!(tel.active_stages, 2);
    assert_eq!(tel.smoothing_stages, 0);
    Ok(())
}

#[test]
fn test_grid_sampling_and_trim_bypass() -> Result<(), BiquadDf2tError> {
    let sr = 48_000.0;
    let mut cascade = BiquadDf2tCascade::new(sr, 1)?;
    cascade.set_output_trim_db(-6.0)?;
    let freqs = [100.0, 1_000.0, 10_000.0];
    let mut out = [BiquadResponsePoint {
        freq_hz: 0.0,
        magnitude_lin: 0.0,
        magnitude_db: 0.0,
        phase_rad: 0.0,
    }; 3];
    let count = cascade.sample_combined_response_grid(&freqs, &mut out);
    assert_eq!(count, 3);
    for p in out {
        assert!((p.magnitude_db + 6.0).abs() < 0.05);
    }

    cascade.set_global_bypass(true);
    let y = cascade.process_sample_mono(0.5);
    assert_eq!(y, 0.5);
    assert_eq!(cascade.combined_response(1_000.0).magnitude_db, 0.0);
    Ok(())
}
