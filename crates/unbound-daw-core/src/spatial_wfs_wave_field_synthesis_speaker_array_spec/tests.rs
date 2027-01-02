use super::*;

#[test]
fn test_error_kind_display_chinese() {
    let cases = [
        WfsErrorKind::InvalidParameter,
        WfsErrorKind::InvalidArrayConfig,
        WfsErrorKind::InvalidSourceConfig,
        WfsErrorKind::InvalidSampleRate,
        WfsErrorKind::InvalidSpeedOfSound,
        WfsErrorKind::InvalidWindowConfig,
        WfsErrorKind::ElementIndexOutOfBounds,
        WfsErrorKind::AliasingBudgetExceeded,
        WfsErrorKind::FocusedDistanceTooClose,
        WfsErrorKind::NumericOverflow,
        WfsErrorKind::EmptyCollection,
        WfsErrorKind::InconsistentState,
    ];
    for kind in cases {
        let text = kind.to_string();
        assert!(!text.is_empty());
        assert!(!text.is_ascii());
    }
    let err = WfsSpecError::invalid_param("sample_rate", "采样率不能为零");
    let formatted = err.to_string();
    assert!(formatted.contains("参数无效"));
    assert!(formatted.contains("sample_rate"));
    assert!(formatted.contains("采样率不能为零"));
}

#[test]
fn test_db_and_angle_conversions() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-9);
    assert!((db_to_linear(-6.0205999) - 0.5).abs() < 1e-5);
    assert_eq!(db_to_linear(-200.0), 0.0);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-9);
    assert!((linear_to_db(2.0) - 6.0205999).abs() < 1e-5);
    assert_eq!(linear_to_db(0.0), -144.0);
    assert_eq!(linear_to_db(f64::NAN), -144.0);
    assert!((rad_to_deg(deg_to_rad(45.0)) - 45.0).abs() < 1e-9);
    assert!((wrap_angle_rad(3.0 * PI) - PI).abs() < 1e-9);
    assert!((wrap_angle_rad(-3.0 * PI) - PI).abs() < 1e-9);
}

#[test]
fn test_vec2_operations_and_validation() -> WfsResult<()> {
    let a = Vec2::new(3.0, 4.0);
    let b = Vec2::new(0.0, 1.0);
    assert!((a.norm() - 5.0).abs() < 1e-9);
    assert!((a.norm_sq() - 25.0).abs() < 1e-9);
    assert!((a.dot(b) - 4.0).abs() < 1e-9);
    assert!((a.cross(b) - 3.0).abs() < 1e-9);
    assert!((a.distance_to(Vec2::zero()) - 5.0).abs() < 1e-9);
    let u = a.normalize()?;
    assert!((u.norm() - 1.0).abs() < 1e-9);
    let rotated = Vec2::new(1.0, 0.0).rotate(PI * 0.5);
    assert!(rotated.x.abs() < 1e-9);
    assert!((rotated.y - 1.0).abs() < 1e-9);
    assert!(rotated.angle_rad() > 1.5);
    assert!(Vec2::zero().normalize().is_err());
    assert!(Vec2::new(f64::INFINITY, 0.0).validate("pos").is_err());
    Ok(())
}

#[test]
fn test_acoustic_medium_config() -> WfsResult<()> {
    let room = AcousticMediumConfig::standard_room();
    room.validate()?;
    assert!((room.speed_of_sound_mps - 343.0).abs() < 1e-6);
    let wl = room.wavelength_m(343.0)?;
    assert!((wl - 1.0).abs() < 1e-6);
    let k = room.wavenumber_rad_m(343.0)?;
    assert!((k - 2.0 * PI).abs() < 1e-6);
    assert!(room.acoustic_impedance() > 400.0);

    let warm = AcousticMediumConfig::from_environment(30.0, 60.0, 101.325)?;
    assert!(warm.speed_of_sound_mps > room.speed_of_sound_mps);
    assert!(AcousticMediumConfig::compute_speed_of_sound(100.0, 50.0).is_err());
    assert!(AcousticMediumConfig::compute_speed_of_sound(20.0, 120.0).is_err());
    assert!(room.wavelength_m(0.0).is_err());
    Ok(())
}

