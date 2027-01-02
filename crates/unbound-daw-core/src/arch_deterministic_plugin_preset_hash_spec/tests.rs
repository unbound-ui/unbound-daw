use std::collections::BTreeMap;

use super::{
    CompatibilityAction, CompatibilityPolicy, FloatNormalizationPolicy, MetadataDiffEntry,
    MigrationChain, MigrationOp, MigrationStep, ParameterDiffEntry, ParameterSpec, PresetHashError,
    PresetSchema, PresetSnapshot, PresetValue, PresetValueType, apply_diff, canonicalize_f64_bits,
    canonicalize_snapshot, diff_snapshots, fnv1a_64, siphash24_64, validate_and_reconcile_snapshot,
    verify_snapshot_digest,
};

fn build_eq_chain() -> Result<MigrationChain, PresetHashError> {
    let mut chain = MigrationChain::new("unbound.eq.pro");

    let schema_v1 = PresetSchema::new("unbound.eq.pro", 1)
        .with_parameter(ParameterSpec::required_float("cutoff_norm", 0.5, 0.0, 1.0))
        .with_parameter(ParameterSpec::required_float("gain_db", 0.0, -24.0, 24.0))
        .with_parameter(ParameterSpec {
            key: "hq_mode".to_string(),
            value_type: PresetValueType::Bool,
            default_value: PresetValue::Bool(false),
            required: true,
            deprecated: false,
            replacement_key: None,
            numeric_bounds: None,
            allowed_variants: Default::default(),
        });

    let schema_v2 = PresetSchema::new("unbound.eq.pro", 2)
        .with_parameter(ParameterSpec::required_float(
            "cutoff_hz",
            1000.0,
            20.0,
            20000.0,
        ))
        .with_parameter(ParameterSpec::required_float("gain_db", 0.0, -24.0, 24.0))
        .with_parameter(ParameterSpec::required_enum(
            "oversample_mode",
            "off",
            &["off", "x2", "x4"],
        ))
        .with_parameter(ParameterSpec::deprecated_alias(
            "legacy_wet",
            PresetValueType::Float,
            PresetValue::Float(1.0),
            Some("mix_ratio".to_string()),
        ))
        .with_parameter(ParameterSpec::required_float("mix_ratio", 1.0, 0.0, 1.0));

    let schema_v3 = PresetSchema::new("unbound.eq.pro", 3)
        .with_parameter(ParameterSpec::required_float(
            "cutoff_hz",
            1000.0,
            20.0,
            20000.0,
        ))
        .with_parameter(ParameterSpec::required_float("gain_db", 0.0, -18.0, 18.0))
        .with_parameter(ParameterSpec::required_enum(
            "oversample_mode",
            "standard",
            &["standard", "high", "ultra"],
        ))
        .with_parameter(ParameterSpec::required_float("mix_ratio", 1.0, 0.0, 1.0))
        .with_parameter(ParameterSpec::required_float("drive_amount", 0.0, 0.0, 1.0));

    chain.register_schema(schema_v1)?;
    chain.register_schema(schema_v2)?;
    chain.register_schema(schema_v3)?;

    chain.register_step(MigrationStep {
        from_version: 1,
        to_version: 2,
        description: "将归一化截止频率转换为赫兹并升级过采样模式".to_string(),
        operations: vec![
            MigrationOp::RenameParameter {
                from_key: "cutoff_norm".to_string(),
                to_key: "cutoff_hz".to_string(),
            },
            MigrationOp::LinearRescaleFloat {
                key: "cutoff_hz".to_string(),
                in_min: 0.0,
                in_max: 1.0,
                out_min: 20.0,
                out_max: 20000.0,
                clamp_output: true,
            },
            MigrationOp::RenameParameter {
                from_key: "hq_mode".to_string(),
                to_key: "oversample_mode".to_string(),
            },
            MigrationOp::ConvertBoolToEnum {
                key: "oversample_mode".to_string(),
                true_variant: "x2".to_string(),
                false_variant: "off".to_string(),
            },
            MigrationOp::AddParameterIfMissing {
                key: "mix_ratio".to_string(),
                default_value: PresetValue::Float(1.0),
            },
        ],
    })?;

    let mut enum_map = BTreeMap::new();
    enum_map.insert("off".to_string(), "standard".to_string());
    enum_map.insert("x2".to_string(), "high".to_string());
    enum_map.insert("x4".to_string(), "ultra".to_string());

    chain.register_step(MigrationStep {
        from_version: 2,
        to_version: 3,
        description: "收紧增益范围并映射过采样枚举与驱动默认值".to_string(),
        operations: vec![
            MigrationOp::ClampFloat {
                key: "gain_db".to_string(),
                min: -18.0,
                max: 18.0,
            },
            MigrationOp::MapEnumValue {
                key: "oversample_mode".to_string(),
                mapping: enum_map,
                fallback: Some("standard".to_string()),
            },
            MigrationOp::AddParameterIfMissing {
                key: "drive_amount".to_string(),
                default_value: PresetValue::Float(0.15),
            },
        ],
    })?;

    Ok(chain)
}

