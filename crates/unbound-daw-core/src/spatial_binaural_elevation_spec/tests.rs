use super::*;

#[test]
fn reference_profile_is_valid_monotonic_and_deterministic() {
    let left = PinnaElevationMap::default_reference_profile(EarSide::Left, 48_000);
    assert!(left.is_ok());
    let Ok(left_map) = left else {
        return;
    };
    assert!(left_map.verify_monotonic_primary_notch());
    assert_eq!(left_map.elevation_bounds(), Some((-45.0, 90.0)));
    let fp1 = left_map.fingerprint_fnv1a64();
    let fp2 = left_map.fingerprint_fnv1a64();
    assert_eq!(fp1, fp2);
}

#[test]
fn log_frequency_interpolation_matches_geometric_mean_at_midpoint() {
    let a = PinnaNotchBand {
        kind: NotchBandKind::PrimaryPinnaNotch,
        center_hz: 4_000.0,
        q_factor: 4.0,
        gain_db: -12.0,
    };
    let b = PinnaNotchBand {
        kind: NotchBandKind::PrimaryPinnaNotch,
        center_hz: 16_000.0,
        q_factor: 9.0,
        gain_db: -20.0,
    };
    let mid = a.interpolate_log(&b, 0.5);
    assert!(mid.is_ok());
    let Ok(band) = mid else {
        return;
    };
    assert!((band.center_hz - 8_000.0).abs() < 1.0e-6);
    assert!((band.q_factor - 6.0).abs() < 1.0e-6);
    assert!((band.gain_db - (-16.0)).abs() < 1.0e-6);
}

#[test]
fn notch_bandwidth_and_edges_are_consistent() {
    let band = PinnaNotchBand {
        kind: NotchBandKind::ConchaResonance,
        center_hz: 3_200.0,
        q_factor: 2.0,
        gain_db: 6.0,
    };
    assert!((band.bandwidth_hz() - 1_600.0).abs() < 1.0e-6);
    assert!((band.upper_edge_hz() - band.lower_edge_hz() - band.bandwidth_hz()).abs() < 1.0e-6);
    assert!((band.lower_edge_hz() * band.upper_edge_hz() - 3_200.0 * 3_200.0).abs() < 1.0e-3);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let empty_label = PinnaElevationMap::new("   ", 48_000, EarSide::Left, vec![]);
    assert_eq!(empty_label.err(), Some(PinnaSpecError::EmptyLabel));
    assert!(PinnaSpecError::EmptyLabel.to_string().contains("不能为空"));

    let nyquist_band = PinnaNotchBand {
        kind: NotchBandKind::SecondaryPinnaNotch,
        center_hz: 24_000.0,
        q_factor: 4.0,
        gain_db: -6.0,
    };
    let err = nyquist_band.validate(48_000).err();
    assert_eq!(
        err,
        Some(PinnaSpecError::NyquistExceeded {
            freq_hz: 24_000.0,
            nyquist_hz: 24_000.0,
        })
    );
    if let Some(detail) = err {
        assert!(detail.to_string().contains("奈奎斯特频率"));
    }

    let bad_q = PinnaNotchBand {
        kind: NotchBandKind::PrimaryPinnaNotch,
        center_hz: 7_000.0,
        q_factor: 0.1,
        gain_db: -10.0,
    };
    assert!(bad_q.validate(48_000).is_err());

    let bad_alpha = HeightPanSpec {
        lower_elevation_deg: 0.0,
        upper_elevation_deg: 45.0,
        mode: HeightInterpMode::EqualPower,
        energy_tolerance: 1.0e-4,
    };
    assert_eq!(
        bad_alpha.evaluate_alpha(1.2, 0.0).err(),
        Some(PinnaSpecError::InvalidAlpha(1.2))
    );
}

