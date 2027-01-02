use super::*;

fn ensure(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

#[test]
fn test_constant_power_conservation_default_layout() -> Result<(), String> {
    let config = DivergenceConfig::default();
    let report = compute_divergence_pan_report(&config).map_err(|e| e.to_string())?;
    ensure(report.is_energy_conserved, "默认配置下必须保持能量守恒")?;
    ensure(
        (report.total_power - 1.0).abs() < 1e-9,
        "总功率应严格等于 1.0",
    )?;
    ensure(report.weights.len() == 7, "7.1 布局应包含 7 个声道权重")?;
    Ok(())
}

#[test]
fn test_constant_amplitude_pan_law() -> Result<(), String> {
    let config = DivergenceConfig {
        layout: SpatialLayoutKind::Surround5_1,
        pan_law: PanLawKind::ConstantAmplitude,
        azimuth_deg: -30.0,
        divergence: 0.3,
        ..DivergenceConfig::default()
    };
    let report = compute_divergence_pan_report(&config).map_err(|e| e.to_string())?;
    ensure(report.is_energy_conserved, "恒定振幅律下必须保持幅值守恒")?;
    ensure(
        (report.total_amplitude - 1.0).abs() < 1e-9,
        "总振幅应严格等于 1.0",
    )?;
    Ok(())
}

#[test]
fn test_compensated_center_3db_reduces_center_ratio() -> Result<(), String> {
    let base = DivergenceConfig {
        layout: SpatialLayoutKind::Surround5_1,
        azimuth_deg: 0.0,
        divergence: 0.1,
        ..DivergenceConfig::default()
    };
    let cp_report = compute_divergence_pan_report(&DivergenceConfig {
        pan_law: PanLawKind::ConstantPower,
        ..base.clone()
    })
    .map_err(|e| e.to_string())?;
    let c3_report = compute_divergence_pan_report(&DivergenceConfig {
        pan_law: PanLawKind::CompensatedCenter3Db,
        ..base
    })
    .map_err(|e| e.to_string())?;

    let cp_center = cp_report
        .weights
        .get(&ChannelRole::Center)
        .map(|w| w.power_share)
        .ok_or_else(|| "缺少中置声道权重".to_string())?;
    let c3_center = c3_report
        .weights
        .get(&ChannelRole::Center)
        .map(|w| w.power_share)
        .ok_or_else(|| "缺少补偿后的中置声道权重".to_string())?;

    ensure(c3_center < cp_center, "中置 -3dB 补偿后中置功率占比应降低")?;
    ensure(c3_report.is_energy_conserved, "补偿模式仍须保持总功率守恒")?;
    Ok(())
}

#[test]
fn test_divergence_sweep_increases_spatial_entropy() -> Result<(), String> {
    let base = DivergenceConfig {
        layout: SpatialLayoutKind::Bed7_1_4,
        azimuth_deg: 20.0,
        elevation_deg: 10.0,
        source_kind: DivergenceSourceKind::HybridObjectBed,
        ..DivergenceConfig::default()
    };
    let reports = compare_divergence_spread_sweep(&base, 5).map_err(|e| e.to_string())?;
    ensure(reports.len() == 5, "扫描步数应返回 5 份报告")?;

    let first_entropy = reports[0].spatial_entropy;
    let last_entropy = reports[4].spatial_entropy;
    ensure(
        last_entropy > first_entropy,
        "高发散度下的空间熵应高于点声源状态",
    )?;
    for report in &reports {
        ensure(report.is_energy_conserved, "扫描每一步均须保持能量守恒")?;
    }
    Ok(())
}

#[test]
fn test_blend_object_and_bed_reports() -> Result<(), String> {
    let obj_cfg = DivergenceConfig {
        layout: SpatialLayoutKind::Bed7_1_4,
        source_kind: DivergenceSourceKind::PointObject,
        azimuth_deg: -45.0,
        elevation_deg: 0.0,
        divergence: 0.0,
        ..DivergenceConfig::default()
    };
    let bed_cfg = DivergenceConfig {
        layout: SpatialLayoutKind::Bed7_1_4,
        source_kind: DivergenceSourceKind::DivergentBed,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        divergence: 1.0,
        ..DivergenceConfig::default()
    };
    let obj_report = compute_divergence_pan_report(&obj_cfg).map_err(|e| e.to_string())?;
    let bed_report = compute_divergence_pan_report(&bed_cfg).map_err(|e| e.to_string())?;
    let blended =
        blend_object_and_bed_reports(&obj_report, &bed_report, 0.5, PanLawKind::ConstantPower)
            .map_err(|e| e.to_string())?;

    ensure(blended.is_energy_conserved, "混合后结果必须保持能量守恒")?;
    ensure(
        blended.spatial_entropy >= obj_report.spatial_entropy,
        "混合声床后空间熵不应低于纯点对象",
    )?;
    ensure(
        blended.spatial_entropy <= bed_report.spatial_entropy + 1e-6,
        "混合后空间熵不应高于纯发散声床",
    )?;
    Ok(())
}

#[test]
fn test_validation_rejects_invalid_inputs() -> Result<(), String> {
    let bad_div = DivergenceConfig {
        divergence: 1.5,
        ..DivergenceConfig::default()
    };
    ensure(
        matches!(
            compute_divergence_pan_report(&bad_div),
            Err(DivergenceSpecError::InvalidDivergence(_))
        ),
        "超出范围的发散度应返回中文错误",
    )?;

    let bad_az = DivergenceConfig {
        azimuth_deg: 200.0,
        ..DivergenceConfig::default()
    };
    ensure(
        matches!(
            compute_divergence_pan_report(&bad_az),
            Err(DivergenceSpecError::InvalidAzimuth(_))
        ),
        "超出范围的方位角应返回中文错误",
    )?;

    let bad_custom = DivergenceConfig {
        layout: SpatialLayoutKind::Custom,
        custom_speakers: Vec::new(),
        ..DivergenceConfig::default()
    };
    ensure(
        matches!(
            compute_divergence_pan_report(&bad_custom),
            Err(DivergenceSpecError::EmptySpeakerLayout(_))
        ),
        "空自定义布局应返回中文错误",
    )?;

    let dup_speaker = SpeakerSpec {
        channel: ChannelRole::Left,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_height: false,
    };
    let dup_cfg = DivergenceConfig {
        layout: SpatialLayoutKind::Custom,
        custom_speakers: vec![dup_speaker.clone(), dup_speaker],
        ..DivergenceConfig::default()
    };
    ensure(
        matches!(
            compute_divergence_pan_report(&dup_cfg),
            Err(DivergenceSpecError::DuplicateChannel(_))
        ),
        "重复声道定义应返回中文错误",
    )?;

    let nan_cfg = DivergenceConfig {
        elevation_deg: f64::NAN,
        ..DivergenceConfig::default()
    };
    ensure(
        matches!(
            compute_divergence_pan_report(&nan_cfg),
            Err(DivergenceSpecError::NonFiniteValue(_))
        ),
        "NaN 仰角应返回非有限值错误",
    )?;

    ensure(
        matches!(
            compare_divergence_spread_sweep(&DivergenceConfig::default(), 1),
            Err(DivergenceSpecError::InvalidSweepSteps(_))
        ),
        "扫描步数小于 2 应返回错误",
    )?;

    let report =
        compute_divergence_pan_report(&DivergenceConfig::default()).map_err(|e| e.to_string())?;
    ensure(
        matches!(
            blend_object_and_bed_reports(&report, &report, -0.1, PanLawKind::ConstantPower),
            Err(DivergenceSpecError::InvalidBlendRatio(_))
        ),
        "非法混合比例应返回错误",
    )?;
    Ok(())
}

#[test]
fn test_azimuth_wrapping_and_angular_distance() -> Result<(), String> {
    let wrapped = normalize_azimuth_deg(210.0);
    ensure((wrapped + 150.0).abs() < 1e-9, "210 度应归一化为 -150 度")?;
    let dist_same = angular_distance_deg(30.0, 15.0, 30.0, 15.0);
    ensure(dist_same < 1e-9, "相同方向角距离应为 0")?;
    let dist_opp = angular_distance_deg(0.0, 0.0, 180.0, 0.0);
    ensure((dist_opp - 180.0).abs() < 1e-9, "反向角距离应为 180 度")?;
    Ok(())
}
