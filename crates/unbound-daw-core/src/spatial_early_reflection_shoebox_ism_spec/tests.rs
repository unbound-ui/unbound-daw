use std::collections::BTreeMap;

use super::{
    ImageIndex, Point3, RoomDimensions, ShoeboxIsmConfig, ShoeboxIsmError, WallAbsorption,
    WallFace, compute_shoebox_ism, estimate_rt60,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn sample_room() -> Result<RoomDimensions, String> {
    RoomDimensions::new(8.0, 6.0, 3.0).map_err(|e| e.to_string())
}

fn sample_absorption() -> Result<WallAbsorption, String> {
    WallAbsorption::new(0.20, 0.25, 0.15, 0.30, 0.10, 0.40).map_err(|e| e.to_string())
}

#[test]
fn validates_room_dimensions_and_geometry() -> Result<(), String> {
    let room = sample_room()?;
    assert!(approx_eq(room.volume_m3(), 144.0, 1e-12));
    assert!(approx_eq(room.surface_area_m2(), 180.0, 1e-12));
    assert!(approx_eq(room.mean_free_path_m(), 3.2, 1e-12));
    assert!(approx_eq(
        room.wall_area_m2(WallFace::WestXMin),
        18.0,
        1e-12
    ));
    assert!(approx_eq(
        room.wall_area_m2(WallFace::SouthYMin),
        24.0,
        1e-12
    ));
    assert!(approx_eq(
        room.wall_area_m2(WallFace::FloorZMin),
        48.0,
        1e-12
    ));
    assert!(room.contains_point(Point3::new(1.0, 1.0, 1.0)));
    assert!(!room.contains_point(Point3::new(0.0, 1.0, 1.0)));
    assert!(!room.contains_point(Point3::new(8.0, 1.0, 1.0)));

    let err = RoomDimensions::new(0.2, 6.0, 3.0).err();
    assert!(matches!(
        err,
        Some(ShoeboxIsmError::InvalidRoomDimension { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("尺寸无效"));
    }

    let err_nan = RoomDimensions::new(f64::NAN, 6.0, 3.0).err();
    assert!(matches!(
        err_nan,
        Some(ShoeboxIsmError::InvalidRoomDimension { .. })
    ));
    Ok(())
}

#[test]
fn validates_wall_absorption_and_reflection_gains() -> Result<(), String> {
    let abs = sample_absorption()?;
    assert!(approx_eq(
        abs.reflection_gain(WallFace::WestXMin),
        0.8_f64.sqrt(),
        1e-12
    ));
    assert!(approx_eq(
        abs.reflection_gain(WallFace::CeilingZMax),
        0.6_f64.sqrt(),
        1e-12
    ));
    let gains = abs.reflection_gains();
    assert_eq!(gains.len(), 6);

    let full_abs = WallAbsorption::uniform(1.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(
        full_abs.reflection_gain(WallFace::FloorZMin),
        0.0,
        1e-12
    ));

    let zero_abs = WallAbsorption::uniform(0.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(
        zero_abs.reflection_gain(WallFace::FloorZMin),
        1.0,
        1e-12
    ));

    let bad_high = WallAbsorption::uniform(1.05).err();
    assert!(matches!(
        bad_high,
        Some(ShoeboxIsmError::InvalidWallAbsorption { .. })
    ));
    if let Some(e) = bad_high {
        assert!(e.to_string().contains("吸声系数无效"));
    }

    let bad_neg = WallAbsorption::new(0.1, -0.01, 0.2, 0.2, 0.2, 0.2).err();
    assert!(matches!(
        bad_neg,
        Some(ShoeboxIsmError::InvalidWallAbsorption {
            wall: WallFace::EastXMax,
            ..
        })
    ));
    Ok(())
}

#[test]
fn rejects_invalid_config_parameters_with_chinese_errors() -> Result<(), String> {
    let room = sample_room()?;
    let abs = sample_absorption()?;
    let src = Point3::new(2.0, 2.0, 1.5);
    let lst = Point3::new(5.0, 4.0, 1.5);

    let mut cfg = ShoeboxIsmConfig::standard(room, abs, src, lst, 0, 120.0, 48_000);
    let e_order = compute_shoebox_ism(&cfg).err();
    assert!(matches!(
        e_order,
        Some(ShoeboxIsmError::InvalidMaxOrder { order: 0 })
    ));
    if let Some(e) = e_order {
        assert!(e.to_string().contains("最大反射阶数无效"));
    }

    cfg.max_order = 4;
    assert!(matches!(
        compute_shoebox_ism(&cfg).err(),
        Some(ShoeboxIsmError::InvalidMaxOrder { order: 4 })
    ));

    cfg.max_order = 2;
    cfg.source = Point3::new(8.5, 2.0, 1.5);
    let e_oob = compute_shoebox_ism(&cfg).err();
    assert!(matches!(
        e_oob,
        Some(ShoeboxIsmError::PointOutOfBounds { .. })
    ));
    if let Some(e) = e_oob {
        assert!(e.to_string().contains("声源"));
    }

    cfg.source = lst;
    let e_close = compute_shoebox_ism(&cfg).err();
    assert!(matches!(
        e_close,
        Some(ShoeboxIsmError::SourceListenerTooClose { .. })
    ));
    if let Some(e) = e_close {
        assert!(e.to_string().contains("距离过近"));
    }

    cfg.source = src;
    cfg.max_delay_ms = 2.0;
    let e_win = compute_shoebox_ism(&cfg).err();
    assert!(matches!(
        e_win,
        Some(ShoeboxIsmError::DirectSoundExceedsWindow { .. })
    ));
    if let Some(e) = e_win {
        assert!(e.to_string().contains("直达声传播时延"));
    }

    cfg.max_delay_ms = 200.0;
    cfg.sample_rate_hz = 4_000;
    assert!(matches!(
        compute_shoebox_ism(&cfg).err(),
        Some(ShoeboxIsmError::InvalidSampleRateHz {
            sample_rate_hz: 4_000
        })
    ));

    cfg.sample_rate_hz = 48_000;
    cfg.speed_of_sound_mps = 100.0;
    assert!(matches!(
        compute_shoebox_ism(&cfg).err(),
        Some(ShoeboxIsmError::InvalidSpeedOfSound { .. })
    ));

    cfg.speed_of_sound_mps = 343.0;
    cfg.reference_distance_m = 0.0;
    assert!(matches!(
        compute_shoebox_ism(&cfg).err(),
        Some(ShoeboxIsmError::InvalidReferenceDistance { .. })
    ));

    cfg.reference_distance_m = 1.0;
    cfg.air_absorption_neper_per_m = -0.001;
    assert!(matches!(
        compute_shoebox_ism(&cfg).err(),
        Some(ShoeboxIsmError::InvalidAirAbsorption { .. })
    ));
    Ok(())
}

#[test]
fn enumerates_exact_allen_berkley_counts_per_order() -> Result<(), String> {
    let room = sample_room()?;
    let abs = sample_absorption()?;
    let src = Point3::new(2.0, 2.0, 1.5);
    let lst = Point3::new(5.0, 4.0, 1.5);

    let cfg1 = ShoeboxIsmConfig::standard(room, abs, src, lst, 1, 500.0, 48_000);
    let plan1 = compute_shoebox_ism(&cfg1).map_err(|e| e.to_string())?;
    assert_eq!(plan1.total_enumerated_images, 7);
    assert_eq!(plan1.pruned_by_delay_count, 0);
    assert_eq!(plan1.paths.len(), 7);
    assert_eq!(plan1.early_reflections().len(), 6);
    assert_eq!(plan1.order_counts.get(&0), Some(&1));
    assert_eq!(plan1.order_counts.get(&1), Some(&6));
    assert_eq!(plan1.engaged_walls.len(), 6);

    let cfg2 = ShoeboxIsmConfig::standard(room, abs, src, lst, 2, 500.0, 48_000);
    let plan2 = compute_shoebox_ism(&cfg2).map_err(|e| e.to_string())?;
    assert_eq!(plan2.total_enumerated_images, 25);
    assert_eq!(plan2.order_counts.get(&2), Some(&18));

    let cfg3 = ShoeboxIsmConfig::standard(room, abs, src, lst, 3, 500.0, 48_000);
    let plan3 = compute_shoebox_ism(&cfg3).map_err(|e| e.to_string())?;
    assert_eq!(plan3.total_enumerated_images, 63);
    assert_eq!(plan3.order_counts.get(&3), Some(&38));
    assert_eq!(plan3.paths_for_order(3).len(), 38);
    Ok(())
}

#[test]
fn verifies_first_order_mirror_coordinates_gains_and_doa() -> Result<(), String> {
    let room = RoomDimensions::new(10.0, 8.0, 4.0).map_err(|e| e.to_string())?;
    let abs = WallAbsorption::new(0.19, 0.36, 0.51, 0.64, 0.75, 0.84).map_err(|e| e.to_string())?;
    let src = Point3::new(2.0, 4.0, 2.0);
    let lst = Point3::new(5.0, 4.0, 2.0);

    let cfg = ShoeboxIsmConfig::standard(room, abs, src, lst, 1, 200.0, 48_000);
    let plan = compute_shoebox_ism(&cfg).map_err(|e| e.to_string())?;

    assert!(plan.direct_path.is_direct);
    assert!(approx_eq(plan.direct_path.distance_m, 3.0, 1e-12));
    assert!(approx_eq(plan.direct_path.relative_delay_ms, 0.0, 1e-12));
    assert!(approx_eq(plan.direct_path.wall_gain, 1.0, 1e-12));
    assert!(approx_eq(plan.direct_path.gain, 1.0 / 3.0, 1e-12));
    assert!(approx_eq(plan.direct_path.doa.unit_vector.x, -1.0, 1e-12));
    assert!(approx_eq(plan.direct_path.doa.unit_vector.y, 0.0, 1e-12));
    assert!(approx_eq(plan.direct_path.doa.unit_vector.z, 0.0, 1e-12));
    assert!(approx_eq(
        plan.direct_path.doa.azimuth_deg.abs(),
        180.0,
        1e-9
    ));
    assert!(approx_eq(plan.direct_path.doa.elevation_deg, 0.0, 1e-9));

    let west = plan
        .paths
        .iter()
        .find(|p| p.image_index == ImageIndex::new(-1, 0, 0))
        .ok_or_else(|| "未找到西墙一阶反射路径".to_string())?;
    assert!(approx_eq(west.image_position.x, -2.0, 1e-12));
    assert!(approx_eq(west.distance_m, 7.0, 1e-12));
    assert!(approx_eq(west.wall_gain, 0.9, 1e-12));
    assert!(approx_eq(west.gain, 0.9 / 7.0, 1e-12));
    assert_eq!(west.wall_bounces.get(&WallFace::WestXMin), Some(&1));

    let east = plan
        .paths
        .iter()
        .find(|p| p.image_index == ImageIndex::new(1, 0, 0))
        .ok_or_else(|| "未找到东墙一阶反射路径".to_string())?;
    assert!(approx_eq(east.image_position.x, 18.0, 1e-12));
    assert!(approx_eq(east.distance_m, 13.0, 1e-12));
    assert!(approx_eq(east.wall_gain, 0.8, 1e-12));
    assert!(approx_eq(east.doa.unit_vector.x, 1.0, 1e-12));
    assert!(approx_eq(east.doa.azimuth_deg, 0.0, 1e-9));

    let floor = plan
        .paths
        .iter()
        .find(|p| p.image_index == ImageIndex::new(0, 0, -1))
        .ok_or_else(|| "未找到地面一阶反射路径".to_string())?;
    assert!(approx_eq(floor.image_position.z, -2.0, 1e-12));
    assert!(approx_eq(floor.distance_m, 5.0, 1e-12));
    assert!(approx_eq(floor.wall_gain, 0.5, 1e-12));
    assert!(floor.doa.elevation_deg < 0.0);
    assert!(approx_eq(floor.doa.unit_vector.norm(), 1.0, 1e-12));
    Ok(())
}

#[test]
fn verifies_higher_order_wall_bounce_counts_and_delay_pruning() -> Result<(), String> {
    let room = RoomDimensions::new(6.0, 5.0, 3.0).map_err(|e| e.to_string())?;
    let abs = WallAbsorption::new(0.2, 0.3, 0.2, 0.3, 0.1, 0.4).map_err(|e| e.to_string())?;
    let src = Point3::new(1.5, 2.0, 1.2);
    let lst = Point3::new(4.5, 3.0, 1.5);

    let full_cfg = ShoeboxIsmConfig::standard(room, abs, src, lst, 3, 500.0, 48_000);
    let full_plan = compute_shoebox_ism(&full_cfg).map_err(|e| e.to_string())?;

    let triple_x = full_plan
        .paths
        .iter()
        .find(|p| p.image_index == ImageIndex::new(3, 0, 0))
        .ok_or_else(|| "未找到三阶 X 正向镜像".to_string())?;
    assert_eq!(triple_x.order, 3);
    assert!(approx_eq(triple_x.image_position.x, 22.5, 1e-12));
    let mut target_bounces = BTreeMap::new();
    target_bounces.insert(WallFace::WestXMin, 1);
    target_bounces.insert(WallFace::EastXMax, 2);
    assert_eq!(triple_x.wall_bounces, target_bounces);

    let target_wall_gain =
        abs.reflection_gain(WallFace::WestXMin) * abs.reflection_gain(WallFace::EastXMax).powi(2);
    assert!(approx_eq(triple_x.wall_gain, target_wall_gain, 1e-12));

    let short_cfg = ShoeboxIsmConfig::standard(room, abs, src, lst, 3, 30.0, 48_000);
    let short_plan = compute_shoebox_ism(&short_cfg).map_err(|e| e.to_string())?;
    assert!(short_plan.pruned_by_delay_count > 0);
    assert_eq!(
        short_plan.paths.len() + short_plan.pruned_by_delay_count,
        short_plan.total_enumerated_images
    );
    for p in &short_plan.paths {
        assert!(p.delay_ms <= 30.0);
        assert!(approx_eq(p.doa.unit_vector.norm(), 1.0, 1e-12));
    }
    Ok(())
}

#[test]
fn guarantees_deterministic_delay_sorting_in_symmetric_room() -> Result<(), String> {
    let room = RoomDimensions::new(6.0, 6.0, 6.0).map_err(|e| e.to_string())?;
    let abs = WallAbsorption::uniform(0.25).map_err(|e| e.to_string())?;
    let src = Point3::new(3.0, 3.0, 2.0);
    let lst = Point3::new(3.0, 3.0, 4.0);

    let cfg = ShoeboxIsmConfig::standard(room, abs, src, lst, 3, 500.0, 48_000);
    let plan_a = compute_shoebox_ism(&cfg).map_err(|e| e.to_string())?;
    let plan_b = compute_shoebox_ism(&cfg).map_err(|e| e.to_string())?;
    assert_eq!(plan_a, plan_b);

    for pair in plan_a.paths.windows(2) {
        let left = &pair[0];
        let right = &pair[1];
        assert!(left.delay_ms <= right.delay_ms + 1e-15);
        if (left.delay_ms - right.delay_ms).abs() == 0.0 && left.order == right.order {
            assert!(left.image_index < right.image_index);
        }
    }
    assert!(plan_a.paths[0].is_direct);
    assert!(plan_a.early_energy_ratio() > 0.0);
    Ok(())
}

#[test]
fn computes_sabine_and_eyring_rt60_estimates() -> Result<(), String> {
    let room = sample_room()?;
    let abs = sample_absorption()?;
    let est = estimate_rt60(&room, &abs, 343.0).map_err(|e| e.to_string())?;

    let target_sabins =
        18.0 * 0.20 + 18.0 * 0.25 + 24.0 * 0.15 + 24.0 * 0.30 + 48.0 * 0.10 + 48.0 * 0.40;
    assert!(approx_eq(est.total_absorption_sabins, target_sabins, 1e-12));

    let sabine = est
        .sabine_rt60_s
        .ok_or_else(|| "期望得到有效的 Sabine RT60".to_string())?;
    let eyring = est
        .eyring_rt60_s
        .ok_or_else(|| "期望得到有效的 Eyring RT60".to_string())?;
    assert!(sabine > 0.0);
    assert!(eyring > 0.0);
    assert!(eyring < sabine);

    let k = (24.0 * std::f64::consts::LN_10) / 343.0;
    assert!(approx_eq(sabine, k * 144.0 / target_sabins, 1e-12));

    let anechoic = WallAbsorption::uniform(1.0).map_err(|e| e.to_string())?;
    let est_anechoic = estimate_rt60(&room, &anechoic, 343.0).map_err(|e| e.to_string())?;
    assert_eq!(est_anechoic.eyring_rt60_s, Some(0.0));
    assert!(est_anechoic.sabine_rt60_s.is_some());

    let lossless = WallAbsorption::uniform(0.0).map_err(|e| e.to_string())?;
    let est_lossless = estimate_rt60(&room, &lossless, 343.0).map_err(|e| e.to_string())?;
    assert_eq!(est_lossless.sabine_rt60_s, None);
    assert_eq!(est_lossless.eyring_rt60_s, None);
    Ok(())
}

#[test]
fn applies_air_absorption_and_sample_delay_rounding() -> Result<(), String> {
    let room = sample_room()?;
    let abs = sample_absorption()?;
    let src = Point3::new(1.0, 2.0, 1.5);
    let lst = Point3::new(4.43, 2.0, 1.5);

    let mut cfg = ShoeboxIsmConfig::standard(room, abs, src, lst, 1, 200.0, 48_000);
    let plan_dry = compute_shoebox_ism(&cfg).map_err(|e| e.to_string())?;
    assert!(approx_eq(plan_dry.direct_path.delay_ms, 10.0, 1e-9));
    assert_eq!(plan_dry.direct_path.delay_samples, 480);

    cfg.air_absorption_neper_per_m = 0.02;
    let plan_air = compute_shoebox_ism(&cfg).map_err(|e| e.to_string())?;
    assert!(plan_air.direct_path.air_attenuation < 1.0);
    assert!(plan_air.direct_path.gain < plan_dry.direct_path.gain);
    Ok(())
}
