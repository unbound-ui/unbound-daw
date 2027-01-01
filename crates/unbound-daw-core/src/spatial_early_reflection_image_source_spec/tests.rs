use std::error::Error;

use super::*;

fn sample_room() -> RoomDimensions {
    RoomDimensions::new(8.0, 6.0, 3.2)
}

fn sample_absorption() -> WallAbsorptionProfile {
    WallAbsorptionProfile {
        neg_x: 0.20,
        pos_x: 0.25,
        neg_y: 0.30,
        pos_y: 0.15,
        neg_z: 0.10,
        pos_z: 0.35,
    }
}

fn approx_eq(lhs: f64, rhs: f64, tol: f64) -> bool {
    (lhs - rhs).abs() <= tol
}

#[test]
fn reflection_counts_match_image_source_combinatorics() -> Result<(), ImageSourceError> {
    let source = Point3d::new(2.0, 2.0, 1.5);
    let listener = Point3d::new(5.5, 4.0, 1.5);

    let plan1 = synthesize_early_reflections(&EarlyReflectionConfig::new(
        sample_room(),
        sample_absorption(),
        source,
        listener,
        1,
    ))?;
    assert_eq!(plan1.summary.total_taps, 7);
    assert_eq!(plan1.summary.direct_tap_count, 1);
    assert_eq!(plan1.summary.reflection_tap_count, 6);
    assert_eq!(plan1.summary.counts_by_order, [1, 6, 0, 0]);
    assert_eq!(plan1.taps_for_order(1).len(), 6);

    let plan2 = synthesize_early_reflections(&EarlyReflectionConfig::new(
        sample_room(),
        sample_absorption(),
        source,
        listener,
        2,
    ))?;
    assert_eq!(plan2.summary.total_taps, 25);
    assert_eq!(plan2.summary.counts_by_order, [1, 6, 18, 0]);
    assert_eq!(plan2.taps_for_order(2).len(), 18);

    let plan3 = synthesize_early_reflections(&EarlyReflectionConfig::new(
        sample_room(),
        sample_absorption(),
        source,
        listener,
        3,
    ))?;
    assert_eq!(plan3.summary.total_taps, 63);
    assert_eq!(plan3.summary.direct_tap_count, 1);
    assert_eq!(plan3.summary.reflection_tap_count, 62);
    assert_eq!(plan3.summary.counts_by_order, [1, 6, 18, 38]);
    assert_eq!(plan3.taps_for_order(3).len(), 38);
    assert!(plan3.summary.initial_time_delay_gap_seconds.is_some());
    assert!(plan3.summary.direct_to_reflected_ratio_db.is_some());
    assert!(plan3.summary.max_delay_seconds > plan3.summary.direct_delay_seconds);

    Ok(())
}

#[test]
fn image_source_coordinates_and_wall_bounces_match_analytic_mirroring()
-> Result<(), ImageSourceError> {
    let room = RoomDimensions::new(10.0, 8.0, 4.0);
    let source = Point3d::new(2.0, 3.0, 1.2);
    let listener = Point3d::new(6.0, 5.0, 1.6);
    let config = EarlyReflectionConfig::new(room, sample_absorption(), source, listener, 3);
    let plan = synthesize_early_reflections(&config)?;

    let find_tap = |nx: i8, ny: i8, nz: i8| -> Option<&ReflectionTap> {
        let target = LatticeIndex::new(nx, ny, nz);
        plan.taps.iter().find(|tap| tap.lattice_index == target)
    };

    let cases: &[(i8, i8, i8, Point3d, [u8; 6])] = &[
        (0, 0, 0, Point3d::new(2.0, 3.0, 1.2), [0, 0, 0, 0, 0, 0]),
        (-1, 0, 0, Point3d::new(-2.0, 3.0, 1.2), [1, 0, 0, 0, 0, 0]),
        (1, 0, 0, Point3d::new(18.0, 3.0, 1.2), [0, 1, 0, 0, 0, 0]),
        (0, -1, 0, Point3d::new(2.0, -3.0, 1.2), [0, 0, 1, 0, 0, 0]),
        (0, 1, 0, Point3d::new(2.0, 13.0, 1.2), [0, 0, 0, 1, 0, 0]),
        (0, 0, -1, Point3d::new(2.0, 3.0, -1.2), [0, 0, 0, 0, 1, 0]),
        (0, 0, 1, Point3d::new(2.0, 3.0, 6.8), [0, 0, 0, 0, 0, 1]),
        (2, 0, 0, Point3d::new(22.0, 3.0, 1.2), [1, 1, 0, 0, 0, 0]),
        (-2, 0, 0, Point3d::new(-18.0, 3.0, 1.2), [1, 1, 0, 0, 0, 0]),
        (1, -1, 1, Point3d::new(18.0, -3.0, 6.8), [0, 1, 1, 0, 0, 1]),
        (-3, 0, 0, Point3d::new(-22.0, 3.0, 1.2), [2, 1, 0, 0, 0, 0]),
    ];

    for &(nx, ny, nz, expected_pos, expected_bounces) in cases {
        let tap = match find_tap(nx, ny, nz) {
            Some(found) => found,
            None => {
                assert!(false, "未找到预期镜像声源索引");
                return Ok(());
            }
        };
        assert!(approx_eq(tap.image_position.x_m, expected_pos.x_m, 1e-12));
        assert!(approx_eq(tap.image_position.y_m, expected_pos.y_m, 1e-12));
        assert!(approx_eq(tap.image_position.z_m, expected_pos.z_m, 1e-12));
        assert_eq!(
            tap.wall_bounces.for_surface(WallSurface::NegX),
            expected_bounces[0]
        );
        assert_eq!(
            tap.wall_bounces.for_surface(WallSurface::PosX),
            expected_bounces[1]
        );
        assert_eq!(
            tap.wall_bounces.for_surface(WallSurface::NegY),
            expected_bounces[2]
        );
        assert_eq!(
            tap.wall_bounces.for_surface(WallSurface::PosY),
            expected_bounces[3]
        );
        assert_eq!(
            tap.wall_bounces.for_surface(WallSurface::NegZ),
            expected_bounces[4]
        );
        assert_eq!(
            tap.wall_bounces.for_surface(WallSurface::PosZ),
            expected_bounces[5]
        );
        assert_eq!(tap.wall_bounces.total_bounces(), tap.order);
    }

    Ok(())
}

