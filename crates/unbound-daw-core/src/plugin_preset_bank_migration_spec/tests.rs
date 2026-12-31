use super::*;

fn sample_spec(param_id: &str, min_value: f64, max_value: f64, default_value: f64) -> ParamSpec {
    ParamSpec {
        param_id: param_id.to_owned(),
        display_name: String::from("测试参数"),
        min_value,
        max_value,
        default_value,
        curve: ParamCurve::Linear,
        unit_label: String::from("无"),
        required: true,
    }
}

fn sample_bank_v1() -> Result<PresetBank, PresetBankError> {
    let mut params = BTreeMap::new();
    params.insert(String::from("cutoff"), 0.5);
    params.insert(String::from("res"), 0.25);
    params.insert(String::from("legacy_drive"), 0.8);
    let mut tags = BTreeSet::new();
    tags.insert(String::from("主音"));
    let mut macros = BTreeMap::new();
    macros.insert(1, String::from("cutoff"));
    let entry = PresetEntry {
        preset_id: String::from("lead-01"),
        name: String::from("温暖主音"),
        category: String::from("合成主音"),
        author: String::from("音频工程师"),
        params,
        tags,
        macro_assignments: macros,
        locked: false,
    };
    let mut presets = BTreeMap::new();
    presets.insert(entry.preset_id.clone(), entry);
    PresetBank::new(
        String::from("bank-synth-01"),
        String::from("com.unbound.synth"),
        BankSchemaVersion::new(1, 0, 0),
        presets,
        1,
    )
}

fn sample_plan_v1_to_v2(allow_lossy: bool, allow_clamp: bool) -> MigrationPlan {
    let mut target_schema = BTreeMap::new();
    target_schema.insert(
        String::from("filter_cutoff"),
        sample_spec("filter_cutoff", 20.0, 20000.0, 1000.0),
    );
    target_schema.insert(String::from("res"), sample_spec("res", 0.0, 1.0, 0.2));
    target_schema.insert(
        String::from("sat_amount"),
        sample_spec("sat_amount", 0.0, 1.0, 0.0),
    );
    MigrationPlan {
        plugin_id: String::from("com.unbound.synth"),
        from_version: BankSchemaVersion::new(1, 0, 0),
        to_version: BankSchemaVersion::new(2, 0, 0),
        rules: vec![
            ParamMappingRule {
                source_id: String::from("cutoff"),
                kind: ParamMappingKind::Rescale {
                    target_id: String::from("filter_cutoff"),
                    source_min: 0.0,
                    source_max: 1.0,
                    target_min: 20.0,
                    target_max: 20000.0,
                    clamp: true,
                },
            },
            ParamMappingRule {
                source_id: String::from("res"),
                kind: ParamMappingKind::Identity,
            },
            ParamMappingRule {
                source_id: String::from("legacy_drive"),
                kind: ParamMappingKind::DeprecatedDrop,
            },
        ],
        target_schema,
        allow_lossy_drop: allow_lossy,
        allow_out_of_range_clamp: allow_clamp,
    }
}

#[test]
fn migration_rescale_rename_default_and_macro_remap() -> Result<(), PresetBankError> {
    let bank = sample_bank_v1()?;
    let plan = sample_plan_v1_to_v2(true, false);
    let outcome = execute_bank_migration(&bank, &plan, "snap-v1", 1_700_000_000)?;

    assert_eq!(
        outcome.migrated_bank.schema_version,
        BankSchemaVersion::new(2, 0, 0)
    );
    assert_eq!(outcome.migrated_bank.revision, 2);
    assert!(outcome.report.is_compatible);
    assert_eq!(outcome.report.mapped_count, 2);
    assert_eq!(outcome.report.dropped_count, 1);
    assert_eq!(outcome.report.defaulted_count, 1);

    let preset = match outcome.migrated_bank.presets.get("lead-01") {
        Some(p) => p,
        None => {
            return Err(PresetBankError::InvalidIdentifier {
                field: "缺失预设"
            });
        }
    };
    let cutoff = match preset.params.get("filter_cutoff") {
        Some(v) => *v,
        None => {
            return Err(PresetBankError::InvalidIdentifier {
                field: "缺失参数"
            });
        }
    };
    assert!((cutoff - 10_010.0).abs() < 1e-6);
    assert_eq!(preset.params.get("sat_amount"), Some(&0.0));
    assert_eq!(
        preset.macro_assignments.get(&1).map(String::as_str),
        Some("filter_cutoff")
    );
    outcome.migrated_bank.verify_integrity()?;
    outcome.rollback_snapshot.verify()?;
    Ok(())
}

