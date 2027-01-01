use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

use super::*;

fn assert_approx(actual: f64, expected: f64, eps: f64) -> Result<(), String> {
    if (actual - expected).abs() <= eps {
        Ok(())
    } else {
        Err(format!(
            "数值超出误差容限：实际 {}，期望 {}，差值 {}，容差 {}",
            actual,
            expected,
            (actual - expected).abs(),
            eps
        ))
    }
}

fn assert_frame_approx(
    actual: FoaAcnSn3dFrame,
    expected: FoaAcnSn3dFrame,
    eps: f64,
) -> Result<(), String> {
    assert_approx(actual.w, expected.w, eps)?;
    assert_approx(actual.y, expected.y, eps)?;
    assert_approx(actual.z, expected.z, eps)?;
    assert_approx(actual.x, expected.x, eps)?;
    Ok(())
}

#[test]
fn acn_sn3d_and_fuma_roundtrip_conversion() -> Result<(), String> {
    let acn = FoaAcnSn3dFrame::new(1.0, 0.35, -0.45, 0.8).map_err(|e| e.to_string())?;
    let fuma = acn.to_fuma().map_err(|e| e.to_string())?;
    assert_approx(fuma.w, FRAC_1_SQRT_2, 1e-12)?;
    assert_approx(fuma.x, 0.8, 1e-12)?;
    assert_approx(fuma.y, 0.35, 1e-12)?;
    assert_approx(fuma.z, -0.45, 1e-12)?;
    assert_eq!(fuma.to_array(), [fuma.w, fuma.x, fuma.y, fuma.z]);

    let back = fuma.to_acn_sn3d().map_err(|e| e.to_string())?;
    assert_frame_approx(back, acn, 1e-12)?;
    assert_approx(
        fuma_w_scale_from_sn3d() * sn3d_w_scale_from_fuma(),
        1.0,
        1e-12,
    )?;
    assert_approx(sn3d_w_scale_from_fuma(), SQRT_2, 1e-12)?;
    Ok(())
}

#[test]
fn batch_acn_and_fuma_block_conversion() -> Result<(), String> {
    let block = vec![
        FoaAcnSn3dFrame::from_direction_sn3d(0.0, 0.0, 1.0).map_err(|e| e.to_string())?,
        FoaAcnSn3dFrame::from_direction_sn3d(FRAC_PI_2, 0.0, 0.75).map_err(|e| e.to_string())?,
        FoaAcnSn3dFrame::from_direction_sn3d(FRAC_PI_4, FRAC_PI_4, 0.5)
            .map_err(|e| e.to_string())?,
    ];
    let fuma_block = convert_acn_sn3d_block_to_fuma(&block).map_err(|e| e.to_string())?;
    let restored = convert_fuma_block_to_acn_sn3d(&fuma_block).map_err(|e| e.to_string())?;
    assert_eq!(restored.len(), block.len());
    for (orig, back) in block.iter().zip(restored.iter()) {
        assert_frame_approx(*back, *orig, 1e-12)?;
    }
    Ok(())
}

#[test]
fn yaw_pitch_roll_axis_rotations_follow_right_hand_rule() -> Result<(), String> {
    let front = FoaAcnSn3dFrame::new(1.0, 0.0, 0.0, 1.0).map_err(|e| e.to_string())?;
    let yaw_90 =
        FoaRotationMatrix::from_yaw_pitch_roll(FRAC_PI_2, 0.0, 0.0).map_err(|e| e.to_string())?;
    let rotated_yaw = yaw_90.apply_frame(front).map_err(|e| e.to_string())?;
    assert_frame_approx(
        rotated_yaw,
        FoaAcnSn3dFrame {
            w: 1.0,
            y: 1.0,
            z: 0.0,
            x: 0.0,
        },
        1e-12,
    )?;

    let up = FoaAcnSn3dFrame::new(1.0, 0.0, 1.0, 0.0).map_err(|e| e.to_string())?;
    let pitch_90 =
        FoaRotationMatrix::from_yaw_pitch_roll(0.0, FRAC_PI_2, 0.0).map_err(|e| e.to_string())?;
    let rotated_pitch = pitch_90.apply_frame(up).map_err(|e| e.to_string())?;
    assert_frame_approx(
        rotated_pitch,
        FoaAcnSn3dFrame {
            w: 1.0,
            y: 0.0,
            z: 0.0,
            x: 1.0,
        },
        1e-12,
    )?;

    let left = FoaAcnSn3dFrame::new(1.0, 1.0, 0.0, 0.0).map_err(|e| e.to_string())?;
    let roll_90 =
        FoaRotationMatrix::from_yaw_pitch_roll(0.0, 0.0, FRAC_PI_2).map_err(|e| e.to_string())?;
    let rotated_roll = roll_90.apply_frame(left).map_err(|e| e.to_string())?;
    assert_frame_approx(
        rotated_roll,
        FoaAcnSn3dFrame {
            w: 1.0,
            y: 0.0,
            z: 1.0,
            x: 0.0,
        },
        1e-12,
    )?;
    Ok(())
}

