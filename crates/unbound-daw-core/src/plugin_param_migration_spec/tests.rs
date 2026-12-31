use super::{
    EXTRA_KEY_PARAM_MIGRATION_SPEC, MIGRATION_SPEC_SCHEMA_VERSION, MigrationChangeKind,
    MigrationError, MigrationOp, MigrationRule, MigrationSpec, ParamValue, PresetSnapshot,
    SchemaVersion, ValueRange, compute_short_automation_id, compute_stable_param_id,
    decode_preset_json, decode_spec_json, encode_preset_json, encode_report_json, encode_spec_json,
    format_stable_param_id_hex, migrate_preset, validate_migration_spec,
};
use std::collections::BTreeMap;

fn sample_spec() -> Result<MigrationSpec, MigrationError> {
    let mut enum_map = BTreeMap::new();
    enum_map.insert(0, 1);
    enum_map.insert(1, 3);
    enum_map.insert(2, 0);

    let mut defaults = BTreeMap::new();
    defaults.insert(String::from("oversampling"), ParamValue::Toggle(true));

    Ok(MigrationSpec {
        schema_version: MIGRATION_SPEC_SCHEMA_VERSION,
        extension_id: String::from("studio.eq.pro"),
        current_version: SchemaVersion::new(3, 0, 0),
        rules: vec![
            MigrationRule {
                rule_id: String::from("r_gain_rename_v2"),
                from_version: SchemaVersion::new(1, 0, 0),
                to_version: SchemaVersion::new(2, 0, 0),
                source_key: String::from("gain_raw"),
                op: MigrationOp::Rename {
                    target_key: String::from("trim_norm"),
                },
            },
            MigrationRule {
                rule_id: String::from("r_trim_remap_v3"),
                from_version: SchemaVersion::new(2, 0, 0),
                to_version: SchemaVersion::new(3, 0, 0),
                source_key: String::from("trim_norm"),
                op: MigrationOp::RemapRange {
                    target_key: String::from("trim_db"),
                    source_range: ValueRange::new(0.0, 1.0)?,
                    target_range: ValueRange::new(-24.0, 24.0)?,
                    clamp: true,
                },
            },
            MigrationRule {
                rule_id: String::from("r_mode_enum_v3"),
                from_version: SchemaVersion::new(1, 0, 0),
                to_version: SchemaVersion::new(3, 0, 0),
                source_key: String::from("filter_mode"),
                op: MigrationOp::ReplaceEnum {
                    target_key: String::from("filter_topology"),
                    mapping: enum_map,
                    fallback_index: Some(2),
                },
            },
            MigrationRule {
                rule_id: String::from("r_legacy_warmth_drop"),
                from_version: SchemaVersion::new(1, 0, 0),
                to_version: SchemaVersion::new(3, 0, 0),
                source_key: String::from("legacy_warmth"),
                op: MigrationOp::Deprecate {
                    fallback_value: ParamValue::Scalar(0.0),
                    reason_zh: String::from("已合并至饱和模块"),
                },
            },
        ],
        defaults,
    })
}

fn sample_preset() -> PresetSnapshot {
    let mut values = BTreeMap::new();
    values.insert(String::from("gain_raw"), ParamValue::Scalar(0.75));
    values.insert(String::from("filter_mode"), ParamValue::EnumIndex(1));
    values.insert(String::from("legacy_warmth"), ParamValue::Scalar(0.8));
    values.insert(String::from("bypass"), ParamValue::Toggle(false));
    PresetSnapshot {
        extension_id: String::from("studio.eq.pro"),
        version: SchemaVersion::new(1, 0, 0),
        values,
    }
}

#[test]
fn stable_param_id_is_deterministic_and_domain_separated() -> Result<(), MigrationError> {
    assert_eq!(
        EXTRA_KEY_PARAM_MIGRATION_SPEC,
        "plugin_param_migration_spec_v1"
    );
    let id_a = compute_stable_param_id("studio.eq.pro", "trim_db")?;
    let id_b = compute_stable_param_id("studio.eq.pro", "trim_db")?;
    let id_c = compute_stable_param_id("studio.eq.lite", "trim_db")?;
    assert_eq!(id_a, id_b);
    assert_ne!(id_a, id_c);
    assert_eq!(format_stable_param_id_hex(id_a).len(), 16);
    let short_id = compute_short_automation_id("studio.eq.pro", "trim_db")?;
    assert_ne!(short_id, 0);
    Ok(())
}

#[test]
fn invalid_identifiers_and_schema_are_rejected() {
    let err = compute_stable_param_id("../bad", "gain");
    assert!(matches!(err, Err(MigrationError::InvalidIdentifier { .. })));

    let mut bad_spec = MigrationSpec {
        schema_version: 99,
        extension_id: String::from("studio.eq.pro"),
        current_version: SchemaVersion::new(1, 0, 0),
        rules: Vec::new(),
        defaults: BTreeMap::new(),
    };
    let schema_err = validate_migration_spec(&bad_spec);
    assert!(matches!(
        schema_err,
        Err(MigrationError::UnsupportedSchemaVersion { found: 99 })
    ));
    bad_spec.schema_version = MIGRATION_SPEC_SCHEMA_VERSION;
    bad_spec.extension_id = String::from("bad..id");
    assert!(matches!(
        validate_migration_spec(&bad_spec),
        Err(MigrationError::InvalidIdentifier { .. })
    ));
}

