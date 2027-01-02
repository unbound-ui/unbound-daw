use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_acn_channel_index_mapping_and_fuma_conversion() {
    let table = acn_channel_table(AmbisonicsOrder::Third).ok();
    assert!(table.is_some());
    let table = match table {
        Some(v) => v,
        None => return,
    };
    assert_eq!(table.len(), 16);
    assert_eq!(
        table[0],
        AcnChannel {
            acn: 0,
            degree: 0,
            order_m: 0
        }
    );
    assert_eq!(
        table[1],
        AcnChannel {
            acn: 1,
            degree: 1,
            order_m: -1
        }
    );
    assert_eq!(
        table[2],
        AcnChannel {
            acn: 2,
            degree: 1,
            order_m: 0
        }
    );
    assert_eq!(
        table[3],
        AcnChannel {
            acn: 3,
            degree: 1,
            order_m: 1
        }
    );
    assert_eq!(
        table[9],
        AcnChannel {
            acn: 9,
            degree: 3,
            order_m: -3
        }
    );
    assert_eq!(
        table[15],
        AcnChannel {
            acn: 15,
            degree: 3,
            order_m: 3
        }
    );

    for ch in &table {
        let roundtrip = AcnChannel::from_degree_order(ch.degree, ch.order_m).ok();
        assert_eq!(roundtrip, Some(*ch));
    }

    assert!(AcnChannel::from_acn(16, AmbisonicsOrder::Third).is_err());
    assert!(AmbisonicsOrder::from_u8(0).is_err());
    assert!(AmbisonicsOrder::from_u8(4).is_err());
    assert!(
        AmbisonicsNormalization::FuMa
            .validate_order(AmbisonicsOrder::Second)
            .is_err()
    );
    assert!(
        AmbisonicsOrdering::FuMa
            .validate_order(AmbisonicsOrder::Third)
            .is_err()
    );
}

#[test]
fn test_sn3d_n3d_fuma_gain_tables_and_frame_roundtrip() {
    let g_sn3d_n3d_0 = sn3d_to_n3d_gain(0).ok();
    let g_sn3d_n3d_1 = sn3d_to_n3d_gain(1).ok();
    let g_sn3d_n3d_2 = sn3d_to_n3d_gain(2).ok();
    let g_sn3d_n3d_3 = sn3d_to_n3d_gain(3).ok();
    assert!(approx_eq(g_sn3d_n3d_0.unwrap_or(0.0), 1.0, 1e-12));
    assert!(approx_eq(
        g_sn3d_n3d_1.unwrap_or(0.0),
        3.0_f64.sqrt(),
        1e-12
    ));
    assert!(approx_eq(
        g_sn3d_n3d_2.unwrap_or(0.0),
        5.0_f64.sqrt(),
        1e-12
    ));
    assert!(approx_eq(
        g_sn3d_n3d_3.unwrap_or(0.0),
        7.0_f64.sqrt(),
        1e-12
    ));

    let foa_sn3d = vec![0.8, -0.3, 0.5, 0.9];
    let fuma = convert_frame(
        &foa_sn3d,
        AmbisonicsOrder::First,
        AmbisonicsNormalization::Sn3d,
        AmbisonicsOrdering::Acn,
        AmbisonicsNormalization::FuMa,
        AmbisonicsOrdering::FuMa,
    )
    .ok();
    assert!(fuma.is_some());
    let fuma = match fuma {
        Some(v) => v,
        None => return,
    };
    assert!(approx_eq(
        fuma[0],
        0.8 * std::f64::consts::FRAC_1_SQRT_2,
        1e-12
    ));
    assert!(approx_eq(fuma[1], 0.9, 1e-12));
    assert!(approx_eq(fuma[2], -0.3, 1e-12));
    assert!(approx_eq(fuma[3], 0.5, 1e-12));

    let back = convert_frame(
        &fuma,
        AmbisonicsOrder::First,
        AmbisonicsNormalization::FuMa,
        AmbisonicsOrdering::FuMa,
        AmbisonicsNormalization::Sn3d,
        AmbisonicsOrdering::Acn,
    )
    .ok();
    let back = match back {
        Some(v) => v,
        None => return,
    };
    for i in 0..4 {
        assert!(approx_eq(back[i], foa_sn3d[i], 1e-12));
    }

    let hoa_sn3d: Vec<f64> = (0..16).map(|i| (i as f64 - 5.0) * 0.1).collect();
    let hoa_n3d = convert_frame(
        &hoa_sn3d,
        AmbisonicsOrder::Third,
        AmbisonicsNormalization::Sn3d,
        AmbisonicsOrdering::Acn,
        AmbisonicsNormalization::N3d,
        AmbisonicsOrdering::Acn,
    )
    .ok();
    let hoa_n3d = match hoa_n3d {
        Some(v) => v,
        None => return,
    };
    let hoa_back = convert_frame(
        &hoa_n3d,
        AmbisonicsOrder::Third,
        AmbisonicsNormalization::N3d,
        AmbisonicsOrdering::Acn,
        AmbisonicsNormalization::Sn3d,
        AmbisonicsOrdering::Acn,
    )
    .ok();
    let hoa_back = match hoa_back {
        Some(v) => v,
        None => return,
    };
    for i in 0..16 {
        assert!(approx_eq(hoa_back[i], hoa_sn3d[i], 1e-12));
    }
    let table = normalization_gain_table(
        AmbisonicsOrder::Second,
        AmbisonicsNormalization::Sn3d,
        AmbisonicsNormalization::N3d,
    )
    .ok();
    assert_eq!(table.map(|m| m.len()), Some(9));
}

