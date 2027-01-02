use std::collections::BTreeMap;

use super::{
    FrequencyBand, ImageIndex, ImageSourceSolverConfig, ImageSourceSpecError, RoomAcousticConfig,
    RoomDimensionsMeters, Vec3Meters, WallAbsorptionProfile, WallSurface,
    build_early_reflection_tap_table, compute_virtual_source_position, expand_image_indices,
};

fn assert_approx_eq(actual: f64, target: f64, tolerance: f64, label: &str) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tolerance,
        "{label}偏差超限：实际值={actual:.6}，期望值={target:.6}，误差={diff:.6}，容差={tolerance:.6}"
    );
}

#[test]
fn test_direct_sound_and_first_order_six_wall_geometry_and_toa() {
    let room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(6.0, 8.0, 3.0),
        0.19,
        48_000,
    );
    let source = Vec3Meters::new(2.0, 3.0, 1.2);
    let listener = Vec3Meters::new(4.0, 3.0, 1.2);
    let solver = ImageSourceSolverConfig {
        max_order: 1,
        include_direct_sound: true,
        max_tap_count: 16,
        max_toa_ms: 200.0,
        min_gain_linear: 0.0,
        wall_clearance_m: 0.05,
    };

    let Ok(table) = build_early_reflection_tap_table(&room, source, listener, solver) else {
        assert!(false, "合法一阶镜像声源建模不应返回错误");
        return;
    };

    assert_eq!(table.taps.len(), 7, "直达声加六面一阶反射应共计7个抽头");
    assert_eq!(table.total_candidates_evaluated, 7, "一阶候选总数应为7");
    assert_eq!(
        table.summary.active_walls.len(),
        6,
        "一阶反射应覆盖全部六面墙体"
    );

    let direct = &table.taps[0];
    assert_eq!(direct.order, 0, "首个抽头必须为0阶直达声");
    assert_eq!(
        direct.image_index,
        ImageIndex::new(0, 0, 0),
        "直达声镜像索引必须为原点"
    );
    assert_approx_eq(direct.distance_m, 2.0, 1.0e-9, "直达声传播距离");
    assert_approx_eq(
        direct.toa_ms,
        2.0 / 343.0 * 1000.0,
        1.0e-9,
        "直达声到达时间",
    );
    assert_eq!(
        direct.delay_samples,
        ((2.0 / 343.0) * 48_000.0_f64).round() as u64,
        "直达声采样帧延迟应与四舍五入结果一致"
    );
    assert_approx_eq(direct.broadband_gain, 0.5, 1.0e-9, "直达声球面衰减增益");
    assert_approx_eq(
        direct.direction_angles.azimuth_deg,
        -90.0,
        1.0e-9,
        "直达声方位角",
    );
    assert_approx_eq(
        direct.direction_angles.elevation_deg,
        0.0,
        1.0e-9,
        "直达声仰角",
    );

    let target_first_order = [
        (
            ImageIndex::new(-1, 0, 0),
            Vec3Meters::new(-2.0, 3.0, 1.2),
            WallSurface::NegX,
        ),
        (
            ImageIndex::new(1, 0, 0),
            Vec3Meters::new(10.0, 3.0, 1.2),
            WallSurface::PosX,
        ),
        (
            ImageIndex::new(0, -1, 0),
            Vec3Meters::new(2.0, -3.0, 1.2),
            WallSurface::NegY,
        ),
        (
            ImageIndex::new(0, 1, 0),
            Vec3Meters::new(2.0, 13.0, 1.2),
            WallSurface::PosY,
        ),
        (
            ImageIndex::new(0, 0, -1),
            Vec3Meters::new(2.0, 3.0, -1.2),
            WallSurface::NegZ,
        ),
        (
            ImageIndex::new(0, 0, 1),
            Vec3Meters::new(2.0, 3.0, 4.8),
            WallSurface::PosZ,
        ),
    ];

    for (idx, target_pos, target_wall) in target_first_order {
        let computed_pos = compute_virtual_source_position(room.dimensions, source, idx);
        assert_approx_eq(computed_pos.x, target_pos.x, 1.0e-9, "虚拟声源X坐标");
        assert_approx_eq(computed_pos.y, target_pos.y, 1.0e-9, "虚拟声源Y坐标");
        assert_approx_eq(computed_pos.z, target_pos.z, 1.0e-9, "虚拟声源Z坐标");

        let found = table.taps.iter().find(|tap| tap.image_index == idx);
        let Some(tap) = found else {
            assert!(false, "抽头表中缺少预期的一阶墙面反射条目");
            return;
        };
        let target_dist = target_pos.distance_to(listener);
        assert_approx_eq(tap.distance_m, target_dist, 1.0e-9, "一阶反射传播距离");
        assert_approx_eq(
            tap.toa_ms,
            target_dist / 343.0 * 1000.0,
            1.0e-9,
            "一阶反射到达时间",
        );
        assert_approx_eq(
            tap.broadband_gain,
            (1.0 / target_dist) * (1.0 - 0.19_f64).sqrt(),
            1.0e-9,
            "一阶反射累积增益",
        );
        assert_eq!(
            tap.wall_bounces.get(&target_wall).copied(),
            Some(1),
            "一阶反射墙面碰撞计数应为1"
        );
    }
}

