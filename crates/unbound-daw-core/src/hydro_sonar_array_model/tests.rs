use std::fs;
use std::path::Path;

use super::{
    HYDRO_ARRAY_MODEL_EXTRA_KEY, HYDRO_ARRAY_SCHEMA_VERSION, HydroArrayModelError,
    HydroSonarArrayModel, compute_beam_steering_delays, fnv1a_64,
};

#[test]
fn linear_array_steering_delays() {
    let model = HydroSonarArrayModel::default_linear_8ch();
    let table_res = compute_beam_steering_delays(&model, 0.0, 0.0);
    assert!(table_res.is_ok(), "端射波束计算失败：{table_res:?}");
    let Ok(table) = table_res else {
        return;
    };
    assert_eq!(table.element_delays.len(), 8);
    let expected_step = 0.5_f64 / 1500.0_f64;
    let first_delay = table.element_delays[0].relative_delay_s;
    for (idx, item) in table.element_delays.iter().enumerate() {
        let step_diff = (first_delay - item.relative_delay_s) - (idx as f64) * expected_step;
        assert!(step_diff.abs() <= 1e-7);
        assert!((item.shading_weight - 0.125).abs() <= 1e-12);
    }
    let expected_di = 10.0 * 8.0_f64.log10();
    assert!((table.estimated_di_db - expected_di).abs() <= 1e-9);
}

#[test]
fn broadside_zero_relative_delay() {
    let model = HydroSonarArrayModel::default_linear_8ch();
    let table_res = compute_beam_steering_delays(&model, 90.0, 0.0);
    assert!(table_res.is_ok(), "正横波束计算失败：{table_res:?}");
    let Ok(table) = table_res else {
        return;
    };
    assert_eq!(table.element_delays.len(), 8);
    for item in &table.element_delays {
        assert!(item.relative_delay_s.abs() <= 1e-9);
    }
}

#[test]
fn invalid_sound_speed_and_angle() {
    let mut model = HydroSonarArrayModel::default_linear_8ch();
    model.nominal_sound_speed_m_s = 1399.0;
    assert_eq!(
        compute_beam_steering_delays(&model, 0.0, 0.0),
        Err(HydroArrayModelError::InvalidSoundSpeed)
    );
    assert_eq!(
        model.validate(),
        Err(HydroArrayModelError::InvalidSoundSpeed)
    );

    model.nominal_sound_speed_m_s = 1601.0;
    assert_eq!(
        compute_beam_steering_delays(&model, 0.0, 0.0),
        Err(HydroArrayModelError::InvalidSoundSpeed)
    );

    model.nominal_sound_speed_m_s = f64::NAN;
    assert_eq!(
        compute_beam_steering_delays(&model, 0.0, 0.0),
        Err(HydroArrayModelError::InvalidSoundSpeed)
    );

    model.nominal_sound_speed_m_s = 1500.0;
    assert_eq!(
        compute_beam_steering_delays(&model, 181.0, 0.0),
        Err(HydroArrayModelError::InvalidSteeringAngle)
    );
    assert_eq!(
        compute_beam_steering_delays(&model, -181.0, 0.0),
        Err(HydroArrayModelError::InvalidSteeringAngle)
    );
    assert_eq!(
        compute_beam_steering_delays(&model, 0.0, 91.0),
        Err(HydroArrayModelError::InvalidSteeringAngle)
    );
    assert_eq!(
        compute_beam_steering_delays(&model, 0.0, -91.0),
        Err(HydroArrayModelError::InvalidSteeringAngle)
    );
    assert_eq!(
        compute_beam_steering_delays(&model, f64::INFINITY, 0.0),
        Err(HydroArrayModelError::InvalidSteeringAngle)
    );
}

#[test]
fn fnv1a_64_roundtrip_and_tamper() {
    assert_eq!(HYDRO_ARRAY_MODEL_EXTRA_KEY, "hydro_sonar_array_model_v1");
    assert_eq!(HYDRO_ARRAY_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = HydroSonarArrayModel::default_linear_8ch();
    let digest_res = model.recompute_checksum();
    assert!(digest_res.is_ok(), "计算校验和失败：{digest_res:?}");
    let Ok(digest) = digest_res else {
        return;
    };
    assert_ne!(digest, 0);
    assert!(model.verify_checksum().is_ok());

    let encoded_res = model.to_extra_field_json();
    assert!(encoded_res.is_ok(), "序列化失败：{encoded_res:?}");
    let Ok(encoded) = encoded_res else {
        return;
    };
    let decoded_res = HydroSonarArrayModel::from_extra_field_json(&encoded);
    assert!(decoded_res.is_ok(), "反序列化失败：{decoded_res:?}");
    let Ok(decoded) = decoded_res else {
        return;
    };
    assert_eq!(decoded, model);

    let tampered = encoded.replace("1500.0", "1501.0");
    assert_ne!(tampered, encoded);
    assert!(matches!(
        HydroSonarArrayModel::from_extra_field_json(&tampered),
        Err(HydroArrayModelError::ChecksumMismatch { .. })
    ));

    let mut bad_model = model;
    bad_model.array_name = "默认八元均匀线列阵!".to_string();
    assert!(matches!(
        bad_model.verify_checksum(),
        Err(HydroArrayModelError::ChecksumMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("hydro_sonar_array_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok(), "读取目录失败：{entries_res:?}");
    let Ok(entries) = entries_res else {
        return;
    };
    let slash2 = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let forbidden_tokens = [
        slash2,
        slash_star,
        star_slash,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();
    let mut checked_files = 0usize;

    for entry_res in entries {
        let entry_ok = entry_res.is_ok();
        assert!(entry_ok, "遍历目录项失败：{entry_res:?}");
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok(), "读取源文件失败：{content_res:?}");
        let Ok(content) = content_res else {
            return;
        };
        checked_files += 1;
        for token in &forbidden_tokens {
            assert!(
                !content.contains(token.as_str()),
                "文件 {:?} 包含禁用词条 {}",
                path,
                token
            );
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            assert_ne!(
                word,
                reserved_kw.as_str(),
                "文件 {:?} 使用了保留关键字 {}",
                path,
                reserved_kw
            );
        }
    }
    assert_eq!(checked_files, 6);
}
