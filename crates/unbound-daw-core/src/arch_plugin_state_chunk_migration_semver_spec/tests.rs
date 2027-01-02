use super::{
    AuditSeverity, DowngradePolicy, MigrationGraph, MigrationSpecError, MigrationStepSpec,
    ParamRemapRule, ParamValue, PluginStateChunk, ProtectionMode, SchemaSemVer, UnknownFieldEntry,
    ValueTransform, audit_backward_compatibility, quarantine_unrecognized_params,
};
use std::collections::{BTreeMap, BTreeSet};

fn build_demo_v1_to_v3_graph() -> Result<MigrationGraph, MigrationSpecError> {
    let mut graph = MigrationGraph::new("com.unbound.synth.analog-v1")?;

    let mut filter_mode_map = BTreeMap::new();
    filter_mode_map.insert("lp12".to_string(), "lowpass_2pole".to_string());
    filter_mode_map.insert("lp24".to_string(), "lowpass_4pole".to_string());

    graph.register_step(MigrationStepSpec {
        step_id: "v1_to_v2_core".to_string(),
        from_version: SchemaSemVer::new(1, 0, 0),
        to_version: SchemaSemVer::new(2, 0, 0),
        cost_weight: 2,
        new_min_compatible_version: Some(SchemaSemVer::new(1, 0, 0)),
        rules: vec![
            ParamRemapRule::RenameAndTransform {
                from_id: "cutoff_norm".to_string(),
                to_id: "filter_cutoff_hz".to_string(),
                transform: ValueTransform::LogarithmicRange {
                    src_min: 0.0,
                    src_max: 1.0,
                    dst_min: 20.0,
                    dst_max: 20000.0,
                    clamp: true,
                },
            },
            ParamRemapRule::RenameAndTransform {
                from_id: "filter_mode".to_string(),
                to_id: "filter_topology".to_string(),
                transform: ValueTransform::DiscreteEnumMap {
                    mapping: filter_mode_map,
                    fallback: Some("lowpass_2pole".to_string()),
                },
            },
            ParamRemapRule::DeprecateWithDefault {
                deprecated_id: "legacy_warmth".to_string(),
                replacement_id: "saturation_drive_db".to_string(),
                default_value: ParamValue::Float(3.5),
                archive_deprecated_to_bag: true,
            },
        ],
    })?;

    graph.register_step(MigrationStepSpec {
        step_id: "v2_to_v3_output".to_string(),
        from_version: SchemaSemVer::new(2, 0, 0),
        to_version: SchemaSemVer::new(3, 0, 0),
        cost_weight: 2,
        new_min_compatible_version: Some(SchemaSemVer::new(2, 0, 0)),
        rules: vec![
            ParamRemapRule::RenameAndTransform {
                from_id: "gain_pct".to_string(),
                to_id: "output_gain_db".to_string(),
                transform: ValueTransform::LinearRange {
                    src_min: 0.0,
                    src_max: 100.0,
                    dst_min: -60.0,
                    dst_max: 12.0,
                    clamp: true,
                },
            },
            ParamRemapRule::RenameAndTransform {
                from_id: "hq_oversample".to_string(),
                to_id: "oversample_quality".to_string(),
                transform: ValueTransform::BoolToEnum {
                    true_variant: "ultra_4x".to_string(),
                    false_variant: "standard_1x".to_string(),
                },
            },
            ParamRemapRule::FillDefaultIfAbsent {
                param_id: "limiter_ceiling_db".to_string(),
                default_value: ParamValue::Float(-0.3),
            },
        ],
    })?;

    graph.register_step(MigrationStepSpec {
        step_id: "v1_to_v1_5_detour".to_string(),
        from_version: SchemaSemVer::new(1, 0, 0),
        to_version: SchemaSemVer::new(1, 5, 0),
        cost_weight: 1,
        new_min_compatible_version: None,
        rules: Vec::new(),
    })?;

    graph.register_step(MigrationStepSpec {
        step_id: "v1_5_to_v2_detour".to_string(),
        from_version: SchemaSemVer::new(1, 5, 0),
        to_version: SchemaSemVer::new(2, 0, 0),
        cost_weight: 1,
        new_min_compatible_version: None,
        rules: Vec::new(),
    })?;

    Ok(graph)
}

