use std::collections::BTreeMap;

use super::{
    ChunkFieldDef, ChunkSchema, ChunkSnapshot, ChunkVersion, FieldKind, FieldValue,
    MigrateSpecError, MigrationChain, MigrationStepOp, MigrationStepSpec, StateChunk,
    backfill_defaults, execute_migration_safe, rollback_migration_safe,
};

fn sample_chain() -> MigrationChain {
    MigrationChain {
        plugin_id: "org.unbound.comp".to_string(),
        steps: vec![
            MigrationStepSpec {
                step_id: "v1_0_0_to_v1_1_0".to_string(),
                from_version: ChunkVersion::new(1, 0, 0),
                to_version: ChunkVersion::new(1, 1, 0),
                reversible: true,
                ops: vec![
                    MigrationStepOp::RenameField {
                        from_key: "thresh".to_string(),
                        to_key: "threshold_db".to_string(),
                    },
                    MigrationStepOp::AddDefault {
                        key: "knee_db".to_string(),
                        value: FieldValue::Float(3.0),
                    },
                ],
                rollback_ops: vec![],
            },
            MigrationStepSpec {
                step_id: "v1_1_0_to_v2_0_0".to_string(),
                from_version: ChunkVersion::new(1, 1, 0),
                to_version: ChunkVersion::new(2, 0, 0),
                reversible: true,
                ops: vec![
                    MigrationStepOp::ScaleNumeric {
                        key: "threshold_db".to_string(),
                        factor: 1.0,
                        offset: -2.0,
                    },
                    MigrationStepOp::ClampInt {
                        key: "ratio_mode".to_string(),
                        min: 1,
                        max: 4,
                    },
                    MigrationStepOp::CoerceTextDefault {
                        key: "preset_label".to_string(),
                        fallback: "默认压缩".to_string(),
                    },
                ],
                rollback_ops: vec![MigrationStepOp::ScaleNumeric {
                    key: "threshold_db".to_string(),
                    factor: 1.0,
                    offset: 2.0,
                }],
            },
        ],
    }
}

fn target_schema_v2() -> ChunkSchema {
    let mut fields = BTreeMap::new();
    fields.insert(
        "threshold_db".to_string(),
        ChunkFieldDef {
            key: "threshold_db".to_string(),
            kind: FieldKind::Float,
            required: true,
            default_value: Some(FieldValue::Float(-12.0)),
            min_version: ChunkVersion::new(1, 0, 0),
            deprecated_at: None,
        },
    );
    fields.insert(
        "knee_db".to_string(),
        ChunkFieldDef {
            key: "knee_db".to_string(),
            kind: FieldKind::Float,
            required: false,
            default_value: Some(FieldValue::Float(3.0)),
            min_version: ChunkVersion::new(1, 1, 0),
            deprecated_at: None,
        },
    );
    fields.insert(
        "ratio_mode".to_string(),
        ChunkFieldDef {
            key: "ratio_mode".to_string(),
            kind: FieldKind::Int,
            required: true,
            default_value: Some(FieldValue::Int(2)),
            min_version: ChunkVersion::new(1, 0, 0),
            deprecated_at: None,
        },
    );
    fields.insert(
        "preset_label".to_string(),
        ChunkFieldDef {
            key: "preset_label".to_string(),
            kind: FieldKind::Text,
            required: true,
            default_value: Some(FieldValue::Text("默认压缩".to_string())),
            min_version: ChunkVersion::new(2, 0, 0),
            deprecated_at: None,
        },
    );
    fields.insert(
        "bypass".to_string(),
        ChunkFieldDef {
            key: "bypass".to_string(),
            kind: FieldKind::Bool,
            required: false,
            default_value: Some(FieldValue::Bool(false)),
            min_version: ChunkVersion::new(2, 0, 0),
            deprecated_at: None,
        },
    );
    ChunkSchema {
        plugin_id: "org.unbound.comp".to_string(),
        version: ChunkVersion::new(2, 0, 0),
        fields,
    }
}

