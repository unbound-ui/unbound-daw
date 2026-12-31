use super::{
    ConveyedFluidKind, MAX_PIPE_SEGMENTS, MAX_PIPE_SENSORS, PIPE_NETWORK_EXTRA_KEY,
    PIPE_NETWORK_SCHEMA_VERSION, PipeConstraintMode, PipeMaterialKind, PipeNetworkModelError,
    PipeSegmentSpec, PipeSensorNode, PipelineAcousticNetworkModel, compute_dispersed_wave_speed,
    constraint_psi_factor, fnv1a_64, solve_dual_sensor_leak_position,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_segment(
    segment_id: u16,
    label_zh: &str,
    material: PipeMaterialKind,
    length_m: f64,
    elastic_modulus_pa: f64,
) -> PipeSegmentSpec {
    PipeSegmentSpec {
        segment_id,
        label_zh: String::from(label_zh),
        material,
        fluid: ConveyedFluidKind::PotableWater,
        constraint: PipeConstraintMode::BuriedAnchored,
        length_m,
        inner_diameter_m: 0.4,
        wall_thickness_m: 0.012,
        elastic_modulus_pa,
        fluid_bulk_modulus_pa: 2.15e9,
        fluid_free_wave_speed_m_s: 1480.0,
        operating_pressure_mpa: 0.45,
        fluid_temp_c: 20.0,
        attenuation_db_per_100m: 3.2,
    }
}

fn sample_sensor(sensor_id: u16, label_zh: &str, chainage_m: f64) -> PipeSensorNode {
    PipeSensorNode {
        sensor_id,
        station_label_zh: String::from(label_zh),
        chainage_m,
        sample_rate_hz: 16_000,
        clock_offset_us: 0.0,
        enabled: true,
    }
}

#[test]
fn korteweg_dispersion_steel_vs_hdpe() -> Result<(), PipeNetworkModelError> {
    let steel = sample_segment(
        1,
        "碳钢输水干管",
        PipeMaterialKind::CarbonSteel,
        200.0,
        2.06e11,
    );
    let ductile = sample_segment(
        2,
        "球墨铸铁干管",
        PipeMaterialKind::DuctileIron,
        200.0,
        1.7e11,
    );
    let hdpe = sample_segment(
        3,
        "高密度聚乙烯管",
        PipeMaterialKind::HdpePolymer,
        200.0,
        1.0e9,
    );

    let res_steel = compute_dispersed_wave_speed(&steel)?;
    let res_ductile = compute_dispersed_wave_speed(&ductile)?;
    let res_hdpe = compute_dispersed_wave_speed(&hdpe)?;

    assert!(res_hdpe.effective_wave_speed_m_s < res_ductile.effective_wave_speed_m_s);
    assert!(res_ductile.effective_wave_speed_m_s < res_steel.effective_wave_speed_m_s);

    let psi = constraint_psi_factor(PipeConstraintMode::BuriedAnchored);
    assert!((psi - 0.91).abs() <= 1e-12);
    let expected_compliance_hdpe = (2.15e9 * 0.4 * psi) / (1.0e9 * 0.012);
    let expected_speed_hdpe = 1480.0 / (1.0 + expected_compliance_hdpe).sqrt();
    assert!((res_hdpe.shell_compliance_factor - expected_compliance_hdpe).abs() <= 1e-12);
    assert!((res_hdpe.effective_wave_speed_m_s - expected_speed_hdpe).abs() <= 1e-9);
    assert!((res_hdpe.segment_travel_time_s - (200.0 / expected_speed_hdpe)).abs() <= 1e-12);

    let mut warm_steel = steel.clone();
    warm_steel.fluid_temp_c = 40.0;
    let res_warm = compute_dispersed_wave_speed(&warm_steel)?;
    let expected_c0_warm = 1480.0 * (1.0 + 0.0015 * 20.0);
    assert!((res_warm.free_fluid_speed_m_s - expected_c0_warm).abs() <= 1e-9);
    Ok(())
}

#[test]
fn composite_span_tdoa_localization() -> Result<(), PipeNetworkModelError> {
    let seg_a = sample_segment(
        1,
        "球墨铸铁前段",
        PipeMaterialKind::DuctileIron,
        180.0,
        1.7e11,
    );
    let seg_b = sample_segment(2, "聚乙烯后段", PipeMaterialKind::HdpePolymer, 120.0, 1.0e9);
    let upstream = sample_sensor(1, "上游井口站", 100.0);
    let downstream = sample_sensor(2, "下游井口站", 400.0);

    let mid_sol = solve_dual_sensor_leak_position(
        &upstream,
        &downstream,
        &[seg_a.clone(), seg_b.clone()],
        0.0,
        0.0005,
    )?;
    assert!((mid_sol.span_length_m - 300.0).abs() <= 1e-12);
    assert!((mid_sol.leak_distance_from_upstream_m - 150.0).abs() <= 1e-9);
    assert!((mid_sol.leak_chainage_m - 250.0).abs() <= 1e-9);
    assert!(mid_sol.within_span);

    let disp_a = compute_dispersed_wave_speed(&seg_a)?;
    let disp_b = compute_dispersed_wave_speed(&seg_b)?;
    let total_time = disp_a.segment_travel_time_s + disp_b.segment_travel_time_s;
    let c_eff_span = 300.0 / total_time;
    let target_dist = 82.5;
    let tdoa_obs = (300.0 - 2.0 * target_dist) / c_eff_span;

    let asym_sol =
        solve_dual_sensor_leak_position(&upstream, &downstream, &[seg_a, seg_b], tdoa_obs, 0.001)?;
    assert!((asym_sol.leak_distance_from_upstream_m - target_dist).abs() <= 1e-6);
    assert!((asym_sol.leak_chainage_m - (100.0 + target_dist)).abs() <= 1e-6);
    assert!((asym_sol.uncertainty_half_width_m - 0.5 * c_eff_span * 0.001).abs() <= 1e-9);
    assert!(asym_sol.within_span);
    Ok(())
}

#[test]
fn clock_offset_and_out_of_span_clamp() -> Result<(), PipeNetworkModelError> {
    let seg = sample_segment(
        1,
        "主干球墨铸铁段",
        PipeMaterialKind::DuctileIron,
        320.0,
        1.7e11,
    );
    let mut upstream = sample_sensor(1, "上游测点", 0.0);
    let mut downstream = sample_sensor(2, "下游测点", 320.0);
    upstream.clock_offset_us = 100.0;
    downstream.clock_offset_us = 600.0;

    let sol_offset =
        solve_dual_sensor_leak_position(&upstream, &downstream, &[seg.clone()], 0.0005, 0.0)?;
    assert!(sol_offset.measured_tdoa_s.abs() <= 1e-12);
    assert!((sol_offset.leak_distance_from_upstream_m - 160.0).abs() <= 1e-9);
    assert!(sol_offset.within_span);

    let sol_past_upstream =
        solve_dual_sensor_leak_position(&upstream, &downstream, &[seg.clone()], 1.0, 0.0)?;
    assert!(!sol_past_upstream.within_span);
    assert!(sol_past_upstream.leak_distance_from_upstream_m.abs() <= 1e-12);

    let sol_past_downstream =
        solve_dual_sensor_leak_position(&upstream, &downstream, &[seg], -1.0, 0.0)?;
    assert!(!sol_past_downstream.within_span);
    assert!((sol_past_downstream.leak_distance_from_upstream_m - 320.0).abs() <= 1e-12);
    Ok(())
}

#[test]
fn invalid_segment_and_sensor_errors() {
    let mut bad_seg = sample_segment(1, "异常管段", PipeMaterialKind::CarbonSteel, 0.0, 2.0e11);
    assert_eq!(
        compute_dispersed_wave_speed(&bad_seg),
        Err(PipeNetworkModelError::InvalidSegmentParameter)
    );
    bad_seg.length_m = 100.0;
    bad_seg.fluid_temp_c = 220.0;
    assert_eq!(
        compute_dispersed_wave_speed(&bad_seg),
        Err(PipeNetworkModelError::InvalidSegmentParameter)
    );

    let upstream = sample_sensor(1, "上游", 0.0);
    let downstream = sample_sensor(2, "下游", 100.0);
    assert_eq!(
        solve_dual_sensor_leak_position(&upstream, &downstream, &[], 0.0, 0.0),
        Err(PipeNetworkModelError::InvalidLocalizationSpan)
    );
    let good_seg = sample_segment(1, "正常管段", PipeMaterialKind::CarbonSteel, 100.0, 2.0e11);
    assert_eq!(
        solve_dual_sensor_leak_position(&upstream, &downstream, &[good_seg], f64::NAN, 0.0),
        Err(PipeNetworkModelError::InvalidTdoaObservation)
    );

    let mut model = PipelineAcousticNetworkModel::default_municipal_trunk_line();
    model.corridor_code = String::from("   ");
    assert_eq!(
        model.validate(),
        Err(PipeNetworkModelError::EmptyCorridorCode)
    );

    let mut model_cap = PipelineAcousticNetworkModel::default_municipal_trunk_line();
    for idx in 1..=(MAX_PIPE_SEGMENTS as u16 + 1) {
        model_cap.segments.insert(
            idx,
            sample_segment(idx, "扩展管段", PipeMaterialKind::CarbonSteel, 10.0, 2.0e11),
        );
    }
    assert_eq!(
        model_cap.validate(),
        Err(PipeNetworkModelError::SegmentCapacityExceeded)
    );

    let mut model_sensor_cap = PipelineAcousticNetworkModel::default_municipal_trunk_line();
    for idx in 1..=(MAX_PIPE_SENSORS as u16 + 1) {
        model_sensor_cap
            .sensors
            .insert(idx, sample_sensor(idx, "扩展测点", f64::from(idx)));
    }
    assert_eq!(
        model_sensor_cap.validate(),
        Err(PipeNetworkModelError::SensorCapacityExceeded)
    );

    let mut model_bad_sensor = PipelineAcousticNetworkModel::default_municipal_trunk_line();
    if let Some(sensor) = model_bad_sensor.sensors.get_mut(&1) {
        sensor.sample_rate_hz = 1000;
    }
    assert_eq!(
        model_bad_sensor.validate(),
        Err(PipeNetworkModelError::InvalidSensorNode)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), PipeNetworkModelError> {
    assert_eq!(PIPE_NETWORK_EXTRA_KEY, "pipeline_acoustic_network_model_v1");
    assert_eq!(PIPE_NETWORK_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = PipelineAcousticNetworkModel::default_municipal_trunk_line();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let json = model.to_extra_field_json()?;
    let mut extra_fields: BTreeMap<String, String> = BTreeMap::new();
    extra_fields.insert(String::from(PIPE_NETWORK_EXTRA_KEY), json.clone());
    let stored = extra_fields
        .get(PIPE_NETWORK_EXTRA_KEY)
        .ok_or_else(|| PipeNetworkModelError::CodecFailed(String::from("缺少键")))?;
    let loaded = PipelineAcousticNetworkModel::from_extra_field_json(stored)?;
    assert_eq!(loaded, model);

    let tampered = json.replace("320.0", "321.0");
    assert_ne!(tampered, json);
    let err = PipelineAcousticNetworkModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(PipeNetworkModelError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("pipeline_acoustic_network_model");
    let entries = fs::read_dir(&dir).map_err(|err| format!("读取目录失败：{err}"))?;

    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut file_count = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| format!("遍历目录项失败：{err}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path).map_err(|err| format!("读取源文件失败：{err}"))?;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "文件 {:?} 命中禁用标记",
                path.file_name()
            );
        }
        for word in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            assert_ne!(
                word,
                reserved_kw,
                "文件 {:?} 命中保留关键字",
                path.file_name()
            );
        }
    }
    assert!(file_count >= 6);
    Ok(())
}
