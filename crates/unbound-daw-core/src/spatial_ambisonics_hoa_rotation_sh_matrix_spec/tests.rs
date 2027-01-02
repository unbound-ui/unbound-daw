use super::{
    BlockInterpolationConfig, CartesianMatrix3, EulerAngles, HoaRotationError, HoaRotationMatrix,
    InterpolationCurve, NormalizationScheme, UnitQuaternion, acn_index, acn_to_degree_m,
    audit_energy_conservation, audit_orthogonality, channel_count_for_order, convert_normalization,
    default_audit_tolerance, encode_plane_wave, max_hoa_order, min_hoa_order,
    plan_block_rotation_interpolation, recommended_max_step_rad, sn3d_to_n3d_gain, spec_id,
    validate_order, wrap_angle_pi,
};
use core::f64::consts::PI;

fn assert_near(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "数值不匹配：实际={}，目标={}，差值={}，容差={}",
        actual,
        target,
        (actual - target).abs(),
        eps
    );
}

fn assert_mat3_near(a: &CartesianMatrix3, b: &CartesianMatrix3, eps: f64) {
    for r in 0..3 {
        for c in 0..3 {
            assert_near(a.m[r][c], b.m[r][c], eps);
        }
    }
}

#[test]
fn test_spec_metadata_and_acn_indexing_roundtrip() -> Result<(), HoaRotationError> {
    assert_eq!(spec_id(), "SPATIAL-W92");
    assert_eq!(min_hoa_order(), 1);
    assert_eq!(max_hoa_order(), 5);
    assert!(default_audit_tolerance() > 0.0);
    assert!(recommended_max_step_rad() > 0.0);

    for (order, required_channels) in [(1, 4), (2, 9), (3, 16), (4, 25), (5, 36)] {
        validate_order(order)?;
        assert_eq!(channel_count_for_order(order)?, required_channels);
        let mut cursor = 0usize;
        for degree in 0..=order {
            let deg_i = degree as isize;
            for m in -deg_i..=deg_i {
                let idx = acn_index(degree, m)?;
                assert_eq!(idx, cursor);
                assert_eq!(acn_to_degree_m(idx, order)?, (degree, m));
                cursor += 1;
            }
        }
        assert_eq!(cursor, required_channels);
    }

    assert_near(sn3d_to_n3d_gain(0), 1.0, 1.0e-12);
    assert_near(sn3d_to_n3d_gain(1), 3.0f64.sqrt(), 1.0e-12);
    assert_near(sn3d_to_n3d_gain(5), 11.0f64.sqrt(), 1.0e-12);
    assert_near(wrap_angle_pi(3.0 * PI), PI, 1.0e-12);
    assert_near(wrap_angle_pi(-3.0 * PI), PI, 1.0e-12);
    Ok(())
}

#[test]
fn test_euler_quaternion_bidirectional_and_gimbal_lock() -> Result<(), HoaRotationError> {
    let cases = [
        (0.0, 0.0, 0.0),
        (35.0, -22.5, 48.0),
        (-135.0, 40.0, -75.0),
        (179.0, -65.0, 120.0),
        (60.0, 90.0, 0.0),
        (-45.0, -90.0, 0.0),
    ];

    for (yaw_d, pitch_d, roll_d) in cases {
        let euler = EulerAngles::from_degrees(yaw_d, pitch_d, roll_d)?;
        let (yd, pd, rd) = euler.to_degrees();
        assert_near(yd, yaw_d, 1.0e-9);
        assert_near(pd, pitch_d, 1.0e-9);
        assert_near(rd, roll_d, 1.0e-9);

        let mat_from_euler = CartesianMatrix3::from_euler(euler)?;
        let quat = UnitQuaternion::from_euler(euler)?;
        let mat_from_quat = quat.to_cartesian_matrix();
        assert_mat3_near(&mat_from_euler, &mat_from_quat, 1.0e-12);
        assert_near(mat_from_quat.determinant(), 1.0, 1.0e-12);
        assert!(mat_from_quat.max_orthogonality_error() < 1.0e-12);

        let roundtrip_euler = quat.to_euler();
        let mat_roundtrip = CartesianMatrix3::from_euler(roundtrip_euler)?;
        assert_mat3_near(&mat_from_quat, &mat_roundtrip, 1.0e-11);
    }
    Ok(())
}