#[test]
fn disallow_lossy_drop_blocks_migration() -> Result<(), PresetBankError> {
    let bank = sample_bank_v1()?;
    let plan = sample_plan_v1_to_v2(false, false);
    let err = validate_migration_compatibility(&bank, &plan);
    assert!(matches!(
        err,
        Err(PresetBankError::DisallowedLossyDrop { .. })
    ));
    Ok(())
}

#[test]
fn out_of_range_policy_respects_clamp_flag() -> Result<(), PresetBankError> {
    let mut bank = sample_bank_v1()?;
    if let Some(entry) = bank.presets.get_mut("lead-01") {
        entry.params.insert(String::from("res"), 1.5);
    }
    bank.refresh_checksum();

    let strict_plan = sample_plan_v1_to_v2(true, false);
    assert!(matches!(
        validate_migration_compatibility(&bank, &strict_plan),
        Err(PresetBankError::DisallowedOutOfRange { .. })
    ));

    let clamp_plan = sample_plan_v1_to_v2(true, true);
    let report = validate_migration_compatibility(&bank, &clamp_plan)?;
    assert_eq!(report.clamped_count, 1);
    Ok(())
}

#[test]
fn rollback_snapshot_vault_restores_exact_bank() -> Result<(), PresetBankError> {
    let bank = sample_bank_v1()?;
    let plan = sample_plan_v1_to_v2(true, false);
    let outcome = execute_bank_migration(&bank, &plan, "snap-001", 100)?;

    let mut vault = SnapshotVault::with_capacity(2)?;
    vault.record(outcome.rollback_snapshot)?;
    assert_eq!(vault.len(), 1);
    assert_eq!(vault.verify_all()?, 1);

    let restored = vault.restore("snap-001")?;
    let diff = diff_preset_banks(&bank, &restored, 0.0)?;
    assert!(diff.is_identical());
    assert_eq!(bank.checksum_fnv64, restored.checksum_fnv64);
    Ok(())
}

#[test]
fn vault_evicts_oldest_when_capacity_reached() -> Result<(), PresetBankError> {
    let bank = sample_bank_v1()?;
    let mut vault = SnapshotVault::with_capacity(2)?;
    let s1 = RollbackSnapshot::capture(
        String::from("snap-a"),
        String::from("早期快照"),
        10,
        BankSchemaVersion::new(2, 0, 0),
        &bank,
    )?;
    let s2 = RollbackSnapshot::capture(
        String::from("snap-b"),
        String::from("中期快照"),
        20,
        BankSchemaVersion::new(2, 0, 0),
        &bank,
    )?;
    let s3 = RollbackSnapshot::capture(
        String::from("snap-c"),
        String::from("最新快照"),
        30,
        BankSchemaVersion::new(2, 0, 0),
        &bank,
    )?;
    vault.record(s1)?;
    vault.record(s2)?;
    vault.record(s3)?;
    assert_eq!(vault.len(), 2);
    assert_eq!(vault.list_ids(), vec!["snap-b", "snap-c"]);
    assert!(matches!(
        vault.restore("snap-a"),
        Err(PresetBankError::SnapshotNotFound { .. })
    ));
    Ok(())
}

