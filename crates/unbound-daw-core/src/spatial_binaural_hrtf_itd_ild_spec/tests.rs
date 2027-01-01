use super::*;

#[test]
fn woodworth_itd_zero_at_median_and_poles() -> Result<(), SpatialHrtfError> {
    let model = WoodworthHeadModel::default();
    let front = compute_woodworth_itd(&model, HrtfDirection::new(0.0, 0.0)?)?;
    assert!(front.interaural_delay_seconds.abs() < 1e-12);
    assert!(front.left_delay_seconds == 0.0);
    assert!(front.right_delay_seconds == 0.0);

    let back = compute_woodworth_itd(&model, HrtfDirection::new(180.0, 0.0)?)?;
    assert!(back.interaural_delay_seconds.abs() < 1e-12);

    let zenith = compute_woodworth_itd(&model, HrtfDirection::new(72.0, 90.0)?)?;
    assert!(zenith.interaural_delay_seconds.abs() < 1e-12);

    let nadir = compute_woodworth_itd(&model, HrtfDirection::new(-45.0, -90.0)?)?;
    assert!(nadir.interaural_delay_seconds.abs() < 1e-12);
    Ok(())
}

#[test]
fn woodworth_itd_matches_spherical_formula() -> Result<(), SpatialHrtfError> {
    let model = WoodworthHeadModel::new(0.0875, 343.0, 48_000.0)?;
    let est = compute_woodworth_itd_for_azimuth(&model, 90.0)?;
    let expected_s = model.max_itd_seconds()?;
    assert!((est.interaural_delay_seconds - expected_s).abs() < 1e-12);
    assert!(est.left_delay_seconds > 0.0);
    assert!(est.right_delay_seconds == 0.0);
    assert!((est.interaural_delay_samples - expected_s * 48_000.0).abs() < 1e-9);

    let left = compute_woodworth_itd_for_azimuth(&model, -90.0)?;
    assert!((left.interaural_delay_seconds + expected_s).abs() < 1e-12);
    assert!(left.right_delay_seconds > 0.0);
    assert!(left.left_delay_seconds == 0.0);
    Ok(())
}

#[test]
fn ild_shelf_shows_head_shadow_frequency_dependence() -> Result<(), SpatialHrtfError> {
    let model = WoodworthHeadModel::default();
    let cfg = HeadShadowConfig::default();
    let profile = compute_ild_shelf_profile(&model, &cfg, HrtfDirection::new(60.0, 0.0)?)?;
    let low_diff = (profile.low_band.right_gain_db - profile.low_band.left_gain_db).abs();
    let mid_diff = (profile.mid_band.right_gain_db - profile.mid_band.left_gain_db).abs();
    let high_diff = (profile.high_band.right_gain_db - profile.high_band.left_gain_db).abs();

    assert!(low_diff > 0.0);
    assert!(mid_diff > low_diff);
    assert!(high_diff > mid_diff);
    assert!(profile.high_band.right_linear_gain > 1.0);
    assert!(profile.high_band.left_linear_gain < 1.0);
    assert!((profile.total_ild_db - high_diff).abs() < 1e-12);
    Ok(())
}

#[test]
fn symmetry_checks_pass_across_grid_median_and_poles() -> Result<(), SpatialHrtfError> {
    let model = WoodworthHeadModel::default();
    let shadow = HeadShadowConfig::default();
    let check = SymmetryCheckConfig::default();

    let mirror =
        validate_mirror_symmetry(&model, &shadow, &check, HrtfDirection::new(37.5, 22.0)?)?;
    assert!(mirror.passed);
    assert_eq!(mirror.checked_pairs, 1);

    let median = validate_median_plane_symmetry(&model, &shadow, &check, 15.0)?;
    assert!(median.passed);
    assert_eq!(median.checked_pairs, 2);

    let polar = validate_polar_symmetry(&model, &shadow, &check, 12)?;
    assert!(polar.passed);
    assert_eq!(polar.checked_pairs, 24);

    let grid = validate_full_symmetry_grid(&model, &shadow, &check, 12, 6)?;
    assert!(grid.passed);
    assert_eq!(grid.checked_pairs, 13 * 7);
    Ok(())
}

#[test]
fn crosstalk_table_validation_interpolation_and_checksum() -> Result<(), SpatialHrtfError> {
    let model = WoodworthHeadModel::default();
    let table = BinauralCrosstalkTable::standard_for_model(&model)?;
    assert_eq!(table.entries.len(), 8);

    let exact = table.interpolate(30.0)?;
    assert!((exact.half_angle_deg - 30.0).abs() < 1e-12);
    assert_eq!(exact.topology, CrosstalkTopology::RecursiveShauer);

    let interp = table.interpolate(37.5)?;
    assert!(interp.itd_delay_ms > exact.itd_delay_ms);
    assert!(interp.attenuation_db < exact.attenuation_db);
    assert!(interp.lowpass_cutoff_hz > interp.highpass_cutoff_hz);

    let clamped_low = table.interpolate(5.0)?;
    assert!((clamped_low.half_angle_deg - 15.0).abs() < 1e-12);

    let clamped_high = table.interpolate(170.0)?;
    assert!((clamped_high.half_angle_deg - 150.0).abs() < 1e-12);

    let sum_a = table.checksum_fnv1a64()?;
    let sum_b = table.checksum_fnv1a64()?;
    assert_eq!(sum_a, sum_b);
    assert_ne!(sum_a, 0);

    let mut unsorted = table.clone();
    unsorted.entries.swap(0, 1);
    assert_eq!(
        unsorted.validate(),
        Err(SpatialHrtfError::UnsortedCrosstalkTable)
    );
    Ok(())
}

#[test]
fn errors_use_simplified_chinese_messages() {
    let cases = [
        WoodworthHeadModel::new(0.01, 343.0, 48_000.0).err(),
        WoodworthHeadModel::new(0.0875, 100.0, 48_000.0).err(),
        WoodworthHeadModel::new(0.0875, 343.0, 1_000.0).err(),
        HrtfDirection::new(200.0, 0.0).err(),
        HrtfDirection::new(0.0, 95.0).err(),
    ];
    for item in cases {
        assert!(item.is_some());
        if let Some(err) = item {
            let text = err.to_string();
            assert!(!text.is_empty());
            assert!(
                text.chars()
                    .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
            );
        }
    }
    let empty = BinauralCrosstalkTable {
        sample_rate_hz: 48_000.0,
        entries: Vec::new(),
    };
    assert_eq!(empty.validate(), Err(SpatialHrtfError::EmptyCrosstalkTable));
    assert!(empty.validate().err().is_some());
}