#[test]
fn test_axis_angle_and_quaternion_algebra() -> Result<(), HoaRotationError> {
    let q_z = UnitQuaternion::from_axis_angle([0.0, 0.0, 2.0], 0.5 * PI)?;
    let mat = q_z.to_cartesian_matrix();
    let rotated = mat.transform_vec3([1.0, 0.0, 0.0]);
    assert_near(rotated[0], 0.0, 1.0e-12);
    assert_near(rotated[1], 1.0, 1.0e-12);
    assert_near(rotated[2], 0.0, 1.0e-12);

    let prod = q_z.multiply(q_z.conjugate());
    assert_near(
        prod.angular_distance_rad(UnitQuaternion::identity()),
        0.0,
        1.0e-12,
    );

    let mid = UnitQuaternion::identity().slerp(q_z, 0.5);
    assert_near(
        mid.angular_distance_rad(UnitQuaternion::identity()),
        0.25 * PI,
        1.0e-12,
    );
    Ok(())
}

#[test]
fn test_orthogonality_and_determinant_across_orders_1_to_5() -> Result<(), HoaRotationError> {
    let euler = EulerAngles::from_degrees(47.3, -31.8, 63.4)?;

    for order in 1..=5 {
        for norm in [NormalizationScheme::Sn3d, NormalizationScheme::N3d] {
            let mat = HoaRotationMatrix::from_euler(order, norm, euler)?;
            assert_eq!(mat.order(), order);
            assert_eq!(mat.normalization(), norm);
            assert_eq!(mat.channel_count(), (order + 1) * (order + 1));

            let report = audit_orthogonality(&mat, 1.0e-11)?;
            assert!(report.passed, "{}", report.diagnostic_zh);
            assert!(report.max_abs_error < 1.0e-11);
            assert!(report.total_frobenius_error < 1.0e-10);
            assert_near(report.cartesian_determinant, 1.0, 1.0e-12);
            assert!(report.failed_degrees.is_empty());
            assert!(report.diagnostic_zh.contains("正交性校验通过"));
        }
    }
    Ok(())
}

#[test]
fn test_plane_wave_rotation_equivariance_order_5_sn3d_and_n3d() -> Result<(), HoaRotationError> {
    let euler = EulerAngles::from_degrees(53.0, -27.5, 41.2)?;
    let cart = CartesianMatrix3::from_euler(euler)?;
    let directions = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.6, -0.5, 0.6244997998398398],
        [-0.35, 0.72, -0.5992495306631454],
    ];

    for norm in [NormalizationScheme::Sn3d, NormalizationScheme::N3d] {
        let sh_rot = HoaRotationMatrix::from_euler(5, norm, euler)?;
        for dir in directions {
            let encoded = encode_plane_wave(5, norm, dir)?;
            let rotated_sh = sh_rot.rotate_coefficients(&encoded)?;
            let rotated_dir = cart.transform_vec3(dir);
            let reference_sh = encode_plane_wave(5, norm, rotated_dir)?;
            assert_eq!(rotated_sh.len(), reference_sh.len());
            for (ch, (&actual, &target)) in rotated_sh.iter().zip(reference_sh.iter()).enumerate() {
                assert!(
                    (actual - target).abs() < 1.0e-11,
                    "平面波等变性误差过大（通道 {}）：实际={}，目标={}",
                    ch,
                    actual,
                    target
                );
            }
        }
    }
    Ok(())
}

