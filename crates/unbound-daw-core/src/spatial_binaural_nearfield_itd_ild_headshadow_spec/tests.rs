use super::{
    BinauralEar, BinauralNearfieldConfig, NearfieldCompensationMode, NearfieldSourcePose,
    compute_band_ild, compute_head_shadow_filters, compute_itd_delay, evaluate_nearfield_frame,
    validate_config, validate_pose, verify_symmetry_conservation,
};

fn default_config() -> BinauralNearfieldConfig {
    BinauralNearfieldConfig::default()
}

#[test]
fn woodworth_itd_matches_analytical_value_at_90_degrees() {
    let mut cfg = default_config();
    cfg.mode = NearfieldCompensationMode::FarFieldWoodworth;
    let pose = NearfieldSourcePose {
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        distance_m: 2.0,
    };
    let result = match compute_itd_delay(&cfg, &pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let target_ms = (cfg.head_radius_m / cfg.speed_of_sound_mps)
        * (1.0 + core::f64::consts::FRAC_PI_2)
        * 1_000.0;
    assert!((result.woodworth_itd_ms - target_ms).abs() < 1e-9);
    assert!((result.effective_itd_ms - target_ms).abs() < 1e-9);
    assert!(result.left_delay_ms > 0.0);
    assert!(result.right_delay_ms.abs() < 1e-12);
}

#[test]
fn nearfield_ratio_correction_boosts_itd_and_decays_to_farfield() {
    let cfg = default_config();
    let close_pose = NearfieldSourcePose {
        azimuth_deg: 60.0,
        elevation_deg: 0.0,
        distance_m: 0.20,
    };
    let mid_pose = NearfieldSourcePose {
        azimuth_deg: 60.0,
        elevation_deg: 0.0,
        distance_m: 0.60,
    };
    let far_pose = NearfieldSourcePose {
        azimuth_deg: 60.0,
        elevation_deg: 0.0,
        distance_m: 2.50,
    };

    let close = match compute_itd_delay(&cfg, &close_pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let mid = match compute_itd_delay(&cfg, &mid_pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let far = match compute_itd_delay(&cfg, &far_pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert!(close.nearfield_correction_factor > mid.nearfield_correction_factor);
    assert!(mid.nearfield_correction_factor >= far.nearfield_correction_factor);
    assert!((far.nearfield_correction_factor - 1.0).abs() < 1e-12);
    assert!(close.effective_itd_ms > far.effective_itd_ms);
}

#[test]
fn spherical_nearfield_mode_uses_exact_ear_path_difference() {
    let mut cfg = default_config();
    cfg.mode = NearfieldCompensationMode::SphericalNearField;
    let pose = NearfieldSourcePose {
        azimuth_deg: 45.0,
        elevation_deg: 0.0,
        distance_m: 0.30,
    };
    let result = match compute_itd_delay(&cfg, &pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let target_ms =
        ((result.left_distance_m - result.right_distance_m) / cfg.speed_of_sound_mps) * 1_000.0;
    assert!((result.effective_itd_ms - target_ms).abs() < 1e-9);
    assert!(result.left_distance_m > result.right_distance_m);
}

#[test]
fn band_ild_increases_monotonically_with_frequency() {
    let cfg = default_config();
    let pose = NearfieldSourcePose {
        azimuth_deg: 75.0,
        elevation_deg: 0.0,
        distance_m: 0.40,
    };
    let bands = match compute_band_ild(&cfg, &pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(bands.len(), cfg.band_centers_hz.len());

    let mut prev_ild = -1.0_f64;
    for (&freq, item) in &bands {
        assert_eq!(freq, item.frequency_hz);
        assert!(item.total_ild_db > prev_ild);
        assert!(item.right_gain_linear > item.left_gain_linear);
        prev_ild = item.total_ild_db;
    }
}

#[test]
fn head_shadow_cutoff_drops_on_contralateral_ear() {
    let cfg = default_config();
    let right_source = NearfieldSourcePose {
        azimuth_deg: 80.0,
        elevation_deg: 0.0,
        distance_m: 0.25,
    };
    let (left, right) = match compute_head_shadow_filters(&cfg, &right_source) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(left.ear, BinauralEar::Left);
    assert_eq!(right.ear, BinauralEar::Right);
    assert!(left.cutoff_hz < right.cutoff_hz);
    assert!(left.one_pole_alpha > 0.0 && left.one_pole_alpha < 1.0);
    assert!(right.one_pole_alpha > left.one_pole_alpha);
    assert!(left.attenuation_at_4khz_db < right.attenuation_at_4khz_db);
}

#[test]
fn zero_azimuth_and_mirror_symmetry_are_conserved() {
    let cfg = default_config();
    let report = match verify_symmetry_conservation(&cfg, 55.0, 0.35) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!(report.is_conserved);
    assert!(report.violated_bands_hz.is_empty());
    assert!(report.zero_azimuth_itd_delta_ms <= cfg.symmetry_tolerance_ms);
    assert!(report.zero_azimuth_max_ild_delta_db <= cfg.symmetry_tolerance_db);
    assert!(report.zero_azimuth_cutoff_delta_hz <= cfg.symmetry_tolerance_hz);
    assert!(report.mirror_itd_error_ms <= cfg.symmetry_tolerance_ms);
    assert!(report.mirror_max_ild_error_db <= cfg.symmetry_tolerance_db);
    assert!(report.mirror_cutoff_error_hz <= cfg.symmetry_tolerance_hz);
}

#[test]
fn negative_azimuth_delays_right_ear_and_mirrors_frame() {
    let cfg = default_config();
    let pos_pose = NearfieldSourcePose {
        azimuth_deg: 40.0,
        elevation_deg: 10.0,
        distance_m: 0.50,
    };
    let neg_pose = NearfieldSourcePose {
        azimuth_deg: -40.0,
        elevation_deg: 10.0,
        distance_m: 0.50,
    };
    let pos = match evaluate_nearfield_frame(&cfg, &pos_pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let neg = match evaluate_nearfield_frame(&cfg, &neg_pose) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!((pos.itd.effective_itd_ms + neg.itd.effective_itd_ms).abs() < 1e-9);
    assert!((pos.itd.left_delay_ms - neg.itd.right_delay_ms).abs() < 1e-9);
    assert!((pos.left_shadow.cutoff_hz - neg.right_shadow.cutoff_hz).abs() < 1e-9);
    assert!(pos.energy_balance_ratio >= 1.0);
}

#[test]
fn validation_rejects_invalid_config_and_pose_with_chinese_messages() {
    let mut bad_cfg = default_config();
    bad_cfg.head_radius_m = 0.01;
    let err = validate_config(&bad_cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.code, "INVALID_HEAD_RADIUS");
        assert!(e.message.contains("头模半径"));
    }

    let mut dup_cfg = default_config();
    dup_cfg.band_centers_hz = vec![1_000, 1_000];
    let dup_err = validate_config(&dup_cfg);
    assert!(dup_err.is_err());
    if let Err(e) = dup_err {
        assert_eq!(e.code, "DUPLICATE_BAND_FREQUENCY");
        assert!(e.message.contains("重复"));
    }

    let cfg = default_config();
    let too_close = NearfieldSourcePose {
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        distance_m: 0.05,
    };
    let pose_err = validate_pose(&cfg, &too_close);
    assert!(pose_err.is_err());
    if let Err(e) = pose_err {
        assert_eq!(e.code, "INVALID_DISTANCE");
        assert!(e.message.contains("距离"));
    }
}
