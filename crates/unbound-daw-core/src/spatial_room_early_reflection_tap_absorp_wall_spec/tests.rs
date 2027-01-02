use super::{
    AbsorptionBandHz, AirDampingProfile, EarlyReflectionWallSpecError,
    EarlyReflectionWallSpecRequest, ImageSourceOrder, RoomBoxDimensions, RoomWallSurface, Vec3M,
    WallMaterialPreset, build_early_reflection_wall_spec, compute_air_alpha_np_per_m,
    compute_image_source_position, compute_speed_of_sound_m_s, count_wall_hits,
    default_air_damping_profile, default_wall_profiles, map_vector_to_binaural_angles,
};

fn sample_request(max_order: u8, max_taps: usize) -> EarlyReflectionWallSpecRequest {
    EarlyReflectionWallSpecRequest {
        room: RoomBoxDimensions {
            length_m: 8.0,
            width_m: 6.0,
            height_m: 3.2,
        },
        source_m: Vec3M {
            x: 2.0,
            y: 5.5,
            z: 1.5,
        },
        listener_m: Vec3M {
            x: 3.0,
            y: 2.0,
            z: 1.2,
        },
        max_order,
        sample_rate_hz: 48000,
        head_radius_m: 0.0875,
        min_distance_m: 0.25,
        wall_profiles: default_wall_profiles(),
        air_damping: default_air_damping_profile(),
        max_taps,
    }
}

#[test]
fn image_source_first_order_positions_are_exact() {
    let room = RoomBoxDimensions {
        length_m: 8.0,
        width_m: 6.0,
        height_m: 3.0,
    };
    let source = Vec3M {
        x: 2.0,
        y: 5.0,
        z: 1.2,
    };
    let left = compute_image_source_position(
        room,
        source,
        ImageSourceOrder {
            nx: -1,
            ny: 0,
            nz: 0,
        },
    );
    let right = compute_image_source_position(
        room,
        source,
        ImageSourceOrder {
            nx: 1,
            ny: 0,
            nz: 0,
        },
    );
    assert!((left.x + 2.0).abs() < 1e-9);
    assert!((right.x - 10.0).abs() < 1e-9);
    assert!((left.y - 5.0).abs() < 1e-9);
    assert!((right.z - 1.2).abs() < 1e-9);
}

#[test]
fn wall_hit_counts_match_reflection_order() {
    let hits = count_wall_hits(ImageSourceOrder {
        nx: -2,
        ny: 1,
        nz: -1,
    });
    assert_eq!(hits.get(&RoomWallSurface::Left).copied(), Some(1));
    assert_eq!(hits.get(&RoomWallSurface::Right).copied(), Some(1));
    assert_eq!(hits.get(&RoomWallSurface::Front).copied(), Some(1));
    assert_eq!(hits.get(&RoomWallSurface::Floor).copied(), Some(1));
    let total: u8 = hits.values().copied().sum();
    assert_eq!(total, 4);
}

#[test]
fn air_absorption_increases_with_frequency() -> Result<(), EarlyReflectionWallSpecError> {
    let air = default_air_damping_profile();
    let low = compute_air_alpha_np_per_m(AbsorptionBandHz::Hz125, &air)?;
    let mid = compute_air_alpha_np_per_m(AbsorptionBandHz::Hz1000, &air)?;
    let high = compute_air_alpha_np_per_m(AbsorptionBandHz::Hz8000, &air)?;
    assert!(low > 0.0);
    assert!(mid > low);
    assert!(high > mid);
    Ok(())
}

