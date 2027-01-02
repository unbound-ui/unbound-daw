use super::*;

fn must_solve(scene: &ShoeboxScene) -> ShoeboxSolveReport {
    match solve_shoebox_image_sources(scene) {
        Ok(report) => report,
        Err(err) => {
            assert!(false, "求解失败：{}", err);
            fallback_report(scene)
        }
    }
}

fn fallback_report(scene: &ShoeboxScene) -> ShoeboxSolveReport {
    let direct = build_direct_sound_tap(scene);
    let rt60 = estimate_rt60(
        &scene.dimensions,
        &scene.materials,
        scene.speed_of_sound_m_s,
        scene.use_air_absorption,
    );
    let mixing_time = estimate_mixing_time(
        &scene.dimensions,
        &rt60,
        scene.speed_of_sound_m_s,
        scene.config.mixing_time_method,
        scene.config.target_echo_density,
    );
    ShoeboxSolveReport {
        spec_version: SPEC_VERSION,
        fingerprint_fnv1a64: 0,
        scene_volume_m3: 0.0,
        scene_surface_area_m2: 0.0,
        mean_free_path_m: 0.0,
        direct_sound: direct.clone(),
        taps: Vec::new(),
        truncation: TruncationReport {
            total_candidates: 0,
            retained_count: 0,
            dropped_count: 0,
            policy: scene.config.truncation_policy,
            total_candidate_energy: 0.0,
            retained_energy: 0.0,
            retained_energy_ratio: 1.0,
        },
        rt60,
        mixing_time,
        order_stats: BTreeMap::new(),
        wall_stats: BTreeMap::new(),
        clarity: compute_clarity_metrics(&direct, &[]),
    }
}

#[test]
fn spec_metadata_and_presets_are_valid() {
    assert_eq!(spec_version(), 1);
    assert_eq!(supported_order_range(), (1, 4));
    let freqs = band_center_frequencies_hz();
    assert_eq!(freqs.len(), 8);
    assert!((freqs[0] - 63.0).abs() < 1.0e-9);
    assert!((freqs[7] - 8000.0).abs() < 1.0e-9);

    for preset in RoomAcousticPreset::all() {
        let scene = preset.default_scene();
        assert!(
            scene.validate().is_ok(),
            "预设 {} 校验失败",
            preset.label_zh()
        );
        assert!(!preset.label_zh().is_empty());
    }

    for mat in WallMaterialPreset::all() {
        let spec = WallSurfaceSpec::from_preset(mat);
        assert!(spec.validate(WallFace::LeftNegX).is_ok());
        assert!(!mat.name_zh().is_empty());
    }
}

#[test]
fn room_dimensions_geometry_formulas() {
    let dims = RoomDimensions::new(6.0, 8.0, 4.0);
    assert!((dims.volume_m3() - 192.0).abs() < 1.0e-9);
    assert!((dims.surface_area_m2() - 208.0).abs() < 1.0e-9);
    let mfp = 4.0 * 192.0 / 208.0;
    assert!((dims.mean_free_path_m() - mfp).abs() < 1.0e-9);
}

#[test]
fn wall_face_properties_are_consistent() {
    let dims = RoomDimensions::new(5.0, 7.0, 3.0);
    let mut area_sum = 0.0;
    for wall in WallFace::all() {
        assert_eq!(wall.opposite().opposite(), wall);
        assert!((wall.normal().length() - 1.0).abs() < 1.0e-9);
        assert!(!wall.label_zh().is_empty());
        area_sum += wall.area_in_room(&dims);
    }
    assert!((area_sum - dims.surface_area_m2()).abs() < 1.0e-9);
}

#[test]
fn theoretical_counts_match_order_1_to_4() {
    assert_eq!(theoretical_image_source_count(1), 6);
    assert_eq!(theoretical_image_source_count(2), 24);
    assert_eq!(theoretical_image_source_count(3), 62);
    assert_eq!(theoretical_image_source_count(4), 128);
}

