use super::{
    AcousticSceneState, AtmosphericCondition, BandTriple, EarlyReflectionTapConfig, FrequencyBand,
    ImageSourceIndex, RoomAcousticError, RoomDimensions, ShoeboxRoomSpec, Vec3Meters, Vec3Velocity,
    WallAbsorptionProfile, WallSurface, build_early_reflection_tap_list, compute_image_position,
    enumerate_image_sources, estimate_rt60, expected_image_count_for_order,
};
use std::collections::BTreeSet;

#[test]
fn direct_and_first_order_six_wall_reflections_match_exact_geometry()
-> Result<(), RoomAcousticError> {
    let dims = RoomDimensions::new(8.0, 6.0, 4.0)?;
    let absorption = WallAbsorptionProfile::uniform(BandTriple::new(0.19, 0.36, 0.51))?;
    let room = ShoeboxRoomSpec::new(dims, absorption, 48_000.0)?;
    let scene = AcousticSceneState::static_scene(
        Vec3Meters::new(2.0, 1.5, 1.2),
        Vec3Meters::new(5.0, 3.5, 1.2),
    );

    let reflections = enumerate_image_sources(&room, &scene, 1, true)?;
    assert_eq!(reflections.len(), 7);

    let direct = match reflections.iter().find(|r| r.index.is_direct()) {
        Some(item) => item,
        None => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少直达声",
            });
        }
    };
    assert_eq!(direct.order, 0);
    assert!((direct.distance_m - 13.0_f64.sqrt()).abs() < 1.0e-9);
    assert!((direct.wall_gain.low - 1.0).abs() < 1.0e-9);
    assert!((direct.wall_gain.mid - 1.0).abs() < 1.0e-9);
    assert!((direct.wall_gain.high - 1.0).abs() < 1.0e-9);

    let first_order: Vec<_> = reflections.iter().filter(|r| r.order == 1).collect();
    assert_eq!(first_order.len(), 6);

    let mut hit_walls = BTreeSet::new();
    for item in &first_order {
        let mut active_walls = 0usize;
        for wall in WallSurface::all() {
            let count = item.wall_hits.get(&wall).copied().map_or(0, |v| v);
            if count > 0 {
                assert_eq!(count, 1);
                hit_walls.insert(wall);
                active_walls += 1;
            }
        }
        assert_eq!(active_walls, 1);
        assert!((item.wall_gain.low - 0.9).abs() < 1.0e-9);
        assert!((item.wall_gain.mid - 0.8).abs() < 1.0e-9);
        assert!((item.wall_gain.high - 0.7).abs() < 1.0e-9);
    }
    assert_eq!(hit_walls.len(), 6);

    let neg_x_pos =
        compute_image_position(dims, scene.source_position, ImageSourceIndex::new(-1, 0, 0));
    assert!((neg_x_pos.x - (-2.0)).abs() < 1.0e-9);
    let pos_x_pos =
        compute_image_position(dims, scene.source_position, ImageSourceIndex::new(1, 0, 0));
    assert!((pos_x_pos.x - 14.0).abs() < 1.0e-9);
    let pos_z_pos =
        compute_image_position(dims, scene.source_position, ImageSourceIndex::new(0, 0, 1));
    assert!((pos_z_pos.z - 6.8).abs() < 1.0e-9);

    Ok(())
}

#[test]
fn symmetric_room_produces_symmetric_reflections_and_azimuths() -> Result<(), RoomAcousticError> {
    let dims = RoomDimensions::new(10.0, 10.0, 6.0)?;
    let absorption = WallAbsorptionProfile::uniform(BandTriple::uniform(0.25))?;
    let room = ShoeboxRoomSpec::new(dims, absorption, 48_000.0)?;
    let scene = AcousticSceneState::static_scene(
        Vec3Meters::new(3.0, 5.0, 3.0),
        Vec3Meters::new(7.0, 5.0, 3.0),
    );

    let reflections = enumerate_image_sources(&room, &scene, 1, false)?;
    assert_eq!(reflections.len(), 6);

    let left = reflections
        .iter()
        .find(|r| r.index == ImageSourceIndex::new(0, 1, 0));
    let right = reflections
        .iter()
        .find(|r| r.index == ImageSourceIndex::new(0, -1, 0));
    let (left, right) = match (left, right) {
        (Some(l), Some(r)) => (l, r),
        _ => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少左右一阶反射",
            });
        }
    };

    assert!((left.distance_m - right.distance_m).abs() < 1.0e-9);
    assert!((left.broadband_gain - right.broadband_gain).abs() < 1.0e-9);
    assert!((left.azimuth_deg + right.azimuth_deg).abs() < 1.0e-9);
    assert!((left.elevation_deg - right.elevation_deg).abs() < 1.0e-9);

    let floor = reflections
        .iter()
        .find(|r| r.index == ImageSourceIndex::new(0, 0, -1));
    let ceiling = reflections
        .iter()
        .find(|r| r.index == ImageSourceIndex::new(0, 0, 1));
    let (floor, ceiling) = match (floor, ceiling) {
        (Some(f), Some(c)) => (f, c),
        _ => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少上下一阶反射",
            });
        }
    };

    assert!((floor.distance_m - ceiling.distance_m).abs() < 1.0e-9);
    assert!((floor.elevation_deg + ceiling.elevation_deg).abs() < 1.0e-9);

    Ok(())
}

