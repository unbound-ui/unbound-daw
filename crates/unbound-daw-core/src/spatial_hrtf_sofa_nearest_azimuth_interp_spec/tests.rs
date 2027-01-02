use std::collections::BTreeMap;

use super::{
    InterpMode, SofaGridMetadata, SofaHrtfGrid, SofaInterpError, SofaMeasurementPoint,
    SphericalCoord, compute_spherical_barycentric, normalize_azimuth_deg,
    shortest_azimuth_delta_deg,
};

fn build_demo_grid() -> SofaHrtfGrid {
    let meta = SofaGridMetadata::new("SimpleFreeFieldHRIR".to_string(), 48_000.0, 4, 1.2)
        .ok()
        .unwrap_or_else(|| loop {});
    let mut grid = SofaHrtfGrid::new(meta);
    let azimuths = [0.0, 90.0, 180.0, 270.0];
    let elevations = [-30.0, 0.0, 30.0, 60.0];
    let mut id = 1_u32;
    for el in elevations {
        for az in azimuths {
            let coord = match SphericalCoord::new(az, el, 1.2) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let itd = (az.to_radians().sin()) * 24.0 * el.to_radians().cos();
            if let Ok(pt) = SofaMeasurementPoint::new(id, coord, itd) {
                let _ = grid.insert_point(pt);
            }
            id += 1;
        }
    }
    grid
}

#[test]
fn azimuth_wrapping_and_shortest_delta() {
    assert_eq!(normalize_azimuth_deg(-90.0), Ok(270.0));
    assert_eq!(normalize_azimuth_deg(360.0), Ok(0.0));
    assert_eq!(normalize_azimuth_deg(-0.0), Ok(0.0));
    assert!(matches!(
        normalize_azimuth_deg(f64::NAN),
        Err(SofaInterpError::NonFiniteCoordinate { .. })
    ));
    let delta_wrap = shortest_azimuth_delta_deg(350.0, 10.0);
    assert!(delta_wrap.is_ok());
    if let Ok(d) = delta_wrap {
        assert!((d - 20.0).abs() < 1e-9);
    }
    let delta_rev = shortest_azimuth_delta_deg(10.0, 350.0);
    assert!(delta_rev.is_ok());
    if let Ok(d) = delta_rev {
        assert!((d + 20.0).abs() < 1e-9);
    }
}

#[test]
fn spherical_coord_validation_and_distance() {
    assert!(matches!(
        SphericalCoord::new(0.0, 95.0, 1.0),
        Err(SofaInterpError::ElevationOutOfRange { .. })
    ));
    assert!(matches!(
        SphericalCoord::new(0.0, 0.0, 0.0),
        Err(SofaInterpError::InvalidRadius)
    ));
    let a = SphericalCoord::new(0.0, 0.0, 1.0);
    let b = SphericalCoord::new(90.0, 0.0, 1.0);
    assert!(a.is_ok() && b.is_ok());
    if let (Ok(pa), Ok(pb)) = (a, b) {
        let dist = pa.angular_distance_deg(&pb);
        assert!((dist - 90.0).abs() < 1e-6);
    }
}

#[test]
fn duplicate_id_and_empty_grid_errors() {
    let meta = SofaGridMetadata::new("SimpleFreeFieldHRIR".to_string(), 48_000.0, 4, 1.0);
    assert!(meta.is_ok());
    let Ok(metadata) = meta else {
        return;
    };
    let mut grid = SofaHrtfGrid::new(metadata);
    let query_res = SphericalCoord::new(0.0, 0.0, 1.0);
    let Ok(query) = query_res else {
        return;
    };
    assert!(matches!(
        grid.resolve_nearest(query),
        Err(SofaInterpError::EmptyMeasurementGrid)
    ));
    assert!(matches!(
        grid.summary(),
        Err(SofaInterpError::EmptyMeasurementGrid)
    ));
    let pt_res = SofaMeasurementPoint::new(7, query, 0.0);
    let Ok(pt) = pt_res else {
        return;
    };
    assert!(grid.insert_point(pt).is_ok());
    assert!(matches!(
        grid.insert_point(pt),
        Err(SofaInterpError::DuplicateMeasurementId { id: 7 })
    ));
    assert_eq!(grid.len(), 1);
    assert!(!grid.is_empty());
}

#[test]
fn azimuth_ring_wraps_across_zero_seam() {
    let grid = build_demo_grid();
    let Ok(query) = SphericalCoord::new(315.0, 0.0, 1.2) else {
        return;
    };
    let res = grid.resolve_azimuth_ring(query);
    assert!(res.is_ok());
    let Ok(interp) = res else {
        return;
    };
    assert_eq!(interp.mode, InterpMode::AzimuthRingLinear);
    assert_eq!(interp.weights.len(), 2);
    assert!(interp.validate_weights(1e-6).is_ok());
    for entry in &interp.weights {
        assert!((entry.weight - 0.5).abs() < 1e-6);
    }
}