#[test]
fn test_directivity_models_and_topology_labels() {
    assert_eq!(ArrayTopologyKind::Linear.label_zh(), "线性阵列");
    assert_eq!(ArrayTopologyKind::Circular.label_zh(), "环形闭环阵列");
    assert_eq!(ArrayTopologyKind::ArcSegment.label_zh(), "圆弧开环阵列");

    assert!((DirectivityModel::Omnidirectional.evaluate(-1.0) - 1.0).abs() < 1e-9);
    assert!((DirectivityModel::Cardioid.evaluate(1.0) - 1.0).abs() < 1e-9);
    assert!((DirectivityModel::Cardioid.evaluate(-1.0) - 0.0).abs() < 1e-9);
    assert!((DirectivityModel::Subcardioid.evaluate(0.0) - 0.7).abs() < 1e-9);
    assert!((DirectivityModel::Dipole.evaluate(-0.5) - 0.5).abs() < 1e-9);
    assert!((DirectivityModel::BaffleHalfSpace.evaluate(-0.2) - 0.0).abs() < 1e-9);
    assert!((DirectivityModel::BaffleHalfSpace.evaluate(0.6) - 0.6).abs() < 1e-9);
    assert!(DirectivityModel::Supercardioid.evaluate(1.0) > 0.99);
    assert!(!DirectivityModel::Cardioid.label_zh().is_empty());
}

#[test]
fn test_linear_array_build_and_stats() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let cfg = LinearArrayConfig::standard_16ch();
    assert!((cfg.total_length_m() - 2.25).abs() < 1e-9);
    let array = cfg.build_spec(medium)?;
    assert_eq!(array.element_count(), 16);
    assert_eq!(array.active_element_count(), 16);
    assert!((array.min_spacing_m() - 0.15).abs() < 1e-9);
    assert!((array.max_spacing_m() - 0.15).abs() < 1e-9);
    assert!((array.mean_spacing_m() - 0.15).abs() < 1e-9);
    assert!((array.total_aperture_m() - 2.25).abs() < 1e-6);
    assert!(array.element_by_id("L001").is_some());
    assert!(array.element_by_id("L999").is_none());

    let hist = array.spacing_histogram(0.05)?;
    assert_eq!(hist.values().sum::<usize>(), 16);
    let summary = array.summary_map();
    assert_eq!(summary.get("element_count"), Some(&16.0));

    let mut invalid = cfg.clone();
    invalid.element_count = 1;
    assert!(invalid.validate().is_err());
    let mut bad_spacing = cfg;
    bad_spacing.element_spacing_m = 0.001;
    assert!(bad_spacing.validate().is_err());
    Ok(())
}

#[test]
fn test_circular_and_arc_array_build() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let ring_cfg = CircularArrayConfig::standard_32ch_ring(2.0);
    assert!(ring_cfg.is_closed_ring());
    assert!(ring_cfg.arc_spacing_m() >= ring_cfg.chord_spacing_m());
    let ring = ring_cfg.build_spec(medium)?;
    assert_eq!(ring.topology, ArrayTopologyKind::Circular);
    assert_eq!(ring.element_count(), 32);
    for elem in &ring.elements {
        let dist = elem.position.distance_to(Vec2::zero());
        assert!((dist - 2.0).abs() < 1e-6);
        assert!(elem.normal.dot(elem.position) < 0.0);
    }

    let arc_cfg = CircularArrayConfig {
        name: "半圆弧阵列".to_string(),
        element_count: 17,
        radius_m: 1.5,
        center: Vec2::zero(),
        start_angle_rad: 0.0,
        arc_span_rad: PI,
        inward_facing: false,
        directivity: DirectivityModel::Omnidirectional,
        default_max_spl_db: 105.0,
    };
    assert!(!arc_cfg.is_closed_ring());
    let arc = arc_cfg.build_spec(medium)?;
    assert_eq!(arc.topology, ArrayTopologyKind::ArcSegment);
    assert_eq!(arc.element_count(), 17);
    Ok(())
}