#[test]
fn delays_spreading_and_reflection_energy_product_are_exact() -> Result<(), ImageSourceError> {
    let room = RoomDimensions::new(10.0, 8.0, 4.0);
    let absorption = sample_absorption();
    let source = Point3d::new(2.0, 4.0, 2.0);
    let listener = Point3d::new(6.0, 4.0, 2.0);
    let mut config = EarlyReflectionConfig::new(room, absorption, source, listener, 2);
    config.speed_of_sound_mps = 340.0;
    config.sample_rate_hz = 48_000.0;
    config.reference_distance_m = 1.0;

    let plan = synthesize_early_reflections(&config)?;

    assert!(plan.direct_tap.is_direct);
    assert!(approx_eq(plan.direct_tap.distance_m, 4.0, 1e-12));
    assert!(approx_eq(plan.direct_tap.delay_seconds, 4.0 / 340.0, 1e-12));
    assert!(approx_eq(
        plan.direct_tap.relative_delay_seconds,
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        plan.direct_tap.delay_samples_exact,
        (4.0 / 340.0) * 48_000.0,
        1e-9
    ));
    assert_eq!(plan.direct_tap.delay_samples_rounded, 565);
    assert!(approx_eq(
        plan.direct_tap.geometric_pressure_gain,
        0.25,
        1e-12
    ));
    assert!(approx_eq(plan.direct_tap.wall_energy_product, 1.0, 1e-12));
    assert!(approx_eq(plan.direct_tap.wall_pressure_product, 1.0, 1e-12));
    assert!(approx_eq(plan.direct_tap.pressure_gain, 0.25, 1e-12));
    assert!(approx_eq(plan.direct_tap.energy_gain, 0.0625, 1e-12));
    assert!(approx_eq(
        plan.direct_tap.gain_db,
        20.0 * 0.25_f64.log10(),
        1e-12
    ));

    let tap_neg_x_pos_z = match plan
        .taps
        .iter()
        .find(|tap| tap.lattice_index == LatticeIndex::new(-1, 0, 1))
    {
        Some(found) => found,
        None => {
            assert!(false, "未找到 (-1, 0, 1) 二阶镜像声源");
            return Ok(());
        }
    };
    let expected_dist = (8.0_f64 * 8.0 + 4.0 * 4.0).sqrt();
    let expected_wall_energy = (1.0 - absorption.neg_x) * (1.0 - absorption.pos_z);
    let expected_geom = 1.0 / expected_dist;
    let expected_pressure = expected_geom * expected_wall_energy.sqrt();
    let expected_energy = expected_geom * expected_geom * expected_wall_energy;

    assert!(!tap_neg_x_pos_z.is_direct);
    assert!(approx_eq(tap_neg_x_pos_z.distance_m, expected_dist, 1e-12));
    assert!(approx_eq(
        tap_neg_x_pos_z.wall_energy_product,
        expected_wall_energy,
        1e-12
    ));
    assert!(approx_eq(
        tap_neg_x_pos_z.wall_pressure_product,
        absorption.pressure_reflection_for(WallSurface::NegX)
            * absorption.pressure_reflection_for(WallSurface::PosZ),
        1e-12
    ));
    assert!(approx_eq(
        tap_neg_x_pos_z.pressure_gain,
        expected_pressure,
        1e-12
    ));
    assert!(approx_eq(
        tap_neg_x_pos_z.energy_gain,
        expected_energy,
        1e-12
    ));
    assert!(approx_eq(
        tap_neg_x_pos_z.relative_delay_seconds,
        tap_neg_x_pos_z.delay_seconds - plan.direct_tap.delay_seconds,
        1e-12
    ));

    let full_absorption = WallAbsorptionProfile::uniform(1.0);
    let anechoic_plan = synthesize_early_reflections(&EarlyReflectionConfig::new(
        room,
        full_absorption,
        source,
        listener,
        1,
    ))?;
    for tap in anechoic_plan.taps_for_order(1) {
        assert_eq!(tap.wall_energy_product, 0.0);
        assert_eq!(tap.pressure_gain, 0.0);
        assert!(tap.gain_db.is_infinite() && tap.gain_db.is_sign_negative());
    }
    assert!(anechoic_plan.summary.direct_to_reflected_ratio_db.is_none());

    Ok(())
}