#[test]
fn test_multi_hop_shortest_path_migration_v1_to_v3() {
    let graph_res = build_demo_v1_to_v3_graph();
    assert!(graph_res.is_ok());
    let Ok(graph) = graph_res else {
        return;
    };

    let mut params = BTreeMap::new();
    params.insert("cutoff_norm".to_string(), ParamValue::Float(0.5));
    params.insert(
        "filter_mode".to_string(),
        ParamValue::Enum("lp24".to_string()),
    );
    params.insert("legacy_warmth".to_string(), ParamValue::Int(7));
    params.insert("gain_pct".to_string(), ParamValue::Float(50.0));
    params.insert("hq_oversample".to_string(), ParamValue::Bool(true));

    let chunk_res = PluginStateChunk::new(
        "com.unbound.synth.analog-v1",
        SchemaSemVer::new(1, 0, 0),
        SchemaSemVer::new(1, 0, 0),
        params,
        BTreeMap::new(),
    );
    assert!(chunk_res.is_ok());
    let Ok(chunk) = chunk_res else {
        return;
    };

    let exec_res = graph.execute_migration(&chunk, SchemaSemVer::new(3, 0, 0));
    assert!(exec_res.is_ok());
    let Ok(report) = exec_res else {
        return;
    };

    assert_eq!(
        report.plan.step_ids,
        vec!["v1_to_v2_core".to_string(), "v2_to_v3_output".to_string()]
    );
    assert_eq!(report.plan.total_cost, 4);
    assert_eq!(report.hop_audits.len(), 2);
    assert_eq!(
        report.migrated_chunk.header.schema_version,
        SchemaSemVer::new(3, 0, 0)
    );
    assert_eq!(
        report.migrated_chunk.header.min_compatible_version,
        SchemaSemVer::new(2, 0, 0)
    );
    assert!(report.migrated_chunk.verify_integrity().is_ok());

    if let Some(ParamValue::Float(hz)) = report.migrated_chunk.parameters.get("filter_cutoff_hz") {
        let target_hz = (20.0_f64 * 20000.0_f64).sqrt();
        assert!((hz - target_hz).abs() < 1e-6);
    } else {
        assert!(false, "缺少对数重映射后的滤波截止频率参数");
    }

    assert_eq!(
        report.migrated_chunk.parameters.get("filter_topology"),
        Some(&ParamValue::Enum("lowpass_4pole".to_string()))
    );
    assert_eq!(
        report.migrated_chunk.parameters.get("saturation_drive_db"),
        Some(&ParamValue::Float(3.5))
    );
    assert_eq!(
        report.migrated_chunk.parameters.get("output_gain_db"),
        Some(&ParamValue::Float(-24.0))
    );
    assert_eq!(
        report.migrated_chunk.parameters.get("oversample_quality"),
        Some(&ParamValue::Enum("ultra_4x".to_string()))
    );
    assert_eq!(
        report.migrated_chunk.parameters.get("limiter_ceiling_db"),
        Some(&ParamValue::Float(-0.3))
    );
    assert!(
        report
            .migrated_chunk
            .unknown_fields
            .contains_key("deprecated::legacy_warmth")
    );
}

