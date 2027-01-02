use super::{
    BarycentricWeights, HrirEarPair, InterpolationMode, SofaGrid, SofaInterpError, SofaTriangle,
    SphericalCoord, UnitVec3, apply_fractional_delay, canonical_azimuth_delta_deg,
    compute_signal_energy, normalize_azimuth_deg, spherical_triangle_area_sr,
};

fn build_octant_grid() -> Result<SofaGrid, SofaInterpError> {
    let mut grid = SofaGrid::new(48000, 4)?;
    let n0 = SphericalCoord::new(0.0, 0.0, 1.0)?;
    let n1 = SphericalCoord::new(90.0, 0.0, 1.0)?;
    let n2 = SphericalCoord::new(0.0, 90.0, 1.0)?;
    grid.insert_node(
        1,
        n0,
        HrirEarPair::new(vec![1.0, 0.0, 0.0, 0.0], vec![0.5, 0.0, 0.0, 0.0], 0.0)?,
    )?;
    grid.insert_node(
        2,
        n1,
        HrirEarPair::new(vec![0.0, 1.0, 0.0, 0.0], vec![0.0, 0.5, 0.0, 0.0], 2.0)?,
    )?;
    grid.insert_node(
        3,
        n2,
        HrirEarPair::new(vec![0.0, 0.0, 1.0, 0.0], vec![0.0, 0.0, 0.5, 0.0], 1.0)?,
    )?;
    grid.insert_triangle(SofaTriangle::new(10, 1, 2, 3)?)?;
    Ok(grid)
}

#[test]
fn azimuth_normalization_and_delta_cover_wraparound() {
    assert_eq!(normalize_azimuth_deg(-90.0), Ok(270.0));
    assert_eq!(normalize_azimuth_deg(360.0), Ok(0.0));
    assert_eq!(normalize_azimuth_deg(450.0), Ok(90.0));
    assert!(matches!(
        normalize_azimuth_deg(f64::NAN),
        Err(SofaInterpError::NonFiniteInput {
            field: "azimuth_deg"
        })
    ));

    let d1 = canonical_azimuth_delta_deg(350.0, 10.0);
    assert_eq!(d1, Ok(20.0));
    let d2 = canonical_azimuth_delta_deg(10.0, 350.0);
    assert_eq!(d2, Ok(-20.0));
    let d3 = canonical_azimuth_delta_deg(0.0, 180.0);
    assert_eq!(d3, Ok(180.0));
}

#[test]
fn spherical_coord_validation_and_chinese_errors() {
    let err_el = SphericalCoord::new(0.0, 95.0, 1.0);
    assert!(matches!(
        err_el,
        Err(SofaInterpError::ElevationOutOfRange { .. })
    ));
    if let Err(err) = err_el {
        assert!(err.to_string().contains("仰角超出有效范围"));
    }

    let err_r = SphericalCoord::new(0.0, 0.0, 0.0);
    assert!(matches!(
        err_r,
        Err(SofaInterpError::NonPositiveRadius { .. })
    ));
    if let Err(err) = err_r {
        assert!(err.to_string().contains("球面半径必须大于零"));
    }

    let err_nan = SphericalCoord::new(0.0, f64::INFINITY, 1.0);
    assert!(matches!(
        err_nan,
        Err(SofaInterpError::NonFiniteInput {
            field: "elevation_deg"
        })
    ));
}

#[test]
fn unit_vec_and_spherical_area_match_octant() {
    let v0 = UnitVec3::from_raw(1.0, 0.0, 0.0);
    let v1 = UnitVec3::from_raw(0.0, 2.0, 0.0);
    let v2 = UnitVec3::from_raw(0.0, 0.0, 3.0);
    assert!(v0.is_ok() && v1.is_ok() && v2.is_ok());
    if let (Ok(u0), Ok(u1), Ok(u2)) = (v0, v1, v2) {
        let area = spherical_triangle_area_sr(u0, u1, u2);
        let expected = core::f64::consts::FRAC_PI_2;
        assert!((area - expected).abs() < 1e-12);
        assert!((u0.norm() - 1.0).abs() < 1e-12);
        assert!((u0.great_circle_angle_rad(u1) - expected).abs() < 1e-12);
    }

    assert!(matches!(
        UnitVec3::from_raw(0.0, 0.0, 0.0),
        Err(SofaInterpError::NonPositiveRadius { .. })
    ));
}

