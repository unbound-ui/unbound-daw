use super::*;

#[test]
fn test_enumerate_image_indices_counts_orders_one_to_three() {
    let o1 = enumerate_image_indices(1);
    assert!(o1.is_ok());
    if let Ok(list) = o1 {
        assert_eq!(list.len(), 6);
        assert!(list.iter().all(|i| i.reflection_order() == 1));
    }

    let o2 = enumerate_image_indices(2);
    assert!(o2.is_ok());
    if let Ok(list) = o2 {
        assert_eq!(list.len(), 24);
        assert_eq!(list.iter().filter(|i| i.reflection_order() == 1).count(), 6);
        assert_eq!(
            list.iter().filter(|i| i.reflection_order() == 2).count(),
            18
        );
    }

    let o3 = enumerate_image_indices(3);
    assert!(o3.is_ok());
    if let Ok(list) = o3 {
        assert_eq!(list.len(), 62);
        assert_eq!(
            list.iter().filter(|i| i.reflection_order() == 3).count(),
            38
        );
    }

    assert_eq!(
        enumerate_image_indices(0),
        Err(ImageSourceSpecError::ReflectionOrderOutOfRange { order: 0 })
    );
    assert_eq!(
        enumerate_image_indices(4),
        Err(ImageSourceSpecError::ReflectionOrderOutOfRange { order: 4 })
    );
}

#[test]
fn test_image_positions_and_wall_bounce_counts() {
    let room = match ShoeboxRoom::new(8.0, 6.0, 3.0) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let source = Vec3::new(2.0, 1.5, 1.2);

    let left = ImageIndex::new(0, 0, 0, 1, 0, 0);
    assert_eq!(
        left.image_position(&room, source),
        Vec3::new(-2.0, 1.5, 1.2)
    );
    let left_hits = left.wall_bounce_counts();
    assert_eq!(left_hits.get(&WallId::LeftXMin), Some(&1));
    assert_eq!(left_hits.get(&WallId::RightXMax), Some(&0));

    let right = ImageIndex::new(1, 0, 0, 1, 0, 0);
    assert_eq!(
        right.image_position(&room, source),
        Vec3::new(14.0, 1.5, 1.2)
    );
    let right_hits = right.wall_bounce_counts();
    assert_eq!(right_hits.get(&WallId::RightXMax), Some(&1));
    assert_eq!(right_hits.get(&WallId::LeftXMin), Some(&0));

    let triple = ImageIndex::new(2, 0, 0, 1, 0, 0);
    assert_eq!(triple.reflection_order(), 3);
    assert_eq!(
        triple.image_position(&room, source),
        Vec3::new(30.0, 1.5, 1.2)
    );
    let triple_hits = triple.wall_bounce_counts();
    assert_eq!(triple_hits.get(&WallId::RightXMax), Some(&2));
    assert_eq!(triple_hits.get(&WallId::LeftXMin), Some(&1));

    let floor = ImageIndex::new(0, 0, 0, 0, 0, 1);
    assert_eq!(
        floor.image_position(&room, source),
        Vec3::new(2.0, 1.5, -1.2)
    );
    let ceil = ImageIndex::new(0, 0, 1, 0, 0, 1);
    assert_eq!(ceil.image_position(&room, source), Vec3::new(2.0, 1.5, 4.8));
}

#[test]
fn test_first_order_wall_delays_and_medium_speed() {
    let room = match ShoeboxRoom::new(10.0, 8.0, 4.0) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let medium = match AcousticMedium::from_speed_mps(343.0) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let source = Vec3::new(5.0, 4.0, 2.0);
    let receiver = Vec3::new(5.0, 2.0, 2.0);
    let delays = match compute_first_order_wall_delays_ms(&room, &medium, source, receiver) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(delays.len(), 6);
    let left_d = delays.get(&WallId::LeftXMin).copied().unwrap_or(0.0);
    let right_d = delays.get(&WallId::RightXMax).copied().unwrap_or(0.0);
    assert!((left_d - right_d).abs() < 1.0e-9);
    let floor_d = delays.get(&WallId::FloorZMin).copied().unwrap_or(0.0);
    let ceil_d = delays.get(&WallId::CeilingZMax).copied().unwrap_or(0.0);
    assert!((floor_d - ceil_d).abs() < 1.0e-9);
    assert!(floor_d < left_d);

    let warm = match AcousticMedium::from_temperature_humidity(30.0, 60.0) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let cold = match AcousticMedium::from_temperature_humidity(0.0, 30.0) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(warm.speed_of_sound_mps > cold.speed_of_sound_mps);
}

