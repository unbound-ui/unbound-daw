use super::{
    BinauralHrtfSpecError, HeadGeometryModel, HrtfGridInterpolationMode, HrtfGridPoint,
    HrtfSphericalGrid, IldCurveConfig, SphericalDirection,
};

const EPS: f64 = 1e-6;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn spherical_normalization_and_pole_folding() -> Result<(), String> {
    let front = SphericalDirection::new(360.0, -0.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(front.azimuth_deg(), 0.0, EPS));
    assert!(approx_eq(front.elevation_deg(), 0.0, EPS));
    assert!(approx_eq(front.azimuth_unsigned_deg(), 0.0, EPS));

    let back = SphericalDirection::new(180.0, 0.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(back.azimuth_deg(), -180.0, EPS));
    assert!(approx_eq(back.azimuth_unsigned_deg(), 180.0, EPS));

    let over_top = SphericalDirection::new(30.0, 110.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(over_top.elevation_deg(), 70.0, EPS));
    assert!(approx_eq(over_top.azimuth_deg(), -150.0, EPS));

    let under_bottom = SphericalDirection::new(-45.0, -105.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(under_bottom.elevation_deg(), -75.0, EPS));
    assert!(approx_eq(under_bottom.azimuth_deg(), 135.0, EPS));

    Ok(())
}

#[test]
fn spherical_cartesian_roundtrip_and_geodesic_distance() -> Result<(), String> {
    let right = SphericalDirection::new(90.0, 0.0).map_err(|e| e.to_string())?;
    let xyz = right.to_unit_cartesian();
    assert!(approx_eq(xyz[0], 1.0, EPS));
    assert!(approx_eq(xyz[1], 0.0, EPS));
    assert!(approx_eq(xyz[2], 0.0, EPS));

    let recovered =
        SphericalDirection::from_cartesian(xyz[0], xyz[1], xyz[2]).map_err(|e| e.to_string())?;
    assert!(approx_eq(recovered.azimuth_deg(), 90.0, EPS));
    assert!(approx_eq(recovered.elevation_deg(), 0.0, EPS));

    let front = SphericalDirection::new(0.0, 0.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(front.angular_distance_deg(&right), 90.0, EPS));

    let err = SphericalDirection::from_cartesian(0.0, 0.0, 0.0);
    assert_eq!(err, Err(BinauralHrtfSpecError::ZeroLengthDirectionVector));

    Ok(())
}

#[test]
fn woodworth_itd_symmetry_and_sample_delay_conversion() -> Result<(), String> {
    let head = HeadGeometryModel::default();
    assert!(approx_eq(head.head_radius_m(), 0.0875, EPS));
    assert!(approx_eq(head.speed_of_sound_mps(), 343.0, EPS));

    let front = SphericalDirection::new(0.0, 0.0).map_err(|e| e.to_string())?;
    let back = SphericalDirection::new(180.0, 0.0).map_err(|e| e.to_string())?;
    let zenith = SphericalDirection::new(90.0, 90.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(head.woodworth_itd_seconds(front), 0.0, EPS));
    assert!(approx_eq(head.woodworth_itd_seconds(back), 0.0, EPS));
    assert!(approx_eq(head.woodworth_itd_seconds(zenith), 0.0, EPS));

    let right_90 = SphericalDirection::new(90.0, 0.0).map_err(|e| e.to_string())?;
    let left_90 = SphericalDirection::new(-90.0, 0.0).map_err(|e| e.to_string())?;
    let right_est = head
        .compute_itd(right_90, 48_000.0)
        .map_err(|e| e.to_string())?;
    let left_est = head
        .compute_itd(left_90, 48_000.0)
        .map_err(|e| e.to_string())?;

    assert!(approx_eq(
        right_est.itd_seconds,
        head.max_itd_seconds(),
        EPS
    ));
    assert!(approx_eq(right_est.itd_seconds, -left_est.itd_seconds, EPS));
    assert!(right_est.itd_microseconds > 650.0 && right_est.itd_microseconds < 660.0);
    assert!(right_est.left_delay_samples > 31.0 && right_est.left_delay_samples < 32.0);
    assert!(approx_eq(right_est.right_delay_samples, 0.0, EPS));
    assert_eq!(right_est.left_integer_samples, 31);
    assert!(right_est.left_fractional_sample >= 0.0 && right_est.left_fractional_sample < 1.0);
    assert!(approx_eq(left_est.left_delay_samples, 0.0, EPS));
    assert_eq!(left_est.right_integer_samples, 31);

    let clamped = right_est
        .clamp_delay_budget(16)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(clamped.left_delay_samples, 16.0, EPS));
    assert_eq!(clamped.left_integer_samples, 16);
    assert!(approx_eq(clamped.left_fractional_sample, 0.0, EPS));

    let zero_budget = right_est.clamp_delay_budget(0);
    assert_eq!(
        zero_budget,
        Err(BinauralHrtfSpecError::InvalidDelaySampleLimit {
            max_delay_samples: 0
        })
    );

    Ok(())
}