#[test]
fn test_speaker_element_validation_errors() {
    let base = SpeakerElement {
        id: "S01".to_string(),
        index: 0,
        position: Vec2::zero(),
        normal: Vec2::new(0.0, 1.0),
        spacing_left_m: 0.15,
        spacing_right_m: 0.15,
        effective_spacing_m: 0.15,
        directivity: DirectivityModel::Cardioid,
        max_spl_db: 108.0,
        gain_trim_db: 0.0,
        polarity_inverted: true,
        active: true,
    };
    assert!(base.validate().is_ok());
    assert!((base.linear_trim() + 1.0).abs() < 1e-9);

    let mut bad_normal = base.clone();
    bad_normal.normal = Vec2::new(0.0, 2.0);
    assert!(bad_normal.validate().is_err());

    let mut bad_id = base.clone();
    bad_id.id = "   ".to_string();
    assert!(bad_id.validate().is_err());

    let mut bad_spl = base;
    bad_spl.max_spl_db = 200.0;
    assert!(bad_spl.validate().is_err());
}

#[test]
fn test_taper_windows_symmetry_and_comparison() -> WfsResult<()> {
    let cfg = TaperConfig {
        kind: TaperWindowKind::Hann,
        edge_fraction: 0.25,
        floor_gain: 0.0,
    };
    let vec = cfg.compute_window_vector(17)?;
    assert_eq!(vec.len(), 17);
    assert!(vec[0].abs() < 1e-6);
    assert!(vec[16].abs() < 1e-6);
    assert!((vec[8] - 1.0).abs() < 1e-6);
    for idx in 0..8 {
        assert!((vec[idx] - vec[16 - idx]).abs() < 1e-9);
    }
    let loss = cfg.energy_loss_db(17)?;
    assert!(loss < 0.0);

    let rows = compare_taper_windows(32, 0.2)?;
    assert_eq!(rows.len(), 8);
    assert!((rows[0].energy_loss_db - 0.0).abs() < 1e-9);
    assert!(rows[5].side_lobe_suppression_db > rows[0].side_lobe_suppression_db);
    assert!(compare_taper_windows(0, 0.2).is_err());
    Ok(())
}