#[test]
fn euler_and_quaternion_produce_identical_foa_matrices() -> Result<(), String> {
    let orders = [
        EulerRotationOrder::YawPitchRollZyx,
        EulerRotationOrder::RollPitchYawXyz,
    ];
    let cases = [
        (0.35, -0.42, 0.78),
        (-1.25, 0.65, -0.95),
        (PI * 0.75, -PI * 0.25, PI * 0.5),
    ];
    for order in orders {
        for (yaw, pitch, roll) in cases {
            let angles =
                FoaEulerAngles::new_radians(yaw, pitch, roll).map_err(|e| e.to_string())?;
            let m_euler =
                FoaRotationMatrix::from_euler(angles, order).map_err(|e| e.to_string())?;
            let quat = angles.to_quaternion(order).map_err(|e| e.to_string())?;
            let m_quat = quat.to_foa_rotation_matrix().map_err(|e| e.to_string())?;
            for row in 0..4 {
                for col in 0..4 {
                    assert_approx(
                        m_euler.entries()[row][col],
                        m_quat.entries()[row][col],
                        1e-11,
                    )?;
                }
            }
            let report = m_quat
                .validate_orthogonality(default_orthogonality_tolerance())
                .map_err(|e| e.to_string())?;
            assert!(report.is_proper_orthogonal);
            assert_approx(report.determinant, 1.0, 1e-11)?;
        }
    }
    Ok(())
}