#[test]
fn sabine_and_eyring_rt60_estimates_follow_acoustic_physics() -> Result<(), RoomAcousticError> {
    let dims = RoomDimensions::new(10.0, 8.0, 4.0)?;
    let absorption = WallAbsorptionProfile::uniform(BandTriple::new(0.15, 0.30, 0.50))?;
    let mut room = ShoeboxRoomSpec::new(dims, absorption, 48_000.0)?;
    room.atmosphere = room
        .atmosphere
        .with_air_absorption_db_per_m(BandTriple::uniform(0.0))?;

    let rt60 = estimate_rt60(&room)?;
    assert!((rt60.volume_m3 - 320.0).abs() < 1.0e-9);
    assert!((rt60.total_surface_area_m2 - 304.0).abs() < 1.0e-9);

    assert!(rt60.low.sabine_sec > rt60.low.eyring_sec);
    assert!(rt60.mid.sabine_sec > rt60.mid.eyring_sec);
    assert!(rt60.high.sabine_sec > rt60.high.eyring_sec);

    assert!(rt60.low.eyring_sec > rt60.mid.eyring_sec);
    assert!(rt60.mid.eyring_sec > rt60.high.eyring_sec);

    let anechoic_profile = WallAbsorptionProfile::uniform(BandTriple::uniform(1.0))?;
    let anechoic_room = ShoeboxRoomSpec::new(dims, anechoic_profile, 48_000.0)?;
    let anechoic_rt60 = estimate_rt60(&anechoic_room)?;
    assert!((anechoic_rt60.mid.eyring_sec - 0.0).abs() < 1.0e-12);
    assert!(anechoic_rt60.mid.sabine_sec > 0.0);

    Ok(())
}

#[test]
fn out_of_bounds_source_and_invalid_inputs_return_chinese_errors() -> Result<(), RoomAcousticError>
{
    let dims = RoomDimensions::new(6.0, 5.0, 3.0)?;
    let room = ShoeboxRoomSpec::new(dims, WallAbsorptionProfile::studio_default(), 48_000.0)?;

    let bad_scene = AcousticSceneState::static_scene(
        Vec3Meters::new(6.5, 2.0, 1.5),
        Vec3Meters::new(2.0, 2.0, 1.5),
    );
    let err = match enumerate_image_sources(&room, &bad_scene, 1, true) {
        Err(error) => error,
        Ok(_) => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "应拒绝越界声源",
            });
        }
    };
    assert!(matches!(
        err,
        RoomAcousticError::PositionOutOfRoom { role: "声源", .. }
    ));
    let msg = err.to_string();
    assert!(msg.contains("声源"));
    assert!(msg.contains("超出房间范围"));

    let bad_alpha = WallAbsorptionProfile::uniform(BandTriple::new(0.2, 1.2, 0.3));
    let alpha_err = match bad_alpha {
        Err(error) => error,
        Ok(_) => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "应拒绝非法吸声系数",
            });
        }
    };
    assert!(matches!(
        alpha_err,
        RoomAcousticError::InvalidAbsorptionCoefficient {
            band: FrequencyBand::Mid,
            ..
        }
    ));
    assert!(alpha_err.to_string().contains("吸声系数非法"));

    let bad_dim = RoomDimensions::new(0.05, 4.0, 3.0);
    let dim_err = match bad_dim {
        Err(error) => error,
        Ok(_) => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "应拒绝过小尺寸",
            });
        }
    };
    assert!(dim_err.to_string().contains("尺寸非法"));

    Ok(())
}

#[test]
fn air_absorption_and_inverse_distance_attenuation_scale_properly() -> Result<(), RoomAcousticError>
{
    let dims = RoomDimensions::new(20.0, 15.0, 10.0)?;
    let absorption = WallAbsorptionProfile::uniform(BandTriple::uniform(0.0))?;
    let mut room = ShoeboxRoomSpec::new(dims, absorption, 48_000.0)?;
    room.atmosphere = AtmosphericCondition::from_temperature_humidity(20.0, 45.0)?;

    let scene = AcousticSceneState::static_scene(
        Vec3Meters::new(2.0, 7.5, 5.0),
        Vec3Meters::new(12.0, 7.5, 5.0),
    );
    let reflections = enumerate_image_sources(&room, &scene, 1, true)?;
    let direct = match reflections.iter().find(|r| r.index.is_direct()) {
        Some(item) => item,
        None => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少直达声",
            });
        }
    };

    assert!((direct.distance_m - 10.0).abs() < 1.0e-9);
    assert!((direct.distance_gain - 0.1).abs() < 1.0e-9);
    assert!(direct.air_gain.low > direct.air_gain.mid);
    assert!(direct.air_gain.mid > direct.air_gain.high);
    assert!(direct.total_gain.low > direct.total_gain.high);

    let far_reflection = match reflections
        .iter()
        .find(|r| r.index == ImageSourceIndex::new(1, 0, 0))
    {
        Some(item) => item,
        None => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少后墙反射",
            });
        }
    };
    assert!(far_reflection.distance_m > direct.distance_m);
    assert!(far_reflection.distance_gain < direct.distance_gain);
    assert!(far_reflection.air_gain.high < direct.air_gain.high);

    Ok(())
}

