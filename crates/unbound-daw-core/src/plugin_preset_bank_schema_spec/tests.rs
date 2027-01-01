use super::{
    MigrationOp, MigrationStep, ParamConstraint, ParamValue, ParamValueKind, PluginPresetSchema,
    PresetBank, PresetBankSchemaError, PresetEntry, PresetQuery, SchemaVersion, apply_migration,
    build_tag_index, compute_bank_fingerprint, normalize_tag, plan_migration_path, validate_bank,
    validate_schema,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_schema_v1() -> PluginPresetSchema {
    let mut params = BTreeMap::new();
    params.insert(
        "gain".to_string(),
        ParamConstraint {
            id: "gain".to_string(),
            kind: ParamValueKind::Float,
            min_value: -24.0,
            max_value: 24.0,
            default_value: ParamValue::Float(0.0),
            required: true,
            unit_label: "分贝".to_string(),
        },
    );
    params.insert(
        "bypass".to_string(),
        ParamConstraint {
            id: "bypass".to_string(),
            kind: ParamValueKind::Bool,
            min_value: 0.0,
            max_value: 1.0,
            default_value: ParamValue::Bool(false),
            required: true,
            unit_label: "".to_string(),
        },
    );
    let mut allowed_categories = BTreeSet::new();
    allowed_categories.insert("母带".to_string());
    allowed_categories.insert("人声".to_string());
    allowed_categories.insert("总线".to_string());

    PluginPresetSchema {
        schema_id: "eq-schema-v1".to_string(),
        plugin_id: "unbound.eq.pro".to_string(),
        version: SchemaVersion::v1_0_0(),
        params,
        allowed_categories,
        max_presets: 64,
        max_tags_per_preset: 8,
    }
}

fn make_schema_v2() -> PluginPresetSchema {
    let mut params = BTreeMap::new();
    params.insert(
        "output_gain".to_string(),
        ParamConstraint {
            id: "output_gain".to_string(),
            kind: ParamValueKind::Float,
            min_value: 0.0,
            max_value: 1.0,
            default_value: ParamValue::Float(0.5),
            required: true,
            unit_label: "归一化".to_string(),
        },
    );
    params.insert(
        "mode".to_string(),
        ParamConstraint {
            id: "mode".to_string(),
            kind: ParamValueKind::EnumIndex,
            min_value: 0.0,
            max_value: 3.0,
            default_value: ParamValue::EnumIndex(1),
            required: true,
            unit_label: "".to_string(),
        },
    );
    let mut allowed_categories = BTreeSet::new();
    allowed_categories.insert("母带处理".to_string());
    allowed_categories.insert("人声".to_string());

    PluginPresetSchema {
        schema_id: "eq-schema-v2".to_string(),
        plugin_id: "unbound.eq.pro".to_string(),
        version: SchemaVersion::v2_0_0(),
        params,
        allowed_categories,
        max_presets: 64,
        max_tags_per_preset: 8,
    }
}

fn make_preset(id: &str, name: &str, category: &str, tags: &[&str], gain: f64) -> PresetEntry {
    let mut tag_set = BTreeSet::new();
    for t in tags {
        tag_set.insert((*t).to_string());
    }
    let mut values = BTreeMap::new();
    values.insert("gain".to_string(), ParamValue::Float(gain));
    values.insert("bypass".to_string(), ParamValue::Bool(false));
    PresetEntry {
        id: id.to_string(),
        name: name.to_string(),
        author: "官方".to_string(),
        category: category.to_string(),
        tags: tag_set,
        is_factory: true,
        is_favorite: false,
        values,
        extra_notes: String::new(),
    }
}

fn make_bank_v1() -> PresetBank {
    let mut p2 = make_preset("p2", "Warm Vocal Air", "人声", &["warm", "vocal"], 3.0);
    p2.is_favorite = true;
    p2.is_factory = false;
    p2.author = "Alice".to_string();
    PresetBank {
        bank_id: "bank-eq-main".to_string(),
        plugin_id: "unbound.eq.pro".to_string(),
        display_name: "核心均衡预设库".to_string(),
        schema_version: SchemaVersion::v1_0_0(),
        presets: vec![
            make_preset("p1", "Clean Master Bus", "母带", &["clean", "master"], 0.0),
            p2,
            make_preset("p3", "Warm Master Glue", "母带", &["warm", "master"], -6.0),
        ],
        revision: 1,
    }
}

#[test]
fn validate_schema_and_bank_ok() -> Result<(), String> {
    let schema = make_schema_v1();
    validate_schema(&schema).map_err(|e| e.to_string())?;
    let bank = make_bank_v1();
    let report = validate_bank(&bank, &schema).map_err(|e| e.to_string())?;
    assert!(report.valid);
    assert_eq!(report.checked_presets, 3);
    assert_eq!(report.checked_params, 6);
    assert!(report.issues.is_empty());
    Ok(())
}

#[test]
fn validate_rejects_bad_schema_and_duplicates() {
    let mut bad_schema = make_schema_v1();
    bad_schema.version = SchemaVersion {
        major: 0,
        minor: 0,
        patch: 0,
    };
    assert_eq!(
        validate_schema(&bad_schema),
        Err(PresetBankSchemaError::InvalidSchemaVersion)
    );

    let mut bad_bounds = make_schema_v1();
    if let Some(c) = bad_bounds.params.get_mut("gain") {
        c.min_value = 10.0;
        c.max_value = 5.0;
    }
    assert!(matches!(
        validate_schema(&bad_bounds),
        Err(PresetBankSchemaError::InvalidParamBounds { .. })
    ));

    let schema = make_schema_v1();
    let mut dup_bank = make_bank_v1();
    dup_bank
        .presets
        .push(make_preset("p1", "Duplicate", "母带", &["clean"], 1.0));
    assert!(matches!(
        validate_bank(&dup_bank, &schema),
        Err(PresetBankSchemaError::DuplicatePresetId { .. })
    ));

    let mut mismatch = make_bank_v1();
    mismatch.plugin_id = "other.plugin".to_string();
    assert_eq!(
        validate_bank(&mismatch, &schema),
        Err(PresetBankSchemaError::PluginIdMismatch)
    );
}

#[test]
fn validate_reports_preset_level_issues() -> Result<(), String> {
    let schema = make_schema_v1();
    let mut bank = make_bank_v1();
    bank.presets[0]
        .values
        .insert("gain".to_string(), ParamValue::Float(99.0));
    bank.presets[1]
        .values
        .insert("unknown".to_string(), ParamValue::Bool(true));
    bank.presets[2].category = "未知分类".to_string();

    let report = validate_bank(&bank, &schema).map_err(|e| e.to_string())?;
    assert!(!report.valid);
    assert_eq!(report.issues.len(), 3);
    Ok(())
}

#[test]
fn deterministic_fingerprint_normalizes_order_and_zero() {
    let b1 = make_bank_v1();
    let mut b2 = make_bank_v1();
    b2.presets.reverse();
    if let Some(last) = b2.presets.last_mut() {
        last.values
            .insert("gain".to_string(), ParamValue::Float(-0.0));
    }
    assert_eq!(compute_bank_fingerprint(&b1), compute_bank_fingerprint(&b2));

    let mut b3 = make_bank_v1();
    b3.presets[0]
        .values
        .insert("gain".to_string(), ParamValue::Float(1.5));
    assert_ne!(compute_bank_fingerprint(&b1), compute_bank_fingerprint(&b3));
}

#[test]
fn migration_multi_hop_and_schema_check() -> Result<(), String> {
    let steps = vec![
        MigrationStep {
            from_version: SchemaVersion::v1_0_0(),
            to_version: SchemaVersion::v1_1_0(),
            description: "重命名增益并添加模式".to_string(),
            ops: vec![
                MigrationOp::RenameParam {
                    from: "gain".to_string(),
                    to: "output_gain".to_string(),
                },
                MigrationOp::AddParam {
                    id: "mode".to_string(),
                    default_value: ParamValue::EnumIndex(1),
                },
            ],
        },
        MigrationStep {
            from_version: SchemaVersion::v1_1_0(),
            to_version: SchemaVersion::v2_0_0(),
            description: "归一化增益并移除旁通".to_string(),
            ops: vec![
                MigrationOp::RescaleFloat {
                    id: "output_gain".to_string(),
                    from_min: -24.0,
                    from_max: 24.0,
                    to_min: 0.0,
                    to_max: 1.0,
                    clamp: true,
                },
                MigrationOp::RemoveParam {
                    id: "bypass".to_string(),
                },
                MigrationOp::RenameCategory {
                    from: "母带".to_string(),
                    to: "母带处理".to_string(),
                },
                MigrationOp::NormalizeTag {
                    from: "clean".to_string(),
                    to: "transparent".to_string(),
                },
            ],
        },
    ];

    let path = plan_migration_path(SchemaVersion::v1_0_0(), SchemaVersion::v2_0_0(), &steps)
        .map_err(|e| e.to_string())?;
    assert_eq!(path.len(), 2);

    let bank_v1 = make_bank_v1();
    let schema_v2 = make_schema_v2();
    let (bank_v2, summary) =
        apply_migration(&bank_v1, SchemaVersion::v2_0_0(), &steps, Some(&schema_v2))
            .map_err(|e| e.to_string())?;

    assert_eq!(bank_v2.schema_version, SchemaVersion::v2_0_0());
    assert_eq!(summary.applied_steps, 2);
    assert_eq!(summary.renamed_params, 3);
    assert_eq!(summary.added_params, 3);
    assert_eq!(summary.removed_params, 3);
    assert_eq!(summary.rescaled_values, 3);
    assert_eq!(bank_v2.presets[0].category, "母带处理");
    assert!(bank_v2.presets[0].tags.contains("transparent"));
    assert_eq!(
        bank_v2.presets[0].values.get("output_gain"),
        Some(&ParamValue::Float(0.5))
    );
    Ok(())
}

#[test]
fn migration_rejects_downgrade_missing_path_and_collision() {
    assert_eq!(
        plan_migration_path(SchemaVersion::v2_0_0(), SchemaVersion::v1_0_0(), &[]),
        Err(PresetBankSchemaError::MigrationDowngradeForbidden)
    );
    assert_eq!(
        plan_migration_path(SchemaVersion::v1_0_0(), SchemaVersion::v2_0_0(), &[]),
        Err(PresetBankSchemaError::MigrationPathMissing)
    );

    let steps = vec![MigrationStep {
        from_version: SchemaVersion::v1_0_0(),
        to_version: SchemaVersion::v1_1_0(),
        description: "冲突测试".to_string(),
        ops: vec![MigrationOp::RenameParam {
            from: "gain".to_string(),
            to: "bypass".to_string(),
        }],
    }];
    let bank = make_bank_v1();
    assert!(matches!(
        apply_migration(&bank, SchemaVersion::v1_1_0(), &steps, None),
        Err(PresetBankSchemaError::MigrationRenameCollision { .. })
    ));
}

#[test]
fn tag_index_query_related_and_mutation() -> Result<(), String> {
    let bank = make_bank_v1();
    let mut index = build_tag_index(&bank).map_err(|e| e.to_string())?;
    let stats = index.stats();
    assert_eq!(stats.preset_count, 3);
    assert_eq!(stats.unique_tags, 4);
    assert_eq!(stats.favorite_count, 1);
    assert_eq!(stats.factory_count, 2);

    let mut q = PresetQuery::empty();
    q.required_tags.insert("warm".to_string());
    assert_eq!(index.query(&q), vec!["p2".to_string(), "p3".to_string()]);

    q.category = Some("母带".to_string());
    assert_eq!(index.query(&q), vec!["p3".to_string()]);

    let mut fav_q = PresetQuery::empty();
    fav_q.only_favorites = true;
    fav_q.text_keyword = Some("vocal".to_string());
    assert_eq!(index.query(&fav_q), vec!["p2".to_string()]);

    let mut exclude_q = PresetQuery::empty();
    exclude_q.excluded_tags.insert("clean".to_string());
    assert_eq!(
        index.query(&exclude_q),
        vec!["p2".to_string(), "p3".to_string()]
    );

    let related = index.related_tags("warm", 5);
    assert_eq!(
        related,
        vec![("master".to_string(), 1), ("vocal".to_string(), 1)]
    );

    let counts = index.tag_counts();
    assert_eq!(counts.get("warm"), Some(&2));
    assert_eq!(counts.get("master"), Some(&2));

    assert!(index.remove_preset("p2"));
    assert!(!index.remove_preset("missing"));
    assert_eq!(index.stats().preset_count, 2);
    assert!(normalize_tag("Bad/Tag").is_err());
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_without_ascii_letters() {
    let errors = vec![
        PresetBankSchemaError::InvalidIdentifier {
            field: "a".to_string(),
        },
        PresetBankSchemaError::InvalidName {
            field: "a".to_string(),
        },
        PresetBankSchemaError::InvalidTag {
            value: "a".to_string(),
        },
        PresetBankSchemaError::InvalidSchemaVersion,
        PresetBankSchemaError::UnsupportedVersionRange,
        PresetBankSchemaError::PluginIdMismatch,
        PresetBankSchemaError::SchemaVersionMismatch,
        PresetBankSchemaError::DuplicatePresetId {
            preset_id: "a".to_string(),
        },
        PresetBankSchemaError::DuplicateParamId {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::InvalidParamBounds {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::InvalidParamType {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::ParamOutOfRange {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::ParamNotFinite {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::MissingRequiredParam {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::UnknownParam {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::UnknownCategory {
            category: "a".to_string(),
        },
        PresetBankSchemaError::TooManyPresets,
        PresetBankSchemaError::TooManyTags {
            preset_id: "a".to_string(),
        },
        PresetBankSchemaError::NotesTooLong {
            preset_id: "a".to_string(),
        },
        PresetBankSchemaError::MigrationDowngradeForbidden,
        PresetBankSchemaError::MigrationPathMissing,
        PresetBankSchemaError::MigrationRenameCollision {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::MigrationInvalidScale {
            param_id: "a".to_string(),
        },
        PresetBankSchemaError::MigrationStepInvalid,
        PresetBankSchemaError::PresetNotFound {
            preset_id: "a".to_string(),
        },
        PresetBankSchemaError::EmptyBankId,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}
