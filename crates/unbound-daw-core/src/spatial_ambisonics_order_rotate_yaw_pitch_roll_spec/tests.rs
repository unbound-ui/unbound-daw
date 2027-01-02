use super::*;

fn assert_near(actual: f64, target: f64, tol: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tol,
        "数值偏差超限：实际={actual}，目标={target}，差值={diff}，容差={tol}"
    );
}

fn assert_vec_near(actual: &[f64], target: &[f64], tol: f64) {
    assert_eq!(actual.len(), target.len());
    for (idx, (&a, &b)) in actual.iter().zip(target.iter()).enumerate() {
        let diff = (a - b).abs();
        assert!(
            diff <= tol,
            "向量第 {idx} 项偏差超限：实际={a}，目标={b}，差值={diff}，容差={tol}"
        );
    }
}

#[test]
fn test_order_constants_and_channel_indexing() {
    assert_eq!(max_supported_order(), 7);

    let counts = [1usize, 4, 9, 16, 25, 36, 49, 64];
    for (deg, &target_ch) in counts.iter().enumerate() {
        let ord_res = AmbisonicsOrder::new(deg as u8);
        assert!(ord_res.is_ok());
        if let Ok(order) = ord_res {
            assert_eq!(order.value(), deg as u8);
            assert_eq!(order.channel_count(), target_ch);
            assert!(order.block_diagonal_element_count() <= order.dense_matrix_element_count());
            for acn in 0..target_ch {
                let (l, m) = AmbisonicsOrder::acn_to_degree_order(acn);
                assert_eq!(AmbisonicsOrder::acn_index(l, m), Some(acn));
            }
        }
    }
    assert_eq!(AmbisonicsOrder::acn_index(2, 3), None);
    assert_eq!(AmbisonicsOrder::acn_index(2, -3), None);
    assert!(matches!(
        AmbisonicsOrder::new(8),
        Err(AmbisonicsSpecError::OrderOutOfRange(8, 7))
    ));
}

#[test]
fn test_euler_quaternion_matrix_roundtrip_and_gimbal_lock() {
    let id_angles = EulerAnglesDeg::identity();
    assert_near(id_angles.yaw_deg, 0.0, 1.0e-12);
    assert_near(id_angles.pitch_deg, 0.0, 1.0e-12);
    assert_near(id_angles.roll_deg, 0.0, 1.0e-12);

    if let Ok(angles) = EulerAnglesDeg::new(540.0, -370.0, 185.0) {
        let norm = angles.normalized_wrapped();
        assert_near(norm.yaw_deg, 180.0, 1.0e-12);
        assert_near(norm.pitch_deg, -10.0, 1.0e-12);
        assert_near(norm.roll_deg, -175.0, 1.0e-12);
    }

    let sample_res = EulerAnglesDeg::new(35.0, -22.5, 17.25);
    assert!(sample_res.is_ok());
    if let Ok(angles) = sample_res {
        for seq in [
            EulerSequence::ZyxYawPitchRoll,
            EulerSequence::ZxyYawRollPitch,
            EulerSequence::YxzPitchYawRoll,
            EulerSequence::XyzRollPitchYaw,
        ] {
            let active_res =
                RotationMatrix3x3::from_euler(angles, seq, RotationDirection::ActiveSceneRotation);
            let passive_res =
                RotationMatrix3x3::from_euler(angles, seq, RotationDirection::PassiveHeadTracking);
            assert!(active_res.is_ok() && passive_res.is_ok());
            if let (Ok(active), Ok(passive)) = (active_res, passive_res) {
                assert!(active.orthogonality_residual() < 1.0e-12);
                assert_near(active.determinant(), 1.0, 1.0e-12);
                let prod = active.multiply(passive);
                let id = RotationMatrix3x3::identity();
                for r in 0..3 {
                    assert_vec_near(&prod.rows[r], &id.rows[r], 1.0e-12);
                }
            }
        }
        if let Ok(mat) = RotationMatrix3x3::from_euler(
            angles,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        ) {
            let back = mat.to_zyx_euler_deg();
            assert_near(back.yaw_deg, angles.yaw_deg, 1.0e-9);
            assert_near(back.pitch_deg, angles.pitch_deg, 1.0e-9);
            assert_near(back.roll_deg, angles.roll_deg, 1.0e-9);
        }
    }

    if let Ok(lock_angles) = EulerAnglesDeg::new(20.0, 88.0, 15.0) {
        assert!(lock_angles.is_near_gimbal_lock(EulerSequence::ZyxYawPitchRoll));
        assert_near(
            lock_angles.gimbal_lock_margin_deg(EulerSequence::ZyxYawPitchRoll),
            2.0,
            1.0e-9,
        );
        if let Ok(mat) = RotationMatrix3x3::from_euler(
            lock_angles,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        ) {
            let _ = mat.to_zyx_euler_deg();
        }
    }
}

