use super::{
    ArrayDimension, DbapParams, PolarCoord, SpeakerArrayConfig, SpeakerArraySpec,
    SpeakerArraySpecError, SpeakerNode, SpeakerRole, Vec3, angular_distance_deg,
    normalize_azimuth_deg, planar_azimuth_gap_deg, rolloff_exponent_from_db,
};

#[test]
fn preset_2d_topology_validation_and_sector_stats() {
    let spec = match SpeakerArraySpec::preset_surround_5_0() {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let report = match spec.validate_topology() {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(report.dimension, ArrayDimension::Planar2D);
    assert_eq!(report.active_count, 5);
    assert_eq!(report.disabled_count, 0);
    assert!((report.min_observed_gap_deg - 30.0).abs() < 1.0e-6);
    assert!(report.violations.is_empty());
    assert!(report.fingerprint.starts_with("spkr-topo-v1:"));

    let stats = match report.azimuth_stats {
        Some(s) => s,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(stats.sorted_azimuths_deg.len(), 5);
    assert!((stats.smallest_gap_deg - 30.0).abs() < 1.0e-6);
    assert!((stats.largest_gap_deg - 140.0).abs() < 1.0e-6);
    assert!(stats.uniformity_score > 0.4 && stats.uniformity_score < 0.7);
}

#[test]
fn preset_3d_asymmetric_dome_topology_and_coverage() {
    let spec = match SpeakerArraySpec::preset_dome_3d_asymmetric() {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let report = match spec.validate_topology() {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(report.dimension, ArrayDimension::Spatial3D);
    assert_eq!(report.active_count, 8);
    assert!(report.azimuth_stats.is_none());
    assert!(report.min_observed_gap_deg >= 20.0);

    let full_cov = match spec.estimate_convex_coverage_3d() {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(full_cov);
}

#[test]
fn minimum_angular_separation_violation_and_warning() {
    let cfg = SpeakerArrayConfig {
        dimension: ArrayDimension::Planar2D,
        min_angular_separation_deg: 20.0,
        warn_angular_separation_deg: 35.0,
        ..SpeakerArrayConfig::default()
    };
    let mut spec = match SpeakerArraySpec::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let p1 = match PolarCoord::new(0.0, 0.0, 2.0).to_cartesian() {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let p2 = match PolarCoord::new(10.0, 0.0, 2.0).to_cartesian() {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(
        spec.register_speaker(SpeakerNode::new("A", p1, SpeakerRole::Center))
            .is_ok()
    );
    assert!(
        spec.register_speaker(SpeakerNode::new("B", p2, SpeakerRole::FullRange))
            .is_ok()
    );

    let err = spec.validate_topology();
    match err {
        Err(SpeakerArraySpecError::AngularSeparationViolation {
            first_id,
            second_id,
            separation_deg,
            min_required_deg,
        }) => {
            assert_eq!(first_id, "A");
            assert_eq!(second_id, "B");
            assert!((separation_deg - 10.0).abs() < 1.0e-6);
            assert!((min_required_deg - 20.0).abs() < 1.0e-6);
        }
        other => assert!(matches!(
            other,
            Err(SpeakerArraySpecError::AngularSeparationViolation { .. })
        )),
    }

    let colliding = match spec.find_colliding_pairs(15.0) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(colliding.len(), 1);
    assert!(colliding[0].is_violation);
}

#[test]
fn dbap_energy_conservation_and_rolloff_mapping() {
    let exp_6 = match rolloff_exponent_from_db(6.020599913279624) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!((exp_6 - 1.0).abs() < 1.0e-6);

    let spec = match SpeakerArraySpec::preset_surround_7_0() {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let params = DbapParams {
        rolloff_db: 6.0,
        spatial_blur_m: 0.1,
        target_power: 1.0,
        use_gain_bias: true,
        mute_disabled: true,
        enforce_power_conservation: true,
    };

    let fl_pos = match PolarCoord::new(-30.0, 0.0, 3.0).to_cartesian() {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let eval_on_speaker = match spec.evaluate_dbap(fl_pos, &params) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(eval_on_speaker.dominant_speaker_id, "FL");
    assert!((eval_on_speaker.total_power - 1.0).abs() < 1.0e-9);
    assert!(eval_on_speaker.power_error < 1.0e-9);
    assert!(eval_on_speaker.weights_by_id["FL"] > 0.9);
    assert!(eval_on_speaker.fingerprint.starts_with("dbap-v1:"));

    let eval_origin = match spec.evaluate_dbap(Vec3::new(0.0, 0.0, 0.0), &params) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!((eval_origin.total_power - 1.0).abs() < 1.0e-9);
    assert!((eval_origin.effective_speaker_count - 7.0).abs() < 1.0e-6);

    let higher_rolloff = DbapParams {
        rolloff_db: 12.0,
        ..params
    };
    let eval_steep = match spec.evaluate_dbap(Vec3::new(-1.0, 2.0, 0.0), &higher_rolloff) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let eval_gentle = match spec.evaluate_dbap(Vec3::new(-1.0, 2.0, 0.0), &params) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(eval_steep.effective_speaker_count < eval_gentle.effective_speaker_count);
}

#[test]
fn polar_roundtrip_and_trajectory_continuity() {
    let original = PolarCoord::new(-123.5, 18.0, 3.4);
    let cart = match original.to_cartesian() {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let back = match PolarCoord::from_cartesian(cart) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!((normalize_azimuth_deg(back.azimuth_deg) - original.azimuth_deg).abs() < 1.0e-6);
    assert!((back.elevation_deg - original.elevation_deg).abs() < 1.0e-6);
    assert!((back.radius_m - original.radius_m).abs() < 1.0e-6);
    assert!((planar_azimuth_gap_deg(-170.0, 170.0) - 20.0).abs() < 1.0e-6);

    let spec = match SpeakerArraySpec::preset_quad_planar() {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let params = DbapParams {
        spatial_blur_m: 0.4,
        ..DbapParams::default()
    };
    let mut points = Vec::new();
    for step in 0..=16 {
        let az = -180.0 + (step as f64) * 22.5;
        let pt = match PolarCoord::new(az, 0.0, 1.5).to_cartesian() {
            Ok(v) => v,
            Err(e) => {
                assert_eq!(e.to_string(), "");
                return;
            }
        };
        points.push(pt);
    }
    let evals = match spec.evaluate_trajectory(&points, &params) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(evals.len(), 17);
    let max_step = SpeakerArraySpec::max_gain_step_along_trajectory(&evals);
    assert!(max_step < 0.35);
}

#[test]
fn gain_bias_disable_mute_and_nearest_speaker() {
    let mut spec = match SpeakerArraySpec::preset_quad_planar() {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(spec.set_speaker_enabled("RR", false).is_ok());
    assert_eq!(spec.active_speaker_ids().len(), 3);
    assert!(!spec.active_speaker_ids().contains("RR"));

    let params = DbapParams::from_config(spec.config());
    let eval = match spec.evaluate_polar(PolarCoord::new(45.0, 0.0, 1.8), &params) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(!eval.weights_by_id.contains_key("RR"));
    assert_eq!(eval.dominant_speaker_id, "FR");

    let (nearest_id, nearest_angle) =
        match spec.compute_nearest_speaker_angle(Vec3::new(1.0, 1.0, 0.0)) {
            Ok(v) => v,
            Err(e) => {
                assert_eq!(e.to_string(), "");
                return;
            }
        };
    assert_eq!(nearest_id, "FR");
    assert!(nearest_angle < 1.0e-6);

    let full_cov = match spec.has_full_azimuth_coverage(150.0) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(!full_cov);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let cfg = SpeakerArrayConfig {
        default_rolloff_db: 30.0,
        ..SpeakerArrayConfig::default()
    };
    let err_cfg = SpeakerArraySpec::new(cfg);
    match err_cfg {
        Err(e) => assert!(e.to_string().contains("滚降系数")),
        Ok(_) => assert!(false),
    }

    let mut spec = match SpeakerArraySpec::preset_quad_planar() {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let dup = spec.register_speaker(SpeakerNode::new(
        "FL",
        Vec3::new(1.0, 1.0, 0.0),
        SpeakerRole::FullRange,
    ));
    match dup {
        Err(e) => assert!(e.to_string().contains("重复")),
        Ok(_) => assert!(false),
    }

    let bad_nan = spec.register_speaker(SpeakerNode::new(
        "BAD",
        Vec3::new(f64::NAN, 1.0, 0.0),
        SpeakerRole::FullRange,
    ));
    match bad_nan {
        Err(e) => assert!(e.to_string().contains("非有限")),
        Ok(_) => assert!(false),
    }

    let bad_z = spec.register_speaker(SpeakerNode::new(
        "HIGH",
        Vec3::new(1.0, 1.0, 1.0),
        SpeakerRole::HeightLayer,
    ));
    match bad_z {
        Err(e) => assert!(e.to_string().contains("垂直坐标")),
        Ok(_) => assert!(false),
    }

    let bad_angle = angular_distance_deg(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        ArrayDimension::Planar2D,
        "S1",
        "S2",
    );
    match bad_angle {
        Err(e) => assert!(e.to_string().contains("长度过小")),
        Ok(_) => assert!(false),
    }
}

#[test]
fn gain_bias_shifts_balance_and_preserves_power() {
    let mut spec = match SpeakerArraySpec::new(SpeakerArrayConfig::default()) {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(
        spec.register_speaker(
            SpeakerNode::new("L", Vec3::new(-2.0, 2.0, 0.0), SpeakerRole::FullRange)
                .with_gain_bias(2.0)
        )
        .is_ok()
    );
    assert!(
        spec.register_speaker(
            SpeakerNode::new("R", Vec3::new(2.0, 2.0, 0.0), SpeakerRole::FullRange)
                .with_gain_bias(1.0)
        )
        .is_ok()
    );
    let params = DbapParams {
        target_power: 2.0,
        ..DbapParams::default()
    };
    let eval = match spec.evaluate_dbap(Vec3::new(0.0, 2.0, 0.0), &params) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!((eval.total_power - 2.0).abs() < 1.0e-9);
    assert!((eval.weights_by_id["L"] / eval.weights_by_id["R"] - 2.0).abs() < 1.0e-9);
}