#[test]
fn canonical_hash_normalizes_negative_zero_and_nan_payloads() -> Result<(), PresetHashError> {
    let mut a = PresetSnapshot::new("unbound.synth.lead", 1, "暖音主奏");
    a.parameters
        .insert("detune".to_string(), PresetValue::Float(-0.0));
    a.parameters.insert(
        "probe".to_string(),
        PresetValue::Float(f64::from_bits(0x7ff8_0000_0000_0001)),
    );
    a.parameters.insert(
        "curve".to_string(),
        PresetValue::FloatArray(vec![-0.0, 1.0, f64::from_bits(0xfff8_0000_0000_0042)]),
    );

    let mut b = PresetSnapshot::new("unbound.synth.lead", 1, "暖音主奏");
    b.parameters.insert(
        "curve".to_string(),
        PresetValue::FloatArray(vec![0.0, 1.0, f64::NAN]),
    );
    b.parameters
        .insert("probe".to_string(), PresetValue::Float(f64::NAN));
    b.parameters
        .insert("detune".to_string(), PresetValue::Float(0.0));

    let canon_a = canonicalize_snapshot(&a, FloatNormalizationPolicy::CanonicalizeNanAndNegZero)?;
    let canon_b = canonicalize_snapshot(&b, FloatNormalizationPolicy::CanonicalizeNanAndNegZero)?;

    assert_eq!(canon_a.canonical_bytes, canon_b.canonical_bytes);
    assert_eq!(canon_a.digest, canon_b.digest);
    assert_eq!(canonicalize_f64_bits(-0.0), canonicalize_f64_bits(0.0));
    assert_eq!(
        canonicalize_f64_bits(f64::from_bits(0xfff8_0000_0000_0099)),
        canonicalize_f64_bits(f64::NAN)
    );
    assert_eq!(canon_a.digest.to_fnv1a_hex().len(), 16);
    assert_eq!(canon_a.digest.to_sip24_hex().len(), 16);
    assert!(canon_a.digest.to_composite_hex().starts_with("fnv1a:"));
    Ok(())
}

#[test]
fn reject_non_finite_float_policy_returns_chinese_error() {
    let mut snap = PresetSnapshot::new("unbound.comp", 1, "母带压缩");
    snap.parameters
        .insert("ratio".to_string(), PresetValue::Float(f64::INFINITY));

    let res = canonicalize_snapshot(&snap, FloatNormalizationPolicy::RejectNonFinite);
    assert_eq!(
        res,
        Err(PresetHashError::NonFiniteFloat {
            key: "ratio".to_string()
        })
    );
    if let Err(err) = res {
        assert!(err.to_string().contains("非有限浮点数"));
    }
}

#[test]
fn fnv1a_and_siphash24_reference_vectors_are_stable() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    let k0 = 0x0706_0504_0302_0100_u64;
    let k1 = 0x0f0e_0d0c_0b0a_0908_u64;
    let msg: [u8; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
    assert_eq!(siphash24_64(&msg, k0, k1), 0xa129_ca61_49be_45e5);
}

