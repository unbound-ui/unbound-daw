use super::{
    AcousticSensorArrayNode, ArrayTopologyKind, MAX_ARRAY_NODES, MAX_BPF_HARMONICS,
    MAX_UAV_PROFILES, RotorAirframeClass, UAV_SIGNATURE_EXTRA_KEY, UAV_SIGNATURE_SCHEMA_VERSION,
    UavRotorBpfSignatureModel, UavRotorProfile, UavSignatureModelError,
    compute_bpf_harmonic_signature, fnv1a_64, solve_doa_azimuth_deg, speed_of_sound_air_m_s,
};
use std::fs;
use std::path::PathBuf;

fn sample_quad_profile() -> UavRotorProfile {
    UavRotorProfile {
        profile_id: 1,
        display_name_zh: String::from("轻型消费级四旋翼机型"),
        airframe: RotorAirframeClass::ConsumerQuad,
        rotor_count: 4,
        blades_per_rotor: 2,
        hover_rpm_min: 4800.0,
        hover_rpm_max: 7200.0,
        harmonic_count: 5,
        source_spl_1m_db: 72.0,
    }
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .any(|token| token == needle)
}

#[test]
fn bpf_harmonic_exact_formula() -> Result<(), UavSignatureModelError> {
    let profile = sample_quad_profile();
    let sig = compute_bpf_harmonic_signature(&profile, 6000.0, 20.0, 38.0, 6.0)?;
    assert_eq!(sig.profile_id, 1);
    assert!((sig.fundamental_bpf_hz - 200.0).abs() <= 1e-9);
    assert_eq!(sig.harmonic_freqs_hz.len(), 5);
    let expected = [200.0, 400.0, 600.0, 800.0, 1000.0];
    for (actual, target) in sig.harmonic_freqs_hz.iter().zip(expected.iter()) {
        assert!((*actual - *target).abs() <= 1e-9);
    }
    let expected_range = 10.0_f64.powf((72.0 - 38.0 - 6.0) / 20.0);
    assert!((sig.max_detection_range_m - expected_range).abs() <= 1e-9);
    assert!((sig.speed_of_sound_m_s - 343.42).abs() <= 1e-9);
    Ok(())
}

#[test]
fn sound_speed_temp_correction() -> Result<(), UavSignatureModelError> {
    assert!((speed_of_sound_air_m_s(20.0)? - 343.42).abs() <= 1e-9);
    assert!((speed_of_sound_air_m_s(0.0)? - 331.3).abs() <= 1e-9);
    assert!((speed_of_sound_air_m_s(-50.0)? - 301.0).abs() <= 1e-9);
    assert!((speed_of_sound_air_m_s(60.0)? - 367.66).abs() <= 1e-9);
    assert_eq!(
        speed_of_sound_air_m_s(-50.1),
        Err(UavSignatureModelError::InvalidArrayNode)
    );
    assert_eq!(
        speed_of_sound_air_m_s(60.1),
        Err(UavSignatureModelError::InvalidArrayNode)
    );
    assert_eq!(
        speed_of_sound_air_m_s(f64::NAN),
        Err(UavSignatureModelError::InvalidArrayNode)
    );
    assert_eq!(
        speed_of_sound_air_m_s(f64::INFINITY),
        Err(UavSignatureModelError::InvalidArrayNode)
    );
    Ok(())
}

#[test]
fn doa_tdoa_azimuth_and_clamp() -> Result<(), UavSignatureModelError> {
    let center = solve_doa_azimuth_deg(0.0, 0.35, 20.0)?;
    assert!((center.azimuth_deg - 0.0).abs() <= 1e-12);
    assert!(!center.clamped);
    assert!((center.normalized_sin_theta - 0.0).abs() <= 1e-12);

    let speed = speed_of_sound_air_m_s(20.0)?;
    let tdoa_30 = 0.5 * 0.35 / speed;
    let est_30 = solve_doa_azimuth_deg(tdoa_30, 0.35, 20.0)?;
    assert!((est_30.azimuth_deg - 30.0).abs() <= 1e-9);
    assert!(!est_30.clamped);

    let over_pos = solve_doa_azimuth_deg(0.01, 0.35, 20.0)?;
    assert!(over_pos.clamped);
    assert!((over_pos.normalized_sin_theta - 1.0).abs() <= 1e-12);
    assert!((over_pos.azimuth_deg - 90.0).abs() <= 1e-9);

    let over_neg = solve_doa_azimuth_deg(-0.01, 0.35, 20.0)?;
    assert!(over_neg.clamped);
    assert!((over_neg.normalized_sin_theta + 1.0).abs() <= 1e-12);
    assert!((over_neg.azimuth_deg + 90.0).abs() <= 1e-9);

    assert_eq!(
        solve_doa_azimuth_deg(f64::NAN, 0.35, 20.0),
        Err(UavSignatureModelError::InvalidDoaObservation)
    );
    assert_eq!(
        solve_doa_azimuth_deg(0.001, 0.0, 20.0),
        Err(UavSignatureModelError::InvalidDoaObservation)
    );
    assert_eq!(
        solve_doa_azimuth_deg(0.001, -0.2, 20.0),
        Err(UavSignatureModelError::InvalidDoaObservation)
    );
    Ok(())
}

