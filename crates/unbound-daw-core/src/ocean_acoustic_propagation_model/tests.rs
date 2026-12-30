use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_observation(
    id: &str,
    name: &str,
    range_m: f64,
    source_level_db: f64,
    rest_freq_hz: f64,
    observed_freq_hz: f64,
) -> SonarTargetObservation {
    SonarTargetObservation {
        target_id: id.to_string(),
        target_name: name.to_string(),
        bearing_deg: 42.5,
        range_m,
        source_level_db,
        noise_level_db: 60.0,
        array_di_db: 12.0,
        detection_threshold_db: 10.0,
        rest_freq_hz,
        observed_freq_hz,
    }
}

fn contains_identifier_token(source: &str, keyword: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = source[start..].find(keyword) {
        let abs_start = start + pos;
        let abs_end = abs_start + keyword.len();
        let prev_is_ident = source[..abs_start]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let next_is_ident = source[abs_end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !prev_is_ident && !next_is_ident {
            return true;
        }
        start = abs_end;
    }
    false
}

#[test]
fn mackenzie_reference_speed() -> Result<(), OceanPropagationError> {
    let speed = mackenzie_sound_speed_m_s(15.0, 35.0, 0.0)?;
    let expected = 1506.69;
    assert!((speed - expected).abs() <= 0.05);

    assert_eq!(
        mackenzie_sound_speed_m_s(-1.0, 35.0, 0.0),
        Err(OceanPropagationError::EnvironmentOutOfRange)
    );
    assert_eq!(
        mackenzie_sound_speed_m_s(15.0, 10.0, 0.0),
        Err(OceanPropagationError::EnvironmentOutOfRange)
    );
    assert_eq!(
        mackenzie_sound_speed_m_s(15.0, 35.0, 9000.0),
        Err(OceanPropagationError::EnvironmentOutOfRange)
    );
    assert_eq!(
        mackenzie_sound_speed_m_s(f64::NAN, 35.0, 0.0),
        Err(OceanPropagationError::EnvironmentOutOfRange)
    );
    Ok(())
}

#[test]
fn thorp_absorption_monotonicity() -> Result<(), OceanPropagationError> {
    let freqs_khz = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0];
    let mut prev = 0.0_f64;
    for freq in freqs_khz {
        let alpha = thorp_absorption_db_per_km(freq)?;
        assert!(alpha.is_finite());
        assert!(alpha > prev);
        prev = alpha;
    }
    assert_eq!(
        thorp_absorption_db_per_km(0.0),
        Err(OceanPropagationError::InvalidAcousticParameter)
    );
    assert_eq!(
        thorp_absorption_db_per_km(-1.5),
        Err(OceanPropagationError::InvalidAcousticParameter)
    );
    assert_eq!(
        thorp_absorption_db_per_km(f64::INFINITY),
        Err(OceanPropagationError::InvalidAcousticParameter)
    );
    Ok(())
}

#[test]
fn passive_sonar_equation_excess() -> Result<(), OceanPropagationError> {
    let env = OceanEnvironmentSpec {
        temperature_c: 15.0,
        salinity_psu: 35.0,
        depth_m: 0.0,
        spreading_law: SpreadingLaw::Spherical,
    };
    let mut model = OceanAcousticPropagationModel::new("南海深海监听任务", env)?;
    model.observations.insert(
        "T01".to_string(),
        sample_observation("T01", "强信号目标", 1000.0, 130.0, 1000.0, 1000.0),
    );
    model.observations.insert(
        "T02".to_string(),
        sample_observation("T02", "弱信号目标", 10000.0, 120.0, 1000.0, 1000.0),
    );
    let evals = evaluate_targets(&model)?;
    assert_eq!(evals.len(), 2);

    let tl_spherical = compute_transmission_loss_db(1000.0, 1000.0, SpreadingLaw::Spherical)?;
    let tl_practical = compute_transmission_loss_db(1000.0, 1000.0, SpreadingLaw::Practical)?;
    let tl_cylindrical = compute_transmission_loss_db(1000.0, 1000.0, SpreadingLaw::Cylindrical)?;
    assert!(tl_spherical > tl_practical);
    assert!(tl_practical > tl_cylindrical);

    let first = &evals[0];
    let expected_se = 130.0 - tl_spherical - 60.0 + 12.0 - 10.0;
    assert!((first.signal_excess_db - expected_se).abs() <= 1e-9);
    assert!(first.detected);

    let second = &evals[1];
    assert!(!second.detected);
    assert!(second.signal_excess_db < 0.0);
    Ok(())
}

