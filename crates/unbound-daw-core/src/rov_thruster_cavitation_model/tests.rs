use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::rov_thruster_cavitation_model::{
    CavitationAssessment, CavitationStage, ISO17208_THIRD_OCTAVE_BANDS, Iso17208NoiseSnapshot,
    MAX_THRUSTER_CHANNELS, ROV_THRUSTER_CAVITATION_KEY, RovThrusterCavitationModel,
    RovThrusterSpec, SCHEMA_VERSION_V1, STANDARD_GRAVITY_M_S2, ThrusterMount,
    classify_cavitation_stage, compute_blade_pass_freq_hz, compute_cavitation_number,
    compute_iso17208_source_level_db, compute_shaft_rate_hz, fnv1a_64, load_from_extra_fields,
    save_to_extra_fields, seal_cavitation_model, verify_cavitation_model,
};

fn build_sample_model() -> RovThrusterCavitationModel {
    let mut model = RovThrusterCavitationModel {
        schema_version: SCHEMA_VERSION_V1,
        vessel_tag: "ROV-DEEP-01".to_owned(),
        thrusters: vec![
            RovThrusterSpec {
                thruster_id: 1,
                mount: ThrusterMount::ForeStarboard,
                blade_count: 5,
                propeller_diameter_m: 0.32,
                max_rpm: 1800.0,
                inception_sigma_threshold: 1.65,
            },
            RovThrusterSpec {
                thruster_id: 2,
                mount: ThrusterMount::AftPort,
                blade_count: 4,
                propeller_diameter_m: 0.35,
                max_rpm: 1600.0,
                inception_sigma_threshold: 1.55,
            },
        ],
        snapshots: vec![Iso17208NoiseSnapshot {
            timestamp_ms: 1_767_165_200_000,
            depth_m: 500.0,
            range_m: 100.0,
            water_density_kg_m3: 1025.0,
            vapor_pressure_pa: 1705.0,
            third_octave_sl_db: [132.5; ISO17208_THIRD_OCTAVE_BANDS],
            broadband_sl_db: 148.2,
            lloyd_mirror_corr_db: 3.1,
        }],
        assessments: vec![CavitationAssessment {
            thruster_id: 1,
            rpm: 1200.0,
            shaft_rate_hz: 20.0,
            bpf_hz: 100.0,
            cavitation_number: 1.2,
            envelope_modulation_index: 0.32,
            stage: CavitationStage::Incipient,
        }],
        checksum_fnv1a64: 0,
    };
    let _ = seal_cavitation_model(&mut model);
    model
}

#[test]
fn cavitation_number_depth_boundaries_and_zero_tip_speed_rejected() {
    let p0 = 101_325.0;
    let rho = 1025.0;
    let pv = 1705.0;
    let tip_speed = 18.0;

    let sigma_0 = compute_cavitation_number(p0, rho, 0.0, pv, tip_speed);
    let sigma_500 = compute_cavitation_number(p0, rho, 500.0, pv, tip_speed);
    let sigma_3000 = compute_cavitation_number(p0, rho, 3000.0, pv, tip_speed);

    let (Ok(s0), Ok(s500), Ok(s3000)) = (sigma_0, sigma_500, sigma_3000) else {
        assert_eq!(1, 0, "有效水深参数应正常返回空化数");
        return;
    };

    let ref_0 = (p0 - pv) / (0.5 * rho * tip_speed * tip_speed);
    let ref_500 =
        (p0 + rho * STANDARD_GRAVITY_M_S2 * 500.0 - pv) / (0.5 * rho * tip_speed * tip_speed);
    let ref_3000 =
        (p0 + rho * STANDARD_GRAVITY_M_S2 * 3000.0 - pv) / (0.5 * rho * tip_speed * tip_speed);

    assert!((s0 - ref_0).abs() < 1e-9);
    assert!((s500 - ref_500).abs() < 1e-9);
    assert!((s3000 - ref_3000).abs() < 1e-9);
    assert!(s0 < s500 && s500 < s3000);

    assert!(compute_cavitation_number(p0, rho, 500.0, pv, 0.0).is_err());
    assert!(compute_cavitation_number(p0, rho, -1.0, pv, tip_speed).is_err());
    assert!(compute_cavitation_number(p0, 0.0, 500.0, pv, tip_speed).is_err());
}

#[test]
fn iso17208_source_level_accuracy_and_bounds() {
    let result = compute_iso17208_source_level_db(112.4, 100.0, 3.25);
    let Ok(sl) = result else {
        assert_eq!(1, 0, "合法距离下应正常换算声源级");
        return;
    };
    let ref_sl = 112.4 + 40.0 - 3.25;
    assert!((sl - ref_sl).abs() < 1e-6);

    assert!(compute_iso17208_source_level_db(100.0, 0.0, 1.0).is_err());
    assert!(compute_iso17208_source_level_db(100.0, -5.0, 1.0).is_err());
    assert!(compute_iso17208_source_level_db(f64::NAN, 10.0, 0.0).is_err());
}

