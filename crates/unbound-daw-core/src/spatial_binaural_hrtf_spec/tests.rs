use super::{
    BinauralDistanceCue, BinauralHrtfSpecError, HrtfDirection, HrtfHeadModelConfig,
    HrtfInterpolationGrid, HrtfInterpolationMethod, brown_duda_ild_db, normalize_azimuth_deg,
    pinna_notch_n1_hz, sanitize_f64, woodworth_itd_seconds, woodworth_itd_us,
};

#[test]
fn default_config_and_limits_are_valid() -> Result<(), BinauralHrtfSpecError> {
    let cfg = HrtfHeadModelConfig::default();
    cfg.validate()?;
    let max_itd = cfg.woodworth_max_itd_us();
    assert!(max_itd > 600.0 && max_itd < 700.0);
    assert!(cfg.minimum_delay_capacity_samples() > 30);
    Ok(())
}

#[test]
fn invalid_head_config_returns_chinese_errors() {
    let bad_sr = HrtfHeadModelConfig {
        sample_rate_hz: 16_000,
        ..HrtfHeadModelConfig::default()
    };
    let err_sr = bad_sr.validate().err();
    assert!(err_sr.is_some());
    if let Some(e) = err_sr {
        assert!(e.message_zh().contains("采样率"));
    }

    let bad_radius = HrtfHeadModelConfig {
        head_radius_m: f64::NAN,
        ..HrtfHeadModelConfig::default()
    };
    let err_r = bad_radius.validate().err();
    assert!(err_r.is_some());
    if let Some(e) = err_r {
        assert!(e.message_zh().contains("非有限"));
    }

    let bad_order = HrtfHeadModelConfig {
        lagrange_order: 9,
        ..HrtfHeadModelConfig::default()
    };
    let err_o = bad_order.validate().err();
    assert!(err_o.is_some());
    if let Some(e) = err_o {
        assert!(e.message_zh().contains("拉格朗日"));
    }
}

#[test]
fn azimuth_normalization_and_elevation_bounds() -> Result<(), BinauralHrtfSpecError> {
    assert_eq!(normalize_azimuth_deg(180.0)?, -180.0);
    assert_eq!(normalize_azimuth_deg(360.0)?, 0.0);
    assert_eq!(normalize_azimuth_deg(-195.0)?, 165.0);
    assert_eq!(normalize_azimuth_deg(-0.0)?, 0.0);
    assert!((HrtfDirection::new(90.0, 0.0)?.azimuth_deg - 90.0).abs() < 1e-9);
    assert!(HrtfDirection::new(0.0, -60.0).is_err());
    assert!(HrtfDirection::new(0.0, 95.0).is_err());
    Ok(())
}

#[test]
fn woodworth_itd_symmetry_and_polarity() -> Result<(), BinauralHrtfSpecError> {
    let cfg = HrtfHeadModelConfig::default();
    let center = HrtfDirection::new(0.0, 0.0)?;
    let left = HrtfDirection::new(-90.0, 0.0)?;
    let right = HrtfDirection::new(90.0, 0.0)?;
    let top = HrtfDirection::new(90.0, 90.0)?;

    assert_eq!(woodworth_itd_us(center, &cfg)?, 0.0);
    assert_eq!(woodworth_itd_us(top, &cfg)?, 0.0);
    let itd_left = woodworth_itd_seconds(left, &cfg)?;
    let itd_right = woodworth_itd_seconds(right, &cfg)?;
    assert!((itd_left + itd_right).abs() < 1e-12);
    assert!(itd_right > 0.0);
    assert!(itd_right <= cfg.woodworth_max_itd_seconds() + 1e-12);
    Ok(())
}

#[test]
fn brown_duda_ild_and_pinna_notch_monotonic() -> Result<(), BinauralHrtfSpecError> {
    let cfg = HrtfHeadModelConfig::default();
    let left = brown_duda_ild_db(HrtfDirection::new(-90.0, 0.0)?, &cfg)?;
    let center = brown_duda_ild_db(HrtfDirection::new(0.0, 0.0)?, &cfg)?;
    let right = brown_duda_ild_db(HrtfDirection::new(90.0, 0.0)?, &cfg)?;
    assert!(left < 0.0);
    assert_eq!(center, 0.0);
    assert!((left + right).abs() < 1e-9);
    assert!(right <= cfg.max_ild_db);

    let low = pinna_notch_n1_hz(-30.0)?;
    let mid = pinna_notch_n1_hz(0.0)?;
    let high = pinna_notch_n1_hz(60.0)?;
    assert!(low < mid && mid < high);
    Ok(())
}

#[test]
fn grid_build_interpolation_and_wraparound() -> Result<(), BinauralHrtfSpecError> {
    let grid = HrtfInterpolationGrid::build_default_uniform()?;
    assert_eq!(grid.azimuth_axis_deg.len(), 24);
    assert_eq!(grid.elevation_axis_deg.len(), 10);
    assert_eq!(grid.node_count(), 240);

    let wrap_dir = HrtfDirection::new(172.5, 0.0)?;
    let w = grid.compute_bilinear_weights(wrap_dir)?;
    assert_eq!(w.az_low_idx, 23);
    assert_eq!(w.az_high_idx, 0);
    assert!((w.sum() - 1.0).abs() < 1e-9);

    let cues = grid.interpolate_cues(wrap_dir, BinauralDistanceCue::Mid)?;
    cues.validate_bounds(&grid.head_config)?;
    assert_eq!(cues.early_reflection_send, 0.35);

    let near_grid = HrtfInterpolationGrid::build_uniform(
        HrtfHeadModelConfig::default(),
        30.0,
        30.0,
        HrtfInterpolationMethod::NearestNeighbor,
    )?;
    let nw = near_grid.compute_bilinear_weights(HrtfDirection::new(14.0, 12.0)?)?;
    assert!((nw.sum() - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn grid_fingerprint_is_deterministic_and_rejects_bad_step() -> Result<(), BinauralHrtfSpecError> {
    let g1 = HrtfInterpolationGrid::build_default_uniform()?;
    let g2 = HrtfInterpolationGrid::build_default_uniform()?;
    assert_eq!(
        g1.deterministic_fingerprint(),
        g2.deterministic_fingerprint()
    );

    let bad_step = HrtfInterpolationGrid::build_uniform(
        HrtfHeadModelConfig::default(),
        0.2,
        15.0,
        HrtfInterpolationMethod::Bilinear,
    );
    assert!(bad_step.is_err());
    Ok(())
}

#[test]
fn sanitize_flushes_subnormal_and_non_finite() {
    assert_eq!(sanitize_f64(-0.0), 0.0);
    assert_eq!(sanitize_f64(1e-30), 0.0);
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_f64(0.5), 0.5);
}