#[test]
fn binaural_mapping_signs_and_symmetry() {
    let speed = compute_speed_of_sound_m_s(20.0);
    let (az_front, el_front, itd_front, pan_front) = map_vector_to_binaural_angles(
        Vec3M {
            x: 0.0,
            y: 4.0,
            z: 0.0,
        },
        0.0875,
        speed,
    );
    assert!(az_front.abs() < 1e-9);
    assert!(el_front.abs() < 1e-9);
    assert!(itd_front.abs() < 1e-9);
    assert!(pan_front.abs() < 1e-9);

    let (az_right, _, itd_right, pan_right) = map_vector_to_binaural_angles(
        Vec3M {
            x: 3.0,
            y: 0.0,
            z: 0.0,
        },
        0.0875,
        speed,
    );
    let (az_left, _, itd_left, pan_left) = map_vector_to_binaural_angles(
        Vec3M {
            x: -3.0,
            y: 0.0,
            z: 0.0,
        },
        0.0875,
        speed,
    );
    assert!((az_right - 90.0).abs() < 1e-9);
    assert!((az_left + 90.0).abs() < 1e-9);
    assert!(itd_right > 0.0);
    assert!((itd_right + itd_left).abs() < 1e-9);
    assert!((pan_right - 1.0).abs() < 1e-9);
    assert!((pan_left + 1.0).abs() < 1e-9);
}

#[test]
fn build_plan_is_deterministic_and_sorted() -> Result<(), EarlyReflectionWallSpecError> {
    let req = sample_request(2, 64);
    let first = build_early_reflection_wall_spec(&req)?;
    let second = build_early_reflection_wall_spec(&req)?;
    assert_eq!(
        first.deterministic_fingerprint_fnv1a64,
        second.deterministic_fingerprint_fnv1a64
    );
    assert_eq!(first.taps.len(), 24);
    for pair in first.taps.windows(2) {
        assert!(pair[0].path_distance_m <= pair[1].path_distance_m);
    }
    assert_eq!(first.active_surfaces.len(), 6);
    Ok(())
}

#[test]
fn higher_wall_absorption_reduces_high_band_energy() -> Result<(), EarlyReflectionWallSpecError> {
    let mut concrete_req = sample_request(2, 64);
    let mut concrete_walls = std::collections::BTreeMap::new();
    for surface in RoomWallSurface::all() {
        concrete_walls.insert(surface, WallMaterialPreset::Concrete.build_profile(surface));
    }
    concrete_req.wall_profiles = concrete_walls;

    let mut foam_req = sample_request(2, 64);
    let mut foam_walls = std::collections::BTreeMap::new();
    for surface in RoomWallSurface::all() {
        foam_walls.insert(
            surface,
            WallMaterialPreset::AcousticFoam.build_profile(surface),
        );
    }
    foam_req.wall_profiles = foam_walls;

    let concrete_plan = build_early_reflection_wall_spec(&concrete_req)?;
    let foam_plan = build_early_reflection_wall_spec(&foam_req)?;
    let concrete_hi = concrete_plan
        .band_energy_totals
        .get(&AbsorptionBandHz::Hz4000)
        .copied()
        .unwrap_or(0.0);
    let foam_hi = foam_plan
        .band_energy_totals
        .get(&AbsorptionBandHz::Hz4000)
        .copied()
        .unwrap_or(0.0);
    assert!(concrete_hi > foam_hi * 4.0);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let mut bad_room = sample_request(2, 32);
    bad_room.room.width_m = 0.2;
    let err_room = build_early_reflection_wall_spec(&bad_room);
    assert_eq!(
        err_room.as_ref().err(),
        Some(&EarlyReflectionWallSpecError::InvalidRoomDimensions)
    );
    if let Err(err) = err_room {
        assert!(err.message_zh().contains("房间尺寸"));
    }

    let mut bad_air = sample_request(2, 32);
    bad_air.air_damping = AirDampingProfile {
        temperature_c: 20.0,
        relative_humidity_pct: 120.0,
        pressure_kpa: 101.325,
        alpha_scale: 1.0,
    };
    let err_air = build_early_reflection_wall_spec(&bad_air);
    assert_eq!(
        err_air.as_ref().err(),
        Some(&EarlyReflectionWallSpecError::InvalidAirDamping)
    );
    if let Err(err) = err_air {
        assert!(err.message_zh().contains("空气阻尼"));
    }

    let mut bad_source = sample_request(2, 32);
    bad_source.source_m.x = 9.0;
    assert_eq!(
        build_early_reflection_wall_spec(&bad_source).err(),
        Some(EarlyReflectionWallSpecError::PointOutsideRoom { point: "source_m" })
    );
}
