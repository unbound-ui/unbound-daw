use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use super::{
    CrackModeKind, DAM_SEEPAGE_AE_EXTRA_KEY, DAM_SEEPAGE_AE_SCHEMA_VERSION,
    DEFAULT_CONCRETE_P_WAVE_MPS, DamAcousticSensor, DamMicroseismicEvent, DamSeepageAeModel,
    DamSeepageModelError, DamZoneKind, MAX_AE_EVENTS, MAX_DAM_SENSORS, SeepageAcousticReading,
    classify_dam_crack_mode, estimate_gutenberg_richter_b_value, estimate_seepage_flow_l_s,
    fnv1a_64, load_from_extra_fields, localize_microseismic_tdoa_3d, save_to_extra_fields,
    seal_dam_model, verify_dam_model,
};

fn sample_sensor(id: u16, east_m: f64, north_m: f64, elevation_m: f64) -> DamAcousticSensor {
    DamAcousticSensor {
        sensor_id: id,
        label_zh: format!("左岸坝段声发射测点-{id}"),
        zone: DamZoneKind::ConcreteGravityCore,
        east_m,
        north_m,
        elevation_m,
        sample_rate_hz: 192_000,
        enabled: true,
    }
}

fn sample_event(id: u64) -> DamMicroseismicEvent {
    DamMicroseismicEvent {
        event_id: id,
        east_m: 120.5,
        north_m: 45.2,
        elevation_m: 185.0,
        rise_time_us: 42.0,
        peak_amplitude_db: 78.5,
        average_freq_khz: 182.0,
        b_value_estimate: 1.15,
        crack_mode: CrackModeKind::TensileModeI,
        rms_residual_s: 0.0002,
    }
}

#[test]
fn seepage_flow_monotonic_with_gradient() -> Result<(), String> {
    let gradients = [0.0, 0.1, 0.25, 0.5, 1.0, 2.0, 4.0];
    let mut prev_flow = -1.0_f64;
    for g in gradients {
        let flow = estimate_seepage_flow_l_s(55.0, g).map_err(|e| e.to_string())?;
        assert!(flow.is_finite());
        assert!(flow > prev_flow);
        prev_flow = flow;
    }

    let low_db = estimate_seepage_flow_l_s(40.0, 0.8).map_err(|e| e.to_string())?;
    let high_db = estimate_seepage_flow_l_s(65.0, 0.8).map_err(|e| e.to_string())?;
    assert!(high_db > low_db);

    let zero_flow = estimate_seepage_flow_l_s(60.0, 0.0).map_err(|e| e.to_string())?;
    assert!((zero_flow - 0.0).abs() <= f64::EPSILON);
    Ok(())
}

#[test]
fn crack_mode_ra_af_boundaries() {
    assert_eq!(
        classify_dam_crack_mode(80.0, 210.0, 0.70),
        CrackModeKind::SeepagePipingTurbulence
    );
    assert_eq!(
        classify_dam_crack_mode(320.0, 40.0, 0.85),
        CrackModeKind::SeepagePipingTurbulence
    );
    assert_eq!(
        classify_dam_crack_mode(120.0, 150.0, 0.20),
        CrackModeKind::TensileModeI
    );
    assert_eq!(
        classify_dam_crack_mode(45.0, 240.0, 0.10),
        CrackModeKind::TensileModeI
    );
    assert_eq!(
        classify_dam_crack_mode(250.0, 100.0, 0.30),
        CrackModeKind::ShearModeII
    );
    assert_eq!(
        classify_dam_crack_mode(410.0, 55.0, 0.40),
        CrackModeKind::ShearModeII
    );
    assert_eq!(
        classify_dam_crack_mode(180.0, 130.0, 0.35),
        CrackModeKind::MixedTransition
    );
    assert_eq!(
        classify_dam_crack_mode(f64::NAN, 160.0, 0.10),
        CrackModeKind::MixedTransition
    );

    assert!(!DamZoneKind::ConcreteGravityCore.label_zh().is_empty());
    assert!(!DamZoneKind::ArchDamAbutment.label_zh().is_empty());
    assert!(!DamZoneKind::SpillwayApron.label_zh().is_empty());
    assert!(!DamZoneKind::FoundationCutOffWall.label_zh().is_empty());
    assert!(!DamZoneKind::DrainageGallery.label_zh().is_empty());
    assert!(!CrackModeKind::TensileModeI.label_zh().is_empty());
    assert!(!CrackModeKind::ShearModeII.label_zh().is_empty());
    assert!(!CrackModeKind::MixedTransition.label_zh().is_empty());
    assert!(!CrackModeKind::SeepagePipingTurbulence.label_zh().is_empty());
}

