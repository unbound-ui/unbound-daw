use super::{
    EulerRotationZyx, HoaChannelOrdering, HoaNormalization, HoaOrder, HoaRotationMatrix,
    HoaSpecError, SphericalCoord, acn_index, channel_descriptor, channel_layout,
    convert_acn_sn3d_to_fuma_foa, convert_fuma_to_acn_sn3d, convert_fuma_to_acn_sn3d_foa,
    convert_normalization, decode_acn, evaluate_sn3d, evaluate_sn3d_unit, flush_denormal,
    hoa_energy, max_hoa_channels, max_hoa_order, n3d_to_sn3d_factor, sn3d_to_n3d_factor,
    validate_buffer_len, verify_rotation_energy_preservation,
};

fn check(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

fn check_close(actual: f64, expected: f64, tol: f64, label: &str) -> Result<(), String> {
    let diff = (actual - expected).abs();
    if diff <= tol {
        Ok(())
    } else {
        Err(format!(
            "{label} 误差超限：实际 {actual}，期望 {expected}，差值 {diff}，阈值 {tol}"
        ))
    }
}

fn mul_mat_vec_3(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

#[test]
fn test_hoa_orders_and_counts() -> Result<(), String> {
    check(max_hoa_order() == 3, "最大阶数应为 3")?;
    check(max_hoa_channels() == 16, "最大通道数应为 16")?;
    check(HoaOrder::First.channel_count() == 4, "1 阶应为 4 通道")?;
    check(HoaOrder::Second.channel_count() == 9, "2 阶应为 9 通道")?;
    check(HoaOrder::Third.channel_count() == 16, "3 阶应为 16 通道")?;
    check(
        HoaOrder::from_order_index(1) == Ok(HoaOrder::First),
        "阶数 1 映射失败",
    )?;
    check(
        HoaOrder::from_order_index(2) == Ok(HoaOrder::Second),
        "阶数 2 映射失败",
    )?;
    check(
        HoaOrder::from_order_index(3) == Ok(HoaOrder::Third),
        "阶数 3 映射失败",
    )?;
    check(
        matches!(
            HoaOrder::from_order_index(0),
            Err(HoaSpecError::UnsupportedOrder { order: 0 })
        ),
        "阶数 0 应返回错误",
    )?;
    check(
        matches!(
            HoaOrder::from_order_index(4),
            Err(HoaSpecError::UnsupportedOrder { order: 4 })
        ),
        "阶数 4 应返回错误",
    )?;
    check(
        HoaOrder::from_channel_count(9) == Ok(HoaOrder::Second),
        "9 通道应映射为 2 阶",
    )?;
    check(
        matches!(
            HoaOrder::from_channel_count(6),
            Err(HoaSpecError::InvalidChannelCount { channels: 6 })
        ),
        "6 通道应返回错误",
    )?;
    check(!HoaOrder::Third.label_zh().is_empty(), "中文标签不应为空")?;
    check(
        !HoaNormalization::Sn3d.label_zh().is_empty(),
        "归一化标签不应为空",
    )?;
    check(
        !HoaChannelOrdering::Acn.label_zh().is_empty(),
        "ACN 排序标签不应为空",
    )?;
    check(
        !HoaChannelOrdering::Fuma.label_zh().is_empty(),
        "FuMa 排序标签不应为空",
    )?;
    Ok(())
}

#[test]
fn test_acn_index_roundtrip_and_layout() -> Result<(), String> {
    let mut expected_acn = 0usize;
    for l in 0..=3usize {
        let ls = l as isize;
        for m in -ls..=ls {
            let acn = acn_index(l, m).map_err(|e| e.to_string())?;
            check(acn == expected_acn, "ACN 索引顺序不连续")?;
            let (dl, dm) = decode_acn(acn).map_err(|e| e.to_string())?;
            check(dl == l && dm == m, "ACN 解码往返不一致")?;
            let desc = channel_descriptor(acn).map_err(|e| e.to_string())?;
            check(desc.degree == l && desc.order == m, "通道描述字段不匹配")?;
            check(!desc.component_label.is_empty(), "分量标签不应为空")?;
            expected_acn += 1;
        }
    }
    check(
        channel_layout(HoaOrder::First).len() == 4,
        "1 阶布局长度错误",
    )?;
    check(
        channel_layout(HoaOrder::Second).len() == 9,
        "2 阶布局长度错误",
    )?;
    check(
        channel_layout(HoaOrder::Third).len() == 16,
        "3 阶布局长度错误",
    )?;
    check(
        matches!(
            acn_index(2, 3),
            Err(HoaSpecError::DegreeOrderOutOfRange {
                degree: 2,
                order: 3
            })
        ),
        "越界次序应拒绝",
    )?;
    check(
        matches!(
            decode_acn(16),
            Err(HoaSpecError::InvalidAcnIndex { acn: 16 })
        ),
        "越界 ACN 索引应拒绝",
    )?;
    Ok(())
}

#[test]
fn test_spherical_coord_roundtrip_and_validation() -> Result<(), String> {
    let samples = [
        (0.0, 0.0),
        (90.0, 0.0),
        (-45.0, 30.0),
        (135.0, -35.0),
        (0.0, 90.0),
    ];
    for (az, el) in samples {
        let coord = SphericalCoord::new(az, el).map_err(|e| e.to_string())?;
        let vec = coord.to_unit_vector();
        let norm = (vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]).sqrt();
        check_close(norm, 1.0, 1e-12, "单位向量模长")?;
        let back = SphericalCoord::from_unit_vector(vec).map_err(|e| e.to_string())?;
        check_close(back.elevation_deg, el, 1e-9, "仰角往返")?;
        if el.abs() < 89.0 {
            check_close(back.azimuth_deg, az, 1e-9, "方位角往返")?;
        }
    }
    check(
        matches!(
            SphericalCoord::new(f64::NAN, 0.0),
            Err(HoaSpecError::NonFiniteValue {
                field: "azimuth_deg"
            })
        ),
        "NaN 方位角应报错",
    )?;
    check(
        matches!(
            SphericalCoord::new(0.0, 95.0),
            Err(HoaSpecError::ElevationOutOfRange { .. })
        ),
        "越界仰角应报错",
    )?;
    check(
        matches!(
            SphericalCoord::from_unit_vector([0.0, 0.0, 0.0]),
            Err(HoaSpecError::ZeroDirectionVector)
        ),
        "零向量应报错",
    )?;
    Ok(())
}

#[test]
fn test_sn3d_evaluation_cardinal_directions() -> Result<(), String> {
    let front = evaluate_sn3d_unit(HoaOrder::Third, [1.0, 0.0, 0.0]).map_err(|e| e.to_string())?;
    check_close(front[0], 1.0, 1e-12, "front W")?;
    check_close(front[1], 0.0, 1e-12, "front Y")?;
    check_close(front[2], 0.0, 1e-12, "front Z")?;
    check_close(front[3], 1.0, 1e-12, "front X")?;

    let left = evaluate_sn3d_unit(HoaOrder::Third, [0.0, 1.0, 0.0]).map_err(|e| e.to_string())?;
    check_close(left[0], 1.0, 1e-12, "left W")?;
    check_close(left[1], 1.0, 1e-12, "left Y")?;
    check_close(left[3], 0.0, 1e-12, "left X")?;

    let up = evaluate_sn3d_unit(HoaOrder::Third, [0.0, 0.0, 1.0]).map_err(|e| e.to_string())?;
    check_close(up[0], 1.0, 1e-12, "up W")?;
    check_close(up[2], 1.0, 1e-12, "up Z")?;
    check_close(up[6], 1.0, 1e-12, "up R (l=2,m=0)")?;
    check_close(up[12], 1.0, 1e-12, "up K (l=3,m=0)")?;
    Ok(())
}

#[test]
fn test_normalization_and_fuma_roundtrip() -> Result<(), String> {
    check_close(
        sn3d_to_n3d_factor(0).map_err(|e| e.to_string())?,
        1.0,
        1e-12,
        "l=0",
    )?;
    check_close(
        sn3d_to_n3d_factor(1).map_err(|e| e.to_string())?,
        3.0_f64.sqrt(),
        1e-12,
        "l=1",
    )?;
    check_close(
        sn3d_to_n3d_factor(3).map_err(|e| e.to_string())?,
        7.0_f64.sqrt(),
        1e-12,
        "l=3",
    )?;
    check_close(
        n3d_to_sn3d_factor(2).map_err(|e| e.to_string())?
            * sn3d_to_n3d_factor(2).map_err(|e| e.to_string())?,
        1.0,
        1e-12,
        "SN3D/N3D 互逆",
    )?;

    let coord = SphericalCoord::new(37.0, 22.0).map_err(|e| e.to_string())?;
    let original = evaluate_sn3d(HoaOrder::Third, coord);
    let mut coeffs = original;
    convert_normalization(
        HoaOrder::Third,
        HoaNormalization::Sn3d,
        HoaNormalization::N3d,
        &mut coeffs,
    )
    .map_err(|e| e.to_string())?;
    convert_normalization(
        HoaOrder::Third,
        HoaNormalization::N3d,
        HoaNormalization::Sn3d,
        &mut coeffs,
    )
    .map_err(|e| e.to_string())?;
    for i in 0..16 {
        check_close(coeffs[i], original[i], 1e-12, "SN3D<->N3D 往返")?;
    }

    let foa_acn = [0.8, -0.3, 0.25, 0.6];
    let fuma = convert_acn_sn3d_to_fuma_foa(foa_acn).map_err(|e| e.to_string())?;
    let back = convert_fuma_to_acn_sn3d_foa(fuma).map_err(|e| e.to_string())?;
    for i in 0..4 {
        check_close(back[i], foa_acn[i], 1e-12, "FuMa<->ACN 往返")?;
    }
    check(
        matches!(
            convert_fuma_to_acn_sn3d(HoaOrder::Third, &[0.0; 16]),
            Err(HoaSpecError::FumaOrderUnsupported { order: 3 })
        ),
        "3 阶 FuMa 应拒绝",
    )?;
    Ok(())
}

#[test]
fn test_wigner_d_rotation_matches_cartesian_and_preserves_energy() -> Result<(), String> {
    let angles = EulerRotationZyx::new(32.5, -18.0, 24.0).map_err(|e| e.to_string())?;
    let rot_hoa = HoaRotationMatrix::from_zyx_euler(angles);
    let rot_cart = angles.to_cartesian_matrix();

    check(
        rot_hoa.max_orthogonality_error() < 1e-10,
        "1-3 阶旋转矩阵应严格正交",
    )?;

    let validated = HoaRotationMatrix::from_cartesian(rot_cart).map_err(|e| e.to_string())?;
    check(
        validated.max_orthogonality_error() < 1e-10,
        "校验后的正交矩阵应通过",
    )?;

    let directions = [
        (0.0, 0.0),
        (55.0, 15.0),
        (-120.0, 38.0),
        (145.0, -42.0),
        (12.0, 75.0),
    ];
    for (az, el) in directions {
        let coord = SphericalCoord::new(az, el).map_err(|e| e.to_string())?;
        let vec = coord.to_unit_vector();
        let src = evaluate_sn3d(HoaOrder::Third, coord);
        let mut rotated = [0.0_f64; 16];
        rot_hoa
            .apply(HoaOrder::Third, &src, &mut rotated)
            .map_err(|e| e.to_string())?;
        let vec_rot = mul_mat_vec_3(rot_cart, vec);
        let expected = evaluate_sn3d_unit(HoaOrder::Third, vec_rot).map_err(|e| e.to_string())?;
        for ch in 0..16 {
            check_close(
                rotated[ch],
                expected[ch],
                1e-9,
                &format!("通道 {ch} 旋转与笛卡尔方向一致"),
            )?;
        }

        let drift = verify_rotation_energy_preservation(HoaOrder::Third, &src, rot_hoa, 1e-9)
            .map_err(|e| e.to_string())?;
        check(drift < 1e-9, "能量守恒漂移应极小")?;
    }

    let mut in_place = evaluate_sn3d(
        HoaOrder::Second,
        SphericalCoord::new(20.0, 10.0).map_err(|e| e.to_string())?,
    )[..9]
        .to_vec();
    let e_before = hoa_energy(HoaOrder::Second, &in_place).map_err(|e| e.to_string())?;
    rot_hoa
        .apply_in_place(HoaOrder::Second, &mut in_place)
        .map_err(|e| e.to_string())?;
    let e_after = hoa_energy(HoaOrder::Second, &in_place).map_err(|e| e.to_string())?;
    check_close(e_after, e_before, 1e-10, "原地旋转能量守恒")?;
    Ok(())
}

#[test]
fn test_rotation_validation_and_denormal_flush() -> Result<(), String> {
    let reflect = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
    check(
        matches!(
            HoaRotationMatrix::from_cartesian(reflect),
            Err(HoaSpecError::InvalidRotationMatrix { .. })
        ),
        "反射矩阵应被拒绝",
    )?;
    let non_ortho = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    check(
        matches!(
            HoaRotationMatrix::from_cartesian(non_ortho),
            Err(HoaSpecError::InvalidRotationMatrix { .. })
        ),
        "非正交矩阵应被拒绝",
    )?;
    check(
        matches!(
            validate_buffer_len(HoaOrder::Second, 4),
            Err(HoaSpecError::BufferLengthMismatch {
                expected: 9,
                actual: 4
            })
        ),
        "缓冲区长度不匹配应报错",
    )?;
    check(flush_denormal(1e-25) == 0.0, "非规格化数应归零")?;
    check(flush_denormal(f64::NAN) == 0.0, "NaN 应归零")?;
    check(
        flush_denormal(-0.0).to_bits() == 0.0_f64.to_bits(),
        "-0.0 应归正为 +0.0",
    )?;
    let err_msg = HoaSpecError::UnsupportedOrder { order: 5 }.to_string();
    check(
        err_msg.contains("不支持的 Ambisonics 阶数"),
        "错误信息应为简体中文",
    )?;
    Ok(())
}
