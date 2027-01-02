use super::{
    AzimuthCueObservation, AzimuthPointSpec, HrtfModelConfig, HrtfWoodworthSpecError,
    build_azimuth_ring_evaluations, compute_simplified_ild, compute_woodworth_itd,
    evaluate_azimuth_point, normalize_signed_zero, verify_observation_batch,
};
use std::collections::BTreeMap;

#[test]
fn woodworth_itd_cardinal_angles_and_symmetry() {
    let config = HrtfModelConfig::default_standard();
    let Ok(front) = compute_woodworth_itd(&config, 0.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(rear_pos) = compute_woodworth_itd(&config, 180.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(rear_neg) = compute_woodworth_itd(&config, -180.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(right) = compute_woodworth_itd(&config, 90.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(left) = compute_woodworth_itd(&config, -90.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(zenith) = compute_woodworth_itd(&config, 90.0, 90.0) else {
        assert!(false);
        return;
    };
    let Ok(max_itd_sec) = config.max_theoretical_itd_seconds() else {
        assert!(false);
        return;
    };

    assert!(front.itd_micros.abs() < 1e-9);
    assert!(rear_pos.itd_micros.abs() < 1e-6);
    assert!(rear_neg.itd_micros.abs() < 1e-6);
    assert!(zenith.itd_micros.abs() < 1e-6);
    assert!((right.itd_micros - max_itd_sec * 1_000_000.0).abs() < 1e-9);
    assert!((right.itd_micros - 655.815_389).abs() < 0.01);
    assert!((left.itd_micros + right.itd_micros).abs() < 1e-9);
    assert!(right.left_delay_samples > 31.0);
    assert_eq!(right.right_delay_samples, 0.0);
    assert!(left.right_delay_samples > 31.0);
    assert_eq!(left.left_delay_samples, 0.0);
}

#[test]
fn woodworth_itd_monotonic_in_front_right_quadrant() {
    let config = HrtfModelConfig::default_standard();
    let mut prev = -1.0_f64;
    for angle in [0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0] {
        let Ok(est) = compute_woodworth_itd(&config, angle, 0.0) else {
            assert!(false);
            return;
        };
        assert!(est.itd_micros > prev);
        prev = est.itd_micros;
    }
}

#[test]
fn simplified_ild_frequency_dependence_and_symmetry() {
    let config = HrtfModelConfig::default_standard();
    let Ok(low) = compute_simplified_ild(&config, 90.0, 0.0, 100.0) else {
        assert!(false);
        return;
    };
    let Ok(mid) = compute_simplified_ild(&config, 90.0, 0.0, 1_000.0) else {
        assert!(false);
        return;
    };
    let Ok(high) = compute_simplified_ild(&config, 90.0, 0.0, 8_000.0) else {
        assert!(false);
        return;
    };
    let Ok(left_high) = compute_simplified_ild(&config, -90.0, 0.0, 8_000.0) else {
        assert!(false);
        return;
    };

    assert!(low.ild_db < 1.0);
    assert!(mid.ild_db > low.ild_db);
    assert!(high.ild_db > mid.ild_db);
    assert!(high.ild_db < config.max_ild_db);
    assert!((high.ild_db + left_high.ild_db).abs() < 1e-9);
    assert!(high.right_gain_linear > high.left_gain_linear);
    assert!((high.right_gain_linear * high.left_gain_linear - 1.0).abs() < 1e-9);
}

#[test]
fn cone_of_confusion_matches_front_and_rear_mirror_angles() {
    let config = HrtfModelConfig::default_standard();
    let front_spec = AzimuthPointSpec {
        label: "front_30".to_string(),
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        frequency_hz: 2_000.0,
    };
    let rear_spec = AzimuthPointSpec {
        label: "rear_150".to_string(),
        azimuth_deg: 150.0,
        elevation_deg: 0.0,
        frequency_hz: 2_000.0,
    };
    let Ok(front_eval) = evaluate_azimuth_point(&config, &front_spec) else {
        assert!(false);
        return;
    };
    let Ok(rear_eval) = evaluate_azimuth_point(&config, &rear_spec) else {
        assert!(false);
        return;
    };

    assert!(!front_eval.is_rear_hemisphere);
    assert!(rear_eval.is_rear_hemisphere);
    assert_eq!(
        front_eval.cone_of_confusion_key,
        rear_eval.cone_of_confusion_key
    );
    assert!((front_eval.itd.itd_micros - rear_eval.itd.itd_micros).abs() < 1e-9);
    assert!((front_eval.ild.ild_db - rear_eval.ild.ild_db).abs() < 1e-9);
}

#[test]
fn ring_evaluation_generates_expected_count() {
    let config = HrtfModelConfig::default_standard();
    let Ok(ring) = build_azimuth_ring_evaluations(&config, 30.0, 0.0, 1_500.0) else {
        assert!(false);
        return;
    };
    assert_eq!(ring.len(), 12);
    let err = build_azimuth_ring_evaluations(&config, 0.0, 0.0, 1_500.0);
    assert!(matches!(
        err,
        Err(HrtfWoodworthSpecError::InvalidRingStepDeg { .. })
    ));
}

#[test]
fn observation_batch_report_and_determinism() {
    let config = HrtfModelConfig::default_standard();
    let specs = vec![
        AzimuthPointSpec {
            label: "front".to_string(),
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            frequency_hz: 2_000.0,
        },
        AzimuthPointSpec {
            label: "right_30".to_string(),
            azimuth_deg: 30.0,
            elevation_deg: 0.0,
            frequency_hz: 2_000.0,
        },
        AzimuthPointSpec {
            label: "rear_right_150".to_string(),
            azimuth_deg: 150.0,
            elevation_deg: 0.0,
            frequency_hz: 2_000.0,
        },
    ];
    let mut observations = BTreeMap::new();
    for spec in &specs {
        let Ok(eval) = evaluate_azimuth_point(&config, spec) else {
            assert!(false);
            return;
        };
        observations.insert(
            spec.label.clone(),
            AzimuthCueObservation {
                itd_micros: eval.itd.itd_micros + 2.0,
                ild_db: eval.ild.ild_db - 0.2,
            },
        );
    }

    let Ok(report_a) = verify_observation_batch(&config, &specs, &observations) else {
        assert!(false);
        return;
    };
    let Ok(report_b) = verify_observation_batch(&config, &specs, &observations) else {
        assert!(false);
        return;
    };

    assert!(report_a.all_passed);
    assert_eq!(report_a.passed_count, 3);
    assert_eq!(report_a.failed_count, 0);
    assert_eq!(report_a.fingerprint_fnv1a64, report_b.fingerprint_fnv1a64);
    assert_eq!(report_a.cone_groups.len(), 2);

    if let Some(item) = observations.get_mut("front") {
        item.itd_micros = 90.0;
    }
    let Ok(report_fail) = verify_observation_batch(&config, &specs, &observations) else {
        assert!(false);
        return;
    };
    assert!(!report_fail.all_passed);
    assert_eq!(report_fail.failed_count, 1);
}

#[test]
fn validation_errors_emit_chinese_messages() {
    let mut bad_cfg = HrtfModelConfig::default_standard();
    bad_cfg.head_radius_meters = 0.01;
    let Err(err) = bad_cfg.validate() else {
        assert!(false);
        return;
    };
    assert!(err.message_zh().contains("头模半径无效"));

    assert_eq!(normalize_signed_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    let bad_freq = compute_simplified_ild(&HrtfModelConfig::default_standard(), 0.0, 0.0, 5.0);
    assert!(matches!(
        bad_freq,
        Err(HrtfWoodworthSpecError::InvalidFrequencyHz { .. })
    ));
}