#[test]
fn test_group_homomorphism_and_inverse_identity() -> Result<(), HoaRotationError> {
    let r1 = HoaRotationMatrix::from_euler(
        5,
        NormalizationScheme::Sn3d,
        EulerAngles::from_degrees(28.0, -19.0, 74.0)?,
    )?;
    let r2 = HoaRotationMatrix::from_euler(
        5,
        NormalizationScheme::Sn3d,
        EulerAngles::from_degrees(-64.0, 42.0, -33.0)?,
    )?;

    let composed = r1.compose(&r2)?;
    let direct_q = r1.quaternion().multiply(r2.quaternion());
    let direct = HoaRotationMatrix::from_quaternion(5, NormalizationScheme::Sn3d, direct_q)?;
    let dense_composed = composed.to_dense_matrix();
    let dense_direct = direct.to_dense_matrix();
    for r in 0..36 {
        for c in 0..36 {
            assert_near(dense_composed[r][c], dense_direct[r][c], 1.0e-11);
        }
    }

    let identity_check = r1.compose(&r1.inverse())?;
    let dense_id = identity_check.to_dense_matrix();
    for r in 0..36 {
        for c in 0..36 {
            let target = if r == c { 1.0 } else { 0.0 };
            assert_near(dense_id[r][c], target, 1.0e-11);
        }
    }
    Ok(())
}

#[test]
fn test_block_diagonal_sparsity_and_zero_order_invariance() -> Result<(), HoaRotationError> {
    let mat = HoaRotationMatrix::from_euler(
        4,
        NormalizationScheme::Sn3d,
        EulerAngles::from_degrees(112.0, -51.0, 29.0)?,
    )?;
    let dense = mat.to_dense_matrix();
    assert_eq!(dense.len(), 25);
    assert_near(dense[0][0], 1.0, 1.0e-14);

    for r in 0..25 {
        let (deg_r, _) = acn_to_degree_m(r, 4)?;
        for c in 0..25 {
            let (deg_c, _) = acn_to_degree_m(c, 4)?;
            if deg_r != deg_c {
                assert_near(dense[r][c], 0.0, 0.0);
            }
        }
    }

    let blk1 = mat.block(1)?;
    assert_eq!(blk1.degree(), 1);
    assert_eq!(blk1.size(), 3);
    assert!(blk1.get(-1, 1).is_ok());
    assert!(blk1.get(2, 0).is_err());
    assert!(blk1.get(0, -2).is_err());
    assert!(mat.block(5).is_err());
    Ok(())
}

#[test]
fn test_energy_conservation_across_all_degrees() -> Result<(), HoaRotationError> {
    let mat = HoaRotationMatrix::from_euler(
        5,
        NormalizationScheme::N3d,
        EulerAngles::from_degrees(-82.5, 36.2, -114.0)?,
    )?;
    let mut input = Vec::with_capacity(36);
    for idx in 0..36 {
        let phase = (idx as f64 + 1.0) * 0.37;
        input.push(phase.sin() * 0.8 + (phase * 0.5).cos() * 0.25);
    }

    let energy_report = audit_energy_conservation(&mat, &input, 1.0e-11)?;
    assert!(energy_report.passed, "{}", energy_report.diagnostic_zh);
    assert!(energy_report.rel_norm_error < 1.0e-12);
    assert!(energy_report.max_per_degree_energy_error < 1.0e-12);
    assert!(energy_report.diagnostic_zh.contains("能量守恒校验通过"));
    assert_eq!(energy_report.per_degree_energy_before.len(), 6);
    assert_eq!(energy_report.per_degree_energy_after.len(), 6);
    Ok(())
}

#[test]
fn test_sn3d_n3d_conversion_and_rotate_and_convert() -> Result<(), HoaRotationError> {
    let euler = EulerAngles::from_degrees(30.0, 15.0, -45.0)?;
    let sn3d_vec = encode_plane_wave(3, NormalizationScheme::Sn3d, [0.5, 0.5, 0.7071067811865476])?;
    let n3d_vec = convert_normalization(
        &sn3d_vec,
        3,
        NormalizationScheme::Sn3d,
        NormalizationScheme::N3d,
    )?;
    let back_sn3d = convert_normalization(
        &n3d_vec,
        3,
        NormalizationScheme::N3d,
        NormalizationScheme::Sn3d,
    )?;
    for (a, b) in sn3d_vec.iter().zip(back_sn3d.iter()) {
        assert_near(*a, *b, 1.0e-13);
    }

    let mat_sn3d = HoaRotationMatrix::from_euler(3, NormalizationScheme::Sn3d, euler)?;
    let rotated_to_n3d = mat_sn3d.rotate_and_convert(
        &sn3d_vec,
        NormalizationScheme::Sn3d,
        NormalizationScheme::N3d,
    )?;
    let mat_n3d = HoaRotationMatrix::from_euler(3, NormalizationScheme::N3d, euler)?;
    let rotated_direct_n3d = mat_n3d.rotate_coefficients(&n3d_vec)?;
    for (a, b) in rotated_to_n3d.iter().zip(rotated_direct_n3d.iter()) {
        assert_near(*a, *b, 1.0e-12);
    }
    Ok(())
}

