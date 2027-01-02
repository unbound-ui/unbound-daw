use super::*;

#[test]
fn reverse_bessel_coeffs_match_closed_form() {
    assert_eq!(compute_reverse_bessel_coeffs(0), Ok(vec![1.0]));
    assert_eq!(compute_reverse_bessel_coeffs(1), Ok(vec![1.0, 1.0]));
    assert_eq!(compute_reverse_bessel_coeffs(2), Ok(vec![3.0, 3.0, 1.0]));
    assert_eq!(
        compute_reverse_bessel_coeffs(3),
        Ok(vec![15.0, 15.0, 6.0, 1.0])
    );
    assert_eq!(
        compute_reverse_bessel_coeffs(4),
        Ok(vec![105.0, 105.0, 45.0, 10.0, 1.0])
    );
}

#[test]
fn reverse_bessel_roots_all_left_half_plane_and_accurate() {
    for order in 0..=max_supported_order() {
        let coeffs = match compute_reverse_bessel_coeffs(order) {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "{:?}", e);
                return;
            }
        };
        let roots = match solve_reverse_bessel_roots(order) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{:?}", e);
                return;
            }
        };
        assert_eq!(roots.len(), usize::from(order));
        for root in &roots {
            assert!(root.re < 0.0);
            let mut val = ComplexF64::new(0.0, 0.0);
            for &c in coeffs.iter().rev() {
                val = val.mul(*root).add(ComplexF64::from_real(c));
            }
            assert!(val.abs() < 1.0e-9 * coeffs[0]);
        }
    }
}

#[test]
fn dual_radius_equal_distance_is_flat_zero_db() {
    let cfg = NfcHoaConfig {
        order: 5,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        source_radius_m: 2.0,
        reference_radius_m: 2.0,
        mode: NfcFilterMode::DualRadiusCompensation,
        normalization: NfcNormalization::Sn3d,
        max_bass_boost_db: 24.0,
    };
    let set = match synthesize_nfc_hoa_coefficients(&cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert!(set.all_stable());
    assert!(set.verify_fingerprint());
    assert_eq!(set.channel_count(), 36);
    for order in 0..=5 {
        let bank = match set.bank_for_order(order) {
            Ok(b) => b,
            Err(e) => {
                assert!(false, "{:?}", e);
                return;
            }
        };
        assert!(!bank.shelf_limit_applied);
        assert!(bank.dc_gain_db.abs() < 1.0e-9);
        assert!(bank.nyquist_gain_db.abs() < 1.0e-9);
        let mid_db = bank.magnitude_db_at(1_000.0, cfg.sample_rate_hz);
        assert!(mid_db.abs() < 1.0e-9);
    }
}

#[test]
fn dual_radius_dc_gain_matches_theoretical_ratio() {
    let cfg = NfcHoaConfig {
        order: 4,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        source_radius_m: 1.0,
        reference_radius_m: 2.0,
        mode: NfcFilterMode::DualRadiusCompensation,
        normalization: NfcNormalization::Sn3d,
        max_bass_boost_db: 30.0,
    };
    let set = match synthesize_nfc_hoa_coefficients(&cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert!(set.all_stable());
    for order in 0..=4 {
        let bank = match set.bank_for_order(order) {
            Ok(b) => b,
            Err(e) => {
                assert!(false, "{:?}", e);
                return;
            }
        };
        let expected_db = 20.0 * (2.0_f64.powi(i32::from(order))).log10();
        assert!((bank.dc_gain_db - expected_db).abs() < 1.0e-6);
        assert!(bank.nyquist_gain_db.abs() < 1.0e-6);
    }
}

#[test]
fn bass_boost_shelf_limit_clamps_near_field_gain() {
    let cfg = NfcHoaConfig {
        order: 5,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        source_radius_m: 0.25,
        reference_radius_m: 3.0,
        mode: NfcFilterMode::DualRadiusCompensation,
        normalization: NfcNormalization::N3d,
        max_bass_boost_db: 18.0,
    };
    let set = match synthesize_nfc_hoa_coefficients(&cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert!(set.all_stable());
    let bank5 = match set.bank_for_order(5) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert!(bank5.shelf_limit_applied);
    assert!((bank5.dc_gain_db - 18.0).abs() < 1.0e-5);
    assert!(bank5.nyquist_gain_db.abs() < 1.0e-5);
}

#[test]
fn encoding_and_decoding_modes_are_stable_across_all_orders() {
    for mode in [NfcFilterMode::EncodingOnly, NfcFilterMode::DecodingOnly] {
        let cfg = NfcHoaConfig {
            order: 7,
            sample_rate_hz: 96_000.0,
            speed_of_sound_mps: 343.0,
            source_radius_m: 0.8,
            reference_radius_m: 2.0,
            mode,
            normalization: NfcNormalization::Sn3d,
            max_bass_boost_db: 24.0,
        };
        let set = match synthesize_nfc_hoa_coefficients(&cfg) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "{:?}", e);
                return;
            }
        };
        assert!(set.all_stable());
        assert_eq!(set.channel_count(), 64);
        assert!(set.verify_fingerprint());
    }
}

