use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) -> TestResult {
    if (actual - expected).abs() <= tol {
        Ok(())
    } else {
        Err(
            format!("{label} 不匹配：实际={actual:.8}，期望={expected:.8}，允许误差={tol:.8}")
                .into(),
        )
    }
}

fn assert_true(cond: bool, msg: &str) -> TestResult {
    if cond {
        Ok(())
    } else {
        Err(msg.to_string().into())
    }
}

fn check_zh_error<T>(res: ShoeboxResult<T>, label: &str) -> TestResult {
    match res {
        Ok(_) => Err(format!("{label} 应当返回错误，但实际成功").into()),
        Err(err) => {
            let text = err.to_string();
            assert_true(
                !text.is_empty() && text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                &format!("{label} 错误信息必须包含简体中文：{text}"),
            )
        }
    }
}

#[test]
fn test_room_validation_and_geometry() -> TestResult {
    let room = ShoeboxRoom::new(5.0, 7.5, 3.2)?;
    assert_close(room.volume_m3(), 120.0, 1.0e-9, "房间体积")?;
    assert_close(room.surface_area_m2(), 155.0, 1.0e-9, "房间表面积")?;
    assert_close(room.wall_area_m2(RoomWall::NegX), 24.0, 1.0e-9, "左墙面积")?;
    assert_close(room.wall_area_m2(RoomWall::NegY), 16.0, 1.0e-9, "后墙面积")?;
    assert_close(room.wall_area_m2(RoomWall::NegZ), 37.5, 1.0e-9, "地面面积")?;
    assert_close(
        room.mean_free_path_m(),
        4.0 * 120.0 / 155.0,
        1.0e-9,
        "平均自由程",
    )?;
    let center = room.center();
    assert_true(
        center.almost_eq(Vec3::new(2.5, 3.75, 1.6), 1.0e-9),
        "房间中心坐标应正确",
    )?;
    assert_true(room.is_acoustic_ratio_balanced(), "5x7.5x3.2 比例应均衡")?;
    check_zh_error(ShoeboxRoom::new(0.1, 4.0, 3.0), "过窄宽度")?;
    check_zh_error(ShoeboxRoom::new(4.0, f64::NAN, 3.0), "NaN 深度")?;
    check_zh_error(ShoeboxRoom::new(4.0, 5.0, 250.0), "超高高度")?;
    check_zh_error(
        room.validate_position(Vec3::new(0.0, 2.0, 1.5), "声源"),
        "贴墙声源",
    )?;
    check_zh_error(
        room.validate_position(Vec3::new(2.0, 7.5, 1.5), "听者"),
        "越界听者",
    )?;
    Ok(())
}

#[test]
fn test_axial_modes_and_schroeder() -> TestResult {
    let room = ShoeboxRoom::new(5.0, 6.0, 3.0)?;
    let f100 = room.axial_mode_hz(1, 0, 0, 343.0)?;
    let f010 = room.axial_mode_hz(0, 1, 0, 343.0)?;
    let f001 = room.axial_mode_hz(0, 0, 1, 343.0)?;
    assert_close(f100, 34.3, 1.0e-6, "一阶 X 轴简正频率")?;
    assert_close(f010, 343.0 / 12.0, 1.0e-6, "一阶 Y 轴简正频率")?;
    assert_close(f001, 343.0 / 6.0, 1.0e-6, "一阶 Z 轴简正频率")?;
    let fc = room.schroeder_cutoff_hz(0.5);
    assert_true(fc > 100.0 && fc < 250.0, "施罗德截止频率应在合理范围")?;
    check_zh_error(room.axial_mode_hz(1, 0, 0, 50.0), "非法声速")?;
    Ok(())
}

