use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn build_test_plugin_id() -> PluginSchemaId {
    match PluginSchemaId::new("unbound_labs", "analog_eq_pro", PluginFormatKind::Vst3) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            PluginSchemaId {
                vendor: String::new(),
                plugin_id: String::new(),
                format: PluginFormatKind::Vst3,
            }
        }
    }
}

fn build_registry() -> SchemaMigrationRegistry {
    let plugin = build_test_plugin_id();
    let mut reg = SchemaMigrationRegistry::new();

    let mut req_v1 = BTreeMap::new();
    req_v1.insert(
        "cutoff_norm".to_string(),
        FieldSpec {
            field_type: FieldType::Float64,
            default_value: FieldValue::Float64(0.5),
            min_value: Some(0.0),
            max_value: Some(1.0),
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: Some(101),
        },
    );
    req_v1.insert(
        "filter_mode".to_string(),
        FieldSpec {
            field_type: FieldType::Text,
            default_value: FieldValue::Text("lp12".to_string()),
            min_value: None,
            max_value: None,
            allowed_enum_values: BTreeSet::from(["lp12".to_string(), "hp12".to_string()]),
            binary_tag_id: Some(102),
        },
    );

    let schema_v1 = SchemaDefinition {
        plugin: plugin.clone(),
        version: SchemaVersion::new(1, 0, 0),
        min_readable_version: SchemaVersion::new(1, 0, 0),
        required_fields: req_v1,
        optional_fields: BTreeMap::new(),
        deprecated_fields: BTreeSet::new(),
    };
    assert!(reg.register_schema(schema_v1).is_ok());

    let mut req_v2 = BTreeMap::new();
    req_v2.insert(
        "cutoff_hz".to_string(),
        FieldSpec {
            field_type: FieldType::Float64,
            default_value: FieldValue::Float64(1000.0),
            min_value: Some(20.0),
            max_value: Some(20000.0),
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: Some(201),
        },
    );
    req_v2.insert(
        "filter_topology".to_string(),
        FieldSpec {
            field_type: FieldType::Text,
            default_value: FieldValue::Text("svf_lp12".to_string()),
            min_value: None,
            max_value: None,
            allowed_enum_values: BTreeSet::from([
                "svf_lp12".to_string(),
                "svf_hp12".to_string(),
                "ladder_lp24".to_string(),
            ]),
            binary_tag_id: Some(202),
        },
    );
    req_v2.insert(
        "oversampling_factor".to_string(),
        FieldSpec {
            field_type: FieldType::Int64,
            default_value: FieldValue::Int64(2),
            min_value: Some(1.0),
            max_value: Some(8.0),
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: Some(203),
        },
    );

    let mut opt_v2 = BTreeMap::new();
    opt_v2.insert(
        "stereo_link".to_string(),
        FieldSpec {
            field_type: FieldType::Bool,
            default_value: FieldValue::Bool(true),
            min_value: None,
            max_value: None,
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: Some(204),
        },
    );

    let schema_v2 = SchemaDefinition {
        plugin: plugin.clone(),
        version: SchemaVersion::new(2, 0, 0),
        min_readable_version: SchemaVersion::new(1, 0, 0),
        required_fields: req_v2.clone(),
        optional_fields: opt_v2.clone(),
        deprecated_fields: BTreeSet::from(["legacy_drive".to_string()]),
    };
    assert!(reg.register_schema(schema_v2).is_ok());

    let mut opt_v21 = opt_v2;
    opt_v21.insert(
        "neural_warmth".to_string(),
        FieldSpec {
            field_type: FieldType::Float64,
            default_value: FieldValue::Float64(0.25),
            min_value: Some(0.0),
            max_value: Some(1.0),
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: Some(9001),
        },
    );
    opt_v21.insert(
        "band_left".to_string(),
        FieldSpec {
            field_type: FieldType::Text,
            default_value: FieldValue::Text("0".to_string()),
            min_value: None,
            max_value: None,
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: None,
        },
    );
    opt_v21.insert(
        "band_right".to_string(),
        FieldSpec {
            field_type: FieldType::Text,
            default_value: FieldValue::Text("0".to_string()),
            min_value: None,
            max_value: None,
            allowed_enum_values: BTreeSet::new(),
            binary_tag_id: None,
        },
    );

    let schema_v21 = SchemaDefinition {
        plugin: plugin.clone(),
        version: SchemaVersion::new(2, 1, 0),
        min_readable_version: SchemaVersion::new(1, 0, 0),
        required_fields: req_v2,
        optional_fields: opt_v21,
        deprecated_fields: BTreeSet::new(),
    };
    assert!(reg.register_schema(schema_v21).is_ok());

    let mut mode_map = BTreeMap::new();
    mode_map.insert("lp12".to_string(), "svf_lp12".to_string());
    mode_map.insert("hp12".to_string(), "svf_hp12".to_string());

    let step_1_to_2 = MigrationStep {
        step_id: "eq_v1_to_v2".to_string(),
        plugin: plugin.clone(),
        from_version: SchemaVersion::new(1, 0, 0),
        to_version: SchemaVersion::new(2, 0, 0),
        direction: MigrationDirection::Upgrade,
        operations: vec![
            MigrationOp::RenameField {
                old_key: "cutoff_norm".to_string(),
                new_key: "cutoff_hz".to_string(),
            },
            MigrationOp::RescaleNumeric {
                key: "cutoff_hz".to_string(),
                old_min: 0.0,
                old_max: 1.0,
                new_min: 20.0,
                new_max: 20000.0,
                clamp: true,
            },
            MigrationOp::RenameField {
                old_key: "filter_mode".to_string(),
                new_key: "filter_topology".to_string(),
            },
            MigrationOp::TransformValueMap {
                key: "filter_topology".to_string(),
                mapping: mode_map,
                fallback: Some("svf_lp12".to_string()),
            },
            MigrationOp::AddDefaultField {
                key: "oversampling_factor".to_string(),
                value: FieldValue::Int64(2),
            },
            MigrationOp::RelocateXmlTag {
                old_tag: "LegacyCurve".to_string(),
                new_tag: "EqResponseCurve".to_string(),
            },
            MigrationOp::RemapBinaryTagId {
                old_tag_id: 101,
                new_tag_id: 201,
            },
        ],
        is_lossy: false,
        requires_backup: true,
        summary_zh: "升级截止频率至赫兹标度并迁移滤波拓扑".to_string(),
    };
    assert!(reg.register_step(step_1_to_2).is_ok());

    let step_2_to_21 = MigrationStep {
        step_id: "eq_v2_to_v21".to_string(),
        plugin: plugin.clone(),
        from_version: SchemaVersion::new(2, 0, 0),
        to_version: SchemaVersion::new(2, 1, 0),
        direction: MigrationDirection::Upgrade,
        operations: vec![
            MigrationOp::SplitCompositeField {
                source_key: "band_pair".to_string(),
                separator: ":".to_string(),
                target_keys: vec!["band_left".to_string(), "band_right".to_string()],
                remove_source: true,
            },
            MigrationOp::RemoveField {
                key: "legacy_drive".to_string(),
                archive_to_bag: true,
            },
        ],
        is_lossy: false,
        requires_backup: false,
        summary_zh: "拆分双声道频段并归档遗留过载字段".to_string(),
    };
    assert!(reg.register_step(step_2_to_21).is_ok());

    let step_21_to_2 = MigrationStep {
        step_id: "eq_v21_to_v2_downgrade".to_string(),
        plugin,
        from_version: SchemaVersion::new(2, 1, 0),
        to_version: SchemaVersion::new(2, 0, 0),
        direction: MigrationDirection::Downgrade,
        operations: vec![
            MigrationOp::MergeFields {
                source_keys: vec!["band_left".to_string(), "band_right".to_string()],
                separator: ":".to_string(),
                target_key: "band_pair".to_string(),
                remove_sources: true,
            },
            MigrationOp::RemoveField {
                key: "neural_warmth".to_string(),
                archive_to_bag: true,
            },
        ],
        is_lossy: true,
        requires_backup: true,
        summary_zh: "降级至 2.0.0 并归档神经暖声参数".to_string(),
    };
    assert!(reg.register_step(step_21_to_2).is_ok());

    reg
}