#[test]
fn deterministic_btreemap_key_order_is_insertion_independent() -> Result<(), PresetHashError> {
    let mut s1 = PresetSnapshot::new("unbound.reverb", 1, "音乐厅");
    s1.parameters
        .insert("z_wet".to_string(), PresetValue::Float(0.4));
    s1.parameters
        .insert("a_size".to_string(), PresetValue::Float(0.8));
    s1.parameters
        .insert("m_predelay".to_string(), PresetValue::Int(24));
    s1.tags.insert("hall".to_string());
    s1.tags.insert("ambient".to_string());
    s1.metadata
        .insert("author".to_string(), "工作室".to_string());
    s1.metadata.insert("bank".to_string(), "出厂".to_string());

    let mut s2 = PresetSnapshot::new("unbound.reverb", 1, "音乐厅");
    s2.parameters
        .insert("a_size".to_string(), PresetValue::Float(0.8));
    s2.parameters
        .insert("m_predelay".to_string(), PresetValue::Int(24));
    s2.parameters
        .insert("z_wet".to_string(), PresetValue::Float(0.4));
    s2.tags.insert("ambient".to_string());
    s2.tags.insert("hall".to_string());
    s2.metadata.insert("bank".to_string(), "出厂".to_string());
    s2.metadata
        .insert("author".to_string(), "工作室".to_string());

    let c1 = canonicalize_snapshot(&s1, FloatNormalizationPolicy::RejectNonFinite)?;
    let c2 = canonicalize_snapshot(&s2, FloatNormalizationPolicy::RejectNonFinite)?;
    assert_eq!(c1.digest, c2.digest);
    verify_snapshot_digest(&s2, FloatNormalizationPolicy::RejectNonFinite, c1.digest)?;
    Ok(())
}

#[test]
fn multi_step_migration_chain_and_receipt_verification_succeed() -> Result<(), PresetHashError> {
    let chain = build_eq_chain()?;

    let mut v1_preset = PresetSnapshot::new("unbound.eq.pro", 1, "人声空气感");
    v1_preset
        .parameters
        .insert("cutoff_norm".to_string(), PresetValue::Float(0.5));
    v1_preset
        .parameters
        .insert("gain_db".to_string(), PresetValue::Float(22.0));
    v1_preset
        .parameters
        .insert("hq_mode".to_string(), PresetValue::Bool(true));

    let (migrated, receipt) = chain.migrate(
        &v1_preset,
        3,
        CompatibilityPolicy::Strict,
        FloatNormalizationPolicy::RejectNonFinite,
    )?;

    assert_eq!(migrated.snapshot.schema_version, 3);
    assert_eq!(receipt.step_traces.len(), 2);
    assert!(receipt.compatibility_report.is_clean());
    assert_eq!(
        migrated.snapshot.parameters.get("cutoff_hz"),
        Some(&PresetValue::Float(10010.0))
    );
    assert_eq!(
        migrated.snapshot.parameters.get("gain_db"),
        Some(&PresetValue::Float(18.0))
    );
    assert_eq!(
        migrated.snapshot.parameters.get("oversample_mode"),
        Some(&PresetValue::EnumVariant("high".to_string()))
    );
    assert_eq!(
        migrated.snapshot.parameters.get("mix_ratio"),
        Some(&PresetValue::Float(1.0))
    );
    assert_eq!(
        migrated.snapshot.parameters.get("drive_amount"),
        Some(&PresetValue::Float(0.15))
    );

    chain.verify_receipt(
        &v1_preset,
        &migrated.snapshot,
        &receipt,
        FloatNormalizationPolicy::RejectNonFinite,
    )?;

    let mut tampered = migrated.snapshot.clone();
    tampered
        .parameters
        .insert("drive_amount".to_string(), PresetValue::Float(0.99));
    let verify_err = chain.verify_receipt(
        &v1_preset,
        &tampered,
        &receipt,
        FloatNormalizationPolicy::RejectNonFinite,
    );
    assert!(matches!(
        verify_err,
        Err(PresetHashError::DigestMismatch { .. })
    ));
    Ok(())
}