#[test]
fn invalid_sensor_and_param_rejection() -> Result<(), String> {
    assert_eq!(
        DamSeepageAeModel::new("   ", 240.0),
        Err(DamSeepageModelError::EmptyDamName)
    );
    assert_eq!(
        DamSeepageAeModel::new("溪洛渡大坝", f64::NAN),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );
    assert_eq!(
        estimate_seepage_flow_l_s(f64::INFINITY, 0.5),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );
    assert_eq!(
        estimate_seepage_flow_l_s(50.0, -0.1),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );
    assert_eq!(
        estimate_seepage_flow_l_s(200.0, 0.5),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );

    let mut model =
        DamSeepageAeModel::new("白鹤滩混凝土双曲拱坝", 825.0).map_err(|e| e.to_string())?;

    let mut bad_sensor = sample_sensor(1, f64::NAN, 10.0, 100.0);
    assert_eq!(
        model.add_sensor(bad_sensor.clone()),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );
    bad_sensor.east_m = 10.0;
    bad_sensor.sample_rate_hz = 0;
    assert_eq!(
        model.add_sensor(bad_sensor),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );

    for idx in 0..MAX_DAM_SENSORS {
        let id = (idx + 1) as u16;
        model
            .add_sensor(sample_sensor(id, f64::from(id), 0.0, 200.0))
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(
        model.add_sensor(sample_sensor(999, 1.0, 2.0, 3.0)),
        Err(DamSeepageModelError::SensorCapacityExceeded)
    );

    assert_eq!(
        model.push_seepage_reading(SeepageAcousticReading {
            sensor_id: 1,
            seepage_band_db: 52.0,
            hydraulic_gradient: 0.4,
            estimated_flow_l_s: 1.2,
            piping_risk_index: 1.2,
        }),
        Err(DamSeepageModelError::InvalidPhysicalParameter)
    );

    for idx in 0..MAX_AE_EVENTS {
        model
            .push_event(sample_event((idx + 1) as u64))
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(
        model.push_event(sample_event(9999)),
        Err(DamSeepageModelError::EventCapacityExceeded)
    );

    assert_eq!(
        DamSeepageModelError::EmptyDamName.to_string(),
        "大坝名称不能为空"
    );
    assert_eq!(
        DamSeepageModelError::ChecksumMismatch.to_string(),
        "大坝渗漏声发射模型校验和不匹配"
    );
    Ok(())
}

#[test]
fn fnv1a64_roundtrip_and_tamper() -> Result<(), String> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(
        fnv1a_64(b"dam_seepage_ae_model_v1"),
        fnv1a_64(DAM_SEEPAGE_AE_EXTRA_KEY.as_bytes())
    );

    let mut model = DamSeepageAeModel::new("三峡混凝土重力坝", 175.0).map_err(|e| e.to_string())?;
    assert_eq!(model.schema_version, DAM_SEEPAGE_AE_SCHEMA_VERSION);
    assert!((model.p_wave_velocity_mps - DEFAULT_CONCRETE_P_WAVE_MPS).abs() <= f64::EPSILON);

    model
        .add_sensor(sample_sensor(101, 0.0, 0.0, 150.0))
        .map_err(|e| e.to_string())?;
    model
        .add_sensor(sample_sensor(102, 80.0, 0.0, 150.0))
        .map_err(|e| e.to_string())?;
    let flow = estimate_seepage_flow_l_s(58.0, 0.65).map_err(|e| e.to_string())?;
    model
        .push_seepage_reading(SeepageAcousticReading {
            sensor_id: 101,
            seepage_band_db: 58.0,
            hydraulic_gradient: 0.65,
            estimated_flow_l_s: flow,
            piping_risk_index: 0.28,
        })
        .map_err(|e| e.to_string())?;
    model
        .push_event(sample_event(1))
        .map_err(|e| e.to_string())?;

    let mut extra_fields = BTreeMap::new();
    let sealed_hash =
        save_to_extra_fields(&mut model, &mut extra_fields).map_err(|e| e.to_string())?;
    assert_ne!(sealed_hash, 0);
    assert!(extra_fields.contains_key(DAM_SEEPAGE_AE_EXTRA_KEY));

    let loaded = load_from_extra_fields(&extra_fields)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "持久化字段缺失".to_owned())?;
    assert_eq!(loaded, model);
    verify_dam_model(&loaded).map_err(|e| e.to_string())?;

    let mut tampered = loaded;
    tampered.reservoir_level_m += 0.25;
    assert_eq!(
        verify_dam_model(&tampered),
        Err(DamSeepageModelError::ChecksumMismatch)
    );

    let re_sealed = seal_dam_model(&mut tampered).map_err(|e| e.to_string())?;
    assert_ne!(re_sealed, sealed_hash);
    verify_dam_model(&tampered).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn tdoa_and_b_value_smoke() -> Result<(), String> {
    let s1 = sample_sensor(1, 0.0, 0.0, 100.0);
    let s2 = sample_sensor(2, 100.0, 0.0, 100.0);
    let s3 = sample_sensor(3, 0.0, 100.0, 100.0);
    let s4 = sample_sensor(4, 50.0, 50.0, 200.0);
    let s5 = sample_sensor(5, 100.0, 100.0, 150.0);
    let sensors = [&s1, &s2, &s3, &s4, &s5];

    let true_src = [42.0_f64, 38.0_f64, 132.0_f64];
    let t0 = 1.25_f64;
    let vp = DEFAULT_CONCRETE_P_WAVE_MPS;
    let mut arrivals = Vec::with_capacity(sensors.len());
    for s in sensors {
        let dx = true_src[0] - s.east_m;
        let dy = true_src[1] - s.north_m;
        let dz = true_src[2] - s.elevation_m;
        arrivals.push(t0 + (dx * dx + dy * dy + dz * dz).sqrt() / vp);
    }

    let (est, rms) =
        localize_microseismic_tdoa_3d(&sensors, &arrivals, vp).map_err(|e| e.to_string())?;
    assert!((est[0] - true_src[0]).abs() < 0.05);
    assert!((est[1] - true_src[1]).abs() < 0.05);
    assert!((est[2] - true_src[2]).abs() < 0.05);
    assert!(rms < 1e-6);

    let b_val = estimate_gutenberg_richter_b_value(&[52.0, 58.0, 61.0, 74.0, 82.0])
        .map_err(|e| e.to_string())?;
    assert!(b_val > 0.2 && b_val < 3.0);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let module_dir = manifest_dir.join("src").join("dam_seepage_ae_model");
    let entries = fs::read_dir(&module_dir).map_err(|e| format!("读取模块目录失败：{e}"))?;

    let forbidden: [(&str, &str); 13] = [
        ("行注释", concat!("/", "/")),
        ("块注释起始", concat!("/", "*")),
        ("块注释结束", concat!("*", "/")),
        ("不安全代码块关键字", concat!("un", "safe")),
        ("外部链接关键字", concat!("ex", "tern")),
        ("内存强转调用", concat!("trans", "mute")),
        ("非确定性哈希映射", concat!("Hash", "Map")),
        ("非确定性哈希集合", concat!("Hash", "Set")),
        ("直接解包调用", concat!("un", "wrap(")),
        ("期望解包调用", concat!("ex", "pect(")),
        ("显式恐慌宏", concat!("pan", "ic!")),
        ("待办占位宏", concat!("to", "do!")),
        ("未实现占位宏", concat!("unimple", "mented!")),
    ];

    let mut checked_files = 0_usize;
    for entry in entries {
        let entry = entry.map_err(|e| format!("遍历目录项失败：{e}"))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("读取源码文件失败（{}）：{e}", path.display()))?;
        for (label, needle) in forbidden {
            if content.contains(needle) {
                return Err(format!(
                    "源码卫生红线违规：{} 包含禁止项「{}」",
                    path.display(),
                    label
                ));
            }
        }
        let reserved_kw = concat!("g", "en");
        for token in content.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if token == reserved_kw {
                return Err(format!(
                    "源码卫生红线违规：{} 使用了 Rust 2024 保留关键字",
                    path.display()
                ));
            }
        }
    }

    assert!(checked_files >= 5);
    Ok(())
}
