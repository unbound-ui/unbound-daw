use super::{
    BridgeMigrationError, BridgeMigrationPolicy, BridgeSpecRegistry, CanonicalPluginIdentity,
    MigrationFidelity, MigrationMode, OpaqueChunkPolicy, ParameterMappingRule, ParameterValue,
    PluginFormat, PluginStateSnapshot, ValueCurve, compute_fnv1a_64, unwrap_opaque_chunk,
    wrap_opaque_chunk,
};
use std::collections::BTreeMap;

fn build_demo_registry() -> Result<BridgeSpecRegistry, BridgeMigrationError> {
    let mut registry = BridgeSpecRegistry::new();
    let mut identity =
        CanonicalPluginIdentity::new("unbound.demo.synth", "Unbound", "DemoSynth", 1)?;
    identity.bind_format_id(PluginFormat::Vst3, "0123456789abcdef0123456789abcdef")?;
    identity.bind_format_id(PluginFormat::AudioUnit, "aumu:DSyn:Unbd")?;
    identity.bind_format_id(PluginFormat::Clap, "com.unbound.demosynth")?;
    registry.register_identity(identity)?;

    let rules = vec![
        ParameterMappingRule {
            canonical_key: "gain".to_owned(),
            vst3_param_id: Some(100),
            au_param_address: Some(1000),
            clap_param_id: Some(1),
            required: true,
            curve: ValueCurve::Linear,
            min_value: 0.0,
            max_value: 1.0,
            default_value: ParameterValue::NormalizedFloat(0.75),
        },
        ParameterMappingRule {
            canonical_key: "cutoff".to_owned(),
            vst3_param_id: Some(101),
            au_param_address: Some(1001),
            clap_param_id: Some(2),
            required: false,
            curve: ValueCurve::Logarithmic,
            min_value: 20.0,
            max_value: 20000.0,
            default_value: ParameterValue::NormalizedFloat(0.5),
        },
        ParameterMappingRule {
            canonical_key: "invert_mix".to_owned(),
            vst3_param_id: Some(102),
            au_param_address: Some(1002),
            clap_param_id: Some(3),
            required: false,
            curve: ValueCurve::InvertedLinear,
            min_value: 0.0,
            max_value: 1.0,
            default_value: ParameterValue::NormalizedFloat(0.25),
        },
        ParameterMappingRule {
            canonical_key: "voice_mode".to_owned(),
            vst3_param_id: Some(103),
            au_param_address: Some(1003),
            clap_param_id: Some(4),
            required: false,
            curve: ValueCurve::Linear,
            min_value: 0.0,
            max_value: 8.0,
            default_value: ParameterValue::SteppedIndex(2),
        },
        ParameterMappingRule {
            canonical_key: "bypass".to_owned(),
            vst3_param_id: Some(104),
            au_param_address: Some(1004),
            clap_param_id: Some(5),
            required: false,
            curve: ValueCurve::Linear,
            min_value: 0.0,
            max_value: 1.0,
            default_value: ParameterValue::Toggle(false),
        },
        ParameterMappingRule {
            canonical_key: "preset_name".to_owned(),
            vst3_param_id: Some(105),
            au_param_address: Some(1005),
            clap_param_id: Some(6),
            required: false,
            curve: ValueCurve::Linear,
            min_value: 0.0,
            max_value: 1.0,
            default_value: ParameterValue::TextValue("Init".to_owned()),
        },
    ];
    registry.register_parameter_rules("unbound.demo.synth", rules)?;
    Ok(registry)
}

fn build_demo_snapshot(format: PluginFormat) -> Result<PluginStateSnapshot, BridgeMigrationError> {
    let mut parameters = BTreeMap::new();
    parameters.insert("gain".to_owned(), ParameterValue::NormalizedFloat(0.8));
    parameters.insert("cutoff".to_owned(), ParameterValue::NormalizedFloat(0.6));
    parameters.insert(
        "invert_mix".to_owned(),
        ParameterValue::NormalizedFloat(0.3),
    );
    parameters.insert("voice_mode".to_owned(), ParameterValue::SteppedIndex(4));
    parameters.insert("bypass".to_owned(), ParameterValue::Toggle(false));
    parameters.insert(
        "preset_name".to_owned(),
        ParameterValue::TextValue("WarmPad".to_owned()),
    );
    let mut metadata = BTreeMap::new();
    metadata.insert("author".to_owned(), "Unbound".to_owned());
    PluginStateSnapshot::new(
        format,
        "unbound.demo.synth",
        1,
        48000.0,
        parameters,
        b"SYNTH_STATE_V1".to_vec(),
        metadata,
    )
}