#[test]
fn exact_vertex_and_interior_barycentric_interpolation() {
    let grid_res = build_octant_grid();
    assert!(grid_res.is_ok());
    let Ok(grid) = grid_res else {
        return;
    };
    assert_eq!(grid.sample_rate_hz(), 48000);
    assert_eq!(grid.hrir_len(), 4);
    assert_eq!(grid.node_count(), 3);
    assert_eq!(grid.triangle_count(), 1);
    assert!(grid.node(1).is_some());
    assert!(grid.unreferenced_node_ids().is_empty());

    let vertex_q = SphericalCoord::new(0.0, 0.0, 1.0);
    assert!(vertex_q.is_ok());
    if let Ok(q) = vertex_q {
        let res = grid.interpolate(q, InterpolationMode::LinearTimeDomain, 1e-6);
        assert!(res.is_ok());
        if let Ok(out) = res {
            assert_eq!(out.triangle_id, 10);
            assert_eq!(out.node_ids, [1, 2, 3]);
            assert!(!out.fallback_nearest);
            assert!((out.weights.w0 - 1.0).abs() < 1e-9);
            assert!(out.weights.w1.abs() < 1e-9);
            assert!(out.weights.w2.abs() < 1e-9);
            assert_eq!(out.weights.dominant_vertex_index(), 0);
            assert!((out.left[0] - 1.0).abs() < 1e-9);
            assert!((out.right[0] - 0.5).abs() < 1e-9);
        }
    }

    let center_unit = UnitVec3::from_raw(1.0, 1.0, 1.0);
    assert!(center_unit.is_ok());
    if let Ok(cu) = center_unit {
        let w = grid.compute_spherical_barycentric(
            SofaTriangle {
                id: 10,
                a: 1,
                b: 2,
                c: 3,
            },
            cu,
        );
        assert!(w.is_ok());
        if let Ok(weights) = w {
            assert!((weights.w0 - 1.0 / 3.0).abs() < 1e-12);
            assert!((weights.w1 - 1.0 / 3.0).abs() < 1e-12);
            assert!((weights.w2 - 1.0 / 3.0).abs() < 1e-12);
            assert!(weights.validate(1e-9).is_ok());
        }
    }
}

#[test]
fn interpolation_is_winding_invariant() {
    let mut grid = match SofaGrid::new(48000, 2) {
        Ok(g) => g,
        Err(_) => return,
    };
    let coords = [
        (1, 0.0, 0.0, [1.0, 0.0]),
        (2, 90.0, 0.0, [0.0, 1.0]),
        (3, 0.0, 90.0, [0.5, 0.5]),
    ];
    for (id, az, el, left) in coords {
        if let (Ok(c), Ok(h)) = (
            SphericalCoord::new(az, el, 1.0),
            HrirEarPair::new(left.to_vec(), left.to_vec(), 0.0),
        ) {
            assert!(grid.insert_node(id, c, h).is_ok());
        }
    }
    let tri_cw = SofaTriangle {
        id: 1,
        a: 1,
        b: 3,
        c: 2,
    };
    assert!(grid.insert_triangle(tri_cw).is_ok());
    let target = match UnitVec3::from_raw(1.0, 1.0, 1.0) {
        Ok(u) => u,
        Err(_) => return,
    };
    let w = grid.compute_spherical_barycentric(tri_cw, target);
    assert!(w.is_ok());
    if let Ok(weights) = w {
        assert!((weights.w0 - 1.0 / 3.0).abs() < 1e-12);
        assert!((weights.w1 - 1.0 / 3.0).abs() < 1e-12);
        assert!((weights.w2 - 1.0 / 3.0).abs() < 1e-12);
    }
}

