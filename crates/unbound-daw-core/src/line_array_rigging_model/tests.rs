use std::fs;
use std::path::Path;

use super::{
    AtmosphericCondition, AudiencePlaneSpec, CabinetFormatKind, CabinetSpec,
    LINE_ARRAY_RIGGING_EXT_KEY, LINE_ARRAY_SCHEMA_VERSION, LineArrayRiggingDocument,
    LineArrayRiggingError, RiggingSuspensionMode, auto_optimize_splay_angles,
    decode_rigging_envelope, encode_rigging_envelope, iso9613_air_absorption_db_per_m,
    simulate_audience_coverage, solve_rigging_mechanics, speed_of_sound_mps,
};

fn build_sample_doc(cabinet_count: usize, splay_deg: f64) -> LineArrayRiggingDocument {
    let mut cabinets = Vec::with_capacity(cabinet_count);
    for idx in 0..cabinet_count {
        cabinets.push(CabinetSpec {
            cabinet_index: idx as u8,
            format: CabinetFormatKind::LargeFormat12Inch,
            splay_deg: if idx == 0 { 0.0 } else { splay_deg },
            weight_kg: 48.0,
            height_m: 0.36,
            nominal_dispersion_v_deg: 10.0,
            max_spl_1m_db: 141.0,
            gain_trim_db: 0.0,
            hf_compensation_db: 1.5,
        });
    }

    LineArrayRiggingDocument {
        schema_version: LINE_ARRAY_SCHEMA_VERSION,
        venue_name: String::from("主体育馆扩声测试厅"),
        trim_height_m: 11.5,
        bumper_tilt_deg: 3.0,
        bumper_weight_kg: 92.0,
        max_rated_load_kg: 2500.0,
        safety_factor_min: 3.0,
        suspension_mode: RiggingSuspensionMode::DualPointFrontRear,
        atmosphere: AtmosphericCondition {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: 101.325,
        },
        cabinets,
        audience_planes: vec![AudiencePlaneSpec {
            plane_id: String::from("main_floor"),
            start_x_m: 8.0,
            start_z_m: 0.0,
            end_x_m: 58.0,
            end_z_m: 2.5,
            ear_height_m: 1.6,
        }],
    }
}

#[test]
fn rigging_mechanics_and_safety_factor_audit() -> Result<(), LineArrayRiggingError> {
    let doc = build_sample_doc(12, 1.5);
    let report = solve_rigging_mechanics(&doc)?;

    let expected_weight = 92.0 + 12.0 * 48.0;
    assert!((report.total_weight_kg - expected_weight).abs() <= 1e-9);
    assert!(report.load_compliant);
    assert!(report.achieved_safety_factor >= doc.safety_factor_min);
    assert_eq!(report.poses.len(), 12);

    let motor_sum = report.front_motor_load_kg + report.rear_motor_load_kg;
    assert!((motor_sum - report.total_weight_kg).abs() <= 1e-6);

    let mut overload_doc = doc.clone();
    overload_doc.max_rated_load_kg = 500.0;
    let err = solve_rigging_mechanics(&overload_doc);
    assert_eq!(err, Err(LineArrayRiggingError::RiggingOverload));

    Ok(())
}

#[test]
fn iso9613_air_absorption_and_splay_optimizer() -> Result<(), LineArrayRiggingError> {
    let c20 = speed_of_sound_mps(20.0);
    assert!((c20 - 343.2).abs() < 0.5);

    let dry = AtmosphericCondition {
        temperature_c: 20.0,
        relative_humidity_pct: 20.0,
        pressure_kpa: 101.325,
    };
    let humid = AtmosphericCondition {
        temperature_c: 20.0,
        relative_humidity_pct: 70.0,
        pressure_kpa: 101.325,
    };

    let alpha_dry_8k = iso9613_air_absorption_db_per_m(8000.0, dry);
    let alpha_humid_8k = iso9613_air_absorption_db_per_m(8000.0, humid);
    assert!(alpha_dry_8k > alpha_humid_8k);
    assert!(alpha_dry_8k > 0.05);

    let mut doc = build_sample_doc(12, 0.0);
    doc.bumper_tilt_deg = 2.0;
    let before = simulate_audience_coverage(&doc, 32)?;

    let optimized_splays = auto_optimize_splay_angles(&doc, 0.0)?;
    assert_eq!(optimized_splays.len(), doc.cabinets.len());
    for (cab, &angle) in doc.cabinets.iter_mut().zip(optimized_splays.iter()) {
        cab.splay_deg = angle;
    }
    let after = simulate_audience_coverage(&doc, 32)?;
    assert!(
        before.uniformity_std_dev_db - after.uniformity_std_dev_db >= 1.5,
        "优化前标准差 {:.3} dB，优化后标准差 {:.3} dB",
        before.uniformity_std_dev_db,
        after.uniformity_std_dev_db
    );

    Ok(())
}

#[test]
fn rigging_envelope_roundtrip_and_checksum() -> Result<(), LineArrayRiggingError> {
    assert_eq!(LINE_ARRAY_RIGGING_EXT_KEY, "line_array_rigging_model_v1");
    let doc = build_sample_doc(10, 1.2);
    let encoded = encode_rigging_envelope(&doc)?;
    let decoded = decode_rigging_envelope(&encoded)?;
    assert_eq!(doc, decoded);

    let reencoded = encode_rigging_envelope(&decoded)?;
    assert_eq!(
        encoded.payload_canonical_json,
        reencoded.payload_canonical_json
    );
    assert_eq!(encoded.fnv1a_checksum, reencoded.fnv1a_checksum);

    let mut tampered = encoded.clone();
    let mut bytes = tampered.payload_canonical_json.into_bytes();
    if let Some(first) = bytes.first_mut() {
        *first = if *first == b'{' { b'[' } else { b'{' };
    }
    tampered.payload_canonical_json = String::from_utf8_lossy(&bytes).into_owned();
    let err = decode_rigging_envelope(&tampered);
    assert!(matches!(
        err,
        Err(LineArrayRiggingError::ChecksumMismatch { .. })
    ));

    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("line_array_rigging_model");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path).unwrap_or_default();
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");

            let slash_slash = [b'/', b'/'];
            let slash_slash_str = std::str::from_utf8(&slash_slash).unwrap_or("");
            let slash_star = [b'/', b'*'];
            let slash_star_str = std::str::from_utf8(&slash_star).unwrap_or("");
            let star_slash = [b'*', b'/'];
            let star_slash_str = std::str::from_utf8(&star_slash).unwrap_or("");

            assert!(
                !content.contains(slash_slash_str),
                "检测到斜杠注释：{file_name}"
            );
            assert!(
                !content.contains(slash_star_str),
                "检测到块注释起点：{file_name}"
            );
            assert!(
                !content.contains(star_slash_str),
                "检测到块注释终点：{file_name}"
            );

            let banned_always = [
                concat!("un", "safe"),
                concat!("ex", "tern"),
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
            ];
            for token in banned_always {
                assert!(
                    !content.contains(token),
                    "检测到禁用标识 {token}：{file_name}"
                );
            }

            if file_name != "tests.rs" {
                let banned_prod = [
                    concat!(".un", "wrap("),
                    concat!(".ex", "pect("),
                    concat!("pan", "ic!"),
                    concat!("to", "do!"),
                    concat!("unimple", "mented!"),
                ];
                for token in banned_prod {
                    assert!(
                        !content.contains(token),
                        "生产路径检测到禁用调用 {token}：{file_name}"
                    );
                }
            }
        }
    }
}