#[test]
fn test_vec3_and_orientation_math() -> TestResult {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(4.0, -5.0, 6.0);
    assert_close(a.dot(b), 12.0, 1.0e-9, "点积")?;
    let c = Vec3::new(1.0, 0.0, 0.0).cross(Vec3::new(0.0, 1.0, 0.0));
    assert_true(
        c.almost_eq(Vec3::new(0.0, 0.0, 1.0), 1.0e-9),
        "叉积应为 Z 正向",
    )?;
    let ori = ListenerOrientation::default_pos_y();
    let front = compute_spherical_angle(
        Vec3::new(2.0, 2.0, 1.5),
        Vec3::new(2.0, 4.0, 1.5),
        &ori,
        AzimuthConvention::ClockwiseFromFront,
    )?;
    assert_close(front.azimuth_deg, 0.0, 1.0e-6, "正前方方位角")?;
    assert_close(front.elevation_deg, 0.0, 1.0e-6, "正前方仰角")?;
    let right = compute_spherical_angle(
        Vec3::new(2.0, 2.0, 1.5),
        Vec3::new(4.0, 2.0, 1.5),
        &ori,
        AzimuthConvention::ClockwiseFromFront,
    )?;
    assert_close(right.azimuth_deg, 90.0, 1.0e-6, "正右方顺时针方位角")?;
    let right_ccw = compute_spherical_angle(
        Vec3::new(2.0, 2.0, 1.5),
        Vec3::new(4.0, 2.0, 1.5),
        &ori,
        AzimuthConvention::CounterClockwiseFromFront,
    )?;
    assert_close(right_ccw.azimuth_deg, -90.0, 1.0e-6, "正右方逆时针方位角")?;
    let above = compute_spherical_angle(
        Vec3::new(2.0, 2.0, 1.0),
        Vec3::new(2.0, 2.0, 3.0),
        &ori,
        AzimuthConvention::ClockwiseFromFront,
    )?;
    assert_close(above.elevation_deg, 90.0, 1.0e-6, "正上方仰角")?;
    let sep = angular_separation_deg(front, right);
    assert_close(sep, 90.0, 1.0e-6, "正前与正右夹角")?;
    check_zh_error(
        ListenerOrientation::new(Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 1.0)),
        "共线朝向向量",
    )?;
    Ok(())
}

#[test]
fn test_allen_berkley_index_and_bounces() -> TestResult {
    let direct = ImageSourceIndex::direct();
    assert_true(direct.is_direct(), "零索引应为直达声")?;
    assert_true(direct.total_order() == 0, "直达声阶数应为 0")?;

    let room = ShoeboxRoom::new(6.0, 8.0, 4.0)?;
    let src = Vec3::new(1.5, 2.0, 1.2);

    let neg_x = ImageSourceIndex {
        m: 0,
        n: 0,
        l: 0,
        p: 1,
        q: 0,
        r: 0,
    };
    let b_nx = neg_x.wall_bounces();
    assert_true(b_nx.neg_x == 1 && b_nx.total_order() == 1, "NegX 一阶反射")?;
    assert_true(
        neg_x
            .virtual_position(&room, src)
            .almost_eq(Vec3::new(-1.5, 2.0, 1.2), 1.0e-9),
        "NegX 镜像坐标",
    )?;

    let pos_x = ImageSourceIndex {
        m: 1,
        n: 0,
        l: 0,
        p: 1,
        q: 0,
        r: 0,
    };
    let b_px = pos_x.wall_bounces();
    assert_true(b_px.pos_x == 1 && b_px.total_order() == 1, "PosX 一阶反射")?;
    assert_true(
        pos_x
            .virtual_position(&room, src)
            .almost_eq(Vec3::new(10.5, 2.0, 1.2), 1.0e-9),
        "PosX 镜像坐标",
    )?;

    let order3_px = ImageSourceIndex {
        m: 2,
        n: 0,
        l: 0,
        p: 1,
        q: 0,
        r: 0,
    };
    let b_3px = order3_px.wall_bounces();
    assert_true(
        b_3px.pos_x == 2 && b_3px.neg_x == 1 && b_3px.total_order() == 3,
        "PosX 三阶轴向反射计数",
    )?;

    let order2_even = ImageSourceIndex {
        m: 1,
        n: 0,
        l: 0,
        p: 0,
        q: 0,
        r: 0,
    };
    let b_2e = order2_even.wall_bounces();
    assert_true(
        b_2e.pos_x == 1 && b_2e.neg_x == 1 && b_2e.total_order() == 2,
        "X 轴二阶对称反射计数",
    )?;

    assert_true(
        estimate_image_source_count_for_order(0) == 1,
        "0 阶虚声源总数应为 1",
    )?;
    assert_true(
        estimate_image_source_count_for_order(1) == 7,
        "0-1 阶虚声源总数应为 7",
    )?;
    assert_true(
        estimate_image_source_count_for_order(2) == 25,
        "0-2 阶虚声源总数应为 25",
    )?;
    Ok(())
}

