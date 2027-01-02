use super::*;

#[test]
fn vector_from_azimuth_matches_unified_coordinates() {
    let front = Vbap2dVector::from_azimuth_deg(0.0);
    assert!(front.is_ok());
    if let Ok(v) = front {
        assert!((v.x - 0.0).abs() < 1e-12);
        assert!((v.y - 1.0).abs() < 1e-12);
    }

    let right = Vbap2dVector::from_azimuth_deg(90.0);
    assert!(right.is_ok());
    if let Ok(v) = right {
        assert!((v.x - 1.0).abs() < 1e-12);
        assert!((v.y - 0.0).abs() < 1e-12);
    }

    let left = Vbap2dVector::from_azimuth_deg(-90.0);
    assert!(left.is_ok());
    if let Ok(v) = left {
        assert!((v.x + 1.0).abs() < 1e-12);
        assert!((v.y - 0.0).abs() < 1e-12);
    }

    let rear = Vbap2dVector::from_azimuth_deg(180.0);
    assert!(rear.is_ok());
    if let Ok(v) = rear {
        assert!((v.x - 0.0).abs() < 1e-12);
        assert!((v.y + 1.0).abs() < 1e-12);
    }
}

#[test]
fn surround_51_exact_speaker_directions_isolate_channel() {
    let layout = match Vbap2dRingLayout::surround_51() {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    for (target_id, az) in [(1, -30.0), (2, 30.0), (3, 0.0), (4, -110.0), (5, 110.0)] {
        let sol =
            match layout.solve_direction(az, Vbap2dNormalizationMode::ConstantPowerL2, 1.0, 1e-6) {
                Ok(s) => s,
                Err(e) => {
                    assert!(false, "{}", e.message_zh());
                    return;
                }
            };
        assert!(layout.validate_power_invariance(&sol, 1.0, 1e-9));
        let map = layout.channel_gain_map(&sol);
        let gain_target = match map.get(&target_id) {
            Some(g) => *g,
            None => 0.0,
        };
        assert!((gain_target - 1.0).abs() < 1e-9);
        for (id, g) in &map {
            if *id != target_id {
                assert!(g.abs() < 1e-9);
            }
        }
    }
}

#[test]
fn midpoint_panning_preserves_constant_power_and_symmetry() {
    let layout = match Vbap2dRingLayout::surround_51() {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let sol =
        match layout.solve_direction(15.0, Vbap2dNormalizationMode::ConstantPowerL2, 1.0, 1e-6) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
    let active = layout.active_pair_ids(&sol);
    assert!(active.contains(&2));
    assert!(active.contains(&3));
    assert!((sol.norm_gain_first - sol.norm_gain_second).abs() < 1e-9);
    assert!(layout.validate_power_invariance(&sol, 1.0, 1e-9));
    let expected_mid = (0.5_f64).sqrt();
    assert!((sol.norm_gain_first - expected_mid).abs() < 1e-9);
}

#[test]
fn l1_amplitude_normalization_sums_to_target_sqrt() {
    let layout = match Vbap2dRingLayout::atmos_71_horizontal() {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let sol = match layout.solve_direction(
        -60.0,
        Vbap2dNormalizationMode::ConstantAmplitudeL1,
        4.0,
        1e-6,
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!((sol.amplitude_sum - 2.0).abs() < 1e-9);
    assert!(sol.norm_gain_first >= 0.0);
    assert!(sol.norm_gain_second >= 0.0);
}

#[test]
fn full_circle_sweep_reconstructs_direction_and_power() {
    let layout = match Vbap2dRingLayout::atmos_71_horizontal() {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    for step in -180..180 {
        let az = f64::from(step);
        let src = match Vbap2dVector::from_azimuth_deg(az) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        let sol =
            match layout.solve_vector(src, Vbap2dNormalizationMode::ConstantPowerL2, 1.0, 1e-6) {
                Ok(s) => s,
                Err(e) => {
                    assert!(false, "{}", e.message_zh());
                    return;
                }
            };
        assert!(layout.validate_power_invariance(&sol, 1.0, 1e-9));
        let err = match layout.direction_reconstruction_error(src, &sol) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        assert!(err < 1e-9);
    }
}

#[test]
fn rejects_singular_wide_aperture_duplicate_and_non_finite_inputs() {
    assert_eq!(
        Vbap2dVector::new(f64::NAN, 1.0),
        Err(Vbap2dError::NonFiniteInput { field: "x" })
    );
    assert_eq!(
        Vbap2dSpeaker::new(0, 0.0),
        Err(Vbap2dError::InvalidSpeakerId { speaker_id: 0 })
    );

    if let (Ok(a), Ok(b)) = (Vbap2dSpeaker::new(1, 0.0), Vbap2dSpeaker::new(2, 180.0)) {
        assert_eq!(
            Vbap2dPairMatrix::from_speakers(0, a, b, 1e-4, 179.0),
            Err(Vbap2dError::SingularPairMatrix {
                first_id: 1,
                second_id: 2,
            })
        );
    }

    if let (Ok(a), Ok(b)) = (Vbap2dSpeaker::new(1, 0.0), Vbap2dSpeaker::new(2, 170.0)) {
        assert_eq!(
            Vbap2dPairMatrix::from_speakers(0, a, b, 1e-4, 160.0),
            Err(Vbap2dError::WideAperturePair {
                first_id: 1,
                second_id: 2,
            })
        );
    }

    if let (Ok(a), Ok(b), Ok(c)) = (
        Vbap2dSpeaker::new(1, -30.0),
        Vbap2dSpeaker::new(1, 30.0),
        Vbap2dSpeaker::new(3, 180.0),
    ) {
        assert_eq!(
            Vbap2dRingLayout::build_ring(&[a, b, c], 1e-4, 160.0),
            Err(Vbap2dError::DuplicateSpeakerId { speaker_id: 1 })
        );
    }
}

#[test]
fn audit_and_fingerprint_are_deterministic() {
    let l1 = match Vbap2dRingLayout::surround_51() {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let l2 = match Vbap2dRingLayout::surround_51() {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let a1 = match l1.audit() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let a2 = match l2.audit() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(a1, a2);
    assert_eq!(a1.speaker_count, 5);
    assert_eq!(a1.pair_count, 5);
    assert!(a1.min_abs_determinant > 0.0);
    assert!(a1.max_pair_aperture_deg < 160.0);
}
