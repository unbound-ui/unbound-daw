use super::{
    AmbisonicsSpecError, ChannelOrdering, DecodingWeightMode, EulerRotationOrder, HoaFormat,
    HoaOrder, HoaRotationMatrix, NormalizationScheme, SamplingDecoder, SoundfieldRotationAngles,
    SpeakerLayoutPreset, SpeakerNode, SphericalAuditThresholds, SphericalDirection, UnitVec3,
    WeightNormalization, acn_from_fuma_index, acn_from_order_degree,
    audit_decoder_spherical_energy, build_acn_catalog, build_acn_to_fuma_map,
    build_fibonacci_probe_grid, build_fuma_to_acn_map, compute_decoding_weight_curve,
    compute_per_order_energy, convert_hoa_frame, describe_acn_channel, encode_point_source,
    encode_point_source_sn3d, fuma_index_from_acn, fuma_to_sn3d_factor_by_acn,
    fuma_w_reference_gain, mix_point_sources, normalization_factor, order_degree_from_acn,
    sn3d_to_n3d_factor,
};
use std::f64::consts::PI;

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "{}：实际值 {:.12} 与期望值 {:.12} 偏差 {:.3e} 超出容差 {:.3e}",
        label,
        actual,
        expected,
        diff,
        tol
    );
}

#[test]
fn test_acn_and_fuma_bijection_and_catalog_across_orders() -> Result<(), AmbisonicsSpecError> {
    assert_eq!(HoaOrder::from_order(1)?.channel_count(), 4);
    assert_eq!(HoaOrder::from_order(2)?.channel_count(), 9);
    assert_eq!(HoaOrder::from_order(3)?.channel_count(), 16);
    assert_eq!(HoaOrder::Third.max_acn(), 15);
    assert!(HoaOrder::First.label_zh().contains("4声道"));
    assert!(HoaOrder::Second.label_zh().contains("9声道"));
    assert!(HoaOrder::Third.label_zh().contains("16声道"));
    assert_eq!(HoaOrder::order_channel_range(0)?, (0, 0));
    assert_eq!(HoaOrder::order_channel_range(1)?, (1, 3));
    assert_eq!(HoaOrder::order_channel_range(2)?, (4, 8));
    assert_eq!(HoaOrder::order_channel_range(3)?, (9, 15));

    for acn in 0..16 {
        let (order, degree) = order_degree_from_acn(acn)?;
        let roundtrip_acn = acn_from_order_degree(order, degree)?;
        assert_eq!(roundtrip_acn, acn);

        let fuma_idx = fuma_index_from_acn(acn)?;
        let back_acn = acn_from_fuma_index(fuma_idx)?;
        assert_eq!(back_acn, acn);

        let desc = describe_acn_channel(acn)?;
        assert_eq!(desc.acn, acn);
        assert_eq!(desc.order, order);
        assert_eq!(desc.degree, degree);
        assert_eq!(desc.fuma_index, fuma_idx);
        assert!(!desc.fuma_symbol.is_empty());
        assert!(!desc.label_zh.is_empty());
    }

    for order in [HoaOrder::First, HoaOrder::Second, HoaOrder::Third] {
        let catalog = build_acn_catalog(order);
        let acn_to_fuma = build_acn_to_fuma_map(order);
        let fuma_to_acn = build_fuma_to_acn_map(order);
        assert_eq!(catalog.len(), order.channel_count());
        assert_eq!(acn_to_fuma.len(), order.channel_count());
        assert_eq!(fuma_to_acn.len(), order.channel_count());
        for (&acn, &fuma_idx) in &acn_to_fuma {
            assert_eq!(fuma_to_acn.get(&fuma_idx).copied(), Some(acn));
        }
    }

    assert!(HoaOrder::from_order(0).is_err());
    assert!(HoaOrder::from_order(4).is_err());
    assert!(order_degree_from_acn(16).is_err());
    assert!(acn_from_order_degree(2, 3).is_err());
    assert!(acn_from_fuma_index(16).is_err());
    Ok(())
}

