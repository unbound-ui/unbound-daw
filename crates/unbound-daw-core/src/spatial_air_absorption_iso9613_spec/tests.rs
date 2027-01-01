use super::*;

#[test]
fn test_atmosphere_presets_and_snapshot() -> Result<(), AirAbsorptionError> {
    let presets = [
        AtmospherePreset::Standard20C50Rh,
        AtmospherePreset::DryDesert35C15Rh,
        AtmospherePreset::ConcertHall22C45Rh,
        AtmospherePreset::HumidStudio24C65Rh,
        AtmospherePreset::ColdWinter0C30Rh,
        AtmospherePreset::OutdoorRain15C90Rh,
    ];
    for preset in presets {
        let params = preset.params();
        params.validate()?;
        let snap = params.acoustic_snapshot()?;
        assert!(snap.speed_of_sound_mps > 320.0 && snap.speed_of_sound_mps < 370.0);
        assert!(snap.oxygen_relaxation_hz > 0.0);
        assert!(snap.nitrogen_relaxation_hz > 0.0);
        assert!(snap.water_vapor_molar_pct >= 0.0);
        assert!(!preset.label_zh().is_empty());
        assert_ne!(snap.digest, 0);
    }
    let std_snap = AtmospherePreset::Standard20C50Rh
        .params()
        .acoustic_snapshot()?;
    assert!((std_snap.speed_of_sound_mps - 343.8).abs() < 1.5);
    assert!((std_snap.temperature_k - 293.15).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_iso9613_frequency_monotonicity_and_humidity_trend() -> Result<(), AirAbsorptionError> {
    let std_atm = AtmospherePreset::Standard20C50Rh.params();
    let bands = standard_octave_bands_hz();
    let result = evaluate_octave_bands(&std_atm, 100.0, &bands)?;
    assert_eq!(result.len(), 9);
    for pair in result.windows(2) {
        assert!(pair[1].absorption_db_per_m > pair[0].absorption_db_per_m);
        assert!(pair[1].total_attenuation_db > pair[0].total_attenuation_db);
        assert!(pair[1].linear_gain <= pair[0].linear_gain);
    }
    let dry = AtmosphereParams::new(20.0, 15.0, 101.325)?;
    let humid = AtmosphereParams::new(20.0, 70.0, 101.325)?;
    let dry_8k = dry.absorption_db_per_m(8000.0)?;
    let humid_8k = humid.absorption_db_per_m(8000.0)?;
    assert!(dry_8k > humid_8k);
    Ok(())
}

#[test]
fn test_lowpass_cutoff_decreases_with_distance() -> Result<(), AirAbsorptionError> {
    let atm = AtmospherePreset::Standard20C50Rh.params();
    let lp_cfg = LowpassMappingConfig::default_48k();
    let lp_near = solve_lowpass_cutoff_hz(&atm, 0.0, &lp_cfg)?;
    let lp_mid = solve_lowpass_cutoff_hz(&atm, 80.0, &lp_cfg)?;
    let lp_far = solve_lowpass_cutoff_hz(&atm, 400.0, &lp_cfg)?;
    assert!(lp_near.clamped_high);
    assert!(lp_near.cutoff_hz >= lp_mid.cutoff_hz);
    assert!(lp_mid.cutoff_hz >= lp_far.cutoff_hz);
    assert!(lp_far.one_pole_alpha > 0.0 && lp_far.one_pole_alpha <= 1.0);
    let weighted = LowpassMappingConfig {
        policy: FilterMappingPolicy::WeightedHighBand,
        ..lp_cfg
    };
    let lp_weighted = solve_lowpass_cutoff_hz(&atm, 80.0, &weighted)?;
    assert!(lp_weighted.cutoff_hz <= lp_mid.cutoff_hz + 1e-6);
    Ok(())
}

#[test]
fn test_3d_propagation_report_and_digest_determinism() -> Result<(), AirAbsorptionError> {
    let src = Vec3D::new(3.0, 4.0, 12.0)?;
    let dst = Vec3D::new(0.0, 0.0, 0.0)?;
    let atm = AtmospherePreset::ConcertHall22C45Rh.params();
    let bands = standard_octave_bands_hz();
    let dist_cfg = DistanceAttenuationConfig::default_inverse();
    let lp_cfg = LowpassMappingConfig::default_48k();
    let r1 = evaluate_propagation_3d(&src, &dst, &atm, &bands, &dist_cfg, &lp_cfg)?;
    let r2 = evaluate_propagation_3d(&src, &dst, &atm, &bands, &dist_cfg, &lp_cfg)?;
    assert!((r1.distance_m - 13.0).abs() < 1e-9);
    assert_eq!(r1.digest, r2.digest);
    assert_eq!(r1.diagnostics.status, DiagnosticStatus::Healthy);
    assert!(r1.total_gain_linear > 0.0 && r1.total_gain_linear < 1.0);
    assert!(!r1.severity_counts.is_empty());
    assert!((r1.diagnostics.dominant_band_hz - 16000.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_extreme_diagnostics_and_warnings() -> Result<(), AirAbsorptionError> {
    let atm = AtmosphereParams::new(-25.0, 2.0, 65.0)?;
    let bands = standard_octave_bands_hz();
    let dist_cfg = DistanceAttenuationConfig::default_inverse();
    let lp_cfg = LowpassMappingConfig {
        sample_rate_hz: 24000.0,
        max_cutoff_hz: 11000.0,
        ..LowpassMappingConfig::default_48k()
    };
    let report = evaluate_propagation(&atm, 800.0, &bands, &dist_cfg, &lp_cfg)?;
    assert_eq!(
        report.diagnostics.status,
        DiagnosticStatus::ExtremeCondition
    );
    assert!(
        report
            .diagnostics
            .warnings
            .contains(&DiagnosticWarning::ExtremeTemperature)
    );
    assert!(
        report
            .diagnostics
            .warnings
            .contains(&DiagnosticWarning::NearZeroHumidity)
    );
    assert!(
        report
            .diagnostics
            .warnings
            .contains(&DiagnosticWarning::HighAltitudePressure)
    );
    assert!(
        report
            .diagnostics
            .warnings
            .contains(&DiagnosticWarning::LongDistanceAttenuation)
    );
    assert!(
        report
            .diagnostics
            .warnings
            .contains(&DiagnosticWarning::FrequencyAboveNyquist)
    );
    for w in &report.diagnostics.warnings {
        assert!(!w.message_zh().is_empty());
    }
    Ok(())
}

#[test]
fn test_distance_lookup_table_monotonicity() -> Result<(), AirAbsorptionError> {
    let atm = AtmospherePreset::DryDesert35C15Rh.params();
    let dist_cfg = DistanceAttenuationConfig::default_inverse();
    let lp_cfg = LowpassMappingConfig::default_48k();
    let lut = build_distance_lut(&atm, &[1.0, 10.0, 50.0, 200.0], &dist_cfg, &lp_cfg)?;
    assert_eq!(lut.len(), 4);
    for pair in lut.windows(2) {
        assert!(pair[1].high_band_loss_db >= pair[0].high_band_loss_db);
        assert!(pair[1].overall_gain_linear <= pair[0].overall_gain_linear);
        assert!(pair[1].cutoff_hz <= pair[0].cutoff_hz);
    }
    Ok(())
}

#[test]
fn test_error_boundaries_and_chinese_messages() {
    let cases: [Result<AtmosphereParams, AirAbsorptionError>; 4] = [
        AtmosphereParams::new(f64::NAN, 50.0, 101.325),
        AtmosphereParams::new(-80.0, 50.0, 101.325),
        AtmosphereParams::new(20.0, 120.0, 101.325),
        AtmosphereParams::new(20.0, 50.0, 10.0),
    ];
    for err_res in cases {
        match err_res {
            Ok(_) => assert!(false, "预期越界或非法参数应当返回错误"),
            Err(err) => {
                let msg = err.message_zh();
                assert!(!msg.is_empty());
                assert_eq!(format!("{}", err), msg);
            }
        }
    }
    let bad_bands = validate_band_list(&[1000.0, 500.0]);
    assert!(matches!(
        bad_bands,
        Err(AirAbsorptionError::NonIncreasingBands { .. })
    ));
    let empty_bands = validate_band_list(&[]);
    assert!(matches!(
        empty_bands,
        Err(AirAbsorptionError::EmptyBandList)
    ));
    let bad_dist = evaluate_octave_bands(&AtmosphereParams::default(), -5.0, &[1000.0]);
    assert!(matches!(
        bad_dist,
        Err(AirAbsorptionError::DistanceOutOfRange { .. })
    ));
}
