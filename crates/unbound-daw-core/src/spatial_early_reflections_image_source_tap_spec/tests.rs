use super::{
    BinauralDistanceProfile, ImageSourceConfig, ImageSourceTapError, RoomDimensions, RoomSurface,
    Vec3, WallAbsorptionCoeffs, eyring_rt60_s, filter_taps_by_order, sabine_rt60_s,
    solve_early_reflections,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn first_order_six_walls_geometry_and_direction() {
    let mut cfg = ImageSourceConfig::studio_default();
    cfg.room = RoomDimensions::new(6.0, 8.0, 4.0);
    cfg.absorption = WallAbsorptionCoeffs::uniform(0.0);
    cfg.air_absorption_per_m = 0.0;
    cfg.max_order = 1;
    cfg.max_taps = 16;
    cfg.binaural_profile = BinauralDistanceProfile::Far;
    cfg.include_direct_path = false;

    let center = Vec3::new(3.0, 4.0, 2.0);
    let plan = solve_early_reflections(&cfg, center, center).ok();
    assert!(plan.is_some());
    let plan = match plan {
        Some(p) => p,
        None => return,
    };

    assert_eq!(plan.taps.len(), 6);
    assert_eq!(plan.unique_surfaces_hit.len(), 6);
    assert_eq!(plan.order_counts.get(&1).copied(), Some(6));

    let mut found_floor = false;
    let mut found_right = false;
    for tap in &plan.taps {
        assert_eq!(tap.order, 1);
        assert_eq!(tap.wall_bounces.len(), 1);
        if tap.image_index == (0, 0, -1) {
            found_floor = true;
            assert!(approx_eq(tap.distance_m, 4.0, 1.0e-9));
            assert!(approx_eq(tap.elevation_deg, -90.0, 1.0e-6));
            assert_eq!(tap.primary_surface, Some(RoomSurface::FloorZNeg));
        }
        if tap.image_index == (1, 0, 0) {
            found_right = true;
            assert!(approx_eq(tap.distance_m, 6.0, 1.0e-9));
            assert!(approx_eq(tap.azimuth_deg, 90.0, 1.0e-6));
            assert!(approx_eq(tap.elevation_deg, 0.0, 1.0e-6));
            assert_eq!(tap.primary_surface, Some(RoomSurface::RightXPos));
        }
    }
    assert!(found_floor);
    assert!(found_right);
}

#[test]
fn wall_absorption_scales_tap_gain_monotonically() {
    let source = Vec3::new(2.0, 3.0, 1.5);
    let listener = Vec3::new(3.5, 4.2, 1.5);

    let mut reflective = ImageSourceConfig::studio_default();
    reflective.absorption = WallAbsorptionCoeffs::concert_hall();
    reflective.max_order = 2;
    reflective.binaural_profile = BinauralDistanceProfile::Far;

    let mut damped = reflective.clone();
    damped.absorption = WallAbsorptionCoeffs::uniform(0.75);

    let p_ref = match solve_early_reflections(&reflective, source, listener) {
        Ok(p) => p,
        Err(_) => return,
    };
    let p_dmp = match solve_early_reflections(&damped, source, listener) {
        Ok(p) => p,
        Err(_) => return,
    };

    assert!(p_ref.total_energy > p_dmp.total_energy);
    assert!(p_ref.rt60_sabine_s > p_dmp.rt60_sabine_s);
    assert!(p_ref.rt60_eyring_s > p_dmp.rt60_eyring_s);
}

#[test]
fn higher_order_count_matches_octahedron_lattice() {
    let mut cfg = ImageSourceConfig::studio_default();
    cfg.room = RoomDimensions::new(10.0, 12.0, 6.0);
    cfg.absorption = WallAbsorptionCoeffs::uniform(0.05);
    cfg.max_order = 2;
    cfg.max_taps = 64;
    cfg.include_direct_path = true;
    cfg.binaural_profile = BinauralDistanceProfile::Far;

    let plan =
        match solve_early_reflections(&cfg, Vec3::new(4.0, 5.0, 2.0), Vec3::new(6.0, 7.0, 2.0)) {
            Ok(p) => p,
            Err(_) => return,
        };

    assert_eq!(plan.order_counts.get(&0).copied(), Some(1));
    assert_eq!(plan.order_counts.get(&1).copied(), Some(6));
    assert_eq!(plan.order_counts.get(&2).copied(), Some(18));
    assert_eq!(plan.taps.len(), 25);
    assert!(plan.itdg_ms > 0.0);
    assert!(plan.early_decay_centroid_ms > plan.direct_delay_ms);

    let filtered = filter_taps_by_order(&plan, 1);
    assert_eq!(filtered.len(), 7);
}

#[test]
fn deterministic_sort_and_fnv1a_fingerprint() {
    let cfg = ImageSourceConfig::studio_default();
    let src = Vec3::new(1.8, 2.2, 1.4);
    let lst = Vec3::new(3.0, 5.0, 1.2);

    let p1 = match solve_early_reflections(&cfg, src, lst) {
        Ok(p) => p,
        Err(_) => return,
    };
    let p2 = match solve_early_reflections(&cfg, src, lst) {
        Ok(p) => p,
        Err(_) => return,
    };

    assert_eq!(p1.fingerprint_fnv1a64, p2.fingerprint_fnv1a64);
    assert_eq!(p1.taps, p2.taps);
    for pair in p1.taps.windows(2) {
        assert!(pair[0].delay_ms <= pair[1].delay_ms);
    }
}

#[test]
fn binaural_profile_off_filters_indirect_taps() {
    let mut cfg = ImageSourceConfig::studio_default();
    cfg.binaural_profile = BinauralDistanceProfile::Off;
    cfg.include_direct_path = true;
    assert_eq!(cfg.binaural_profile.label_zh(), "关闭");
    assert_eq!(BinauralDistanceProfile::Near.label_zh(), "近场");
    assert_eq!(BinauralDistanceProfile::Mid.label_zh(), "中场");
    assert_eq!(BinauralDistanceProfile::Far.label_zh(), "远场");

    let plan =
        match solve_early_reflections(&cfg, Vec3::new(2.0, 2.0, 1.5), Vec3::new(4.0, 5.0, 1.5)) {
            Ok(p) => p,
            Err(_) => return,
        };
    assert_eq!(plan.taps.len(), 1);
    assert_eq!(plan.taps[0].order, 0);
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let mut cfg = ImageSourceConfig::studio_default();
    cfg.room = RoomDimensions::new(0.1, 5.0, 3.0);
    let err = solve_early_reflections(&cfg, Vec3::new(0.05, 2.0, 1.0), Vec3::new(0.05, 3.0, 1.0));
    assert_eq!(
        err,
        Err(ImageSourceTapError::InvalidRoomDimension { axis: "X" })
    );
    if let Err(e) = err {
        assert!(e.message_zh().contains("房间X轴尺寸非法"));
    }

    let mut cfg = ImageSourceConfig::studio_default();
    cfg.absorption.set(RoomSurface::CeilingZPos, 1.2);
    let err = solve_early_reflections(&cfg, Vec3::new(2.0, 2.0, 1.5), Vec3::new(3.0, 4.0, 1.5));
    assert_eq!(
        err,
        Err(ImageSourceTapError::InvalidAbsorptionCoefficient {
            surface: "天花板"
        })
    );
    if let Err(e) = err {
        assert!(e.message_zh().contains("天花板"));
    }

    let cfg = ImageSourceConfig::studio_default();
    let err = solve_early_reflections(&cfg, Vec3::new(9.0, 2.0, 1.5), Vec3::new(3.0, 4.0, 1.5));
    assert_eq!(
        err,
        Err(ImageSourceTapError::PositionOutOfRoom { label: "声源" })
    );

    let err = solve_early_reflections(
        &cfg,
        Vec3::new(f64::NAN, 2.0, 1.5),
        Vec3::new(3.0, 4.0, 1.5),
    );
    assert_eq!(
        err,
        Err(ImageSourceTapError::InvalidPosition { label: "声源" })
    );

    let mut cfg = ImageSourceConfig::studio_default();
    cfg.max_order = 0;
    assert_eq!(
        solve_early_reflections(&cfg, Vec3::new(2.0, 2.0, 1.5), Vec3::new(3.0, 4.0, 1.5)),
        Err(ImageSourceTapError::InvalidReflectionOrder { order: 0 })
    );
}

#[test]
fn sabine_and_eyring_rt60_sanity_and_living_room_preset() {
    let room = RoomDimensions::new(6.0, 7.5, 3.2);
    let living = WallAbsorptionCoeffs::living_room();
    let sabine = sabine_rt60_s(&room, &living);
    let eyring = eyring_rt60_s(&room, &living);
    assert!(sabine.is_finite() && sabine > 0.2 && sabine < 5.0);
    assert!(eyring.is_finite() && eyring > 0.1 && eyring < sabine);
    assert!(!living.as_map().is_empty());

    let anechoic = WallAbsorptionCoeffs::uniform(0.0);
    assert!(sabine_rt60_s(&room, &anechoic).is_infinite());
    assert!(eyring_rt60_s(&room, &anechoic).is_infinite());
}
