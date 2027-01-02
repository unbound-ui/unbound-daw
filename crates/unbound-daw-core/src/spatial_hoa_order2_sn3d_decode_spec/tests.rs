use super::{
    Hoa2ChannelSpec, Hoa2DecodeConfig, Hoa2DecodeSpecError, NormalizationConvention,
    SpeakerLayoutEntry, compute_pseudoinverse_decode, convert_n3d_to_sn3d, convert_sn3d_to_n3d,
    eval_hoa2_n3d_basis, eval_hoa2_sn3d_basis, sanitize_f64, sn3d_factor, sn3d_to_n3d_ratio,
    spherical_to_unit_cartesian, validate_decode_matrix, validate_sn3d_channel_gains,
    validate_speaker_layout, verify_addition_theorem,
};

fn icosahedron_12_layout() -> Vec<SpeakerLayoutEntry> {
    let phi = (1.0_f64 + 5.0_f64.sqrt()) * 0.5;
    let raw_vertices = [
        [0.0, 1.0, phi],
        [0.0, -1.0, phi],
        [0.0, 1.0, -phi],
        [0.0, -1.0, -phi],
        [1.0, phi, 0.0],
        [-1.0, phi, 0.0],
        [1.0, -phi, 0.0],
        [-1.0, -phi, 0.0],
        [phi, 0.0, 1.0],
        [-phi, 0.0, 1.0],
        [phi, 0.0, -1.0],
        [-phi, 0.0, -1.0],
    ];
    let mut layout = Vec::with_capacity(raw_vertices.len());
    for (idx, v) in raw_vertices.iter().enumerate() {
        let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let x = v[0] / norm;
        let y = v[1] / norm;
        let z = v[2] / norm;
        let az_deg = y.atan2(x).to_degrees();
        let el_deg = z.asin().to_degrees();
        layout.push(SpeakerLayoutEntry::new(
            (idx + 1) as u32,
            format!("SPK-{}", idx + 1),
            az_deg,
            el_deg,
            1.0,
        ));
    }
    layout
}

fn horizontal_only_layout() -> Vec<SpeakerLayoutEntry> {
    let mut layout = Vec::with_capacity(12);
    for idx in 0..12 {
        let az = (idx as f64) * 30.0 - 180.0;
        layout.push(SpeakerLayoutEntry::new(
            (idx + 1) as u32,
            format!("H-{}", idx + 1),
            az,
            0.0,
            1.0,
        ));
    }
    layout
}

#[test]
fn hoa2_acn_order_degree_mapping_is_bijective() {
    let specs = Hoa2ChannelSpec::all();
    assert_eq!(specs.len(), 9);
    assert_eq!(Hoa2ChannelSpec::channel_count(), 9);
    assert_eq!(Hoa2ChannelSpec::max_order(), 2);
    for spec in specs {
        let looked_up = Hoa2ChannelSpec::from_acn(spec.acn);
        assert_eq!(looked_up, Ok(spec));
        let computed = Hoa2ChannelSpec::acn_from_order_degree(spec.order, spec.degree);
        assert_eq!(computed, Ok(spec.acn));
    }
    assert_eq!(
        Hoa2ChannelSpec::from_acn(9),
        Err(Hoa2DecodeSpecError::InvalidAcnIndex { acn: 9 })
    );
    assert_eq!(
        Hoa2ChannelSpec::acn_from_order_degree(3, 0),
        Err(Hoa2DecodeSpecError::InvalidOrderDegree {
            order: 3,
            degree: 0
        })
    );
    assert_eq!(
        Hoa2ChannelSpec::acn_from_order_degree(1, 2),
        Err(Hoa2DecodeSpecError::InvalidOrderDegree {
            order: 1,
            degree: 2
        })
    );
}

#[test]
fn sn3d_and_n3d_conversion_round_trips() {
    let dir_res = spherical_to_unit_cartesian(0.7, 0.35);
    assert!(dir_res.is_ok());
    let Ok(dir) = dir_res else {
        return;
    };
    let sn3d_res = eval_hoa2_sn3d_basis(dir);
    assert!(sn3d_res.is_ok());
    let Ok(sn3d) = sn3d_res else {
        return;
    };
    let n3d_direct_res = eval_hoa2_n3d_basis(dir);
    assert!(n3d_direct_res.is_ok());
    let Ok(n3d_direct) = n3d_direct_res else {
        return;
    };
    let n3d = convert_sn3d_to_n3d(&sn3d);
    let back = convert_n3d_to_sn3d(&n3d);
    for i in 0..9 {
        assert!((n3d[i] - n3d_direct[i]).abs() < 1e-12);
        assert!((back[i] - sn3d[i]).abs() < 1e-12);
    }
    assert!((sn3d_to_n3d_ratio(0) - 1.0).abs() < 1e-12);
    assert!((sn3d_to_n3d_ratio(1) - 3.0_f64.sqrt()).abs() < 1e-12);
    assert!((sn3d_to_n3d_ratio(2) - 5.0_f64.sqrt()).abs() < 1e-12);
}

