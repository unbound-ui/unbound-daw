use super::{
    EulerYawPitchRoll, HoaNfcRotationError, HoaNfcRotationSpec, HoaNormalizationScheme, HoaOrder,
    HoaRotationMatrix, MaxReDecodingConfig, MaxReWeightingMode, NfcCompensationConfig,
    SphericalDirection, UnitQuaternion, acn_index, acn_to_nm, apply_decoding_weights,
    build_acn_channel_table, build_nfc_compensation_profile, compute_max_re_weights,
    convert_hoa_frame_normalization, encode_direction_sn3d, encode_unit_cartesian_sn3d,
    evaluate_hoa_nfc_rotation_pipeline, evaluate_nfc_order_response, max_supported_hoa_channels,
    max_supported_hoa_order, normalization_conversion_factor, synthesize_nfc_sos_chain,
    verify_rotation_energy_conservation,
};
use std::f64::consts::PI;

#[test]
fn test_hoa_orders_and_acn_mapping_roundtrip() -> Result<(), String> {
    assert_eq!(max_supported_hoa_order(), 5);
    assert_eq!(max_supported_hoa_channels(), 36);

    let expected_counts = [
        (1usize, 4usize),
        (2usize, 9usize),
        (3usize, 16usize),
        (4usize, 25usize),
        (5usize, 36usize),
    ];

    for (ord_num, expected_ch) in expected_counts {
        let order = HoaOrder::from_usize(ord_num).map_err(|e| e.message_zh())?;
        assert_eq!(order.channel_count(), expected_ch);
        let table = build_acn_channel_table(order);
        assert_eq!(table.len(), expected_ch);

        for acn in 0..expected_ch {
            let addr = acn_to_nm(acn, order).map_err(|e| e.message_zh())?;
            let recomputed = acn_index(addr.degree_n, addr.order_m).map_err(|e| e.message_zh())?;
            assert_eq!(recomputed, acn);
            assert_eq!(table.get(&acn), Some(&addr));
        }
    }

    match HoaOrder::from_usize(0) {
        Err(err) => assert!(err.message_zh().contains("不支持的高阶 Ambisonics 阶次")),
        Ok(_) => return Err("0 阶应返回错误".to_string()),
    }
    match HoaOrder::from_usize(6) {
        Err(err) => assert!(err.message_zh().contains("1 至 5 阶")),
        Ok(_) => return Err("6 阶应返回错误".to_string()),
    }
    match acn_to_nm(16, HoaOrder::Third) {
        Err(err) => assert!(err.message_zh().contains("ACN 通道索引越界")),
        Ok(_) => return Err("越界 ACN 索引应返回错误".to_string()),
    }
    match acn_index(2, 3) {
        Err(err) => assert!(err.message_zh().contains("无效的球谐阶度组合")),
        Ok(_) => return Err("无效阶度组合应返回错误".to_string()),
    }
    Ok(())
}