#[test]
fn test_taper_validation_and_floor_gain() -> WfsResult<()> {
    let bad_edge = TaperConfig {
        kind: TaperWindowKind::Tukey,
        edge_fraction: 0.8,
        floor_gain: 0.0,
    };
    assert!(bad_edge.validate().is_err());

    let bad_floor = TaperConfig {
        kind: TaperWindowKind::Linear,
        edge_fraction: 0.2,
        floor_gain: 1.5,
    };
    assert!(bad_floor.validate().is_err());

    let floored = TaperConfig {
        kind: TaperWindowKind::RaisedCosine,
        edge_fraction: 0.25,
        floor_gain: 0.1,
    };
    let weights = floored.compute_window_vector(16)?;
    assert!((weights[0] - 0.1).abs() < 1e-6);
    assert!((weights[15] - 0.1).abs() < 1e-6);
    assert!((weights[8] - 1.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_pre_eq_filter_spec_and_interpolation_modes() -> WfsResult<()> {
    let eq = PreEqFilterSpec::standard_wfs_25d(48000.0);
    eq.validate()?;
    assert!((eq.nyquist_hz() - 24000.0).abs() < 1e-9);
    let low_db = eq.magnitude_response_db_at(50.0)?;
    let mid_db = eq.magnitude_response_db_at(400.0)?;
    let high_db = eq.magnitude_response_db_at(4000.0)?;
    assert!((low_db - 0.0).abs() < 1e-9);
    assert!((mid_db - 6.0).abs() < 1e-6);
    assert!(high_db > mid_db);

    assert_eq!(DelayInterpolationMode::Nearest.tap_count(), 1);
    assert_eq!(DelayInterpolationMode::Linear.tap_count(), 2);
    assert_eq!(DelayInterpolationMode::CubicHermite.tap_count(), 4);
    assert_eq!(DelayInterpolationMode::Lagrange4.tap_count(), 4);
    assert_eq!(DelayInterpolationMode::ThiranAllpass.tap_count(), 4);
    assert!(!DelayInterpolationMode::ThiranAllpass.label_zh().is_empty());

    let mut bad_eq = eq;
    bad_eq.low_shelf_hz = 2000.0;
    assert!(bad_eq.validate().is_err());
    Ok(())
}

#[test]
fn test_non_focused_point_driving_matrix_symmetry() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let array = LinearArrayConfig::standard_16ch().build_spec(medium)?;
    let source = VirtualSourceSpec::non_focused_point("S_CENTER", Vec2::new(0.0, -2.0), 0.0);
    let config = DrivingFunctionConfig::standard(48000.0);

    let matrix = evaluate_driving_matrix(&array, &source, &config)?;
    assert_eq!(matrix.source_id, "S_CENTER");
    assert_eq!(matrix.focus_mode, SourceFocusMode::NonFocusedPoint);
    assert_eq!(matrix.entries.len(), 16);
    assert!(matrix.active_count > 0);
    assert!(matrix.min_delay_sec >= 0.0);
    assert!(matrix.max_delay_sec > matrix.min_delay_sec);
    assert!(matrix.peak_gain > 0.0);
    assert!(matrix.rms_gain > 0.0);

    let left_mid = &matrix.entries[7];
    let right_mid = &matrix.entries[8];
    assert!((left_mid.signed_delay_sec - right_mid.signed_delay_sec).abs() < 1e-9);
    assert!((left_mid.final_gain - right_mid.final_gain).abs() < 1e-9);

    let gain_map = matrix.to_gain_map();
    let delay_map = matrix.to_delay_sample_map();
    let stats = matrix.summary_stats();
    assert_eq!(gain_map.len(), 16);
    assert_eq!(delay_map.len(), 16);
    assert!(stats.contains_key("peak_to_rms_ratio"));
    Ok(())
}

#[test]
fn test_focused_source_time_reversal_and_margin_guard() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let array = LinearArrayConfig::standard_16ch().build_spec(medium)?;
    let source =
        VirtualSourceSpec::focused_point("S_FOCUS", Vec2::new(0.0, 1.2), Vec2::new(0.0, 1.0), 0.0);
    let mut config = DrivingFunctionConfig::standard(48000.0);
    config.normalize_delay_to_min = false;
    config.allow_negative_delays = true;

    let matrix = evaluate_driving_matrix(&array, &source, &config)?;
    assert_eq!(matrix.focus_mode, SourceFocusMode::FocusedPoint);
    assert!(matrix.min_delay_sec < 0.0);
    assert!(matrix.entries.iter().any(|e| e.is_focused_active));

    let too_close = VirtualSourceSpec::focused_point(
        "S_BAD",
        Vec2::new(-0.075, 0.01),
        Vec2::new(0.0, 1.0),
        0.0,
    );
    let err = evaluate_driving_matrix(&array, &too_close, &config);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.kind, WfsErrorKind::FocusedDistanceTooClose);
    }
    Ok(())
}

#[test]
fn test_plane_wave_driving_matrix() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let array = LinearArrayConfig::standard_16ch().build_spec(medium)?;
    let dir = Vec2::new(0.5, 0.8660254).normalize()?;
    let source = VirtualSourceSpec::plane_wave("PW_30", dir, -6.0);
    let config = DrivingFunctionConfig::standard(48000.0);

    let matrix = evaluate_driving_matrix(&array, &source, &config)?;
    assert_eq!(matrix.focus_mode, SourceFocusMode::PlaneWave);
    assert!(matrix.active_count > 0);
    assert!(matrix.delay_span_sec > 0.0);
    Ok(())
}

