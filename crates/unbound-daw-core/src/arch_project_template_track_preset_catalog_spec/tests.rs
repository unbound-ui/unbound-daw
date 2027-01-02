use super::*;

fn sample_plugin_dep(
    dep_id: &str,
    uid: &str,
    min_ver: SemVer,
    max_ver: Option<SemVer>,
    criticality: DependencyCriticality,
    fallback: FallbackBehavior,
) -> DependencySpec {
    DependencySpec {
        dep_id: dep_id.to_string(),
        target: DependencyTarget::Plugin {
            uid: uid.to_string(),
            display_name: format!("插件-{}", uid),
            format: PluginFormat::Clap,
            version_req: SemVerReq {
                min_inclusive: min_ver,
                max_exclusive: max_ver,
            },
            min_channels: 2,
        },
        criticality,
        fallback,
    }
}

fn sample_track_preset(
    id: &str,
    title: &str,
    tier: CatalogTier,
    category: &str,
    tags: &[&str],
    parent_preset_id: Option<&str>,
    deps: Vec<DependencySpec>,
) -> CatalogEntry {
    let mut tag_set = BTreeSet::new();
    for t in tags {
        tag_set.insert((*t).to_string());
    }
    CatalogEntry {
        id: id.to_string(),
        kind: CatalogItemKind::TrackPreset,
        tier,
        status: CatalogStatus::Active,
        title: title.to_string(),
        author: "Unbound 音频团队".to_string(),
        category: category.to_string(),
        sub_category: Some("混音链".to_string()),
        tags: tag_set,
        version: SemVer::new(1, 2, 0),
        schema_version: 1,
        created_at_epoch_sec: 1_700_000_000,
        updated_at_epoch_sec: 1_700_000_100,
        estimated_load_ms: 85,
        estimated_ram_mb: 64,
        favorite: false,
        usage_count: 0,
        last_used_epoch_sec: None,
        payload: CatalogEntryPayload::TrackPreset(TrackPresetDescriptor {
            track_kind: TrackKind::Audio,
            channel_layout: ChannelLayout::Stereo,
            insert_plugin_uids: vec!["eq.pro.v3".to_string()],
            send_bus_names: vec!["bus_reverb".to_string()],
            parent_preset_id: parent_preset_id.map(|s| s.to_string()),
            default_gain_centi_db: -300,
            default_pan_permille: 0,
            freeze_compatible: true,
        }),
        dependencies: deps,
    }
}

fn sample_project_template(
    id: &str,
    title: &str,
    preset_refs: &[(&str, &str)],
    bus_edges: &[(&str, &str)],
    deps: Vec<DependencySpec>,
) -> CatalogEntry {
    let mut blueprints = Vec::new();
    for (slot_name, preset_id) in preset_refs {
        blueprints.push(TrackSlotBlueprint {
            slot_name: (*slot_name).to_string(),
            track_kind: TrackKind::Audio,
            channel_layout: ChannelLayout::Stereo,
            preset_ref_id: Some((*preset_id).to_string()),
            bus_target: Some("bus_master".to_string()),
            initial_muted: false,
            initial_armed: false,
        });
    }
    let mut routing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (src, dst) in bus_edges {
        routing
            .entry((*src).to_string())
            .or_default()
            .insert((*dst).to_string());
    }
    let mut tags = BTreeSet::new();
    tags.insert("流行".to_string());
    tags.insert("母带".to_string());
    CatalogEntry {
        id: id.to_string(),
        kind: CatalogItemKind::ProjectTemplate,
        tier: CatalogTier::FactoryBuiltIn,
        status: CatalogStatus::Active,
        title: title.to_string(),
        author: "Unbound 音频团队".to_string(),
        category: "工程模板".to_string(),
        sub_category: Some("流行编曲".to_string()),
        tags,
        version: SemVer::new(2, 0, 0),
        schema_version: 1,
        created_at_epoch_sec: 1_700_000_000,
        updated_at_epoch_sec: 1_700_000_500,
        estimated_load_ms: 420,
        estimated_ram_mb: 512,
        favorite: true,
        usage_count: 10,
        last_used_epoch_sec: Some(1_700_000_900),
        payload: CatalogEntryPayload::ProjectTemplate(ProjectTemplateDescriptor {
            default_bpm_milli: 120_000,
            time_sig_num: 4,
            time_sig_den: 4,
            target_sample_rate_hz: 48_000,
            master_layout: ChannelLayout::Stereo,
            track_blueprints: blueprints,
            bus_routing_edges: routing,
        }),
        dependencies: deps,
    }
}

