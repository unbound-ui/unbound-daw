use super::*;

fn err_str<T>(res: Result<T, BundleSpecError>) -> String {
    match res {
        Ok(_) => "预期返回错误但实际成功".to_string(),
        Err(e) => e.to_string(),
    }
}

fn build_sample_chain() -> Result<EffectChainSpec, BundleSpecError> {
    let mut chain = EffectChainSpec::new(
        ChainId::new("chain_vocal_main")?,
        "主唱处理效果链",
        ChainTopology::Serial,
        1024,
    )?;
    let mut eq_params = BTreeMap::new();
    eq_params.insert(ParamId::new("low_cut")?, 0.25);
    eq_params.insert(ParamId::new("air_gain")?, 0.55);
    let slot_eq = EffectSlotSpec {
        slot_id: EffectSlotId::new("slot_eq")?,
        order: 0,
        plugin_id: PluginId::new("plug_pro_eq")?,
        display_name: "均衡器".to_string(),
        bypassed: false,
        wet_mix: 1.0,
        input_gain_db: 0.0,
        output_gain_db: 0.0,
        preset_name: "人声清透".to_string(),
        state_fingerprint: compute_bytes_digest(b"eq-state-v1"),
        params: eq_params,
        sidechain_source: None,
        latency_samples: 128,
    };
    let mut comp_params = BTreeMap::new();
    comp_params.insert(ParamId::new("threshold")?, 0.45);
    comp_params.insert(ParamId::new("ratio")?, 0.4);
    let slot_comp = EffectSlotSpec {
        slot_id: EffectSlotId::new("slot_comp")?,
        order: 1,
        plugin_id: PluginId::new("plug_opto_comp")?,
        display_name: "光电压缩".to_string(),
        bypassed: false,
        wet_mix: 0.85,
        input_gain_db: 1.5,
        output_gain_db: -0.5,
        preset_name: "平滑贴耳".to_string(),
        state_fingerprint: compute_bytes_digest(b"comp-state-v1"),
        params: comp_params,
        sidechain_source: Some(TemplateId::new("tpl_kick")?),
        latency_samples: 256,
    };
    chain.add_slot(slot_eq)?;
    chain.add_slot(slot_comp)?;
    chain.register_macro(MacroSpec {
        id: MacroId::new("macro_warmth")?,
        name: "温暖度".to_string(),
        short_label: "温暖".to_string(),
        group: "音色".to_string(),
        default_value: 0.5,
        current_value: 0.5,
        unit: MacroUnit::Percent,
        min_display: 0.0,
        max_display: 100.0,
        step_count: None,
        locked: false,
        bipolar: false,
    })?;
    chain.register_macro(MacroSpec {
        id: MacroId::new("macro_punch")?,
        name: "冲击力".to_string(),
        short_label: "冲击".to_string(),
        group: "动态".to_string(),
        default_value: 0.3,
        current_value: 0.6,
        unit: MacroUnit::Decibels,
        min_display: -12.0,
        max_display: 12.0,
        step_count: Some(25),
        locked: false,
        bipolar: true,
    })?;
    chain.add_macro_binding(MacroBindingSpec {
        id: MacroBindingId::new("bind_warmth_air")?,
        macro_id: MacroId::new("macro_warmth")?,
        target_slot_id: EffectSlotId::new("slot_eq")?,
        target_param_id: ParamId::new("air_gain")?,
        min_value: 0.2,
        max_value: 0.9,
        curve: MacroCurve::Linear,
        inverted: false,
        weight: 1.0,
        priority: 1,
        enabled: true,
    })?;
    Ok(chain)
}