#[test]
fn test_unknown_field_bag_passthrough_and_checksum_integrity() {
    let graph_res = build_demo_v1_to_v3_graph();
    assert!(graph_res.is_ok());
    let Ok(graph) = graph_res else {
        return;
    };

    let mut unknown = BTreeMap::new();
    unknown.insert(
        "vendor.custom_macro_blob".to_string(),
        UnknownFieldEntry {
            raw_bytes: vec![0xde, 0xad, 0xbe, 0xef, 0x42],
            origin_version: SchemaSemVer::new(1, 2, 0),
            preserved_hops: 0,
        },
    );

    let chunk_res = PluginStateChunk::new(
        "com.unbound.synth.analog-v1",
        SchemaSemVer::new(1, 0, 0),
        SchemaSemVer::new(1, 0, 0),
        BTreeMap::new(),
        unknown,
    );
    assert!(chunk_res.is_ok());
    let Ok(mut chunk) = chunk_res else {
        return;
    };

    let exec_res = graph.execute_migration(&chunk, SchemaSemVer::new(3, 0, 0));
    assert!(exec_res.is_ok());
    let Ok(report) = exec_res else {
        return;
    };

    assert_eq!(report.unknown_fields_preserved, 1);
    let bag_entry = report
        .migrated_chunk
        .unknown_fields
        .get("vendor.custom_macro_blob");
    assert!(bag_entry.is_some());
    if let Some(entry) = bag_entry {
        assert_eq!(entry.raw_bytes, vec![0xde, 0xad, 0xbe, 0xef, 0x42]);
        assert_eq!(entry.origin_version, SchemaSemVer::new(1, 2, 0));
        assert_eq!(entry.preserved_hops, 2);
    }

    chunk
        .parameters
        .insert("tampered".to_string(), ParamValue::Bytes(vec![1, 2, 3]));
    let tampered_err = graph.execute_migration(&chunk, SchemaSemVer::new(2, 0, 0));
    assert!(matches!(
        tampered_err,
        Err(MigrationSpecError::ChecksumMismatch { .. })
    ));
    if let Err(err) = tampered_err {
        assert!(err.to_string().contains("状态块校验和不匹配"));
    }
}

#[test]
fn test_cycle_detection_rejects_cyclic_migration_graph() {
    let graph_res = MigrationGraph::new("com.unbound.fx.reverb");
    assert!(graph_res.is_ok());
    let Ok(mut graph) = graph_res else {
        return;
    };

    assert!(
        graph
            .register_step(MigrationStepSpec {
                step_id: "s1".to_string(),
                from_version: SchemaSemVer::new(1, 0, 0),
                to_version: SchemaSemVer::new(2, 0, 0),
                cost_weight: 1,
                new_min_compatible_version: None,
                rules: Vec::new(),
            })
            .is_ok()
    );
    assert!(
        graph
            .register_step(MigrationStepSpec {
                step_id: "s2".to_string(),
                from_version: SchemaSemVer::new(2, 0, 0),
                to_version: SchemaSemVer::new(3, 0, 0),
                cost_weight: 1,
                new_min_compatible_version: None,
                rules: Vec::new(),
            })
            .is_ok()
    );
    assert!(
        graph
            .register_step(MigrationStepSpec {
                step_id: "s3_back".to_string(),
                from_version: SchemaSemVer::new(3, 0, 0),
                to_version: SchemaSemVer::new(1, 0, 0),
                cost_weight: 1,
                new_min_compatible_version: None,
                rules: Vec::new(),
            })
            .is_ok()
    );

    let plan_res = graph.plan_shortest_path(SchemaSemVer::new(1, 0, 0), SchemaSemVer::new(3, 0, 0));
    assert!(matches!(
        plan_res,
        Err(MigrationSpecError::CycleDetected(_))
    ));
    if let Err(err) = plan_res {
        assert!(err.to_string().contains("迁移图存在闭环依赖"));
    }
}