#[test]
fn ild_frequency_curve_monotonicity_and_symmetry() -> Result<(), String> {
    let config = IldCurveConfig::new(18.0, 1_000.0, 1.0, 1.5).map_err(|e| e.to_string())?;
    assert!(approx_eq(config.max_attenuation_db(), 18.0, EPS));
    assert!(approx_eq(config.head_shadow_knee_hz(), 1_000.0, EPS));

    let right = SphericalDirection::new(90.0, 0.0).map_err(|e| e.to_string())?;
    let left = SphericalDirection::new(-90.0, 0.0).map_err(|e| e.to_string())?;
    let front = SphericalDirection::new(0.0, 0.0).map_err(|e| e.to_string())?;

    let front_ild = config
        .evaluate_ild(front, 4_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(front_ild.ild_db, 0.0, EPS));
    assert!(approx_eq(front_ild.left_gain_linear, 1.0, EPS));
    assert!(approx_eq(front_ild.right_gain_linear, 1.0, EPS));

    let right_ild = config
        .evaluate_ild(right, 4_000.0)
        .map_err(|e| e.to_string())?;
    let left_ild = config
        .evaluate_ild(left, 4_000.0)
        .map_err(|e| e.to_string())?;
    assert!(right_ild.ild_db > 15.0);
    assert!(approx_eq(right_ild.ild_db, -left_ild.ild_db, EPS));
    assert!(right_ild.right_gain_linear > right_ild.left_gain_linear);

    let freqs = [100.0, 500.0, 1_000.0, 4_000.0, 12_000.0];
    let curve = config
        .sample_ild_curve(right, &freqs)
        .map_err(|e| e.to_string())?;
    assert_eq!(curve.len(), freqs.len());
    for pair in curve.windows(2) {
        assert!(pair[1].gains.ild_db > pair[0].gains.ild_db);
    }

    let empty_bands = config.sample_ild_curve(right, &[]);
    assert_eq!(empty_bands, Err(BinauralHrtfSpecError::EmptyFrequencyBands));

    Ok(())
}