#[test]
fn test_air_environment_and_wall_absorption() -> TestResult {
    let air = AirEnvironment::standard_studio();
    let speed = air.speed_of_sound_mps();
    assert_true(speed > 340.0 && speed < 346.0, "20℃ 标准声速应在 340-346")?;
    let gain_near_low = air.attenuation_gain(2.0, 250.0);
    let gain_far_high = air.attenuation_gain(40.0, 8000.0);
    assert_true(
        gain_far_high < gain_near_low,
        "远距离高频空气衰减应强于近距离低频",
    )?;
    check_zh_error(AirEnvironment::new(100.0, 50.0, 101.3), "过高温度")?;
    check_zh_error(AirEnvironment::new(20.0, 120.0, 101.3), "过高湿度")?;
    check_zh_error(AirEnvironment::new(20.0, 50.0, 150.0), "过高气压")?;

    let foam = WallSurfaceProfile::from_preset(RoomWall::NegX, WallMaterialPreset::AcousticFoam);
    foam.validate()?;
    let a_low = foam.alpha_at_hz(125.0);
    let a_mid = foam.alpha_at_hz(707.1);
    let a_high = foam.alpha_at_hz(4000.0);
    assert_true(
        a_low < a_mid && a_mid < a_high,
        "吸音棉吸声系数应随频率单调上升",
    )?;
    check_zh_error(WallAbsorptionBand::new(1000.0, 1.5), "吸声系数超过 1")?;
    check_zh_error(WallAbsorptionBand::new(10.0, 0.2), "频率过低")?;
    check_zh_error(
        WallSurfaceProfile::new(RoomWall::NegX, "空", Vec::new(), 0.1),
        "空频段",
    )?;
    check_zh_error(
        WallSurfaceProfile::new(
            RoomWall::NegX,
            "重复",
            vec![
                WallAbsorptionBand::new(500.0, 0.2)?,
                WallAbsorptionBand::new(500.0, 0.3)?,
            ],
            0.1,
        ),
        "重复频段",
    )?;
    Ok(())
}

#[test]
fn test_room_acoustic_profile_rt60_formulas() -> TestResult {
    let room = ShoeboxRoom::new(6.0, 8.0, 3.5)?;
    let live = RoomAcousticProfile::concert_hall_shoebox();
    let dead = RoomAcousticProfile::uniform_preset(WallMaterialPreset::AcousticFoam);
    let rt_live = live.sabine_rt60_s(&room, 3)?;
    let rt_dead = dead.sabine_rt60_s(&room, 3)?;
    assert_true(rt_live > rt_dead, "音乐厅混响时间应大于全吸音棉房间")?;
    let eyring_dead = dead.eyring_rt60_s(&room, 3)?;
    assert_true(
        eyring_dead < rt_dead,
        "强吸声房间 Eyring 混响时间应小于 Sabine 估计",
    )?;
    let ms_rt = dead.millington_settle_rt60_s(&room, 3)?;
    assert_true(ms_rt > 0.0 && ms_rt < rt_dead, "Millington-Settle 应合理")?;
    let dc_live = live.critical_distance_m(&room, 3)?;
    let dc_dead = dead.critical_distance_m(&room, 3)?;
    assert_true(dc_dead > dc_live, "强吸声房间的临界距离应更远")?;
    Ok(())
}

