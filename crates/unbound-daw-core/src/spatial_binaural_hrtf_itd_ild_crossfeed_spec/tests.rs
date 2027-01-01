use super::*;

#[test]
fn woodworth_itd_symmetry_and_maximum_bounds() -> Result<(), BinauralHrtfError> {
    let cfg = HeadAcousticConfig::default();
    let center = compute_woodworth_itd(0.0, 0.0, &cfg)?;
    assert!((center.itd_us).abs() < 1e-9);
    assert_eq!(center.near_ear, EarSide::Center);

    let right = compute_woodworth_itd(90.0, 0.0, &cfg)?;
    let left = compute_woodworth_itd(-90.0, 0.0, &cfg)?;
    assert_eq!(right.near_ear, EarSide::Right);
    assert_eq!(left.near_ear, EarSide::Left);
    assert!((right.itd_us + left.itd_us).abs() < 1e-9);
    assert!((right.itd_us - right.max_itd_us).abs() < 1e-6);
    assert!(right.itd_us > 600.0 && right.itd_us < 700.0);
    assert!((right.itd_samples - right.itd_seconds * 48_000.0).abs() < 1e-9);

    let front_45 = compute_woodworth_itd(45.0, 0.0, &cfg)?;
    let back_135 = compute_woodworth_itd(135.0, 0.0, &cfg)?;
    assert!((front_45.itd_us - back_135.itd_us).abs() < 1e-6);

    let rear = compute_woodworth_itd(180.0, 0.0, &cfg)?;
    assert!(rear.itd_us.abs() < 1e-9);

    let zenith = compute_woodworth_itd(90.0, 90.0, &cfg)?;
    assert!(zenith.itd_us.abs() < 1e-9);
    assert_eq!(zenith.near_ear, EarSide::Center);
    Ok(())
}

#[test]
fn woodworth_itd_responds_to_head_radius_and_sound_speed() -> Result<(), BinauralHrtfError> {
    let small_head = HeadAcousticConfig {
        head_radius_m: 0.075,
        speed_of_sound_mps: 343.2,
        sample_rate_hz: 96_000,
        reference_distance_m: 1.5,
    };
    let large_head = HeadAcousticConfig {
        head_radius_m: 0.105,
        speed_of_sound_mps: 331.4,
        sample_rate_hz: 96_000,
        reference_distance_m: 1.5,
    };
    let itd_small = compute_woodworth_itd(60.0, 0.0, &small_head)?;
    let itd_large = compute_woodworth_itd(60.0, 0.0, &large_head)?;
    assert!(itd_large.itd_us > itd_small.itd_us);
    assert!(itd_large.itd_samples > itd_small.itd_samples);
    Ok(())
}

#[test]
fn ild_table_increases_with_frequency_and_near_field_proximity() -> Result<(), BinauralHrtfError> {
    let cfg = HeadAcousticConfig::default();
    let freqs = default_ild_frequencies_hz();
    let far = compute_ild_table(90.0, 0.0, 2.0, &freqs, &cfg)?;
    assert_eq!(far.bands.len(), freqs.len());
    for pair in far.bands.windows(2) {
        assert!(pair[1].ild_db > pair[0].ild_db);
        assert!(pair[1].normalized_ka > pair[0].normalized_ka);
        assert!((pair[0].right_gain_db - pair[0].left_gain_db - pair[0].ild_db).abs() < 1e-9);
    }
    assert!(far.peak_ild_db > 15.0);

    let near = compute_ild_table(90.0, 0.0, 0.35, &freqs, &cfg)?;
    assert!(near.broadband_ild_db > far.broadband_ild_db);

    let left_side = compute_ild_table(-90.0, 0.0, 2.0, &freqs, &cfg)?;
    assert!((left_side.broadband_ild_db + far.broadband_ild_db).abs() < 1e-9);
    Ok(())
}