#[test]
fn hrtf_grid_nearest_and_bilinear_with_azimuth_wrap() -> Result<(), String> {
    let head = HeadGeometryModel::default();
    let ild = IldCurveConfig::default();
    let grid = HrtfSphericalGrid::build_analytic_grid(&head, &ild, 4_000.0, 30.0, 30.0)
        .map_err(|e| e.to_string())?;
    let summary = grid.summary();
    assert!(summary.is_complete_rectilinear_grid);
    assert_eq!(summary.azimuth_axis_count, 12);
    assert_eq!(summary.elevation_axis_count, 7);
    assert_eq!(summary.grid_point_count, 84);
    assert!(summary.max_abs_itd_microseconds > 600.0);
    assert!(summary.max_abs_ild_db > 15.0);

    let exact_dir = SphericalDirection::new(60.0, 30.0).map_err(|e| e.to_string())?;
    let exact_res = grid
        .query(exact_dir, HrtfGridInterpolationMode::Bilinear)
        .map_err(|e| e.to_string())?;
    assert_eq!(exact_res.corner_count, 1);
    assert!(approx_eq(exact_res.nearest_angular_error_deg, 0.0, EPS));
    assert!(!exact_res.azimuth_wrapped);

    let query_dir = SphericalDirection::new(15.0, 15.0).map_err(|e| e.to_string())?;
    let nearest = grid
        .query(query_dir, HrtfGridInterpolationMode::NearestNeighbor)
        .map_err(|e| e.to_string())?;
    assert_eq!(nearest.corner_count, 1);
    assert!(nearest.nearest_angular_error_deg < 22.0);

    let bilinear = grid
        .query(query_dir, HrtfGridInterpolationMode::Bilinear)
        .map_err(|e| e.to_string())?;
    assert_eq!(bilinear.corner_count, 4);
    assert!(!bilinear.azimuth_wrapped);
    assert!(bilinear.point.itd_seconds > 0.0);
    assert!(bilinear.point.ild_db > 0.0);

    let wrap_dir = SphericalDirection::new(-10.0, 0.0).map_err(|e| e.to_string())?;
    let wrapped = grid
        .query(wrap_dir, HrtfGridInterpolationMode::Bilinear)
        .map_err(|e| e.to_string())?;
    assert!(wrapped.azimuth_wrapped);
    assert_eq!(wrapped.corner_count, 2);
    assert!(wrapped.point.itd_seconds < 0.0);
    assert!(wrapped.point.ild_db < 0.0);

    Ok(())
}

#[test]
fn error_validation_and_simplified_chinese_messages() -> Result<(), String> {
    let err_nan = SphericalDirection::new(f64::NAN, 0.0);
    let Err(nan_err) = err_nan else {
        return Err(String::from("预期 NaN 方位角返回错误"));
    };
    assert!(nan_err.message_zh().contains("非法非有限数值"));

    let err_head = HeadGeometryModel::new(0.01, 343.0);
    let Err(head_err) = err_head else {
        return Err(String::from("预期越界头围半径返回错误"));
    };
    assert!(head_err.message_zh().contains("超出允许范围"));

    let err_empty = HrtfSphericalGrid::from_points(Vec::new());
    let Err(empty_err) = err_empty else {
        return Err(String::from("预期空网格返回错误"));
    };
    assert!(empty_err.message_zh().contains("不能为空"));

    let p0 = HrtfGridPoint::validated(
        SphericalDirection::new(0.0, 0.0).map_err(|e| e.to_string())?,
        0.0,
        0.0,
        1.0,
        1.0,
        7_500.0,
    )
    .map_err(|e| e.to_string())?;
    let p1 = HrtfGridPoint::validated(
        SphericalDirection::new(90.0, 30.0).map_err(|e| e.to_string())?,
        0.0005,
        12.0,
        0.25,
        1.1,
        8_300.0,
    )
    .map_err(|e| e.to_string())?;
    let sparse = HrtfSphericalGrid::from_points(vec![p0, p1]).map_err(|e| e.to_string())?;
    assert!(!sparse.is_complete_rectilinear_grid());
    let sparse_err = sparse.query(
        SphericalDirection::new(45.0, 15.0).map_err(|e| e.to_string())?,
        HrtfGridInterpolationMode::Bilinear,
    );
    let Err(cell_err) = sparse_err else {
        return Err(String::from("预期稀疏网格双线性查询返回缺角错误"));
    };
    assert!(cell_err.message_zh().contains("缺失角点"));

    let dup = HrtfSphericalGrid::from_points(vec![p0, p0]);
    let Err(dup_err) = dup else {
        return Err(String::from("预期重复坐标返回错误"));
    };
    assert!(dup_err.message_zh().contains("重复采样点"));

    Ok(())
}
