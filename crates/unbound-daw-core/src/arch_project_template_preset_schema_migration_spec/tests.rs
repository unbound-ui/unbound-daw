use std::collections::BTreeMap;

use super::{
    ArtifactKind, CompatibilityLevel, DegradePolicy, DependencyGraph, DependencyKind,
    DependencyNode, DependencySpec, FieldCompatSeverity, FieldSchemaSpec, FieldType, FieldValue,
    InstalledAsset, InstalledInventory, MigrationGraphPlanner, MigrationOp, MigrationSpecError,
    MigrationStatus, MigrationStepSpec, OfflineMigrationEngine, PathPlanOptions, PlaceholderKind,
    ProjectPackage, SchemaDefinition, SchemaSemVer, SnapshotRecord, StateChecksum,
    UnknownFieldPolicy, VersionConstraint, build_degrade_plan, check_schema_evolution,
    validate_payload,
};

fn v(major: u32, minor: u32, patch: u32) -> SchemaSemVer {
    SchemaSemVer::new(major, minor, patch)
}

fn dep(
    id: &str,
    kind: DependencyKind,
    expr: &str,
    optional: bool,
) -> Result<DependencySpec, String> {
    Ok(DependencySpec {
        dep_id: id.to_string(),
        kind,
        version_constraint: VersionConstraint::parse(expr).map_err(|e| e.to_string())?,
        optional,
        fallback_profile: None,
        captured_params: BTreeMap::new(),
    })
}

fn field(name: &str, ft: FieldType, req: bool, ver: SchemaSemVer) -> FieldSchemaSpec {
    FieldSchemaSpec {
        name: name.to_string(),
        field_type: ft,
        required: req,
        default_value: None,
        introduced_in: ver,
        deprecated_in: None,
        replacement_field: None,
        min_numeric: None,
        max_numeric: None,
    }
}

fn make_pkg(id: &str, name: &str) -> ProjectPackage {
    ProjectPackage {
        package_id: id.to_string(),
        display_name: name.to_string(),
        schema_id: "unbound.daw.project.template".to_string(),
        artifact_kind: ArtifactKind::ProjectTemplate,
        schema_version: v(1, 0, 0),
        fields: BTreeMap::new(),
        unknown_fields: BTreeMap::new(),
        dependencies: Vec::new(),
        placeholders: BTreeMap::new(),
    }
}

fn build_schemas() -> (SchemaDefinition, SchemaDefinition) {
    let mut s1_fields = BTreeMap::new();
    let mut tempo1 = field("tempo_bpm", FieldType::Integer, true, v(1, 0, 0));
    tempo1.min_numeric = Some(20.0);
    tempo1.max_numeric = Some(400.0);
    s1_fields.insert("tempo_bpm".to_string(), tempo1);
    s1_fields.insert(
        "master_gain".to_string(),
        field("master_gain", FieldType::Float, true, v(1, 0, 0)),
    );
    s1_fields.insert(
        "sample_root".to_string(),
        field("sample_root", FieldType::AssetRef, true, v(1, 0, 0)),
    );
    s1_fields.insert(
        "legacy_tag".to_string(),
        field("legacy_tag", FieldType::Text, false, v(1, 0, 0)),
    );

    let mut s2_fields = BTreeMap::new();
    let mut tempo2 = field("tempo_bpm", FieldType::Float, true, v(1, 0, 0));
    tempo2.min_numeric = Some(20.0);
    tempo2.max_numeric = Some(400.0);
    s2_fields.insert("tempo_bpm".to_string(), tempo2);
    let mut gain2 = field("master_gain_db", FieldType::Float, true, v(2, 0, 0));
    gain2.min_numeric = Some(-96.0);
    gain2.max_numeric = Some(12.0);
    s2_fields.insert("master_gain_db".to_string(), gain2);
    s2_fields.insert(
        "sample_root".to_string(),
        field("sample_root", FieldType::AssetRef, true, v(1, 0, 0)),
    );
    let mut lufs = field("loudness_target_lufs", FieldType::Float, true, v(2, 0, 0));
    lufs.default_value = Some(FieldValue::Float(-14.0));
    s2_fields.insert("loudness_target_lufs".to_string(), lufs);
    let mut legacy = field("legacy_tag", FieldType::Text, false, v(1, 0, 0));
    legacy.deprecated_in = Some(v(2, 0, 0));
    legacy.replacement_field = Some("project_tags".to_string());
    s2_fields.insert("legacy_tag".to_string(), legacy);

    (
        SchemaDefinition {
            schema_id: "unbound.daw.project.template".to_string(),
            version: v(1, 0, 0),
            artifact_kind: ArtifactKind::ProjectTemplate,
            unknown_field_policy: UnknownFieldPolicy::PreserveForForwardCompat,
            fields: s1_fields,
        },
        SchemaDefinition {
            schema_id: "unbound.daw.project.template".to_string(),
            version: v(2, 0, 0),
            artifact_kind: ArtifactKind::ProjectTemplate,
            unknown_field_policy: UnknownFieldPolicy::PreserveForForwardCompat,
            fields: s2_fields,
        },
    )
}