#[test]
fn migrate_chain_and_backfill_succeeds() {
    let mut initial_fields = BTreeMap::new();
    initial_fields.insert("thresh".to_string(), FieldValue::Float(-10.0));
    initial_fields.insert("ratio_mode".to_string(), FieldValue::Int(9));
    initial_fields.insert(
        "preset_label".to_string(),
        FieldValue::Text("   ".to_string()),
    );
    let chunk = StateChunk::new_sealed(
        "org.unbound.comp".to_string(),
        ChunkVersion::new(1, 0, 0),
        initial_fields,
    )
    .ok();
    assert!(chunk.is_some());
    let Some(chunk) = chunk else {
        return;
    };
    let chain = sample_chain();
    let schema = target_schema_v2();
    let res = execute_migration_safe(&chunk, &chain, &schema);
    assert!(res.is_ok());
    let Ok((migrated, snapshot, report)) = res else {
        return;
    };
    assert_eq!(migrated.version, ChunkVersion::new(2, 0, 0));
    assert_eq!(
        migrated.fields.get("threshold_db"),
        Some(&FieldValue::Float(-12.0))
    );
    assert_eq!(
        migrated.fields.get("knee_db"),
        Some(&FieldValue::Float(3.0))
    );
    assert_eq!(migrated.fields.get("ratio_mode"), Some(&FieldValue::Int(4)));
    assert_eq!(
        migrated.fields.get("preset_label"),
        Some(&FieldValue::Text("默认压缩".to_string()))
    );
    assert_eq!(
        migrated.fields.get("bypass"),
        Some(&FieldValue::Bool(false))
    );
    assert!(migrated.verify_integrity().is_ok());
    assert!(snapshot.verify().is_ok());
    assert_eq!(report.applied_steps.len(), 2);
    assert_eq!(report.backfilled_keys, vec!["bypass".to_string()]);
    assert_eq!(
        report.renamed_pairs,
        vec![("thresh".to_string(), "threshold_db".to_string())]
    );
    assert!(report.rollback_available);
    assert_ne!(report.audit_digest, 0);
}

#[test]
fn rollback_restores_exact_original_chunk() {
    let mut initial_fields = BTreeMap::new();
    initial_fields.insert("thresh".to_string(), FieldValue::Float(-8.0));
    initial_fields.insert("ratio_mode".to_string(), FieldValue::Int(3));
    let Ok(chunk) = StateChunk::new_sealed(
        "org.unbound.comp".to_string(),
        ChunkVersion::new(1, 0, 0),
        initial_fields,
    ) else {
        assert!(false);
        return;
    };
    let chain = sample_chain();
    let schema = target_schema_v2();
    let Ok((migrated, snapshot, _)) = execute_migration_safe(&chunk, &chain, &schema) else {
        assert!(false);
        return;
    };
    let restored = rollback_migration_safe(&migrated, &snapshot, &chain);
    assert_eq!(restored, Ok(chunk));
}

#[test]
fn rollback_rejects_irreversible_step() {
    let mut initial_fields = BTreeMap::new();
    initial_fields.insert("thresh".to_string(), FieldValue::Float(-6.0));
    initial_fields.insert("ratio_mode".to_string(), FieldValue::Int(2));
    let Ok(chunk) = StateChunk::new_sealed(
        "org.unbound.comp".to_string(),
        ChunkVersion::new(1, 0, 0),
        initial_fields,
    ) else {
        assert!(false);
        return;
    };
    let mut chain = sample_chain();
    chain.steps[1].reversible = false;
    let schema = target_schema_v2();
    let Ok((migrated, snapshot, report)) = execute_migration_safe(&chunk, &chain, &schema) else {
        assert!(false);
        return;
    };
    assert!(!report.rollback_available);
    let err = rollback_migration_safe(&migrated, &snapshot, &chain);
    assert!(matches!(
        err,
        Err(MigrateSpecError::IrreversibleStep { .. })
    ));
}

