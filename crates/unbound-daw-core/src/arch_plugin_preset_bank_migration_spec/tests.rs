use std::collections::{BTreeMap, BTreeSet};

use super::{
    BankMigrationEngine, BankMigrationPolicy, CurveKind, ExtensionFieldRecord,
    ExtensionPreservePolicy, MigrationDag, MigrationSpecError, MigrationStep, NormalizedRange,
    ParamTransformRule, ParamValue, PluginFormatKind, PluginSchemaId, PresetBank, PresetSnapshot,
    RollbackMode, RollbackScope, SchemaVersion, float_epsilon, max_bank_presets, max_dag_hops,
    max_extension_bytes,
};

fn demo_schema() -> Result<PluginSchemaId, String> {
    PluginSchemaId::new("unbound_audio", "velvet_synth", PluginFormatKind::Clap)
        .map_err(|e| e.to_string())
}

fn build_standard_dag() -> Result<MigrationDag, String> {
    let schema = demo_schema()?;
    let mut dag = MigrationDag::new(schema).map_err(|e| e.to_string())?;

    let v100 = SchemaVersion::new(1, 0, 0);
    let v110 = SchemaVersion::new(1, 1, 0);
    let v200 = SchemaVersion::new(2, 0, 0);

    let src_freq = NormalizedRange::new(20.0, 20000.0, CurveKind::Logarithmic)?;
    let dst_freq = NormalizedRange::new(10.0, 24000.0, CurveKind::Logarithmic)?;

    let mut mode_map = BTreeMap::new();
    mode_map.insert(0, 10);
    mode_map.insert(1, 20);
    mode_map.insert(2, 30);

    let mut req_v1 = BTreeSet::new();
    req_v1.insert("cutoff_hz".to_string());

    let step_100_110 = MigrationStep {
        step_id: "step_v100_to_v110".to_string(),
        from_version: v100,
        to_version: v110,
        cost_weight: 2,
        is_lossless: true,
        rules: vec![
            ParamTransformRule::RenameOnly {
                from_id: "reso".to_string(),
                to_id: "filter_resonance".to_string(),
            },
            ParamTransformRule::RemapNormalizedRange {
                from_id: "cutoff_hz".to_string(),
                to_id: "filter_cutoff".to_string(),
                source_range: src_freq,
                target_range: dst_freq,
                clamp_overflow: true,
            },
            ParamTransformRule::SteppedLookupTable {
                from_id: "osc_mode".to_string(),
                to_id: "osc_waveform".to_string(),
                mapping: mode_map,
                fallback: Some(10),
            },
        ],
        required_params: req_v1,
        extension_policy: ExtensionPreservePolicy::WarnAndPassthrough,
    };

    let mut req_v11 = BTreeSet::new();
    req_v11.insert("filter_cutoff".to_string());

    let step_110_200 = MigrationStep {
        step_id: "step_v110_to_v200".to_string(),
        from_version: v110,
        to_version: v200,
        cost_weight: 3,
        is_lossless: true,
        rules: vec![
            ParamTransformRule::InjectDefault {
                param_id: "oversample_factor".to_string(),
                default_value: ParamValue::Stepped(2),
                overwrite_existing: false,
            },
            ParamTransformRule::DeprecateToExtension {
                from_id: "legacy_warmth".to_string(),
                extension_key: "ext_legacy_warmth".to_string(),
                schema_tag: "v1_warmth_blob".to_string(),
            },
        ],
        required_params: req_v11,
        extension_policy: ExtensionPreservePolicy::VerbatimPassthrough,
    };

    let step_direct_lossy = MigrationStep {
        step_id: "step_v100_to_v200_fast".to_string(),
        from_version: v100,
        to_version: v200,
        cost_weight: 1,
        is_lossless: false,
        rules: vec![ParamTransformRule::RenameOnly {
            from_id: "cutoff_hz".to_string(),
            to_id: "filter_cutoff".to_string(),
        }],
        required_params: BTreeSet::new(),
        extension_policy: ExtensionPreservePolicy::VerbatimPassthrough,
    };

    dag.add_step(step_100_110).map_err(|e| e.to_string())?;
    dag.add_step(step_110_200).map_err(|e| e.to_string())?;
    dag.add_step(step_direct_lossy).map_err(|e| e.to_string())?;
    Ok(dag)
}