fn build_planner() -> Result<MigrationGraphPlanner, MigrationSpecError> {
    let mut p = MigrationGraphPlanner::default();
    p.register_step(MigrationStepSpec {
        step_id: "step_1_0_to_1_2".to_string(),
        from_version: v(1, 0, 0),
        to_version: v(1, 2, 0),
        cost: 10,
        reversible: true,
        lossy: false,
        operations: vec![MigrationOp::CoerceIntToFloat {
            key: "tempo_bpm".to_string(),
        }],
    })?;
    p.register_step(MigrationStepSpec {
        step_id: "step_1_2_to_2_0".to_string(),
        from_version: v(1, 2, 0),
        to_version: v(2, 0, 0),
        cost: 15,
        reversible: true,
        lossy: false,
        operations: vec![
            MigrationOp::RenameField {
                from_key: "master_gain".to_string(),
                to_key: "master_gain_db".to_string(),
            },
            MigrationOp::ScaleNumericField {
                key: "master_gain_db".to_string(),
                factor: 0.5,
            },
            MigrationOp::RewriteAssetPrefix {
                key: "sample_root".to_string(),
                old_prefix: "legacy_bank:".to_string(),
                new_prefix: "v2_bank:".to_string(),
            },
            MigrationOp::AddFieldWithDefault {
                key: "loudness_target_lufs".to_string(),
                value: FieldValue::Float(-14.0),
            },
            MigrationOp::RemoveDeprecatedField {
                key: "obsolete_flag".to_string(),
            },
        ],
    })?;
    p.register_step(MigrationStepSpec {
        step_id: "step_1_0_to_1_5_lossy".to_string(),
        from_version: v(1, 0, 0),
        to_version: v(1, 5, 0),
        cost: 5,
        reversible: false,
        lossy: true,
        operations: vec![MigrationOp::CoerceIntToFloat {
            key: "tempo_bpm".to_string(),
        }],
    })?;
    p.register_step(MigrationStepSpec {
        step_id: "step_1_5_to_2_0_lossy".to_string(),
        from_version: v(1, 5, 0),
        to_version: v(2, 0, 0),
        cost: 5,
        reversible: false,
        lossy: true,
        operations: vec![MigrationOp::RenameField {
            from_key: "master_gain".to_string(),
            to_key: "master_gain_db".to_string(),
        }],
    })?;
    Ok(p)
}

#[test]
fn test_semver_and_constraints() -> Result<(), String> {
    let v1 = SchemaSemVer::parse("1.2.3").map_err(|e| e.to_string())?;
    let a2 = SchemaSemVer::parse("1.2.3-alpha.2").map_err(|e| e.to_string())?;
    let a10 = SchemaSemVer::parse("1.2.3-alpha.10").map_err(|e| e.to_string())?;
    let beta = SchemaSemVer::parse("1.2.3-beta.1+build.9").map_err(|e| e.to_string())?;

    assert!(a2 < a10 && a10 < beta && beta < v1);
    assert_eq!(v1.compatibility_with(&v1), CompatibilityLevel::Identical);
    assert_eq!(
        v1.compatibility_with(&v(1, 2, 4)),
        CompatibilityLevel::PatchCompatible
    );
    assert!(v1.compatibility_with(&v(1, 3, 0)).is_auto_compatible());
    assert_eq!(
        v1.compatibility_with(&v(2, 0, 0)),
        CompatibilityLevel::BreakingMajor
    );
    assert_eq!(
        v(2, 0, 0).compatibility_with(&v1),
        CompatibilityLevel::DowngradeNotAllowed
    );
    assert_eq!(
        a2.compatibility_with(&a10),
        CompatibilityLevel::PreReleaseProgression
    );
    assert_eq!(
        a2.compatibility_with(&v(1, 3, 0)),
        CompatibilityLevel::PreReleaseMismatch
    );
    assert!(SchemaSemVer::parse("01.2.3").is_err() && SchemaSemVer::parse("1.2.3+").is_err());

    let caret = VersionConstraint::parse("^1.2.0").map_err(|e| e.to_string())?;
    assert!(
        caret.matches(&v(1, 2, 0)) && caret.matches(&v(1, 9, 5)) && !caret.matches(&v(2, 0, 0))
    );
    let range = VersionConstraint::parse(">=1.0.0, <1.5.0").map_err(|e| e.to_string())?;
    assert!(
        range.matches(&v(1, 0, 0)) && range.matches(&v(1, 4, 9)) && !range.matches(&v(1, 5, 0))
    );
    assert_eq!(range.to_string(), ">=1.0.0,<1.5.0");
    assert!(VersionConstraint::parse(">=1.0.0, ").is_err());
    Ok(())
}