#[test]
fn test_sn3d_n3d_fuma_normalization_roundtrip_and_factors() -> Result<(), AmbisonicsSpecError> {
    assert_close(sn3d_to_n3d_factor(0)?, 1.0, 1e-12, "0阶SN3D转N3D");
    assert_close(
        sn3d_to_n3d_factor(3)?,
        3.0_f64.sqrt(),
        1e-12,
        "1阶SN3D转N3D",
    );
    assert_close(
        sn3d_to_n3d_factor(6)?,
        5.0_f64.sqrt(),
        1e-12,
        "2阶SN3D转N3D",
    );
    assert_close(
        sn3d_to_n3d_factor(12)?,
        7.0_f64.sqrt(),
        1e-12,
        "3阶SN3D转N3D",
    );

    let w_sn3d_to_fuma =
        normalization_factor(0, NormalizationScheme::Sn3d, NormalizationScheme::FuMa)?;
    assert_close(
        w_sn3d_to_fuma,
        fuma_w_reference_gain(),
        1e-12,
        "W声道SN3D转FuMa",
    );
    assert_close(
        fuma_to_sn3d_factor_by_acn(0)? * w_sn3d_to_fuma,
        1.0,
        1e-12,
        "W声道FuMa往返",
    );

    assert!(!NormalizationScheme::Sn3d.label_zh().is_empty());
    assert!(!NormalizationScheme::N3d.label_zh().is_empty());
    assert!(!NormalizationScheme::FuMa.label_zh().is_empty());
    assert!(!ChannelOrdering::Acn.label_zh().is_empty());
    assert!(!ChannelOrdering::FuMa.label_zh().is_empty());

    let dir = SphericalDirection::new(37.5, -24.0)?;
    for order in [HoaOrder::First, HoaOrder::Second, HoaOrder::Third] {
        let ambix_fmt = HoaFormat::ambix(order);
        let n3d_fmt = HoaFormat::acn_n3d(order);
        let fuma_fmt = HoaFormat::fuma(order);

        let src_ambix = encode_point_source(dir, ambix_fmt, 0.85)?;
        let as_n3d = convert_hoa_frame(&src_ambix, ambix_fmt, n3d_fmt)?;
        let as_fuma = convert_hoa_frame(&as_n3d, n3d_fmt, fuma_fmt)?;
        let back_ambix = convert_hoa_frame(&as_fuma, fuma_fmt, ambix_fmt)?;

        assert_eq!(back_ambix.len(), src_ambix.len());
        for (idx, (&orig, &rt)) in src_ambix.iter().zip(back_ambix.iter()).enumerate() {
            assert_close(rt, orig, 1e-12, &format!("格式往返ACN {}", idx));
        }

        assert_close(
            as_fuma[0],
            src_ambix[0] * fuma_w_reference_gain(),
            1e-12,
            "FuMa首声道W缩放",
        );
        assert_close(as_fuma[1], src_ambix[3], 1e-12, "FuMa次声道X映射");
        assert_close(as_fuma[2], src_ambix[1], 1e-12, "FuMa第三声道Y映射");
        assert_close(as_fuma[3], src_ambix[2], 1e-12, "FuMa第四声道Z映射");
    }

    let mismatch = convert_hoa_frame(
        &[1.0, 0.0, 0.0, 0.0],
        HoaFormat::ambix(HoaOrder::First),
        HoaFormat::ambix(HoaOrder::Second),
    );
    assert!(matches!(
        mismatch,
        Err(AmbisonicsSpecError::OrderMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_point_source_spherical_harmonic_addition_theorem_and_mixing()
-> Result<(), AmbisonicsSpecError> {
    let directions = [
        SphericalDirection::new(0.0, 0.0)?,
        SphericalDirection::new(90.0, 0.0)?,
        SphericalDirection::new(-135.0, 35.26438968)?,
        SphericalDirection::new(42.0, -61.5)?,
        SphericalDirection::new(0.0, 90.0)?,
        SphericalDirection::new(180.0, -90.0)?,
    ];

    for dir in directions {
        let unit = dir.to_unit_vec3();
        let sn3d = encode_point_source_sn3d(unit, HoaOrder::Third);
        assert_eq!(sn3d.len(), 16);

        let per_order = compute_per_order_energy(&sn3d, HoaOrder::Third)?;
        for l in 0..=3_u8 {
            let energy = per_order.get(&l).copied().unwrap_or(-1.0);
            assert_close(
                energy,
                1.0,
                1e-12,
                &format!("球谐加法定理阶数 {} 能量恒为1", l),
            );
        }

        let n3d = convert_hoa_frame(
            &sn3d,
            HoaFormat::ambix(HoaOrder::Third),
            HoaFormat::acn_n3d(HoaOrder::Third),
        )?;
        let n3d_total: f64 = n3d.iter().map(|v| v * v).sum();
        assert_close(n3d_total, 16.0, 1e-11, "三阶N3D总能量恒为16");
    }

    let front = SphericalDirection::new(0.0, 0.0)?;
    let left = SphericalDirection::new(90.0, 0.0)?;
    let mixed = mix_point_sources(
        &[(front, 0.6), (left, 0.4)],
        HoaFormat::ambix(HoaOrder::Second),
    )?;
    let e_front = encode_point_source(front, HoaFormat::ambix(HoaOrder::Second), 0.6)?;
    let e_left = encode_point_source(left, HoaFormat::ambix(HoaOrder::Second), 0.4)?;
    for idx in 0..9 {
        assert_close(
            mixed[idx],
            e_front[idx] + e_left[idx],
            1e-12,
            "多声源线性叠加",
        );
    }

    let cross_check = UnitVec3::from_xyz(1.0, 0.0, 0.0)?.cross(UnitVec3::from_xyz(0.0, 1.0, 0.0)?);
    assert_close(cross_check[2], 1.0, 1e-12, "右手坐标系叉积校验");
    Ok(())
}

#[test]
fn test_hoa_rotation_matches_spatial_rotation_and_conserves_energy()
-> Result<(), AmbisonicsSpecError> {
    let angle_cases = [
        SoundfieldRotationAngles::new(35.0, -22.5, 48.0)?
            .with_euler_order(EulerRotationOrder::ZyxYawPitchRoll),
        SoundfieldRotationAngles::new(-110.0, 40.0, -15.0)?
            .with_euler_order(EulerRotationOrder::XyzRollPitchYaw),
        SoundfieldRotationAngles::new(72.0, 18.0, 125.0)?
            .with_euler_order(EulerRotationOrder::ZxyYawRollPitch),
    ];

    let probe_dirs = [
        SphericalDirection::new(0.0, 0.0)?,
        SphericalDirection::new(45.0, 30.0)?,
        SphericalDirection::new(-120.0, -40.0)?,
        SphericalDirection::new(155.0, 68.0)?,
    ];

    for angles in angle_cases {
        assert!(!angles.euler_order.label_zh().is_empty());
        let rot = HoaRotationMatrix::from_angles(HoaOrder::Third, angles)?;
        let ortho_report = rot.audit_orthogonality();
        assert!(ortho_report.is_orthogonal, "{}", ortho_report.summary_zh);
        assert!(ortho_report.max_identity_error < 1e-11);
        assert_close(ortho_report.spatial_determinant, 1.0, 1e-11, "空间行列式");
        assert!(rot.block(3).is_some());
        assert_eq!(rot.to_dense_matrix().len(), 16);

        let inv = rot.transpose();
        let identity_mat = rot.compose(&inv)?;
        let identity_dense = identity_mat.to_dense_matrix();
        for (r, row) in identity_dense.iter().enumerate() {
            for (c, &val) in row.iter().enumerate() {
                let target = if r == c { 1.0 } else { 0.0 };
                assert_close(val, target, 1e-11, "旋转矩阵与其转置乘积为单位阵");
            }
        }

        for dir in probe_dirs {
            let unit = dir.to_unit_vec3();
            let rotated_unit = unit.apply_matrix_3x3(rot.spatial_matrix())?;
            let encoded_orig = encode_point_source_sn3d(unit, HoaOrder::Third);
            let encoded_rotated_dir = encode_point_source_sn3d(rotated_unit, HoaOrder::Third);
            let rotated_frame = rot.apply_sn3d_or_n3d(&encoded_orig)?;

            for acn in 0..16 {
                assert_close(
                    rotated_frame[acn],
                    encoded_rotated_dir[acn],
                    1e-11,
                    &format!("球谐旋转等价性ACN {}", acn),
                );
            }

            let energy_report = rot.audit_energy_conservation(&encoded_orig)?;
            assert!(
                energy_report.energy_conserved,
                "{}",
                energy_report.summary_zh
            );
            assert!(energy_report.total_energy_delta < 1e-11);
            assert!(energy_report.max_per_order_energy_delta < 1e-11);

            let restored = inv.apply_sn3d_or_n3d(&rotated_frame)?;
            for acn in 0..16 {
                assert_close(restored[acn], encoded_orig[acn], 1e-11, "逆旋转还原");
            }
        }
    }
    Ok(())
}

#[test]
fn test_decoding_weight_curves_basic_max_re_and_in_phase() -> Result<(), AmbisonicsSpecError> {
    let basic3 = compute_decoding_weight_curve(
        HoaOrder::Third,
        DecodingWeightMode::Basic,
        WeightNormalization::RawOrderZeroUnit,
    );
    for l in 0..=3_u8 {
        assert_close(
            basic3.per_order_weights.get(&l).copied().unwrap_or(0.0),
            1.0,
            1e-12,
            "三阶Basic权重",
        );
    }

    let max_re1 = compute_decoding_weight_curve(
        HoaOrder::First,
        DecodingWeightMode::MaxRe,
        WeightNormalization::RawOrderZeroUnit,
    );
    assert_close(
        max_re1.per_order_weights.get(&1).copied().unwrap_or(0.0),
        1.0 / 3.0_f64.sqrt(),
        1e-12,
        "一阶Max-rE一阶权重",
    );
    assert_close(
        max_re1.theoretical_max_re_norm,
        1.0 / 3.0_f64.sqrt(),
        1e-12,
        "一阶Max-rE理论rE模长",
    );

    let max_re2 = compute_decoding_weight_curve(
        HoaOrder::Second,
        DecodingWeightMode::MaxRe,
        WeightNormalization::RawOrderZeroUnit,
    );
    assert_close(
        max_re2.per_order_weights.get(&1).copied().unwrap_or(0.0),
        (3.0_f64 / 5.0_f64).sqrt(),
        1e-12,
        "二阶Max-rE一阶权重",
    );
    assert_close(
        max_re2.per_order_weights.get(&2).copied().unwrap_or(0.0),
        0.4,
        1e-12,
        "二阶Max-rE二阶权重",
    );

    let max_re3_energy = compute_decoding_weight_curve(
        HoaOrder::Third,
        DecodingWeightMode::MaxRe,
        WeightNormalization::EnergyPreserving,
    );
    assert!(max_re3_energy.energy_gain_factor > 1.0);
    assert!(!WeightNormalization::EnergyPreserving.label_zh().is_empty());
    assert!(!WeightNormalization::RawOrderZeroUnit.label_zh().is_empty());
    assert!(!DecodingWeightMode::Basic.label_zh().is_empty());
    assert!(!DecodingWeightMode::MaxRe.label_zh().is_empty());
    assert!(!DecodingWeightMode::InPhase.label_zh().is_empty());

    let in_phase3 = compute_decoding_weight_curve(
        HoaOrder::Third,
        DecodingWeightMode::InPhase,
        WeightNormalization::RawOrderZeroUnit,
    );
    assert_close(
        in_phase3.per_order_weights.get(&0).copied().unwrap_or(0.0),
        1.0,
        1e-12,
        "三阶In-Phase零阶权重",
    );
    assert_close(
        in_phase3.per_order_weights.get(&1).copied().unwrap_or(0.0),
        0.6,
        1e-12,
        "三阶In-Phase一阶权重",
    );
    assert_close(
        in_phase3.per_order_weights.get(&2).copied().unwrap_or(0.0),
        0.2,
        1e-12,
        "三阶In-Phase二阶权重",
    );
    assert_close(
        in_phase3.per_order_weights.get(&3).copied().unwrap_or(0.0),
        1.0 / 35.0,
        1e-12,
        "三阶In-Phase三阶权重",
    );

    for step in 0..=180 {
        let angle_rad = (step as f64) * PI / 180.0;
        let kernel = in_phase3.angular_panning_kernel(angle_rad);
        assert!(
            kernel >= -1e-12,
            "三阶In-Phase角度 {} 度出现负旁瓣 {:.6}",
            step,
            kernel
        );
    }

    let unit_front = SphericalDirection::new(0.0, 0.0)?.to_unit_vec3();
    let frame = encode_point_source_sn3d(unit_front, HoaOrder::Third);
    let weighted = in_phase3.apply_to_sn3d(&frame)?;
    assert_eq!(weighted.len(), 16);
    assert_close(weighted[0], 1.0, 1e-12, "加权后W声道保持1.0");
    Ok(())
}

#[test]
fn test_spherical_energy_audit_presets_and_in_phase_non_negativity()
-> Result<(), AmbisonicsSpecError> {
    let grid = build_fibonacci_probe_grid(64)?;
    assert_eq!(grid.len(), 64);

    assert_eq!(
        SpeakerLayoutPreset::RegularTetrahedron4
            .build_speakers()
            .len(),
        4
    );
    assert_eq!(
        SpeakerLayoutPreset::RegularOctahedron6
            .build_speakers()
            .len(),
        6
    );
    assert_eq!(SpeakerLayoutPreset::Cube8.build_speakers().len(), 8);
    assert_eq!(
        SpeakerLayoutPreset::Icosahedron12.build_speakers().len(),
        12
    );
    assert_eq!(
        SpeakerLayoutPreset::FibonacciSphere24
            .build_speakers()
            .len(),
        24
    );
    assert!(!SpeakerLayoutPreset::FibonacciSphere24.label_zh().is_empty());

    let oct_decoder = SamplingDecoder::new(
        HoaOrder::First,
        DecodingWeightMode::MaxRe,
        WeightNormalization::EnergyPreserving,
        SpeakerLayoutPreset::RegularOctahedron6.build_speakers(),
    )?;
    assert_eq!(oct_decoder.decode_matrix().len(), 6);
    let oct_thresholds =
        SphericalAuditThresholds::recommended(HoaOrder::First, DecodingWeightMode::MaxRe);
    let oct_report = audit_decoder_spherical_energy(&oct_decoder, &grid, &oct_thresholds)?;
    assert!(oct_report.passed, "{}", oct_report.summary_zh);
    assert!(oct_report.energy_ripple_db < 1e-9);
    assert!(oct_report.max_re_angular_error_deg < 1e-9);
    assert_close(
        oct_report.mean_re_norm,
        1.0 / 3.0_f64.sqrt(),
        1e-9,
        "正八面体一阶Max-rE球面rE模长",
    );

    let ico_decoder = SamplingDecoder::new(
        HoaOrder::Second,
        DecodingWeightMode::MaxRe,
        WeightNormalization::EnergyPreserving,
        SpeakerLayoutPreset::Icosahedron12.build_speakers(),
    )?;
    let ico_thresholds =
        SphericalAuditThresholds::recommended(HoaOrder::Second, DecodingWeightMode::MaxRe);
    let ico_report = audit_decoder_spherical_energy(&ico_decoder, &grid, &ico_thresholds)?;
    assert!(ico_report.passed, "{}", ico_report.summary_zh);
    assert!(ico_report.energy_ripple_db < 1e-9);
    assert!(ico_report.max_re_angular_error_deg < 1e-9);
    assert_close(
        ico_report.mean_re_norm,
        (3.0_f64 / 5.0_f64).sqrt(),
        1e-9,
        "正二十面体二阶Max-rE球面rE模长",
    );

    let tetra_decoder = SamplingDecoder::new(
        HoaOrder::First,
        DecodingWeightMode::Basic,
        WeightNormalization::RawOrderZeroUnit,
        SpeakerLayoutPreset::RegularTetrahedron4.build_speakers(),
    )?;
    let tetra_thresholds = SphericalAuditThresholds {
        max_energy_ripple_db: 1e-6,
        max_re_angular_error_deg: 25.0,
        min_re_norm: 0.3,
        require_non_negative_gains: false,
    };
    let tetra_report = audit_decoder_spherical_energy(&tetra_decoder, &grid, &tetra_thresholds)?;
    assert!(tetra_report.energy_ripple_db < 1e-9);

    let fib24_in_phase = SamplingDecoder::new(
        HoaOrder::Third,
        DecodingWeightMode::InPhase,
        WeightNormalization::EnergyPreserving,
        SpeakerLayoutPreset::FibonacciSphere24.build_speakers(),
    )?;
    let in_phase_thresholds =
        SphericalAuditThresholds::recommended(HoaOrder::Third, DecodingWeightMode::InPhase);
    let in_phase_report =
        audit_decoder_spherical_energy(&fib24_in_phase, &grid, &in_phase_thresholds)?;
    assert!(in_phase_report.passed, "{}", in_phase_report.summary_zh);
    assert!(in_phase_report.min_speaker_gain >= -1e-6);

    let fib24_max_re = SamplingDecoder::new(
        HoaOrder::Third,
        DecodingWeightMode::MaxRe,
        WeightNormalization::EnergyPreserving,
        SpeakerLayoutPreset::FibonacciSphere24.build_speakers(),
    )?;
    let max_re_thresholds =
        SphericalAuditThresholds::recommended(HoaOrder::Third, DecodingWeightMode::MaxRe);
    let max_re_report = audit_decoder_spherical_energy(&fib24_max_re, &grid, &max_re_thresholds)?;
    assert!(max_re_report.passed, "{}", max_re_report.summary_zh);
    assert!(max_re_report.mean_re_norm > in_phase_report.mean_re_norm);
    Ok(())
}

#[test]
fn test_chinese_error_validation_and_guardrails() {
    let invalid_order = HoaOrder::from_order(5);
    assert!(matches!(
        invalid_order,
        Err(AmbisonicsSpecError::UnsupportedOrder { order: 5 })
    ));
    if let Err(err) = invalid_order {
        assert!(err.to_string().contains("不支持的高阶立体声场阶数"));
    }

    let invalid_el = SphericalDirection::new(0.0, 95.0);
    assert!(matches!(
        invalid_el,
        Err(AmbisonicsSpecError::InvalidElevationDegrees { .. })
    ));

    let zero_vec = UnitVec3::from_xyz(0.0, 0.0, 0.0);
    assert!(matches!(
        zero_vec,
        Err(AmbisonicsSpecError::ZeroDirectionVector)
    ));

    let non_ortho = HoaRotationMatrix::from_spatial_matrix(
        HoaOrder::First,
        [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    );
    assert!(matches!(
        non_ortho,
        Err(AmbisonicsSpecError::NonOrthogonalRotationMatrix { .. })
    ));

    let reflection = HoaRotationMatrix::from_spatial_matrix(
        HoaOrder::First,
        [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    );
    assert!(matches!(
        reflection,
        Err(AmbisonicsSpecError::ImproperRotationDeterminant { .. })
    ));

    let too_few = SamplingDecoder::new(
        HoaOrder::Third,
        DecodingWeightMode::Basic,
        WeightNormalization::RawOrderZeroUnit,
        SpeakerLayoutPreset::Cube8.build_speakers(),
    );
    assert!(matches!(
        too_few,
        Err(AmbisonicsSpecError::InsufficientSpeakers {
            minimum: 16,
            actual: 8
        })
    ));

    let dir_ok = SphericalDirection {
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
    };
    let dup_speakers = vec![
        SpeakerNode {
            id: 1,
            label_zh: String::from("前左"),
            direction: dir_ok,
        },
        SpeakerNode {
            id: 1,
            label_zh: String::from("前右"),
            direction: dir_ok,
        },
        SpeakerNode {
            id: 2,
            label_zh: String::from("后左"),
            direction: dir_ok,
        },
        SpeakerNode {
            id: 3,
            label_zh: String::from("后右"),
            direction: dir_ok,
        },
    ];
    let dup_err = SamplingDecoder::new(
        HoaOrder::First,
        DecodingWeightMode::Basic,
        WeightNormalization::RawOrderZeroUnit,
        dup_speakers,
    );
    assert!(matches!(
        dup_err,
        Err(AmbisonicsSpecError::DuplicateSpeakerId { speaker_id: 1 })
    ));

    let bad_nan = SoundfieldRotationAngles::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        bad_nan,
        Err(AmbisonicsSpecError::NonFiniteScalar { .. })
    ));

    let empty_grid = build_fibonacci_probe_grid(0);
    assert!(matches!(
        empty_grid,
        Err(AmbisonicsSpecError::EmptyAuditGrid)
    ));
}