#[test]
fn test_absorption_monotonicity_reduces_reflection_gain_and_rt60() {
    let dims = RoomDimensionsMeters::new(5.0, 7.0, 3.2);
    let source = Vec3Meters::new(1.5, 2.0, 1.4);
    let listener = Vec3Meters::new(3.5, 5.0, 1.4);
    let solver = ImageSourceSolverConfig {
        max_order: 2,
        include_direct_sound: true,
        max_tap_count: 64,
        max_toa_ms: 250.0,
        min_gain_linear: 0.0,
        wall_clearance_m: 0.05,
    };

    let low_room = RoomAcousticConfig::with_uniform_absorption(dims, 0.10, 48_000);
    let mid_room = RoomAcousticConfig::with_uniform_absorption(dims, 0.35, 48_000);
    let high_room = RoomAcousticConfig::with_uniform_absorption(dims, 0.70, 48_000);

    let Ok(low_table) = build_early_reflection_tap_table(&low_room, source, listener, solver)
    else {
        assert!(false, "低吸声系数房间建模不应失败");
        return;
    };
    let Ok(mid_table) = build_early_reflection_tap_table(&mid_room, source, listener, solver)
    else {
        assert!(false, "中吸声系数房间建模不应失败");
        return;
    };
    let Ok(high_table) = build_early_reflection_tap_table(&high_room, source, listener, solver)
    else {
        assert!(false, "高吸声系数房间建模不应失败");
        return;
    };

    assert!(
        low_table.summary.early_reflection_energy > mid_table.summary.early_reflection_energy
            && mid_table.summary.early_reflection_energy
                > high_table.summary.early_reflection_energy,
        "吸声系数升高时早期反射总能量必须严格单调递减"
    );
    assert!(
        low_table.summary.mean_sabine_rt60_sec > mid_table.summary.mean_sabine_rt60_sec
            && mid_table.summary.mean_sabine_rt60_sec > high_table.summary.mean_sabine_rt60_sec,
        "吸声系数升高时赛宾混响时间估算必须严格单调递减"
    );
    assert!(
        low_table.summary.mean_eyring_rt60_sec > mid_table.summary.mean_eyring_rt60_sec
            && mid_table.summary.mean_eyring_rt60_sec > high_table.summary.mean_eyring_rt60_sec,
        "吸声系数升高时艾林混响时间估算必须严格单调递减"
    );
    assert!(
        high_table.summary.mean_eyring_rt60_sec < high_table.summary.mean_sabine_rt60_sec,
        "高吸声条件下艾林混响时间应小于赛宾混响时间"
    );
}

