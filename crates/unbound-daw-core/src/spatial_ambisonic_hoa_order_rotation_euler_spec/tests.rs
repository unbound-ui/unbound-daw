use super::{
    AllRadDecoderSpec, AmbisonicOrder, DecoderWeighting, EulerAnglesDeg, EulerAnglesRad,
    EulerRotationSequence, HoaRotationMatrix, HoaSpecError, NormalizationScheme, SpeakerLayout,
    SpeakerNode, acn_from_degree_order, angle_diff_deg, build_acn_channel_table,
    compute_weighting_gains, degree_order_from_acn, evaluate_sh_basis_sn3d, expand_channel_weights,
    generate_virtual_sphere_directions, normalization_conversion_factor, pi_constant,
    sn3d_normalization_factor,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn build_regular_octahedron_layout() -> Result<SpeakerLayout, HoaSpecError> {
    let speakers = vec![
        SpeakerNode::new("front", 0.0, 0.0)?,
        SpeakerNode::new("back", 180.0, 0.0)?,
        SpeakerNode::new("left", 90.0, 0.0)?,
        SpeakerNode::new("right", -90.0, 0.0)?,
        SpeakerNode::new("top", 0.0, 90.0)?,
        SpeakerNode::new("bottom", 0.0, -90.0)?,
    ];
    SpeakerLayout::from_speakers(speakers)
}

fn build_dense_sphere_layout(
    azimuth_steps: usize,
    elevation_rings: usize,
) -> Result<SpeakerLayout, HoaSpecError> {
    let dirs = generate_virtual_sphere_directions(azimuth_steps, elevation_rings);
    let mut speakers = Vec::with_capacity(dirs.len());
    for (idx, (az, el)) in dirs.into_iter().enumerate() {
        speakers.push(SpeakerNode::new(format!("spk_{idx:02}"), az, el)?);
    }
    SpeakerLayout::from_speakers(speakers)
}

#[test]
fn test_acn_order_channel_counts_and_mapping() -> Result<(), HoaSpecError> {
    let cases = [
        (1u8, 4usize),
        (2u8, 9usize),
        (3u8, 16usize),
        (4u8, 25usize),
        (5u8, 36usize),
    ];
    for (ord_u8, expected_count) in cases {
        assert!(AmbisonicOrder::is_supported(ord_u8));
        let order = AmbisonicOrder::from_u8(ord_u8)?;
        assert_eq!(order.as_u8(), ord_u8);
        assert_eq!(order.channel_count(), expected_count);
        assert_eq!(
            AmbisonicOrder::per_order_channel_count(ord_u8),
            2 * usize::from(ord_u8) + 1
        );

        let table = build_acn_channel_table(order);
        assert_eq!(table.len(), expected_count);
        for (idx, ch) in table.iter().enumerate() {
            assert_eq!(ch.acn, idx);
            assert_eq!(acn_from_degree_order(ch.degree, ch.signed_order)?, idx);
            let recovered = degree_order_from_acn(order, idx)?;
            assert_eq!(*ch, recovered);
        }
    }

    assert!(!AmbisonicOrder::is_supported(0));
    assert!(!AmbisonicOrder::is_supported(6));
    assert!(matches!(
        AmbisonicOrder::from_u8(0),
        Err(HoaSpecError::InvalidOrder { order: 0 })
    ));
    assert!(matches!(
        AmbisonicOrder::from_u8(6),
        Err(HoaSpecError::InvalidOrder { order: 6 })
    ));
    assert!(matches!(
        acn_from_degree_order(2, 3),
        Err(HoaSpecError::InvalidDegreeOrder { .. })
    ));
    assert!(matches!(
        degree_order_from_acn(AmbisonicOrder::First, 4),
        Err(HoaSpecError::InvalidAcnIndex { .. })
    ));
    Ok(())
}

#[test]
fn test_sn3d_normalization_and_addition_theorem() -> Result<(), HoaSpecError> {
    assert!(approx_eq(sn3d_normalization_factor(0, 0)?, 1.0, 1e-12));
    assert!(approx_eq(sn3d_normalization_factor(1, 0)?, 1.0, 1e-12));
    assert!(approx_eq(sn3d_normalization_factor(1, 1)?, 1.0, 1e-12));
    assert!(approx_eq(sn3d_normalization_factor(1, -1)?, 1.0, 1e-12));

    let s2n =
        normalization_conversion_factor(3, NormalizationScheme::Sn3d, NormalizationScheme::N3d)?;
    let n2s =
        normalization_conversion_factor(3, NormalizationScheme::N3d, NormalizationScheme::Sn3d)?;
    assert!(approx_eq(s2n, 7.0_f64.sqrt(), 1e-12));
    assert!(approx_eq(s2n * n2s, 1.0, 1e-12));

    let same =
        normalization_conversion_factor(2, NormalizationScheme::Sn3d, NormalizationScheme::Sn3d)?;
    assert!(approx_eq(same, 1.0, 1e-12));

    assert!(
        normalization_conversion_factor(6, NormalizationScheme::Sn3d, NormalizationScheme::N3d)
            .is_err()
    );

    let dirs = generate_virtual_sphere_directions(8, 4);
    for (az_deg, el_deg) in dirs {
        let basis = evaluate_sh_basis_sn3d(
            AmbisonicOrder::Fifth,
            az_deg.to_radians(),
            el_deg.to_radians(),
        )?;
        assert_eq!(basis.len(), 36);
        assert!(approx_eq(basis[0], 1.0, 1e-12));
        for l in 0..=5usize {
            let start = l * l;
            let end = start + 2 * l + 1;
            let mut sum_sq = 0.0;
            for &val in &basis[start..end] {
                sum_sq += val * val;
            }
            assert!(
                approx_eq(sum_sq, 1.0, 1e-10),
                "球谐加和定理偏差过大：l={l}, az={az_deg}, el={el_deg}, sum_sq={sum_sq}"
            );
        }
    }
    Ok(())
}

#[test]
fn test_rotation_matrix_orthogonality_and_equivariance() -> Result<(), HoaSpecError> {
    let angles = EulerAnglesDeg::new(37.5, -22.0, 14.25)?;
    let rot_zyx = HoaRotationMatrix::from_euler_deg(
        AmbisonicOrder::Fifth,
        angles,
        EulerRotationSequence::Zyx,
    )?;
    assert!(
        rot_zyx.max_orthogonality_error() < 1e-10,
        "ZYX 旋转矩阵正交误差过高：{}",
        rot_zyx.max_orthogonality_error()
    );
    assert!(approx_eq(
        rot_zyx.block_entry(0, 0, 0).unwrap_or(0.0),
        1.0,
        1e-12
    ));

    let full = rot_zyx.to_full_matrix();
    assert_eq!(full.len(), 36);
    assert_eq!(full[0].len(), 36);

    let rot_xyz = HoaRotationMatrix::from_euler_rad(
        AmbisonicOrder::Third,
        EulerAnglesRad::new(0.4, -0.3, 0.25)?,
        EulerRotationSequence::Xyz,
    )?;
    assert!(rot_xyz.max_orthogonality_error() < 1e-10);

    let src_az = 25.0_f64.to_radians();
    let src_el = 18.0_f64.to_radians();
    let src_sh = evaluate_sh_basis_sn3d(AmbisonicOrder::Fifth, src_az, src_el)?;
    let rotated = rot_zyx.multiply_vec(&src_sh)?;
    let restored = rot_zyx.transpose().multiply_vec(&rotated)?;
    for (a, b) in src_sh.iter().zip(restored.iter()) {
        assert!(approx_eq(*a, *b, 1e-9));
    }

    let yaw_only = EulerAnglesDeg::new(90.0, 0.0, 0.0)?;
    let rot_yaw = HoaRotationMatrix::from_euler_deg(
        AmbisonicOrder::Fourth,
        yaw_only,
        EulerRotationSequence::Zyx,
    )?;
    let front_sh = evaluate_sh_basis_sn3d(AmbisonicOrder::Fourth, 0.0, 0.0)?;
    let left_sh = evaluate_sh_basis_sn3d(AmbisonicOrder::Fourth, pi_constant() / 2.0, 0.0)?;
    let rotated_front = rot_yaw.multiply_vec(&front_sh)?;
    for (a, b) in rotated_front.iter().zip(left_sh.iter()) {
        assert!(approx_eq(*a, *b, 1e-9));
    }

    assert!(matches!(
        rot_yaw.multiply_vec(&[1.0, 0.0]),
        Err(HoaSpecError::InvalidSignalLength {
            expected: 25,
            actual: 2
        })
    ));
    Ok(())
}

#[test]
fn test_max_re_and_in_phase_weightings() {
    for ord_u8 in 1..=5u8 {
        let order = match AmbisonicOrder::from_u8(ord_u8) {
            Ok(v) => v,
            Err(_) => {
                assert!(ord_u8 >= 1);
                return;
            }
        };

        let basic = compute_weighting_gains(order, DecoderWeighting::Basic);
        assert_eq!(basic.len(), usize::from(ord_u8) + 1);
        for &g in &basic {
            assert!(approx_eq(g, 1.0, 1e-12));
        }

        let max_re = compute_weighting_gains(order, DecoderWeighting::MaxRe);
        assert!(approx_eq(max_re[0], 1.0, 1e-12));
        for i in 1..max_re.len() {
            assert!(max_re[i] > 0.0);
            assert!(max_re[i] <= max_re[i - 1] + 1e-12);
        }

        let in_phase = compute_weighting_gains(order, DecoderWeighting::InPhase);
        assert!(approx_eq(in_phase[0], 1.0, 1e-12));
        for i in 1..in_phase.len() {
            assert!(in_phase[i] > 0.0);
            assert!(in_phase[i] < in_phase[i - 1]);
        }

        let expanded = expand_channel_weights(order, DecoderWeighting::MaxRe);
        assert_eq!(expanded.len(), order.channel_count());
        assert!(approx_eq(expanded[0], 1.0, 1e-12));
    }
}

#[test]
fn test_allrad_decoder_validation_and_errors() -> Result<(), HoaSpecError> {
    let oct = build_regular_octahedron_layout()?;
    assert_eq!(oct.len(), 6);
    assert!(!oct.is_empty());
    assert_eq!(oct.index_of("front"), Some(0));

    let decoder_1st = AllRadDecoderSpec::build_mode_matching(
        AmbisonicOrder::First,
        DecoderWeighting::MaxRe,
        oct.clone(),
    )?;
    let grid = generate_virtual_sphere_directions(8, 3);
    let report_1st = decoder_1st.validate_on_grid(&grid, 0.25, 0.4, 25.0)?;
    assert!(
        report_1st.is_valid,
        "一阶八面体 AllRAD 解码校验未通过：{report_1st:?}"
    );
    assert_eq!(report_1st.speaker_count, 6);
    assert_eq!(report_1st.channel_count, 4);
    assert_eq!(report_1st.active_acn_count, 4);

    let dense = build_dense_sphere_layout(12, 5)?;
    let decoder_3rd = AllRadDecoderSpec::build_mode_matching(
        AmbisonicOrder::Third,
        DecoderWeighting::InPhase,
        dense,
    )?;
    let report_3rd = decoder_3rd.validate_on_grid(&grid, 0.45, 0.45, 25.0)?;
    assert!(
        report_3rd.is_valid,
        "三阶球面 AllRAD 解码校验未通过：{report_3rd:?}"
    );

    let ev = decoder_3rd.evaluate_energy_vector(30.0, 15.0)?;
    assert!(ev.magnitude > 0.45 && ev.magnitude <= 1.01);
    assert!(ev.velocity_magnitude >= 0.0);
    assert!(ev.angular_error_deg < 20.0);
    assert!(angle_diff_deg(179.0, -179.0) <= 2.1);

    let raw_ok = AllRadDecoderSpec::from_raw_matrix(
        AmbisonicOrder::First,
        DecoderWeighting::Basic,
        oct.clone(),
        decoder_1st.matrix.clone(),
    )?;
    assert_eq!(raw_ok.active_acn_set.len(), 4);

    assert!(matches!(
        AllRadDecoderSpec::build_mode_matching(
            AmbisonicOrder::Second,
            DecoderWeighting::Basic,
            oct.clone(),
        ),
        Err(HoaSpecError::InsufficientSpeakers {
            required: 9,
            actual: 6
        })
    ));

    assert!(matches!(
        AllRadDecoderSpec::from_raw_matrix(
            AmbisonicOrder::First,
            DecoderWeighting::Basic,
            oct,
            vec![vec![0.0; 3]; 6],
        ),
        Err(HoaSpecError::MatrixDimensionMismatch { .. })
    ));

    assert!(matches!(
        decoder_1st.validate_on_grid(&[], 0.2, 0.4, 20.0),
        Err(HoaSpecError::EmptyVirtualGrid)
    ));
    Ok(())
}

#[test]
fn test_error_messages_are_chinese_and_input_validation() -> Result<(), HoaSpecError> {
    let err_empty_id = SpeakerNode::new("   ", 0.0, 0.0);
    assert!(matches!(
        err_empty_id,
        Err(HoaSpecError::InvalidSpeakerId { .. })
    ));

    let dup_layout = SpeakerLayout::from_speakers(vec![
        SpeakerNode::new("dup", 0.0, 0.0)?,
        SpeakerNode::new("dup", 90.0, 0.0)?,
    ]);
    assert!(matches!(
        dup_layout,
        Err(HoaSpecError::DuplicateSpeakerId { .. })
    ));

    assert!(matches!(
        EulerAnglesDeg::new(f64::NAN, 0.0, 0.0),
        Err(HoaSpecError::NonFiniteValue { .. })
    ));

    let err_text = HoaSpecError::InvalidOrder { order: 7 }.to_string();
    assert!(err_text.contains("阶数"));
    assert!(err_text.contains('7'));
    Ok(())
}