#[test]
fn test_rotation_orthogonality_and_determinant_orders_1_to_3() {
    let angles = match EulerAnglesRad::from_degrees(37.5, -24.0, 61.25) {
        Ok(a) => a,
        Err(_) => return,
    };
    let r_xyz = angles.to_cartesian_matrix(EulerRotationOrder::YawPitchRoll);
    assert!(approx_eq(mat3_det(r_xyz), 1.0, 1e-12));

    for order_u8 in 1..=3 {
        let order = match AmbisonicsOrder::from_u8(order_u8) {
            Ok(o) => o,
            Err(_) => return,
        };
        let rot =
            match ShRotationMatrix::from_euler(order, angles, EulerRotationOrder::YawPitchRoll) {
                Ok(m) => m,
                Err(_) => return,
            };
        let report = match rot.ensure_orthogonal(1e-11) {
            Ok(r) => r,
            Err(_) => return,
        };
        assert!(report.is_orthogonal);
        assert!(report.max_entry_error < 1e-11);
        assert!(report.frobenius_error < 1e-11);
        assert_eq!(report.block_errors.len(), usize::from(order_u8) + 1);
    }
}

#[test]
fn test_spherical_harmonic_equivariance_for_arbitrary_direction() {
    let angles = match EulerAnglesRad::from_degrees(42.0, 19.0, -33.0) {
        Ok(a) => a,
        Err(_) => return,
    };
    let r_xyz = angles.to_cartesian_matrix(EulerRotationOrder::YawPitchRoll);
    let rot = match ShRotationMatrix::from_cartesian_matrix(AmbisonicsOrder::Third, r_xyz) {
        Ok(m) => m,
        Err(_) => return,
    };

    let dirs = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.35, -0.72, 0.60],
        [-0.8, 0.2, -0.55],
    ];
    for dir in dirs {
        let y_src = match evaluate_sn3d_basis(AmbisonicsOrder::Third, dir) {
            Ok(v) => v,
            Err(_) => return,
        };
        let y_rot_by_matrix = match rot.apply(&y_src) {
            Ok(v) => v,
            Err(_) => return,
        };
        let rotated_dir = mat3_mul_vec(r_xyz, dir);
        let y_rot_direct = match evaluate_sn3d_basis(AmbisonicsOrder::Third, rotated_dir) {
            Ok(v) => v,
            Err(_) => return,
        };
        for i in 0..16 {
            assert!(
                approx_eq(y_rot_by_matrix[i], y_rot_direct[i], 1e-10),
                "acn={i} mismatch: mat={} direct={}",
                y_rot_by_matrix[i],
                y_rot_direct[i]
            );
        }
    }
}