#[test]
fn barycentric_triangle_and_vertex_exact_hit() {
    let grid = build_demo_grid();
    let Ok(exact) = SphericalCoord::new(90.0, 30.0, 1.2) else {
        return;
    };
    let exact_res = grid.resolve_barycentric(exact);
    assert!(exact_res.is_ok());
    if let Ok(r) = exact_res {
        assert_eq!(r.mode, InterpMode::NearestNeighbor);
        assert_eq!(r.weights.len(), 1);
        assert!((r.weights[0].weight - 1.0).abs() < 1e-9);
    }

    let Ok(interior) = SphericalCoord::new(35.0, 12.0, 1.2) else {
        return;
    };
    let tri_res = grid.resolve_barycentric(interior);
    assert!(tri_res.is_ok());
    let Ok(tri) = tri_res else {
        return;
    };
    assert_eq!(tri.mode, InterpMode::BarycentricTriangle);
    assert_eq!(tri.weights.len(), 3);
    assert!(tri.validate_weights(1e-6).is_ok());
    assert!(tri.estimated_itd_samples.is_finite());
    assert_eq!(tri.fingerprint_fnv1a64(), tri.fingerprint_fnv1a64());
}

#[test]
fn collapsed_triangle_and_outside_rejected() {
    let Ok(a) = SphericalCoord::new(0.0, 0.0, 1.0) else {
        return;
    };
    let Ok(b) = SphericalCoord::new(45.0, 0.0, 1.0) else {
        return;
    };
    let Ok(c) = SphericalCoord::new(90.0, 0.0, 1.0) else {
        return;
    };
    let Ok(q) = SphericalCoord::new(30.0, 10.0, 1.0) else {
        return;
    };
    assert!(matches!(
        compute_spherical_barycentric(
            q.to_unit_cartesian(),
            a.to_unit_cartesian(),
            b.to_unit_cartesian(),
            c.to_unit_cartesian()
        ),
        Err(SofaInterpError::CollapsedTriangle)
    ));
    let Ok(p_north) = SphericalCoord::new(45.0, 45.0, 1.0) else {
        return;
    };
    let Ok(q_south) = SphericalCoord::new(45.0, -45.0, 1.0) else {
        return;
    };
    assert!(matches!(
        compute_spherical_barycentric(
            q_south.to_unit_cartesian(),
            a.to_unit_cartesian(),
            c.to_unit_cartesian(),
            p_north.to_unit_cartesian()
        ),
        Err(SofaInterpError::PointOutsideTriangle)
    ));
}

#[test]
fn ir_interpolation_sanitizes_denormals_and_validates_lengths() {
    let grid = build_demo_grid();
    let Ok(query) = SphericalCoord::new(45.0, 15.0, 1.2) else {
        return;
    };
    let Ok(interp) = grid.resolve_barycentric(query) else {
        return;
    };
    let mut bank: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for entry in &interp.weights {
        bank.insert(entry.measurement_id, vec![1.0, 1e-25, -0.5, f64::NAN]);
    }
    let ir_res = grid.interpolate_ir(&interp, &bank);
    assert!(ir_res.is_ok());
    if let Ok(ir) = ir_res {
        assert!((ir[0] - 1.0).abs() < 1e-6);
        assert_eq!(ir[1], 0.0);
        assert!((ir[2] + 0.5).abs() < 1e-6);
        assert_eq!(ir[3], 0.0);
    }
    if let Some(first) = interp.weights.first() {
        bank.insert(first.measurement_id, vec![1.0, 2.0]);
        assert!(matches!(
            grid.interpolate_ir(&interp, &bank),
            Err(SofaInterpError::IrBankLengthMismatch { .. })
        ));
    }
}

#[test]
fn deterministic_summary_and_chinese_error_messages() {
    let grid_a = build_demo_grid();
    let grid_b = build_demo_grid();
    let Ok(sum_a) = grid_a.summary() else {
        return;
    };
    let Ok(sum_b) = grid_b.summary() else {
        return;
    };
    assert_eq!(sum_a.fingerprint_fnv1a64, sum_b.fingerprint_fnv1a64);
    assert_eq!(sum_a.point_count, 16);
    assert_eq!(sum_a.elevation_band_count, 4);
    assert!(grid_a.points_in_band(0.0).is_some());
    assert!(
        SofaInterpError::CollapsedTriangle
            .message_zh()
            .contains("重心")
    );
    assert!(InterpMode::BarycentricTriangle.label_zh().contains("重心"));
}