#[test]
fn test_schema_evolution_and_payload_validation() -> Result<(), String> {
    let (s1, s2) = build_schemas();
    let rep = check_schema_evolution(&s1, &s2).map_err(|e| e.to_string())?;
    assert!(!rep.backward_compatible);
    assert!(
        rep.issues
            .iter()
            .any(|i| i.field_name == "tempo_bpm" && i.severity == FieldCompatSeverity::Breaking)
    );
    assert!(
        rep.issues
            .iter()
            .any(|i| i.field_name == "legacy_tag" && i.severity == FieldCompatSeverity::Warning)
    );
    assert!(
        rep.issues
            .iter()
            .any(|i| i.field_name == "loudness_target_lufs"
                && i.severity == FieldCompatSeverity::Info)
    );

    let mut poly = field("polyphony", FieldType::Integer, true, v(1, 0, 0));
    poly.min_numeric = Some(1.0);
    poly.max_numeric = Some(64.0);
    let mut strict_fields = BTreeMap::new();
    strict_fields.insert("polyphony".to_string(), poly);
    let strict = SchemaDefinition {
        schema_id: "unbound.daw.preset.bank".to_string(),
        version: v(1, 0, 0),
        artifact_kind: ArtifactKind::PresetBank,
        unknown_field_policy: UnknownFieldPolicy::StrictReject,
        fields: strict_fields,
    };

    let mut payload = BTreeMap::new();
    payload.insert("polyphony".to_string(), FieldValue::Integer(128));
    payload.insert("extra_unknown".to_string(), FieldValue::Boolean(true));
    let mut unknown = BTreeMap::new();
    unknown.insert(
        "ext_param".to_string(),
        FieldValue::Text("透传".to_string()),
    );

    let issues = validate_payload(&strict, &payload, &unknown);
    assert!(issues.iter().any(|i| i.message.contains("超过上界")));
    assert!(
        issues
            .iter()
            .any(|i| i.message.contains("严格模式禁止未知字段"))
    );
    assert!(
        issues
            .iter()
            .any(|i| i.message.contains("严格模式禁止透传"))
    );
    Ok(())
}

#[test]
fn test_dependency_graph_topological_cycle_and_conflict() -> Result<(), String> {
    let mut graph = DependencyGraph::default();
    graph
        .add_node(DependencyNode {
            node_id: "template.cinematic".to_string(),
            kind: DependencyKind::SubTemplate,
            version: v(1, 0, 0),
            requires: vec![
                dep("pack.strings", DependencyKind::SamplePack, "^1.0.0", false)?,
                dep(
                    "plugin.reverb",
                    DependencyKind::AudioPlugin,
                    ">=2.0.0",
                    true,
                )?,
            ],
        })
        .map_err(|e| e.to_string())?;
    graph
        .add_node(DependencyNode {
            node_id: "pack.strings".to_string(),
            kind: DependencyKind::SamplePack,
            version: v(1, 4, 0),
            requires: Vec::new(),
        })
        .map_err(|e| e.to_string())?;

    let resolved = graph.resolve().map_err(|e| e.to_string())?;
    assert_eq!(
        resolved.load_order,
        vec!["pack.strings", "template.cinematic"]
    );
    assert!(resolved.external_requirements.contains_key("plugin.reverb"));

    let mut cyclic = DependencyGraph::default();
    for (id, next) in [
        ("node_a", "node_b"),
        ("node_b", "node_c"),
        ("node_c", "node_a"),
    ] {
        cyclic
            .add_node(DependencyNode {
                node_id: id.to_string(),
                kind: DependencyKind::SubTemplate,
                version: v(1, 0, 0),
                requires: vec![dep(next, DependencyKind::SubTemplate, "^1.0.0", false)?],
            })
            .map_err(|e| e.to_string())?;
    }
    assert!(matches!(
        cyclic.resolve(),
        Err(MigrationSpecError::CyclicDependency(_))
    ));

    let mut conflict = DependencyGraph::default();
    conflict
        .add_node(DependencyNode {
            node_id: "track.master".to_string(),
            kind: DependencyKind::SubTemplate,
            version: v(2, 0, 0),
            requires: vec![dep(
                "plugin.eq",
                DependencyKind::AudioPlugin,
                "^2.0.0",
                false,
            )?],
        })
        .map_err(|e| e.to_string())?;
    conflict
        .add_node(DependencyNode {
            node_id: "plugin.eq".to_string(),
            kind: DependencyKind::AudioPlugin,
            version: v(1, 0, 0),
            requires: Vec::new(),
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        conflict.resolve(),
        Err(MigrationSpecError::DependencyVersionConflict(_, _))
    ));
    Ok(())
}