#[test]
fn minimum_phase_mode_applies_fractional_itd_delay() {
    let grid = match build_octant_grid() {
        Ok(g) => g,
        Err(_) => return,
    };
    let query = match SphericalCoord::new(45.0, 30.0, 1.0) {
        Ok(q) => q,
        Err(_) => return,
    };
    let linear = grid.interpolate(query, InterpolationMode::LinearTimeDomain, 1e-6);
    let itd_mode = grid.interpolate(query, InterpolationMode::MinimumPhaseWithItd, 1e-6);
    assert!(linear.is_ok() && itd_mode.is_ok());
    if let (Ok(l), Ok(m)) = (linear, itd_mode) {
        assert!(m.itd_samples > 0.0);
        assert_eq!(l.left, m.left);
        assert_ne!(l.right, m.right);
        assert_eq!(m.right.len(), 4);
    }

    let shifted = apply_fractional_delay(&[1.0, 0.0, 0.0, 0.0], 0.5);
    assert!((shifted[0] - 0.5).abs() < 1e-12);
    assert!((shifted[1] - 0.5).abs() < 1e-12);
    assert!((shifted[2]).abs() < 1e-12);
}

#[test]
fn outside_triangle_triggers_nearest_fallback_and_batch_works() {
    let grid = match build_octant_grid() {
        Ok(g) => g,
        Err(_) => return,
    };
    let outside = match SphericalCoord::new(180.0, -30.0, 1.0) {
        Ok(q) => q,
        Err(_) => return,
    };
    assert!(matches!(
        grid.interpolate(outside, InterpolationMode::LinearTimeDomain, 1e-6),
        Err(SofaInterpError::NoContainingTriangle)
    ));
    let fb =
        grid.interpolate_with_nearest_fallback(outside, InterpolationMode::LinearTimeDomain, 1e-6);
    assert!(fb.is_ok());
    if let Ok(out) = fb {
        assert!(out.fallback_nearest);
        assert!((out.weights.sum() - 1.0).abs() < 1e-12);
    }

    let batch_empty = grid.interpolate_batch(&[], InterpolationMode::LinearTimeDomain, 1e-6);
    assert!(matches!(batch_empty, Err(SofaInterpError::EmptyBatch)));

    let inside = match SphericalCoord::new(30.0, 20.0, 1.0) {
        Ok(q) => q,
        Err(_) => return,
    };
    let batch = grid.interpolate_batch(
        &[inside, outside],
        InterpolationMode::LinearTimeDomain,
        1e-6,
    );
    assert!(batch.is_ok());
    if let Ok(items) = batch {
        assert_eq!(items.len(), 2);
        assert!(!items[0].fallback_nearest);
        assert!(items[1].fallback_nearest);
    }
}

#[test]
fn woodworth_itd_symmetry_and_energy_check() {
    let grid = match build_octant_grid() {
        Ok(g) => g,
        Err(_) => return,
    };
    if let (Ok(front), Ok(left), Ok(right)) = (
        SphericalCoord::new(0.0, 0.0, 1.0),
        SphericalCoord::new(90.0, 0.0, 1.0),
        SphericalCoord::new(270.0, 0.0, 1.0),
    ) {
        let itd_front = grid.estimate_woodworth_itd_samples(front, 0.0875);
        let itd_left = grid.estimate_woodworth_itd_samples(left, 0.0875);
        let itd_right = grid.estimate_woodworth_itd_samples(right, 0.0875);
        assert!(itd_front.is_ok() && itd_left.is_ok() && itd_right.is_ok());
        if let (Ok(f), Ok(l), Ok(r)) = (itd_front, itd_left, itd_right) {
            assert!(f.abs() < 1e-9);
            assert!(l > 20.0 && l < 40.0);
            assert!((l + r).abs() < 1e-9);
        }
    }

    assert!(matches!(
        grid.estimate_woodworth_itd_samples(
            match SphericalCoord::new(0.0, 0.0, 1.0) {
                Ok(c) => c,
                Err(_) => return,
            },
            -0.1
        ),
        Err(SofaInterpError::NonPositiveHeadRadius { .. })
    ));

    let energy = compute_signal_energy(&[0.5, -0.5, 1.0]);
    assert_eq!(energy, Ok(1.5));
    assert!(matches!(
        compute_signal_energy(&[0.0, f64::NAN]),
        Err(SofaInterpError::NonFiniteSample { index: 1 })
    ));
}