#[test]
fn test_format_metadata_and_id_validation() -> Result<(), String> {
    assert_eq!(PluginFormat::Vst3.canonical_code(), "vst3");
    assert_eq!(PluginFormat::AudioUnit.canonical_code(), "au");
    assert_eq!(PluginFormat::Clap.canonical_code(), "clap");
    assert_eq!(PluginFormat::Vst3.to_string(), "VST3");
    assert_eq!(PluginFormat::AudioUnit.to_string(), "AudioUnit");
    assert_eq!(PluginFormat::Clap.to_string(), "CLAP");
    assert_eq!(PluginFormat::from_tag_byte(1), Some(PluginFormat::Vst3));
    assert_eq!(
        PluginFormat::from_tag_byte(2),
        Some(PluginFormat::AudioUnit)
    );
    assert_eq!(PluginFormat::from_tag_byte(3), Some(PluginFormat::Clap));
    assert_eq!(PluginFormat::from_tag_byte(99), None);

    let mut identity = CanonicalPluginIdentity::new("k", "v", "p", 1).map_err(|e| e.to_string())?;
    assert!(
        identity
            .bind_format_id(PluginFormat::Vst3, "short")
            .is_err()
    );
    assert!(
        identity
            .bind_format_id(PluginFormat::AudioUnit, "bad")
            .is_err()
    );
    assert!(
        identity
            .bind_format_id(PluginFormat::Clap, "nodot")
            .is_err()
    );
    identity
        .bind_format_id(PluginFormat::Vst3, "abcdef0123456789abcdef0123456789")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        identity.format_id(PluginFormat::Vst3),
        Some("ABCDEF0123456789ABCDEF0123456789")
    );
    Ok(())
}

#[test]
fn test_envelope_wrap_unwrap_and_checksum() -> Result<(), String> {
    let raw = b"raw-plugin-chunk-bytes";
    let wrapped = wrap_opaque_chunk(PluginFormat::Clap, raw);
    let (format, decoded) = unwrap_opaque_chunk(&wrapped).map_err(|e| e.to_string())?;
    assert_eq!(format, PluginFormat::Clap);
    assert_eq!(decoded, raw);
    assert_eq!(compute_fnv1a_64(raw), compute_fnv1a_64(&decoded));

    let mut corrupted = wrapped.clone();
    corrupted[17] ^= 0xff;
    let err = unwrap_opaque_chunk(&corrupted);
    assert!(matches!(
        err,
        Err(BridgeMigrationError::ChecksumMismatch { .. })
    ));
    assert!(unwrap_opaque_chunk(&[1, 2, 3]).is_err());
    Ok(())
}