fn build_sample_bundle() -> Result<ExportBundleManifest, BundleSpecError> {
    let mut bundle = ExportBundleManifest::new(
        BundleId::new("bundle_vocal_pack_01")?,
        "人声母带模板包",
        ProjectId::new("proj_album_a")?,
        "专辑工程甲",
        1_735_776_000,
        SemVer::new(1, 2, 0),
        SemVer::new(1, 0, 0),
    )?;
    let chain = build_sample_chain()?;
    let mut tpl_vocal = TrackTemplateSpec::new(
        TemplateId::new("tpl_vocal")?,
        "主唱轨道模板",
        "人声",
        TrackKind::Audio,
        ChannelLayout::Stereo,
        "#3A86FF",
    )?;
    tpl_vocal.chain_id = Some(chain.id.clone());
    tpl_vocal.sends.push(TemplateSendSpec {
        target_template_id: Some(TemplateId::new("tpl_reverb_bus")?),
        target_bus_name: "大厅混响总线".to_string(),
        gain_db: -8.0,
        pan: 0.0,
        mode: SendMode::PostFader,
        muted: false,
    });
    tpl_vocal.automation_seeds.push(AutomationSeedPoint {
        beat_pos: 0.0,
        value: 0.5,
        curve_tension: 0.0,
    });
    tpl_vocal.automation_seeds.push(AutomationSeedPoint {
        beat_pos: 4.0,
        value: 0.75,
        curve_tension: 0.25,
    });

    let tpl_reverb = TrackTemplateSpec::new(
        TemplateId::new("tpl_reverb_bus")?,
        "大厅混响返送",
        "总线",
        TrackKind::Bus,
        ChannelLayout::Stereo,
        "#8338EC",
    )?;
    let tpl_kick = TrackTemplateSpec::new(
        TemplateId::new("tpl_kick")?,
        "底鼓触发轨",
        "鼓组",
        TrackKind::Audio,
        ChannelLayout::Mono,
        "#FF006E",
    )?;

    bundle.add_template(tpl_vocal)?;
    bundle.add_template(tpl_reverb)?;
    bundle.add_template(tpl_kick)?;
    bundle.add_chain(chain)?;

    bundle.add_plugin_requirement(PluginRequirement {
        id: PluginId::new("plug_pro_eq")?,
        name: "专业参量均衡".to_string(),
        vendor: "Unbound Audio".to_string(),
        format: PluginFormat::Clap,
        min_version: SemVer::new(1, 0, 0),
        recommended_version: SemVer::new(1, 2, 0),
        required_channels: 2,
        allow_format_fallback: true,
        fallback_plugin_id: None,
        supports_state_blob: true,
        sha256_hint: "abc123".to_string(),
    })?;
    bundle.add_plugin_requirement(PluginRequirement {
        id: PluginId::new("plug_opto_comp")?,
        name: "光电母带压缩".to_string(),
        vendor: "Unbound Audio".to_string(),
        format: PluginFormat::Vst3,
        min_version: SemVer::new(2, 0, 0),
        recommended_version: SemVer::new(2, 1, 0),
        required_channels: 2,
        allow_format_fallback: false,
        fallback_plugin_id: Some(PluginId::new("plug_comp_lite")?),
        supports_state_blob: true,
        sha256_hint: "def456".to_string(),
    })?;
    bundle.add_plugin_requirement(PluginRequirement {
        id: PluginId::new("plug_comp_lite")?,
        name: "轻量替代压缩".to_string(),
        vendor: "Unbound Audio".to_string(),
        format: PluginFormat::Internal,
        min_version: SemVer::new(1, 0, 0),
        recommended_version: SemVer::new(1, 0, 0),
        required_channels: 2,
        allow_format_fallback: true,
        fallback_plugin_id: None,
        supports_state_blob: false,
        sha256_hint: "lite789".to_string(),
    })?;
    bundle.add_asset(AssetManifestEntry {
        id: AssetId::new("asset_ir_hall")?,
        kind: AssetKind::ImpulseResponse,
        relative_path: "ir/concert_hall.wav".to_string(),
        size_bytes: 2048,
        digest: compute_bytes_digest(b"hall-ir-pcm"),
        required: true,
        source_project_id: Some(ProjectId::new("proj_album_a")?),
        mime_hint: "audio/wav".to_string(),
    })?;
    bundle.add_edge(DependencyEdge::new(
        "tpl_reverb_bus",
        "asset_ir_hall",
        DependencyKind::Asset,
        false,
    )?);
    bundle.rebuild_implicit_edges()?;
    bundle.seal();
    Ok(bundle)
}