#[test]
fn test_out_of_bounds_source_and_listener_rejected() {
    let room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(4.0, 5.0, 3.0),
        0.2,
        48_000,
    );
    let solver = ImageSourceSolverConfig::default();

    let source_out = build_early_reflection_tap_table(
        &room,
        Vec3Meters::new(4.2, 2.5, 1.5),
        Vec3Meters::new(2.0, 2.5, 1.5),
        solver,
    );
    match source_out {
        Err(ImageSourceSpecError::PositionOutOfRoomBounds { role, .. }) => {
            assert_eq!(role, "声源", "越界声源错误角色标识必须为声源");
        }
        _ => {
            assert!(false, "越界声源坐标必须返回超出房间范围错误");
            return;
        }
    }

    let listener_too_close = build_early_reflection_tap_table(
        &room,
        Vec3Meters::new(2.0, 2.5, 1.5),
        Vec3Meters::new(0.01, 2.5, 1.5),
        solver,
    );
    match listener_too_close {
        Err(err @ ImageSourceSpecError::PositionOutOfRoomBounds { role, .. }) => {
            assert_eq!(role, "听者", "紧贴墙面越界的听者角色标识必须为听者");
            assert!(
                err.to_string().contains("听者坐标"),
                "错误诊断文本必须使用中文描述听者越界"
            );
        }
        _ => {
            assert!(false, "违反墙面安全边距的听者坐标必须被拦截");
            return;
        }
    }

    let nan_source = build_early_reflection_tap_table(
        &room,
        Vec3Meters::new(f64::NAN, 2.0, 1.0),
        Vec3Meters::new(2.0, 2.0, 1.0),
        solver,
    );
    match nan_source {
        Err(ImageSourceSpecError::NonFiniteCoordinate { role }) => {
            assert_eq!(role, "声源", "非有限坐标错误应准确标记为声源");
        }
        _ => {
            assert!(false, "包含非有限数值的声源坐标必须被拦截");
        }
    }
}

#[test]
fn test_invalid_room_and_solver_configs_rejected() {
    let mut bad_room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(0.0, 5.0, 3.0),
        0.2,
        48_000,
    );
    let source = Vec3Meters::new(1.0, 2.0, 1.0);
    let listener = Vec3Meters::new(2.0, 2.0, 1.0);
    let solver = ImageSourceSolverConfig::default();

    assert!(
        matches!(
            build_early_reflection_tap_table(&bad_room, source, listener, solver),
            Err(ImageSourceSpecError::InvalidRoomDimensions { .. })
        ),
        "零宽度房间尺寸必须返回房间尺寸非法错误"
    );

    bad_room.dimensions = RoomDimensionsMeters::new(5.0, 6.0, 3.0);
    bad_room.wall_absorptions.remove(&WallSurface::PosZ);
    assert!(
        matches!(
            build_early_reflection_tap_table(&bad_room, source, listener, solver),
            Err(ImageSourceSpecError::MissingWallAbsorption {
                wall: WallSurface::PosZ
            })
        ),
        "缺失顶面吸声配置必须返回缺少墙面吸声错误"
    );

    let mut bad_profile = WallAbsorptionProfile::uniform(0.2);
    bad_profile
        .band_coefficients
        .insert(FrequencyBand::Hz2000, 1.25);
    bad_room
        .wall_absorptions
        .insert(WallSurface::PosZ, bad_profile);
    assert!(
        matches!(
            build_early_reflection_tap_table(&bad_room, source, listener, solver),
            Err(ImageSourceSpecError::InvalidAbsorptionCoefficient {
                wall: WallSurface::PosZ,
                band: FrequencyBand::Hz2000,
                ..
            })
        ),
        "超出1.0的吸声系数必须返回吸声系数非法错误"
    );

    let valid_room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(5.0, 6.0, 3.0),
        0.25,
        48_000,
    );
    let mut bad_order_solver = solver;
    bad_order_solver.max_order = 4;
    assert!(
        matches!(
            build_early_reflection_tap_table(&valid_room, source, listener, bad_order_solver),
            Err(ImageSourceSpecError::InvalidMaxOrder { max_order: 4 })
        ),
        "超过3阶的镜像反射阶数必须被拦截"
    );

    let mut zero_budget_solver = solver;
    zero_budget_solver.max_tap_count = 0;
    assert!(
        matches!(
            build_early_reflection_tap_table(&valid_room, source, listener, zero_budget_solver),
            Err(ImageSourceSpecError::InvalidTapBudget { max_tap_count: 0 })
        ),
        "零抽头预算配置必须被拦截"
    );
}