fn full_ready_env() -> InstalledEnvironment {
    let mut env = InstalledEnvironment::new(SemVer::new(2, 4, 0), 48_000, 2);
    env.enabled_features.insert("mpe_per_note".to_string());
    env.enabled_features.insert("ara_v2".to_string());
    env.plugins.insert(
        "eq.pro.v3".to_string(),
        PluginInventoryEntry {
            uid: "eq.pro.v3".to_string(),
            format: PluginFormat::Clap,
            version: SemVer::new(3, 1, 0),
            max_channels: 8,
            quarantined: false,
        },
    );
    env.plugins.insert(
        "comp.opt.v2".to_string(),
        PluginInventoryEntry {
            uid: "comp.opt.v2".to_string(),
            format: PluginFormat::Clap,
            version: SemVer::new(2, 0, 4),
            max_channels: 2,
            quarantined: false,
        },
    );
    env.sample_packs.insert(
        "pack.strings.core".to_string(),
        SamplePackInventoryEntry {
            pack_id: "pack.strings.core".to_string(),
            version: SemVer::new(1, 5, 0),
            installed_size_bytes: 2_000_000_000,
            checksum_hex: "0123456789abcdef".to_string(),
        },
    );
    env.impulse_responses
        .insert("ir.hall.vienna".to_string(), "abcdef0123456789".to_string());
    env.built_in_substitutes
        .insert("builtin.eq.basic".to_string());
    env
}

