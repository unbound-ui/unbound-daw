use super::*;

#[test]
fn center_source_is_symmetric_and_zero_itd() {
    let cfg = HeadModelConfig::default();
    let pose = SourcePose::new(0.6, 0.0, 0.0);
    let eval = evaluate_nearfield_filters(&cfg, &pose);
    assert!(eval.is_ok());
    if let Ok(e) = eval {
        assert!(e.is_near_field);
        assert!(e.itd_ms.abs() < 1e-9);
        assert!(e.ild_low_db.abs() < 1e-6);
        assert!(e.ild_mid_db.abs() < 1e-6);
        assert!(e.ild_high_db.abs() < 1e-6);
        assert!(e.left.is_all_stable());
        assert!(e.right.is_all_stable());
        assert!(e.verify_checksum());
        let summary = e.format_summary_zh();
        assert!(summary.contains("近场"));
    }
}

#[test]
fn right_nearfield_source_boosts_right_and_shadows_left() {
    let cfg = HeadModelConfig::default();
    let pose = SourcePose::new(0.25, 90.0, 0.0);
    let eval = evaluate_nearfield_filters(&cfg, &pose);
    assert!(eval.is_ok());
    if let Ok(e) = eval {
        assert!(e.is_near_field);
        assert!(e.itd_ms > 0.5);
        assert!(e.left.delay_samples > e.right.delay_samples);
        assert!(e.right.ear_distance_m < e.left.ear_distance_m);
        assert!(e.ild_low_db > 0.0);
        assert!(e.ild_mid_db > e.ild_low_db * 0.5);
        assert!(e.ild_high_db > e.ild_low_db);
        assert!(e.right.shelf_gain_db > e.left.shelf_gain_db);
        assert!(e.warnings.contains(&ProximityWarning::ExtremeProximity));
        assert!(e.left.is_all_stable());
        assert!(e.right.is_all_stable());
        assert!(e.verify_checksum());
    }
}

#[test]
fn nearfield_itd_exceeds_farfield_woodworth() {
    let cfg = HeadModelConfig::default();
    let az = 90.0_f64.to_radians();
    let el = 0.0_f64;
    let far =
        compute_woodworth_farfield_itd_seconds(cfg.head_radius_m, cfg.speed_of_sound_mps, az, el);
    let near =
        compute_nearfield_itd_seconds(cfg.head_radius_m, cfg.speed_of_sound_mps, az, el, 0.2);
    let very_far =
        compute_nearfield_itd_seconds(cfg.head_radius_m, cfg.speed_of_sound_mps, az, el, 10.0);
    assert!(near > far);
    assert!((very_far - far).abs() < 1e-6);
}

#[test]
fn distance_clamp_policy_strict_vs_safe_sphere() {
    let mut strict = HeadModelConfig::default();
    strict.clamp_policy = DistanceClampPolicy::StrictReject;
    let too_close = SourcePose::new(0.05, 45.0, 0.0);
    let res = evaluate_nearfield_filters(&strict, &too_close);
    assert!(matches!(
        res,
        Err(NearFieldError::InvalidSourceDistance { .. })
    ));

    let mut clamped = HeadModelConfig::default();
    clamped.clamp_policy = DistanceClampPolicy::ClampToSafeSphere;
    let res_ok = evaluate_nearfield_filters(&clamped, &too_close);
    assert!(res_ok.is_ok());
    if let Ok(e) = res_ok {
        assert!((e.effective_distance_m - clamped.min_safe_distance_m()).abs() < 1e-9);
        assert!(e.warnings.contains(&ProximityWarning::DistanceClamped));
    }
}

#[test]
fn disabled_mode_is_transparent_unity_response() {
    let mut cfg = HeadModelConfig::default();
    cfg.mode = ProximityFilterMode::Disabled;
    let pose = SourcePose::new(0.3, -60.0, 15.0);
    let eval = evaluate_nearfield_filters(&cfg, &pose);
    assert!(eval.is_ok());
    if let Ok(e) = eval {
        assert!(e.itd_ms.abs() < 1e-9);
        assert!(e.ild_low_db.abs() < 1e-6);
        assert!(e.ild_mid_db.abs() < 1e-6);
        assert!(e.ild_high_db.abs() < 1e-6);
        let resp = evaluate_frequency_response(&e, &[100.0, 1000.0, 8000.0], cfg.sample_rate_hz);
        assert!(resp.is_ok());
        if let Ok(points) = resp {
            for pt in points {
                assert!(pt.left_mag_db.abs() < 1e-6);
                assert!(pt.right_mag_db.abs() < 1e-6);
                assert!(pt.ild_db.abs() < 1e-6);
            }
        }
    }
}