#[test]
fn test_quaternion_slerp_and_distance() {
    let q0 = Quaternion::identity();
    let q1_res = Quaternion::from_axis_angle_deg([0.0, 0.0, 1.0], 90.0);
    assert!(q1_res.is_ok());
    if let Ok(q1) = q1_res {
        assert_near(q0.angular_distance_deg(q1), 90.0, 1.0e-9);
        if let Ok(mid) = q0.slerp(q1, 0.5) {
            assert_near(q0.angular_distance_deg(mid), 45.0, 1.0e-9);
            assert_near(mid.angular_distance_deg(q1), 45.0, 1.0e-9);
            let rotated = mid.to_rotation_matrix().apply_vec3([1.0, 0.0, 0.0]);
            let s = 0.5_f64.sqrt();
            assert_vec_near(&rotated, &[s, s, 0.0], 1.0e-12);
        }
        let neg_q1 = Quaternion {
            w: -q1.w,
            x: -q1.x,
            y: -q1.y,
            z: -q1.z,
        };
        if let Ok(short_mid) = q0.slerp(neg_q1, 0.5) {
            assert_near(q0.angular_distance_deg(short_mid), 45.0, 1.0e-9);
        }
        assert!(q0.slerp(q0, 0.5).is_ok());
    }
    assert!(matches!(
        q0.slerp(q0, 1.5),
        Err(AmbisonicsSpecError::InvalidParameter(_, _))
    ));
    assert!(matches!(
        Quaternion::from_components_normalized(0.0, 0.0, 0.0, 0.0),
        Err(AmbisonicsSpecError::ZeroQuaternionNorm)
    ));
}