#[test]
fn test_higher_order_expansion_counts_and_truncation_budget() {
    assert_eq!(
        expand_image_indices(1, true).len(),
        7,
        "1阶展开含直达声应为7个格点"
    );
    assert_eq!(
        expand_image_indices(2, true).len(),
        25,
        "2阶展开含直达声应为25个格点"
    );
    assert_eq!(
        expand_image_indices(3, true).len(),
        63,
        "3阶展开含直达声应为63个格点"
    );
    assert_eq!(
        expand_image_indices(3, false).len(),
        62,
        "3阶展开不含直达声应为62个反射格点"
    );

    let room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(7.0, 9.0, 3.5),
        0.15,
        48_000,
    );
    let source = Vec3Meters::new(2.2, 3.1, 1.5);
    let listener = Vec3Meters::new(4.8, 5.4, 1.6);
    let budgeted_solver = ImageSourceSolverConfig {
        max_order: 3,
        include_direct_sound: true,
        max_tap_count: 16,
        max_toa_ms: 400.0,
        min_gain_linear: 0.0,
        wall_clearance_m: 0.05,
    };

    let Ok(table) = build_early_reflection_tap_table(&room, source, listener, budgeted_solver)
    else {
        assert!(false, "3阶带截断预算的早期反射建模不应失败");
        return;
    };

    assert_eq!(table.total_candidates_evaluated, 63, "3阶总候选数必须为63");
    assert_eq!(table.taps.len(), 16, "抽头表长度必须严格受限于16条预算");
    assert_eq!(
        table.truncated_by_budget_count, 47,
        "超出预算截断的抽头数量应为47"
    );

    for pair in table.taps.windows(2) {
        assert!(
            pair[0].toa_ms <= pair[1].toa_ms,
            "截断保留的抽头必须按到达时间单调非递减排序"
        );
    }
}

#[test]
fn test_tap_table_deterministic_ordering_and_toa_gain_filtering() {
    let room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(6.0, 6.0, 6.0),
        0.2,
        44_100,
    );
    let center = Vec3Meters::new(3.0, 3.0, 3.0);
    let solver = ImageSourceSolverConfig {
        max_order: 2,
        include_direct_sound: true,
        max_tap_count: 64,
        max_toa_ms: 25.0,
        min_gain_linear: 0.05,
        wall_clearance_m: 0.05,
    };

    let Ok(first_run) = build_early_reflection_tap_table(&room, center, center, solver) else {
        assert!(false, "对称立方体房间建模不应失败");
        return;
    };
    let Ok(second_run) = build_early_reflection_tap_table(&room, center, center, solver) else {
        assert!(false, "重复调用对称立方体房间建模不应失败");
        return;
    };

    assert_eq!(
        first_run, second_run,
        "相同输入多次计算的抽头表必须完全确定一致"
    );
    assert!(
        first_run.filtered_by_toa_count > 0,
        "25毫秒到达时间上限应过滤掉部分高阶远距反射"
    );
    for tap in &first_run.taps {
        if tap.order > 0 {
            assert!(
                tap.toa_ms <= 25.0,
                "保留的反射抽头到达时间不得超过25毫秒上限"
            );
            assert!(
                tap.broadband_gain >= 0.05,
                "保留的反射抽头宽带增益不得低于最小增益阈值"
            );
        }
    }
}