#[test]
fn test_spatial_aliasing_estimation_and_risk_levels() -> WfsResult<()> {
    let c = 343.0;
    let broad = compute_broadside_aliasing_hz(c, 0.15)?;
    let nominal = compute_aliasing_frequency_hz(c, 0.15, 0.5)?;
    let grazing = compute_aliasing_frequency_hz(c, 0.15, 1.0)?;
    assert!(nominal > grazing);
    assert!((broad - grazing).abs() < 1e-6);
    assert!((broad - 1143.3333).abs() < 0.5);

    assert_eq!(
        AliasingRiskLevel::from_ratio(500.0, 1000.0),
        AliasingRiskLevel::Negligible
    );
    assert_eq!(
        AliasingRiskLevel::from_ratio(1000.0, 1000.0),
        AliasingRiskLevel::Low
    );
    assert_eq!(
        AliasingRiskLevel::from_ratio(2000.0, 1000.0),
        AliasingRiskLevel::Moderate
    );
    assert_eq!(
        AliasingRiskLevel::from_ratio(4000.0, 1000.0),
        AliasingRiskLevel::High
    );
    assert_eq!(
        AliasingRiskLevel::from_ratio(8000.0, 1000.0),
        AliasingRiskLevel::Critical
    );
    assert!(AliasingRiskLevel::Low.is_acceptable());
    assert!(!AliasingRiskLevel::Moderate.is_acceptable());

    let medium = AcousticMediumConfig::standard_room();
    let array = LinearArrayConfig::standard_16ch().build_spec(medium)?;
    let sources = vec![VirtualSourceSpec::non_focused_point(
        "S1",
        Vec2::new(0.0, -3.0),
        0.0,
    )];
    let report = estimate_spatial_aliasing(&array, &sources, 4000.0)?;
    assert!(!report.pass_budget);
    assert!(!report.suppression_plan.strategies_zh.is_empty());
    assert!(report.summary_zh.contains("标称混叠频率"));
    assert!(report.per_source_aliasing_hz.contains_key("S1"));
    Ok(())
}

#[test]
fn test_scene_snapshot_solo_mute_and_audit_report() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let array = LinearArrayConfig::standard_16ch().build_spec(medium)?;
    let mut s1 = VirtualSourceSpec::non_focused_point("S1", Vec2::new(-1.0, -2.0), 0.0);
    s1.solo = true;
    let mut s2 = VirtualSourceSpec::non_focused_point("S2", Vec2::new(1.0, -2.0), 0.0);
    s2.mute = true;
    let s3 = VirtualSourceSpec::focused_point("S3", Vec2::new(0.0, 1.0), Vec2::new(0.0, 1.0), 0.0);

    let scene = SourceSceneSpec {
        scene_name: "测试混音场景".to_string(),
        sources: vec![s1, s2, s3],
        master_gain_db: -3.0,
        sample_rate_hz: 48000.0,
        target_listener: Vec2::new(0.0, 2.0),
    };
    scene.validate()?;
    let active = scene.active_sources();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].id, "S1");
    let counts = scene.count_by_mode();
    assert_eq!(counts.get(&SourceFocusMode::NonFocusedPoint), Some(&2));
    assert_eq!(counts.get(&SourceFocusMode::FocusedPoint), Some(&1));

    let mut config = DrivingFunctionConfig::standard(48000.0);
    config.aperture_policy.taper.kind = TaperWindowKind::Rectangular;
    let snapshot = evaluate_scene_snapshot(&array, &scene, &config, 1000.0)?;
    assert_eq!(snapshot.driving_results.len(), 1);
    assert!(snapshot.total_active_links > 0);
    let summary = format_summary_report(&snapshot);
    assert!(summary.contains("波场合成场景评估"));

    let audit = audit_wfs_setup(&array, &scene, &config, 1000.0)?;
    assert!(audit.passed);
    assert!(audit.tags.contains("rectangular_window"));
    assert!(audit.metrics.contains_key("nominal_aliasing_hz"));
    Ok(())
}

#[test]
fn test_recommended_linear_array_for_bandwidth() -> WfsResult<()> {
    let medium = AcousticMediumConfig::standard_room();
    let cfg = recommended_linear_array_for_bandwidth("宽带建议阵列", 2.0, 2000.0, medium)?;
    assert!(cfg.element_spacing_m <= 0.086);
    assert!(cfg.element_count >= 24);
    assert!(recommended_linear_array_for_bandwidth("非法", 0.0, 2000.0, medium).is_err());
    Ok(())
}