#[test]
fn test_block_interpolation_plan_smooth_and_zipper_risk() -> Result<(), HoaRotationError> {
    let start = EulerAngles::zero();
    let end = EulerAngles::from_degrees(90.0, -30.0, 20.0)?;

    let coarse_cfg = BlockInterpolationConfig {
        order: 3,
        normalization: NormalizationScheme::Sn3d,
        block_samples: 256,
        steps: 4,
        curve: InterpolationCurve::SmoothstepSlerp,
        max_step_angle_rad: recommended_max_step_rad(),
    };
    let coarse_plan = plan_block_rotation_interpolation(start, end, coarse_cfg)?;
    assert!(coarse_plan.zipper_noise_risk);
    assert!(coarse_plan.recommended_min_steps > 4);
    assert!(coarse_plan.diagnostic_zh.contains("块间旋转插值预警"));

    let fine_cfg = BlockInterpolationConfig {
        order: 3,
        normalization: NormalizationScheme::Sn3d,
        block_samples: 256,
        steps: coarse_plan.recommended_min_steps + 4,
        curve: InterpolationCurve::CosineSlerp,
        max_step_angle_rad: recommended_max_step_rad(),
    };
    let fine_plan = plan_block_rotation_interpolation(start, end, fine_cfg)?;
    assert!(!fine_plan.zipper_noise_risk);
    assert!(fine_plan.diagnostic_zh.contains("块间旋转插值规划正常"));
    assert_eq!(fine_plan.keyframes.len(), fine_cfg.steps);
    assert_eq!(fine_plan.keyframes[0].sample_offset, 0);
    assert_eq!(
        fine_plan.keyframes[fine_cfg.steps - 1].sample_offset,
        fine_cfg.block_samples - 1
    );

    let frame = encode_plane_wave(3, NormalizationScheme::Sn3d, [1.0, 0.0, 0.0])?;
    let rotated_frames = fine_plan.apply_to_frames(&vec![frame; fine_cfg.steps])?;
    assert_eq!(rotated_frames.len(), fine_cfg.steps);

    let linear_cfg = BlockInterpolationConfig {
        order: 2,
        normalization: NormalizationScheme::Sn3d,
        block_samples: 64,
        steps: 1,
        curve: InterpolationCurve::LinearSlerp,
        max_step_angle_rad: 2.0,
    };
    let single_plan = plan_block_rotation_interpolation(start, end, linear_cfg)?;
    assert_eq!(single_plan.keyframes.len(), 1);
    assert!(!single_plan.zipper_noise_risk);
    assert!(single_plan.apply_to_frames(&[]).is_err());
    Ok(())
}

