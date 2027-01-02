use super::{
    Speaker2d, SpeakerPair2d, Vbap2dError, Vbap2dLayout, normalize_azimuth_deg, solve_pair_gains,
    verify_equal_power_norm,
};

fn build_quad_layout() -> Result<Vbap2dLayout, Vbap2dError> {
    let speakers = [
        Speaker2d {
            id: 3,
            azimuth_deg: 225.0,
        },
        Speaker2d {
            id: 1,
            azimuth_deg: 45.0,
        },
        Speaker2d {
            id: 4,
            azimuth_deg: -45.0,
        },
        Speaker2d {
            id: 2,
            azimuth_deg: 135.0,
        },
    ];
    Vbap2dLayout::build(&speakers)
}

fn gain_at(map: &std::collections::BTreeMap<u32, f64>, id: u32) -> f64 {
    match map.get(&id) {
        Some(value) => *value,
        None => -1.0,
    }
}

#[test]
fn sorts_and_normalizes_speaker_azimuths() {
    let layout = match build_quad_layout() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let ordered_ids: Vec<u32> = layout.speakers().iter().map(|s| s.id).collect();
    assert_eq!(ordered_ids, vec![1, 2, 3, 4]);
    assert!((layout.speakers()[3].azimuth_deg - 315.0).abs() < 1.0e-9);
    assert!((layout.max_span_deg() - 90.0).abs() < 1.0e-9);
    assert_eq!(layout.pairs().len(), 4);
}

#[test]
fn rejects_too_few_speakers_and_duplicate_ids() {
    let two = [
        Speaker2d {
            id: 1,
            azimuth_deg: 0.0,
        },
        Speaker2d {
            id: 2,
            azimuth_deg: 120.0,
        },
    ];
    assert_eq!(
        Vbap2dLayout::build(&two),
        Err(Vbap2dError::TooFewSpeakers { count: 2 })
    );

    let dup_ids = [
        Speaker2d {
            id: 7,
            azimuth_deg: 0.0,
        },
        Speaker2d {
            id: 7,
            azimuth_deg: 120.0,
        },
        Speaker2d {
            id: 8,
            azimuth_deg: 240.0,
        },
    ];
    assert_eq!(
        Vbap2dLayout::build(&dup_ids),
        Err(Vbap2dError::DuplicateSpeakerId { speaker_id: 7 })
    );
}

#[test]
fn rejects_duplicate_and_wrapped_azimuths() {
    let dup_angles = [
        Speaker2d {
            id: 1,
            azimuth_deg: 30.0,
        },
        Speaker2d {
            id: 2,
            azimuth_deg: 390.0,
        },
        Speaker2d {
            id: 3,
            azimuth_deg: 210.0,
        },
    ];
    let err = Vbap2dLayout::build(&dup_angles);
    assert!(matches!(err, Err(Vbap2dError::DuplicateAzimuth { .. })));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("方位角重复"));
    }
}

#[test]
fn rejects_non_finite_angles() {
    let bad = [
        Speaker2d {
            id: 1,
            azimuth_deg: f64::NAN,
        },
        Speaker2d {
            id: 2,
            azimuth_deg: 120.0,
        },
        Speaker2d {
            id: 3,
            azimuth_deg: 240.0,
        },
    ];
    assert!(matches!(
        Vbap2dLayout::build(&bad),
        Err(Vbap2dError::NonFiniteAzimuth { speaker_id: 1, .. })
    ));
    assert_eq!(normalize_azimuth_deg(f64::INFINITY), None);
}

#[test]
fn rejects_angular_span_of_180_or_more() {
    let wide = [
        Speaker2d {
            id: 1,
            azimuth_deg: 0.0,
        },
        Speaker2d {
            id: 2,
            azimuth_deg: 90.0,
        },
        Speaker2d {
            id: 3,
            azimuth_deg: 180.0,
        },
    ];
    let err = Vbap2dLayout::build(&wide);
    assert!(matches!(
        err,
        Err(Vbap2dError::AngularSpanTooWide {
            first_id: 3,
            second_id: 1,
            ..
        })
    ));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("必须严格小于 180 度"));
    }
}

#[test]
fn solves_midpoint_equal_power_gains_across_wrap_around() {
    let layout = match build_quad_layout() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let result = match layout.solve_gains(0.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(result.pair.first.id, 4);
    assert_eq!(result.pair.second.id, 1);
    let inv_sqrt_2 = core::f64::consts::FRAC_1_SQRT_2;
    assert!((result.gain_a - inv_sqrt_2).abs() < 1.0e-9);
    assert!((result.gain_b - inv_sqrt_2).abs() < 1.0e-9);
    assert!(result.determinant > 0.0);
    assert_eq!(verify_equal_power_norm(&result, 1.0e-9), Ok(()));
}

#[test]
fn solves_exact_speaker_direction_as_unit_gain() {
    let layout = match build_quad_layout() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let map = match layout.speaker_gain_map(135.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(map.len(), 4);
    assert!((gain_at(&map, 2) - 1.0).abs() < 1.0e-9);
    assert!(gain_at(&map, 1).abs() < 1.0e-9);
    assert!(gain_at(&map, 3).abs() < 1.0e-9);
    assert!(gain_at(&map, 4).abs() < 1.0e-9);
}

#[test]
fn rejects_negative_gain_outside_pair_sector() {
    let pair = SpeakerPair2d {
        first: Speaker2d {
            id: 1,
            azimuth_deg: 0.0,
        },
        second: Speaker2d {
            id: 2,
            azimuth_deg: 60.0,
        },
        span_deg: 60.0,
    };

    let err = solve_pair_gains(&pair, 180.0);
    assert!(matches!(err, Err(Vbap2dError::NegativeGain { .. })));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("负增益"));
    }
}

#[test]
fn verifies_power_norm_and_rejects_corrupted_norm() {
    let layout = match build_quad_layout() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut result = match layout.solve_gains(75.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(verify_equal_power_norm(&result, 1.0e-9), Ok(()));
    result.gain_a *= 0.5;
    assert!(matches!(
        verify_equal_power_norm(&result, 1.0e-6),
        Err(Vbap2dError::InvalidPowerNorm { .. })
    ));
    assert!(matches!(
        verify_equal_power_norm(&result, -0.1),
        Err(Vbap2dError::InvalidTolerance { .. })
    ));
}