#[test]
fn test_ivanic_ruedenberg_orthogonality_and_equivariance_all_orders() {
    let angles_res = EulerAnglesDeg::new(47.3, -29.8, 63.1);
    assert!(angles_res.is_ok());
    let dir = [0.42, -0.57, 0.706];
    if let Ok(angles) = angles_res {
        for ord in 0..=max_supported_order() {
            if let Ok(order) = AmbisonicsOrder::new(ord) {
                let op_res = BlockDiagonalRotation::from_euler(
                    order,
                    angles,
                    EulerSequence::ZyxYawPitchRoll,
                    RotationDirection::ActiveSceneRotation,
                );
                assert!(op_res.is_ok());
                if let Ok(op) = op_res {
                    assert!(op.max_orthogonality_residual() < 1.0e-11);
                    if let (Ok(sh_src), Ok(sh_direct)) = (
                        evaluate_real_spherical_harmonics_sn3d(order, dir),
                        evaluate_real_spherical_harmonics_sn3d(
                            order,
                            op.spatial_matrix.apply_vec3(dir),
                        ),
                    ) && let Ok(sh_rot) = op.apply_acn_frame(&sh_src)
                    {
                        assert_vec_near(&sh_rot, &sh_direct, 1.0e-11);
                        assert_near(
                            compute_total_energy_sn3d(&sh_src),
                            compute_total_energy_sn3d(&sh_rot),
                            1.0e-11,
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn test_pure_yaw_closed_form_and_axis_swaps() {
    if let (Ok(order), Ok(yaw_angles)) =
        (AmbisonicsOrder::new(4), EulerAnglesDeg::new(60.0, 0.0, 0.0))
        && let Ok(op) = BlockDiagonalRotation::from_euler(
            order,
            yaw_angles,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        )
    {
        let psi = 60.0_f64.to_radians();
        for l in 1..=4u8 {
            let block = &op.blocks[usize::from(l)];
            assert_near(block.get(0, 0), 1.0, 1.0e-12);
            for m in 1..=i16::from(l) {
                let c = (f64::from(m) * psi).cos();
                let s = (f64::from(m) * psi).sin();
                assert_near(block.get(m, m), c, 1.0e-12);
                assert_near(block.get(-m, -m), c, 1.0e-12);
                assert_near(block.get(m, -m), -s, 1.0e-12);
                assert_near(block.get(-m, m), s, 1.0e-12);
            }
        }
    }

    if let (Ok(ord1), Ok(pitch90), Ok(roll90)) = (
        AmbisonicsOrder::new(1),
        EulerAnglesDeg::new(0.0, 90.0, 0.0),
        EulerAnglesDeg::new(0.0, 0.0, 90.0),
    ) {
        if let Ok(op_p) = BlockDiagonalRotation::from_euler(
            ord1,
            pitch90,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        ) && let Ok(sh_x) = evaluate_real_spherical_harmonics_sn3d(ord1, [1.0, 0.0, 0.0])
            && let Ok(rot) = op_p.apply_acn_frame(&sh_x)
            && let Ok(sh_neg_z) = evaluate_real_spherical_harmonics_sn3d(ord1, [0.0, 0.0, -1.0])
        {
            assert_vec_near(&rot, &sh_neg_z, 1.0e-12);
        }
        if let Ok(op_r) = BlockDiagonalRotation::from_euler(
            ord1,
            roll90,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        ) && let Ok(sh_y) = evaluate_real_spherical_harmonics_sn3d(ord1, [0.0, 1.0, 0.0])
            && let Ok(rot) = op_r.apply_acn_frame(&sh_y)
            && let Ok(sh_z) = evaluate_real_spherical_harmonics_sn3d(ord1, [0.0, 0.0, 1.0])
        {
            assert_vec_near(&rot, &sh_z, 1.0e-12);
        }
    }
}

#[test]
fn test_rotation_group_homomorphism_and_inverse() {
    if let (Ok(order), Ok(a1), Ok(a2)) = (
        AmbisonicsOrder::new(5),
        EulerAnglesDeg::new(33.0, 19.0, -41.0),
        EulerAnglesDeg::new(-72.0, 28.0, 14.0),
    ) {
        let r1_res = BlockDiagonalRotation::from_euler(
            order,
            a1,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        );
        let r2_res = BlockDiagonalRotation::from_euler(
            order,
            a2,
            EulerSequence::ZyxYawPitchRoll,
            RotationDirection::ActiveSceneRotation,
        );
        assert!(r1_res.is_ok() && r2_res.is_ok());
        if let (Ok(r1), Ok(r2)) = (r1_res, r2_res) {
            if let (Ok(composed), Ok(direct)) = (
                r1.compose(&r2),
                BlockDiagonalRotation::from_rotation_matrix(
                    order,
                    r1.spatial_matrix.multiply(r2.spatial_matrix),
                ),
            ) {
                for (b1, b2) in composed.blocks.iter().zip(direct.blocks.iter()) {
                    assert_vec_near(&b1.entries, &b2.entries, 1.0e-11);
                }
            }
            let inv = r1.inverse();
            if let (Ok(id_op), Ok(sh)) = (
                r1.compose(&inv),
                evaluate_real_spherical_harmonics_sn3d(order, [0.3, 0.4, 0.866]),
            ) && let Ok(out) = id_op.apply_acn_frame(&sh)
            {
                assert_vec_near(&out, &sh, 1.0e-11);
            }
        }
    }
}

#[test]
fn test_channel_ordering_and_normalization_roundtrips() {
    if let Ok(ord3) = AmbisonicsOrder::new(3)
        && let Ok(sh) = evaluate_real_spherical_harmonics_sn3d(ord3, [0.6, -0.3, 0.74])
    {
        for ordering in [
            ChannelOrdering::Acn,
            ChannelOrdering::Sid,
            ChannelOrdering::FuMa,
        ] {
            assert!(!ordering.label_zh().is_empty());
            for norm in [
                NormalizationScheme::Sn3d,
                NormalizationScheme::N3d,
                NormalizationScheme::MaxN,
            ] {
                let map_res = ChannelLayoutMap::build(ord3, ordering, norm);
                assert!(map_res.is_ok());
                if let Ok(map) = map_res
                    && let Ok(ext) = map.from_acn_sn3d(&sh)
                    && let Ok(back) = map.to_acn_sn3d(&ext)
                {
                    assert_vec_near(&back, &sh, 1.0e-12);
                }
            }
        }
    }

    if let Ok(ord4) = AmbisonicsOrder::new(4) {
        assert!(matches!(
            ChannelLayoutMap::build(ord4, ChannelOrdering::FuMa, NormalizationScheme::Sn3d),
            Err(AmbisonicsSpecError::UnsupportedConventionForOrder(_, 4, 3))
        ));
        assert!(matches!(
            ChannelLayoutMap::build(ord4, ChannelOrdering::Acn, NormalizationScheme::MaxN),
            Err(AmbisonicsSpecError::UnsupportedConventionForOrder(_, 4, 3))
        ));
    }
}

#[test]
fn test_order_truncation_policies_and_weights() {
    if let (Ok(in_ord), Ok(out_ord)) = (AmbisonicsOrder::new(5), AmbisonicsOrder::new(3))
        && let Ok(sh) = evaluate_real_spherical_harmonics_sn3d(in_ord, [1.0, 0.0, 0.0])
    {
        let hard = OrderTruncationPlan::build(in_ord, out_ord, OrderTruncationPolicy::HardCut);
        let max_re =
            OrderTruncationPlan::build(in_ord, out_ord, OrderTruncationPolicy::MaxReTapering);
        let in_phase =
            OrderTruncationPlan::build(in_ord, out_ord, OrderTruncationPolicy::InPhaseTapering);
        let renorm = OrderTruncationPlan::build(
            in_ord,
            out_ord,
            OrderTruncationPolicy::EnergyPreservingRenorm { max_boost_db: 6.0 },
        );
        let custom = OrderTruncationPlan::build(
            in_ord,
            out_ord,
            OrderTruncationPolicy::CustomOrderWeights {
                weights: vec![1.0, 0.9, 0.7, 0.5],
            },
        );
        assert!(
            hard.is_ok() && max_re.is_ok() && in_phase.is_ok() && renorm.is_ok() && custom.is_ok()
        );
        if let (Ok(h), Ok(mr), Ok(ip), Ok(rn), Ok(cu)) = (hard, max_re, in_phase, renorm, custom) {
            assert_eq!(h.dropped_orders.len(), 2);
            assert_eq!(h.retained_orders.len(), 4);
            assert_near(mr.order_weights[0], 1.0, 1.0e-12);
            assert_near(ip.order_weights[0], 1.0, 1.0e-12);
            for pair in mr.order_weights.windows(2) {
                assert!(pair[1] <= pair[0] + 1.0e-12);
            }
            for pair in ip.order_weights.windows(2) {
                assert!(pair[1] <= pair[0] + 1.0e-12);
            }
            if let (Ok((h_vec, h_gain)), Ok((r_vec, r_gain)), Ok(_)) = (
                h.apply_to_acn_sn3d(&sh),
                rn.apply_to_acn_sn3d(&sh),
                cu.apply_to_acn_sn3d(&sh),
            ) {
                assert_near(h_gain, 1.0, 1.0e-12);
                assert!(r_gain > 1.0);
                let in_e = compute_total_energy_sn3d(&sh);
                assert_near(compute_total_energy_sn3d(&r_vec), in_e, 1.0e-9);
                assert!(compute_total_energy_sn3d(&h_vec) < in_e);
            }
        }
    }
    if let Ok(ord0) = AmbisonicsOrder::new(0) {
        assert_vec_near(&compute_max_re_weights(ord0), &[1.0], 1.0e-12);
        assert_vec_near(&compute_in_phase_weights(ord0), &[1.0], 1.0e-12);
    }
}

#[test]
fn test_pipeline_frame_and_slerp_block_processing() {
    let cases = vec![
        (
            1u8,
            1u8,
            ChannelOrdering::Acn,
            NormalizationScheme::Sn3d,
            RotationDirection::PassiveHeadTracking,
            OrderTruncationPolicy::HardCut,
        ),
        (
            3u8,
            3u8,
            ChannelOrdering::Acn,
            NormalizationScheme::N3d,
            RotationDirection::ActiveSceneRotation,
            OrderTruncationPolicy::HardCut,
        ),
        (
            5u8,
            3u8,
            ChannelOrdering::Acn,
            NormalizationScheme::Sn3d,
            RotationDirection::ActiveSceneRotation,
            OrderTruncationPolicy::MaxReTapering,
        ),
        (
            7u8,
            4u8,
            ChannelOrdering::Sid,
            NormalizationScheme::Sn3d,
            RotationDirection::ActiveSceneRotation,
            OrderTruncationPolicy::InPhaseTapering,
        ),
        (
            3u8,
            1u8,
            ChannelOrdering::FuMa,
            NormalizationScheme::MaxN,
            RotationDirection::ActiveSceneRotation,
            OrderTruncationPolicy::EnergyPreservingRenorm {
                max_boost_db: default_energy_ceiling_db(),
            },
        ),
    ];
    for (in_o, out_o, out_ord, out_norm, dir, policy) in cases {
        if let Ok(mut spec) = build_default_rotation_spec(in_o, out_o, policy) {
            spec.output_ordering = out_ord;
            spec.output_normalization = out_norm;
            spec.rotation_direction = dir;
            if let Ok(pipe) = spec.validate()
                && let (Ok(sh), Ok(start), Ok(end)) = (
                    evaluate_real_spherical_harmonics_sn3d(spec.input_order, [0.5, 0.5, 0.707]),
                    EulerAnglesDeg::new(10.0, -5.0, 2.0),
                    EulerAnglesDeg::new(55.0, 15.0, -8.0),
                )
                && let Ok(ext_in) = pipe.input_layout.from_acn_sn3d(&sh)
            {
                let frame_res = pipe.process_frame(&ext_in, start);
                assert!(frame_res.is_ok());
                if let Ok(frame_out) = frame_res {
                    assert_eq!(frame_out.channels.len(), spec.output_order.channel_count());
                    assert!(frame_out.audit.rotation_energy_drift < 1.0e-10);
                    assert!(frame_out.audit.max_orthogonality_residual < 1.0e-10);
                }
                let zero_in = vec![0.0; spec.input_order.channel_count()];
                if let Ok(silent) = pipe.process_frame(&zero_in, start) {
                    assert_near(silent.audit.output_total_energy, 0.0, 1.0e-15);
                    assert_near(silent.audit.truncation_loss_db, 0.0, 1.0e-12);
                }
                let planar: Vec<Vec<f64>> = ext_in.iter().map(|&v| vec![v; 8]).collect();
                let blk_res = pipe.process_planar_block_slerp(&planar, start, end);
                assert!(blk_res.is_ok());
                if let Ok(blk) = blk_res {
                    assert_eq!(blk.frame_count, 8);
                    assert_eq!(blk.output_channels.len(), spec.output_order.channel_count());
                    assert!(blk.angular_sweep_deg > 10.0);
                    assert!(blk.max_orthogonality_residual < 1.0e-10);
                    assert!(blk.mean_input_energy > 0.0);
                    assert!(blk.mean_output_energy > 0.0);
                }
                let single_frame: Vec<Vec<f64>> = ext_in.iter().map(|&v| vec![v]).collect();
                assert!(
                    pipe.process_planar_block_slerp(&single_frame, start, end)
                        .is_ok()
                );
            }
        }
    }
}

#[test]
fn test_error_variants_and_simplified_chinese_messages() {
    let errors = vec![
        AmbisonicsSpecError::OrderOutOfRange(9, 7),
        AmbisonicsSpecError::TruncationOrderExceedsInput(2, 4),
        AmbisonicsSpecError::NonFiniteAngle("偏航"),
        AmbisonicsSpecError::NonFiniteScalar("增益"),
        AmbisonicsSpecError::UnsupportedConventionForOrder("传统通道排列", 5, 3),
        AmbisonicsSpecError::ChannelCountMismatch(16, 9),
        AmbisonicsSpecError::InconsistentBlockFrameLength(1, 16, 8),
        AmbisonicsSpecError::EmptyAudioBlock,
        AmbisonicsSpecError::ZeroQuaternionNorm,
        AmbisonicsSpecError::NonOrthogonalRotationMatrix(0.2, 1.0e-9),
        AmbisonicsSpecError::InvalidDeterminant(-1.0),
        AmbisonicsSpecError::InvalidParameter("正交校验容差", -0.1),
        AmbisonicsSpecError::InvalidDirectionVector,
        AmbisonicsSpecError::OrderGainCountMismatch(4, 2),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(EulerAnglesDeg::new(f64::NAN, 0.0, 0.0).is_err());
    assert!(EulerAnglesDeg::new(0.0, f64::INFINITY, 0.0).is_err());
    assert!(EulerAnglesDeg::new(0.0, 0.0, f64::NEG_INFINITY).is_err());
    assert!(
        RotationMatrix3x3::from_rows_checked(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
            1.0e-9
        )
        .is_err()
    );
    assert!(
        RotationMatrix3x3::from_rows_checked(
            [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            1.0e-9
        )
        .is_err()
    );
    if let Ok(ord1) = AmbisonicsOrder::new(1) {
        assert!(evaluate_real_spherical_harmonics_sn3d(ord1, [0.0, 0.0, 0.0]).is_err());
    }
    if let Ok(spec) = build_default_rotation_spec(1, 1, OrderTruncationPolicy::HardCut)
        && let Ok(pipe) = spec.validate()
        && let Ok(ang) = EulerAnglesDeg::new(0.0, 0.0, 0.0)
    {
        let empty_block: Vec<Vec<f64>> = vec![vec![]; 4];
        assert!(matches!(
            pipe.process_planar_block_slerp(&empty_block, ang, ang),
            Err(AmbisonicsSpecError::EmptyAudioBlock)
        ));
        let ragged = vec![vec![1.0, 2.0], vec![1.0], vec![1.0, 2.0], vec![1.0, 2.0]];
        assert!(matches!(
            pipe.process_planar_block_slerp(&ragged, ang, ang),
            Err(AmbisonicsSpecError::InconsistentBlockFrameLength(1, 2, 1))
        ));
    }
}