#[test]
fn sn3d_addition_theorem_holds_across_directions() {
    let angles = [
        (0.0_f64, 0.0_f64),
        (90.0, 0.0),
        (-45.0, 35.264),
        (132.5, -28.0),
        (0.0, 90.0),
        (0.0, -90.0),
    ];
    for (az_deg, el_deg) in angles {
        let dir_res = spherical_to_unit_cartesian(az_deg.to_radians(), el_deg.to_radians());
        assert!(dir_res.is_ok());
        let Ok(dir) = dir_res else {
            return;
        };
        let energy_res = verify_addition_theorem(dir, 1e-9);
        assert!(energy_res.is_ok());
        let Ok(energies) = energy_res else {
            return;
        };
        for energy in energies {
            assert!((energy - 1.0).abs() < 1e-9);
        }
    }
}

#[test]
fn validate_sn3d_channel_gains_accepts_exact_and_rejects_drift() {
    let specs = Hoa2ChannelSpec::all();
    let mut gains = [0.0; 9];
    for (idx, spec) in specs.iter().enumerate() {
        gains[idx] = sn3d_factor(spec.order, spec.degree);
        assert!(
            (spec.expected_n3d_factor() - gains[idx] * sn3d_to_n3d_ratio(spec.order)).abs() < 1e-12
        );
    }
    assert_eq!(validate_sn3d_channel_gains(&gains, 1e-9), Ok(()));
    gains[6] += 0.01;
    assert_eq!(
        validate_sn3d_channel_gains(&gains, 1e-6),
        Err(Hoa2DecodeSpecError::NormalizationErrorExceeded { acn: 6 })
    );
    gains[6] = f64::NAN;
    assert_eq!(
        validate_sn3d_channel_gains(&gains, 1e-6),
        Err(Hoa2DecodeSpecError::NonFiniteInput {
            field: "通道增益"
        })
    );
}

#[test]
fn icosahedron_12_pseudoinverse_decode_is_exact_and_well_conditioned() {
    let layout = icosahedron_12_layout();
    let config = Hoa2DecodeConfig::default();
    let ids_res = validate_speaker_layout(&layout, &config);
    assert!(ids_res.is_ok());
    let report_res = compute_pseudoinverse_decode(&layout, &config);
    assert!(report_res.is_ok());
    let Ok(report) = report_res else {
        return;
    };
    assert!(report.valid);
    assert_eq!(report.speaker_count, 12);
    assert_eq!(report.channel_count, 9);
    assert_eq!(report.rank, 9);
    assert!((report.condition_number - 5.0_f64.sqrt()).abs() < 1e-6);
    assert!(report.reconstruction_max_error < 1e-9);
    assert!(report.reconstruction_frobenius_error < 1e-9);
    for order_diag in report.order_energy_diag {
        assert!((order_diag - 1.0).abs() < 1e-9);
    }
    assert_eq!(report.speaker_energy_by_id.len(), 12);

    let recheck = validate_decode_matrix(&layout, &report.decode_matrix, &config);
    assert!(recheck.is_ok());
    let Ok(rechecked) = recheck else {
        return;
    };
    assert!(rechecked.valid);
    assert!(rechecked.reconstruction_max_error < 1e-9);
}

#[test]
fn horizontal_only_layout_is_rejected_as_rank_deficient() {
    let layout = horizontal_only_layout();
    let config = Hoa2DecodeConfig::default();
    let res = compute_pseudoinverse_decode(&layout, &config);
    assert_eq!(
        res,
        Err(Hoa2DecodeSpecError::RankDeficientLayout {
            rank: 5,
            required: 9
        })
    );
}

#[test]
fn regularized_decode_succeeds_for_rank_deficient_layout() {
    let layout = horizontal_only_layout();
    let config = Hoa2DecodeConfig {
        regularization_lambda: 0.05,
        ..Hoa2DecodeConfig::default()
    };
    let res = compute_pseudoinverse_decode(&layout, &config);
    assert!(res.is_ok());
    let Ok(report) = res else {
        return;
    };
    assert_eq!(report.rank, 5);
    assert!(!report.valid);
}

#[test]
fn layout_validation_rejects_duplicates_invalid_weights_and_out_of_range_counts() {
    let config = Hoa2DecodeConfig::default();
    let mut dup = icosahedron_12_layout();
    dup[1].speaker_id = dup[0].speaker_id;
    assert_eq!(
        validate_speaker_layout(&dup, &config),
        Err(Hoa2DecodeSpecError::DuplicateSpeakerId { speaker_id: 1 })
    );

    let mut bad_weight = icosahedron_12_layout();
    bad_weight[0].weight = 0.0;
    assert_eq!(
        validate_speaker_layout(&bad_weight, &config),
        Err(Hoa2DecodeSpecError::InvalidSpeakerWeight { speaker_id: 1 })
    );

    let short = icosahedron_12_layout()[..8].to_vec();
    assert_eq!(
        validate_speaker_layout(&short, &config),
        Err(Hoa2DecodeSpecError::SpeakerCountOutOfRange {
            count: 8,
            min: 9,
            max: 16
        })
    );
}

#[test]
fn sanitize_and_error_messages_are_chinese() {
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_f64(1e-25), 0.0);
    assert_eq!(sanitize_f64(-0.0), 0.0);
    assert_eq!(sanitize_f64(0.5), 0.5);

    let err = Hoa2DecodeSpecError::RankDeficientLayout {
        rank: 5,
        required: 9,
    };
    assert!(err.message_zh().contains("秩不足"));
    assert_eq!(err.to_string(), err.message_zh());

    let _conv = NormalizationConvention::Sn3d;
    let _conv_n3d = NormalizationConvention::N3d;
    let _conv_fuma = NormalizationConvention::Fuma;
}