#[test]
fn matrix_orthogonality_validation_rejects_invalid_matrices() -> Result<(), String> {
    let non_ortho = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 2.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let err_ortho = FoaRotationMatrix::from_raw_checked(non_ortho, 1e-9);
    match err_ortho {
        Err(FoaRotationError::NonOrthogonalMatrix { .. }) => {}
        other => return Err(format!("期望触发非正交矩阵错误，实际结果: {:?}", other)),
    }

    let reflection = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let err_det = FoaRotationMatrix::from_raw_checked(reflection, 1e-9);
    match err_det {
        Err(FoaRotationError::InvalidDeterminant { determinant, .. }) => {
            assert_approx(determinant, -1.0, 1e-12)?;
        }
        other => return Err(format!("期望触发行列式错误，实际结果: {:?}", other)),
    }

    let broken_w = [
        [1.0, 0.1, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let err_w = FoaRotationMatrix::from_raw_checked(broken_w, 1e-9);
    match err_w {
        Err(FoaRotationError::WChannelNotInvariant { .. }) => {}
        other => return Err(format!("期望触发 W 通道不变性错误，实际结果: {:?}", other)),
    }
    Ok(())
}

#[test]
fn inverse_rotation_via_transpose_restores_original_frame() -> Result<(), String> {
    let angles = FoaEulerAngles::new_degrees(37.5, -22.0, 64.0).map_err(|e| e.to_string())?;
    let rot = FoaRotationMatrix::from_euler(angles, EulerRotationOrder::YawPitchRollZyx)
        .map_err(|e| e.to_string())?;
    let inv = rot.transpose();
    let composed = rot.compose(&inv).map_err(|e| e.to_string())?;
    let identity = FoaRotationMatrix::identity();
    for row in 0..4 {
        for col in 0..4 {
            assert_approx(
                composed.entries()[row][col],
                identity.entries()[row][col],
                1e-11,
            )?;
        }
    }

    let frame = FoaAcnSn3dFrame::new(0.92, -0.41, 0.53, 0.68).map_err(|e| e.to_string())?;
    let rotated = rot.apply_frame(frame).map_err(|e| e.to_string())?;
    let restored = inv.apply_frame(rotated).map_err(|e| e.to_string())?;
    assert_frame_approx(restored, frame, 1e-11)?;
    Ok(())
}

#[test]
fn energy_conservation_holds_across_arbitrary_rotations() -> Result<(), String> {
    let mut block = Vec::with_capacity(64);
    for idx in 0..64 {
        let phase = (idx as f64) * 0.13;
        let frame = FoaAcnSn3dFrame::new(
            (phase * 0.7).sin(),
            (phase * 1.1).cos() * 0.6,
            (phase * 1.7).sin() * 0.4,
            (phase * 0.5).cos() * 0.8,
        )
        .map_err(|e| e.to_string())?;
        block.push(frame);
    }

    let rot =
        FoaRotationMatrix::from_yaw_pitch_roll(1.12, -0.48, 0.83).map_err(|e| e.to_string())?;
    let rotated_block = rot.apply_block(&block).map_err(|e| e.to_string())?;

    for (&src, &dst) in block.iter().zip(rotated_block.iter()) {
        let frame_report = verify_frame_energy_conservation(src, dst, default_energy_tolerance())
            .map_err(|e| e.to_string())?;
        assert!(frame_report.conserved);
        assert_approx(
            frame_report.input_omni_energy,
            frame_report.output_omni_energy,
            1e-12,
        )?;
        assert_approx(
            frame_report.input_dipole_energy,
            frame_report.output_dipole_energy,
            1e-11,
        )?;
    }

    let block_report =
        verify_block_energy_conservation(&block, &rotated_block, default_energy_tolerance())
            .map_err(|e| e.to_string())?;
    assert!(block_report.conserved);
    assert!(block_report.relative_error <= 1e-11);
    Ok(())
}

#[test]
fn block_level_smooth_slerp_interpolation_is_continuous_and_energy_conserving() -> Result<(), String>
{
    let block_len = 64;
    let source = FoaAcnSn3dFrame::new(1.0, 0.0, 0.0, 1.0).map_err(|e| e.to_string())?;
    let input = vec![source; block_len];

    let start_q = FoaQuaternion::identity();
    let end_q =
        FoaQuaternion::from_axis_angle([0.0, 0.0, 1.0], FRAC_PI_2).map_err(|e| e.to_string())?;

    let mut rotator = FoaBlockRotator::new(start_q);
    let output = rotator
        .process_block_to_quaternion(end_q, &input)
        .map_err(|e| e.to_string())?;

    assert_eq!(output.len(), block_len);
    assert_eq!(rotator.current_orientation(), end_q);

    assert_frame_approx(
        output[0],
        FoaAcnSn3dFrame {
            w: 1.0,
            y: 0.0,
            z: 0.0,
            x: 1.0,
        },
        1e-11,
    )?;
    assert_frame_approx(
        output[block_len - 1],
        FoaAcnSn3dFrame {
            w: 1.0,
            y: 1.0,
            z: 0.0,
            x: 0.0,
        },
        1e-11,
    )?;

    let mut max_step_delta = 0.0_f64;
    for pair in output.windows(2) {
        let dy = pair[1].y - pair[0].y;
        let dx = pair[1].x - pair[0].x;
        let step_dist = (dy * dy + dx * dx).sqrt();
        max_step_delta = max_step_delta.max(step_dist);
        assert!(pair[1].y >= pair[0].y - 1e-12);
        assert!(pair[1].x <= pair[0].x + 1e-12);
    }
    let expected_step = FRAC_PI_2 / ((block_len - 1) as f64);
    assert!(max_step_delta <= expected_step + 1e-4);

    let energy_report =
        verify_block_energy_conservation(&input, &output, default_energy_tolerance())
            .map_err(|e| e.to_string())?;
    assert!(energy_report.conserved);
    Ok(())
}

#[test]
fn slerp_takes_shortest_path_for_antipodal_quaternions() -> Result<(), String> {
    let q0 = FoaQuaternion::identity();
    let q1_neg = FoaQuaternion::from_components_normalized(
        -(FRAC_PI_4 * 0.5).cos(),
        0.0,
        0.0,
        -(FRAC_PI_4 * 0.5).sin(),
    )
    .map_err(|e| e.to_string())?;
    let mid = q0.slerp(&q1_neg, 0.5).map_err(|e| e.to_string())?;
    let expected_mid = FoaQuaternion::from_axis_angle([0.0, 0.0, 1.0], FRAC_PI_4 * 0.5)
        .map_err(|e| e.to_string())?;
    assert_approx(mid.dot(&expected_mid).abs(), 1.0, 1e-11)?;
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_inputs_are_validated() -> Result<(), String> {
    let invalid_frame = FoaAcnSn3dFrame::new(f64::NAN, 0.0, 0.0, 0.0);
    match invalid_frame {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("声场通道"));
            assert!(msg.contains("非有限数值"));
        }
        Ok(_) => return Err("期望拒绝 NaN 通道输入".to_string()),
    }

    let zero_q = FoaQuaternion::from_components_normalized(0.0, 0.0, 0.0, 0.0);
    match zero_q {
        Err(err) => assert!(err.to_string().contains("四元数模长接近零")),
        Ok(_) => return Err("期望拒绝零模长四元数".to_string()),
    }

    let bad_t = FoaQuaternion::identity().slerp(&FoaQuaternion::identity(), 1.5);
    match bad_t {
        Err(err) => assert!(err.to_string().contains("平滑插值系数")),
        Ok(_) => return Err("期望拒绝越界插值系数".to_string()),
    }

    let empty_res =
        rotate_block_interpolated(&FoaQuaternion::identity(), &FoaQuaternion::identity(), &[]);
    match empty_res {
        Err(err) => assert!(err.to_string().contains("音频块为空")),
        Ok(_) => return Err("期望拒绝空音频块".to_string()),
    }
    Ok(())
}