#[test]
fn compatibility_fallback_handles_missing_deprecated_clamped_and_unknown_params()
-> Result<(), PresetHashError> {
    let chain = build_eq_chain()?;
    let schema_v2 = match chain.schemas.get(&2) {
        Some(s) => s,
        None => return Err(PresetHashError::SchemaNotFound { version: 2 }),
    };

    let mut dirty = PresetSnapshot::new("unbound.eq.pro", 2, "旧版兼容预设");
    dirty
        .parameters
        .insert("cutoff_hz".to_string(), PresetValue::Float(50000.0));
    dirty
        .parameters
        .insert("legacy_wet".to_string(), PresetValue::Float(0.65));
    dirty
        .parameters
        .insert("unknown_knob".to_string(), PresetValue::Int(7));

    let strict_err = validate_and_reconcile_snapshot(
        &dirty,
        schema_v2,
        CompatibilityPolicy::Strict,
        FloatNormalizationPolicy::RejectNonFinite,
    );
    assert!(strict_err.is_err());

    let (reconciled, report) = validate_and_reconcile_snapshot(
        &dirty,
        schema_v2,
        CompatibilityPolicy::CompatibleFallback,
        FloatNormalizationPolicy::RejectNonFinite,
    )?;

    assert_eq!(
        reconciled.parameters.get("cutoff_hz"),
        Some(&PresetValue::Float(20000.0))
    );
    assert_eq!(
        reconciled.parameters.get("mix_ratio"),
        Some(&PresetValue::Float(0.65))
    );
    assert_eq!(
        reconciled.parameters.get("gain_db"),
        Some(&PresetValue::Float(0.0))
    );
    assert_eq!(
        reconciled.parameters.get("oversample_mode"),
        Some(&PresetValue::EnumVariant("off".to_string()))
    );
    assert!(!reconciled.parameters.contains_key("legacy_wet"));
    assert!(!reconciled.parameters.contains_key("unknown_knob"));

    assert!(
        report
            .actions
            .contains(&CompatibilityAction::RemappedDeprecated {
                old_key: "legacy_wet".to_string(),
                new_key: "mix_ratio".to_string(),
            })
    );
    assert!(
        report
            .actions
            .contains(&CompatibilityAction::DroppedUnknown {
                key: "unknown_knob".to_string(),
            })
    );
    assert!(
        report
            .actions
            .contains(&CompatibilityAction::ClampedNumeric {
                key: "cutoff_hz".to_string(),
                before: 50000.0,
                after: 20000.0,
            })
    );
    assert!(
        report
            .actions
            .contains(&CompatibilityAction::FilledMissingDefault {
                key: "gain_db".to_string(),
            })
    );
    Ok(())
}

#[test]
fn diff_and_apply_diff_roundtrip_and_epsilon_tolerance() -> Result<(), PresetHashError> {
    let mut base = PresetSnapshot::new("unbound.delay", 1, "乒乓延迟");
    base.parameters
        .insert("time_ms".to_string(), PresetValue::Float(250.0));
    base.parameters
        .insert("feedback".to_string(), PresetValue::Float(0.35));
    base.parameters
        .insert("ping_pong".to_string(), PresetValue::Bool(true));
    base.tags.insert("stereo".to_string());
    base.metadata.insert("author".to_string(), "甲".to_string());

    let mut target = PresetSnapshot::new("unbound.delay", 2, "乒乓延迟增强");
    target
        .parameters
        .insert("time_ms".to_string(), PresetValue::Float(250.00001));
    target
        .parameters
        .insert("feedback".to_string(), PresetValue::Float(0.55));
    target
        .parameters
        .insert("filter_hz".to_string(), PresetValue::Float(4200.0));
    target.tags.insert("stereo".to_string());
    target.tags.insert("sync".to_string());
    target
        .metadata
        .insert("author".to_string(), "乙".to_string());

    let strict_diff = diff_snapshots(
        &base,
        &target,
        FloatNormalizationPolicy::RejectNonFinite,
        0.0,
    )?;
    assert_eq!(strict_diff.changed_parameter_count(), 4);
    assert!(
        strict_diff
            .parameter_changes
            .contains(&ParameterDiffEntry::Added {
                key: "filter_hz".to_string(),
                value: PresetValue::Float(4200.0),
            })
    );
    assert!(
        strict_diff
            .parameter_changes
            .contains(&ParameterDiffEntry::Removed {
                key: "ping_pong".to_string(),
                value: PresetValue::Bool(true),
            })
    );
    assert!(
        strict_diff
            .metadata_changes
            .contains(&MetadataDiffEntry::Changed {
                key: "author".to_string(),
                before: "甲".to_string(),
                after: "乙".to_string(),
            })
    );

    let patched = apply_diff(
        &base,
        &strict_diff,
        FloatNormalizationPolicy::RejectNonFinite,
    )?;
    let target_canon = canonicalize_snapshot(&target, FloatNormalizationPolicy::RejectNonFinite)?;
    assert_eq!(patched.digest, target_canon.digest);
    assert_eq!(patched.snapshot, target_canon.snapshot);

    let tolerant_diff = diff_snapshots(
        &base,
        &target,
        FloatNormalizationPolicy::RejectNonFinite,
        1e-3,
    )?;
    assert_eq!(tolerant_diff.changed_parameter_count(), 3);
    Ok(())
}

