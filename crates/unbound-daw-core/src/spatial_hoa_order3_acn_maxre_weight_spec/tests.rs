use super::{HoaNormalizationKind, HoaOrder3Error, HoaOrder3Validator, HoaWeightProfile};

#[test]
fn test_acn_roundtrip_all_16_channels() {
    let count = HoaOrder3Validator::verify_roundtrip();
    assert_eq!(count, Ok(16));

    let table = HoaOrder3Validator::build_acn_table();
    assert!(table.is_ok());
    if let Ok(map) = table {
        assert_eq!(map.len(), 16);
        assert_eq!(map.get(&0).map(|c| (c.order, c.degree)), Some((0, 0)));
        assert_eq!(map.get(&1).map(|c| (c.order, c.degree)), Some((1, -1)));
        assert_eq!(map.get(&2).map(|c| (c.order, c.degree)), Some((1, 0)));
        assert_eq!(map.get(&3).map(|c| (c.order, c.degree)), Some((1, 1)));
        assert_eq!(map.get(&4).map(|c| (c.order, c.degree)), Some((2, -2)));
        assert_eq!(map.get(&8).map(|c| (c.order, c.degree)), Some((2, 2)));
        assert_eq!(map.get(&9).map(|c| (c.order, c.degree)), Some((3, -3)));
        assert_eq!(map.get(&15).map(|c| (c.order, c.degree)), Some((3, 3)));
    }
}

#[test]
fn test_acn_and_order_degree_bounds() {
    assert_eq!(
        HoaOrder3Validator::acn_to_order_degree(16),
        Err(HoaOrder3Error::AcnIndexOutOfRange { acn: 16 })
    );
    assert_eq!(
        HoaOrder3Validator::order_degree_to_acn(4, 0),
        Err(HoaOrder3Error::OrderOutOfRange { order: 4 })
    );
    assert_eq!(
        HoaOrder3Validator::order_degree_to_acn(2, 3),
        Err(HoaOrder3Error::DegreeOutOfRange {
            order: 2,
            degree: 3
        })
    );
    assert_eq!(
        HoaOrder3Validator::order_degree_to_acn(3, -4),
        Err(HoaOrder3Error::DegreeOutOfRange {
            order: 3,
            degree: -4
        })
    );
}

#[test]
fn test_max_re_weights_monotonic_and_energy_preserved() {
    let spec_res =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::Sn3d, HoaWeightProfile::MaxRe, true);
    assert!(spec_res.is_ok());
    if let Ok(spec) = spec_res {
        assert!((spec.max_re_angle_deg - 137.9 / 4.51).abs() < 1e-12);
        assert!(HoaOrder3Validator::validate_monotonic_order_weights(spec.order_weights).is_ok());
        assert!((spec.normalized_energy - 16.0).abs() < 1e-9);
        assert!(
            HoaOrder3Validator::verify_energy_conservation(&spec.channel_weights, 16.0, 1e-9)
                .is_ok()
        );
        let audit_res = HoaOrder3Validator::audit_channel_weights(&spec.channel_weights, 16.0);
        assert!(audit_res.is_ok());
        if let Ok(audit) = audit_res {
            assert!(audit.valid);
            assert!(audit.non_monotonic_orders.is_empty());
            assert!(audit.out_of_bounds_channels.is_empty());
            assert_eq!(audit.order_counts.get(&0), Some(&1));
            assert_eq!(audit.order_counts.get(&1), Some(&3));
            assert_eq!(audit.order_counts.get(&2), Some(&5));
            assert_eq!(audit.order_counts.get(&3), Some(&7));
        }
    }
}

#[test]
fn test_basic_and_inphase_profiles() {
    let basic =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::Sn3d, HoaWeightProfile::Basic, true);
    assert!(basic.is_ok());
    if let Ok(spec) = basic {
        for &w in &spec.order_weights {
            assert!((w - 1.0).abs() < 1e-12);
        }
    }

    let inphase =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::N3d, HoaWeightProfile::InPhase, true);
    assert!(inphase.is_ok());
    if let Ok(spec) = inphase {
        assert!(HoaOrder3Validator::validate_monotonic_order_weights(spec.order_weights).is_ok());
        assert!((spec.normalized_energy - 16.0).abs() < 1e-9);
    }
}

#[test]
fn test_sn3d_n3d_conversion_roundtrip() {
    let spec_res =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::Sn3d, HoaWeightProfile::MaxRe, false);
    assert!(spec_res.is_ok());
    if let Ok(spec) = spec_res {
        let to_n3d = HoaOrder3Validator::apply_normalization_ratio(
            &spec.channel_weights,
            HoaNormalizationKind::Sn3d,
            HoaNormalizationKind::N3d,
        );
        assert!(to_n3d.is_ok());
        if let Ok(n3d) = to_n3d {
            let back = HoaOrder3Validator::apply_normalization_ratio(
                &n3d,
                HoaNormalizationKind::N3d,
                HoaNormalizationKind::Sn3d,
            );
            assert!(back.is_ok());
            if let Ok(roundtrip) = back {
                for i in 0..16 {
                    assert!((roundtrip[i] - spec.channel_weights[i]).abs() < 1e-12);
                }
            }
        }
    }
}

#[test]
fn test_validation_rejects_invalid_inputs() {
    let short = [1.0f64; 4];
    assert_eq!(
        HoaOrder3Validator::audit_channel_weights(&short, 16.0),
        Err(HoaOrder3Error::InvalidWeightLength {
            actual: 4,
            expected: 16
        })
    );

    let mut bad_nan = [1.0f64; 16];
    bad_nan[7] = f64::NAN;
    assert_eq!(
        HoaOrder3Validator::verify_energy_conservation(&bad_nan, 16.0, 1e-9),
        Err(HoaOrder3Error::NonFiniteValue {
            label: "channel_weight"
        })
    );

    let mut bad_neg = [1.0f64; 16];
    bad_neg[2] = -0.5;
    assert_eq!(
        HoaOrder3Validator::verify_energy_conservation(&bad_neg, 16.0, 1e-9),
        Err(HoaOrder3Error::NegativeWeight { acn: 2 })
    );

    assert_eq!(
        HoaOrder3Validator::validate_monotonic_order_weights([1.0, 0.5, 0.8, 0.2]),
        Err(HoaOrder3Error::NonMonotonicOrderWeights {
            higher_order: 2,
            lower_order: 1
        })
    );
}

#[test]
fn test_fnv1a_determinism_and_error_messages_zh() {
    let a =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::Sn3d, HoaWeightProfile::MaxRe, true);
    let b =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::Sn3d, HoaWeightProfile::MaxRe, true);
    let c =
        HoaOrder3Validator::build_spec(HoaNormalizationKind::Sn3d, HoaWeightProfile::InPhase, true);
    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    if let (Ok(sa), Ok(sb), Ok(sc)) = (a, b, c) {
        let ha = HoaOrder3Validator::fnv1a_64_spec(&sa);
        let hb = HoaOrder3Validator::fnv1a_64_spec(&sb);
        let hc = HoaOrder3Validator::fnv1a_64_spec(&sc);
        assert_eq!(ha, hb);
        assert_ne!(ha, hc);
    }

    let err = HoaOrder3Error::AcnIndexOutOfRange { acn: 99 };
    assert!(err.message_zh().contains("通道索引"));
    assert_eq!(err.to_string(), err.message_zh());
}