#[test]
fn test_first_order_trace_exact_count_and_delays() -> TestResult {
    let room = ShoeboxRoom::new(6.0, 8.0, 4.0)?;
    let profile = RoomAcousticProfile::uniform_preset(WallMaterialPreset::Concrete);
    let source = Vec3::new(3.0, 4.0, 2.0);
    let listener = Vec3::new(3.0, 2.0, 2.0);
    let ori = ListenerOrientation::default_pos_y();
    let report = ShoeboxTracer::trace_first_order(&room, &profile, source, listener, &ori, true)?;
    assert_true(report.tap_count() == 7, "0-1 阶应精确包含 7 条路径")?;
    assert_true(report.direct_tap().is_some(), "应包含直达声抽头")?;
    assert_true(
        report.first_order_taps().len() == 6,
        "应包含 6 条一阶墙面反射",
    )?;
    assert_close(report.direct_distance_m, 2.0, 1.0e-9, "直达距离")?;
    let expected_delay = delay_ms_from_distance(2.0, report.speed_of_sound_mps)?;
    assert_close(report.direct_delay_ms, expected_delay, 1.0e-6, "直达延迟")?;
    let itdg = report.itdg_ms.ok_or_else(|| "必须计算 ITDG".to_string())?;
    assert_true(itdg > 0.0, "ITDG 必须大于零")?;
    Ok(())
}

#[test]
fn test_multi_order_trace_and_attenuation_monotonicity() -> TestResult {
    let (room, profile, source, listener) = ShoeboxPreset::MediumStudio.build();
    let ori = ListenerOrientation::default_pos_y();
    let mut cfg = ImageSourceConfig::default_studio();
    cfg.max_order = 3;
    cfg.max_delay_ms = 120.0;
    cfg.min_gain_db = -80.0;
    let report = ShoeboxTracer::trace(&room, &profile, source, listener, &ori, &cfg)?;
    assert_true(report.tap_count() > 20, "3 阶追踪应产生足够多反射抽头")?;
    assert_true(!report.decay_bins.is_empty(), "能量衰减分箱不应为空")?;
    assert_true(
        report.lateral_energy_fraction >= 0.0 && report.lateral_energy_fraction <= 1.0,
        "侧向能量比应位于 [0, 1]",
    )?;
    let mut prev_delay = -1.0;
    for tap in &report.taps {
        assert_true(tap.delay_ms >= prev_delay, "抽头延迟必须非递减排序")?;
        assert_true(
            tap.total_band_gains.len() == report.band_centers_hz.len(),
            "每个抽头的频段增益数必须与中心频率数一致",
        )?;
        prev_delay = tap.delay_ms;
    }
    let summary = report.to_spec_summary_map();
    assert_true(
        summary.contains_key("tap_count") && summary.contains_key("itdg_ms"),
        "汇总映射应包含核心字段",
    )?;
    Ok(())
}

#[test]
fn test_pruning_all_policies_and_invariants() -> TestResult {
    let (room, profile, source, listener) = ShoeboxPreset::ScoringStage.build();
    let ori = ListenerOrientation::default_pos_y();
    let mut cfg = ImageSourceConfig::default_studio();
    cfg.max_order = 4;
    cfg.max_delay_ms = 220.0;
    cfg.min_gain_db = -80.0;
    let report = ShoeboxTracer::trace(&room, &profile, source, listener, &ori, &cfg)?;
    assert_true(report.tap_count() > 40, "配乐厅 4 阶应有超过 40 条抽头")?;

    let policies = [
        PruningPolicy::StrongestEnergy,
        PruningPolicy::EarliestDelay,
        PruningPolicy::OrderBalanced,
        PruningPolicy::PerOctantSpatial,
        PruningPolicy::HybridPerceptual,
    ];

    for policy in policies {
        let budget = TapBudget {
            max_taps: 18,
            preserve_direct_path: true,
            preserve_first_order: true,
            min_delay_spacing_ms: 0.25,
            max_delay_ms: Some(180.0),
            min_gain_db: Some(-65.0),
            policy,
            perceptual_early_bonus_ms: 25.0,
        };
        let pruned = report.prune(&budget)?;
        assert_true(
            pruned.pruned_count <= budget.max_taps,
            "裁剪后抽头数不得超出预算",
        )?;
        assert_true(pruned.is_delay_monotonic(), "裁剪后延迟必须保持单调")?;
        assert_true(
            pruned.energy_preserved_ratio > 0.0 && pruned.energy_preserved_ratio <= 1.0,
            "保留能量比必须位于 (0, 1]",
        )?;
        assert_true(
            pruned.taps.iter().any(|t| t.is_direct()),
            "启用直达声保护时必须保留直达声",
        )?;
    }

    let mut bad_budget = TapBudget::default_realtime();
    bad_budget.max_taps = 0;
    check_zh_error(report.prune(&bad_budget), "零抽头预算")?;
    check_zh_error(
        prune_taps(&[], &TapBudget::default_realtime()),
        "空输入列表",
    )?;
    Ok(())
}

