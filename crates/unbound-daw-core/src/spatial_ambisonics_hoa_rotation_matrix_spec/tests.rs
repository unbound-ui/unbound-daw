use super::{
    AmbisonicsOrder, EulerAngles, HoaRotationMatrix, HoaRotationSpecError, RotationOrder,
    SphericalDirection, encode_acn_sn3d, energy_conservation_error, total_energy_norm,
    validate_energy_conservation,
};
use std::f64::consts::FRAC_PI_2;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "数值差异超出容差：actual={actual}, expected={expected}, diff={diff:.3e}, tol={tol:.3e}"
    );
}

#[test]
fn order_channel_counts_and_acn_mapping() {
    assert_eq!(AmbisonicsOrder::Order1.channel_count(), 4);
    assert_eq!(AmbisonicsOrder::Order2.channel_count(), 9);
    assert_eq!(AmbisonicsOrder::Order3.channel_count(), 16);
    assert_eq!(AmbisonicsOrder::from_degree(1), Ok(AmbisonicsOrder::Order1));
    assert_eq!(AmbisonicsOrder::from_degree(2), Ok(AmbisonicsOrder::Order2));
    assert_eq!(AmbisonicsOrder::from_degree(3), Ok(AmbisonicsOrder::Order3));
    assert_eq!(
        AmbisonicsOrder::from_degree(0),
        Err(HoaRotationSpecError::InvalidOrderValue { order: 0 })
    );
    assert_eq!(
        AmbisonicsOrder::from_degree(4),
        Err(HoaRotationSpecError::InvalidOrderValue { order: 4 })
    );
    assert_eq!(AmbisonicsOrder::acn_index(0, 0), Some(0));
    assert_eq!(AmbisonicsOrder::acn_index(1, -1), Some(1));
    assert_eq!(AmbisonicsOrder::acn_index(1, 0), Some(2));
    assert_eq!(AmbisonicsOrder::acn_index(1, 1), Some(3));
    assert_eq!(AmbisonicsOrder::acn_index(1, 2), None);
    assert_eq!(AmbisonicsOrder::acn_to_degree_harmonic(0), (0, 0));
    assert_eq!(AmbisonicsOrder::acn_to_degree_harmonic(4), (2, -2));
    assert_eq!(AmbisonicsOrder::acn_to_degree_harmonic(8), (2, 2));
    assert_eq!(AmbisonicsOrder::acn_to_degree_harmonic(15), (3, 3));
}

