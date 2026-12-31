use super::{
    AMBISONIC_CHANNEL_SPECS, AmbisonicChannelOrdering, AmbisonicDecodeMatrix,
    AmbisonicDecodeWeighting, AmbisonicNormalization, AmbisonicOrder, AmbisonicSpecError,
    DecodeMatrixValidationThresholds, FOA_CHANNEL_COUNT, FUMA_INDEX_TO_ACN, SOA_CHANNEL_COUNT,
    TOA_CHANNEL_COUNT, acn_index, acn_index_to_fuma, acn_to_order_degree, channel_spec_by_acn,
    channel_specs_for_order, convert_signal_normalization, decode_weighting_gain,
    fuma_index_to_acn, fuma_to_sn3d_gain, n3d_to_sn3d_scale, normalization_conversion_gain,
    real_sh_norm_factor, reorder_acn_sn3d_to_fuma, reorder_fuma_to_acn_sn3d, sanitize_f64,
    sn3d_to_fuma_gain, sn3d_to_n3d_scale,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn order_counts_and_labels_are_correct() {
    assert_eq!(AmbisonicOrder::First.channel_count(), FOA_CHANNEL_COUNT);
    assert_eq!(AmbisonicOrder::Second.channel_count(), SOA_CHANNEL_COUNT);
    assert_eq!(AmbisonicOrder::Third.channel_count(), TOA_CHANNEL_COUNT);
    assert_eq!(AmbisonicOrder::from_usize(1), Ok(AmbisonicOrder::First));
    assert_eq!(AmbisonicOrder::from_usize(2), Ok(AmbisonicOrder::Second));
    assert_eq!(AmbisonicOrder::from_usize(3), Ok(AmbisonicOrder::Third));
    assert!(AmbisonicOrder::from_usize(0).is_err());
    assert!(AmbisonicOrder::from_usize(4).is_err());
    for order in AmbisonicOrder::ALL {
        assert!(contains_cjk(order.label_zh()));
        assert_eq!(channel_specs_for_order(order).len(), order.channel_count());
    }
    assert!(contains_cjk(AmbisonicNormalization::Sn3d.label_zh()));
    assert!(contains_cjk(AmbisonicNormalization::N3d.label_zh()));
    assert!(contains_cjk(AmbisonicNormalization::Fuma.label_zh()));
    assert!(contains_cjk(AmbisonicChannelOrdering::Acn.label_zh()));
    assert!(contains_cjk(AmbisonicChannelOrdering::Fuma.label_zh()));
    assert!(contains_cjk(AmbisonicDecodeWeighting::Basic.label_zh()));
    assert!(contains_cjk(AmbisonicDecodeWeighting::MaxRe.label_zh()));
    assert!(contains_cjk(AmbisonicDecodeWeighting::InPhase.label_zh()));
}

#[test]
fn acn_index_roundtrip_all_orders() {
    let mut expected_acn = 0usize;
    for l in 0..=3usize {
        let li = l as isize;
        for m in -li..=li {
            let acn = acn_index(l, m);
            assert_eq!(acn, Ok(expected_acn));
            assert_eq!(acn_to_order_degree(expected_acn), Ok((l, m)));
            let spec = channel_spec_by_acn(expected_acn);
            assert!(spec.is_ok());
            if let Ok(s) = spec {
                assert_eq!(s.acn, expected_acn);
                assert_eq!(s.order_l, l);
                assert_eq!(s.degree_m, m);
            }
            expected_acn += 1;
        }
    }
    assert_eq!(expected_acn, TOA_CHANNEL_COUNT);
    assert!(acn_index(4, 0).is_err());
    assert!(acn_index(1, 2).is_err());
    assert!(acn_index(2, -3).is_err());
    assert!(acn_to_order_degree(16).is_err());
}

#[test]
fn fuma_acn_permutation_is_bijective_for_all_orders() {
    for order in AmbisonicOrder::ALL {
        let count = order.channel_count();
        let mut seen = vec![false; count];
        for fuma_idx in 0..count {
            let m = fuma_index_to_acn(order, fuma_idx);
            assert!(m.is_ok());
            if let Ok(mapping) = m {
                assert_eq!(mapping.acn_index, FUMA_INDEX_TO_ACN[fuma_idx]);
                assert!(mapping.acn_index < count);
                assert!(!seen[mapping.acn_index]);
                seen[mapping.acn_index] = true;
                let rev = acn_index_to_fuma(order, mapping.acn_index);
                assert!(rev.is_ok());
                if let Ok(r) = rev {
                    assert_eq!(r.fuma_index, fuma_idx);
                    assert_eq!(r.fuma_name, mapping.fuma_name);
                    assert!(approx_eq(
                        mapping.fuma_to_sn3d_gain * r.sn3d_to_fuma_gain,
                        1.0,
                        1e-12
                    ));
                }
            }
        }
        assert!(seen.iter().all(|&flag| flag));
    }
    assert!(fuma_index_to_acn(AmbisonicOrder::First, 4).is_err());
    assert!(acn_index_to_fuma(AmbisonicOrder::Second, 9).is_err());
    assert_eq!(AMBISONIC_CHANNEL_SPECS[0].fuma_name, "W");
    assert_eq!(AMBISONIC_CHANNEL_SPECS[3].fuma_name, "X");
    assert_eq!(AMBISONIC_CHANNEL_SPECS[1].fuma_name, "Y");
    assert_eq!(AMBISONIC_CHANNEL_SPECS[2].fuma_name, "Z");
}

#[test]
fn sn3d_n3d_and_fuma_normalization_coefficients() {
    for l in 0..=3usize {
        let up = sn3d_to_n3d_scale(l);
        let down = n3d_to_sn3d_scale(l);
        assert!(up.is_ok());
        assert!(down.is_ok());
        if let (Ok(u), Ok(d)) = (up, down) {
            assert!(approx_eq(u, ((2 * l + 1) as f64).sqrt(), 1e-12));
            assert!(approx_eq(u * d, 1.0, 1e-12));
        }
    }

    for acn in 0..TOA_CHANNEL_COUNT {
        let f2s = fuma_to_sn3d_gain(acn);
        let s2f = sn3d_to_fuma_gain(acn);
        assert!(f2s.is_ok());
        assert!(s2f.is_ok());
        if let (Ok(a), Ok(b)) = (f2s, s2f) {
            assert!(approx_eq(a * b, 1.0, 1e-12));
        }
        let f2n = normalization_conversion_gain(
            acn,
            AmbisonicNormalization::Fuma,
            AmbisonicNormalization::N3d,
        );
        let n2f = normalization_conversion_gain(
            acn,
            AmbisonicNormalization::N3d,
            AmbisonicNormalization::Fuma,
        );
        assert!(f2n.is_ok());
        assert!(n2f.is_ok());
        if let (Ok(a), Ok(b)) = (f2n, n2f) {
            assert!(approx_eq(a * b, 1.0, 1e-12));
        }
    }

    if let Ok(w_gain) = fuma_to_sn3d_gain(0) {
        assert!(approx_eq(w_gain, std::f64::consts::SQRT_2, 1e-12));
    } else {
        assert!(false);
    }
    if let Ok(l_gain) = sn3d_to_fuma_gain(13) {
        assert!(approx_eq(l_gain, (45.0_f64 / 32.0).sqrt(), 1e-12));
    } else {
        assert!(false);
    }
    if let Ok(n_gain) = sn3d_to_fuma_gain(14) {
        assert!(approx_eq(n_gain, 3.0 / 5.0_f64.sqrt(), 1e-12));
    } else {
        assert!(false);
    }
    if let Ok(p_gain) = sn3d_to_fuma_gain(15) {
        assert!(approx_eq(p_gain, (8.0_f64 / 5.0).sqrt(), 1e-12));
    } else {
        assert!(false);
    }
}

#[test]
fn real_sh_norm_factors_match_closed_form() {
    let w_sn3d = real_sh_norm_factor(0, 0, AmbisonicNormalization::Sn3d);
    let w_n3d = real_sh_norm_factor(0, 0, AmbisonicNormalization::N3d);
    assert!(w_sn3d.is_ok());
    assert!(w_n3d.is_ok());
    if let (Ok(a), Ok(b)) = (w_sn3d, w_n3d) {
        assert!(approx_eq(a, 1.0, 1e-12));
        assert!(approx_eq(b, 1.0, 1e-12));
    }
    let y11_sn3d = real_sh_norm_factor(1, 1, AmbisonicNormalization::Sn3d);
    let y11_n3d = real_sh_norm_factor(1, 1, AmbisonicNormalization::N3d);
    assert!(y11_sn3d.is_ok());
    assert!(y11_n3d.is_ok());
    if let (Ok(a), Ok(b)) = (y11_sn3d, y11_n3d) {
        assert!(approx_eq(a, 1.0, 1e-12));
        assert!(approx_eq(b, 3.0_f64.sqrt(), 1e-12));
    }
    let y33_sn3d = real_sh_norm_factor(3, 3, AmbisonicNormalization::Sn3d);
    assert!(y33_sn3d.is_ok());
    if let Ok(a) = y33_sn3d {
        assert!(approx_eq(a, (2.0_f64 / 720.0).sqrt(), 1e-12));
    }
}

#[test]
fn reorder_and_normalization_roundtrip_all_orders() {
    for order in AmbisonicOrder::ALL {
        let count = order.channel_count();
        let fuma_in: Vec<f64> = (0..count).map(|i| (i as f64 + 1.0) * 0.125).collect();
        let acn_sn3d = reorder_fuma_to_acn_sn3d(order, &fuma_in);
        assert!(acn_sn3d.is_ok());
        if let Ok(mid) = acn_sn3d {
            let acn_n3d = convert_signal_normalization(
                order,
                AmbisonicNormalization::Sn3d,
                AmbisonicNormalization::N3d,
                &mid,
            );
            assert!(acn_n3d.is_ok());
            if let Ok(n3d) = acn_n3d {
                let back_sn3d = convert_signal_normalization(
                    order,
                    AmbisonicNormalization::N3d,
                    AmbisonicNormalization::Sn3d,
                    &n3d,
                );
                assert!(back_sn3d.is_ok());
                if let Ok(sn3d_again) = back_sn3d {
                    let fuma_out = reorder_acn_sn3d_to_fuma(order, &sn3d_again);
                    assert!(fuma_out.is_ok());
                    if let Ok(out) = fuma_out {
                        for i in 0..count {
                            assert!(approx_eq(fuma_in[i], out[i], 1e-12));
                        }
                    }
                }
            }
        }
    }

    let bad = reorder_fuma_to_acn_sn3d(AmbisonicOrder::First, &[1.0, 2.0]);
    assert!(matches!(
        bad,
        Err(AmbisonicSpecError::ChannelCountMismatch {
            expected: 4,
            actual: 2
        })
    ));
    let nan_in = reorder_fuma_to_acn_sn3d(AmbisonicOrder::First, &[f64::NAN, 0.0, 0.0, 0.0]);
    assert!(matches!(
        nan_in,
        Err(AmbisonicSpecError::NonFiniteValue { .. })
    ));
}

#[test]
fn decode_matrix_identity_passes_energy_validation() {
    let gains = vec![
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let matrix_res = AmbisonicDecodeMatrix::new(AmbisonicOrder::First, 4, gains.clone());
    assert!(matrix_res.is_ok());
    if let Ok(matrix) = matrix_res {
        let thresholds = DecodeMatrixValidationThresholds::standard_energy_preserving();
        let report_res = matrix.validate_energy(&thresholds);
        assert!(report_res.is_ok());
        if let Ok(report) = report_res {
            assert_eq!(report.ambisonic_channels, 4);
            assert_eq!(report.speaker_count, 4);
            assert!(approx_eq(report.total_frobenius_energy, 4.0, 1e-12));
            assert!(approx_eq(report.energy_imbalance_db, 0.0, 1e-12));
            assert!(approx_eq(report.max_off_diagonal_ratio, 0.0, 1e-12));
        }
        let rec_err = matrix.reconstruction_max_error(&gains);
        assert!(rec_err.is_ok());
        if let Ok(err) = rec_err {
            assert!(approx_eq(err, 0.0, 1e-12));
        }
        let weighted_res = matrix.apply_weighting(AmbisonicDecodeWeighting::MaxRe);
        assert!(weighted_res.is_ok());
        if let Ok(weighted) = weighted_res {
            let g0 = weighted.gain(0, 0).unwrap_or(0.0);
            let g1 = weighted.gain(1, 1).unwrap_or(0.0);
            assert!(approx_eq(g0, 1.0, 1e-12));
            assert!(g1 > 0.0 && g1 < 1.0);
        }
    }
}

#[test]
fn decode_weighting_in_phase_is_monotone_decreasing() {
    for order in AmbisonicOrder::ALL {
        let n = order.as_usize();
        let mut prev = 2.0_f64;
        for l in 0..=n {
            let g_res = decode_weighting_gain(order, l, AmbisonicDecodeWeighting::InPhase);
            assert!(g_res.is_ok());
            if let Ok(g) = g_res {
                assert!(g > 0.0 && g <= prev);
                prev = g;
            }
        }
    }
}

#[test]
fn decode_matrix_detects_crosstalk_and_imbalance() {
    let crosstalk = vec![
        1.0, 0.3, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    if let Ok(matrix) = AmbisonicDecodeMatrix::new(AmbisonicOrder::First, 4, crosstalk) {
        let thresholds = DecodeMatrixValidationThresholds::standard_energy_preserving();
        assert!(matches!(
            matrix.validate_energy(&thresholds),
            Err(AmbisonicSpecError::GramOrthogonalityViolated {
                row_acn: 0,
                col_acn: 1
            })
        ));
    } else {
        assert!(false);
    }

    let zero_col = vec![
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    if let Ok(matrix) = AmbisonicDecodeMatrix::new(AmbisonicOrder::First, 4, zero_col) {
        let thresholds = DecodeMatrixValidationThresholds::standard_energy_preserving();
        assert!(matches!(
            matrix.validate_energy(&thresholds),
            Err(AmbisonicSpecError::ZeroEnergyChannel { acn: 1 })
        ));
    } else {
        assert!(false);
    }

    let imbalanced = vec![
        1.0, 0.0, 0.0, 0.0, 0.0, 1.9, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    if let Ok(matrix) = AmbisonicDecodeMatrix::new(AmbisonicOrder::First, 4, imbalanced) {
        let strict = DecodeMatrixValidationThresholds {
            min_channel_energy: 0.5,
            max_channel_energy: 4.0,
            max_energy_imbalance_db: 1.0,
            max_off_diagonal_ratio: 0.05,
        };
        assert!(matches!(
            matrix.validate_energy(&strict),
            Err(AmbisonicSpecError::EnergyImbalanceExceeded)
        ));
    } else {
        assert!(false);
    }
}

#[test]
fn negative_zero_sanitized_and_all_errors_are_simplified_chinese() {
    let z = sanitize_f64(-0.0, "负零检查");
    assert!(z.is_ok());
    if let Ok(val) = z {
        assert!(val.is_sign_positive());
    }
    let samples = [
        AmbisonicSpecError::UnsupportedOrder { order: 4 },
        AmbisonicSpecError::InvalidDegree {
            order_l: 1,
            degree_m: 2,
        },
        AmbisonicSpecError::AcnOutOfRange {
            acn: 20,
            max_exclusive: 16,
        },
        AmbisonicSpecError::FumaIndexOutOfRange {
            fuma_index: 5,
            max_exclusive: 4,
        },
        AmbisonicSpecError::ChannelCountMismatch {
            expected: 4,
            actual: 2,
        },
        AmbisonicSpecError::NonFiniteValue {
            context: "测试字段",
        },
        AmbisonicSpecError::EmptySpeakerLayout,
        AmbisonicSpecError::MatrixLengthMismatch {
            speaker_count: 4,
            ambisonic_channels: 4,
            actual_len: 8,
        },
        AmbisonicSpecError::InvalidThreshold { field: "阈值" },
        AmbisonicSpecError::ZeroEnergyChannel { acn: 1 },
        AmbisonicSpecError::ChannelEnergyOutOfRange { acn: 2 },
        AmbisonicSpecError::EnergyImbalanceExceeded,
        AmbisonicSpecError::GramOrthogonalityViolated {
            row_acn: 0,
            col_acn: 1,
        },
        AmbisonicSpecError::DimensionMismatch {
            expected: 16,
            actual: 8,
        },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(contains_cjk(&msg));
        assert_eq!(msg, err.message_zh());
    }
}