#[test]
fn test_validation_errors_and_chinese_diagnostics() -> Result<(), HoaRotationError> {
    let err_order_0 = channel_count_for_order(0);
    assert_eq!(err_order_0, Err(HoaRotationError::UnsupportedOrder(0)));
    if let Err(e) = err_order_0 {
        assert!(e.to_string().contains("不支持的 Ambisonics 阶数"));
    }
    assert_eq!(
        validate_order(6),
        Err(HoaRotationError::UnsupportedOrder(6))
    );

    if let Err(e) = acn_index(2, 3) {
        assert!(e.to_string().contains("非法球谐索引"));
    } else {
        assert!(false);
    }
    if let Err(e) = acn_to_degree_m(10, 2) {
        assert!(e.to_string().contains("非法 ACN 通道号"));
    } else {
        assert!(false);
    }
    if let Err(e) = EulerAngles::from_radians(f64::NAN, 0.0, 0.0) {
        assert!(e.to_string().contains("偏航角（Yaw）"));
    } else {
        assert!(false);
    }
    if let Err(e) = EulerAngles::from_radians(0.0, f64::INFINITY, 0.0) {
        assert!(e.to_string().contains("俯仰角（Pitch）"));
    } else {
        assert!(false);
    }
    if let Err(e) = EulerAngles::from_radians(0.0, 0.0, f64::NEG_INFINITY) {
        assert!(e.to_string().contains("横滚角（Roll）"));
    } else {
        assert!(false);
    }
    if let Err(e) = UnitQuaternion::from_raw(0.0, 0.0, 0.0, 0.0) {
        assert!(e.to_string().contains("非法向量或四元数"));
    } else {
        assert!(false);
    }

    assert!(UnitQuaternion::from_raw(f64::NAN, 0.0, 0.0, 0.0).is_err());
    assert!(UnitQuaternion::from_axis_angle([0.0, 0.0, 0.0], 1.0).is_err());
    assert!(UnitQuaternion::from_axis_angle([f64::NAN, 0.0, 1.0], 1.0).is_err());
    assert!(UnitQuaternion::from_axis_angle([0.0, 0.0, 1.0], f64::NAN).is_err());
    assert!(encode_plane_wave(2, NormalizationScheme::Sn3d, [0.0, 0.0, 0.0]).is_err());

    let mat2 = HoaRotationMatrix::from_euler(2, NormalizationScheme::Sn3d, EulerAngles::zero())?;
    let mat3 = HoaRotationMatrix::from_euler(3, NormalizationScheme::Sn3d, EulerAngles::zero())?;
    let mat2_n3d = HoaRotationMatrix::from_euler(2, NormalizationScheme::N3d, EulerAngles::zero())?;
    assert!(mat2.compose(&mat3).is_err());
    assert!(mat2.compose(&mat2_n3d).is_err());
    assert!(mat2.rotate_coefficients(&[0.0; 4]).is_err());
    assert!(
        mat2.rotate_coefficients(&[0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
            .is_err()
    );
    assert!(audit_orthogonality(&mat2, 0.0).is_err());
    assert!(audit_energy_conservation(&mat2, &[0.0; 9], -1.0e-5).is_err());

    let bad_steps = BlockInterpolationConfig {
        order: 2,
        normalization: NormalizationScheme::Sn3d,
        block_samples: 128,
        steps: 0,
        curve: InterpolationCurve::LinearSlerp,
        max_step_angle_rad: 0.1,
    };
    assert!(
        plan_block_rotation_interpolation(EulerAngles::zero(), EulerAngles::zero(), bad_steps)
            .is_err()
    );
    let bad_block = BlockInterpolationConfig {
        block_samples: 0,
        steps: 4,
        ..bad_steps
    };
    assert!(
        plan_block_rotation_interpolation(EulerAngles::zero(), EulerAngles::zero(), bad_block)
            .is_err()
    );
    Ok(())
}

#[test]
fn test_euler_roundtrip_on_matrix_and_zero_energy_input() -> Result<(), HoaRotationError> {
    let euler = EulerAngles::from_degrees(-15.0, 22.0, 10.0)?;
    let mat = HoaRotationMatrix::from_euler(1, NormalizationScheme::Sn3d, euler)?;
    let back = mat.euler();
    assert_near(back.yaw_rad, euler.yaw_rad, 1.0e-12);
    assert_near(back.pitch_rad, euler.pitch_rad, 1.0e-12);
    assert_near(back.roll_rad, euler.roll_rad, 1.0e-12);

    let report = audit_energy_conservation(&mat, &[0.0; 4], 1.0e-12)?;
    assert!(report.passed);
    assert_near(report.input_l2_norm, 0.0, 1.0e-15);
    assert_near(report.output_l2_norm, 0.0, 1.0e-15);
    Ok(())
}