#[test]
fn height_pan_modes_preserve_energy_during_sweep() {
    let modes = [
        HeightInterpMode::Linear,
        HeightInterpMode::EqualPower,
        HeightInterpMode::SphericalGreatCircle,
        HeightInterpMode::DbMatchedCosine,
    ];
    for mode in modes {
        let spec = HeightPanSpec {
            lower_elevation_deg: 0.0,
            upper_elevation_deg: 45.0,
            mode,
            energy_tolerance: 1.0e-6,
        };
        let sweep = spec.sweep_validation(11, 30.0);
        assert!(sweep.is_ok());
        let Ok(samples) = sweep else {
            return;
        };
        assert_eq!(samples.len(), 11);
        assert!((samples[0].lower_gain - 1.0).abs() < 1.0e-6);
        assert!((samples[0].upper_gain - 0.0).abs() < 1.0e-6);
        assert!((samples[10].lower_gain - 0.0).abs() < 1.0e-6);
        assert!((samples[10].upper_gain - 1.0).abs() < 1.0e-6);
        if mode.requires_unit_energy() {
            for sample in samples {
                assert!((sample.energy_sum_sq - 1.0).abs() < 1.0e-6);
            }
        }
    }
}

#[test]
fn woodworth_itd_is_antisymmetric_and_vanishes_at_zenith() {
    let left_itd = compute_woodworth_itd_ms(-90.0, 0.0, 0.0875, 343.0);
    let right_itd = compute_woodworth_itd_ms(90.0, 0.0, 0.0875, 343.0);
    let zenith_itd = compute_woodworth_itd_ms(90.0, 90.0, 0.0875, 343.0);
    assert!(left_itd.is_ok());
    assert!(right_itd.is_ok());
    assert!(zenith_itd.is_ok());
    let (Ok(l), Ok(r), Ok(z)) = (left_itd, right_itd, zenith_itd) else {
        return;
    };
    assert!((l + r).abs() < 1.0e-9);
    assert!(r > 0.6 && r < 0.7);
    assert!(z.abs() < 1.0e-9);
}

#[test]
fn binaural_symmetry_and_frame_evaluation_work() {
    let left_res = PinnaElevationMap::default_reference_profile(EarSide::Left, 48_000);
    let right_res = PinnaElevationMap::default_reference_profile(EarSide::Right, 48_000);
    assert!(left_res.is_ok());
    assert!(right_res.is_ok());
    let (Ok(left_map), Ok(right_map)) = (left_res, right_res) else {
        return;
    };
    assert!(validate_binaural_symmetry(&left_map, &right_map, 60.0, 0.5).is_ok());
    assert!(matches!(
        validate_binaural_symmetry(&left_map, &right_map, 10.0, 0.5),
        Err(PinnaSpecError::AsymmetryExceeded { .. })
    ));

    let config = ElevationEvaluationConfig {
        sample_rate_hz: 48_000,
        head_radius_m: 0.0875,
        speed_of_sound_mps: 343.0,
        height_spec: HeightPanSpec {
            lower_elevation_deg: -15.0,
            upper_elevation_deg: 60.0,
            mode: HeightInterpMode::SphericalGreatCircle,
            energy_tolerance: 1.0e-6,
        },
    };
    let frame_a = evaluate_binaural_elevation(&left_map, &right_map, &config, 22.5, 40.0);
    let frame_b = evaluate_binaural_elevation(&left_map, &right_map, &config, 22.5, 40.0);
    assert!(frame_a.is_ok());
    assert!(frame_b.is_ok());
    let (Ok(a), Ok(b)) = (frame_a, frame_b) else {
        return;
    };
    assert_eq!(a.frame_digest, b.frame_digest);
    assert!(a.left_anchor.primary_notch.center_hz < a.right_anchor.primary_notch.center_hz);
    assert!((a.height_pan.energy_sum_sq - 1.0).abs() < 1.0e-6);
}

#[test]
fn error_implements_std_error_and_rejects_unsorted_or_duplicate_anchors() {
    let base_res = PinnaElevationMap::default_reference_profile(EarSide::Left, 48_000);
    assert!(base_res.is_ok());
    let Ok(base) = base_res else {
        return;
    };
    let mut dup_anchors = base.anchors.clone();
    dup_anchors[1].elevation_deg = dup_anchors[0].elevation_deg;
    assert!(matches!(
        PinnaElevationMap::new("重复", 48_000, EarSide::Left, dup_anchors),
        Err(PinnaSpecError::DuplicateElevationAnchor(_))
    ));

    let mut unsorted = base.anchors;
    unsorted.swap(0, 1);
    assert_eq!(
        PinnaElevationMap::new("乱序", 48_000, EarSide::Left, unsorted).err(),
        Some(PinnaSpecError::UnsortedElevationAnchor)
    );

    let err: Box<dyn Error> = Box::new(PinnaSpecError::EarSideMismatch);
    assert!(err.to_string().contains("双耳映射侧别不匹配"));
}