fn build_matching_host() -> Result<HostEnvironment, BundleSpecError> {
    let mut env = HostEnvironment::new(
        "studio_workstation_1",
        SemVer::new(1, 5, 0),
        10 * 1024 * 1024,
    );
    env.installed_plugins.insert(
        PluginId::new("plug_pro_eq")?,
        InstalledPluginInfo {
            id: PluginId::new("plug_pro_eq")?,
            format: PluginFormat::Clap,
            version: SemVer::new(1, 2, 0),
            max_channels: 8,
            deprecated: false,
        },
    );
    env.installed_plugins.insert(
        PluginId::new("plug_opto_comp")?,
        InstalledPluginInfo {
            id: PluginId::new("plug_opto_comp")?,
            format: PluginFormat::Vst3,
            version: SemVer::new(2, 3, 0),
            max_channels: 4,
            deprecated: false,
        },
    );
    env.available_assets.insert(
        AssetId::new("asset_ir_hall")?,
        compute_bytes_digest(b"hall-ir-pcm"),
    );
    Ok(env)
}

#[test]
fn test_id_semver_and_validation_errors_in_chinese() -> Result<(), String> {
    let empty_err = err_str(TemplateId::new("   "));
    assert!(empty_err.contains("为空"), "实际错误: {empty_err}");

    let bad_char = err_str(PluginId::new("bad plugin$id"));
    assert!(bad_char.contains("非法字符"), "实际错误: {bad_char}");

    let bad_color = err_str(TrackTemplateSpec::new(
        TemplateId::new("t1").map_err(|e| e.to_string())?,
        "测试轨",
        "分类",
        TrackKind::Audio,
        ChannelLayout::Stereo,
        "123456",
    ));
    assert!(bad_color.contains("#RRGGBB"), "实际错误: {bad_color}");

    let v10 = SemVer::new(1, 2, 0);
    assert!(v10.is_compatible_with(SemVer::new(1, 1, 5)));
    assert!(!v10.is_compatible_with(SemVer::new(2, 0, 0)));
    assert!(SemVer::new(0, 3, 4).is_compatible_with(SemVer::new(0, 3, 1)));
    assert!(!SemVer::new(0, 4, 0).is_compatible_with(SemVer::new(0, 3, 0)));

    let parsed = SemVer::parse("2.10.3").map_err(|e| e.to_string())?;
    assert_eq!(parsed.to_string(), "2.10.3");
    assert!(err_str(SemVer::parse("1.2")).contains("x.y.z"));
    Ok(())
}

#[test]
fn test_track_template_constraints_and_sends() -> Result<(), String> {
    let mut midi_tpl = TrackTemplateSpec::new(
        TemplateId::new("tpl_midi").map_err(|e| e.to_string())?,
        "合成器MIDI",
        "乐器",
        TrackKind::Midi,
        ChannelLayout::Stereo,
        "#00BBF9",
    )
    .map_err(|e| e.to_string())?;
    midi_tpl.record_armed = true;
    assert!(err_str(midi_tpl.validate()).contains("音频录音预备"));

    midi_tpl.record_armed = false;
    midi_tpl.chain_id = Some(ChainId::new("chain_a").map_err(|e| e.to_string())?);
    assert!(err_str(midi_tpl.validate()).contains("插入效果链"));

    let mut audio_tpl = TrackTemplateSpec::new(
        TemplateId::new("tpl_audio").map_err(|e| e.to_string())?,
        "人声主轨",
        "人声",
        TrackKind::Audio,
        ChannelLayout::Stereo,
        "#FEE440",
    )
    .map_err(|e| e.to_string())?;
    audio_tpl.sends.push(TemplateSendSpec {
        target_template_id: Some(TemplateId::new("tpl_audio").map_err(|e| e.to_string())?),
        target_bus_name: "自环总线".to_string(),
        gain_db: 0.0,
        pan: 0.0,
        mode: SendMode::PostPan,
        muted: false,
    });
    assert!(err_str(audio_tpl.validate()).contains("自环"));
    audio_tpl.sends.clear();
    audio_tpl.automation_seeds.push(AutomationSeedPoint {
        beat_pos: 8.0,
        value: 0.2,
        curve_tension: 0.0,
    });
    audio_tpl.automation_seeds.push(AutomationSeedPoint {
        beat_pos: 4.0,
        value: 0.8,
        curve_tension: 0.0,
    });
    assert!(err_str(audio_tpl.validate()).contains("升序"));
    Ok(())
}