#[test]
fn chain_validation_rejects_duplicate_and_broken_path() {
    let mut dup_chain = sample_chain();
    dup_chain.steps.push(dup_chain.steps[0].clone());
    assert!(matches!(
        dup_chain.validate(),
        Err(MigrateSpecError::DuplicateStepId { .. })
    ));

    let broken_chain = MigrationChain {
        plugin_id: "org.unbound.comp".to_string(),
        steps: vec![sample_chain().steps[0].clone()],
    };
    let path_err = broken_chain.plan_path(ChunkVersion::new(1, 0, 0), ChunkVersion::new(2, 0, 0));
    assert!(matches!(
        path_err,
        Err(MigrateSpecError::BrokenMigrationPath { .. })
    ));
}

#[test]
fn backfill_rejects_missing_required_and_type_mismatch() {
    let mut schema = target_schema_v2();
    schema.fields.insert(
        "mandatory_tag".to_string(),
        ChunkFieldDef {
            key: "mandatory_tag".to_string(),
            kind: FieldKind::Text,
            required: true,
            default_value: None,
            min_version: ChunkVersion::new(2, 0, 0),
            deprecated_at: None,
        },
    );
    let Ok(mut chunk) = StateChunk::new_sealed(
        "org.unbound.comp".to_string(),
        ChunkVersion::new(2, 0, 0),
        BTreeMap::new(),
    ) else {
        assert!(false);
        return;
    };
    let missing_err = backfill_defaults(&mut chunk, &schema);
    assert!(matches!(
        missing_err,
        Err(MigrateSpecError::MissingRequiredField { .. })
    ));

    let mut bad_fields = BTreeMap::new();
    bad_fields.insert("ratio_mode".to_string(), FieldValue::Bool(true));
    let Ok(mut bad_chunk) = StateChunk::new_sealed(
        "org.unbound.comp".to_string(),
        ChunkVersion::new(2, 0, 0),
        bad_fields,
    ) else {
        assert!(false);
        return;
    };
    let mismatch_err = backfill_defaults(&mut bad_chunk, &target_schema_v2());
    assert!(matches!(
        mismatch_err,
        Err(MigrateSpecError::FieldTypeMismatch { .. })
    ));
}

#[test]
fn checksum_detects_tampered_chunk_and_snapshot() {
    let mut fields = BTreeMap::new();
    fields.insert("gain".to_string(), FieldValue::Float(1.5));
    let Ok(mut chunk) = StateChunk::new_sealed(
        "org.unbound.comp".to_string(),
        ChunkVersion::new(1, 0, 0),
        fields,
    ) else {
        assert!(false);
        return;
    };
    let Ok(mut snap) =
        ChunkSnapshot::capture(&chunk, ChunkVersion::new(2, 0, 0), "测试快照".to_string())
    else {
        assert!(false);
        return;
    };
    chunk
        .fields
        .insert("gain".to_string(), FieldValue::Float(9.9));
    assert!(matches!(
        chunk.verify_integrity(),
        Err(MigrateSpecError::ChecksumMismatch { .. })
    ));
    snap.snapshot_checksum ^= 1;
    assert!(matches!(
        snap.verify(),
        Err(MigrateSpecError::ChecksumMismatch { .. })
    ));
}

#[test]
fn lossy_reversible_step_requires_rollback_ops_and_chinese_errors() {
    let bad_step = MigrationStepSpec {
        step_id: "drop_legacy".to_string(),
        from_version: ChunkVersion::new(1, 0, 0),
        to_version: ChunkVersion::new(1, 1, 0),
        reversible: true,
        ops: vec![MigrationStepOp::RemoveField {
            key: "legacy".to_string(),
        }],
        rollback_ops: vec![],
    };
    let err = bad_step.validate();
    assert!(matches!(
        err,
        Err(MigrateSpecError::MissingRollbackOperations { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("可逆步骤"));
        assert!(msg.contains("回滚操作"));
    }
    let non_finite = FieldValue::Float(f64::NAN).validate_finite("gain");
    assert!(matches!(
        non_finite,
        Err(MigrateSpecError::NonFiniteValue { .. })
    ));
    assert!(ChunkVersion::new(1, 2, 0).is_compatible_with(ChunkVersion::new(1, 5, 1)));
    assert!(!ChunkVersion::new(1, 2, 0).is_compatible_with(ChunkVersion::new(2, 0, 0)));
}
