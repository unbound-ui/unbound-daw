use super::*;

fn sample_grid() -> Result<HrtfGrid, HrtfInterpError> {
    let mut grid = HrtfGrid::new(2)?;
    let entries = [
        (0.0, 0.0, [0.0, -1.0], [0.0, 0.0], [0.0, -1.0], [0.0, 0.0]),
        (
            90.0,
            0.0,
            [-6.0, -10.0],
            [0.8, 1.2],
            [3.0, 4.0],
            [-0.4, -0.6],
        ),
        (
            -90.0,
            0.0,
            [3.0, 4.0],
            [-0.4, -0.6],
            [-6.0, -10.0],
            [0.8, 1.2],
        ),
        (
            0.0,
            45.0,
            [-2.0, -3.0],
            [0.2, 0.3],
            [-2.0, -3.0],
            [0.2, 0.3],
        ),
        (
            180.0,
            0.0,
            [-1.0, -4.0],
            [3.0, -3.0],
            [-1.0, -4.0],
            [3.0, -3.0],
        ),
    ];
    for (az, el, l_mag, l_ph, r_mag, r_ph) in entries {
        let coord = SphericalCoord::new(az, el)?;
        let left = HrtfEarResponse::new(l_mag.to_vec(), l_ph.to_vec())?;
        let right = HrtfEarResponse::new(r_mag.to_vec(), r_ph.to_vec())?;
        grid.insert(HrtfNode::new(coord, left, right)?)?;
    }
    Ok(grid)
}

#[test]
fn spherical_coord_normalization_and_distance() -> Result<(), HrtfInterpError> {
    let a = SphericalCoord::new(270.0, 120.0)?;
    assert!((a.azimuth_deg - (-90.0)).abs() < 1e-9);
    assert!((a.elevation_deg - 90.0).abs() < 1e-9);

    let front = SphericalCoord::new(0.0, 0.0)?;
    let right = SphericalCoord::new(90.0, 0.0)?;
    assert!((front.great_circle_distance_deg(right) - 90.0).abs() < 1e-9);
    assert!(SphericalCoord::new(f64::NAN, 0.0).is_err());
    Ok(())
}

#[test]
fn grid_rejects_duplicates_and_band_mismatch() -> Result<(), HrtfInterpError> {
    let mut grid = sample_grid()?;
    assert_eq!(grid.len(), 5);

    let dup_coord = SphericalCoord::new(0.0, 0.0)?;
    let resp = HrtfEarResponse::new(vec![0.0, 0.0], vec![0.0, 0.0])?;
    let dup = HrtfNode::new(dup_coord, resp.clone(), resp)?;
    assert_eq!(grid.insert(dup), Err(HrtfInterpError::DuplicateNode));

    let bad_coord = SphericalCoord::new(30.0, 0.0)?;
    let bad_resp = HrtfEarResponse::new(vec![0.0], vec![0.0])?;
    let bad_node = HrtfNode::new(bad_coord, bad_resp.clone(), bad_resp)?;
    assert_eq!(
        grid.insert(bad_node),
        Err(HrtfInterpError::BandCountMismatch)
    );
    Ok(())
}

#[test]
fn exact_hit_returns_node_without_blending() -> Result<(), HrtfInterpError> {
    let grid = sample_grid()?;
    let target = SphericalCoord::new(90.0, 0.0)?;
    let res = interpolate_hrtf(
        &grid,
        target,
        SphericalInterpPolicy::InverseDistance { power: 2.0 },
        3,
    )?;
    assert!(res.exact_hit);
    assert_eq!(res.weights_used.len(), 1);
    assert_eq!(res.right.magnitude_db, vec![3.0, 4.0]);
    Ok(())
}