#[test]
fn test_effect_chain_reorder_remove_and_latency_budget() -> Result<(), String> {
    let mut chain = build_sample_chain().map_err(|e| e.to_string())?;
    assert_eq!(chain.estimated_latency_samples(), 384);
    let ordered = vec![
        EffectSlotId::new("slot_comp").map_err(|e| e.to_string())?,
        EffectSlotId::new("slot_eq").map_err(|e| e.to_string())?,
    ];
    chain.reorder_slots(&ordered).map_err(|e| e.to_string())?;
    assert_eq!(chain.slots[0].slot_id.as_str(), "slot_comp");
    assert_eq!(chain.slots[1].slot_id.as_str(), "slot_eq");

    chain.topology = ChainTopology::ParallelSplit;
    assert_eq!(chain.estimated_latency_samples(), 256);

    chain.total_latency_budget_samples = 200;
    assert!(err_str(chain.validate()).contains("预算"));
    chain.total_latency_budget_samples = 1024;

    chain
        .remove_slot(&EffectSlotId::new("slot_eq").map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(chain.slots.len(), 1);
    assert!(chain.macro_bindings.is_empty());
    Ok(())
}

#[test]
fn test_macro_curves_conflicts_and_snapshots() -> Result<(), String> {
    for curve in [
        MacroCurve::Linear,
        MacroCurve::Logarithmic,
        MacroCurve::Exponential,
        MacroCurve::SCurve,
        MacroCurve::InverseLinear,
    ] {
        for x in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let y = curve.evaluate(x);
            let inv = curve.invert(y);
            assert!(
                (inv - x).abs() < 1e-4,
                "曲线 {:?} 在 x={x} 往返偏差过大: y={y}, inv={inv}",
                curve
            );
        }
    }

    let mut chain = build_sample_chain().map_err(|e| e.to_string())?;
    chain
        .add_macro_binding(MacroBindingSpec {
            id: MacroBindingId::new("bind_punch_air").map_err(|e| e.to_string())?,
            macro_id: MacroId::new("macro_punch").map_err(|e| e.to_string())?,
            target_slot_id: EffectSlotId::new("slot_eq").map_err(|e| e.to_string())?,
            target_param_id: ParamId::new("air_gain").map_err(|e| e.to_string())?,
            min_value: 0.0,
            max_value: 1.0,
            curve: MacroCurve::Linear,
            inverted: false,
            weight: 3.0,
            priority: 10,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    assert!(err_str(chain.evaluate_macros(MacroConflictPolicy::Reject)).contains("宏"));

    let weighted = chain
        .evaluate_macros(MacroConflictPolicy::WeightedBlend)
        .map_err(|e| e.to_string())?;
    assert_eq!(weighted.conflicts.len(), 1);
    let key = MacroTargetKey {
        slot_id: EffectSlotId::new("slot_eq").map_err(|e| e.to_string())?,
        param_id: ParamId::new("air_gain").map_err(|e| e.to_string())?,
    };
    let punch_eff = 14.0 / 24.0;
    let wv = weighted.resolved_params.get(&key).copied().unwrap_or(-1.0);
    assert!((wv - (0.55 * 1.0 + punch_eff * 3.0) / 4.0).abs() < 1e-6);

    let prio = chain
        .evaluate_macros(MacroConflictPolicy::PriorityOrder)
        .map_err(|e| e.to_string())?;
    let pv = prio.resolved_params.get(&key).copied().unwrap_or(-1.0);
    assert!((pv - punch_eff).abs() < 1e-6);

    let snap_a = chain
        .capture_macro_snapshot("快照甲")
        .map_err(|e| e.to_string())?;
    chain
        .set_macro_value(
            &MacroId::new("macro_warmth").map_err(|e| e.to_string())?,
            0.9,
        )
        .map_err(|e| e.to_string())?;
    let snap_b = chain
        .capture_macro_snapshot("快照乙")
        .map_err(|e| e.to_string())?;
    assert_eq!(snap_a.diff_keys(&snap_b).len(), 1);

    if let Some(m) = chain
        .macros
        .get_mut(&MacroId::new("macro_warmth").map_err(|e| e.to_string())?)
    {
        m.locked = true;
    }
    assert!(
        err_str(chain.set_macro_value(
            &MacroId::new("macro_warmth").map_err(|e| e.to_string())?,
            0.1
        ))
        .contains("锁定")
    );
    let applied = chain
        .apply_macro_snapshot(&snap_a, true)
        .map_err(|e| e.to_string())?;
    assert_eq!(applied, 1);
    Ok(())
}

#[test]
fn test_bundle_resolution_fallback_and_missing_assets() -> Result<(), String> {
    let bundle = build_sample_bundle().map_err(|e| e.to_string())?;
    let env = build_matching_host().map_err(|e| e.to_string())?;
    let policy = ExportBundlePolicy::strict_production();

    let plan = bundle
        .resolve_dependencies(&env, &policy)
        .map_err(|e| e.to_string())?;
    assert!(plan.is_ready, "期望解析就绪，问题: {:?}", plan.issues);
    assert_eq!(
        plan.resolved_plugins
            .get(&PluginId::new("plug_pro_eq").map_err(|e| e.to_string())?),
        Some(&PluginResolutionStatus::MatchedExact)
    );
    assert_eq!(
        plan.resolved_plugins
            .get(&PluginId::new("plug_opto_comp").map_err(|e| e.to_string())?),
        Some(&PluginResolutionStatus::MatchedCompatible)
    );

    let mut env_fb = build_matching_host().map_err(|e| e.to_string())?;
    env_fb
        .installed_plugins
        .remove(&PluginId::new("plug_opto_comp").map_err(|e| e.to_string())?);
    env_fb.installed_plugins.insert(
        PluginId::new("plug_comp_lite").map_err(|e| e.to_string())?,
        InstalledPluginInfo {
            id: PluginId::new("plug_comp_lite").map_err(|e| e.to_string())?,
            format: PluginFormat::Internal,
            version: SemVer::new(1, 0, 0),
            max_channels: 2,
            deprecated: false,
        },
    );
    let plan_fb = bundle
        .resolve_dependencies(&env_fb, &policy)
        .map_err(|e| e.to_string())?;
    assert!(plan_fb.is_ready);
    assert_eq!(
        plan_fb
            .resolved_plugins
            .get(&PluginId::new("plug_opto_comp").map_err(|e| e.to_string())?),
        Some(&PluginResolutionStatus::MatchedFallback {
            fallback_id: PluginId::new("plug_comp_lite").map_err(|e| e.to_string())?
        })
    );

    env_fb.available_assets.clear();
    let plan_missing = bundle
        .resolve_dependencies(&env_fb, &policy)
        .map_err(|e| e.to_string())?;
    assert!(!plan_missing.is_ready);
    assert_eq!(plan_missing.missing_assets.len(), 1);
    Ok(())
}

#[test]
fn test_cycle_detection_and_cross_project_policy() -> Result<(), String> {
    let mut bundle = build_sample_bundle().map_err(|e| e.to_string())?;
    bundle.add_edge(
        DependencyEdge::new(
            "tpl_reverb_bus",
            "tpl_vocal",
            DependencyKind::SendTarget,
            false,
        )
        .map_err(|e| e.to_string())?,
    );
    bundle.seal();
    let err = err_str(bundle.compute_topo_order(16));
    assert!(err.contains("循环依赖"), "实际错误: {err}");

    let mut cross_bundle = build_sample_bundle().map_err(|e| e.to_string())?;
    cross_bundle
        .add_asset(AssetManifestEntry {
            id: AssetId::new("asset_ext_loop").map_err(|e| e.to_string())?,
            kind: AssetKind::AudioSample,
            relative_path: "loops/ext.wav".to_string(),
            size_bytes: 512,
            digest: compute_bytes_digest(b"ext-loop"),
            required: true,
            source_project_id: Some(ProjectId::new("proj_other").map_err(|e| e.to_string())?),
            mime_hint: "audio/wav".to_string(),
        })
        .map_err(|e| e.to_string())?;
    cross_bundle.seal();
    let env = build_matching_host().map_err(|e| e.to_string())?;
    let mut policy = ExportBundlePolicy::strict_production();
    policy.allow_cross_project_refs = false;
    assert!(err_str(cross_bundle.resolve_dependencies(&env, &policy)).contains("跨工程"));
    Ok(())
}

#[test]
fn test_subbundle_import_plan_diff_and_manifest_roundtrip() -> Result<(), String> {
    let bundle = build_sample_bundle().map_err(|e| e.to_string())?;
    let sub = bundle
        .extract_subbundle(
            BundleId::new("bundle_sub_vocal").map_err(|e| e.to_string())?,
            "主唱子包",
            &[TemplateId::new("tpl_vocal").map_err(|e| e.to_string())?],
        )
        .map_err(|e| e.to_string())?;
    assert!(sub.verify_checksum());
    assert!(
        sub.templates
            .contains_key(&TemplateId::new("tpl_vocal").map_err(|e| e.to_string())?)
    );
    assert!(
        sub.templates
            .contains_key(&TemplateId::new("tpl_reverb_bus").map_err(|e| e.to_string())?)
    );
    assert!(
        sub.chains
            .contains_key(&ChainId::new("chain_vocal_main").map_err(|e| e.to_string())?)
    );
    assert!(
        sub.assets
            .contains_key(&AssetId::new("asset_ir_hall").map_err(|e| e.to_string())?)
    );

    let mut existing_tpls = BTreeSet::new();
    existing_tpls.insert(TemplateId::new("tpl_vocal").map_err(|e| e.to_string())?);
    let existing_chains = BTreeSet::new();
    let existing_assets = BTreeSet::new();
    assert!(
        err_str(bundle.plan_import(
            ProjectId::new("proj_b").map_err(|e| e.to_string())?,
            &existing_tpls,
            &existing_chains,
            &existing_assets,
            ImportConflictStrategy::FailOnConflict,
        ))
        .contains("冲突")
    );
    let renamed = bundle
        .plan_import(
            ProjectId::new("proj_b").map_err(|e| e.to_string())?,
            &existing_tpls,
            &existing_chains,
            &existing_assets,
            ImportConflictStrategy::RenameOnConflict,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(renamed.conflict_count, 1);
    assert_eq!(renamed.renamed_count, 1);

    let mut modified = bundle.clone();
    modified.assets.insert(
        AssetId::new("asset_extra").map_err(|e| e.to_string())?,
        AssetManifestEntry {
            id: AssetId::new("asset_extra").map_err(|e| e.to_string())?,
            kind: AssetKind::Documentation,
            relative_path: "docs/readme.txt".to_string(),
            size_bytes: 128,
            digest: compute_bytes_digest(b"readme"),
            required: false,
            source_project_id: None,
            mime_hint: "text/plain".to_string(),
        },
    );
    let diff = bundle.diff_against(&modified);
    assert!(!diff.is_empty());
    assert_eq!(diff.added_assets.len(), 1);

    let encoded = bundle.encode_summary_manifest();
    let decoded = decode_summary_manifest(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded.bundle_id, bundle.bundle_id);
    assert_eq!(
        decoded.plugin_requirements.len(),
        bundle.plugin_requirements.len()
    );
    assert_eq!(decoded.assets.len(), bundle.assets.len());
    assert_eq!(decoded.edges.len(), bundle.edges.len());

    let health = bundle.health_report(&ExportBundlePolicy::strict_production());
    assert!(health.checksum_valid);
    assert!(health.ready_for_export);
    assert_eq!(health.error_count, 0);
    Ok(())
}