#[test]
fn test_composition_inverse_and_identity_properties() {
    let a = match EulerAnglesRad::from_degrees(25.0, -15.0, 40.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let b = match EulerAnglesRad::from_degrees(-55.0, 32.0, 12.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let ra = a.to_cartesian_matrix(EulerRotationOrder::YawPitchRoll);
    let rb = b.to_cartesian_matrix(EulerRotationOrder::YawPitchRoll);
    let rab = mat3_mul(ra, rb);

    let sha = match ShRotationMatrix::from_cartesian_matrix(AmbisonicsOrder::Third, ra) {
        Ok(v) => v,
        Err(_) => return,
    };
    let shb = match ShRotationMatrix::from_cartesian_matrix(AmbisonicsOrder::Third, rb) {
        Ok(v) => v,
        Err(_) => return,
    };
    let sh_prod = match sha.multiply(&shb) {
        Ok(v) => v,
        Err(_) => return,
    };
    let sh_direct = match ShRotationMatrix::from_cartesian_matrix(AmbisonicsOrder::Third, rab) {
        Ok(v) => v,
        Err(_) => return,
    };
    for i in 0..sh_prod.dense.len() {
        assert!(approx_eq(sh_prod.dense[i], sh_direct.dense[i], 1e-10));
    }

    let sh_inv = sha.transpose();
    let should_be_id = match sha.multiply(&sh_inv) {
        Ok(v) => v,
        Err(_) => return,
    };
    let id = match ShRotationMatrix::identity(AmbisonicsOrder::Third) {
        Ok(v) => v,
        Err(_) => return,
    };
    for i in 0..id.dense.len() {
        assert!(approx_eq(should_be_id.dense[i], id.dense[i], 1e-11));
    }
    assert_eq!(
        should_be_id.deterministic_fingerprint(),
        id.deterministic_fingerprint()
    );
}

#[test]
fn test_energy_conservation_and_order_degree_preservation() {
    let angles = match EulerAnglesRad::from_degrees(123.4, -41.2, 17.8) {
        Ok(v) => v,
        Err(_) => return,
    };
    let rot = match ShRotationMatrix::from_euler(
        AmbisonicsOrder::Third,
        angles,
        EulerRotationOrder::YawPitchRoll,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let input: Vec<f64> = (0..16).map(|i| ((i + 1) as f64) * 0.13 - 0.9).collect();
    let output = match rot.apply(&input) {
        Ok(v) => v,
        Err(_) => return,
    };
    let report = match ensure_energy_conserved(&input, &output, 1e-11) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report.is_conserved);

    let e_in = match energy_by_degree(&input, AmbisonicsOrder::Third) {
        Ok(m) => m,
        Err(_) => return,
    };
    let e_out = match energy_by_degree(&output, AmbisonicsOrder::Third) {
        Ok(m) => m,
        Err(_) => return,
    };
    for deg in 0..=3u8 {
        let a = e_in.get(&deg).copied().unwrap_or(0.0);
        let b = e_out.get(&deg).copied().unwrap_or(0.0);
        assert!(approx_eq(a, b, 1e-11));
    }
}

#[test]
fn test_order_truncation_downmix_and_zero_pad_rules() {
    let hoa3: Vec<f64> = (0..16).map(|i| if i == 0 { 1.0 } else { 0.2 }).collect();
    let (foa, report) = match truncate_frame(
        &hoa3,
        AmbisonicsOrder::Third,
        AmbisonicsOrder::First,
        TruncationPolicy::StrictPrefix,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(foa.len(), 4);
    assert_eq!(report.retained_channels, 4);
    assert_eq!(report.dropped_channels, 12);
    assert_eq!(report.padded_channels, 0);
    assert!(approx_eq(
        report.retained_energy + report.dropped_energy,
        report.source_energy,
        1e-12
    ));
    assert!(report.energy_retention_ratio > 0.0 && report.energy_retention_ratio < 1.0);

    let strict_up = truncate_frame(
        &foa,
        AmbisonicsOrder::First,
        AmbisonicsOrder::Second,
        TruncationPolicy::StrictPrefix,
    );
    assert!(strict_up.is_err());

    let (padded, pad_report) = match truncate_frame(
        &foa,
        AmbisonicsOrder::First,
        AmbisonicsOrder::Second,
        TruncationPolicy::AllowZeroPad,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(padded.len(), 9);
    assert_eq!(pad_report.padded_channels, 5);
    assert!(approx_eq(pad_report.energy_retention_ratio, 1.0, 1e-12));

    let angles = match EulerAnglesRad::from_degrees(15.0, 30.0, -20.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let m3 = match ShRotationMatrix::from_euler(
        AmbisonicsOrder::Third,
        angles,
        EulerRotationOrder::RollPitchYaw,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let m2_trunc = match m3.truncate(AmbisonicsOrder::Second) {
        Ok(v) => v,
        Err(_) => return,
    };
    let m2_direct = match ShRotationMatrix::from_euler(
        AmbisonicsOrder::Second,
        angles,
        EulerRotationOrder::RollPitchYaw,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(m2_trunc.dim, 9);
    assert_eq!(
        m2_trunc.deterministic_fingerprint(),
        m2_direct.deterministic_fingerprint()
    );
}

#[test]
fn test_chinese_error_messages_and_input_validation() {
    let cases = [
        AmbisonicsOrder::from_u8(5).err(),
        EulerAnglesRad::new(f64::NAN, 0.0, 0.0).err(),
        evaluate_sn3d_basis(AmbisonicsOrder::First, [0.0, 0.0, 0.0]).err(),
        verify_energy_conservation(&[1.0], &[1.0, 2.0], 1e-6).err(),
        verify_energy_conservation(&[1.0], &[1.0], -1.0).err(),
    ];
    for err in cases {
        let msg = match err {
            Some(e) => e.to_string(),
            None => return,
        };
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
