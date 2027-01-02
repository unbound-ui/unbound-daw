use super::{
    DenseMatrix, EulerOrder, EulerRotationDeg, Matrix3, NormalizationKind, RotationSpecError,
    RotationTolerancePolicy, acn_to_lm, apply_hoa_rotation, audit_euler_sweep, build_channel_table,
    build_hoa_rotation_from_so3, build_hoa_rotation_matrix, channel_count_for_order, lm_to_acn,
    n3d_normalization_factor, n3d_to_sn3d_scale, sn3d_normalization_factor, sn3d_to_n3d_scale,
    validate_group_composition, validate_inverse_roundtrip, validate_rotation_matrix,
    validate_zero_degree_invariance,
};

#[test]
fn acn_lm_roundtrip_all_supported_orders() {
    for acn in 0..64 {
        let pair = acn_to_lm(acn);
        assert!(pair.is_ok());
        if let Ok((l, m)) = pair {
            assert_eq!(lm_to_acn(l, m), Ok(acn));
        }
    }
    for order in 0..=7_u8 {
        let count = channel_count_for_order(order);
        assert_eq!(
            count,
            Ok((usize::from(order) + 1) * (usize::from(order) + 1))
        );
        let table = build_channel_table(order);
        assert!(table.is_ok());
        if let Ok(map) = table {
            assert_eq!(
                map.len(),
                (usize::from(order) + 1) * (usize::from(order) + 1)
            );
            for (&acn, spec) in &map {
                assert_eq!(lm_to_acn(spec.degree, spec.order), Ok(acn));
                assert_eq!(acn_to_lm(acn), Ok((spec.degree, spec.order)));
            }
        }
    }
    assert_eq!(
        channel_count_for_order(8),
        Err(RotationSpecError::UnsupportedOrder {
            order: 8,
            max_order: 7,
        })
    );
    assert_eq!(
        lm_to_acn(2, 3),
        Err(RotationSpecError::InvalidDegreeOrderPair {
            degree: 2,
            order: 3
        })
    );
    assert_eq!(
        acn_to_lm(64),
        Err(RotationSpecError::AcnOutOfRange {
            acn: 64,
            max_acn: 63,
        })
    );
}

#[test]
fn sn3d_and_n3d_normalization_factors_exact() {
    for degree in 0..=7_u8 {
        let to_sn3d = n3d_to_sn3d_scale(degree);
        let to_n3d = sn3d_to_n3d_scale(degree);
        if let (Ok(a), Ok(b)) = (to_sn3d, to_n3d) {
            assert!((a * b - 1.0).abs() < 1e-14);
        } else {
            assert!(false);
        }
        let s0 = sn3d_normalization_factor(degree, 0);
        assert!(s0.is_ok());
        if let Ok(v) = s0 {
            assert!((v - 1.0).abs() < 1e-15);
        }
        let n0 = n3d_normalization_factor(degree, 0);
        if let Ok(v) = n0 {
            assert!((v - (2.0 * f64::from(degree) + 1.0).sqrt()).abs() < 1e-14);
        }
    }
    if let (Ok(p1), Ok(m1)) = (
        sn3d_normalization_factor(3, 2),
        sn3d_normalization_factor(3, -2),
    ) {
        assert!((p1 - m1).abs() < 1e-15);
    } else {
        assert!(false);
    }
}

#[test]
fn base_so3_euler_orders_are_proper_rotations() {
    let orders = [
        EulerOrder::Zyx,
        EulerOrder::Yxz,
        EulerOrder::Xyz,
        EulerOrder::Zyz,
        EulerOrder::Xzx,
    ];
    for order in orders {
        let rot = EulerRotationDeg::new(37.5, -21.25, 64.0, order);
        let mat = Matrix3::from_euler(rot);
        assert!(mat.is_ok());
        if let Ok(m) = mat {
            let report = m.validate_so3(1e-13);
            assert!(report.is_ok());
            if let Ok(r) = report {
                assert!(r.passed);
                assert!(r.max_orthogonality_error < 1e-13);
                assert!(r.det_error < 1e-13);
            }
            let v = m.apply([1.0, 2.0, -3.0]);
            let norm_in = (1.0_f64 + 4.0 + 9.0).sqrt();
            let norm_out = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((norm_in - norm_out).abs() < 1e-13);
        }
    }
}

#[test]
fn hoa_rotation_orthogonality_up_to_order_7() {
    let rot = EulerRotationDeg::new(42.0, -18.5, 29.75, EulerOrder::Zyx);
    let policy = RotationTolerancePolicy::strict();
    for order in 0..=7_u8 {
        let mat = build_hoa_rotation_matrix(rot, order);
        assert!(mat.is_ok());
        if let Ok(m) = mat {
            let report = validate_rotation_matrix(&m, order, NormalizationKind::Sn3d, policy);
            assert!(report.is_ok());
            if let Ok(rep) = report {
                assert!(rep.passed);
                assert_eq!(
                    rep.channel_count,
                    (usize::from(order) + 1) * (usize::from(order) + 1)
                );
                assert!(rep.max_orthogonality_error < 1e-12);
                assert!(rep.block_leakage_error < 1e-15);
                assert!(rep.global_energy_preservation_error < 1e-12);
                assert_eq!(rep.blocks.len(), usize::from(order) + 1);
                for block in rep.blocks.values() {
                    assert!(block.passed);
                    assert!(block.det_error < 1e-12);
                }
            }
            let w_err = validate_zero_degree_invariance(&m, 1e-15);
            assert!(w_err.is_ok());
            if let Ok(e) = w_err {
                assert!(e < 1e-15);
            }
        }
    }
}