#[test]
fn test_multiband_frequency_dependent_reflection_spectrum() {
    let mut band_map = BTreeMap::new();
    band_map.insert(FrequencyBand::Hz125, 0.08);
    band_map.insert(FrequencyBand::Hz250, 0.14);
    band_map.insert(FrequencyBand::Hz500, 0.24);
    band_map.insert(FrequencyBand::Hz1000, 0.40);
    band_map.insert(FrequencyBand::Hz2000, 0.62);
    band_map.insert(FrequencyBand::Hz4000, 0.80);

    let mut wall_absorptions = BTreeMap::new();
    for wall in WallSurface::all() {
        wall_absorptions.insert(wall, WallAbsorptionProfile::from_bands(band_map.clone()));
    }

    let room = RoomAcousticConfig {
        dimensions: RoomDimensionsMeters::new(6.0, 8.0, 3.0),
        wall_absorptions,
        speed_of_sound_mps: 343.0,
        sample_rate_hz: 48_000,
        reference_distance_m: 1.0,
    };
    let solver = ImageSourceSolverConfig {
        max_order: 2,
        include_direct_sound: false,
        max_tap_count: 64,
        max_toa_ms: 200.0,
        min_gain_linear: 0.0,
        wall_clearance_m: 0.05,
    };

    let Ok(table) = build_early_reflection_tap_table(
        &room,
        Vec3Meters::new(2.0, 2.5, 1.4),
        Vec3Meters::new(4.2, 5.5, 1.4),
        solver,
    ) else {
        assert!(false, "多频段差异吸声房间建模不应失败");
        return;
    };

    let low_energy = match table
        .summary
        .band_energy
        .get(&FrequencyBand::Hz125)
        .copied()
    {
        Some(value) => value,
        None => 0.0,
    };
    let high_energy = match table
        .summary
        .band_energy
        .get(&FrequencyBand::Hz4000)
        .copied()
    {
        Some(value) => value,
        None => 0.0,
    };
    assert!(
        low_energy > high_energy,
        "高频强吸声房间中125赫兹频段反射能量必须高于4000赫兹频段"
    );

    let low_rt60 = match table
        .summary
        .sabine_rt60_by_band_sec
        .get(&FrequencyBand::Hz125)
        .copied()
    {
        Some(value) => value,
        None => 0.0,
    };
    let high_rt60 = match table
        .summary
        .sabine_rt60_by_band_sec
        .get(&FrequencyBand::Hz4000)
        .copied()
    {
        Some(value) => value,
        None => 0.0,
    };
    assert!(
        low_rt60 > high_rt60,
        "高频强吸声房间中125赫兹频段混响时间必须长于4000赫兹频段"
    );
    assert_approx_eq(
        FrequencyBand::Hz4000.center_hz(),
        4000.0,
        1.0e-9,
        "4000赫兹频段中心频率",
    );
}

#[test]
fn test_direct_to_early_ratio_and_exclude_direct_sound_mode() {
    let room = RoomAcousticConfig::with_uniform_absorption(
        RoomDimensionsMeters::new(5.5, 7.5, 3.0),
        0.25,
        48_000,
    );
    let source = Vec3Meters::new(2.0, 2.5, 1.3);
    let listener = Vec3Meters::new(3.0, 3.5, 1.3);

    let with_direct_solver = ImageSourceSolverConfig {
        max_order: 2,
        include_direct_sound: true,
        max_tap_count: 64,
        max_toa_ms: 200.0,
        min_gain_linear: 0.0,
        wall_clearance_m: 0.05,
    };
    let without_direct_solver = ImageSourceSolverConfig {
        include_direct_sound: false,
        ..with_direct_solver
    };

    let Ok(with_direct) =
        build_early_reflection_tap_table(&room, source, listener, with_direct_solver)
    else {
        assert!(false, "包含直达声的早期反射建模不应失败");
        return;
    };
    let Ok(without_direct) =
        build_early_reflection_tap_table(&room, source, listener, without_direct_solver)
    else {
        assert!(false, "排除直达声的早期反射建模不应失败");
        return;
    };

    assert!(
        with_direct.summary.direct_energy > 0.0,
        "包含直达声模式下直达声能量必须大于零"
    );
    assert!(
        with_direct.summary.direct_to_early_ratio_db.is_some(),
        "包含直达声且存在早期反射时必须产出直达反射能量比"
    );
    assert_approx_eq(
        without_direct.summary.direct_energy,
        0.0,
        1.0e-12,
        "排除直达声模式下直达声能量",
    );
    assert!(
        without_direct.summary.direct_to_early_ratio_db.is_none(),
        "排除直达声模式下不应产出直达反射能量比"
    );
    assert_approx_eq(
        with_direct.summary.early_reflection_energy,
        without_direct.summary.early_reflection_energy,
        1.0e-12,
        "是否包含直达声不应改变早期反射能量统计",
    );
    assert_eq!(
        with_direct.summary.order_tap_counts.get(&0).copied(),
        Some(1),
        "包含直达声模式下0阶抽头计数应为1"
    );
    assert_eq!(
        without_direct.summary.order_tap_counts.get(&0).copied(),
        None,
        "排除直达声模式下不应存在0阶抽头计数"
    );
}