fn make_v100_preset(
    preset_id: &str,
    slot: u32,
    include_cutoff: bool,
) -> Result<PresetSnapshot, String> {
    let schema = demo_schema()?;
    let mut params = BTreeMap::new();
    if include_cutoff {
        params.insert("cutoff_hz".to_string(), ParamValue::Normalized(0.5));
    }
    params.insert("reso".to_string(), ParamValue::Normalized(0.35));
    params.insert("osc_mode".to_string(), ParamValue::Stepped(1));
    params.insert("legacy_warmth".to_string(), ParamValue::Normalized(0.75));

    let mut exts = BTreeMap::new();
    let vendor_ext = ExtensionFieldRecord::new(
        "vendor_macro_curve",
        "third_party_v3",
        vec![0xde, 0xad, 0xbe, 0xef, 0x01, 0x02],
        SchemaVersion::new(3, 1, 0),
    )
    .map_err(|e| e.to_string())?;
    exts.insert("vendor_macro_curve".to_string(), vendor_ext);

    PresetSnapshot::new(
        preset_id,
        format!("预设_{}", preset_id),
        slot,
        schema,
        SchemaVersion::new(1, 0, 0),
        params,
        exts,
    )
    .map_err(|e| e.to_string())
}

fn atomic_policy(dry_run: bool) -> BankMigrationPolicy {
    BankMigrationPolicy {
        rollback_mode: RollbackMode::AtomicAllOrNothing,
        require_lossless: true,
        dry_run,
        verify_post_checksums: true,
    }
}

#[test]
fn test_version_parsing_and_constants() -> Result<(), String> {
    let parsed = SchemaVersion::parse("2.14.7").map_err(|e| e.to_string())?;
    assert_eq!(parsed, SchemaVersion::new(2, 14, 7));
    assert_eq!(parsed.to_string(), "2.14.7");
    assert!(SchemaVersion::new(1, 0, 0).is_forward_compatible_with(&parsed));
    assert!(matches!(
        SchemaVersion::parse("1.2"),
        Err(MigrationSpecError::InvalidInput(_))
    ));
    assert!(max_dag_hops() >= 16);
    assert!(max_bank_presets() >= 1024);
    assert!(max_extension_bytes() >= 4096);
    assert!(float_epsilon() > 0.0);
    Ok(())
}

#[test]
fn test_normalized_range_curves_roundtrip() -> Result<(), String> {
    let curves = [
        (CurveKind::Linear, -24.0, 24.0),
        (CurveKind::Logarithmic, 20.0, 20000.0),
        (CurveKind::Exponential, 0.0, 100.0),
    ];
    for (curve, min_v, max_v) in curves {
        let range = NormalizedRange::new(min_v, max_v, curve)?;
        for sample in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let phys = range.denormalize(sample)?;
            let back = range.normalize(phys, false)?;
            assert!((back - sample).abs() < 1e-6, "归一化曲线往返误差超限");
        }
    }
    assert!(NormalizedRange::new(0.0, 1000.0, CurveKind::Logarithmic).is_err());
    Ok(())
}