#[test]
fn inverse_distance_and_cosine_interpolation_weights_sum_to_one() -> Result<(), HrtfInterpError> {
    let grid = sample_grid()?;
    let target = SphericalCoord::new(45.0, 10.0)?;

    let idw = interpolate_hrtf(
        &grid,
        target,
        SphericalInterpPolicy::InverseDistance { power: 2.0 },
        4,
    )?;
    assert!(!idw.exact_hit);
    let idw_sum: f64 = idw.weights_used.values().sum();
    assert!((idw_sum - 1.0).abs() < 1e-9);
    assert!(idw.right.magnitude_db[0] > idw.left.magnitude_db[0]);

    let cos_res = interpolate_hrtf(
        &grid,
        target,
        SphericalInterpPolicy::CosineExponent { exponent: 3.0 },
        4,
    )?;
    let cos_sum: f64 = cos_res.weights_used.values().sum();
    assert!((cos_sum - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn phase_interpolation_wraps_across_pi_boundary() -> Result<(), HrtfInterpError> {
    let mut grid = HrtfGrid::new(1)?;
    let left_node = HrtfNode::new(
        SphericalCoord::new(-10.0, 0.0)?,
        HrtfEarResponse::new(vec![0.0], vec![3.0])?,
        HrtfEarResponse::new(vec![0.0], vec![3.0])?,
    )?;
    let right_node = HrtfNode::new(
        SphericalCoord::new(10.0, 0.0)?,
        HrtfEarResponse::new(vec![0.0], vec![-3.0])?,
        HrtfEarResponse::new(vec![0.0], vec![-3.0])?,
    )?;
    grid.insert(left_node)?;
    grid.insert(right_node)?;

    let res = interpolate_hrtf(
        &grid,
        SphericalCoord::new(0.0, 0.0)?,
        SphericalInterpPolicy::InverseDistance { power: 1.0 },
        2,
    )?;
    assert!(res.left.phase_rad[0].abs() > 2.9);
    Ok(())
}

#[test]
fn woodworth_itd_symmetry_and_alignment() -> Result<(), HrtfInterpError> {
    let cfg = ItdModelConfig::default_adult();
    let center = compute_woodworth_itd(SphericalCoord::new(0.0, 0.0)?, &cfg)?;
    assert_eq!(center.leading_ear, EarSide::Center);
    assert_eq!(center.left_delay_samples, 0.0);
    assert_eq!(center.right_delay_samples, 0.0);

    let right = compute_woodworth_itd(SphericalCoord::new(90.0, 0.0)?, &cfg)?;
    let left = compute_woodworth_itd(SphericalCoord::new(-90.0, 0.0)?, &cfg)?;
    assert_eq!(right.leading_ear, EarSide::Right);
    assert_eq!(left.leading_ear, EarSide::Left);
    assert!((right.itd_seconds - left.itd_seconds).abs() < 1e-12);
    assert!(right.left_delay_samples > 0.0);
    assert_eq!(right.right_delay_samples, 0.0);
    assert!(right.left_frac_delay >= 0.0 && right.left_frac_delay < 1.0);
    assert!(right.itd_seconds > 0.0005 && right.itd_seconds < 0.0008);
    Ok(())
}

#[test]
fn near_field_gain_boosts_ild_and_clamps_distance() -> Result<(), HrtfInterpError> {
    let cfg = NearFieldConfig::default_standard();
    let far = compute_near_field_gain(SphericalCoord::new(90.0, 0.0)?, 2.0, &cfg)?;
    assert!(!far.is_near_field);
    assert!((far.near_field_ild_boost_db - 0.0).abs() < 1e-9);
    assert!(far.distance_attenuation_db < 0.0);

    let near = compute_near_field_gain(SphericalCoord::new(90.0, 0.0)?, 0.05, &cfg)?;
    assert!(near.is_near_field);
    assert!((near.clamped_distance_m - cfg.min_distance_m).abs() < 1e-9);
    assert!(near.right_gain_db > near.left_gain_db);
    assert!((near.near_field_ild_boost_db - cfg.ild_boost_max_db).abs() < 1e-9);
    assert!(near.right_gain_linear > near.left_gain_linear);
    Ok(())
}

#[test]
fn end_to_end_binaural_evaluation_combines_stages() -> Result<(), HrtfInterpError> {
    let grid = sample_grid()?;
    let result = evaluate_binaural_source(
        &grid,
        SphericalCoord::new(60.0, 0.0)?,
        0.4,
        SphericalInterpPolicy::InverseDistance { power: 2.0 },
        3,
        &ItdModelConfig::default_adult(),
        &NearFieldConfig::default_standard(),
    )?;
    assert_eq!(result.itd.leading_ear, EarSide::Right);
    assert!(result.near_field.is_near_field);
    assert_eq!(result.combined_left_db.len(), 2);
    assert_eq!(result.combined_right_db.len(), 2);
    assert!(result.combined_right_db[0] > result.combined_left_db[0]);
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let cases = [
        HrtfInterpError::InvalidAngle,
        HrtfInterpError::InvalidDistance,
        HrtfInterpError::InvalidHeadRadius,
        HrtfInterpError::InvalidSampleRate,
        HrtfInterpError::InvalidSoundSpeed,
        HrtfInterpError::InvalidBandCount,
        HrtfInterpError::EmptyGrid,
        HrtfInterpError::DuplicateNode,
        HrtfInterpError::InvalidNodeData,
        HrtfInterpError::InsufficientNodes,
        HrtfInterpError::BandCountMismatch,
        HrtfInterpError::InvalidPolicyConfig,
    ];
    for err in cases {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
