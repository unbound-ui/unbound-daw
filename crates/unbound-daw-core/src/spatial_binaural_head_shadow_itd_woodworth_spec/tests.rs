use super::*;

#[test]
fn default_config_is_valid_and_in_range() {
    let cfg = WoodworthConfig::default();
    assert!(cfg.validate().is_ok());
    assert!((cfg.head_radius_cm() - 8.75).abs() < 1e-9);
    assert!((cfg.speed_of_sound_mps() - 343.0).abs() < 1e-9);
    assert!((cfg.sample_rate_hz() - 48_000.0).abs() < 1e-9);
    assert!((cfg.alpha_min() - 0.1).abs() < 1e-9);
    assert!((cfg.theta_min_deg() - 150.0).abs() < 1e-9);
    let max_us = cfg.max_itd_microseconds();
    assert!(max_us > 650.0 && max_us < 660.0);
}

#[test]
fn config_rejects_out_of_bounds_values() {
    let bad_radius_low = WoodworthConfig::new(0.074, 343.0, 48_000.0, 0.1, 150.0, false);
    assert!(matches!(
        bad_radius_low,
        Err(WoodworthSpecError::InvalidHeadRadius(_))
    ));
    let bad_radius_high = WoodworthConfig::new(0.106, 343.0, 48_000.0, 0.1, 150.0, false);
    assert!(matches!(
        bad_radius_high,
        Err(WoodworthSpecError::InvalidHeadRadius(_))
    ));
    let bad_speed = WoodworthConfig::new(0.0875, 290.0, 48_000.0, 0.1, 150.0, false);
    assert!(matches!(
        bad_speed,
        Err(WoodworthSpecError::InvalidSpeedOfSound(_))
    ));
    let bad_sr = WoodworthConfig::new(0.0875, 343.0, 4_000.0, 0.1, 150.0, false);
    assert!(matches!(
        bad_sr,
        Err(WoodworthSpecError::InvalidSampleRate(_))
    ));
    let bad_alpha = WoodworthConfig::new(0.0875, 343.0, 48_000.0, 0.01, 150.0, false);
    assert!(matches!(
        bad_alpha,
        Err(WoodworthSpecError::InvalidAlphaMin(_))
    ));
    let bad_theta = WoodworthConfig::new(0.0875, 343.0, 48_000.0, 0.1, 80.0, false);
    assert!(matches!(
        bad_theta,
        Err(WoodworthSpecError::InvalidThetaMinDeg(_))
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err = WoodworthSpecError::InvalidHeadRadius(0.05).to_string();
    assert!(err.contains("头围半径无效"));
    let err2 = WoodworthSpecError::DistanceTooClose {
        distance_m: 0.08,
        min_distance_m: 0.091875,
    }
    .to_string();
    assert!(err2.contains("声源距离过近"));
    let err3 = WoodworthSpecError::EmptyBatch.to_string();
    assert!(err3.contains("不能为空"));
}

#[test]
fn woodworth_itd_matches_analytical_values() {
    let cfg = WoodworthConfig::default();
    let front = SourceDirection::horizontal(0.0);
    assert!(front.is_ok());
    let front_dir = match front {
        Ok(d) => d,
        Err(_) => return,
    };
    let front_itd = compute_itd(&cfg, front_dir);
    assert!(front_itd.is_ok());
    if let Ok(r) = front_itd {
        assert!(r.itd_microseconds.abs() < 1e-9);
        assert!(r.left_delay.total_samples.abs() < 1e-9);
        assert!(r.right_delay.total_samples.abs() < 1e-9);
    }

    let right_dir = match SourceDirection::horizontal(90.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    if let Ok(r) = compute_itd(&cfg, right_dir) {
        let expected_s = (0.0875 / 343.0) * (PI * 0.5 + 1.0);
        assert!((r.itd_seconds - expected_s).abs() < 1e-12);
        assert!((r.itd_microseconds - expected_s * 1_000_000.0).abs() < 1e-6);
        assert!(r.right_delay.total_samples.abs() < 1e-9);
        assert!(r.left_delay.integer_samples >= 31);
        assert!(r.left_delay.fraction >= 0.0 && r.left_delay.fraction < 1.0);
    }

    let rear_dir = match SourceDirection::horizontal(180.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    if let Ok(r) = compute_itd(&cfg, rear_dir) {
        assert!(r.itd_microseconds.abs() < 1e-9);
    }
}

#[test]
fn woodworth_itd_scales_with_head_radius_and_elevation() {
    let small = match WoodworthConfig::new(0.075, 343.0, 48_000.0, 0.1, 150.0, false) {
        Ok(c) => c,
        Err(_) => return,
    };
    let large = match WoodworthConfig::new(0.105, 343.0, 48_000.0, 0.1, 150.0, false) {
        Ok(c) => c,
        Err(_) => return,
    };
    let right = match SourceDirection::horizontal(90.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let itd_small = match compute_itd(&small, right) {
        Ok(r) => r,
        Err(_) => return,
    };
    let itd_large = match compute_itd(&large, right) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(itd_large.itd_microseconds > itd_small.itd_microseconds);
    let ratio = itd_large.itd_microseconds / itd_small.itd_microseconds;
    assert!((ratio - 1.4).abs() < 1e-9);

    let elevated = match SourceDirection::new(90.0, 60.0, 2.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let itd_elev = match compute_itd(&small, elevated) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(itd_elev.itd_microseconds < itd_small.itd_microseconds);

    let zenith = match SourceDirection::new(90.0, 90.0, 2.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let itd_zenith = match compute_itd(&small, zenith) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(itd_zenith.itd_microseconds.abs() < 1e-9);
}

#[test]
fn brown_duda_head_shadow_alpha_and_filter_stability() {
    let cfg = WoodworthConfig::default();
    let alpha_ipsi = compute_head_shadow_alpha(&cfg, 0.0);
    assert!((alpha_ipsi - 2.0).abs() < 1e-9);

    let alpha_shadow = compute_head_shadow_alpha(&cfg, 150.0);
    assert!((alpha_shadow - cfg.alpha_min()).abs() < 1e-9);

    let clamped_cfg = match WoodworthConfig::new(0.0875, 343.0, 48_000.0, 0.1, 150.0, true) {
        Ok(c) => c,
        Err(_) => return,
    };
    let alpha_rear_clamped = compute_head_shadow_alpha(&clamped_cfg, 180.0);
    assert!((alpha_rear_clamped - clamped_cfg.alpha_min()).abs() < 1e-9);

    let alpha_rear_bright = compute_head_shadow_alpha(&cfg, 180.0);
    assert!(alpha_rear_bright > alpha_shadow);

    let ipsi_filter = match compute_head_shadow_filter(&cfg, 0.0) {
        Ok(f) => f,
        Err(_) => return,
    };
    let contra_filter = match compute_head_shadow_filter(&cfg, 150.0) {
        Ok(f) => f,
        Err(_) => return,
    };
    assert!(ipsi_filter.is_stable());
    assert!(contra_filter.is_stable());
    assert!(ipsi_filter.nyquist_gain_db > 0.0);
    assert!(contra_filter.nyquist_gain_db < 0.0);

    let dc_num = ipsi_filter.b0 + ipsi_filter.b1;
    let dc_den = 1.0 + ipsi_filter.a1;
    assert!((dc_num / dc_den - 1.0).abs() < 1e-12);

    let out = contra_filter.process_sample(1.0, 0.0, 0.0);
    assert!((out - contra_filter.b0).abs() < 1e-12);
}

#[test]
fn near_field_ild_enhances_as_distance_decreases() {
    let cfg = WoodworthConfig::default();
    let near_dir = match SourceDirection::horizontal_at_distance(90.0, 0.25) {
        Ok(d) => d,
        Err(_) => return,
    };
    let far_dir = match SourceDirection::horizontal_at_distance(90.0, 10.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let near_cue = match compute_binaural_cue(&cfg, near_dir) {
        Ok(c) => c,
        Err(_) => return,
    };
    let far_cue = match compute_binaural_cue(&cfg, far_dir) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(near_cue.near_field_ild.ild_db > far_cue.near_field_ild.ild_db);
    assert!(near_cue.near_field_ild.ild_db > 5.0);
    assert!(far_cue.near_field_ild.ild_db < 0.2);
    assert!(near_cue.near_field_ild.right_gain > near_cue.near_field_ild.left_gain);
    assert!(
        near_cue.near_field_ild.combined_high_freq_ild_db
            > far_cue.near_field_ild.combined_high_freq_ild_db
    );
}

#[test]
fn too_close_distance_is_rejected() {
    let cfg = WoodworthConfig::default();
    let dir = match SourceDirection::horizontal_at_distance(90.0, 0.08) {
        Ok(d) => d,
        Err(_) => return,
    };
    let res = compute_binaural_cue(&cfg, dir);
    assert!(matches!(
        res,
        Err(WoodworthSpecError::DistanceTooClose { .. })
    ));
}

#[test]
fn left_right_symmetry_holds_across_angles() {
    let cfg = WoodworthConfig::default();
    let tol = default_symmetry_tolerance();
    for az in [0.0, 15.0, 30.0, 45.0, 60.0, 90.0, 120.0, 150.0, 180.0] {
        let report = match verify_left_right_symmetry(&cfg, az, 10.0, 0.5, tol) {
            Ok(r) => r,
            Err(_) => return,
        };
        assert!(report.is_symmetric);
        assert!(report.itd_antisymmetry_error_us <= tol);
        assert!(report.delay_swap_error_samples <= tol);
        assert!(report.alpha_swap_error <= tol);
        assert!(report.filter_coeff_swap_error <= tol);
        assert!(report.ild_antisymmetry_error_db <= tol);
        assert!(report.gain_swap_error <= tol);
    }
}

#[test]
fn horizontal_cue_table_uses_ordered_map_and_rejects_empty() {
    let cfg = WoodworthConfig::default();
    assert!(matches!(
        build_horizontal_cue_table(&cfg, &[], 1.0),
        Err(WoodworthSpecError::EmptyBatch)
    ));
    let table = match build_horizontal_cue_table(&cfg, &[-90, 0, 45, 90], 1.0) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(table.entries.len(), 4);
    assert_eq!(table.checked_angles_deg.len(), 4);
    assert!(table.entries.contains_key(&-90));
    assert!(table.entries.contains_key(&90));
}