#[test]
fn multi_version_chain_migration_and_diagnostics() -> Result<(), MigrationError> {
    let spec = sample_spec()?;
    let preset = sample_preset();
    let report = migrate_preset(&spec, &preset)?;

    assert_eq!(report.from_version, SchemaVersion::new(1, 0, 0));
    assert_eq!(report.to_version, SchemaVersion::new(3, 0, 0));
    assert_eq!(
        report.migrated_preset.values.get("trim_db"),
        Some(&ParamValue::Scalar(12.0))
    );
    assert_eq!(
        report.migrated_preset.values.get("filter_topology"),
        Some(&ParamValue::EnumIndex(3))
    );
    assert_eq!(
        report.migrated_preset.values.get("legacy_warmth"),
        Some(&ParamValue::Scalar(0.0))
    );
    assert_eq!(
        report.migrated_preset.values.get("oversampling"),
        Some(&ParamValue::Toggle(true))
    );
    assert_eq!(
        report.migrated_preset.values.get("bypass"),
        Some(&ParamValue::Toggle(false))
    );

    let trim_diag = report
        .diagnostics
        .iter()
        .find(|d| d.target_key == "trim_db")
        .ok_or_else(|| MigrationError::CodecError {
            message: String::from("缺少目标诊断项"),
        })?;
    assert_eq!(trim_diag.kind, MigrationChangeKind::RangeRemapped);
    assert_eq!(
        trim_diag.applied_rules,
        vec![
            String::from("r_gain_rename_v2"),
            String::from("r_trim_remap_v3"),
        ]
    );

    let bypass_diag = report
        .diagnostics
        .iter()
        .find(|d| d.target_key == "bypass")
        .ok_or_else(|| MigrationError::CodecError {
            message: String::from("缺少未迁移参数诊断项"),
        })?;
    assert_eq!(bypass_diag.kind, MigrationChangeKind::MissingRule);

    let repeat_report = migrate_preset(&spec, &preset)?;
    assert_eq!(report.report_hash_hex, repeat_report.report_hash_hex);
    Ok(())
}

#[test]
fn enum_fallback_and_unmapped_error_work() -> Result<(), MigrationError> {
    let mut spec = sample_spec()?;
    let mut preset = sample_preset();
    preset
        .values
        .insert(String::from("filter_mode"), ParamValue::EnumIndex(9));
    let report = migrate_preset(&spec, &preset)?;
    assert_eq!(
        report.migrated_preset.values.get("filter_topology"),
        Some(&ParamValue::EnumIndex(2))
    );

    for rule in &mut spec.rules {
        if let MigrationOp::ReplaceEnum { fallback_index, .. } = &mut rule.op {
            *fallback_index = None;
        }
    }
    let err = migrate_preset(&spec, &preset);
    assert!(matches!(
        err,
        Err(MigrationError::UnmappedEnumValue { value: 9, .. })
    ));
    Ok(())
}

#[test]
fn cycle_detection_rejects_self_and_multi_node_cycles() {
    let self_cycle = MigrationSpec {
        schema_version: MIGRATION_SPEC_SCHEMA_VERSION,
        extension_id: String::from("studio.eq.pro"),
        current_version: SchemaVersion::new(2, 0, 0),
        rules: vec![MigrationRule {
            rule_id: String::from("r_self"),
            from_version: SchemaVersion::new(1, 0, 0),
            to_version: SchemaVersion::new(2, 0, 0),
            source_key: String::from("gain"),
            op: MigrationOp::Rename {
                target_key: String::from("gain"),
            },
        }],
        defaults: BTreeMap::new(),
    };
    assert!(matches!(
        validate_migration_spec(&self_cycle),
        Err(MigrationError::CycleDetected { .. })
    ));

    let ring_cycle = MigrationSpec {
        schema_version: MIGRATION_SPEC_SCHEMA_VERSION,
        extension_id: String::from("studio.eq.pro"),
        current_version: SchemaVersion::new(3, 0, 0),
        rules: vec![
            MigrationRule {
                rule_id: String::from("r_ab"),
                from_version: SchemaVersion::new(1, 0, 0),
                to_version: SchemaVersion::new(2, 0, 0),
                source_key: String::from("alpha"),
                op: MigrationOp::Rename {
                    target_key: String::from("beta"),
                },
            },
            MigrationRule {
                rule_id: String::from("r_ba"),
                from_version: SchemaVersion::new(2, 0, 0),
                to_version: SchemaVersion::new(3, 0, 0),
                source_key: String::from("beta"),
                op: MigrationOp::Rename {
                    target_key: String::from("alpha"),
                },
            },
        ],
        defaults: BTreeMap::new(),
    };
    assert!(matches!(
        validate_migration_spec(&ring_cycle),
        Err(MigrationError::CycleDetected { .. })
    ));
}

#[test]
fn json_roundtrip_is_deterministic_and_lossless() -> Result<(), MigrationError> {
    let spec = sample_spec()?;
    let encoded_spec = encode_spec_json(&spec)?;
    let decoded_spec = decode_spec_json(&encoded_spec)?;
    assert_eq!(spec, decoded_spec);
    let reencoded_spec = encode_spec_json(&decoded_spec)?;
    assert_eq!(encoded_spec, reencoded_spec);

    let preset = sample_preset();
    let encoded_preset = encode_preset_json(&preset)?;
    let decoded_preset = decode_preset_json(&encoded_preset)?;
    assert_eq!(preset, decoded_preset);

    let report = migrate_preset(&spec, &preset)?;
    let encoded_report = encode_report_json(&report)?;
    assert!(encoded_report.contains(&report.report_hash_hex));
    assert!(encoded_report.contains("已弃用并回退至默认值"));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_without_panics() {
    let err = MigrationError::CycleDetected {
        path: String::from("a -> b -> a"),
    };
    let text = err.to_string();
    assert!(text.contains("检测到参数迁移环路"));
    let bad_json = decode_spec_json("{invalid");
    assert!(matches!(bad_json, Err(MigrationError::CodecError { .. })));
}
