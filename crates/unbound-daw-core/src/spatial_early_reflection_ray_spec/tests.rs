use super::{
    ListenerOrientation, Point3, ReflectionConfig, ShoeboxRoom, WallAbsorptionConfig, WallFace,
    compute_early_reflections,
};

fn default_room() -> ShoeboxRoom {
    ShoeboxRoom::new(8.0, 10.0, 3.2, 343.0)
}

fn default_config() -> ReflectionConfig {
    ReflectionConfig {
        max_order: 2,
        sample_rate_hz: 48_000.0,
        air_absorption_db_per_m: 0.01,
        wall_clearance_m: 0.1,
        min_gain_linear: 0.0,
        max_reflections: 32,
        include_direct: false,
    }
}

#[test]
fn first_order_returns_six_image_sources() -> Result<(), String> {
    let mut cfg = default_config();
    cfg.max_order = 1;
    let plan = compute_early_reflections(
        default_room(),
        WallAbsorptionConfig::uniform(0.2),
        Point3::new(2.0, 3.0, 1.5),
        Point3::new(5.0, 7.0, 1.6),
        ListenerOrientation::new(0.0),
        cfg,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(plan.first_order_count, 6);
    assert_eq!(plan.second_order_count, 0);
    assert_eq!(plan.rays.len(), 6);
    Ok(())
}

#[test]
fn second_order_returns_six_plus_eighteen_image_sources() -> Result<(), String> {
    let plan = compute_early_reflections(
        default_room(),
        WallAbsorptionConfig::uniform(0.25),
        Point3::new(2.0, 3.0, 1.5),
        Point3::new(5.0, 7.0, 1.6),
        ListenerOrientation::new(0.0),
        default_config(),
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(plan.first_order_count, 6);
    assert_eq!(plan.second_order_count, 18);
    assert_eq!(plan.rays.len(), 24);
    Ok(())
}

#[test]
fn floor_reflection_distance_and_delay_match_geometry() -> Result<(), String> {
    let room = ShoeboxRoom::new(10.0, 10.0, 4.0, 343.0);
    let source = Point3::new(5.0, 5.0, 1.0);
    let listener = Point3::new(5.0, 5.5, 1.0);
    let mut cfg = default_config();
    cfg.max_order = 1;
    let plan = compute_early_reflections(
        room,
        WallAbsorptionConfig::uniform(0.1),
        source,
        listener,
        ListenerOrientation::new(0.0),
        cfg,
    )
    .map_err(|e| e.to_string())?;
    let floor_ray = plan
        .rays
        .iter()
        .find(|r| r.wall_sequence == vec![WallFace::Floor])
        .ok_or_else(|| "未找到地面一阶反射".to_string())?;
    let expected_dist = (0.5_f64 * 0.5_f64 + 2.0_f64 * 2.0_f64).sqrt();
    assert!((floor_ray.distance_m - expected_dist).abs() < 1e-9);
    assert!((floor_ray.arrival_delay_sec - expected_dist / 343.0).abs() < 1e-12);
    assert!((floor_ray.arrival_delay_ms - (expected_dist / 343.0) * 1_000.0).abs() < 1e-9);
    assert!((floor_ray.arrival_delay_samples - (expected_dist / 343.0) * 48_000.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn air_attenuation_reduces_gain_monotonically() -> Result<(), String> {
    let room = default_room();
    let absorption = WallAbsorptionConfig::uniform(0.15);
    let source = Point3::new(2.0, 2.0, 1.5);
    let listener = Point3::new(6.0, 8.0, 1.5);
    let orientation = ListenerOrientation::new(0.0);

    let mut cfg_dry = default_config();
    cfg_dry.air_absorption_db_per_m = 0.0;
    let mut cfg_humid = default_config();
    cfg_humid.air_absorption_db_per_m = 0.2;

    let dry = compute_early_reflections(room, absorption, source, listener, orientation, cfg_dry)
        .map_err(|e| e.to_string())?;
    let humid =
        compute_early_reflections(room, absorption, source, listener, orientation, cfg_humid)
            .map_err(|e| e.to_string())?;

    assert_eq!(dry.rays.len(), humid.rays.len());
    for (d, h) in dry.rays.iter().zip(humid.rays.iter()) {
        assert!((d.air_attenuation - 1.0).abs() < 1e-12);
        assert!(h.air_attenuation < d.air_attenuation);
        assert!(h.total_gain < d.total_gain);
    }
    Ok(())
}

#[test]
fn listener_yaw_rotates_relative_azimuth() {
    let orientation_front = ListenerOrientation::new(0.0);
    let orientation_right = ListenerOrientation::new(90.0);
    let listener = Point3::new(0.0, 0.0, 1.5);
    let target = Point3::new(0.0, 4.0, 1.5);

    let dir_front = orientation_front.map_direction(listener, target);
    let dir_right = orientation_right.map_direction(listener, target);

    assert!((dir_front.relative_azimuth_deg - 0.0).abs() < 1e-9);
    assert!((dir_front.stereo_pan - 0.0).abs() < 1e-9);
    assert!((dir_right.relative_azimuth_deg - (-90.0)).abs() < 1e-9);
    assert!((dir_right.stereo_pan - (-1.0)).abs() < 1e-9);
}

#[test]
fn deterministic_sorting_and_checksum() -> Result<(), String> {
    let room = default_room();
    let absorption = WallAbsorptionConfig {
        left: 0.1,
        right: 0.2,
        back: 0.3,
        front: 0.4,
        floor: 0.15,
        ceiling: 0.25,
    };
    let source = Point3::new(3.0, 4.0, 1.4);
    let listener = Point3::new(5.5, 6.5, 1.6);
    let orientation = ListenerOrientation::new(30.0);
    let cfg = default_config();

    let first = compute_early_reflections(room, absorption, source, listener, orientation, cfg)
        .map_err(|e| e.to_string())?;
    let second = compute_early_reflections(room, absorption, source, listener, orientation, cfg)
        .map_err(|e| e.to_string())?;

    assert_eq!(first, second);
    assert_eq!(first.checksum_fnv1a64, second.checksum_fnv1a64);
    for pair in first.rays.windows(2) {
        assert!(pair[0].arrival_delay_sec <= pair[1].arrival_delay_sec);
    }
    Ok(())
}

#[test]
fn rejects_invalid_order_and_dimensions() {
    let mut bad_order = default_config();
    bad_order.max_order = 3;
    let err = compute_early_reflections(
        default_room(),
        WallAbsorptionConfig::uniform(0.2),
        Point3::new(2.0, 3.0, 1.5),
        Point3::new(5.0, 7.0, 1.6),
        ListenerOrientation::new(0.0),
        bad_order,
    );
    assert!(err.is_err());

    let bad_room = ShoeboxRoom::new(0.5, 10.0, 3.2, 343.0);
    let err = compute_early_reflections(
        bad_room,
        WallAbsorptionConfig::uniform(0.2),
        Point3::new(0.2, 3.0, 1.5),
        Point3::new(0.3, 7.0, 1.6),
        ListenerOrientation::new(0.0),
        default_config(),
    );
    assert!(err.is_err());
}

#[test]
fn rejects_invalid_absorption_and_out_of_bounds_points() {
    let bad_abs = WallAbsorptionConfig {
        left: 1.2,
        right: 0.2,
        back: 0.2,
        front: 0.2,
        floor: 0.2,
        ceiling: 0.2,
    };
    let err = compute_early_reflections(
        default_room(),
        bad_abs,
        Point3::new(2.0, 3.0, 1.5),
        Point3::new(5.0, 7.0, 1.6),
        ListenerOrientation::new(0.0),
        default_config(),
    );
    assert!(err.is_err());

    let err = compute_early_reflections(
        default_room(),
        WallAbsorptionConfig::uniform(0.2),
        Point3::new(9.0, 3.0, 1.5),
        Point3::new(5.0, 7.0, 1.6),
        ListenerOrientation::new(0.0),
        default_config(),
    );
    assert!(err.is_err());
}
