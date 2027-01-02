use super::{
    DipoleGeometryConfig, HeadPoseOffset, SweetSpotAlertLevel, SweetSpotTolerance,
    TikhonovRegularizationConfig, XtcSpecError, build_xtc_evaluation_report,
    compute_dipole_path_delays, default_dipole_assessment_bands, evaluate_frequency_point,
    evaluate_sweet_spot_deviation,
};

#[test]
fn symmetric_dipole_delays_match_and_stay_positive() {
    let cfg = DipoleGeometryConfig::default();
    let res = compute_dipole_path_delays(&cfg, &HeadPoseOffset::default());
    assert!(res.is_ok());
    let delays = match res {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!((delays.left_path_diff_m - delays.right_path_diff_m).abs() < 1e-12);
    assert!((delays.left_delay_samples - delays.right_delay_samples).abs() < 1e-9);
    assert!(delays.left_path_diff_m > 0.0);
    assert!(delays.left_delay_samples > 1.0 && delays.left_delay_samples < 10.0);
    assert!(delays.ringing_freq_hz > 2_000.0 && delays.ringing_freq_hz < 12_000.0);
    assert!(delays.left_fractional_delay_samples >= 0.0);
    assert!(delays.left_fractional_delay_samples < 1.0);
}

#[test]
fn wider_dipole_angle_increases_path_diff_and_lowers_ringing_freq() {
    let narrow = DipoleGeometryConfig {
        speaker_span_angle_deg: 10.0,
        ..DipoleGeometryConfig::default()
    };
    let wide = DipoleGeometryConfig {
        speaker_span_angle_deg: 60.0,
        ..DipoleGeometryConfig::default()
    };
    let d_narrow = match compute_dipole_path_delays(&narrow, &HeadPoseOffset::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let d_wide = match compute_dipole_path_delays(&wide, &HeadPoseOffset::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(d_wide.left_path_diff_m > d_narrow.left_path_diff_m * 3.0);
    assert!(d_wide.ringing_freq_hz < d_narrow.ringing_freq_hz);
}

#[test]
fn geometry_validation_rejects_out_of_range_angle_and_nan() {
    let too_narrow = DipoleGeometryConfig {
        speaker_span_angle_deg: 9.9,
        ..DipoleGeometryConfig::default()
    };
    assert!(matches!(
        too_narrow.validate(),
        Err(XtcSpecError::SpeakerAngleOutOfRange(_))
    ));

    let too_wide = DipoleGeometryConfig {
        speaker_span_angle_deg: 60.1,
        ..DipoleGeometryConfig::default()
    };
    assert!(matches!(
        too_wide.validate(),
        Err(XtcSpecError::SpeakerAngleOutOfRange(_))
    ));

    let nan_rate = DipoleGeometryConfig {
        sample_rate_hz: f64::NAN,
        ..DipoleGeometryConfig::default()
    };
    assert!(matches!(
        nan_rate.validate(),
        Err(XtcSpecError::NonFiniteInput(_))
    ));
}

#[test]
fn tikhonov_beta_rolls_up_at_extremes_and_guards_gain() {
    let reg = TikhonovRegularizationConfig::default();
    let beta_low = reg.beta_at_frequency(30.0);
    let beta_mid = reg.beta_at_frequency(1_500.0);
    let beta_high = reg.beta_at_frequency(16_000.0);

    assert!(beta_low > beta_mid * 10.0);
    assert!(beta_high > beta_mid * 10.0);

    let cfg = DipoleGeometryConfig::default();
    let delays = match compute_dipole_path_delays(&cfg, &HeadPoseOffset::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let low_pt = match evaluate_frequency_point(&delays, &reg, cfg.sample_rate_hz, 40.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mid_pt = match evaluate_frequency_point(&delays, &reg, cfg.sample_rate_hz, 1_500.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(mid_pt.suppression_db > low_pt.suppression_db);
    assert!(mid_pt.clamped_boost_db <= reg.max_boost_db + 1e-9);
    assert!(low_pt.clamped_boost_db <= reg.max_boost_db + 1e-9);
}

#[test]
fn tight_gain_ceiling_triggers_explosion_guard() {
    let cfg = DipoleGeometryConfig::default();
    let delays = match compute_dipole_path_delays(&cfg, &HeadPoseOffset::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let reg = TikhonovRegularizationConfig {
        mid_band_beta: 0.001,
        low_band_beta_max: 0.01,
        high_band_beta_max: 0.01,
        max_boost_db: 1.5,
        ..TikhonovRegularizationConfig::default()
    };

    let pt = match evaluate_frequency_point(&delays, &reg, cfg.sample_rate_hz, 200.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(pt.gain_guard_triggered);
    assert!((pt.clamped_boost_db - 1.5).abs() < 1e-9);
    assert!(pt.gain_scale_factor > 0.0 && pt.gain_scale_factor < 1.0);
}

#[test]
fn sweet_spot_deviation_reports_optimal_warning_and_critical() {
    let cfg = DipoleGeometryConfig::default();
    let tol = SweetSpotTolerance::default();

    let optimal = match evaluate_sweet_spot_deviation(&cfg, &HeadPoseOffset::default(), &tol) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(optimal.level, SweetSpotAlertLevel::Optimal);
    assert!(optimal.alerts.is_empty());

    let warn_offset = HeadPoseOffset {
        lateral_offset_m: 0.04,
        axial_offset_m: 0.0,
        yaw_deg: 2.0,
    };
    let warned = match evaluate_sweet_spot_deviation(&cfg, &warn_offset, &tol) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(warned.level, SweetSpotAlertLevel::Warning);
    assert!(!warned.alerts.is_empty());

    let crit_offset = HeadPoseOffset {
        lateral_offset_m: 0.12,
        axial_offset_m: 0.25,
        yaw_deg: 25.0,
    };
    let critical = match evaluate_sweet_spot_deviation(&cfg, &crit_offset, &tol) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(critical.level, SweetSpotAlertLevel::Critical);
    assert!(critical.alerts.len() >= 3);
    assert!(critical.max_abs_delay_drift_samples > 1.0);
}

#[test]
fn multiband_evaluation_report_populates_btree_collections() {
    let cfg = DipoleGeometryConfig::default();
    let offset = HeadPoseOffset::default();
    let tol = SweetSpotTolerance::default();
    let reg = TikhonovRegularizationConfig::default();
    let bands = default_dipole_assessment_bands();

    let report = match build_xtc_evaluation_report(&cfg, &offset, &tol, &reg, &bands) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(report.band_metrics.len(), bands.len());
    assert_eq!(
        report.passing_bands.len() + report.failing_bands.len(),
        bands.len()
    );
    assert!(report.overall_mean_suppression_db > 0.0);
    assert!(report.summary_lines.len() >= 3);
    assert!(report.band_metrics.contains_key("03_核心中频"));
}

#[test]
fn invalid_regularization_and_empty_bands_return_chinese_errors() {
    let cfg = DipoleGeometryConfig::default();
    let zero_reg = TikhonovRegularizationConfig {
        mid_band_beta: 0.0,
        low_band_beta_max: 0.0,
        high_band_beta_max: 0.0,
        ..TikhonovRegularizationConfig::default()
    };
    let err = zero_reg.validate(cfg.sample_rate_hz);
    assert!(matches!(err, Err(XtcSpecError::InvalidRegularization(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("正则化"));
    }

    let report_err = build_xtc_evaluation_report(
        &cfg,
        &HeadPoseOffset::default(),
        &SweetSpotTolerance::default(),
        &TikhonovRegularizationConfig::default(),
        &[],
    );
    assert!(matches!(report_err, Err(XtcSpecError::InvalidBandSpec(_))));
}