#[test]
fn first_order_image_positions_and_bounces() {
    let dims = RoomDimensions::new(6.0, 8.0, 4.0);
    let src = Vec3::new(2.0, 3.0, 1.5);

    let left = compute_image_source_position(&dims, &src, 0, 0, 0, 1, 0, 0);
    assert!((left.x + 2.0).abs() < 1.0e-9);
    assert!((left.y - 3.0).abs() < 1.0e-9);
    assert!((left.z - 1.5).abs() < 1.0e-9);
    let lb = compute_wall_bounce_counts(0, 0, 0, 1, 0, 0);
    assert_eq!(lb.total_bounces(), 1);
    assert_eq!(lb.get(WallFace::LeftNegX), 1);
    assert_eq!(lb.dominant_wall(), Some(WallFace::LeftNegX));

    let right = compute_image_source_position(&dims, &src, 1, 0, 0, 1, 0, 0);
    assert!((right.x - 10.0).abs() < 1.0e-9);
    let rb = compute_wall_bounce_counts(1, 0, 0, 1, 0, 0);
    assert_eq!(rb.total_bounces(), 1);
    assert_eq!(rb.get(WallFace::RightPosX), 1);

    let back = compute_image_source_position(&dims, &src, 0, 0, 0, 0, 1, 0);
    assert!((back.y + 3.0).abs() < 1.0e-9);
    let front = compute_image_source_position(&dims, &src, 0, 1, 0, 0, 1, 0);
    assert!((front.y - 13.0).abs() < 1.0e-9);

    let floor = compute_image_source_position(&dims, &src, 0, 0, 0, 0, 0, 1);
    assert!((floor.z + 1.5).abs() < 1.0e-9);
    let ceil = compute_image_source_position(&dims, &src, 0, 0, 1, 0, 0, 1);
    assert!((ceil.z - 6.5).abs() < 1.0e-9);
}

#[test]
fn incidence_angles_and_listener_rotation() {
    let listener = Vec3::new(3.0, 3.0, 1.5);
    let front = Vec3::new(3.0, 6.0, 1.5);
    let orient = ListenerOrientation::default();
    let ang_f = compute_incidence_angles(&front, &listener, &orient);
    assert!(ang_f.azimuth_deg.abs() < 1.0e-6);
    assert!(ang_f.elevation_deg.abs() < 1.0e-6);

    let left = Vec3::new(0.0, 3.0, 1.5);
    let ang_l = compute_incidence_angles(&left, &listener, &orient);
    assert!((ang_l.azimuth_deg + 90.0).abs() < 1.0e-6);

    let right = Vec3::new(6.0, 3.0, 1.5);
    let ang_r = compute_incidence_angles(&right, &listener, &orient);
    assert!((ang_r.azimuth_deg - 90.0).abs() < 1.0e-6);

    let above = Vec3::new(3.0, 3.0, 4.5);
    let ang_u = compute_incidence_angles(&above, &listener, &orient);
    assert!((ang_u.elevation_deg - 90.0).abs() < 1.0e-6);

    let rotated_right = ListenerOrientation::new(90.0, 0.0);
    let ang_rot = compute_incidence_angles(&right, &listener, &rotated_right);
    assert!(ang_rot.azimuth_deg.abs() < 1.0e-5);

    let bad_pitch = ListenerOrientation::new(0.0, 120.0);
    assert!(bad_pitch.validate().is_err());
}

#[test]
fn wall_material_reflection_scattering_and_phase() {
    let concrete = WallSurfaceSpec::from_preset(WallMaterialPreset::Concrete);
    let foam = WallSurfaceSpec::from_preset(WallMaterialPreset::AcousticFoam);
    assert!(concrete.broadband_reflection() > foam.broadband_reflection());

    let no_scatter = foam.effective_reflection_amplitude(FrequencyBand::Hz1000, false);
    let with_scatter = foam.effective_reflection_amplitude(FrequencyBand::Hz1000, true);
    assert!(with_scatter < no_scatter);

    let mut mats = RoomWallMaterials::uniform(WallMaterialPreset::Concrete);
    let mut inverted = WallSurfaceSpec::from_preset(WallMaterialPreset::Concrete);
    inverted.phase_inversion = true;
    mats.set(WallFace::LeftNegX, inverted);

    let b1 = compute_wall_bounce_counts(0, 0, 0, 1, 0, 0);
    assert!((b1.phase_sign(&mats) + 1.0).abs() < 1.0e-9);
    let b0 = compute_wall_bounce_counts(1, 0, 0, 1, 0, 0);
    assert!((b0.phase_sign(&mats) - 1.0).abs() < 1.0e-9);
}