#[test]
fn doppler_shift_reflects_image_velocity_sign_and_rejects_supersonic()
-> Result<(), RoomAcousticError> {
    let dims = RoomDimensions::new(12.0, 8.0, 4.0)?;
    let room = ShoeboxRoomSpec::new(dims, WallAbsorptionProfile::studio_default(), 48_000.0)?;
    let scene = AcousticSceneState::moving_scene(
        Vec3Meters::new(3.0, 4.0, 2.0),
        Vec3Meters::new(8.0, 4.0, 2.0),
        Vec3Velocity::new(20.0, 0.0, 0.0),
        Vec3Velocity::zero(),
    );

    let reflections = enumerate_image_sources(&room, &scene, 1, true)?;
    let direct = match reflections.iter().find(|r| r.index.is_direct()) {
        Some(item) => item,
        None => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少直达声",
            });
        }
    };
    assert!(direct.doppler_ratio > 1.0);

    let neg_x = match reflections
        .iter()
        .find(|r| r.index == ImageSourceIndex::new(-1, 0, 0))
    {
        Some(item) => item,
        None => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "缺少前墙反射",
            });
        }
    };
    assert!((neg_x.image_velocity.vx - (-20.0)).abs() < 1.0e-9);
    assert!(neg_x.doppler_ratio < 1.0);

    let supersonic_scene = AcousticSceneState::moving_scene(
        Vec3Meters::new(3.0, 4.0, 2.0),
        Vec3Meters::new(8.0, 4.0, 2.0),
        Vec3Velocity::new(400.0, 0.0, 0.0),
        Vec3Velocity::zero(),
    );
    let err = match enumerate_image_sources(&room, &supersonic_scene, 0, true) {
        Err(error) => error,
        Ok(_) => {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "应拒绝超音速",
            });
        }
    };
    assert!(matches!(
        err,
        RoomAcousticError::SupersonicRadialSpeed { .. }
    ));
    assert!(err.to_string().contains("亚音速多普勒频移"));

    Ok(())
}

#[test]
fn tap_list_deduplicates_merges_energy_and_truncates_deterministically()
-> Result<(), RoomAcousticError> {
    let dims = RoomDimensions::new(8.0, 8.0, 8.0)?;
    let absorption = WallAbsorptionProfile::uniform(BandTriple::uniform(0.2))?;
    let room = ShoeboxRoomSpec::new(dims, absorption, 48_000.0)?;
    let scene = AcousticSceneState::static_scene(
        Vec3Meters::new(4.0, 4.0, 4.0),
        Vec3Meters::new(4.0, 4.0, 4.0),
    );

    let config = EarlyReflectionTapConfig {
        max_order: 2,
        include_direct: true,
        max_early_time_ms: 100.0,
        min_broadband_gain: 1.0e-5,
        dedup_sample_tolerance: 1,
        max_taps: 3,
    };

    let tap_list = build_early_reflection_tap_list(&room, &scene, &config)?;
    let expected_total = expected_image_count_for_order(0)
        + expected_image_count_for_order(1)
        + expected_image_count_for_order(2);
    assert_eq!(expected_total, 25);
    assert_eq!(tap_list.total_candidate_images, 25);
    assert!(tap_list.merged_duplicate_taps >= 20);
    assert_eq!(tap_list.taps.len(), 3);
    assert!(tap_list.taps[0].is_direct);
    assert_eq!(tap_list.taps[0].delay_samples, 0);
    assert_eq!(tap_list.taps[1].merged_image_count, 6);
    assert!(tap_list.taps[1].delay_samples > tap_list.taps[0].delay_samples);
    assert!(tap_list.taps[2].delay_samples > tap_list.taps[1].delay_samples);

    Ok(())
}

#[test]
fn higher_order_enumeration_matches_octahedral_image_counts() -> Result<(), RoomAcousticError> {
    let dims = RoomDimensions::new(9.0, 7.0, 3.5)?;
    let room = ShoeboxRoomSpec::new(dims, WallAbsorptionProfile::studio_default(), 44_100.0)?;
    let scene = AcousticSceneState::static_scene(
        Vec3Meters::new(2.5, 3.0, 1.5),
        Vec3Meters::new(6.0, 4.2, 1.6),
    );

    let order2 = enumerate_image_sources(&room, &scene, 2, true)?;
    assert_eq!(order2.len(), 1 + 6 + 18);

    let order3 = enumerate_image_sources(&room, &scene, 3, false)?;
    assert_eq!(order3.len(), 6 + 18 + 38);

    for pair in order3.windows(2) {
        assert!(pair[0].arrival_time_sec <= pair[1].arrival_time_sec);
    }

    Ok(())
}