#[test]
fn doa_angles_and_all_sort_modes_are_deterministic() -> Result<(), ImageSourceError> {
    let room = RoomDimensions::new(10.0, 10.0, 6.0);
    let absorption = sample_absorption();
    let listener = Point3d::new(5.0, 5.0, 3.0);

    let forward_plan = synthesize_early_reflections(&EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(5.0, 7.0, 3.0),
        listener,
        1,
    ))?;
    assert!(approx_eq(
        forward_plan.direct_tap.direction.azimuth_deg,
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        forward_plan.direct_tap.direction.elevation_deg,
        0.0,
        1e-12
    ));

    let right_plan = synthesize_early_reflections(&EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(7.0, 5.0, 3.0),
        listener,
        1,
    ))?;
    assert!(approx_eq(
        right_plan.direct_tap.direction.azimuth_deg,
        90.0,
        1e-12
    ));

    let left_plan = synthesize_early_reflections(&EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(3.0, 5.0, 3.0),
        listener,
        1,
    ))?;
    assert!(approx_eq(
        left_plan.direct_tap.direction.azimuth_deg,
        -90.0,
        1e-12
    ));

    let overhead_plan = synthesize_early_reflections(&EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(5.0, 5.0, 5.0),
        listener,
        1,
    ))?;
    assert!(approx_eq(
        overhead_plan.direct_tap.direction.elevation_deg,
        90.0,
        1e-12
    ));

    let config = EarlyReflectionConfig::new(
        sample_room(),
        absorption,
        Point3d::new(2.3, 1.7, 1.2),
        Point3d::new(5.4, 4.1, 1.8),
        3,
    );
    let run_a = synthesize_early_reflections(&config)?;
    let run_b = synthesize_early_reflections(&config)?;
    assert_eq!(run_a, run_b);

    let by_delay = run_a.sorted_by(TapSortMode::ByArrivalDelay);
    for pair in by_delay.windows(2) {
        assert!(pair[0].delay_seconds <= pair[1].delay_seconds);
    }

    let by_az = run_a.sorted_by(TapSortMode::ByAzimuthThenElevation);
    for pair in by_az.windows(2) {
        assert!(
            pair[0].direction.azimuth_deg < pair[1].direction.azimuth_deg
                || (approx_eq(
                    pair[0].direction.azimuth_deg,
                    pair[1].direction.azimuth_deg,
                    1e-12
                ) && pair[0].direction.elevation_deg <= pair[1].direction.elevation_deg)
        );
    }

    let by_el = run_a.sorted_by(TapSortMode::ByElevationThenAzimuth);
    for pair in by_el.windows(2) {
        assert!(
            pair[0].direction.elevation_deg < pair[1].direction.elevation_deg
                || (approx_eq(
                    pair[0].direction.elevation_deg,
                    pair[1].direction.elevation_deg,
                    1e-12
                ) && pair[0].direction.azimuth_deg <= pair[1].direction.azimuth_deg)
        );
    }

    let by_energy = run_a.sorted_by(TapSortMode::ByEnergyDescending);
    for pair in by_energy.windows(2) {
        assert!(pair[0].energy_gain >= pair[1].energy_gain);
    }

    Ok(())
}