#[test]
fn test_xml_roundtrip_and_syntax_guards() {
    let child = match XmlNode::new("CurvePoint") {
        Ok(n) => n
            .with_attribute("freq", "1000")
            .with_attribute("label", "A&B <C> \"D\" 'E'")
            .with_text("gain=3.5 & flat"),
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let root = match XmlNode::new("PresetRoot") {
        Ok(n) => n.with_attribute("version", "1.0.0").with_child(child),
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let serialized = serialize_xml_document(&root);
    let parsed = match parse_xml_document(&serialized) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(parsed, root);

    let bad_mismatch = parse_xml_document("<Root><Child></Other></Root>");
    assert!(matches!(
        bad_mismatch,
        Err(SchemaMigratorError::XmlSyntaxError { .. })
    ));

    let bad_dup = parse_xml_document("<Root a=\"1\" a=\"2\"/>");
    assert!(matches!(
        bad_dup,
        Err(SchemaMigratorError::XmlSyntaxError { .. })
    ));
}

#[test]
fn test_binary_chunk_endianness_unknown_segments_and_checksum() {
    let env = BinaryChunkEnvelope {
        schema_version: SchemaVersion::new(2, 1, 0),
        plugin_format: PluginFormatKind::Clap,
        endianness: Endianness::BigEndian,
        flags: 0x0003,
        fields: vec![
            BinaryFieldRecord {
                tag_id: 201,
                value: FieldValue::Float64(440.0),
            },
            BinaryFieldRecord {
                tag_id: 203,
                value: FieldValue::Int64(4),
            },
            BinaryFieldRecord {
                tag_id: 204,
                value: FieldValue::Bool(true),
            },
            BinaryFieldRecord {
                tag_id: 205,
                value: FieldValue::Text("母带均衡".to_string()),
            },
            BinaryFieldRecord {
                tag_id: 206,
                value: FieldValue::Bytes(vec![1, 2, 3, 250]),
            },
        ],
        unknown_segments: vec![UnknownBinarySegment {
            tag_id: 9001,
            field_type_wire: FieldType::Float64.to_wire_u8(),
            raw_bytes: 0.75_f64.to_be_bytes().to_vec(),
        }],
    };

    let encoded = match encode_binary_chunk(&env) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let known = BTreeSet::from([201u32, 203, 204, 205, 206]);
    let decoded = match decode_binary_chunk(&encoded, &known) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(decoded.fields.len(), 5);
    assert_eq!(decoded.unknown_segments.len(), 1);
    assert_eq!(decoded.unknown_segments[0].tag_id, 9001);

    let mut tampered = encoded.clone();
    tampered[12] ^= 0x55;
    let tamper_res = decode_binary_chunk(&tampered, &known);
    assert!(matches!(
        tamper_res,
        Err(SchemaMigratorError::ChecksumMismatch { .. })
    ));

    let b64 = encode_base64(&encoded);
    let b64_dec = match decode_base64(&b64) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(b64_dec, encoded);
}

#[test]
fn test_multi_hop_upgrade_with_binary_and_xml_relocation_and_rollback() {
    let reg = build_registry();
    let plugin = build_test_plugin_id();
    assert_eq!(
        reg.latest_schema_version(&plugin),
        Some(SchemaVersion::new(2, 1, 0))
    );

    let bin_env = BinaryChunkEnvelope {
        schema_version: SchemaVersion::new(1, 0, 0),
        plugin_format: PluginFormatKind::Vst3,
        endianness: Endianness::LittleEndian,
        flags: 0,
        fields: vec![BinaryFieldRecord {
            tag_id: 101,
            value: FieldValue::Float64(0.5),
        }],
        unknown_segments: Vec::new(),
    };
    let blob = match encode_binary_chunk(&bin_env) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let legacy_node = match XmlNode::new("LegacyCurve") {
        Ok(n) => n.with_attribute("points", "4"),
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let mut params = BTreeMap::new();
    params.insert("cutoff_norm".to_string(), FieldValue::Float64(0.5));
    params.insert(
        "filter_mode".to_string(),
        FieldValue::Text("hp12".to_string()),
    );
    params.insert(
        "band_pair".to_string(),
        FieldValue::Text("low:high".to_string()),
    );
    params.insert("legacy_drive".to_string(), FieldValue::Float64(0.8));

    let preset = PluginPresetDocument {
        preset_id: "preset_warm_01".to_string(),
        preset_name: "经典母带高通".to_string(),
        plugin,
        schema_version: SchemaVersion::new(1, 0, 0),
        encoding: PayloadEncoding::HybridXmlWithBinaryBlob,
        parameters: params,
        xml_extra_nodes: vec![legacy_node],
        binary_opaque_blob: Some(blob),
        forward_compat_bag: None,
    };

    let req = MigrationRequest {
        target_version: SchemaVersion::new(2, 1, 0),
        forward_compat_policy: ForwardCompatPolicy::PreserveUnknownAndWarn,
        create_rollback_snapshot: true,
        validate_against_target_schema: true,
        promote_preserved_fields_on_upgrade: true,
    };

    let dry_diff = match PresetMigrationEngine::dry_run_migration(&reg, &preset, &req) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(!dry_diff.changed_fields.is_empty());

    let outcome = match PresetMigrationEngine::migrate_preset(&reg, &preset, &req) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(outcome.status, CompatibilityStatus::Upgraded);
    assert_eq!(outcome.applied_steps.len(), 2);
    assert_eq!(
        outcome.migrated_preset.schema_version,
        SchemaVersion::new(2, 1, 0)
    );
    assert_eq!(
        outcome.migrated_preset.parameters.get("cutoff_hz"),
        Some(&FieldValue::Float64(10010.0))
    );
    assert_eq!(
        outcome.migrated_preset.parameters.get("filter_topology"),
        Some(&FieldValue::Text("svf_hp12".to_string()))
    );
    assert_eq!(
        outcome.migrated_preset.parameters.get("band_left"),
        Some(&FieldValue::Text("low".to_string()))
    );
    assert_eq!(
        outcome.migrated_preset.parameters.get("band_right"),
        Some(&FieldValue::Text("high".to_string()))
    );
    assert_eq!(
        outcome.migrated_preset.xml_extra_nodes[0].tag,
        "EqResponseCurve"
    );

    if let Some(updated_blob) = &outcome.migrated_preset.binary_opaque_blob {
        let decoded = match decode_binary_chunk(updated_blob, &BTreeSet::new()) {
            Ok(e) => e,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
        assert_eq!(decoded.fields[0].tag_id, 201);
    } else {
        assert!(false, "迁移后二进制块缺失");
    }

    let snap = match &outcome.rollback_snapshot {
        Some(s) => s.clone(),
        None => {
            assert!(false, "缺少回滚快照");
            return;
        }
    };
    let restored = match PresetMigrationEngine::restore_from_rollback(&snap) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(restored.schema_version, SchemaVersion::new(1, 0, 0));
    assert_eq!(restored.preset_id, preset.preset_id);

    let mut bad_snap = snap;
    bad_snap.original_xml.push(' ');
    assert!(matches!(
        PresetMigrationEngine::restore_from_rollback(&bad_snap),
        Err(SchemaMigratorError::RollbackVerificationFailed { .. })
    ));
}

#[test]
fn test_forward_compat_preservation_roundtrip_and_upgrade_promotion() {
    let reg = build_registry();
    let plugin = build_test_plugin_id();

    let mut future_params = BTreeMap::new();
    future_params.insert("cutoff_hz".to_string(), FieldValue::Float64(2500.0));
    future_params.insert(
        "filter_topology".to_string(),
        FieldValue::Text("ladder_lp24".to_string()),
    );
    future_params.insert("oversampling_factor".to_string(), FieldValue::Int64(4));
    future_params.insert("neural_warmth".to_string(), FieldValue::Float64(0.65));
    future_params.insert(
        "ai_room_profile".to_string(),
        FieldValue::Text("abbey_hall".to_string()),
    );

    let future_xml_node = match XmlNode::new("NeuralKernelProfile") {
        Ok(n) => n.with_attribute("taps", "512"),
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let future_bin = BinaryChunkEnvelope {
        schema_version: SchemaVersion::new(2, 3, 0),
        plugin_format: PluginFormatKind::Vst3,
        endianness: Endianness::LittleEndian,
        flags: 0,
        fields: vec![
            BinaryFieldRecord {
                tag_id: 201,
                value: FieldValue::Float64(2500.0),
            },
            BinaryFieldRecord {
                tag_id: 9001,
                value: FieldValue::Float64(0.65),
            },
        ],
        unknown_segments: Vec::new(),
    };
    let future_blob = match encode_binary_chunk(&future_bin) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let future_preset = PluginPresetDocument {
        preset_id: "preset_future_v23".to_string(),
        preset_name: "未来版本母带预设".to_string(),
        plugin,
        schema_version: SchemaVersion::new(2, 3, 0),
        encoding: PayloadEncoding::HybridXmlWithBinaryBlob,
        parameters: future_params,
        xml_extra_nodes: vec![future_xml_node],
        binary_opaque_blob: Some(future_blob),
        forward_compat_bag: None,
    };

    let strict_req = MigrationRequest {
        target_version: SchemaVersion::new(2, 0, 0),
        forward_compat_policy: ForwardCompatPolicy::StrictMatchOnly,
        create_rollback_snapshot: false,
        validate_against_target_schema: true,
        promote_preserved_fields_on_upgrade: false,
    };
    assert!(matches!(
        PresetMigrationEngine::migrate_preset(&reg, &future_preset, &strict_req),
        Err(SchemaMigratorError::ForwardCompatRejected { .. })
    ));

    let preserve_req = MigrationRequest {
        target_version: SchemaVersion::new(2, 0, 0),
        forward_compat_policy: ForwardCompatPolicy::RejectNewerMajor,
        create_rollback_snapshot: false,
        validate_against_target_schema: true,
        promote_preserved_fields_on_upgrade: false,
    };
    let loaded_on_v20 =
        match PresetMigrationEngine::migrate_preset(&reg, &future_preset, &preserve_req) {
            Ok(o) => o,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
    assert_eq!(
        loaded_on_v20.status,
        CompatibilityStatus::ForwardCompatPreserved
    );
    assert!(loaded_on_v20.migrated_preset.forward_compat_bag.is_some());

    let xml_roundtrip = match loaded_on_v20.migrated_preset.to_xml_document() {
        Ok(x) => x,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let reparsed = match PluginPresetDocument::from_xml_document(&xml_roundtrip) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        reparsed.compute_fingerprint(),
        loaded_on_v20.migrated_preset.compute_fingerprint()
    );

    let upgrade_to_v21_req = MigrationRequest {
        target_version: SchemaVersion::new(2, 1, 0),
        forward_compat_policy: ForwardCompatPolicy::PreserveUnknownAndWarn,
        create_rollback_snapshot: false,
        validate_against_target_schema: true,
        promote_preserved_fields_on_upgrade: true,
    };
    let upgraded = match PresetMigrationEngine::migrate_preset(&reg, &reparsed, &upgrade_to_v21_req)
    {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        upgraded.migrated_preset.parameters.get("neural_warmth"),
        Some(&FieldValue::Float64(0.65))
    );
    if let Some(remaining_bag) = &upgraded.migrated_preset.forward_compat_bag {
        assert_eq!(
            remaining_bag
                .preserved_xml_attributes
                .get("ai_room_profile"),
            Some(&"abbey_hall".to_string())
        );
    } else {
        assert!(false, "未消费的未来字段应继续保留在兼容袋中");
    }
}

#[test]
fn test_downgrade_batch_audit_and_manifest_codec() {
    let reg = build_registry();
    let plugin = build_test_plugin_id();

    let mut p_v21 = BTreeMap::new();
    p_v21.insert("cutoff_hz".to_string(), FieldValue::Float64(800.0));
    p_v21.insert(
        "filter_topology".to_string(),
        FieldValue::Text("svf_lp12".to_string()),
    );
    p_v21.insert("oversampling_factor".to_string(), FieldValue::Int64(2));
    p_v21.insert("neural_warmth".to_string(), FieldValue::Float64(0.4));
    p_v21.insert("band_left".to_string(), FieldValue::Text("100".to_string()));
    p_v21.insert(
        "band_right".to_string(),
        FieldValue::Text("200".to_string()),
    );

    let doc_v21 = PluginPresetDocument {
        preset_id: "preset_down_01".to_string(),
        preset_name: "降级验证预设".to_string(),
        plugin: plugin.clone(),
        schema_version: SchemaVersion::new(2, 1, 0),
        encoding: PayloadEncoding::XmlDocument,
        parameters: p_v21,
        xml_extra_nodes: Vec::new(),
        binary_opaque_blob: None,
        forward_compat_bag: None,
    };

    let bad_doc = PluginPresetDocument {
        preset_id: "preset_bad_02".to_string(),
        preset_name: "缺失必填字段预设".to_string(),
        plugin,
        schema_version: SchemaVersion::new(2, 0, 0),
        encoding: PayloadEncoding::XmlDocument,
        parameters: BTreeMap::new(),
        xml_extra_nodes: Vec::new(),
        binary_opaque_blob: None,
        forward_compat_bag: None,
    };

    let req = MigrationRequest {
        target_version: SchemaVersion::new(2, 0, 0),
        forward_compat_policy: ForwardCompatPolicy::DropUnknownFields,
        create_rollback_snapshot: false,
        validate_against_target_schema: true,
        promote_preserved_fields_on_upgrade: false,
    };

    let summary = PresetMigrationEngine::batch_migrate_presets(
        &reg,
        &[doc_v21.clone(), bad_doc.clone()],
        &req,
        BatchFailurePolicy::BestEffortContinue,
    );
    assert_eq!(summary.total, 2);
    assert_eq!(summary.succeeded, 1);
    assert_eq!(summary.failed, 1);
    assert_eq!(summary.lossy_migrations, 1);

    let audit = match PresetMigrationEngine::audit_preset_compatibility(
        &reg,
        &bad_doc,
        SchemaVersion::new(2, 0, 0),
    ) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(!audit.is_valid);
    let report = format_audit_report(&audit);
    assert!(report.contains("预设兼容审计报告"));
    assert!(report.contains("不通过"));

    let manifest_records = vec![MigrationManifestRecord {
        preset_id: doc_v21.preset_id.clone(),
        plugin_key: doc_v21.plugin.canonical_key(),
        from_version: SchemaVersion::new(2, 1, 0),
        to_version: SchemaVersion::new(2, 0, 0),
        status: CompatibilityStatus::Downgraded,
        step_count: 1,
        fingerprint: doc_v21.compute_fingerprint(),
    }];
    let encoded_manifest = encode_migration_manifest(&manifest_records);
    let decoded_manifest = match decode_migration_manifest(&encoded_manifest) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(decoded_manifest, manifest_records);
    assert_eq!(CompatibilityStatus::Downgraded.label_zh(), "已完成降级迁移");

    let tampered_manifest = encoded_manifest.replace("downgraded", "upgraded");
    assert!(matches!(
        decode_migration_manifest(&tampered_manifest),
        Err(SchemaMigratorError::ChecksumMismatch { .. })
    ));
}

#[test]
fn test_cast_and_error_display_chinese() {
    let casted_int = match FieldValue::Float64(3.6).cast_to("ratio", FieldType::Int64) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(casted_int, FieldValue::Int64(4));

    let casted_bool = match FieldValue::Text("on".to_string()).cast_to("bypass", FieldType::Bool) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(casted_bool, FieldValue::Bool(true));

    let err = SchemaMigratorError::MigrationPathNotFound {
        plugin: "vst3:unbound_labs:eq".to_string(),
        from: "1.0.0".to_string(),
        to: "9.0.0".to_string(),
    };
    assert!(err.to_string().contains("缺少从版本"));
    assert!(PluginFormatKind::from_code("au").is_ok());
    assert!(PluginFormatKind::from_code("clap").is_ok());
    assert!(PluginFormatKind::from_code("lv2").is_ok());
    assert!(PluginFormatKind::from_code("native").is_ok());
    assert!(PluginFormatKind::from_code("unknown_fmt").is_err());
    assert!(PayloadEncoding::from_code("binary").is_ok());
    assert!(PayloadEncoding::from_code("invalid_enc").is_err());
    assert!(Endianness::from_wire_u8(2).is_err());
}
