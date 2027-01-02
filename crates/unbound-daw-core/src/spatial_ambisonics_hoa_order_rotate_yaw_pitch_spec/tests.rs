use super::{
    AcnChannel, HoaEulerAnglesRad, HoaOrder, HoaRotationError, HoaRotationMatrix, HoaRotationSpec,
    audit_rotation_spec, encode_direction_sn3d, evaluate_rotation_energy,
};

fn rotate_vec3(mat: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        mat[0][0] * v[0] + mat[0][1] * v[1] + mat[0][2] * v[2],
        mat[1][0] * v[0] + mat[1][1] * v[1] + mat[1][2] * v[2],
        mat[2][0] * v[0] + mat[2][1] * v[1] + mat[2][2] * v[2],
    ]
}

fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    let mut best = 0.0f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let d = (x - y).abs();
        if d > best {
            best = d;
        }
    }
    best
}

#[test]
fn acn_channel_mapping_roundtrip_order3() {
    let channels = AcnChannel::all_for_order(HoaOrder::Third);
    assert_eq!(channels.len(), 16);
    for ch in channels {
        let rebuilt = AcnChannel::from_lm(ch.order, ch.degree_m);
        assert_eq!(rebuilt, Ok(ch));
    }
    assert_eq!(
        AcnChannel::from_acn(16, HoaOrder::Third),
        Err(HoaRotationError::ChannelCountMismatch {
            expected: 16,
            actual: 17,
        })
    );
}

#[test]
fn order_validation_rejects_out_of_range() {
    assert_eq!(HoaOrder::from_order(1), Ok(HoaOrder::First));
    assert_eq!(HoaOrder::from_order(2), Ok(HoaOrder::Second));
    assert_eq!(HoaOrder::from_order(3), Ok(HoaOrder::Third));
    assert_eq!(
        HoaOrder::from_order(0),
        Err(HoaRotationError::InvalidOrder { order: 0 })
    );
    assert_eq!(
        HoaOrder::from_order(4),
        Err(HoaRotationError::InvalidOrder { order: 4 })
    );
}

#[test]
fn identity_rotation_preserves_frame() {
    let euler = HoaEulerAnglesRad::zero();
    let mat = match HoaRotationMatrix::from_euler(HoaOrder::Third, euler) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let input = [
        0.5, -0.3, 0.2, 0.8, 0.1, -0.2, 0.4, -0.5, 0.6, -0.1, 0.25, -0.35, 0.45, -0.55, 0.65, -0.75,
    ];
    let mut output = [0.0f64; 16];
    assert!(mat.rotate_frame(&input, &mut output).is_ok());
    assert!(max_abs_diff(&input, &output) < 1.0e-12);
    assert!(mat.max_orthogonality_error() < 1.0e-12);
}

#[test]
fn sn3d_equivariance_holds_for_arbitrary_euler_angles() {
    let euler = match HoaEulerAnglesRad::from_degrees(37.5, -24.0, 51.25) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let r3 = euler.rotation_matrix_3x3();
    let mat = match HoaRotationMatrix::from_euler(HoaOrder::Third, euler) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let dirs = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.4, -0.7, 0.6],
        [-0.8, -0.2, 0.55],
        [0.25, 0.65, -0.7],
    ];
    for dir in dirs {
        let mut src_sh = [0.0f64; 16];
        let mut via_matrix = [0.0f64; 16];
        let mut via_dir = [0.0f64; 16];
        assert!(encode_direction_sn3d(HoaOrder::Third, dir, &mut src_sh).is_ok());
        assert!(mat.rotate_frame(&src_sh, &mut via_matrix).is_ok());
        let rotated_dir = rotate_vec3(&r3, dir);
        assert!(encode_direction_sn3d(HoaOrder::Third, rotated_dir, &mut via_dir).is_ok());
        let diff = max_abs_diff(&via_matrix, &via_dir);
        assert!(diff < 1.0e-11, "diff={diff}");
    }
}

#[test]
fn orthogonality_determinant_and_inverse_hold() {
    let euler = match HoaEulerAnglesRad::from_degrees(-123.4, 41.8, -68.2) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let mat = match HoaRotationMatrix::from_euler(HoaOrder::Third, euler) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    assert!(mat.max_orthogonality_error() < 1.0e-11);
    let dets = mat.block_determinants();
    for det in dets {
        assert!((det - 1.0).abs() < 1.0e-11, "det={det}");
    }
    let inv = mat.transpose();
    let prod = match inv.multiply(&mat) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let ident = HoaRotationMatrix::identity(HoaOrder::Third);
    for r in 0..16 {
        for c in 0..16 {
            assert!((prod.get(r, c) - ident.get(r, c)).abs() < 1.0e-11);
        }
    }
}