#[test]
fn test_broken_migration_chain_reports_reachable_frontier() {
    let graph_res = MigrationGraph::new("com.unbound.fx.compressor");
    assert!(graph_res.is_ok());
    let Ok(mut graph) = graph_res else {
        return;
    };

    assert!(
        graph
            .register_step(MigrationStepSpec {
                step_id: "c_v1_v2".to_string(),
                from_version: SchemaSemVer::new(1, 0, 0),
                to_version: SchemaSemVer::new(2, 0, 0),
                cost_weight: 1,
                new_min_compatible_version: None,
                rules: Vec::new(),
            })
            .is_ok()
    );
    assert!(
        graph
            .register_step(MigrationStepSpec {
                step_id: "c_v3_v4".to_string(),
                from_version: SchemaSemVer::new(3, 0, 0),
                to_version: SchemaSemVer::new(4, 0, 0),
                cost_weight: 1,
                new_min_compatible_version: None,
                rules: Vec::new(),
            })
            .is_ok()
    );

    let broken = graph.plan_shortest_path(SchemaSemVer::new(1, 0, 0), SchemaSemVer::new(4, 0, 0));
    assert!(matches!(
        broken,
        Err(MigrationSpecError::BrokenMigrationChain { .. })
    ));
    if let Err(MigrationSpecError::BrokenMigrationChain {
        from,
        to,
        reachable,
    }) = broken
    {
        assert_eq!(from, SchemaSemVer::new(1, 0, 0));
        assert_eq!(to, SchemaSemVer::new(4, 0, 0));
        assert_eq!(
            reachable,
            vec![SchemaSemVer::new(1, 0, 0), SchemaSemVer::new(2, 0, 0)]
        );
    }
}

#[test]
fn test_backward_compat_major_downgrade_readonly_and_blocked() {
    let mut params = BTreeMap::new();
    params.insert("output_gain_db".to_string(), ParamValue::Float(-6.0));
    params.insert("neural_exciter_mix".to_string(), ParamValue::Float(0.4));

    let chunk_res = PluginStateChunk::new(
        "com.unbound.fx.mastering",
        SchemaSemVer::new(3, 0, 0),
        SchemaSemVer::new(2, 0, 0),
        params,
        BTreeMap::new(),
    );
    assert!(chunk_res.is_ok());
    let Ok(chunk) = chunk_res else {
        return;
    };

    let mut host_known = BTreeSet::new();
    host_known.insert("output_gain_db".to_string());

    let policy = DowngradePolicy {
        allow_minor_downgrade_with_warning: true,
        force_read_only_on_major_mismatch: true,
        force_read_only_on_unknown_fields: true,
        required_host_params: host_known.clone(),
    };

    let readonly_audit_res =
        audit_backward_compatibility(&chunk, SchemaSemVer::new(2, 1, 0), &host_known, &policy);
    assert!(readonly_audit_res.is_ok());
    if let Ok(audit) = readonly_audit_res {
        assert_eq!(audit.protection_mode, ProtectionMode::ReadOnlyProtected);
        assert!(audit.is_read_only);
        assert!(audit.can_load);
        assert!(audit.unrecognized_params.contains("neural_exciter_mix"));
        assert!(
            audit
                .warnings
                .iter()
                .any(|w| w.severity == AuditSeverity::Critical
                    && w.code == "DOWNGRADE_MAJOR_MISMATCH")
        );
    }

    let blocked_audit_res =
        audit_backward_compatibility(&chunk, SchemaSemVer::new(1, 9, 0), &host_known, &policy);
    assert!(blocked_audit_res.is_ok());
    if let Ok(audit) = blocked_audit_res {
        assert_eq!(audit.protection_mode, ProtectionMode::BlockedIncompatible);
        assert!(audit.is_read_only);
        assert!(!audit.can_load);
        assert!(
            audit
                .warnings
                .iter()
                .any(|w| w.code == "DOWNGRADE_BELOW_MIN_COMPAT")
        );
    }
}