#[test]
fn test_sn3d_n3d_normalization_roundtrip_all_orders() -> Result<(), String> {
    let order = HoaOrder::Fifth;
    let mut sn3d = Vec::with_capacity(order.channel_count());
    for i in 0..order.channel_count() {
        sn3d.push((i as f64 + 1.0) * 0.05 - 0.7);
    }

    let n3d = convert_hoa_frame_normalization(
        order,
        &sn3d,
        HoaNormalizationScheme::Sn3d,
        HoaNormalizationScheme::N3d,
    )
    .map_err(|e| e.message_zh())?;

    let f3 = normalization_conversion_factor(
        3,
        HoaNormalizationScheme::Sn3d,
        HoaNormalizationScheme::N3d,
    )
    .map_err(|e| e.message_zh())?;
    assert!((f3 - 7.0f64.sqrt()).abs() < 1e-12);

    let back = convert_hoa_frame_normalization(
        order,
        &n3d,
        HoaNormalizationScheme::N3d,
        HoaNormalizationScheme::Sn3d,
    )
    .map_err(|e| e.message_zh())?;

    for (a, b) in sn3d.iter().zip(back.iter()) {
        assert!((a - b).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn test_hoa_rotation_equivariance_and_orthogonality_orders_1_to_5() -> Result<(), String> {
    let rotations = [
        EulerYawPitchRoll::from_degrees(37.5, -22.0, 14.25).map_err(|e| e.message_zh())?,
        EulerYawPitchRoll::from_degrees(-125.0, 48.0, -73.0).map_err(|e| e.message_zh())?,
        EulerYawPitchRoll::from_degrees(180.0, 0.0, 90.0).map_err(|e| e.message_zh())?,
    ];
    let directions = [
        SphericalDirection::from_degrees(25.0, 15.0).map_err(|e| e.message_zh())?,
        SphericalDirection::from_degrees(-110.0, -40.0).map_err(|e| e.message_zh())?,
        SphericalDirection::from_degrees(0.0, 75.0).map_err(|e| e.message_zh())?,
    ];

    for euler in rotations {
        let q = UnitQuaternion::from_yaw_pitch_roll(euler).map_err(|e| e.message_zh())?;
        let rot_matrix = HoaRotationMatrix::from_yaw_pitch_roll(HoaOrder::Fifth, euler)
            .map_err(|e| e.message_zh())?;
        let ortho_errors = rot_matrix
            .verify_orthogonality(1e-10)
            .map_err(|e| e.message_zh())?;
        assert_eq!(ortho_errors.len(), 6);
        for (&_deg, &err) in &ortho_errors {
            assert!(err < 1e-11);
        }

        for dir in directions {
            let encoded =
                encode_direction_sn3d(HoaOrder::Fifth, dir).map_err(|e| e.message_zh())?;
            let rotated_hoa = rot_matrix
                .rotate_frame(&encoded)
                .map_err(|e| e.message_zh())?;

            let u = dir.to_unit_cartesian();
            let u_rot = q.rotate_vec3(u);
            let expected_hoa =
                encode_unit_cartesian_sn3d(HoaOrder::Fifth, u_rot).map_err(|e| e.message_zh())?;

            for (idx, (&actual, &expected)) in
                rotated_hoa.iter().zip(expected_hoa.iter()).enumerate()
            {
                assert!(
                    (actual - expected).abs() < 1e-10,
                    "ACN {idx} 旋转等变性误差超限：actual={actual}, expected={expected}"
                );
            }

            let energy =
                verify_rotation_energy_conservation(HoaOrder::Fifth, &encoded, &rotated_hoa, 1e-10)
                    .map_err(|e| e.message_zh())?;
            assert!(energy.conserved);
            assert!(energy.total_relative_error < 1e-11);
            assert!(energy.summary_zh.contains("能量守恒校验通过"));
        }
    }

    Ok(())
}

#[test]
fn test_quaternion_composition_inverse_and_slerp() -> Result<(), String> {
    let q1 =
        UnitQuaternion::from_axis_angle([0.0, 0.0, 1.0], PI / 3.0).map_err(|e| e.message_zh())?;
    let q2 =
        UnitQuaternion::from_axis_angle([0.0, 1.0, 0.0], -PI / 5.0).map_err(|e| e.message_zh())?;
    let q_comp = q1.multiply(q2).map_err(|e| e.message_zh())?;
    let q_inv = q_comp.conjugate();
    let q_id = q_comp.multiply(q_inv).map_err(|e| e.message_zh())?;
    assert!((q_id.w - 1.0).abs() < 1e-12);
    assert!(q_id.x.abs() < 1e-12);
    assert!(q_id.y.abs() < 1e-12);
    assert!(q_id.z.abs() < 1e-12);

    let q_mid = UnitQuaternion::identity()
        .slerp(q1, 0.5)
        .map_err(|e| e.message_zh())?;
    let expected_mid =
        UnitQuaternion::from_axis_angle([0.0, 0.0, 1.0], PI / 6.0).map_err(|e| e.message_zh())?;
    assert!((q_mid.w - expected_mid.w).abs() < 1e-12);
    assert!((q_mid.z - expected_mid.z).abs() < 1e-12);

    match UnitQuaternion::from_components(0.0, 0.0, 0.0, 0.0) {
        Err(HoaNfcRotationError::ZeroQuaternionNorm) => {}
        _ => return Err("零四元数应返回 ZeroQuaternionNorm 错误".to_string()),
    }
    Ok(())
}

#[test]
fn test_nfc_near_field_boost_clamping_and_sos_stability() -> Result<(), String> {
    let cfg = NfcCompensationConfig::studio_default(HoaOrder::Fifth, 0.35, 2.0)
        .map_err(|e| e.message_zh())?;
    let freqs = [20.0, 60.0, 200.0, 1000.0, 8000.0];
    let profiles = build_nfc_compensation_profile(&cfg, &freqs).map_err(|e| e.message_zh())?;
    assert_eq!(profiles.len(), 6);

    let order0 = match profiles.get(&0) {
        Some(p) => p,
        None => return Err("缺少 0 阶 NFC 配置".to_string()),
    };
    for s in &order0.samples {
        assert_eq!(s.limited_gain_db, 0.0);
        assert!(!s.boost_clamped);
    }

    let order5_low = evaluate_nfc_order_response(&cfg, 5, 60.0).map_err(|e| e.message_zh())?;
    assert!(order5_low.raw_gain_db > 20.0);
    assert!(order5_low.limited_gain_db <= cfg.effective_boost_cap_db(5) + 1e-12);
    assert!(order5_low.boost_clamped);

    let order5_high = evaluate_nfc_order_response(&cfg, 5, 8000.0).map_err(|e| e.message_zh())?;
    assert!(order5_high.limited_gain_db.abs() < 1.5);

    for degree_n in 1..=5 {
        let sections =
            synthesize_nfc_sos_chain(&cfg, degree_n, 48_000.0).map_err(|e| e.message_zh())?;
        assert!(!sections.is_empty());
        for sec in sections {
            assert!(sec.max_pole_radius < 1.0);
            assert!(sec.b0.is_finite());
        }
    }

    let equal_dist_cfg = NfcCompensationConfig::studio_default(HoaOrder::Third, 2.0, 2.0)
        .map_err(|e| e.message_zh())?;
    let flat_sample =
        evaluate_nfc_order_response(&equal_dist_cfg, 3, 250.0).map_err(|e| e.message_zh())?;
    assert!(flat_sample.raw_gain_db.abs() < 1e-9);
    assert!(flat_sample.limited_gain_db.abs() < 1e-9);
    Ok(())
}

#[test]
fn test_max_re_in_phase_and_dual_band_weights() -> Result<(), String> {
    let mut prev_r_e = 0.0;
    for ord_num in 1..=5 {
        let order = HoaOrder::from_usize(ord_num).map_err(|e| e.message_zh())?;
        let cfg = MaxReDecodingConfig::default_max_re(order);
        let profile = compute_max_re_weights(&cfg).map_err(|e| e.message_zh())?;
        assert_eq!(profile.per_channel_weights.len(), order.channel_count());
        assert!(profile.predicted_r_e > prev_r_e);
        assert!(profile.predicted_r_e < 1.0);
        prev_r_e = profile.predicted_r_e;

        let mut energy_sum = 0.0;
        for &w in &profile.per_channel_weights {
            energy_sum += w * w;
        }
        assert!((energy_sum - order.channel_count() as f64).abs() < 1e-9);
    }

    let dual_cfg =
        MaxReDecodingConfig::dual_band(HoaOrder::Third, 700.0).map_err(|e| e.message_zh())?;
    let dual_profile = compute_max_re_weights(&dual_cfg).map_err(|e| e.message_zh())?;
    assert!(dual_profile.description_zh.contains("700.0 赫兹"));

    let in_phase_cfg = MaxReDecodingConfig {
        order: HoaOrder::Third,
        mode: MaxReWeightingMode::InPhase,
        energy_preserving: false,
        dual_band_crossover_hz: None,
    };
    let in_phase_profile = compute_max_re_weights(&in_phase_cfg).map_err(|e| e.message_zh())?;
    let w0 = match in_phase_profile.per_order_weights.get(&0) {
        Some(&v) => v,
        None => return Err("缺少 0 阶 In-Phase 权重".to_string()),
    };
    let w3 = match in_phase_profile.per_order_weights.get(&3) {
        Some(&v) => v,
        None => return Err("缺少 3 阶 In-Phase 权重".to_string()),
    };
    assert!((w0 - 1.0).abs() < 1e-12);
    assert!(w3 > 0.0 && w3 < w0);

    let frame = vec![1.0; HoaOrder::Third.channel_count()];
    let weighted =
        apply_decoding_weights(HoaOrder::Third, &frame, &dual_cfg).map_err(|e| e.message_zh())?;
    assert_eq!(weighted.len(), 16);
    Ok(())
}

#[test]
fn test_full_pipeline_determinism_and_error_diagnostics_zh() -> Result<(), String> {
    let order = HoaOrder::Fourth;
    let dir = SphericalDirection::from_degrees(42.0, -18.0).map_err(|e| e.message_zh())?;
    let frame_sn3d = encode_direction_sn3d(order, dir).map_err(|e| e.message_zh())?;
    let euler = EulerYawPitchRoll::from_degrees(-60.0, 25.0, 12.0).map_err(|e| e.message_zh())?;
    let rotation = UnitQuaternion::from_yaw_pitch_roll(euler).map_err(|e| e.message_zh())?;
    let nfc_config =
        NfcCompensationConfig::studio_default(order, 0.4, 2.2).map_err(|e| e.message_zh())?;
    let decoding_config = MaxReDecodingConfig::default_max_re(order);

    let spec = HoaNfcRotationSpec {
        order,
        input_normalization: HoaNormalizationScheme::Sn3d,
        output_normalization: HoaNormalizationScheme::N3d,
        rotation,
        nfc_config,
        decoding_config,
        evaluation_frequencies_hz: vec![40.0, 120.0, 500.0, 2000.0],
    };

    let report_a =
        evaluate_hoa_nfc_rotation_pipeline(&spec, &frame_sn3d).map_err(|e| e.message_zh())?;
    let report_b =
        evaluate_hoa_nfc_rotation_pipeline(&spec, &frame_sn3d).map_err(|e| e.message_zh())?;

    assert_eq!(
        report_a.deterministic_fingerprint,
        report_b.deterministic_fingerprint
    );
    assert_eq!(report_a.channel_count, 25);
    assert!(report_a.energy_report.conserved);
    assert!(!report_a.active_clamped_orders.is_empty());
    assert!(report_a.summary_zh.contains("规范管线完成"));

    let mut bad_frame = frame_sn3d;
    bad_frame[0] = f64::NAN;
    match evaluate_hoa_nfc_rotation_pipeline(&spec, &bad_frame) {
        Err(err) => assert!(err.message_zh().contains("非法数值")),
        Ok(_) => return Err("NaN 样点应被拒绝".to_string()),
    }
    Ok(())
}

#[test]
fn test_boundary_validation_errors_zh() -> Result<(), String> {
    match NfcCompensationConfig::studio_default(HoaOrder::Second, 0.01, 2.0) {
        Err(err) => assert!(err.message_zh().contains("超出安全范围")),
        Ok(_) => return Err("过近声源距离应被拒绝".to_string()),
    }

    let valid_nfc = NfcCompensationConfig::studio_default(HoaOrder::Second, 0.8, 2.0)
        .map_err(|e| e.message_zh())?;
    match evaluate_nfc_order_response(&valid_nfc, 2, 0.5) {
        Err(err) => assert!(err.message_zh().contains("评估频率超出有效范围")),
        Ok(_) => return Err("过低评估频率应被拒绝".to_string()),
    }
    match synthesize_nfc_sos_chain(&valid_nfc, 2, 4_000.0) {
        Err(err) => assert!(err.message_zh().contains("采样率超出有效范围")),
        Ok(_) => return Err("过低采样率应被拒绝".to_string()),
    }
    match MaxReDecodingConfig::dual_band(HoaOrder::Third, 100.0) {
        Err(err) => assert!(err.message_zh().contains("双频段分频点频率")),
        Ok(_) => return Err("非法双频段分频点应被拒绝".to_string()),
    }

    let frame_in = vec![1.0; 4];
    let frame_bad = vec![2.0; 4];
    match verify_rotation_energy_conservation(HoaOrder::First, &frame_in, &frame_bad, 1e-6) {
        Err(err) => assert!(err.message_zh().contains("能量守恒校验未通过")),
        Ok(_) => return Err("能量不守恒帧应返回错误".to_string()),
    }
    Ok(())
}