#[test]
fn test_soft_degrade_placeholders_and_param_preservation() -> Result<(), String> {
    let mut inv = InstalledInventory::default();
    inv.register(InstalledAsset {
        dep_id: "plugin.pro.eq".to_string(),
        kind: DependencyKind::AudioPlugin,
        version: v(2, 1, 0),
        vendor: "UnboundAudio".to_string(),
    });
    inv.register(InstalledAsset {
        dep_id: "plugin.pro.eq".to_string(),
        kind: DependencyKind::AudioPlugin,
        version: v(2, 4, 2),
        vendor: "UnboundAudio".to_string(),
    });
    inv.register(InstalledAsset {
        dep_id: "sample.vintage.drums".to_string(),
        kind: DependencyKind::SamplePack,
        version: v(1, 0, 0),
        vendor: "RetroLab".to_string(),
    });

    let mut synth_dep = dep(
        "plugin.analog.synth",
        DependencyKind::AudioPlugin,
        ">=1.5.0",
        false,
    )?;
    synth_dep.fallback_profile = Some("直通旁路".to_string());
    synth_dep
        .captured_params
        .insert("cutoff_hz".to_string(), FieldValue::Float(1420.5));
    let mut drums_dep = dep(
        "sample.vintage.drums",
        DependencyKind::SamplePack,
        "^2.0.0",
        true,
    )?;
    drums_dep.captured_params.insert(
        "kit_slot".to_string(),
        FieldValue::Text("kit_808".to_string()),
    );
    let deps = vec![
        dep(
            "plugin.pro.eq",
            DependencyKind::AudioPlugin,
            "^2.0.0",
            false,
        )?,
        synth_dep,
        drums_dep,
    ];

    assert!(matches!(
        build_degrade_plan(&deps, &inv, DegradePolicy::StrictFailOnMissing),
        Err(MigrationSpecError::MissingRequiredDependency(_, _, _))
    ));
    assert!(matches!(
        build_degrade_plan(&deps, &inv, DegradePolicy::DegradeOptionalOnly),
        Err(MigrationSpecError::MissingRequiredDependency(_, _, _))
    ));

    let plan = build_degrade_plan(&deps, &inv, DegradePolicy::SoftDegradeAllMissing)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        plan.resolved_versions.get("plugin.pro.eq"),
        Some(&v(2, 4, 2))
    );

    let synth = plan
        .placeholders
        .get("plugin.analog.synth")
        .ok_or_else(|| "缺少插件占位符".to_string())?;
    assert_eq!(synth.placeholder_kind, PlaceholderKind::BypassPluginStub);
    assert!(synth.bypass_audio_routing);
    assert_eq!(
        synth.preserved_raw_params.get("cutoff_hz"),
        Some(&FieldValue::Float(1420.5))
    );
    assert!(synth.recovery_hint.contains("无损恢复"));

    let drums = plan
        .placeholders
        .get("sample.vintage.drums")
        .ok_or_else(|| "缺少采样包占位符".to_string())?;
    assert_eq!(drums.placeholder_kind, PlaceholderKind::SilentSamplerStub);
    assert!(!drums.bypass_audio_routing && plan.audio_integrity_score < 100);
    Ok(())
}