#[test]
fn test_minor_downgrade_warning_and_lossless_quarantine() {
    let mut params = BTreeMap::new();
    params.insert("mix".to_string(), ParamValue::Float(0.75));
    params.insert("v23_shimmer_pitch".to_string(), ParamValue::Int(12));

    let chunk_res = PluginStateChunk::new(
        "com.unbound.fx.delay",
        SchemaSemVer::new(2, 3, 0),
        SchemaSemVer::new(2, 0, 0),
        params,
        BTreeMap::new(),
    );
    assert!(chunk_res.is_ok());
    let Ok(chunk) = chunk_res else {
        return;
    };

    let mut host_known = BTreeSet::new();
    host_known.insert("mix".to_string());

    let policy = DowngradePolicy {
        allow_minor_downgrade_with_warning: true,
        force_read_only_on_major_mismatch: true,
        force_read_only_on_unknown_fields: false,
        required_host_params: host_known.clone(),
    };

    let audit_res =
        audit_backward_compatibility(&chunk, SchemaSemVer::new(2, 1, 0), &host_known, &policy);
    assert!(audit_res.is_ok());
    if let Ok(audit) = audit_res {
        assert_eq!(audit.protection_mode, ProtectionMode::ReadWriteWithWarning);
        assert!(!audit.is_read_only);
        assert!(audit.can_load);
        assert!(audit.unrecognized_params.contains("v23_shimmer_pitch"));
    }

    let quarantined_res = quarantine_unrecognized_params(&chunk, &host_known);
    assert!(quarantined_res.is_ok());
    if let Ok(quarantined) = quarantined_res {
        assert!(quarantined.verify_integrity().is_ok());
        assert!(!quarantined.parameters.contains_key("v23_shimmer_pitch"));
        assert!(
            quarantined
                .unknown_fields
                .contains_key("quarantined::v23_shimmer_pitch")
        );
    }
}

#[test]
fn test_semver_parse_and_validation_guardrails() {
    assert_eq!(
        SchemaSemVer::parse("2.4.11"),
        Ok(SchemaSemVer::new(2, 4, 11))
    );
    let bad_ver = SchemaSemVer::parse("2.4");
    assert!(matches!(bad_ver, Err(MigrationSpecError::InvalidSemVer(_))));
    if let Err(err) = bad_ver {
        assert!(err.to_string().contains("语义版本号格式非法"));
    }

    let mut bad_params = BTreeMap::new();
    bad_params.insert("cutoff".to_string(), ParamValue::Float(f64::NAN));
    let nan_chunk = PluginStateChunk::new(
        "com.unbound.fx.eq",
        SchemaSemVer::new(1, 0, 0),
        SchemaSemVer::new(1, 0, 0),
        bad_params,
        BTreeMap::new(),
    );
    assert!(matches!(
        nan_chunk,
        Err(MigrationSpecError::NonFiniteFloat { .. })
    ));

    let mut enum_map = BTreeMap::new();
    enum_map.insert("a".to_string(), "alpha".to_string());
    let strict_enum = ValueTransform::DiscreteEnumMap {
        mapping: enum_map,
        fallback: None,
    };
    let unmapped = strict_enum.apply("mode", &ParamValue::Enum("unknown_mode".to_string()));
    assert!(matches!(
        unmapped,
        Err(MigrationSpecError::UnmappedEnumVariant { .. })
    ));
    if let Err(err) = unmapped {
        assert!(err.to_string().contains("缺少映射项且未配置回退值"));
    }

    let graph_res = build_demo_v1_to_v3_graph();
    assert!(graph_res.is_ok());
    if let Ok(graph) = graph_res {
        let v3_chunk_res = PluginStateChunk::new(
            "com.unbound.synth.analog-v1",
            SchemaSemVer::new(3, 0, 0),
            SchemaSemVer::new(2, 0, 0),
            BTreeMap::new(),
            BTreeMap::new(),
        );
        assert!(v3_chunk_res.is_ok());
        if let Ok(v3_chunk) = v3_chunk_res {
            let down_err = graph.execute_migration(&v3_chunk, SchemaSemVer::new(2, 0, 0));
            assert!(matches!(
                down_err,
                Err(MigrationSpecError::DowngradeNotAllowedByForwardMigration { .. })
            ));
        }
    }
}