#[test]
fn cavitation_stage_classification_and_bpf() {
    assert_eq!(
        classify_cavitation_stage(2.2, 1.6, 0.05),
        CavitationStage::Silent
    );
    assert_eq!(
        classify_cavitation_stage(1.5, 1.6, 0.15),
        CavitationStage::Incipient
    );
    assert_eq!(
        classify_cavitation_stage(1.1, 1.6, 0.30),
        CavitationStage::Developed
    );
    assert_eq!(
        classify_cavitation_stage(0.5, 1.6, 0.40),
        CavitationStage::SuperCavitation
    );
    assert_eq!(
        classify_cavitation_stage(2.5, 1.6, 0.80),
        CavitationStage::SuperCavitation
    );

    assert_eq!(compute_shaft_rate_hz(1200.0), Ok(20.0));
    assert_eq!(compute_blade_pass_freq_hz(1200.0, 5), Ok(100.0));
    assert!(compute_blade_pass_freq_hz(1200.0, 0).is_err());
}

#[test]
fn fnv1a_64_vector_and_one_byte_tamper_detection() {
    assert_eq!(fnv1a_64(b"hello"), 0xa430_d846_80aa_bd0b);

    let mut model = build_sample_model();
    assert!(verify_cavitation_model(&model).is_ok());

    let mut bytes = model.vessel_tag.into_bytes();
    let last_idx = bytes.len() - 1;
    bytes[last_idx] ^= 0x01;
    let Ok(tampered_tag) = String::from_utf8(bytes) else {
        assert_eq!(1, 0, "篡改后的标识应保持有效 UTF-8");
        return;
    };
    model.vessel_tag = tampered_tag;
    assert!(verify_cavitation_model(&model).is_err());
}

#[test]
fn extra_fields_roundtrip_and_channel_limit() {
    let model = build_sample_model();
    let mut extra_fields = BTreeMap::new();
    assert!(save_to_extra_fields(&mut extra_fields, &model).is_ok());
    assert!(extra_fields.contains_key(ROV_THRUSTER_CAVITATION_KEY));

    let loaded = load_from_extra_fields(&extra_fields);
    let Ok(restored) = loaded else {
        assert_eq!(1, 0, "extra_fields 往返反序列化应当成功");
        return;
    };
    assert_eq!(restored, model);

    let mut too_many = build_sample_model();
    too_many.thrusters.clear();
    for idx in 0..=MAX_THRUSTER_CHANNELS {
        too_many.thrusters.push(RovThrusterSpec {
            thruster_id: idx as u8,
            mount: ThrusterMount::ForeStarboard,
            blade_count: 5,
            propeller_diameter_m: 0.3,
            max_rpm: 1500.0,
            inception_sigma_threshold: 1.5,
        });
    }
    let _ = seal_cavitation_model(&mut too_many);
    assert!(verify_cavitation_model(&too_many).is_err());
}

fn contains_identifier_token(content: &str, token: &str) -> bool {
    let bytes = content.as_bytes();
    let target = token.as_bytes();
    if target.is_empty() || target.len() > bytes.len() {
        return false;
    }
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut idx = 0;
    while idx + target.len() <= bytes.len() {
        if &bytes[idx..idx + target.len()] == target {
            let before_ok = idx == 0 || !is_ident(bytes[idx - 1]);
            let after_ok =
                idx + target.len() == bytes.len() || !is_ident(bytes[idx + target.len()]);
            if before_ok && after_ok {
                return true;
            }
        }
        idx += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rov_thruster_cavitation_model");
    let entries = fs::read_dir(&dir);
    let Ok(read_dir) = entries else {
        assert_eq!(1, 0, "无法读取 rov_thruster_cavitation_model 目录");
        return;
    };

    let raw_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("unreach", "able!"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut file_count = 0usize;
    for item in read_dir {
        let Ok(entry) = item else {
            assert_eq!(1, 0, "读取目录项失败");
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let Ok(content) = fs::read_to_string(&path) else {
            assert_eq!(1, 0, "读取源码文件失败");
            return;
        };
        for needle in raw_forbidden {
            assert!(
                !content.contains(needle),
                "文件 {:?} 命中禁用片段: {}",
                path.file_name(),
                needle
            );
        }
        assert!(
            !contains_identifier_token(&content, reserved_kw),
            "文件 {:?} 命中 Rust 2024 保留字",
            path.file_name()
        );
    }

    assert!(file_count >= 4, "至少应扫描四个源码文件");
}