#[test]
fn scattering_loss_reduces_early_reflection_energy() {
    let mut scene_plain = RoomAcousticPreset::ControlRoom.default_scene();
    scene_plain.config.max_order = 3;
    scene_plain.config.apply_scattering_loss = false;
    let r_plain = must_solve(&scene_plain);

    let mut scene_scatter = scene_plain.clone();
    scene_scatter.config.apply_scattering_loss = true;
    let r_scatter = must_solve(&scene_scatter);

    let e_plain: f64 = r_plain.taps.iter().map(|t| t.energy).sum();
    let e_scatter: f64 = r_scatter.taps.iter().map(|t| t.energy).sum();
    assert!(e_scatter < e_plain);
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let mut s = ShoeboxScene::default();
    s.dimensions.width_x_m = 0.2;
    let err = solve_shoebox_image_sources(&s);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("房间"));
        assert!(format!("{}", e).contains("米"));
    }

    let mut s = ShoeboxScene::default();
    s.source_pos = s.listener_pos;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.source_pos.x = 0.01;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.max_order = 0;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.max_order = 5;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.max_taps = 0;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.max_taps = 9999;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.materials.walls[0].absorption[0] = 1.2;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.materials.walls[1].scattering = -0.1;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.source_pos.y = f64::NAN;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.speed_of_sound_m_s = 100.0;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.sample_rate_hz = 1000;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.early_cutoff_ms = 1.0;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.min_gain_db = 10.0;
    assert!(solve_shoebox_image_sources(&s).is_err());

    let mut s = ShoeboxScene::default();
    s.config.target_echo_density = 5.0;
    assert!(solve_shoebox_image_sources(&s).is_err());
}

#[test]
fn air_absorption_attenuates_high_frequencies_more() {
    let lf = air_attenuation_factor(true, 25.0, FrequencyBand::Hz125);
    let mf = air_attenuation_factor(true, 25.0, FrequencyBand::Hz1000);
    let hf = air_attenuation_factor(true, 25.0, FrequencyBand::Hz8000);
    assert!(lf > mf);
    assert!(mf > hf);
    assert!((air_attenuation_factor(false, 25.0, FrequencyBand::Hz8000) - 1.0).abs() < 1.0e-12);
    assert!((air_attenuation_factor(true, 0.0, FrequencyBand::Hz8000) - 1.0).abs() < 1.0e-12);
}

#[test]
fn rt60_and_mixing_time_trends_match_physics() {
    let booth = RoomAcousticPreset::VocalBooth.default_scene();
    let hall = RoomAcousticPreset::ConcertHall.default_scene();
    let warehouse = RoomAcousticPreset::EmptyWarehouse.default_scene();

    let rt_booth = estimate_rt60(
        &booth.dimensions,
        &booth.materials,
        booth.speed_of_sound_m_s,
        booth.use_air_absorption,
    );
    let rt_hall = estimate_rt60(
        &hall.dimensions,
        &hall.materials,
        hall.speed_of_sound_m_s,
        hall.use_air_absorption,
    );
    let rt_wh = estimate_rt60(
        &warehouse.dimensions,
        &warehouse.materials,
        warehouse.speed_of_sound_m_s,
        warehouse.use_air_absorption,
    );

    assert!(rt_wh.sabine_broadband_s > rt_booth.sabine_broadband_s);
    assert!(rt_hall.eyring_broadband_s > 0.0);
    assert!(rt_hall.eyring_broadband_s <= rt_hall.sabine_broadband_s + 1.0e-9);
    assert!(rt_booth.schroeder_freq_hz > rt_hall.schroeder_freq_hz);

    for method in [
        MixingTimeMethod::SabineSquareRoot,
        MixingTimeMethod::EchoDensityThreshold,
        MixingTimeMethod::SchroederHybrid,
    ] {
        let mb = estimate_mixing_time(
            &booth.dimensions,
            &rt_booth,
            booth.speed_of_sound_m_s,
            method,
            1000.0,
        );
        let mh = estimate_mixing_time(
            &hall.dimensions,
            &rt_hall,
            hall.speed_of_sound_m_s,
            method,
            1000.0,
        );
        assert!(mh.selected_ms > mb.selected_ms);
        assert!(!method.label_zh().is_empty());

        let (e0, l0) = mh.crossfade_weights_at_ms(mh.early_late_transition_start_ms - 1.0);
        assert!((e0 - 1.0).abs() < 1.0e-9);
        assert!(l0.abs() < 1.0e-9);

        let (e1, l1) = mh.crossfade_weights_at_ms(mh.early_late_transition_end_ms + 1.0);
        assert!(e1.abs() < 1.0e-9);
        assert!((l1 - 1.0).abs() < 1.0e-9);

        let mid = 0.5 * (mh.early_late_transition_start_ms + mh.early_late_transition_end_ms);
        let (em, lm) = mh.crossfade_weights_at_ms(mid);
        assert!((em * em + lm * lm - 1.0).abs() < 1.0e-9);
    }
}