#[test]
fn composition_homomorphism_matches_3x3_product() {
    let e1 = match HoaEulerAnglesRad::from_degrees(22.0, -15.0, 33.0) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let e2 = match HoaEulerAnglesRad::from_degrees(-48.0, 29.0, -11.0) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let r1 = e1.rotation_matrix_3x3();
    let r2 = e2.rotation_matrix_3x3();
    let mut r12 = [[0.0f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            r12[r][c] = r1[r][0] * r2[0][c] + r1[r][1] * r2[1][c] + r1[r][2] * r2[2][c];
        }
    }
    let m1 = match HoaRotationMatrix::from_rotation_3x3(HoaOrder::Third, r1) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let m2 = match HoaRotationMatrix::from_rotation_3x3(HoaOrder::Third, r2) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let m_direct = match HoaRotationMatrix::from_rotation_3x3(HoaOrder::Third, r12) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let m_composed = match m1.multiply(&m2) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    for r in 0..16 {
        for c in 0..16 {
            assert!((m_composed.get(r, c) - m_direct.get(r, c)).abs() < 1.0e-11);
        }
    }
}

#[test]
fn pure_yaw_90_degrees_maps_front_to_left() {
    let euler = match HoaEulerAnglesRad::from_degrees(90.0, 0.0, 0.0) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let mat = match HoaRotationMatrix::from_euler(HoaOrder::First, euler) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let mut front = [0.0f64; 4];
    let mut left = [0.0f64; 4];
    let mut rotated = [0.0f64; 4];
    assert!(encode_direction_sn3d(HoaOrder::First, [1.0, 0.0, 0.0], &mut front).is_ok());
    assert!(encode_direction_sn3d(HoaOrder::First, [0.0, 1.0, 0.0], &mut left).is_ok());
    assert!(mat.rotate_frame(&front, &mut rotated).is_ok());
    assert!(max_abs_diff(&rotated, &left) < 1.0e-12);
}

#[test]
fn energy_conservation_and_audit_pass() {
    let euler = match HoaEulerAnglesRad::from_degrees(63.0, -31.5, 19.25) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let spec = HoaRotationSpec::default_for_order(HoaOrder::Third, euler);
    let mut frame = [0.0f64; 16];
    assert!(encode_direction_sn3d(HoaOrder::Third, [0.3, -0.5, 0.8], &mut frame).is_ok());
    let audit = match audit_rotation_spec(&spec, &frame) {
        Ok(a) => a,
        Err(_) => return assert!(false),
    };
    assert!(audit.passed);
    assert!(audit.failure_reasons_zh.is_empty());
    assert!(audit.energy_report.within_tolerance);
    assert!(audit.energy_report.relative_drift < 1.0e-12);
    for l in 0..=3 {
        let drift = audit.energy_report.per_order_drift.get(&l).copied();
        assert!(matches!(drift, Some(v) if v < 1.0e-12));
    }
}

#[test]
fn energy_report_detects_drift() {
    let mat = HoaRotationMatrix::identity(HoaOrder::Second);
    let input = [1.0, 0.2, -0.1, 0.3, 0.05, -0.05, 0.1, 0.2, -0.15];
    let mut output = input;
    output[4] *= 1.1;
    let report = match evaluate_rotation_energy(&mat, &input, &output, 1.0e-6) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(!report.within_tolerance);
}

#[test]
fn non_finite_inputs_return_chinese_errors() {
    let err_angle = HoaEulerAnglesRad::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        err_angle,
        Err(HoaRotationError::NonFiniteAngle { .. })
    ));
    if let Err(e) = err_angle {
        assert!(e.message_zh().contains("旋转欧拉角"));
    }
    let mat = HoaRotationMatrix::identity(HoaOrder::First);
    let bad_frame = [1.0, f64::INFINITY, 0.0, 0.0];
    let mut out = [0.0f64; 4];
    let err_sample = mat.rotate_frame(&bad_frame, &mut out);
    assert!(matches!(
        err_sample,
        Err(HoaRotationError::NonFiniteSample { channel: 1 })
    ));
    if let Err(e) = err_sample {
        assert!(e.message_zh().contains("非法数值"));
    }
}

#[test]
fn rotate_frame_in_place_matches_out_of_place() {
    let euler = match HoaEulerAnglesRad::from_degrees(-15.0, 27.0, 42.0) {
        Ok(e) => e,
        Err(_) => return assert!(false),
    };
    let mat = match HoaRotationMatrix::from_euler(HoaOrder::Second, euler) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let src = [0.7, -0.2, 0.4, -0.6, 0.1, 0.3, -0.5, 0.2, -0.1];
    let mut out_of_place = [0.0f64; 9];
    let mut in_place = src;
    assert!(mat.rotate_frame(&src, &mut out_of_place).is_ok());
    assert!(mat.rotate_frame_in_place(&mut in_place).is_ok());
    assert!(max_abs_diff(&out_of_place, &in_place) < 1.0e-15);
}
