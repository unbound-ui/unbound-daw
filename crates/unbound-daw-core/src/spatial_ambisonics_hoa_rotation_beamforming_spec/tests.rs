use super::*;

fn l2_norm(values: &[f64]) -> f64 {
    values.iter().map(|v| v * v).sum::<f64>().sqrt()
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn test_acn_bidirectional_mapping_orders_1_to_5() -> Result<(), HoaSpecError> {
    let required_counts = [4usize, 9, 16, 25, 36];
    for (order, &required_ch) in HoaOrder::all_orders().iter().zip(required_counts.iter()) {
        assert_eq!(order.channel_count(), required_ch);
        assert_eq!(HoaOrder::from_usize(order.as_usize())?, *order);
        let mut acn_cursor = 0usize;
        for l in 0..=order.as_usize() {
            for m in -(l as isize)..=(l as isize) {
                let acn = acn_from_degree_order(l, m, *order)?;
                assert_eq!(acn, acn_cursor);
                let back = degree_order_from_acn(acn, *order)?;
                assert_eq!(back.degree, l);
                assert_eq!(back.order_m, m);
                assert_eq!(back.acn, acn);
                acn_cursor += 1;
            }
        }
        assert_eq!(acn_cursor, required_ch);
    }
    Ok(())
}

#[test]
fn test_sn3d_n3d_fuma_conversion_and_reordering() -> Result<(), HoaSpecError> {
    let dir = SphericalDirection::from_degrees(37.0, 22.0)?;
    let sn3d = evaluate_spherical_harmonics(HoaOrder::Order1, dir, NormalizationConvention::Sn3d)?;
    let n3d = evaluate_spherical_harmonics(HoaOrder::Order1, dir, NormalizationConvention::N3d)?;
    let fuma_acn =
        evaluate_spherical_harmonics(HoaOrder::Order1, dir, NormalizationConvention::FuMa)?;

    let converted_to_n3d = convert_channel_format(
        HoaOrder::Order1,
        ChannelOrdering::Acn,
        NormalizationConvention::Sn3d,
        ChannelOrdering::Acn,
        NormalizationConvention::N3d,
        &sn3d,
    )?;
    for (a, b) in converted_to_n3d.iter().zip(n3d.iter()) {
        assert!((a - b).abs() < 1.0e-12);
    }

    let roundtrip_sn3d = convert_channel_format(
        HoaOrder::Order1,
        ChannelOrdering::Acn,
        NormalizationConvention::N3d,
        ChannelOrdering::Acn,
        NormalizationConvention::Sn3d,
        &converted_to_n3d,
    )?;
    for (a, b) in roundtrip_sn3d.iter().zip(sn3d.iter()) {
        assert!((a - b).abs() < 1.0e-12);
    }

    let fuma_frame = convert_channel_format(
        HoaOrder::Order1,
        ChannelOrdering::Acn,
        NormalizationConvention::Sn3d,
        ChannelOrdering::FuMa,
        NormalizationConvention::FuMa,
        &sn3d,
    )?;
    assert!((fuma_frame[0] - fuma_acn[0]).abs() < 1.0e-12);
    assert!((fuma_frame[1] - sn3d[3]).abs() < 1.0e-12);
    assert!((fuma_frame[2] - sn3d[1]).abs() < 1.0e-12);
    assert!((fuma_frame[3] - sn3d[2]).abs() < 1.0e-12);

    let back_from_fuma = convert_channel_format(
        HoaOrder::Order1,
        ChannelOrdering::FuMa,
        NormalizationConvention::FuMa,
        ChannelOrdering::Acn,
        NormalizationConvention::Sn3d,
        &fuma_frame,
    )?;
    for (a, b) in back_from_fuma.iter().zip(sn3d.iter()) {
        assert!((a - b).abs() < 1.0e-12);
    }

    let perm = [0, 3, 1, 2];
    let reordered = reorder_channels(HoaOrder::Order1, &sn3d, &perm)?;
    assert!((reordered[1] - sn3d[3]).abs() < 1.0e-12);
    assert!((reordered[2] - sn3d[1]).abs() < 1.0e-12);
    assert!((reordered[3] - sn3d[2]).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_rotation_orthogonality_energy_conservation_and_sh_equivariance() -> Result<(), HoaSpecError>
{
    let ypr = EulerAnglesYpr::from_degrees(42.5, -18.0, 27.3)?;
    let rot3 = ypr.to_rotation_matrix();
    let dir = SphericalDirection::from_degrees(-65.0, 31.0)?;
    let rotated_vec = rot3.apply_vec(dir.to_cartesian());
    let rotated_dir = SphericalDirection::from_cartesian(rotated_vec)?;

    for order in HoaOrder::all_orders() {
        let hoa_rot = HoaRotationMatrix::from_ypr(order, ypr)?;
        assert!(hoa_rot.max_block_orthogonality_error() < 1.0e-11);

        let sh_orig = evaluate_spherical_harmonics(order, dir, NormalizationConvention::Sn3d)?;
        let sh_required =
            evaluate_spherical_harmonics(order, rotated_dir, NormalizationConvention::Sn3d)?;
        let sh_rotated = hoa_rot.apply(&sh_orig)?;

        let norm_orig = l2_norm(&sh_orig);
        let norm_rot = l2_norm(&sh_rotated);
        assert!((norm_orig - norm_rot).abs() < 1.0e-11);

        for (actual, required) in sh_rotated.iter().zip(sh_required.iter()) {
            assert!((actual - required).abs() < 1.0e-10);
        }
    }

    let zyz = EulerAnglesZyz::from_radians(0.7, 1.1, -0.4)?;
    let hoa_zyz = HoaRotationMatrix::from_zyz(HoaOrder::Order4, zyz)?;
    assert!(hoa_zyz.max_block_orthogonality_error() < 1.0e-11);
    Ok(())
}

#[test]
fn test_smooth_rotation_interpolation_and_cache() -> Result<(), HoaSpecError> {
    let start = RotationMatrix3x3::identity();
    let end = EulerAnglesYpr::from_degrees(90.0, 15.0, -10.0)?.to_rotation_matrix();
    let order = HoaOrder::Order3;
    let dir = SphericalDirection::from_degrees(12.0, -8.0)?;
    let frame = evaluate_spherical_harmonics(order, dir, NormalizationConvention::Sn3d)?;
    let frames = vec![frame.clone(); 8];

    let rotated_block = apply_smooth_rotation_block(order, start, end, &frames)?;
    assert_eq!(rotated_block.len(), 8);
    let orig_norm = l2_norm(&frame);
    for out_frame in &rotated_block {
        assert!((l2_norm(out_frame) - orig_norm).abs() < 1.0e-10);
    }

    let mut cache = RotationMatrixCache::new(order, 4)?;
    let _first = cache.get_or_compute(start)?;
    let _second = cache.get_or_compute(start)?;
    let _third = cache.get_or_compute(end)?;
    let stats = cache.stats();
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.misses, 2);
    assert_eq!(stats.entries, 2);
    assert_eq!(stats.capacity, 4);
    let worst_err = cache.verify_all_cached_orthogonality(1.0e-9)?;
    assert!(worst_err < 1.0e-10);
    Ok(())
}

#[test]
fn test_beamforming_patterns_peak_and_directivity_index() -> Result<(), HoaSpecError> {
    let order = HoaOrder::Order3;
    let steering = SphericalDirection::from_degrees(45.0, 15.0)?;
    let plane_wave_on_axis =
        evaluate_spherical_harmonics(order, steering, NormalizationConvention::Sn3d)?;
    let off_axis_dir = SphericalDirection::from_degrees(-135.0, -15.0)?;
    let plane_wave_back =
        evaluate_spherical_harmonics(order, off_axis_dir, NormalizationConvention::Sn3d)?;

    let patterns = [
        BeamPatternKind::HypercardioidMaxDi,
        BeamPatternKind::MaxRe,
        BeamPatternKind::InPhaseCardioid,
        BeamPatternKind::CustomAxisymmetric(vec![1.0, 2.0, 2.0, 1.0]),
    ];

    for pattern in &patterns {
        let bf = BeamformerVector::build(order, steering, pattern, NormalizationConvention::Sn3d)?;
        let on_axis_out = bf.apply(&plane_wave_on_axis)?;
        assert!((on_axis_out - 1.0).abs() < 1.0e-10);
        assert!((bf.response_at_angle(0.0) - 1.0).abs() < 1.0e-10);
        let back_out = bf.apply(&plane_wave_back)?;
        assert!(back_out.abs() < 0.5);

        let metrics = evaluate_beam_metrics(order, pattern)?;
        assert!(metrics.directivity_factor > 1.0);
        assert!(metrics.directivity_index_db > 0.0);
        assert!(metrics.sidelobe_suppression_db > 0.0);
        assert!(metrics.front_to_back_db > 0.0);
        assert!(metrics.half_power_beamwidth_deg > 0.0 && metrics.half_power_beamwidth_deg < 180.0);
    }

    let max_di_metrics = evaluate_beam_metrics(order, &BeamPatternKind::HypercardioidMaxDi)?;
    let required_q = order.channel_count() as f64;
    assert!((max_di_metrics.directivity_factor - required_q).abs() < 1.0e-9);
    assert!((max_di_metrics.directivity_index_db - 10.0 * required_q.log10()).abs() < 1.0e-9);

    let max_re_root = legendre_largest_root(order.as_usize() + 1);
    let approx_root = max_re_approx_root(order);
    assert!((max_re_root - approx_root).abs() < 0.03);

    let n3d_bf = BeamformerVector::build(
        order,
        steering,
        &BeamPatternKind::MaxRe,
        NormalizationConvention::N3d,
    )?;
    let plane_wave_n3d =
        evaluate_spherical_harmonics(order, steering, NormalizationConvention::N3d)?;
    assert!((n3d_bf.apply(&plane_wave_n3d)? - 1.0).abs() < 1.0e-10);

    let stereo_array = MultiBeamArrayMatrix::virtual_stereo_pair(
        order,
        45.0,
        BeamPatternKind::MaxRe,
        NormalizationConvention::Sn3d,
    )?;
    let stereo_out = stereo_array.apply(&plane_wave_on_axis)?;
    assert_eq!(stereo_out.len(), 2);
    assert!(stereo_out[0] > stereo_out[1]);
    Ok(())
}

#[test]
fn test_allrad_and_pseudoinverse_decoders_and_energy_audit() -> Result<(), HoaSpecError> {
    let ico_speakers = build_standard_speaker_layout(StandardSpeakerPreset::IcosahedronTDesign)?;
    assert_eq!(ico_speakers.len(), 12);

    let pinv_ico = HoaDecoderMatrix::build(
        HoaOrder::Order2,
        ico_speakers.clone(),
        DecoderAlgorithm::PseudoinverseMaxRe,
        None,
    )?;
    let allrad_ico = HoaDecoderMatrix::build(
        HoaOrder::Order2,
        ico_speakers,
        DecoderAlgorithm::AllRadMaxRe,
        None,
    )?;

    let mut sphere_probes = Vec::new();
    for az_step in 0..8 {
        for el_deg in [-45.0, 0.0, 45.0] {
            sphere_probes.push(SphericalDirection::from_degrees(
                -180.0 + (az_step as f64) * 45.0,
                el_deg,
            )?);
        }
    }

    let pinv_report = audit_decoder(&pinv_ico, &sphere_probes, 1.5)?;
    assert!(pinv_report.energy_conservation_passed);
    assert!(pinv_report.mean_re_length > 0.70);
    assert!(pinv_report.mean_direction_error_deg < 3.0);

    let allrad_report = audit_decoder(&allrad_ico, &sphere_probes, 3.0)?;
    assert!(allrad_report.energy_conservation_passed);
    assert!(allrad_report.mean_re_length > 0.65);
    assert!(allrad_report.mean_direction_error_deg < 8.0);

    let stereo = build_standard_speaker_layout(StandardSpeakerPreset::Stereo)?;
    let surround51 = build_standard_speaker_layout(StandardSpeakerPreset::Surround51)?;
    let atmos714 = build_standard_speaker_layout(StandardSpeakerPreset::Atmos714)?;
    assert_eq!(stereo.len(), 2);
    assert_eq!(surround51.len(), 5);
    assert_eq!(atmos714.len(), 11);

    let dec_51 = HoaDecoderMatrix::build(
        HoaOrder::Order3,
        surround51,
        DecoderAlgorithm::PseudoinverseMaxRe,
        Some(1.0e-3),
    )?;
    let dec_714 = HoaDecoderMatrix::build(
        HoaOrder::Order3,
        atmos714,
        DecoderAlgorithm::AllRadMaxRe,
        None,
    )?;
    let front_sh = evaluate_spherical_harmonics(
        HoaOrder::Order3,
        SphericalDirection::from_degrees(0.0, 0.0)?,
        NormalizationConvention::Sn3d,
    )?;
    assert_eq!(dec_51.decode_frame(&front_sh)?.len(), 5);
    assert_eq!(dec_714.decode_frame(&front_sh)?.len(), 11);
    Ok(())
}

#[test]
fn test_all_error_variants_and_simplified_chinese_messages() {
    let bad_mat_non_ortho =
        RotationMatrix3x3::from_rows([[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    let bad_mat_reflection =
        RotationMatrix3x3::from_rows([[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    let errors: Vec<HoaSpecError> = vec![
        HoaOrder::from_usize(0).err(),
        HoaOrder::from_usize(6).err(),
        acn_from_degree_order(4, 0, HoaOrder::Order2).err(),
        acn_from_degree_order(2, 3, HoaOrder::Order2).err(),
        degree_order_from_acn(9, HoaOrder::Order2).err(),
        convert_channel_format(
            HoaOrder::Order1,
            ChannelOrdering::Acn,
            NormalizationConvention::Sn3d,
            ChannelOrdering::Acn,
            NormalizationConvention::N3d,
            &[1.0, 0.0],
        )
        .err(),
        normalization_conversion_gains(
            HoaOrder::Order2,
            NormalizationConvention::FuMa,
            NormalizationConvention::Sn3d,
        )
        .err(),
        validate_channel_reordering(HoaOrder::Order1, &[0, 1, 1, 2]).err(),
        EulerAnglesYpr::from_radians(f64::NAN, 0.0, 0.0).err(),
        bad_mat_non_ortho.err(),
        bad_mat_reflection.err(),
        build_smooth_rotation_trajectory(
            HoaOrder::Order1,
            RotationMatrix3x3::identity(),
            RotationMatrix3x3::identity(),
            0,
        )
        .err(),
        RotationMatrixCache::new(HoaOrder::Order1, 0).err(),
        beam_order_weights(
            HoaOrder::Order2,
            &BeamPatternKind::CustomAxisymmetric(vec![1.0]),
        )
        .err(),
        MultiBeamArrayMatrix::build(HoaOrder::Order1, NormalizationConvention::Sn3d, &[]).err(),
        HoaDecoderMatrix::build(
            HoaOrder::Order1,
            Vec::new(),
            DecoderAlgorithm::AllRadMaxRe,
            None,
        )
        .err(),
        HoaDecoderMatrix::build(
            HoaOrder::Order1,
            vec![
                SpeakerPosition {
                    label: "A".to_string(),
                    direction: SphericalDirection {
                        azimuth_rad: 0.0,
                        elevation_rad: 0.0,
                    },
                },
                SpeakerPosition {
                    label: "B".to_string(),
                    direction: SphericalDirection {
                        azimuth_rad: 0.0,
                        elevation_rad: 0.0,
                    },
                },
            ],
            DecoderAlgorithm::AllRadMaxRe,
            None,
        )
        .err(),
        HoaDecoderMatrix::build(
            HoaOrder::Order1,
            vec![SpeakerPosition {
                label: "A".to_string(),
                direction: SphericalDirection {
                    azimuth_rad: 0.0,
                    elevation_rad: 0.0,
                },
            }],
            DecoderAlgorithm::PseudoinverseMaxRe,
            Some(-1.0),
        )
        .err(),
        Some(HoaSpecError::SingularLinearSystem),
        Some(HoaSpecError::FrameLengthMismatch {
            required: 4,
            actual: 3,
        }),
    ]
    .into_iter()
    .flatten()
    .collect();

    assert_eq!(errors.len(), 20);
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(contains_cjk(&msg));
    }
}