#[test]
fn invalid_profile_and_node_errors() {
    let mut bad = sample_quad_profile();
    bad.blades_per_rotor = 0;
    assert_eq!(
        compute_bpf_harmonic_signature(&bad, 6000.0, 20.0, 38.0, 6.0),
        Err(UavSignatureModelError::InvalidRotorProfile)
    );

    let mut bad_harmonics = sample_quad_profile();
    bad_harmonics.harmonic_count = u8::try_from(MAX_BPF_HARMONICS + 1).unwrap_or(9);
    assert_eq!(
        compute_bpf_harmonic_signature(&bad_harmonics, 6000.0, 20.0, 38.0, 6.0),
        Err(UavSignatureModelError::InvalidRotorProfile)
    );

    let mut bad_rpm = sample_quad_profile();
    bad_rpm.hover_rpm_max = 3000.0;
    assert_eq!(
        compute_bpf_harmonic_signature(&bad_rpm, 6000.0, 20.0, 38.0, 6.0),
        Err(UavSignatureModelError::InvalidRotorProfile)
    );

    let mut model = UavRotorBpfSignatureModel::default_perimeter_defense_zone();
    model.zone_code = String::from("   ");
    assert_eq!(model.validate(), Err(UavSignatureModelError::EmptyZoneCode));

    let mut model_node = UavRotorBpfSignatureModel::default_perimeter_defense_zone();
    if let Some(node) = model_node.array_nodes.get_mut(&1) {
        node.sample_rate_hz = 4000;
    }
    assert_eq!(
        model_node.validate(),
        Err(UavSignatureModelError::InvalidArrayNode)
    );

    let mut model_cap_profiles = UavRotorBpfSignatureModel::default_perimeter_defense_zone();
    for id in 2..=u16::try_from(MAX_UAV_PROFILES + 1).unwrap_or(65) {
        let mut p = sample_quad_profile();
        p.profile_id = id;
        model_cap_profiles.profiles.insert(id, p);
    }
    assert_eq!(
        model_cap_profiles.validate(),
        Err(UavSignatureModelError::ProfileCapacityExceeded)
    );

    let mut model_cap_nodes = UavRotorBpfSignatureModel::default_perimeter_defense_zone();
    for id in 2..=u16::try_from(MAX_ARRAY_NODES + 1).unwrap_or(33) {
        model_cap_nodes.array_nodes.insert(
            id,
            AcousticSensorArrayNode {
                node_id: id,
                site_label_zh: String::from("备用声学哨站"),
                topology: ArrayTopologyKind::DualBaselinePair,
                baseline_m: 0.25,
                sample_rate_hz: 48_000,
                ambient_temp_c: 20.0,
                noise_floor_db: 40.0,
                enabled: false,
            },
        );
    }
    assert_eq!(
        model_cap_nodes.validate(),
        Err(UavSignatureModelError::ArrayNodeCapacityExceeded)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), UavSignatureModelError> {
    assert_eq!(UAV_SIGNATURE_EXTRA_KEY, "uav_rotor_bpf_signature_model_v1");
    assert_eq!(UAV_SIGNATURE_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = UavRotorBpfSignatureModel::default_perimeter_defense_zone();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let json = model.to_extra_field_json()?;
    let decoded = UavRotorBpfSignatureModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replacen("轻型消费级四旋翼机型", "重型消费级四旋翼机型", 1);
    assert_ne!(tampered, json);
    let err = UavRotorBpfSignatureModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(UavSignatureModelError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("uav_rotor_bpf_signature_model");
    let entries = fs::read_dir(&dir).map_err(|err| format!("读取源码目录失败：{err}"))?;
    let forbidden_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("Draw2dColor::", "Rgba"),
        concat!("std::mem::", "transmute"),
    ];
    let forbidden_words = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("g", "en"),
    ];
    let mut checked_files = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| format!("遍历目录项失败：{err}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| format!("读取文件失败：{err}"))?;
        checked_files += 1;
        for needle in forbidden_substrings {
            if content.contains(needle) {
                return Err(format!("文件 {} 命中禁用片段：{needle}", path.display()));
            }
        }
        for word in forbidden_words {
            if contains_word(&content, word) {
                return Err(format!("文件 {} 命中禁用标识符：{word}", path.display()));
            }
        }
    }
    if checked_files < 5 {
        return Err(format!("受检文件数量不足：{checked_files}"));
    }
    Ok(())
}