#[test]
fn test_dag_acyclic_and_lossless_path_selection() -> Result<(), String> {
    let dag = build_standard_dag()?;
    let report = dag.validate_acyclic().map_err(|e| e.to_string())?;
    assert_eq!(report.version_count, 3);
    assert_eq!(report.edge_count, 3);
    assert_eq!(report.lossless_edge_count, 2);
    assert_eq!(report.root_versions, vec![SchemaVersion::new(1, 0, 0)]);
    assert_eq!(report.terminal_versions, vec![SchemaVersion::new(2, 0, 0)]);

    let fastest = dag
        .plan_path(
            SchemaVersion::new(1, 0, 0),
            SchemaVersion::new(2, 0, 0),
            false,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(fastest.hop_count(), 1);
    assert_eq!(fastest.total_cost, 1);
    assert!(!fastest.all_lossless);

    let lossless = dag
        .plan_path(
            SchemaVersion::new(1, 0, 0),
            SchemaVersion::new(2, 0, 0),
            true,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(lossless.hop_count(), 2);
    assert_eq!(lossless.total_cost, 5);
    assert!(lossless.all_lossless);
    Ok(())
}

#[test]
fn test_dag_cycle_detection() -> Result<(), String> {
    let schema = demo_schema()?;
    let mut dag = MigrationDag::new(schema).map_err(|e| e.to_string())?;
    let v1 = SchemaVersion::new(1, 0, 0);
    let v2 = SchemaVersion::new(2, 0, 0);

    dag.add_step(MigrationStep {
        step_id: "forward_1_2".to_string(),
        from_version: v1,
        to_version: v2,
        cost_weight: 1,
        is_lossless: true,
        rules: Vec::new(),
        required_params: BTreeSet::new(),
        extension_policy: ExtensionPreservePolicy::VerbatimPassthrough,
    })
    .map_err(|e| e.to_string())?;

    dag.add_step_for_cycle_audit(MigrationStep {
        step_id: "backward_2_1".to_string(),
        from_version: v2,
        to_version: v1,
        cost_weight: 1,
        is_lossless: true,
        rules: Vec::new(),
        required_params: BTreeSet::new(),
        extension_policy: ExtensionPreservePolicy::VerbatimPassthrough,
    })
    .map_err(|e| e.to_string())?;

    assert!(matches!(
        dag.validate_acyclic(),
        Err(MigrationSpecError::CycleDetected(_))
    ));
    Ok(())
}

#[test]
fn test_single_preset_multihop_migration_and_extension_fidelity() -> Result<(), String> {
    let dag = build_standard_dag()?;
    let preset = make_v100_preset("lead_01", 0, true)?;
    let orig_ext_fp = preset.extension_fingerprints();

    let (migrated, receipt) = dag
        .migrate_preset(&preset, SchemaVersion::new(2, 0, 0), true)
        .map_err(|e| e.to_string())?;

    assert_eq!(migrated.schema_version, SchemaVersion::new(2, 0, 0));
    assert_eq!(receipt.hops_executed, 2);
    assert!(receipt.all_lossless);
    assert_eq!(receipt.preserved_extension_count, 1);
    assert_eq!(receipt.total_extension_count, 2);
    assert!(migrated.verify_checksum().is_ok());

    assert_eq!(
        migrated.parameters.get("filter_resonance"),
        Some(&ParamValue::Normalized(0.35))
    );
    assert_eq!(
        migrated.parameters.get("osc_waveform"),
        Some(&ParamValue::Stepped(20))
    );
    assert_eq!(
        migrated.parameters.get("oversample_factor"),
        Some(&ParamValue::Stepped(2))
    );

    let after_fp = migrated.extension_fingerprints();
    for (key, fp) in orig_ext_fp {
        assert_eq!(after_fp.get(&key), Some(&fp));
    }
    assert!(
        migrated
            .unknown_extensions
            .contains_key("ext_legacy_warmth")
    );
    Ok(())
}

#[test]
fn test_bank_atomic_migration_success_and_dry_run() -> Result<(), String> {
    let dag = build_standard_dag()?;
    let schema = demo_schema()?;
    let p1 = make_v100_preset("bass_01", 0, true)?;
    let p2 = make_v100_preset("pad_02", 1, true)?;

    let mut bank = PresetBank::new(
        "factory_bank_a",
        "出厂主音色库",
        schema,
        SchemaVersion::new(1, 0, 0),
        vec![p1, p2],
    )
    .map_err(|e| e.to_string())?;

    let engine = BankMigrationEngine::new(&dag);
    let baseline_checksum = bank.bank_checksum;

    let dry_report = engine
        .migrate_bank(&mut bank, SchemaVersion::new(2, 0, 0), atomic_policy(true))
        .map_err(|e| e.to_string())?;
    assert!(dry_report.dry_run);
    assert!(!dry_report.committed);
    assert_eq!(bank.bank_checksum, baseline_checksum);

    let live_report = engine
        .migrate_bank(&mut bank, SchemaVersion::new(2, 0, 0), atomic_policy(false))
        .map_err(|e| e.to_string())?;
    assert!(live_report.committed);
    assert_eq!(live_report.succeeded_receipts.len(), 2);
    assert_eq!(live_report.rollback_journal.scope, RollbackScope::None);
    assert_eq!(bank.declared_version, SchemaVersion::new(2, 0, 0));
    assert!(bank.verify_integrity().is_ok());
    Ok(())
}

#[test]
fn test_bank_atomic_migration_failure_rolls_back_completely() -> Result<(), String> {
    let dag = build_standard_dag()?;
    let schema = demo_schema()?;
    let p_ok = make_v100_preset("ok_01", 0, true)?;
    let p_bad = make_v100_preset("broken_02", 1, false)?;

    let mut bank = PresetBank::new(
        "atomic_rollback_bank",
        "原子回滚测试库",
        schema,
        SchemaVersion::new(1, 0, 0),
        vec![p_ok, p_bad],
    )
    .map_err(|e| e.to_string())?;

    let original_snapshot = bank.clone();
    let engine = BankMigrationEngine::new(&dag);

    let result = engine.migrate_bank(&mut bank, SchemaVersion::new(2, 0, 0), atomic_policy(false));
    match result {
        Err(MigrationSpecError::AtomicMigrationAborted(_, failed_id, _, verified)) => {
            assert_eq!(failed_id, "broken_02");
            assert!(verified);
        }
        other => return Err(format!("预期触发原子中止错误，实际返回：{:?}", other)),
    }

    assert_eq!(bank.bank_checksum, original_snapshot.bank_checksum);
    assert_eq!(bank.presets, original_snapshot.presets);
    assert!(bank.verify_integrity().is_ok());
    Ok(())
}

#[test]
fn test_bank_per_preset_rollback_and_threshold_escalation() -> Result<(), String> {
    let dag = build_standard_dag()?;
    let schema = demo_schema()?;
    let p1 = make_v100_preset("good_01", 0, true)?;
    let p2 = make_v100_preset("bad_02", 1, false)?;
    let p3 = make_v100_preset("good_03", 2, true)?;
    let p2_orig_checksum = p2.checksum;

    let mut bank = PresetBank::new(
        "partial_bank",
        "单条回滚测试库",
        schema.clone(),
        SchemaVersion::new(1, 0, 0),
        vec![p1, p2, p3],
    )
    .map_err(|e| e.to_string())?;

    let engine = BankMigrationEngine::new(&dag);
    let policy = BankMigrationPolicy {
        rollback_mode: RollbackMode::PerPresetRollback {
            max_allowed_failures: 1,
        },
        require_lossless: true,
        dry_run: false,
        verify_post_checksums: true,
    };

    let report = engine
        .migrate_bank(&mut bank, SchemaVersion::new(2, 0, 0), policy)
        .map_err(|e| e.to_string())?;
    assert!(report.committed);
    assert_eq!(report.succeeded_receipts.len(), 2);
    assert_eq!(report.rollback_journal.entries.len(), 1);
    assert_eq!(report.rollback_journal.scope, RollbackScope::SinglePreset);

    let Some(restored_bad) = bank.presets.get("bad_02") else {
        return Err("缺少被单条回滚的预设 bad_02".to_string());
    };
    assert_eq!(restored_bad.schema_version, SchemaVersion::new(1, 0, 0));
    assert_eq!(restored_bad.checksum, p2_orig_checksum);
    assert!(bank.verify_integrity().is_ok());

    let p_bad_a = make_v100_preset("bad_a", 0, false)?;
    let p_bad_b = make_v100_preset("bad_b", 1, false)?;
    let mut bank2 = PresetBank::new(
        "escalate_bank",
        "超阈值整库回滚库",
        schema,
        SchemaVersion::new(1, 0, 0),
        vec![p_bad_a, p_bad_b],
    )
    .map_err(|e| e.to_string())?;
    let bank2_checksum = bank2.bank_checksum;

    let esc_res = engine.migrate_bank(&mut bank2, SchemaVersion::new(2, 0, 0), policy);
    assert!(matches!(
        esc_res,
        Err(MigrationSpecError::AtomicMigrationAborted(_, _, _, true))
    ));
    assert_eq!(bank2.bank_checksum, bank2_checksum);
    Ok(())
}

#[test]
fn test_explicit_snapshot_rollback_and_tamper_detection() -> Result<(), String> {
    let dag = build_standard_dag()?;
    let schema = demo_schema()?;
    let p1 = make_v100_preset("keys_01", 0, true)?;
    let mut bank = PresetBank::new(
        "snapshot_bank",
        "快照回滚库",
        schema,
        SchemaVersion::new(1, 0, 0),
        vec![p1],
    )
    .map_err(|e| e.to_string())?;

    let backup = bank.clone();
    let engine = BankMigrationEngine::new(&dag);

    let _ = engine
        .migrate_bank(&mut bank, SchemaVersion::new(2, 0, 0), atomic_policy(false))
        .map_err(|e| e.to_string())?;
    assert_eq!(bank.declared_version, SchemaVersion::new(2, 0, 0));

    let journal = engine
        .rollback_bank_to_snapshot(&mut bank, &backup)
        .map_err(|e| e.to_string())?;
    assert_eq!(journal.scope, RollbackScope::FullBank);
    assert!(journal.verified);
    assert_eq!(bank.bank_checksum, backup.bank_checksum);

    if let Some(p) = bank.presets.get_mut("keys_01") {
        p.display_name = "被篡改的预设名".to_string();
    }
    assert!(matches!(
        bank.verify_integrity(),
        Err(MigrationSpecError::ChecksumMismatch(_, _, _))
    ));
    Ok(())
}

#[test]
fn test_extension_rejection_policy_and_duplicate_slot() -> Result<(), String> {
    let schema = demo_schema()?;
    let mut dag = MigrationDag::new(schema.clone()).map_err(|e| e.to_string())?;
    dag.add_step(MigrationStep {
        step_id: "strict_no_ext".to_string(),
        from_version: SchemaVersion::new(1, 0, 0),
        to_version: SchemaVersion::new(1, 1, 0),
        cost_weight: 1,
        is_lossless: true,
        rules: Vec::new(),
        required_params: BTreeSet::new(),
        extension_policy: ExtensionPreservePolicy::RejectOnUnknown,
    })
    .map_err(|e| e.to_string())?;

    let preset = make_v100_preset("ext_preset", 0, true)?;
    let rejected = dag.migrate_preset(&preset, SchemaVersion::new(1, 1, 0), true);
    assert!(matches!(
        rejected,
        Err(MigrationSpecError::ExtensionError(_, _, _))
    ));

    let dup_a = make_v100_preset("dup_a", 7, true)?;
    let dup_b = make_v100_preset("dup_b", 7, true)?;
    let dup_bank = PresetBank::new(
        "dup_slot_bank",
        "冲突槽位库",
        schema,
        SchemaVersion::new(1, 0, 0),
        vec![dup_a, dup_b],
    );
    assert!(matches!(
        dup_bank,
        Err(MigrationSpecError::DuplicateBankSlot(_, 7, _, _))
    ));
    Ok(())
}