#[test]
fn test_multistep_path_planner_and_offline_atomic_rollback() -> Result<(), String> {
    let planner = build_planner().map_err(|e| e.to_string())?;
    let cheapest = planner
        .plan_path(&v(1, 0, 0), &v(2, 0, 0), PathPlanOptions::default())
        .map_err(|e| e.to_string())?;
    assert_eq!(cheapest.total_cost, 10);
    assert!(cheapest.has_lossy_step && !cheapest.all_reversible);

    let opts = PathPlanOptions {
        allow_lossy: false,
        require_reversible: true,
        max_hops: 8,
    };
    let lossless = planner
        .plan_path(&v(1, 0, 0), &v(2, 0, 0), opts)
        .map_err(|e| e.to_string())?;
    assert_eq!(lossless.total_cost, 25);
    assert!(!lossless.has_lossy_step && lossless.all_reversible);
    assert!(matches!(
        planner.plan_path(
            &v(1, 0, 0),
            &v(2, 0, 0),
            PathPlanOptions {
                max_hops: 1,
                ..opts
            }
        ),
        Err(MigrationSpecError::MigrationHopLimitExceeded(2, 1))
    ));
    assert!(matches!(
        planner.plan_path(&v(2, 0, 0), &v(1, 0, 0), opts),
        Err(MigrationSpecError::MigrationPathNotFound(_, _, _))
    ));

    let mut engine = OfflineMigrationEngine::new(planner);
    let (_, target) = build_schemas();
    let inv = InstalledInventory::default();

    let mut pkg = make_pkg("proj.synthwave.01", "合成器波模板");
    pkg.fields
        .insert("tempo_bpm".to_string(), FieldValue::Integer(118));
    pkg.fields
        .insert("master_gain".to_string(), FieldValue::Float(-6.0));
    pkg.fields.insert(
        "sample_root".to_string(),
        FieldValue::AssetRef("legacy_bank:drums".to_string()),
    );
    pkg.fields
        .insert("obsolete_flag".to_string(), FieldValue::Boolean(false));
    pkg.fields.insert(
        "future_note".to_string(),
        FieldValue::Text("保留扩展".to_string()),
    );
    let mut tape_dep = dep(
        "plugin.tape.sat",
        DependencyKind::AudioPlugin,
        "^1.0.0",
        false,
    )?;
    tape_dep
        .captured_params
        .insert("drive".to_string(), FieldValue::Float(4.2));
    pkg.dependencies.push(tape_dep);

    let ok_rep = engine
        .execute(
            &mut pkg,
            &target,
            &inv,
            DegradePolicy::SoftDegradeAllMissing,
            opts,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(ok_rep.status, MigrationStatus::Committed);
    assert_eq!(ok_rep.step_traces.len(), 2);
    assert_ne!(ok_rep.pre_checksum, ok_rep.final_checksum);
    assert_eq!(pkg.schema_version, v(2, 0, 0));
    assert_eq!(
        pkg.fields.get("master_gain_db"),
        Some(&FieldValue::Float(-3.0))
    );
    assert_eq!(
        pkg.unknown_fields.get("future_note"),
        Some(&FieldValue::Text("保留扩展".to_string()))
    );
    assert!(pkg.placeholders.contains_key("plugin.tape.sat"));

    let mut broken = make_pkg("proj.broken.01", "缺字段模板");
    broken
        .fields
        .insert("tempo_bpm".to_string(), FieldValue::Integer(120));
    broken.fields.insert(
        "sample_root".to_string(),
        FieldValue::AssetRef("legacy_bank:piano".to_string()),
    );
    let orig_sum = broken.compute_checksum();

    let rb_rep = engine
        .execute(
            &mut broken,
            &target,
            &inv,
            DegradePolicy::SoftDegradeAllMissing,
            opts,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(rb_rep.status, MigrationStatus::RolledBack);
    assert!(rb_rep.rollback_verified && rb_rep.final_checksum == orig_sum);
    assert_eq!(broken.compute_checksum(), orig_sum);
    assert_eq!(broken.schema_version, v(1, 0, 0));

    let mut tampered = SnapshotRecord::capture(7, &broken);
    tampered.pre_checksum = StateChecksum::compute(b"tampered");
    let mut restored = broken.clone();
    assert!(matches!(
        tampered.restore_and_verify(&mut restored),
        Err(MigrationSpecError::RollbackChecksumMismatch(_, _))
    ));
    Ok(())
}