#[test]
fn acn_mapping_and_channel_lookup_work_correctly() {
    assert_eq!(acn_to_order(0), 0);
    assert_eq!(acn_to_order(1), 1);
    assert_eq!(acn_to_order(3), 1);
    assert_eq!(acn_to_order(4), 2);
    assert_eq!(acn_to_order(8), 2);
    assert_eq!(acn_to_order(9), 3);
    assert_eq!(acn_to_order(15), 3);
    assert_eq!(acn_to_order(63), 7);

    let cfg = NfcHoaConfig::default_dual_radius(3, 48_000.0);
    let set = match synthesize_nfc_hoa_coefficients(&cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    let ch10 = match set.bank_for_channel(10) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert_eq!(ch10.order, 3);
    let out_of_range = set.bank_for_channel(16);
    assert!(matches!(
        out_of_range,
        Err(NfcHoaSpecError::InvalidChannelIndex { .. })
    ));
}

#[test]
fn profile_catalog_crud_and_determinism() {
    let mut catalog = NfcHoaProfileCatalog::new_default();
    let ids = catalog.list_ids();
    assert_eq!(ids.len(), 4);
    let first = match catalog.synthesize_profile("hoa3_studio_1p5m_to_3m") {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    let second = match catalog.synthesize_profile("hoa3_studio_1p5m_to_3m") {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert_eq!(first.fingerprint_fnv1a64, second.fingerprint_fnv1a64);

    let mut custom_tags = BTreeSet::new();
    custom_tags.insert("custom".to_string());
    let custom = NfcHoaProfileEntry {
        profile_id: "custom_hoa2_01".to_string(),
        label_zh: "自定义二阶补偿".to_string(),
        config: NfcHoaConfig::default_dual_radius(2, 48_000.0),
        tags: custom_tags,
    };
    assert_eq!(catalog.insert(custom), Ok(()));
    assert!(catalog.get("custom_hoa2_01").is_ok());
    assert!(catalog.remove("custom_hoa2_01").is_ok());
    assert!(matches!(
        catalog.get("custom_hoa2_01"),
        Err(NfcHoaSpecError::ProfileNotFound { .. })
    ));
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let bad_order = NfcHoaConfig::default_dual_radius(8, 48_000.0);
    let err = synthesize_nfc_hoa_coefficients(&bad_order);
    assert!(matches!(err, Err(NfcHoaSpecError::InvalidOrder { .. })));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
    }

    let mut bad_sr = NfcHoaConfig::default_dual_radius(2, f64::NAN);
    assert!(matches!(
        synthesize_nfc_hoa_coefficients(&bad_sr),
        Err(NfcHoaSpecError::NonFiniteParameter { .. })
    ));
    bad_sr.sample_rate_hz = 1_000.0;
    assert!(matches!(
        synthesize_nfc_hoa_coefficients(&bad_sr),
        Err(NfcHoaSpecError::InvalidSampleRate { .. })
    ));

    let mut bad_c = NfcHoaConfig::default_dual_radius(2, 48_000.0);
    bad_c.speed_of_sound_mps = 100.0;
    assert!(matches!(
        synthesize_nfc_hoa_coefficients(&bad_c),
        Err(NfcHoaSpecError::InvalidSpeedOfSound { .. })
    ));

    let mut bad_dist = NfcHoaConfig::default_dual_radius(2, 48_000.0);
    bad_dist.source_radius_m = 0.0;
    assert!(matches!(
        synthesize_nfc_hoa_coefficients(&bad_dist),
        Err(NfcHoaSpecError::InvalidDistance { .. })
    ));

    let mut bad_boost = NfcHoaConfig::default_dual_radius(2, 48_000.0);
    bad_boost.max_bass_boost_db = 48.0;
    assert!(matches!(
        synthesize_nfc_hoa_coefficients(&bad_boost),
        Err(NfcHoaSpecError::InvalidBassBoostLimitDb { .. })
    ));
}

#[test]
fn frequency_response_sampling_returns_monotonic_near_field_tilt() {
    let cfg = NfcHoaConfig {
        order: 3,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        source_radius_m: 1.0,
        reference_radius_m: 2.0,
        mode: NfcFilterMode::DualRadiusCompensation,
        normalization: NfcNormalization::Sn3d,
        max_bass_boost_db: 24.0,
    };
    let set = match synthesize_nfc_hoa_coefficients(&cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    let bank = match set.bank_for_order(3) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    let samples = match sample_order_response(bank, 48_000.0, &[20.0, 100.0, 1_000.0, 10_000.0]) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{:?}", e);
            return;
        }
    };
    assert_eq!(samples.len(), 4);
    assert!(samples[0].magnitude_db > samples[1].magnitude_db);
    assert!(samples[1].magnitude_db > samples[2].magnitude_db);
    assert!(samples[2].magnitude_db > samples[3].magnitude_db);
    assert!(samples[3].magnitude_db.abs() < 0.2);
}