#[test]
fn test_absorption_attenuation_product_and_phase_inversion() {
    let custom_curtain = match WallMaterial::custom(
        "测试幕布",
        BandSpectrum::new([0.19, 0.36, 0.51, 0.64, 0.75, 0.84]),
        0.2,
        true,
    ) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let materials = match RoomMaterials::from_preset_all(WallMaterialPreset::Concrete)
        .with_wall(WallId::BackYMax, custom_curtain)
    {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut single_hit = BTreeMap::new();
    single_hit.insert(WallId::BackYMax, 1_u8);
    let res_one = compute_wall_band_attenuation(&materials, &single_hit, false);
    assert!(res_one.is_ok());
    if let Ok((gain, phase)) = res_one {
        assert_eq!(phase, -1);
        assert!((gain.get(OctaveBand::Hz125) - 0.9).abs() < 1.0e-9);
        assert!((gain.get(OctaveBand::Hz250) - 0.8).abs() < 1.0e-9);
        assert!((gain.get(OctaveBand::Hz500) - 0.7).abs() < 1.0e-9);
        assert!((gain.get(OctaveBand::Hz1000) - 0.6).abs() < 1.0e-9);
        assert!((gain.get(OctaveBand::Hz2000) - 0.5).abs() < 1.0e-9);
        assert!((gain.get(OctaveBand::Hz4000) - 0.4).abs() < 1.0e-9);
    }

    let mut double_hit = BTreeMap::new();
    double_hit.insert(WallId::BackYMax, 2_u8);
    let res_two = compute_wall_band_attenuation(&materials, &double_hit, false);
    assert!(res_two.is_ok());
    if let Ok((gain, phase)) = res_two {
        assert_eq!(phase, 1);
        assert!((gain.get(OctaveBand::Hz125) - 0.81).abs() < 1.0e-9);
        assert!((gain.get(OctaveBand::Hz4000) - 0.16).abs() < 1.0e-9);
    }
}

#[test]
fn test_direction_unit_vectors_and_visibility_clipping() {
    let room = match ShoeboxRoom::new(7.0, 5.0, 3.2) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut cfg = ImageSourceConfig::default_studio(room);
    cfg.materials = RoomMaterials::live_recording_room();
    cfg.max_order = 2;
    cfg.max_tap_budget = 24;
    cfg.visibility = VisibilityPolicy {
        require_in_room_intersections: true,
        min_elevation_deg: -45.0,
        max_elevation_deg: 45.0,
        front_cone_half_angle_deg: 90.0,
        receiver_forward: UnitDirection::default_forward(),
    };
    let source = Vec3::new(3.5, 4.0, 1.5);
    let receiver = Vec3::new(3.5, 1.5, 1.5);
    let plan = match compute_early_reflection_plan(&cfg, source, receiver) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(plan.culled_by_visibility > 0);
    for tap in &plan.taps {
        assert!((tap.direction.norm() - 1.0).abs() < 1.0e-6);
        assert!(tap.direction.elevation_deg() >= -45.0 - 1.0e-6);
        assert!(tap.direction.elevation_deg() <= 45.0 + 1.0e-6);
        assert!(
            tap.direction
                .angle_between_deg(UnitDirection::default_forward())
                <= 90.0 + 1.0e-6
        );
    }
}

#[test]
fn test_budget_truncation_keeps_highest_energy_taps() {
    let room = match ShoeboxRoom::new(9.0, 7.0, 3.5) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut full_cfg = ImageSourceConfig::default_studio(room);
    full_cfg.materials = RoomMaterials::concert_box();
    full_cfg.max_order = 3;
    full_cfg.max_tap_budget = 62;
    full_cfg.energy_floor_db = -120.0;
    full_cfg.max_delay_diff_ms = 500.0;

    let mut cut_cfg = full_cfg.clone();
    cut_cfg.max_tap_budget = 10;

    let source = Vec3::new(2.2, 5.1, 1.6);
    let receiver = Vec3::new(5.8, 2.0, 1.5);

    let full_plan = match compute_early_reflection_plan(&full_cfg, source, receiver) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let cut_plan = match compute_early_reflection_plan(&cut_cfg, source, receiver) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(full_plan.total_candidates, 62);
    assert!(full_plan.taps.len() > 10);
    assert_eq!(cut_plan.taps.len(), 10);
    assert_eq!(cut_plan.truncated_by_budget, full_plan.taps.len() - 10);
    assert!(cut_plan.retained_energy_ratio > 0.0 && cut_plan.retained_energy_ratio < 1.0);

    for pair in cut_plan.taps.windows(2) {
        assert!(pair[0].broadband_energy >= pair[1].broadband_energy);
    }
    for (a, b) in cut_plan.taps.iter().zip(full_plan.taps.iter().take(10)) {
        assert_eq!(a.index, b.index);
        assert_eq!(a.digest_fnv1a, b.digest_fnv1a);
    }
}

#[test]
fn test_deterministic_digest_and_report_metrics() {
    let room = match ShoeboxRoom::new(6.0, 5.0, 3.0) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let cfg = ImageSourceConfig::default_studio(room);
    let source = Vec3::new(2.0, 3.5, 1.4);
    let receiver = Vec3::new(4.2, 1.8, 1.3);

    let p1 = match compute_early_reflection_plan(&cfg, source, receiver) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let p2 = match compute_early_reflection_plan(&cfg, source, receiver) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(p1.plan_digest_fnv1a, p2.plan_digest_fnv1a);
    assert_eq!(p1.taps.len(), p2.taps.len());

    let report = match build_energy_report(&cfg, &p1) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((report.room_volume_m3 - 90.0).abs() < 1.0e-9);
    assert!((report.room_surface_area_m2 - 126.0).abs() < 1.0e-9);
    assert!(report.schroeder_hz > 0.0);
    assert!(report.itdg_ms.is_some());
    assert!(report.centroid_delay_ms >= report.itdg_ms.unwrap_or(0.0));
    assert!((0.0..=1.0).contains(&report.lateral_energy_fraction));
    let delay_map = p1.export_delay_gain_map();
    assert!(!delay_map.is_empty());

    let by_delay = p1.taps_sorted_by_delay();
    for pair in by_delay.windows(2) {
        assert!(pair[0].tap_delay_ms <= pair[1].tap_delay_ms);
    }
}

#[test]
fn test_merge_coincident_taps_and_energy_conservation() {
    let room = match ShoeboxRoom::new(6.0, 6.0, 6.0) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut cfg = ImageSourceConfig::default_studio(room);
    cfg.materials = RoomMaterials::from_preset_all(WallMaterialPreset::WoodPanel);
    cfg.max_order = 1;
    let source = Vec3::new(3.0, 3.0, 3.0);
    let receiver = Vec3::new(3.0, 1.5, 3.0);
    let plan = match compute_early_reflection_plan(&cfg, source, receiver) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(plan.taps.len(), 6);
    let energy_before = plan.total_tap_energy();
    let merged = match merge_coincident_taps(&plan.taps, 0.25) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(merged.len() < plan.taps.len());
    let mut energy_after = 0.0;
    for tap in &merged {
        energy_after += tap.broadband_energy;
    }
    assert!((energy_before - energy_after).abs() < 1.0e-9);
}

#[test]
fn test_chinese_error_messages_and_input_validation() {
    let err_dim = ShoeboxRoom::new(0.2, 5.0, 3.0);
    assert!(err_dim.is_err());
    if let Err(e) = err_dim {
        assert!(!e.message_zh().is_empty());
        assert!(e.to_string().contains("轴向"));
    }

    let err_nan = Vec3::new(f64::NAN, 1.0, 1.0).validate("source");
    assert_eq!(
        err_nan,
        Err(ImageSourceSpecError::NonFiniteInput { field: "source" })
    );

    let room = match ShoeboxRoom::new(6.0, 5.0, 3.0) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut cfg = ImageSourceConfig::default_studio(room);
    cfg.max_tap_budget = 0;
    assert_eq!(
        cfg.validate(),
        Err(ImageSourceSpecError::InvalidTapBudget { requested: 0 })
    );

    cfg.max_tap_budget = 16;
    assert_eq!(
        compute_early_reflection_plan(&cfg, Vec3::new(2.0, 2.0, 1.5), Vec3::new(2.0, 2.0, 1.5)),
        Err(ImageSourceSpecError::DegenerateDirectPath)
    );
    assert_eq!(
        compute_early_reflection_plan(&cfg, Vec3::new(9.0, 2.0, 1.5), Vec3::new(2.0, 2.0, 1.5)),
        Err(ImageSourceSpecError::PositionOutsideRoom { entity: "source" })
    );
    assert_eq!(
        compute_early_reflection_plan(&cfg, Vec3::new(0.0, 2.0, 1.5), Vec3::new(2.0, 2.0, 1.5)),
        Err(ImageSourceSpecError::PositionOnWallBoundary { entity: "source" })
    );
}

#[test]
fn test_mirror_distance_symmetry_and_helpers() {
    let room = match ShoeboxRoom::new(8.5, 6.2, 3.4) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let sym = verify_mirror_distance_symmetry(
        &room,
        Vec3::new(2.1, 4.0, 1.3),
        Vec3::new(6.3, 1.9, 1.6),
        3,
    );
    assert_eq!(sym, Ok(true));

    assert_eq!(estimate_comb_notch_hz(0.0), None);
    let notch = estimate_comb_notch_hz(5.0);
    assert!(notch.is_some());
    assert!((notch.unwrap_or(0.0) - 100.0).abs() < 1.0e-9);

    let mats = RoomMaterials::living_room();
    let mut hits = BTreeMap::new();
    hits.insert(WallId::FloorZMin, 1_u8);
    hits.insert(WallId::BackYMax, 1_u8);
    let slope = compute_band_decay_slope_db_per_order(&mats, &hits, false);
    assert!(slope.is_ok());
    if let Ok(db) = slope {
        for v in db.values {
            assert!(v <= 0.0);
        }
    }
    assert_eq!(sanitize_f64(-0.0), 0.0);
    assert_eq!(sanitize_f64(1.0e-25), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
}