#[test]
fn tampered_bank_and_snapshot_fail_integrity_check() -> Result<(), PresetBankError> {
    let mut bank = sample_bank_v1()?;
    let mut snap = RollbackSnapshot::capture(
        String::from("snap-tamper"),
        String::from("完整性验证"),
        50,
        BankSchemaVersion::new(2, 0, 0),
        &bank,
    )?;
    if let Some(entry) = bank.presets.get_mut("lead-01") {
        entry.params.insert(String::from("res"), 0.99);
    }
    assert!(matches!(
        bank.verify_integrity(),
        Err(PresetBankError::ChecksumMismatch { .. })
    ));
    snap.bank = bank;
    assert!(matches!(
        snap.verify(),
        Err(PresetBankError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn multi_step_migration_chain_executes_contiguously() -> Result<(), PresetBankError> {
    let bank = sample_bank_v1()?;
    let step1 = sample_plan_v1_to_v2(true, false);

    let mut target_v3 = BTreeMap::new();
    target_v3.insert(
        String::from("filter_cutoff"),
        sample_spec("filter_cutoff", 20.0, 20000.0, 1000.0),
    );
    target_v3.insert(
        String::from("resonance"),
        sample_spec("resonance", 0.0, 1.0, 0.2),
    );
    target_v3.insert(
        String::from("sat_amount"),
        sample_spec("sat_amount", 0.0, 1.0, 0.0),
    );
    let step2 = MigrationPlan {
        plugin_id: String::from("com.unbound.synth"),
        from_version: BankSchemaVersion::new(2, 0, 0),
        to_version: BankSchemaVersion::new(3, 0, 0),
        rules: vec![
            ParamMappingRule {
                source_id: String::from("filter_cutoff"),
                kind: ParamMappingKind::Identity,
            },
            ParamMappingRule {
                source_id: String::from("res"),
                kind: ParamMappingKind::Rename {
                    target_id: String::from("resonance"),
                },
            },
            ParamMappingRule {
                source_id: String::from("sat_amount"),
                kind: ParamMappingKind::Identity,
            },
        ],
        target_schema: target_v3,
        allow_lossy_drop: false,
        allow_out_of_range_clamp: false,
    };

    let chain = MigrationChain::new(vec![step1, step2])?;
    let outcome = chain.execute(&bank, "chain-01", 200)?;
    assert_eq!(
        outcome.migrated_bank.schema_version,
        BankSchemaVersion::new(3, 0, 0)
    );
    assert_eq!(
        outcome.rollback_snapshot.source_version,
        BankSchemaVersion::new(1, 0, 0)
    );
    let preset = match outcome.migrated_bank.presets.get("lead-01") {
        Some(p) => p,
        None => {
            return Err(PresetBankError::InvalidIdentifier {
                field: "缺失预设"
            });
        }
    };
    assert_eq!(preset.params.get("resonance"), Some(&0.25));
    Ok(())
}

#[test]
fn param_curves_roundtrip_and_non_contiguous_chain_rejected() -> Result<(), PresetBankError> {
    let curves = [
        ParamCurve::Linear,
        ParamCurve::Logarithmic,
        ParamCurve::Exponential,
    ];
    for curve in curves {
        let spec = ParamSpec {
            param_id: String::from("gain"),
            display_name: String::from("增益"),
            min_value: -24.0,
            max_value: 24.0,
            default_value: 0.0,
            curve,
            unit_label: String::from("分贝"),
            required: true,
        };
        let norm = spec.normalize(6.0)?;
        let raw = spec.denormalize(norm)?;
        assert!((raw - 6.0).abs() < 1e-5);
    }

    let step = sample_plan_v1_to_v2(true, false);
    assert!(matches!(
        MigrationChain::new(vec![step.clone(), step]),
        Err(PresetBankError::NonContiguousChain)
    ));
    Ok(())
}

#[test]
fn chinese_error_messages_contain_no_ascii_letters() {
    let errors = [
        PresetBankError::InvalidVersionRange,
        PresetBankError::IncompatiblePluginId,
        PresetBankError::InvalidSnapshotCapacity,
        PresetBankError::EmptyMigrationChain,
        PresetBankError::NonContiguousChain,
        PresetBankError::InvalidTolerance,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}