#[test]
fn echo_density_grows_quadratically_with_time() {
    let d1 = echo_density_at_time_s(500.0, 343.0, 0.05);
    let d2 = echo_density_at_time_s(500.0, 343.0, 0.10);
    assert!(d1 > 0.0);
    assert!((d2 / d1 - 4.0).abs() < 1.0e-6);
    assert_eq!(echo_density_at_time_s(500.0, 343.0, 0.0), 0.0);
}

#[test]
fn solve_orders_1_to_4_and_determinism() {
    let mut prev_count = 0usize;
    for order in 1..=4u8 {
        let mut scene = RoomAcousticPreset::ControlRoom.default_scene();
        scene.config.max_order = order;
        scene.config.max_taps = 256;
        scene.config.early_cutoff_ms = 500.0;
        let report_a = must_solve(&scene);
        let report_b = must_solve(&scene);

        assert!(validate_solve_report(&report_a, &scene).is_ok());
        assert_eq!(report_a.fingerprint_fnv1a64, report_b.fingerprint_fnv1a64);
        assert_eq!(report_a.taps.len(), report_b.taps.len());
        assert!(report_a.taps.len() >= prev_count);
        prev_count = report_a.taps.len();

        let share_sum: f64 = report_a.order_stats.values().map(|s| s.energy_share).sum();
        if !report_a.taps.is_empty() {
            assert!((share_sum - 1.0).abs() < 1.0e-6);
        }
    }
}

#[test]
fn truncation_policies_respect_budget_and_conservation() {
    for policy in [
        TapTruncationPolicy::ArrivalTime,
        TapTruncationPolicy::BroadbandEnergy,
        TapTruncationPolicy::OrderThenEnergy,
    ] {
        let mut scene = RoomAcousticPreset::ConcertHall.default_scene();
        scene.config.max_order = 4;
        scene.config.max_taps = 24;
        scene.config.early_cutoff_ms = 600.0;
        scene.config.truncation_policy = policy;
        let report = must_solve(&scene);
        assert!(validate_solve_report(&report, &scene).is_ok());
        assert_eq!(report.truncation.retained_count, 24);
        assert!(report.truncation.dropped_count > 0);
        assert_eq!(
            report.truncation.retained_count + report.truncation.dropped_count,
            report.truncation.total_candidates
        );
        assert!(report.truncation.retained_energy_ratio > 0.0);
        assert!(report.truncation.retained_energy_ratio <= 1.0);
        assert!(!policy.label_zh().is_empty());
    }
}

#[test]
fn include_direct_sound_and_clarity_metrics() {
    let mut scene = RoomAcousticPreset::ControlRoom.default_scene();
    scene.config.include_direct_sound = true;
    scene.config.max_order = 2;
    let report = must_solve(&scene);

    assert!(!report.taps.is_empty());
    assert!(report.taps[0].is_direct);
    assert!((report.taps[0].relative_to_direct_db).abs() < 1.0e-9);
    assert!(report.clarity.first_reflection_ms.is_some());
    assert!(report.clarity.itdg_ms.is_some());
    assert!(report.clarity.d50_ratio >= 0.0 && report.clarity.d50_ratio <= 1.0);
    assert!(report.clarity.lf80_ratio >= 0.0 && report.clarity.lf80_ratio <= 1.0);
    assert_eq!(report.wall_stats.len(), 6);
}

#[test]
fn unnormalized_gain_decays_with_distance() {
    let mut scene = RoomAcousticPreset::EmptyWarehouse.default_scene();
    scene.config.normalize_to_direct = false;
    scene.config.max_order = 1;
    let report = must_solve(&scene);

    let direct_gain = report.direct_sound.broadband_gain;
    for tap in &report.taps {
        assert!(tap.broadband_gain < direct_gain);
        assert!(tap.delay_ms > report.direct_sound.delay_ms);
    }
}

#[test]
fn report_validation_detects_tampering() {
    let scene = RoomAcousticPreset::ControlRoom.default_scene();
    let mut report = must_solve(&scene);
    assert!(validate_solve_report(&report, &scene).is_ok());

    report.fingerprint_fnv1a64 ^= 1;
    assert!(validate_solve_report(&report, &scene).is_err());

    let mut report2 = must_solve(&scene);
    report2.spec_version = 999;
    assert!(validate_solve_report(&report2, &scene).is_err());

    let mut report3 = must_solve(&scene);
    report3.truncation.dropped_count += 1;
    assert!(validate_solve_report(&report3, &scene).is_err());
}