#[test]
fn register_override_remove_and_index_consistency() {
    let mut index = CatalogIndex::new();
    let base_preset = sample_track_preset(
        "preset.vocal.lead",
        "主唱人声链",
        CatalogTier::FactoryBuiltIn,
        "人声",
        &["人声", "主唱"],
        None,
        vec![sample_plugin_dep(
            "dep_eq",
            "eq.pro.v3",
            SemVer::new(3, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    assert!(
        index
            .register_entry(base_preset.clone(), ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let dup_err = index.register_entry(base_preset.clone(), ConflictPolicy::RejectDuplicate);
    assert!(matches!(
        dup_err,
        Err(CatalogError::DuplicateEntryId { .. })
    ));

    let mut user_override = base_preset;
    user_override.tier = CatalogTier::UserLocal;
    user_override.title = "主唱人声链（自定义覆盖）".to_string();
    user_override.tags.insert("自定义".to_string());
    assert!(
        index
            .register_entry(user_override, ConflictPolicy::AllowHigherTierOverride)
            .is_ok()
    );
    assert_eq!(index.len(), 1);
    assert!(index.verify_index_consistency().is_ok());

    let tmpl = sample_project_template(
        "tmpl.pop.vocal",
        "流行人声工程模板",
        &[("主唱轨", "preset.vocal.lead")],
        &[("bus_vocal", "bus_master")],
        vec![],
    );
    assert!(
        index
            .register_entry(tmpl, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let blocked_rm = index.remove_entry("preset.vocal.lead", false);
    assert!(matches!(
        blocked_rm,
        Err(CatalogError::EntryHasActiveDependents { .. })
    ));

    assert!(index.remove_entry("tmpl.pop.vocal", false).is_ok());
    assert!(index.remove_entry("preset.vocal.lead", false).is_ok());
    assert!(index.is_empty());
    assert!(index.verify_index_consistency().is_ok());
}

#[test]
fn transitive_validation_and_ready_verdict() {
    let mut index = CatalogIndex::new();
    let env = full_ready_env();

    let p_base = sample_track_preset(
        "preset.base.eq",
        "基础均衡预设",
        CatalogTier::FactoryBuiltIn,
        "人声",
        &["均衡"],
        None,
        vec![
            sample_plugin_dep(
                "dep_eq",
                "eq.pro.v3",
                SemVer::new(3, 0, 0),
                Some(SemVer::new(4, 0, 0)),
                DependencyCriticality::Required,
                FallbackBehavior::BlockLoad,
            ),
            DependencySpec {
                dep_id: "dep_ir".to_string(),
                target: DependencyTarget::ImpulseResponse {
                    asset_id: "ir.hall.vienna".to_string(),
                    relative_path: "reverbs/vienna_hall.wav".to_string(),
                    checksum_hex: "abcdef0123456789".to_string(),
                },
                criticality: DependencyCriticality::Required,
                fallback: FallbackBehavior::BypassSlot,
            },
        ],
    );
    let p_child = sample_track_preset(
        "preset.vocal.chain",
        "进阶人声链",
        CatalogTier::OfficialExpansion,
        "人声",
        &["压缩"],
        Some("preset.base.eq"),
        vec![sample_plugin_dep(
            "dep_comp",
            "comp.opt.v2",
            SemVer::new(2, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    let tmpl = sample_project_template(
        "tmpl.studio.full",
        "完整棚录工程模板",
        &[("主唱", "preset.vocal.chain")],
        &[("bus_vocal", "bus_master")],
        vec![
            DependencySpec {
                dep_id: "dep_pack".to_string(),
                target: DependencyTarget::SamplePack {
                    pack_id: "pack.strings.core".to_string(),
                    display_name: "核心弦乐包".to_string(),
                    version_req: SemVerReq::at_least(SemVer::new(1, 0, 0)),
                    min_size_bytes: 1_000_000_000,
                    checksum_hex: Some("0123456789abcdef".to_string()),
                },
                criticality: DependencyCriticality::Required,
                fallback: FallbackBehavior::BlockLoad,
            },
            DependencySpec {
                dep_id: "dep_feat".to_string(),
                target: DependencyTarget::EngineFeature {
                    feature_key: "mpe_per_note".to_string(),
                    min_engine_version: SemVer::new(2, 0, 0),
                },
                criticality: DependencyCriticality::Required,
                fallback: FallbackBehavior::BlockLoad,
            },
            DependencySpec {
                dep_id: "dep_audio".to_string(),
                target: DependencyTarget::AudioSpec {
                    min_sample_rate_hz: 44_100,
                    max_sample_rate_hz: 96_000,
                    min_output_channels: 2,
                },
                criticality: DependencyCriticality::Required,
                fallback: FallbackBehavior::BlockLoad,
            },
        ],
    );

    assert!(
        index
            .register_entry(p_base, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(p_child, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(tmpl, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let report_res = index.validate_entry_dependencies("tmpl.studio.full", &env);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.verdict, ValidationVerdict::Ready);
        assert_eq!(report.readiness_score_bps, 10_000);
        assert_eq!(report.blocking_count, 0);
        assert_eq!(report.degraded_count, 0);
        assert_eq!(report.warning_count, 0);
        assert_eq!(
            report.resolved_preset_order,
            vec![
                "preset.base.eq".to_string(),
                "preset.vocal.chain".to_string(),
                "tmpl.studio.full".to_string(),
            ]
        );
    }
}

#[test]
fn detects_cyclic_preset_dependencies_and_bus_routing_cycles() {
    let mut index = CatalogIndex::new();
    let p_a = sample_track_preset(
        "preset.cycle.a",
        "循环预设甲",
        CatalogTier::UserLocal,
        "测试",
        &["循环"],
        Some("preset.cycle.b"),
        vec![],
    );
    let p_b = sample_track_preset(
        "preset.cycle.b",
        "循环预设乙",
        CatalogTier::UserLocal,
        "测试",
        &["循环"],
        Some("preset.cycle.a"),
        vec![],
    );
    assert!(
        index
            .register_entry(p_a, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(p_b, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let env = full_ready_env();
    let rep_res = index.validate_entry_dependencies("preset.cycle.a", &env);
    assert!(rep_res.is_ok());
    if let Ok(rep) = rep_res {
        assert_eq!(rep.verdict, ValidationVerdict::Blocked);
        assert!(
            rep.issues
                .iter()
                .any(|i| i.code == IssueCode::CyclicPresetDependency)
        );
    }

    let cyclic_tmpl = sample_project_template(
        "tmpl.bus.cycle",
        "环路总线模板",
        &[],
        &[("bus_a", "bus_b"), ("bus_b", "bus_a")],
        vec![],
    );
    let reg_err = index.register_entry(cyclic_tmpl, ConflictPolicy::RejectDuplicate);
    assert!(matches!(reg_err, Err(CatalogError::BusRoutingCycle { .. })));
}

#[test]
fn detects_transitive_version_range_conflict() {
    let mut index = CatalogIndex::new();
    let p_old = sample_track_preset(
        "preset.req.old",
        "旧版插件需求预设",
        CatalogTier::FactoryBuiltIn,
        "混音",
        &["旧版"],
        None,
        vec![sample_plugin_dep(
            "dep_eq_old",
            "eq.pro.v3",
            SemVer::new(2, 0, 0),
            Some(SemVer::new(3, 0, 0)),
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    let p_new = sample_track_preset(
        "preset.req.new",
        "新版插件需求预设",
        CatalogTier::FactoryBuiltIn,
        "混音",
        &["新版"],
        None,
        vec![sample_plugin_dep(
            "dep_eq_new",
            "eq.pro.v3",
            SemVer::new(3, 0, 0),
            Some(SemVer::new(4, 0, 0)),
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    let tmpl = sample_project_template(
        "tmpl.conflict",
        "版本冲突模板",
        &[("轨一", "preset.req.old"), ("轨二", "preset.req.new")],
        &[],
        vec![],
    );
    assert!(
        index
            .register_entry(p_old, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(p_new, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(tmpl, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let env = full_ready_env();
    let rep_res = index.validate_entry_dependencies("tmpl.conflict", &env);
    assert!(rep_res.is_ok());
    if let Ok(rep) = rep_res {
        assert_eq!(rep.verdict, ValidationVerdict::Blocked);
        assert!(
            rep.issues
                .iter()
                .any(|i| i.code == IssueCode::VersionRangeConflict)
        );
    }
}

#[test]
fn fallback_degraded_vs_missing_substitute_blocked() {
    let mut index = CatalogIndex::new();
    let p_degraded = sample_track_preset(
        "preset.degraded",
        "可降级替代预设",
        CatalogTier::UserLocal,
        "混音",
        &["降级"],
        None,
        vec![sample_plugin_dep(
            "dep_missing_ok",
            "eq.boutique.v9",
            SemVer::new(1, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::SubstituteBuiltIn("builtin.eq.basic".to_string()),
        )],
    );
    let p_missing_sub = sample_track_preset(
        "preset.missing.sub",
        "替代模块亦缺失预设",
        CatalogTier::UserLocal,
        "混音",
        &["阻塞"],
        None,
        vec![sample_plugin_dep(
            "dep_missing_sub",
            "eq.boutique.v9",
            SemVer::new(1, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::SubstituteBuiltIn("builtin.nonexistent".to_string()),
        )],
    );
    assert!(
        index
            .register_entry(p_degraded, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(p_missing_sub, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let env = full_ready_env();
    if let Ok(rep_deg) = index.validate_entry_dependencies("preset.degraded", &env) {
        assert_eq!(rep_deg.verdict, ValidationVerdict::DegradedFallback);
        assert_eq!(rep_deg.blocking_count, 0);
        assert_eq!(rep_deg.degraded_count, 1);
    } else {
        assert!(false, "可降级预设校验不应返回错误");
    }

    if let Ok(rep_blk) = index.validate_entry_dependencies("preset.missing.sub", &env) {
        assert_eq!(rep_blk.verdict, ValidationVerdict::Blocked);
        assert!(
            rep_blk
                .issues
                .iter()
                .any(|i| i.code == IssueCode::FallbackSubstituteMissing)
        );
    } else {
        assert!(false, "替代缺失预设校验不应返回错误");
    }
}

#[test]
fn query_facets_sorting_and_compatibility_filter() {
    let mut index = CatalogIndex::new();
    let p1 = sample_track_preset(
        "preset.drum.bus",
        "鼓组总线压缩",
        CatalogTier::FactoryBuiltIn,
        "鼓组",
        &["总线", "压缩"],
        None,
        vec![sample_plugin_dep(
            "dep_ok",
            "eq.pro.v3",
            SemVer::new(3, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    let p2 = sample_track_preset(
        "preset.drum.snare",
        "军鼓冲击链",
        CatalogTier::UserLocal,
        "鼓组",
        &["军鼓", "压缩"],
        None,
        vec![sample_plugin_dep(
            "dep_absent",
            "transient.shaper.v4",
            SemVer::new(4, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    assert!(
        index
            .register_entry(p1, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(p2, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(index.record_usage("preset.drum.bus", 1_700_001_000).is_ok());

    let env = full_ready_env();
    let mut q = CatalogQuery::all();
    q.category = Some("鼓组".to_string());
    q.required_tags.insert("压缩".to_string());
    q.sort_by = CatalogSortKey::UsageCountDesc;

    let all_res = index.query(&q, Some(&env), false);
    assert!(all_res.is_ok());
    if let Ok(r) = all_res {
        assert_eq!(r.total_matched, 2);
        assert_eq!(r.hits[0].entry_id, "preset.drum.bus");
        assert_eq!(r.facets.by_category.get("鼓组"), Some(&2));
    }

    let compat_res = index.query(&q, Some(&env), true);
    assert!(compat_res.is_ok());
    if let Ok(r) = compat_res {
        assert_eq!(r.total_matched, 1);
        assert_eq!(r.hits[0].entry_id, "preset.drum.bus");
    }
}

#[test]
fn plugin_change_impact_and_catalog_audit() {
    let mut index = CatalogIndex::new();
    let p = sample_track_preset(
        "preset.lead.eq",
        "主旋律均衡",
        CatalogTier::FactoryBuiltIn,
        "乐器",
        &["主旋律"],
        None,
        vec![sample_plugin_dep(
            "dep_eq",
            "eq.pro.v3",
            SemVer::new(3, 0, 0),
            None,
            DependencyCriticality::Required,
            FallbackBehavior::BlockLoad,
        )],
    );
    let tmpl = sample_project_template(
        "tmpl.score.main",
        "影视配乐主模板",
        &[("主旋律轨", "preset.lead.eq")],
        &[],
        vec![],
    );
    assert!(
        index
            .register_entry(p, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(tmpl, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let before_env = full_ready_env();
    let mut after_env = before_env.clone();
    after_env.plugins.remove("eq.pro.v3");

    let impact_res = index.analyze_plugin_change_impact("eq.pro.v3", &before_env, &after_env);
    assert!(impact_res.is_ok());
    if let Ok(impact) = impact_res {
        assert!(impact.impacted_entry_ids.contains("preset.lead.eq"));
        assert!(impact.impacted_entry_ids.contains("tmpl.score.main"));
        assert!(impact.newly_blocked_entries.contains("preset.lead.eq"));
        assert!(impact.newly_blocked_entries.contains("tmpl.score.main"));
    }

    let audit_res = index.audit_against_environment(&after_env);
    assert!(audit_res.is_ok());
    if let Ok(audit) = audit_res {
        assert_eq!(audit.total_entries, 2);
        assert_eq!(audit.blocked_count, 2);
        assert!(audit.missing_plugins.contains_key("eq.pro.v3"));
    }
}

#[test]
fn manifest_integrity_tamper_detection_and_diff() {
    let mut index = CatalogIndex::new();
    let p1 = sample_track_preset(
        "preset.mix.a",
        "混音预设甲",
        CatalogTier::FactoryBuiltIn,
        "混音",
        &["基础"],
        None,
        vec![],
    );
    assert!(
        index
            .register_entry(p1, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let m1 = index.export_manifest(1_700_010_000);
    assert!(CatalogIndex::verify_manifest_integrity(&m1).is_ok());

    let mut tampered = m1.clone();
    tampered.manifest_checksum_fnv64 ^= 0x0000_0000_0000_00ff;
    let tamper_err = CatalogIndex::verify_manifest_integrity(&tampered);
    assert!(matches!(
        tamper_err,
        Err(CatalogError::ManifestIntegrityMismatch { .. })
    ));

    let mut p1_v2 = sample_track_preset(
        "preset.mix.a",
        "混音预设甲升级版",
        CatalogTier::FactoryBuiltIn,
        "混音",
        &["基础", "升级"],
        None,
        vec![],
    );
    p1_v2.version = SemVer::new(1, 3, 0);
    assert!(
        index
            .register_entry(p1_v2, ConflictPolicy::OverwriteExisting)
            .is_ok()
    );

    let p2 = sample_track_preset(
        "preset.mix.b",
        "混音预设乙",
        CatalogTier::UserLocal,
        "混音",
        &["新增"],
        None,
        vec![],
    );
    assert!(
        index
            .register_entry(p2, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let m2 = index.export_manifest(1_700_020_000);
    assert!(CatalogIndex::verify_manifest_integrity(&m2).is_ok());

    let diff = CatalogIndex::diff_manifests(&m1, &m2);
    assert!(diff.added_ids.contains("preset.mix.b"));
    assert!(diff.removed_ids.is_empty());
    assert_eq!(
        diff.version_changed_ids.get("preset.mix.a"),
        Some(&(SemVer::new(1, 2, 0), SemVer::new(1, 3, 0)))
    );
    assert!(diff.content_modified_ids.contains("preset.mix.a"));
}

#[test]
fn deprecated_and_quarantined_preset_ref_diagnostics_and_orphans() {
    let mut index = CatalogIndex::new();
    let p_dep = sample_track_preset(
        "preset.old.reverb",
        "旧版混响预设",
        CatalogTier::FactoryBuiltIn,
        "空间",
        &["混响"],
        None,
        vec![],
    );
    let p_orphan = sample_track_preset(
        "preset.unused.delay",
        "孤立延迟预设",
        CatalogTier::UserLocal,
        "空间",
        &["延迟"],
        None,
        vec![],
    );
    let tmpl = sample_project_template(
        "tmpl.space.check",
        "空间预设检查模板",
        &[("混响返回", "preset.old.reverb")],
        &[],
        vec![],
    );
    assert!(
        index
            .register_entry(p_dep, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(p_orphan, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );
    assert!(
        index
            .register_entry(tmpl, ConflictPolicy::RejectDuplicate)
            .is_ok()
    );

    let orphans = index.find_orphan_presets();
    assert!(orphans.contains("preset.unused.delay"));
    assert!(!orphans.contains("preset.old.reverb"));

    assert!(
        index
            .set_status(
                "preset.old.reverb",
                CatalogStatus::Deprecated,
                1_700_005_000
            )
            .is_ok()
    );
    let env = full_ready_env();
    if let Ok(rep) = index.validate_entry_dependencies("tmpl.space.check", &env) {
        assert_eq!(rep.verdict, ValidationVerdict::ReadyWithWarnings);
        assert!(
            rep.issues
                .iter()
                .any(|i| i.code == IssueCode::PresetReferenceDeprecated)
        );
    } else {
        assert!(false, "弃用预设引用校验不应失败");
    }

    assert!(
        index
            .set_status(
                "preset.old.reverb",
                CatalogStatus::Quarantined,
                1_700_006_000
            )
            .is_ok()
    );
    if let Ok(rep) = index.validate_entry_dependencies("tmpl.space.check", &env) {
        assert_eq!(rep.verdict, ValidationVerdict::Blocked);
        assert!(
            rep.issues
                .iter()
                .any(|i| i.code == IssueCode::PresetReferenceQuarantined)
        );
    } else {
        assert!(false, "隔离预设引用校验不应失败");
    }
}

#[test]
fn validation_rejects_invalid_specs_with_simplified_chinese_errors() {
    let bad_ver = SemVerReq::bounded(SemVer::new(2, 0, 0), SemVer::new(2, 0, 0));
    assert!(matches!(
        bad_ver,
        Err(CatalogError::InvalidVersionRange { .. })
    ));
    if let Err(e) = bad_ver {
        let msg = e.to_string();
        assert!(msg.contains("语义版本区间无效"));
    }

    let bad_ir = DependencySpec {
        dep_id: "dep_bad_path".to_string(),
        target: DependencyTarget::ImpulseResponse {
            asset_id: "ir.escape".to_string(),
            relative_path: "../secret/ir.wav".to_string(),
            checksum_hex: "0123456789abcdef".to_string(),
        },
        criticality: DependencyCriticality::Required,
        fallback: FallbackBehavior::BlockLoad,
    };
    let ir_err = bad_ir.validate();
    assert!(matches!(
        ir_err,
        Err(CatalogError::InvalidDependencySpec { .. })
    ));
    if let Err(e) = ir_err {
        assert!(e.to_string().contains("素材相对路径非法"));
    }

    let bad_layout = ChannelLayout::AmbisonicsOrder(9).validate();
    assert!(matches!(
        bad_layout,
        Err(CatalogError::InvalidChannelLayout { .. })
    ));
}