#[test]
fn zero_euler_produces_identity_matrix_all_orders() {
    let orders = [
        AmbisonicsOrder::Order1,
        AmbisonicsOrder::Order2,
        AmbisonicsOrder::Order3,
    ];
    for order in orders {
        let angles = match EulerAngles::new(0.0, 0.0, 0.0, RotationOrder::Zyx) {
            Ok(a) => a,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let mat = match HoaRotationMatrix::from_euler(order, angles) {
            Ok(m) => m,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let dim = mat.dimension();
        assert_eq!(dim, order.channel_count());
        for r in 0..dim {
            for c in 0..dim {
                let expected = if r == c { 1.0 } else { 0.0 };
                let actual = mat.get(r, c).unwrap_or(f64::NAN);
                assert_close(actual, expected, 1e-12);
            }
        }
        assert!(mat.validate_orthogonality(1e-10).is_ok());
    }
}

#[test]
fn yaw_90_degrees_rotates_front_to_left_exactly() {
    let front = match SphericalDirection::new(0.0, 0.0) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let left = match SphericalDirection::new(FRAC_PI_2, 0.0) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let angles = match EulerAngles::new(FRAC_PI_2, 0.0, 0.0, RotationOrder::Zyx) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for order in [
        AmbisonicsOrder::Order1,
        AmbisonicsOrder::Order2,
        AmbisonicsOrder::Order3,
    ] {
        let encoded_front = match encode_acn_sn3d(order, front) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let encoded_left = match encode_acn_sn3d(order, left) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let rot = match HoaRotationMatrix::from_euler(order, angles) {
            Ok(m) => m,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let rotated = match rot.rotate_vector(&encoded_front) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        for (a, b) in rotated.iter().zip(encoded_left.iter()) {
            assert_close(*a, *b, 1e-10);
        }
        assert!(validate_energy_conservation(&encoded_front, &rotated, 1e-10).is_ok());
    }
}

#[test]
fn orthogonality_and_energy_conservation_across_all_rotation_orders() {
    let rotation_orders = [
        RotationOrder::Zyx,
        RotationOrder::Zxy,
        RotationOrder::Yxz,
        RotationOrder::Yzx,
        RotationOrder::Xyz,
        RotationOrder::Xzy,
    ];
    let dir = match SphericalDirection::new(0.73, -0.41) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let cart = match dir.to_cartesian() {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for &rot_order in &rotation_orders {
        let angles = match EulerAngles::new(0.62, -0.35, 1.07, rot_order) {
            Ok(a) => a,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let r3 = match angles.to_rotation_matrix_3x3() {
            Ok(m) => m,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let rx = r3[0][0] * cart[0] + r3[0][1] * cart[1] + r3[0][2] * cart[2];
        let ry = r3[1][0] * cart[0] + r3[1][1] * cart[1] + r3[1][2] * cart[2];
        let rz = r3[2][0] * cart[0] + r3[2][1] * cart[1] + r3[2][2] * cart[2];
        let rotated_dir = match SphericalDirection::new(ry.atan2(rx), rz.clamp(-1.0, 1.0).asin()) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        for order in [
            AmbisonicsOrder::Order1,
            AmbisonicsOrder::Order2,
            AmbisonicsOrder::Order3,
        ] {
            let mat = match HoaRotationMatrix::from_euler(order, angles) {
                Ok(m) => m,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            let residual = mat.orthogonality_residual();
            assert!(residual <= 1e-10, "正交性残差过大：{residual:.3e}");
            let before = match encode_acn_sn3d(order, dir) {
                Ok(v) => v,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            let expected = match encode_acn_sn3d(order, rotated_dir) {
                Ok(v) => v,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            let after = match mat.rotate_vector(&before) {
                Ok(v) => v,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            for (a, b) in after.iter().zip(expected.iter()) {
                assert_close(*a, *b, 1e-10);
            }
            let expected_norm = ((order.degree() + 1) as f64).sqrt();
            let norm_before = match total_energy_norm(&before) {
                Ok(n) => n,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            assert_close(norm_before, expected_norm, 1e-10);
            let e_err = match energy_conservation_error(&before, &after) {
                Ok(e) => e,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            assert!(e_err <= 1e-10, "能量守恒误差过大：{e_err:.3e}");
        }
    }
}

#[test]
fn forward_and_inverse_rotation_cancel_out() {
    let angles = match EulerAngles::new(0.45, 0.29, -0.88, RotationOrder::Yxz) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let forward = match HoaRotationMatrix::from_euler(AmbisonicsOrder::Order3, angles) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let inverse = forward.transpose();
    let product = match forward.multiply(&inverse) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let id = HoaRotationMatrix::identity(AmbisonicsOrder::Order3);
    for r in 0..16 {
        for c in 0..16 {
            let a = product.get(r, c).unwrap_or(f64::NAN);
            let b = id.get(r, c).unwrap_or(f64::NAN);
            assert_close(a, b, 1e-10);
        }
    }
    let dir = match SphericalDirection::new(-1.12, 0.51) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let orig = match encode_acn_sn3d(AmbisonicsOrder::Order3, dir) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let once = match forward.rotate_vector(&orig) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let back = match inverse.rotate_vector(&once) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for (a, b) in orig.iter().zip(back.iter()) {
        assert_close(*a, *b, 1e-10);
    }
}

#[test]
fn rejects_non_finite_and_invalid_inputs_with_chinese_display() {
    let dir_err = SphericalDirection::new(f64::NAN, 0.0);
    assert!(matches!(
        dir_err,
        Err(HoaRotationSpecError::NonFiniteDirection { .. })
    ));
    if let Err(err) = dir_err {
        assert!(err.to_string().contains("非有限"));
    }

    let elev_err = SphericalDirection::new(0.0, 2.0);
    assert!(matches!(
        elev_err,
        Err(HoaRotationSpecError::ElevationOutOfRange { .. })
    ));
    if let Err(err) = elev_err {
        assert!(err.to_string().contains("仰角"));
    }

    let euler_err = EulerAngles::new(0.0, f64::INFINITY, 0.0, RotationOrder::Zyx);
    assert!(matches!(
        euler_err,
        Err(HoaRotationSpecError::NonFiniteEulerAngles { .. })
    ));
    if let Err(err) = euler_err {
        assert!(err.to_string().contains("欧拉角"));
    }

    let mat = HoaRotationMatrix::identity(AmbisonicsOrder::Order1);
    let len_err = mat.rotate_vector(&[1.0, 0.0]);
    assert!(matches!(
        len_err,
        Err(HoaRotationSpecError::ChannelCountMismatch {
            expected: 4,
            actual: 2
        })
    ));
    if let Err(err) = len_err {
        assert!(err.to_string().contains("通道数量"));
    }

    let nan_vec_err = mat.rotate_vector(&[1.0, f64::NAN, 0.0, 0.0]);
    assert!(matches!(
        nan_vec_err,
        Err(HoaRotationSpecError::NonFiniteVectorElement { index: 1, .. })
    ));
    if let Err(err) = nan_vec_err {
        assert!(err.to_string().contains("非有限"));
    }

    let mut bad_raw = vec![0.0; 16];
    bad_raw[0] = 2.0;
    let non_orth = match HoaRotationMatrix::from_raw(AmbisonicsOrder::Order1, bad_raw) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let orth_err = non_orth.validate_orthogonality(1e-10);
    assert!(matches!(
        orth_err,
        Err(HoaRotationSpecError::NonOrthogonalMatrix { .. })
    ));
    if let Err(err) = orth_err {
        assert!(err.to_string().contains("正交性"));
    }

    let energy_err =
        validate_energy_conservation(&[1.0, 0.0, 0.0, 0.0], &[2.0, 0.0, 0.0, 0.0], 1e-10);
    assert!(matches!(
        energy_err,
        Err(HoaRotationSpecError::EnergyConservationViolated { .. })
    ));
    if let Err(err) = energy_err {
        assert!(err.to_string().contains("能量守恒"));
    }
}