#[test]
fn exclude_direct_path_and_sabine_rt60_work_correctly() -> Result<(), ImageSourceError> {
    let room = sample_room();
    let absorption = WallAbsorptionProfile::uniform(0.25);
    let mut config = EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(2.0, 2.0, 1.4),
        Point3d::new(5.0, 3.5, 1.5),
        2,
    );
    config.include_direct_path = false;

    let plan = synthesize_early_reflections(&config)?;
    assert_eq!(plan.summary.direct_tap_count, 0);
    assert_eq!(plan.summary.reflection_tap_count, 24);
    assert_eq!(plan.summary.total_taps, 24);
    assert!(plan.taps.iter().all(|tap| !tap.is_direct));
    assert!(plan.direct_tap.is_direct);

    assert!(approx_eq(absorption.mean_absorption(room), 0.25, 1e-12));
    let rt60 = absorption.sabine_rt60_seconds(room, 343.0)?;
    let expected_rt60 =
        (55.262_042_231_857_095 * room.volume_m3()) / (343.0 * 0.25 * room.surface_area_m2());
    assert!(approx_eq(rt60, expected_rt60, 1e-12));

    let zero_room = RoomDimensions::new(0.0, 0.0, 0.0);
    assert_eq!(absorption.mean_absorption(zero_room), 0.0);

    let zero_abs = WallAbsorptionProfile::uniform(0.0);
    let zero_err = zero_abs.sabine_rt60_seconds(room, 343.0);
    assert_eq!(zero_err, Err(ImageSourceError::ZeroRoomAbsorption));

    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let room = sample_room();
    let absorption = sample_absorption();
    let source = Point3d::new(2.0, 2.0, 1.5);
    let listener = Point3d::new(5.0, 4.0, 1.5);

    let mut invalid_configs: Vec<EarlyReflectionConfig> = Vec::new();

    invalid_configs.push(EarlyReflectionConfig::new(
        RoomDimensions::new(0.2, 6.0, 3.2),
        absorption,
        source,
        listener,
        2,
    ));

    let mut bad_abs = absorption;
    bad_abs.pos_z = 1.2;
    invalid_configs.push(EarlyReflectionConfig::new(
        room, bad_abs, source, listener, 2,
    ));

    invalid_configs.push(EarlyReflectionConfig::new(
        room, absorption, source, listener, 0,
    ));
    invalid_configs.push(EarlyReflectionConfig::new(
        room, absorption, source, listener, 4,
    ));

    let mut bad_speed = EarlyReflectionConfig::new(room, absorption, source, listener, 2);
    bad_speed.speed_of_sound_mps = 100.0;
    invalid_configs.push(bad_speed);

    let mut bad_sr = EarlyReflectionConfig::new(room, absorption, source, listener, 2);
    bad_sr.sample_rate_hz = 1_000.0;
    invalid_configs.push(bad_sr);

    let mut bad_ref = EarlyReflectionConfig::new(room, absorption, source, listener, 2);
    bad_ref.reference_distance_m = 0.0;
    invalid_configs.push(bad_ref);

    let mut bad_clearance = EarlyReflectionConfig::new(room, absorption, source, listener, 2);
    bad_clearance.min_wall_clearance_m = -0.1;
    invalid_configs.push(bad_clearance);

    let mut bad_sep = EarlyReflectionConfig::new(room, absorption, source, listener, 2);
    bad_sep.min_source_listener_distance_m = 0.0;
    invalid_configs.push(bad_sep);

    invalid_configs.push(EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(0.01, 2.0, 1.5),
        listener,
        2,
    ));
    invalid_configs.push(EarlyReflectionConfig::new(
        room,
        absorption,
        source,
        Point3d::new(9.0, 4.0, 1.5),
        2,
    ));
    invalid_configs.push(EarlyReflectionConfig::new(
        room,
        absorption,
        Point3d::new(2.0, 2.0, 1.5),
        Point3d::new(2.02, 2.0, 1.5),
        2,
    ));

    for cfg in &invalid_configs {
        let result = synthesize_early_reflections(cfg);
        match result {
            Ok(_) => assert!(false, "预期配置校验失败但实际通过"),
            Err(err) => {
                let message = err.to_string();
                assert!(!message.is_empty());
                assert!(
                    message
                        .chars()
                        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
                );
                assert!(err.source().is_none());
            }
        }
    }

    let zero_msg = ImageSourceError::ZeroRoomAbsorption.to_string();
    assert!(zero_msg.contains("赛宾混响时间"));
    for surface in [
        WallSurface::NegX,
        WallSurface::PosX,
        WallSurface::NegY,
        WallSurface::PosY,
        WallSurface::NegZ,
        WallSurface::PosZ,
    ] {
        assert!(!surface.label_zh().is_empty());
    }
}