#[test]
fn group_composition_and_inverse_roundtrip_hold() {
    let r1_res = Matrix3::from_euler(EulerRotationDeg::new(25.0, 15.0, -10.0, EulerOrder::Zyx));
    let r2_res = Matrix3::from_euler(EulerRotationDeg::new(-40.0, 32.0, 55.0, EulerOrder::Yxz));
    if let (Ok(r1), Ok(r2)) = (r1_res, r2_res) {
        let r12 = r2.multiply(&r1);
        let r1_inv = r1.transpose();
        if let (Ok(h1), Ok(h2), Ok(h12), Ok(h1_inv)) = (
            build_hoa_rotation_from_so3(&r1, 5),
            build_hoa_rotation_from_so3(&r2, 5),
            build_hoa_rotation_from_so3(&r12, 5),
            build_hoa_rotation_from_so3(&r1_inv, 5),
        ) {
            let comp_err = validate_group_composition(&h1, &h2, &h12, 1e-12);
            assert!(comp_err.is_ok());
            if let Ok(e) = comp_err {
                assert!(e < 1e-12);
            }
            let inv_err = validate_inverse_roundtrip(&h1, &h1_inv, 1e-12);
            assert!(inv_err.is_ok());
            if let Ok(e) = inv_err {
                assert!(e < 1e-12);
            }
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn yaw_ninety_degrees_swaps_horizontal_axes_acn() {
    let rot = EulerRotationDeg::new(90.0, 0.0, 0.0, EulerOrder::Zyx);
    if let Ok(mat) = build_hoa_rotation_matrix(rot, 1) {
        let input = [1.0, 0.0, 0.0, 1.0];
        let out = apply_hoa_rotation(&mat, &input);
        assert!(out.is_ok());
        if let Ok(y) = out {
            assert!((y[0] - 1.0).abs() < 1e-14);
            assert!((y[1] - 1.0).abs() < 1e-14);
            assert!(y[2].abs() < 1e-14);
            assert!(y[3].abs() < 1e-14);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn rejects_non_orthogonal_and_leaky_matrices() {
    let rot = EulerRotationDeg::new(30.0, 20.0, 10.0, EulerOrder::Zyx);
    if let Ok(mut mat) = build_hoa_rotation_matrix(rot, 2) {
        let _ = mat.set(0, 1, 0.05);
        let report = validate_rotation_matrix(
            &mat,
            2,
            NormalizationKind::Sn3d,
            RotationTolerancePolicy::strict(),
        );
        assert!(report.is_ok());
        if let Ok(rep) = report {
            assert!(!rep.passed);
            assert!(rep.block_leakage_error >= 0.05);
        }
    } else {
        assert!(false);
    }

    let bad = DenseMatrix::from_vec(
        4,
        vec![
            1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    );
    assert!(bad.is_ok());
    if let Ok(m) = bad {
        let rep = validate_rotation_matrix(
            &m,
            1,
            NormalizationKind::N3d,
            RotationTolerancePolicy::realtime_f32_compatible(),
        );
        assert!(rep.is_ok());
        if let Ok(r) = rep {
            assert!(!r.passed);
            assert!(r.max_orthogonality_error > 2.9);
        }
    }
}

#[test]
fn euler_sweep_and_chinese_error_messages() {
    let sweep = [
        EulerRotationDeg::identity(EulerOrder::Zyx),
        EulerRotationDeg::new(90.0, 0.0, 0.0, EulerOrder::Zyx),
        EulerRotationDeg::new(-135.0, 45.0, -60.0, EulerOrder::Zyx),
        EulerRotationDeg::new(180.0, -89.5, 179.9, EulerOrder::Xyz),
        EulerRotationDeg::new(33.3, 90.0, -17.2, EulerOrder::Zyz),
        EulerRotationDeg::new(-72.0, 12.5, 118.0, EulerOrder::Xzx),
    ];
    let summary = audit_euler_sweep(4, &sweep, RotationTolerancePolicy::strict());
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.passed_cases, sweep.len());
        assert_eq!(s.failed_cases, 0);
        assert!(s.failed_degrees.is_empty());
        assert!(s.worst_orthogonality_error < 1e-12);
        assert!(s.worst_det_error < 1e-12);
    }

    let empty = audit_euler_sweep(2, &[], RotationTolerancePolicy::strict());
    assert_eq!(empty, Err(RotationSpecError::EmptyRotationSweep));
    if let Err(err) = empty {
        assert!(!err.message_zh().is_empty());
        assert!(err.to_string().contains("空"));
    }

    let nan_res = Matrix3::from_euler(EulerRotationDeg::new(f64::NAN, 0.0, 0.0, EulerOrder::Zyx));
    assert_eq!(
        nan_res,
        Err(RotationSpecError::NonFiniteValue { field: "偏航角" })
    );
    if let Err(err) = nan_res {
        assert!(err.message_zh().contains("NaN"));
    }
}