#[test]
fn test_window_trace_and_all_presets() -> TestResult {
    let ori = ListenerOrientation::default_pos_y();
    let mut cfg = ImageSourceConfig::default_studio();
    cfg.max_order = 2;
    cfg.max_delay_ms = 180.0;
    cfg.min_gain_db = -90.0;

    for preset in ShoeboxPreset::all() {
        let (room, profile, source, listener) = preset.build();
        room.validate()?;
        profile.validate()?;
        let report = ShoeboxTracer::trace(&room, &profile, source, listener, &ori, &cfg)?;
        assert_true(
            report.tap_count() >= 1,
            &format!("预设 {} 应至少返回直达声", preset.label_zh()),
        )?;
        assert_true(report.echo_density_per_ms(50.0) > 0.0, "回声密度应大于零")?;
    }

    let (room, profile, source, listener) = ShoeboxPreset::ControlRoomSmall.build();
    let windowed =
        ShoeboxTracer::trace_window(&room, &profile, source, listener, &ori, &cfg, 5.0, 40.0)?;
    for tap in &windowed {
        assert_true(
            tap.delay_ms >= 5.0 && tap.delay_ms <= 40.0,
            "窗口查询结果必须落在指定时间范围",
        )?;
    }
    check_zh_error(
        ShoeboxTracer::trace_window(&room, &profile, source, listener, &ori, &cfg, 50.0, 10.0),
        "倒置时间窗口",
    )?;
    Ok(())
}

#[test]
fn test_gain_and_delay_conversions() -> TestResult {
    assert_close(db_from_linear_gain(1.0), 0.0, 1.0e-9, "0dB")?;
    assert_close(db_from_linear_gain(0.5), -6.0205999, 1.0e-5, "-6dB")?;
    assert_close(linear_gain_from_db(-20.0)?, 0.1, 1.0e-9, "-20dB 线性值")?;
    let d = distance_from_delay_ms(10.0, 343.0)?;
    assert_close(d, 3.43, 1.0e-9, "10ms 对应距离")?;
    let s = samples_from_delay_ms(10.0, 48_000.0)?;
    assert_close(s, 480.0, 1.0e-9, "10ms 采样点数")?;
    check_zh_error(linear_gain_from_db(f64::INFINITY), "无穷大 dB")?;
    check_zh_error(samples_from_delay_ms(-1.0, 48_000.0), "负延迟")?;
    check_zh_error(samples_from_delay_ms(5.0, 1000.0), "过低采样率")?;
    Ok(())
}

#[test]
fn test_spatial_pan_and_ambisonic_helpers() -> TestResult {
    let room = ShoeboxRoom::new(6.0, 8.0, 4.0)?;
    let profile = RoomAcousticProfile::uniform_preset(WallMaterialPreset::Plaster);
    let source = Vec3::new(4.5, 4.0, 2.0);
    let listener = Vec3::new(2.5, 4.0, 2.0);
    let ori = ListenerOrientation::default_pos_y();
    let report = ShoeboxTracer::trace_first_order(&room, &profile, source, listener, &ori, true)?;
    let direct = report
        .direct_tap()
        .ok_or_else(|| "直达声必须存在".to_string())?;
    let (l_gain, r_gain) = direct.stereo_equal_power_gains();
    assert_close(
        l_gain * l_gain + r_gain * r_gain,
        1.0,
        1.0e-9,
        "等功率声像归一化",
    )?;
    assert_true(r_gain > l_gain, "右侧声源右声道增益应大于左声道")?;
    let foa = direct.foa_ambisonic_gains();
    assert_true(foa[0] > 0.7 && foa[2] < -0.9, "正右方 FOA Y 通道应接近 -1")?;
    Ok(())
}