#[test]
fn validation_rejects_flat_duplicate_and_bad_hrir() {
    assert!(matches!(
        SofaGrid::new(0, 4),
        Err(SofaInterpError::SampleRateInvalid { sample_rate_hz: 0 })
    ));
    assert!(matches!(
        SofaGrid::new(48000, 0),
        Err(SofaInterpError::EmptyHrir)
    ));
    assert!(matches!(
        SofaTriangle::new(1, 2, 2, 3),
        Err(SofaInterpError::InvalidTriangleIndex { id: 1 })
    ));
    assert!(matches!(
        HrirEarPair::new(vec![1.0, 2.0], vec![1.0], 0.0),
        Err(SofaInterpError::HrirLengthMismatch {
            expected: 2,
            actual: 1
        })
    ));
    assert!(matches!(
        HrirEarPair::new(vec![1.0], vec![f64::NAN], 0.0),
        Err(SofaInterpError::NonFiniteSample { index: 0 })
    ));
    assert!(matches!(
        HrirEarPair::new(vec![1.0], vec![1.0], f64::INFINITY),
        Err(SofaInterpError::NonFiniteItd)
    ));

    let mut grid = match SofaGrid::new(48000, 2) {
        Ok(g) => g,
        Err(_) => return,
    };
    let h = match HrirEarPair::new(vec![1.0, 0.0], vec![1.0, 0.0], 0.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    for (id, az) in [(1, 0.0), (2, 90.0), (3, 180.0)] {
        if let Ok(c) = SphericalCoord::new(az, 0.0, 1.0) {
            assert!(grid.insert_node(id, c, h.clone()).is_ok());
        }
    }
    assert!(matches!(
        grid.insert_node(
            1,
            match SphericalCoord::new(0.0, 0.0, 1.0) {
                Ok(c) => c,
                Err(_) => return,
            },
            h
        ),
        Err(SofaInterpError::DuplicateMeasurementId { id: 1 })
    ));
    if let Ok(flat) = SofaTriangle::new(9, 1, 2, 3) {
        assert!(matches!(
            grid.insert_triangle(flat),
            Err(SofaInterpError::FlatTriangle { triangle_id: 9 })
        ));
    }

    let bad_weights = BarycentricWeights {
        w0: 0.5,
        w1: 0.5,
        w2: 0.2,
    };
    assert!(matches!(
        bad_weights.validate(1e-6),
        Err(SofaInterpError::NonUnitWeightSum { .. })
    ));
    let neg_weights = BarycentricWeights {
        w0: 1.2,
        w1: -0.2,
        w2: 0.0,
    };
    assert!(matches!(
        neg_weights.validate(1e-6),
        Err(SofaInterpError::NegativeWeight { .. })
    ));
    let w1_dom = BarycentricWeights {
        w0: 0.1,
        w1: 0.7,
        w2: 0.2,
    };
    let w2_dom = BarycentricWeights {
        w0: 0.1,
        w1: 0.2,
        w2: 0.7,
    };
    assert_eq!(w1_dom.dominant_vertex_index(), 1);
    assert_eq!(w2_dom.dominant_vertex_index(), 2);
}