#[test]
fn doppler_closing_opening_sign() -> Result<(), OceanPropagationError> {
    let env = OceanAcousticPropagationModel::default_environment();
    let c = mackenzie_sound_speed_m_s(env.temperature_c, env.salinity_psu, env.depth_m)?;
    let mut model = OceanAcousticPropagationModel::new("多普勒航迹校验", env)?;

    let rest = 1000.0_f64;
    let delta_hz = 5.0_f64;
    model.observations.insert(
        "A".to_string(),
        sample_observation("A", "接近目标", 1000.0, 130.0, rest, rest + delta_hz),
    );
    model.observations.insert(
        "B".to_string(),
        sample_observation("B", "远离目标", 1000.0, 130.0, rest, rest - delta_hz),
    );
    model.observations.insert(
        "C".to_string(),
        sample_observation("C", "静止目标", 1000.0, 130.0, rest, rest),
    );

    let evals = evaluate_targets(&model)?;
    let expected_v = c * delta_hz / rest;

    assert_eq!(evals[0].motion_kind, TargetMotionKind::Closing);
    assert!(evals[0].radial_velocity_m_s > 0.0);
    assert!((evals[0].radial_velocity_m_s - expected_v).abs() <= 1e-4);

    assert_eq!(evals[1].motion_kind, TargetMotionKind::Opening);
    assert!(evals[1].radial_velocity_m_s < 0.0);
    assert!((evals[1].radial_velocity_m_s + expected_v).abs() <= 1e-4);

    assert_eq!(evals[2].motion_kind, TargetMotionKind::Stationary);
    assert!(evals[2].radial_velocity_m_s.abs() <= 1e-4);
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), OceanPropagationError> {
    let env = OceanAcousticPropagationModel::default_environment();
    let mut model = OceanAcousticPropagationModel::new("航迹导出任务", env)?;
    model.observations.insert(
        "T01".to_string(),
        sample_observation("T01", "潜航器甲", 1500.0, 132.5, 800.0, 804.0),
    );
    model.observations.insert(
        "T02".to_string(),
        sample_observation("T02", "科考船乙", 3200.0, 145.0, 500.0, 498.5),
    );

    let csv = export_tracks_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], TRACK_CSV_HEADER);
    assert_eq!(
        lines[0],
        "目标编号,目标名称,方位角_度,距离_米,声源级_dB,噪声级_dB,静止频率_Hz,观测频率_Hz"
    );
    let header_cols = lines[0].split(',').count();
    for line in &lines[1..] {
        assert_eq!(line.split(',').count(), header_cols);
    }
    assert!(lines[1].starts_with("T01,潜航器甲,42.50,1500.0,132.50,60.00,800.00,804.00"));
    assert!(lines[2].starts_with("T02,科考船乙,42.50,3200.0,145.00,60.00,500.00,498.50"));
    Ok(())
}

#[test]
fn fnv1a_64_roundtrip_and_tamper() -> Result<(), OceanPropagationError> {
    let env = OceanAcousticPropagationModel::default_environment();
    let mut model = OceanAcousticPropagationModel::new("校验和任务", env)?;
    model.observations.insert(
        "T01".to_string(),
        sample_observation("T01", "目标一号", 2000.0, 135.0, 1000.0, 1002.0),
    );
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let encoded = model.to_extra_field_json()?;
    let decoded = OceanAcousticPropagationModel::from_extra_field_json(&encoded)?;
    assert_eq!(decoded, model);

    let tampered = encoded.replace("目标一号", "目标二号");
    let err = OceanAcousticPropagationModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(OceanPropagationError::ChecksumMismatch { .. })
    ));
    assert_eq!(
        OCEAN_PROPAGATION_EXTRA_KEY,
        "ocean_acoustic_propagation_model_v1"
    );
    assert_eq!(OCEAN_PROPAGATION_SCHEMA_VERSION, 1);
    Ok(())
}

#[test]
fn capacity_limit_enforced() -> Result<(), OceanPropagationError> {
    let env = OceanAcousticPropagationModel::default_environment();
    let mut observations = BTreeMap::new();
    for idx in 0..=MAX_TRACK_TARGETS {
        let id = format!("T{idx:03}");
        observations.insert(
            id.clone(),
            sample_observation(&id, "批处理目标", 1000.0, 128.0, 1000.0, 1000.0),
        );
    }
    let model = OceanAcousticPropagationModel {
        schema_version: OCEAN_PROPAGATION_SCHEMA_VERSION,
        mission_name: "超限任务".to_string(),
        environment: env,
        observations,
        checksum_fnv1a_64: 0,
    };
    assert_eq!(
        model.validate(),
        Err(OceanPropagationError::TargetCapacityExceeded)
    );
    assert_eq!(
        evaluate_targets(&model),
        Err(OceanPropagationError::TargetCapacityExceeded)
    );
    assert_eq!(
        export_tracks_csv(&model),
        Err(OceanPropagationError::TargetCapacityExceeded)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("ocean_acoustic_propagation_model");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "/", "/"),
        concat!("/", "/", "!"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimp", "lemented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content = fs::read_to_string(&path)?;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "发现禁用片段 {token} 于文件 {}",
                path.display()
            );
        }
        assert!(
            !contains_identifier_token(&content, reserved_kw),
            "发现保留关键字标识符 {reserved_kw} 于文件 {}",
            path.display()
        );
    }
    assert_eq!(checked_files, 7);
    Ok(())
}