#[test]
fn streaming_processor_is_finite_and_tracks_left_source() {
    let cfg = HeadModelConfig::default();
    let pose = SourcePose::new(0.3, -90.0, 0.0);
    let eval = evaluate_nearfield_filters(&cfg, &pose);
    assert!(eval.is_ok());
    if let Ok(e) = eval {
        let proc_res = BinauralFilterState::new(e, cfg.sample_rate_hz, 0.05);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_state) = proc_res {
            let input: Vec<f64> = (0..512)
                .map(|i| (2.0 * PI * 440.0 * (i as f64) / cfg.sample_rate_hz).sin() * 0.5)
                .collect();
            let mut left = vec![0.0; 512];
            let mut right = vec![0.0; 512];
            let ok = proc_state.process_block(&input, &mut left, &mut right);
            assert!(ok.is_ok());
            assert!(left.iter().all(|v| v.is_finite()));
            assert!(right.iter().all(|v| v.is_finite()));
            let left_rms: f64 = (left[128..].iter().map(|v| v * v).sum::<f64>() / 384.0).sqrt();
            let right_rms: f64 = (right[128..].iter().map(|v| v * v).sum::<f64>() / 384.0).sqrt();
            assert!(left_rms > right_rms * 1.2);
        }
    }
}

#[test]
fn environment_config_and_validation_errors_are_simplified_chinese() {
    let cfg = HeadModelConfig::default().with_environment(25.0, 20.0);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        assert!(c.speed_of_sound_mps > 343.0);
        assert!(c.air_absorption_db_per_m > 0.08);
    }

    let bad_rate = HeadModelConfig::default().with_environment(90.0, 50.0);
    assert!(bad_rate.is_err());
    if let Err(err) = bad_rate {
        assert!(err.to_string().contains("环境温度"));
    }

    let bad_az = evaluate_nearfield_filters(
        &HeadModelConfig::default(),
        &SourcePose::new(1.0, 220.0, 0.0),
    );
    assert!(bad_az.is_err());
    if let Err(err) = bad_az {
        assert!(err.to_string().contains("方位角"));
    }
}

#[test]
fn scene_registry_manages_sources_deterministically() {
    let cfg = HeadModelConfig::default();
    let reg_res = NearFieldSceneRegistry::new(cfg, 8);
    assert!(reg_res.is_ok());
    if let Ok(mut reg) = reg_res {
        assert!(
            reg.register_source("vocal_main", SourcePose::new(0.28, 0.0, 0.0), None)
                .is_ok()
        );
        assert!(
            reg.register_source(
                "guitar_r",
                SourcePose::new(0.45, 75.0, 5.0),
                Some(ProximityFilterMode::BroadcastIntimate)
            )
            .is_ok()
        );
        assert!(matches!(
            reg.register_source("vocal_main", SourcePose::new(0.5, 0.0, 0.0), None),
            Err(NearFieldError::DuplicateSourceId { .. })
        ));
        assert!(matches!(
            reg.register_source(" bad ", SourcePose::new(0.5, 0.0, 0.0), None),
            Err(NearFieldError::InvalidSourceId { .. })
        ));
        let report_a = reg.evaluate_scene();
        let report_b = reg.evaluate_scene();
        assert!(report_a.is_ok() && report_b.is_ok());
        if let (Ok(ra), Ok(rb)) = (report_a, report_b) {
            assert_eq!(ra.evaluations.len(), 2);
            assert_eq!(ra.near_field_count, 2);
            assert_eq!(ra.scene_fingerprint_fnv1a, rb.scene_fingerprint_fnv1a);
            assert!(ra.format_summary_zh().contains("场景指纹"));
        }
        assert!(
            reg.update_pose("guitar_r", SourcePose::new(8.0, 75.0, 5.0))
                .is_ok()
        );
        let far_eval = reg.evaluate_source("guitar_r");
        assert!(far_eval.is_ok());
        if let Ok(fe) = far_eval {
            assert!(!fe.is_near_field);
            assert!(
                fe.warnings
                    .contains(&ProximityWarning::HighFrequencyAirRollOff)
            );
        }
        assert!(reg.remove_source("vocal_main").is_ok());
        assert_eq!(reg.source_count(), 1);
    }
}