#[test]
fn test_vst3_to_clap_migration_and_roundtrip() -> Result<(), String> {
    let registry = build_demo_registry().map_err(|e| e.to_string())?;
    let snapshot = build_demo_snapshot(PluginFormat::Vst3).map_err(|e| e.to_string())?;
    let policy = BridgeMigrationPolicy {
        opaque_policy: OpaqueChunkPolicy::PreserveRaw,
        parameter_tolerance: 0.05,
        ..BridgeMigrationPolicy::default()
    };

    let plan = registry
        .plan_migration(&snapshot, PluginFormat::Clap, &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.mapped_parameter_count, 6);
    assert_eq!(plan.expected_fidelity, MigrationFidelity::Lossless);
    assert_eq!(plan.route, vec![PluginFormat::Vst3, PluginFormat::Clap]);

    let result = registry
        .migrate_state(&snapshot, PluginFormat::Clap, &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(result.snapshot.format, PluginFormat::Clap);
    assert_eq!(result.report.mapped_count, 6);
    assert_eq!(result.report.skipped_count, 0);
    assert!(result.report.opaque_chunk_preserved);

    let audit = registry
        .verify_roundtrip(&snapshot, PluginFormat::AudioUnit, &policy)
        .map_err(|e| e.to_string())?;
    assert!(audit.chunk_intact);
    assert!(audit.missing_keys.is_empty());
    assert!(audit.passed);
    Ok(())
}

#[test]
fn test_strict_lossless_rejects_unmapped_and_missing_required() -> Result<(), String> {
    let registry = build_demo_registry().map_err(|e| e.to_string())?;
    let mut snapshot = build_demo_snapshot(PluginFormat::Vst3).map_err(|e| e.to_string())?;
    snapshot
        .parameters
        .insert("extra_unknown".to_owned(), ParameterValue::Toggle(true));
    let strict_policy = BridgeMigrationPolicy {
        mode: MigrationMode::StrictLossless,
        ..BridgeMigrationPolicy::default()
    };
    let err = registry.migrate_state(&snapshot, PluginFormat::Clap, &strict_policy);
    assert!(err.is_err());

    let mut missing_gain =
        build_demo_snapshot(PluginFormat::AudioUnit).map_err(|e| e.to_string())?;
    missing_gain.parameters.remove("gain");
    let err_missing = registry.migrate_state(&missing_gain, PluginFormat::Clap, &strict_policy);
    assert!(matches!(
        err_missing,
        Err(BridgeMigrationError::MissingRequiredParameter { .. })
    ));

    let best_effort = BridgeMigrationPolicy::default();
    let res = registry
        .migrate_state(&missing_gain, PluginFormat::Clap, &best_effort)
        .map_err(|e| e.to_string())?;
    assert_eq!(res.report.default_inserted_count, 1);
    assert_eq!(res.report.fidelity, MigrationFidelity::DegradedWithWarnings);
    Ok(())
}

#[test]
fn test_opaque_wrap_only_and_drop_if_unmapped() -> Result<(), String> {
    let registry = build_demo_registry().map_err(|e| e.to_string())?;
    let mut snapshot = build_demo_snapshot(PluginFormat::AudioUnit).map_err(|e| e.to_string())?;
    let wrap_policy = BridgeMigrationPolicy {
        mode: MigrationMode::OpaqueWrapOnly,
        ..BridgeMigrationPolicy::default()
    };
    let wrapped_res = registry
        .migrate_state(&snapshot, PluginFormat::Vst3, &wrap_policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        wrapped_res.report.fidelity,
        MigrationFidelity::OpaqueWrapped
    );
    assert!(wrapped_res.report.opaque_chunk_preserved);
    assert!(wrapped_res.snapshot.parameters.is_empty());

    snapshot
        .parameters
        .insert("unmapped_only".to_owned(), ParameterValue::SteppedIndex(7));
    let drop_policy = BridgeMigrationPolicy {
        opaque_policy: OpaqueChunkPolicy::DropIfUnmapped,
        ..BridgeMigrationPolicy::default()
    };
    let dropped_res = registry
        .migrate_state(&snapshot, PluginFormat::Clap, &drop_policy)
        .map_err(|e| e.to_string())?;
    assert!(!dropped_res.report.opaque_chunk_preserved);
    assert!(dropped_res.snapshot.opaque_chunk.is_empty());
    Ok(())
}

#[test]
fn test_fallback_resolution_and_pair_disable() -> Result<(), String> {
    let mut registry = build_demo_registry().map_err(|e| e.to_string())?;
    let policy = BridgeMigrationPolicy::default();
    let target = registry
        .resolve_fallback_target("unbound.demo.synth", PluginFormat::Clap, &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(target, PluginFormat::Vst3);

    registry.set_pair_allowed(PluginFormat::Vst3, PluginFormat::Clap, false);
    let snapshot = build_demo_snapshot(PluginFormat::Vst3).map_err(|e| e.to_string())?;
    let err = registry.migrate_state(&snapshot, PluginFormat::Clap, &policy);
    assert!(matches!(
        err,
        Err(BridgeMigrationError::UnsupportedMigrationPath { .. })
    ));
    assert!(registry.identity("unbound.demo.synth").is_some());
    Ok(())
}

#[test]
fn test_batch_audit_and_error_display_chinese() -> Result<(), String> {
    let registry = build_demo_registry().map_err(|e| e.to_string())?;
    let good = build_demo_snapshot(PluginFormat::Vst3).map_err(|e| e.to_string())?;
    let mut skewed = build_demo_snapshot(PluginFormat::AudioUnit).map_err(|e| e.to_string())?;
    skewed.schema_version = 2;
    let bad = PluginStateSnapshot::new(
        PluginFormat::Vst3,
        "unknown.plugin",
        1,
        44100.0,
        BTreeMap::new(),
        Vec::new(),
        BTreeMap::new(),
    )
    .map_err(|e| e.to_string())?;

    let policy = BridgeMigrationPolicy::default();
    let summary = registry.audit_batch(&[good, skewed, bad], PluginFormat::Clap, &policy);
    assert_eq!(summary.total_count, 3);
    assert_eq!(summary.degraded_count, 2);
    assert_eq!(summary.failed_count, 1);
    assert!(summary.errors.values().any(|msg| msg.contains("未注册")));

    let err_msg = BridgeMigrationError::EmptyPluginIdentity.to_string();
    assert!(err_msg.contains("插件规范标识不能为空"));
    Ok(())
}