#[test]
fn migration_chain_rejects_downgrade_missing_path_and_invalid_order() -> Result<(), PresetHashError>
{
    let mut chain = build_eq_chain()?;

    let downgrade = chain.plan_path(3, 1);
    assert_eq!(
        downgrade,
        Err(PresetHashError::DowngradeUnsupported {
            from_version: 3,
            to_version: 1,
        })
    );

    let missing_path = chain.plan_path(1, 5);
    assert_eq!(
        missing_path,
        Err(PresetHashError::MigrationPathNotFound {
            from_version: 1,
            to_version: 5,
        })
    );

    let invalid_order = chain.register_step(MigrationStep {
        from_version: 4,
        to_version: 4,
        description: "非法同版本步骤".to_string(),
        operations: Vec::new(),
    });
    assert_eq!(
        invalid_order,
        Err(PresetHashError::InvalidMigrationStepOrder {
            from_version: 4,
            to_version: 4,
        })
    );

    let duplicate_edge = chain.register_step(MigrationStep {
        from_version: 1,
        to_version: 3,
        description: "重复起始边".to_string(),
        operations: Vec::new(),
    });
    assert_eq!(
        duplicate_edge,
        Err(PresetHashError::DuplicateMigrationEdge {
            from_version: 1,
            to_version: 3,
        })
    );
    Ok(())
}

#[test]
fn convert_int_to_float_and_remove_parameter_ops_work() -> Result<(), PresetHashError> {
    let mut chain = MigrationChain::new("unbound.filter");
    chain.register_schema(
        PresetSchema::new("unbound.filter", 2).with_parameter(ParameterSpec::required_float(
            "resonance",
            0.5,
            0.0,
            1.0,
        )),
    )?;
    chain.register_step(MigrationStep {
        from_version: 1,
        to_version: 2,
        description: "整型共振转浮点并移除废弃字段".to_string(),
        operations: vec![
            MigrationOp::ConvertIntToFloat {
                key: "resonance".to_string(),
                scale: 0.01,
            },
            MigrationOp::RemoveParameter {
                key: "old_debug".to_string(),
            },
        ],
    })?;

    let mut snap = PresetSnapshot::new("unbound.filter", 1, "酸味滤波");
    snap.parameters
        .insert("resonance".to_string(), PresetValue::Int(75));
    snap.parameters.insert(
        "old_debug".to_string(),
        PresetValue::Text("trace".to_string()),
    );

    let (migrated, receipt) = chain.migrate(
        &snap,
        2,
        CompatibilityPolicy::Strict,
        FloatNormalizationPolicy::RejectNonFinite,
    )?;
    assert_eq!(
        migrated.snapshot.parameters.get("resonance"),
        Some(&PresetValue::Float(0.75))
    );
    assert!(!migrated.snapshot.parameters.contains_key("old_debug"));
    assert_eq!(receipt.step_traces[0].applied_ops, 2);
    Ok(())
}