#[test]
fn hrtf_grid_trilinear_bilinear_wrap_and_pole_guard() -> Result<(), BinauralHrtfError> {
    let grid = HrtfGridSpec::default();
    let tri = lookup_hrtf_grid(22.5, 7.5, 1.0, &grid)?;
    assert_eq!(tri.mode, GridInterpolationMode::Trilinear);
    assert!(!tri.pole_singularity_guarded);
    assert_eq!(
        tri.front_back_zone,
        FrontBackAmbiguityZone::ConeOfConfusionBoundary
    );
    assert_eq!(tri.weights.len(), 8);
    assert!((tri.weight_sum - 1.0).abs() < 1e-9);
    assert!(tri.weights_valid);
    assert!((tri.mirror_azimuth_deg - 157.5).abs() < 1e-9);

    let wrap_pos = lookup_hrtf_grid(172.5, 0.0, 1.5, &grid)?;
    assert!((wrap_pos.weight_sum - 1.0).abs() < 1e-9);
    assert_eq!(
        wrap_pos.front_back_zone,
        FrontBackAmbiguityZone::MedianPlaneAmbiguity
    );

    let wrap_neg = lookup_hrtf_grid(-172.5, 0.0, 1.5, &grid)?;
    assert!((wrap_neg.weight_sum - 1.0).abs() < 1e-9);

    let north_pole = lookup_hrtf_grid(123.0, 88.0, 1.0, &grid)?;
    assert_eq!(north_pole.mode, GridInterpolationMode::PoleCollapsed);
    assert!(north_pole.pole_singularity_guarded);
    assert_eq!(
        north_pole.front_back_zone,
        FrontBackAmbiguityZone::MedianPlaneAmbiguity
    );
    assert_eq!(north_pole.weights.len(), 2);
    assert!((north_pole.weight_sum - 1.0).abs() < 1e-9);

    let south_pole = lookup_hrtf_grid(-75.0, -87.0, 1.5, &grid)?;
    assert_eq!(south_pole.mode, GridInterpolationMode::PoleCollapsed);
    assert!(south_pole.pole_singularity_guarded);
    assert!((south_pole.weight_sum - 1.0).abs() < 1e-9);

    let mut bi_grid = HrtfGridSpec::default();
    bi_grid.distance_nodes_m = vec![1.5];
    let bi = lookup_hrtf_grid(88.0, 5.0, 1.5, &bi_grid)?;
    assert_eq!(bi.mode, GridInterpolationMode::Bilinear);
    assert_eq!(bi.front_back_zone, FrontBackAmbiguityZone::Clear);
    assert_eq!(bi.weights.len(), 4);
    assert!((bi.weight_sum - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn weight_validation_rejects_invalid_sets_with_chinese_errors() {
    let empty_err = validate_interpolation_weights(&[], 1e-6);
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("插值权重校验失败"));
    }

    let bad_sum = vec![
        GridNodeWeight {
            azimuth_index: 0,
            elevation_index: 0,
            distance_index: 0,
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance_m: 1.5,
            weight: 0.4,
        },
        GridNodeWeight {
            azimuth_index: 1,
            elevation_index: 0,
            distance_index: 0,
            azimuth_deg: 15.0,
            elevation_deg: 0.0,
            distance_m: 1.5,
            weight: 0.4,
        },
    ];
    let sum_err = validate_interpolation_weights(&bad_sum, 1e-6);
    assert!(sum_err.is_err());
    if let Err(err) = sum_err {
        assert!(err.to_string().contains("偏离 1.0"));
    }
}

#[test]
fn crossfeed_presets_and_loudness_compensation_behavior() -> Result<(), BinauralHrtfError> {
    let bypass = build_crossfeed_matrix(&CrossfeedSpec::from_preset(CrossfeedPreset::Bypass))?;
    assert_eq!(bypass.cross_low_gain, 0.0);
    assert_eq!(bypass.loudness_compensation_db, 0.0);

    let bauer = build_crossfeed_matrix(&CrossfeedSpec::from_preset(CrossfeedPreset::Bauer))?;
    let linkwitz = build_crossfeed_matrix(&CrossfeedSpec::from_preset(CrossfeedPreset::Linkwitz))?;
    let meier = build_crossfeed_matrix(&CrossfeedSpec::from_preset(CrossfeedPreset::JanMeier))?;
    let custom = build_crossfeed_matrix(&CrossfeedSpec::from_preset(CrossfeedPreset::Custom))?;

    assert!(bauer.cross_low_gain > linkwitz.cross_low_gain);
    assert!(linkwitz.cross_low_gain > meier.cross_low_gain);
    assert!(custom.cross_low_gain > 0.0);
    assert!(bauer.cross_high_gain_8khz < bauer.cross_low_gain * 0.15);
    assert!(bauer.loudness_compensation_db < 0.0);
    assert!(bauer.estimated_bass_buildup_db > linkwitz.estimated_bass_buildup_db);

    let resp_low = evaluate_crossfeed_frequency(
        &CrossfeedSpec::from_preset(CrossfeedPreset::Linkwitz),
        100.0,
    )?;
    let resp_high = evaluate_crossfeed_frequency(
        &CrossfeedSpec::from_preset(CrossfeedPreset::Linkwitz),
        8000.0,
    )?;
    assert!(resp_high.stereo_separation_db > resp_low.stereo_separation_db + 15.0);
    assert!(resp_high.cross_magnitude_linear < resp_low.cross_magnitude_linear);
    Ok(())
}

#[test]
fn deterministic_binaural_audit_and_mono_compatibility() -> Result<(), BinauralHrtfError> {
    let cfg = BinauralAuditConfig::default();
    let center_a = run_binaural_hrtf_audit(0.0, 0.0, 1.5, &cfg)?;
    let center_b = run_binaural_hrtf_audit(0.0, 0.0, 1.5, &cfg)?;
    assert_eq!(center_a, center_b);
    assert_eq!(center_a.fingerprint_hex, center_b.fingerprint_hex);
    assert_eq!(center_a.fingerprint_hex.len(), 16);
    assert!(center_a.audit_passed);
    assert_eq!(
        center_a.mono_compatibility.compatibility_level,
        MonoCompatibilityLevel::Excellent
    );
    assert!(center_a.mono_compatibility.broadband_correlation > 0.99);
    assert_eq!(
        center_a.band_mono_sum_db.len(),
        cfg.audit_frequencies_hz.len()
    );

    let mut bypass_cfg = BinauralAuditConfig::default();
    bypass_cfg.crossfeed = CrossfeedSpec::from_preset(CrossfeedPreset::Bypass);
    let side_bypass = run_binaural_hrtf_audit(90.0, 0.0, 1.5, &bypass_cfg)?;
    let side_bauer = run_binaural_hrtf_audit(
        90.0,
        0.0,
        1.5,
        &BinauralAuditConfig {
            crossfeed: CrossfeedSpec::from_preset(CrossfeedPreset::Bauer),
            ..BinauralAuditConfig::default()
        },
    )?;
    assert!(side_bypass.mono_compatibility.comb_notch_count >= 1);
    assert!(
        side_bauer.frequency_response[0].ild_db.abs()
            < side_bypass.frequency_response[0].ild_db.abs()
    );
    assert!(
        side_bauer.frequency_response[1].ild_db.abs()
            < side_bypass.frequency_response[1].ild_db.abs()
    );
    assert_ne!(side_bypass.fingerprint_hex, side_bauer.fingerprint_hex);

    let mut uncomp_cfg = BinauralAuditConfig::default();
    uncomp_cfg.crossfeed = CrossfeedSpec::from_preset(CrossfeedPreset::Bauer);
    uncomp_cfg.crossfeed.auto_loudness_compensation = false;
    let uncomp_report = run_binaural_hrtf_audit(0.0, 0.0, 1.5, &uncomp_cfg)?;
    assert!(
        uncomp_report
            .warning_codes
            .contains("UNCOMPENSATED_CROSSFEED_BASS_BUILDUP")
    );

    let pole_report = run_binaural_hrtf_audit(45.0, 89.0, 1.5, &cfg)?;
    assert!(
        pole_report
            .warning_codes
            .contains("POLE_SINGULARITY_GUARDED")
    );
    Ok(())
}

#[test]
fn mono_compatibility_levels_classify_accurately() -> Result<(), BinauralHrtfError> {
    let good_points = vec![BinauralFrequencyPoint {
        frequency_hz: 1000.0,
        left_magnitude_db: 0.0,
        right_magnitude_db: 0.0,
        ild_db: 0.0,
        inter_ear_phase_deg: 55.0,
        mono_sum_gain_db: -4.0,
        band_correlation: 0.57,
    }];
    let good = evaluate_mono_compatibility(&good_points)?;
    assert_eq!(good.compatibility_level, MonoCompatibilityLevel::Good);

    let caution_points = vec![BinauralFrequencyPoint {
        frequency_hz: 1000.0,
        left_magnitude_db: 0.0,
        right_magnitude_db: 0.0,
        ild_db: 0.0,
        inter_ear_phase_deg: 75.0,
        mono_sum_gain_db: -8.0,
        band_correlation: 0.25,
    }];
    let caution = evaluate_mono_compatibility(&caution_points)?;
    assert_eq!(caution.compatibility_level, MonoCompatibilityLevel::Caution);

    let risk_points = vec![BinauralFrequencyPoint {
        frequency_hz: 1000.0,
        left_magnitude_db: 0.0,
        right_magnitude_db: 0.0,
        ild_db: 0.0,
        inter_ear_phase_deg: 170.0,
        mono_sum_gain_db: -18.0,
        band_correlation: -0.95,
    }];
    let risk = evaluate_mono_compatibility(&risk_points)?;
    assert_eq!(
        risk.compatibility_level,
        MonoCompatibilityLevel::PhaseCancellationRisk
    );
    assert_eq!(risk.comb_notch_count, 1);
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_diagnostics() {
    let bad_head = HeadAcousticConfig {
        head_radius_m: 0.01,
        ..HeadAcousticConfig::default()
    };
    if let Err(err) = bad_head.validate() {
        assert!(err.to_string().contains("头半径"));
    } else {
        assert!(false);
    }

    let empty_ild = compute_ild_table(0.0, 0.0, 1.5, &[], &HeadAcousticConfig::default());
    if let Err(err) = empty_ild {
        assert!(err.to_string().contains("频段表不能为空"));
    } else {
        assert!(false);
    }

    let mut bad_cf = CrossfeedSpec::from_preset(CrossfeedPreset::Custom);
    bad_cf.lowpass_cutoff_hz = 50.0;
    if let Err(err) = bad_cf.validate() {
        assert!(err.to_string().contains("低通截止频率"));
    } else {
        assert!(false);
    }

    let bad_az = normalize_azimuth_deg(f64::NAN);
    if let Err(err) = bad_az {
        assert!(err.to_string().contains("方位角"));
    } else {
        assert!(false);
    }

    let bad_mono = evaluate_mono_compatibility(&[]);
    if let Err(err) = bad_mono {
        assert!(err.to_string().contains("频段表不能为空"));
    } else {
        assert!(false);
    }
}
