use super::*;

fn default_auto_flags() -> ParamCapabilityFlags {
    ParamCapabilityFlags {
        automatable: true,
        can_ramp: true,
        ..ParamCapabilityFlags::default()
    }
}

fn sample_vst3_manifest() -> Vst3PluginParamManifest {
    Vst3PluginParamManifest {
        plugin_uid: "vst3.unbound.synth.v1".to_string(),
        plugin_name: "Unbound PolySynth".to_string(),
        units: vec![
            Vst3UnitDescriptor {
                unit_id: 0,
                parent_unit_id: 0,
                name: "主控单元".to_string(),
                program_list_id: Some(100),
            },
            Vst3UnitDescriptor {
                unit_id: 1,
                parent_unit_id: 0,
                name: "Filter".to_string(),
                program_list_id: None,
            },
            Vst3UnitDescriptor {
                unit_id: 2,
                parent_unit_id: 1,
                name: "Lowpass Stage".to_string(),
                program_list_id: Some(200),
            },
        ],
        params: vec![
            Vst3ParamDescriptor {
                param_id: 10,
                unit_id: 2,
                title: "Cutoff".to_string(),
                short_title: "Cut".to_string(),
                units: "Hz".to_string(),
                step_count: 0,
                default_normalized: 0.5,
                min_plain: 20.0,
                max_plain: 20000.0,
                scale: ValueScaleKind::Logarithmic,
                unit_kind: PhysicalUnitKind::Hertz,
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
            Vst3ParamDescriptor {
                param_id: 11,
                unit_id: 0,
                title: "Bypass".to_string(),
                short_title: "Byp".to_string(),
                units: String::new(),
                step_count: 1,
                default_normalized: 0.0,
                min_plain: 0.0,
                max_plain: 1.0,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Boolean,
                flags: ParamCapabilityFlags {
                    automatable: true,
                    bypass: true,
                    ..ParamCapabilityFlags::default()
                },
                enum_labels: Vec::new(),
            },
            Vst3ParamDescriptor {
                param_id: 12,
                unit_id: 2,
                title: "Filter Mode".to_string(),
                short_title: "Mode".to_string(),
                units: String::new(),
                step_count: 2,
                default_normalized: 0.5,
                min_plain: 0.0,
                max_plain: 2.0,
                scale: ValueScaleKind::IndexedEnum,
                unit_kind: PhysicalUnitKind::Indexed,
                flags: default_auto_flags(),
                enum_labels: vec!["LP12".to_string(), "LP24".to_string(), "BP12".to_string()],
            },
        ],
    }
}

#[test]
fn test_vst3_unit_tree_mapping_and_program_list_binding() -> Result<(), String> {
    let manifest = NativePluginManifest::Vst3(sample_vst3_manifest());
    let tree = UnifiedParamUnitTree::build(&manifest, &TreeMappingConfig::default())
        .map_err(|e| e.message_zh())?;

    assert_eq!(tree.format, PluginFormat::Vst3);
    assert_eq!(tree.units.len(), 3);
    assert_eq!(tree.params.len(), 3);

    let root = tree
        .get_unit(tree.root_unit_id)
        .map_err(|e| e.message_zh())?;
    assert_eq!(root.program_list_id, Some(100));
    assert_eq!(root.canonical_path, "/");

    let stage = tree
        .find_unit_by_path("/Filter/Lowpass_Stage")
        .ok_or_else(|| "未找到低通子单元".to_string())?;
    assert_eq!(stage.depth, 2);
    assert_eq!(stage.program_list_id, Some(200));

    let cutoff = tree
        .find_param_by_native(&NativeParamKey::Vst3 { param_id: 10 })
        .ok_or_else(|| "未找到 Cutoff 参数".to_string())?;
    assert_eq!(cutoff.canonical_path, "/Filter/Lowpass_Stage/Cutoff");
    let expected_mid = (20.0f64 * 20000.0f64).sqrt();
    assert!((cutoff.value_range.default_plain - expected_mid).abs() < 1e-6);

    let breadcrumb = tree
        .breadcrumb_for_param(cutoff.id)
        .map_err(|e| e.message_zh())?;
    assert_eq!(
        breadcrumb,
        vec![
            "主控单元".to_string(),
            "Filter".to_string(),
            "Lowpass Stage".to_string(),
            "Cutoff".to_string(),
        ]
    );

    let bypass = tree
        .find_param_by_native(&NativeParamKey::Vst3 { param_id: 11 })
        .ok_or_else(|| "未找到 Bypass 参数".to_string())?;
    assert_eq!(bypass.value_range.scale, ValueScaleKind::Boolean);
    assert!(bypass.flags.stepped);

    let flat = tree.flatten_preorder();
    assert_eq!(flat.len(), 6);
    assert!(flat[0].is_unit);
    assert_eq!(flat[0].depth, 0);
    Ok(())
}

#[test]
fn test_clap_implicit_module_path_tree_and_polyphonic_modulation() -> Result<(), String> {
    let messy_module = ["", "Oscillator", "", "Osc 1", "Pitch", ""].join("/");
    let manifest = ClapPluginParamManifest {
        plugin_id: "org.unbound.clap.poly".to_string(),
        plugin_name: "Unbound CLAP Poly".to_string(),
        params: vec![
            ClapParamDescriptor {
                param_id: 1,
                name: "Detune".to_string(),
                module_path: messy_module,
                min_value: -100.0,
                max_value: 100.0,
                default_value: 0.0,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Cents,
                unit_label: "ct".to_string(),
                flags: ParamCapabilityFlags {
                    automatable: true,
                    automatable_per_note_id: true,
                    modulatable: true,
                    modulatable_per_note_id: true,
                    ..ParamCapabilityFlags::default()
                },
                enum_labels: Vec::new(),
            },
            ClapParamDescriptor {
                param_id: 2,
                name: "Master Gain".to_string(),
                module_path: String::new(),
                min_value: -60.0,
                max_value: 12.0,
                default_value: 0.0,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Decibels,
                unit_label: "dB".to_string(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
        ],
    };

    let tree = UnifiedParamUnitTree::build_from_clap(&manifest, &TreeMappingConfig::default())
        .map_err(|e| e.message_zh())?;

    assert_eq!(tree.units.len(), 4);
    let pitch_unit = tree
        .find_unit_by_path("/Oscillator/Osc_1/Pitch")
        .ok_or_else(|| "未自动生成 CLAP 隐式模块树".to_string())?;
    assert_eq!(pitch_unit.depth, 3);

    let detune = tree
        .find_param_by_path("/Oscillator/Osc_1/Pitch/Detune")
        .ok_or_else(|| "未找到 Detune 参数".to_string())?;
    assert!(detune.flags.supports_polyphonic_modulation());
    assert!(detune.flags.supports_polyphonic_automation());

    let poly_params = tree
        .query_params(&ParamFilterQuery {
            only_polyphonic_modulatable: true,
            ..ParamFilterQuery::default()
        })
        .map_err(|e| e.message_zh())?;
    assert_eq!(poly_params.len(), 1);
    assert_eq!(poly_params[0].id, detune.id);

    let bad_manifest = ClapPluginParamManifest {
        plugin_id: "org.unbound.clap.bad".to_string(),
        plugin_name: "Bad Path".to_string(),
        params: vec![ClapParamDescriptor {
            param_id: 9,
            name: "Leak".to_string(),
            module_path: "Osc/../Secret".to_string(),
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.5,
            scale: ValueScaleKind::Linear,
            unit_kind: PhysicalUnitKind::Generic,
            unit_label: String::new(),
            flags: default_auto_flags(),
            enum_labels: Vec::new(),
        }],
    };
    let err = UnifiedParamUnitTree::build_from_clap(&bad_manifest, &TreeMappingConfig::default());
    assert!(matches!(
        err,
        Err(ParamUnitTreeError::InvalidPathSegment { .. })
    ));
    Ok(())
}

#[test]
fn test_auv2_clump_and_auv3_nested_group_mapping() -> Result<(), String> {
    let auv2 = AuPluginParamManifest {
        component_uid: "aufx:eq01:UNBD".to_string(),
        plugin_name: "Unbound EQ v2".to_string(),
        is_v3: false,
        clumps: vec![
            AuClumpDescriptor {
                clump_id: 1,
                name: "Low Band".to_string(),
            },
            AuClumpDescriptor {
                clump_id: 2,
                name: "Unused Band".to_string(),
            },
        ],
        groups: Vec::new(),
        params: vec![AuParamDescriptor {
            address: 1001,
            scope: AuScope::Global,
            element: 0,
            identifier: "low_gain".to_string(),
            display_name: "Low Gain".to_string(),
            clump_id: Some(1),
            group_identifier: None,
            min_value: -18.0,
            max_value: 18.0,
            default_value: 0.0,
            scale: ValueScaleKind::Linear,
            unit_kind: PhysicalUnitKind::Decibels,
            unit_label: "dB".to_string(),
            flags: default_auto_flags(),
            enum_labels: Vec::new(),
        }],
    };

    let mut cfg = TreeMappingConfig::default();
    cfg.prune_empty_units = true;
    let tree_v2 = UnifiedParamUnitTree::build_from_au(&auv2, &cfg).map_err(|e| e.message_zh())?;
    assert_eq!(tree_v2.format, PluginFormat::AuV2);
    assert_eq!(tree_v2.units.len(), 2);
    assert!(tree_v2.find_unit_by_path("/Unused_Band").is_none());
    assert!(
        tree_v2
            .find_param_by_native(&NativeParamKey::Au {
                address: 1001,
                scope: AuScope::Global,
                element: 0,
            })
            .is_some()
    );

    let auv3 = AuPluginParamManifest {
        component_uid: "aumu:syn3:UNBD".to_string(),
        plugin_name: "Unbound Synth v3".to_string(),
        is_v3: true,
        clumps: Vec::new(),
        groups: vec![
            AuGroupNodeDescriptor {
                identifier: "fx".to_string(),
                display_name: "效果器".to_string(),
                parent_identifier: None,
            },
            AuGroupNodeDescriptor {
                identifier: "reverb".to_string(),
                display_name: "混响".to_string(),
                parent_identifier: Some("fx".to_string()),
            },
        ],
        params: vec![AuParamDescriptor {
            address: 0x1000_0001,
            scope: AuScope::Part,
            element: 2,
            identifier: "decay_time".to_string(),
            display_name: "衰减时间".to_string(),
            clump_id: None,
            group_identifier: Some("reverb".to_string()),
            min_value: 0.1,
            max_value: 20.0,
            default_value: 2.5,
            scale: ValueScaleKind::Logarithmic,
            unit_kind: PhysicalUnitKind::Seconds,
            unit_label: "s".to_string(),
            flags: default_auto_flags(),
            enum_labels: Vec::new(),
        }],
    };
    let tree_v3 = UnifiedParamUnitTree::build_from_au(&auv3, &TreeMappingConfig::default())
        .map_err(|e| e.message_zh())?;
    assert_eq!(tree_v3.format, PluginFormat::AuV3);
    assert_eq!(tree_v3.units.len(), 3);
    let decay = tree_v3
        .find_param_by_path("/fx/reverb/decay_time")
        .ok_or_else(|| "未找到 AUv3 衰减时间参数".to_string())?;
    assert_eq!(decay.display_name, "衰减时间");
    Ok(())
}

#[test]
fn test_cycle_detection_and_orphan_policies() -> Result<(), String> {
    let cyclic_vst3 = Vst3PluginParamManifest {
        plugin_uid: "vst3.cycle".to_string(),
        plugin_name: "Cyclic VST3".to_string(),
        units: vec![
            Vst3UnitDescriptor {
                unit_id: 0,
                parent_unit_id: 0,
                name: "Root".to_string(),
                program_list_id: None,
            },
            Vst3UnitDescriptor {
                unit_id: 1,
                parent_unit_id: 2,
                name: "A".to_string(),
                program_list_id: None,
            },
            Vst3UnitDescriptor {
                unit_id: 2,
                parent_unit_id: 1,
                name: "B".to_string(),
                program_list_id: None,
            },
        ],
        params: Vec::new(),
    };
    let err = UnifiedParamUnitTree::build_from_vst3(&cyclic_vst3, &TreeMappingConfig::default());
    assert!(matches!(
        err,
        Err(ParamUnitTreeError::UnitCycleDetected { .. })
    ));

    let orphan_vst3 = Vst3PluginParamManifest {
        plugin_uid: "vst3.orphan".to_string(),
        plugin_name: "Orphan VST3".to_string(),
        units: vec![Vst3UnitDescriptor {
            unit_id: 0,
            parent_unit_id: 0,
            name: "Root".to_string(),
            program_list_id: None,
        }],
        params: vec![Vst3ParamDescriptor {
            param_id: 77,
            unit_id: 999,
            title: "Lost Knob".to_string(),
            short_title: "Lost".to_string(),
            units: String::new(),
            step_count: 0,
            default_normalized: 0.25,
            min_plain: 0.0,
            max_plain: 100.0,
            scale: ValueScaleKind::Linear,
            unit_kind: PhysicalUnitKind::Percent,
            flags: default_auto_flags(),
            enum_labels: Vec::new(),
        }],
    };

    let mut reject_cfg = TreeMappingConfig::default();
    reject_cfg.orphan_policy = OrphanPolicy::Reject;
    let err_reject = UnifiedParamUnitTree::build_from_vst3(&orphan_vst3, &reject_cfg);
    assert!(matches!(
        err_reject,
        Err(ParamUnitTreeError::OrphanParamRejected { .. })
    ));

    let mut root_cfg = TreeMappingConfig::default();
    root_cfg.orphan_policy = OrphanPolicy::AttachToRoot;
    let tree_root = UnifiedParamUnitTree::build_from_vst3(&orphan_vst3, &root_cfg)
        .map_err(|e| e.message_zh())?;
    let p_root = tree_root
        .find_param_by_path("/Lost_Knob")
        .ok_or_else(|| "孤立参数未挂载到根单元".to_string())?;
    assert_eq!(p_root.unit_id, tree_root.root_unit_id);

    let mut quar_cfg = TreeMappingConfig::default();
    quar_cfg.orphan_policy = OrphanPolicy::AttachToQuarantineUnit;
    let tree_quar = UnifiedParamUnitTree::build_from_vst3(&orphan_vst3, &quar_cfg)
        .map_err(|e| e.message_zh())?;
    let p_quar = tree_quar
        .find_param_by_path("/__orphan_quarantine__/Lost_Knob")
        .ok_or_else(|| "孤立参数未挂载到隔离单元".to_string())?;
    assert_ne!(p_quar.unit_id, tree_quar.root_unit_id);
    Ok(())
}

#[test]
fn test_duplicate_name_disambiguation_policies() -> Result<(), String> {
    let manifest = ClapPluginParamManifest {
        plugin_id: "org.unbound.dup".to_string(),
        plugin_name: "Dup Names".to_string(),
        params: vec![
            ClapParamDescriptor {
                param_id: 1,
                name: "Gain".to_string(),
                module_path: "Mixer".to_string(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.5,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Generic,
                unit_label: String::new(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
            ClapParamDescriptor {
                param_id: 2,
                name: "Gain".to_string(),
                module_path: "Mixer".to_string(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.5,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Generic,
                unit_label: String::new(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
        ],
    };

    let mut reject_cfg = TreeMappingConfig::default();
    reject_cfg.disambiguation = DisambiguationPolicy::Reject;
    let err = UnifiedParamUnitTree::build_from_clap(&manifest, &reject_cfg);
    assert!(matches!(
        err,
        Err(ParamUnitTreeError::DuplicateCanonicalPath { .. })
    ));

    let mut native_cfg = TreeMappingConfig::default();
    native_cfg.disambiguation = DisambiguationPolicy::AppendNativeKey;
    let tree_native = UnifiedParamUnitTree::build_from_clap(&manifest, &native_cfg)
        .map_err(|e| e.message_zh())?;
    assert!(tree_native.find_param_by_path("/Mixer/Gain").is_some());
    assert!(
        tree_native
            .find_param_by_path("/Mixer/Gain__clap_p2")
            .is_some()
    );

    let mut seq_cfg = TreeMappingConfig::default();
    seq_cfg.disambiguation = DisambiguationPolicy::AppendSequence;
    let tree_seq =
        UnifiedParamUnitTree::build_from_clap(&manifest, &seq_cfg).map_err(|e| e.message_zh())?;
    assert!(tree_seq.find_param_by_path("/Mixer/Gain").is_some());
    assert!(tree_seq.find_param_by_path("/Mixer/Gain_2").is_some());
    Ok(())
}

#[test]
fn test_value_range_scales_roundtrip_and_validation() -> Result<(), String> {
    let log_range = ParamValueRange {
        min_plain: 20.0,
        max_plain: 20000.0,
        default_plain: 1000.0,
        scale: ValueScaleKind::Logarithmic,
        unit_kind: PhysicalUnitKind::Hertz,
        unit_label: "Hz".to_string(),
        enum_labels: Vec::new(),
    };
    log_range.validate("Cutoff").map_err(|e| e.message_zh())?;
    let n = log_range
        .plain_to_normalized(2000.0)
        .map_err(|e| e.message_zh())?;
    let p = log_range
        .normalized_to_plain(n)
        .map_err(|e| e.message_zh())?;
    assert!((p - 2000.0).abs() < 1e-6);

    let power_range = ParamValueRange {
        min_plain: 0.0,
        max_plain: 10.0,
        default_plain: 2.5,
        scale: ValueScaleKind::Power {
            exponent_milli: 2000,
        },
        unit_kind: PhysicalUnitKind::Seconds,
        unit_label: "s".to_string(),
        enum_labels: Vec::new(),
    };
    let pn = power_range
        .plain_to_normalized(2.5)
        .map_err(|e| e.message_zh())?;
    assert!((pn - 0.5).abs() < 1e-6);
    let pp = power_range
        .normalized_to_plain(pn)
        .map_err(|e| e.message_zh())?;
    assert!((pp - 2.5).abs() < 1e-6);

    let stepped_range = ParamValueRange {
        min_plain: 0.0,
        max_plain: 4.0,
        default_plain: 2.0,
        scale: ValueScaleKind::Stepped { step_count: 4 },
        unit_kind: PhysicalUnitKind::Generic,
        unit_label: String::new(),
        enum_labels: Vec::new(),
    };
    let snapped = stepped_range
        .normalized_to_plain(0.36)
        .map_err(|e| e.message_zh())?;
    assert!((snapped - 1.0).abs() < 1e-9);

    let enum_range = ParamValueRange {
        min_plain: 0.0,
        max_plain: 2.0,
        default_plain: 1.0,
        scale: ValueScaleKind::IndexedEnum,
        unit_kind: PhysicalUnitKind::Indexed,
        unit_label: String::new(),
        enum_labels: vec!["正弦".to_string(), "锯齿".to_string(), "方波".to_string()],
    };
    let label = enum_range
        .format_display_value(1.0)
        .map_err(|e| e.message_zh())?;
    assert_eq!(label, "锯齿");

    let bad_log = ParamValueRange {
        min_plain: 0.0,
        max_plain: 100.0,
        default_plain: 10.0,
        scale: ValueScaleKind::Logarithmic,
        unit_kind: PhysicalUnitKind::Hertz,
        unit_label: "Hz".to_string(),
        enum_labels: Vec::new(),
    };
    assert!(matches!(
        bad_log.validate("BadLog"),
        Err(ParamUnitTreeError::InvalidLogarithmicDomain { .. })
    ));
    assert!(matches!(
        log_range.plain_to_normalized(f64::NAN),
        Err(ParamUnitTreeError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn test_tree_diff_and_automation_remap_plan() -> Result<(), String> {
    let v1 = ClapPluginParamManifest {
        plugin_id: "org.unbound.filter".to_string(),
        plugin_name: "Unbound Filter".to_string(),
        params: vec![
            ClapParamDescriptor {
                param_id: 1,
                name: "Cutoff".to_string(),
                module_path: "Filter".to_string(),
                min_value: 20.0,
                max_value: 20000.0,
                default_value: 1000.0,
                scale: ValueScaleKind::Logarithmic,
                unit_kind: PhysicalUnitKind::Hertz,
                unit_label: "Hz".to_string(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
            ClapParamDescriptor {
                param_id: 2,
                name: "Legacy Drive".to_string(),
                module_path: "Filter".to_string(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.0,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Percent,
                unit_label: "%".to_string(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
        ],
    };

    let v2 = ClapPluginParamManifest {
        plugin_id: "org.unbound.filter".to_string(),
        plugin_name: "Unbound Filter".to_string(),
        params: vec![
            ClapParamDescriptor {
                param_id: 1,
                name: "Cutoff".to_string(),
                module_path: "Filter/Main".to_string(),
                min_value: 40.0,
                max_value: 16000.0,
                default_value: 1000.0,
                scale: ValueScaleKind::Logarithmic,
                unit_kind: PhysicalUnitKind::Hertz,
                unit_label: "Hz".to_string(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
            ClapParamDescriptor {
                param_id: 3,
                name: "Resonance".to_string(),
                module_path: "Filter/Main".to_string(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.2,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Percent,
                unit_label: "%".to_string(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
        ],
    };

    let cfg = TreeMappingConfig::default();
    let tree_v1 = UnifiedParamUnitTree::build_from_clap(&v1, &cfg).map_err(|e| e.message_zh())?;
    let tree_v2 = UnifiedParamUnitTree::build_from_clap(&v2, &cfg).map_err(|e| e.message_zh())?;

    let diff = diff_trees(&tree_v1, &tree_v2);
    assert_eq!(diff.migrated_params.len(), 1);
    assert_eq!(diff.added_param_ids.len(), 1);
    assert_eq!(diff.removed_param_ids.len(), 1);
    assert!(diff.migrated_params[0].range_changed);
    assert_eq!(diff.migrated_params[0].old_path, "/Filter/Cutoff");
    assert_eq!(diff.migrated_params[0].new_path, "/Filter/Main/Cutoff");

    let plan = build_automation_remap_plan(&tree_v1, &tree_v2);
    assert_eq!(plan.orphaned_source_params.len(), 1);

    let src_cutoff = tree_v1
        .find_param_by_path("/Filter/Cutoff")
        .ok_or_else(|| "缺少源 Cutoff 参数".to_string())?;
    let remap_entry = plan
        .entries
        .get(&src_cutoff.id)
        .ok_or_else(|| "缺少重映射计划条目".to_string())?;
    assert!(remap_entry.requires_value_rescaling);

    let norm_v1_at_800 = src_cutoff
        .value_range
        .plain_to_normalized(800.0)
        .map_err(|e| e.message_zh())?;
    let norm_v2 = remap_entry
        .remap_normalized(norm_v1_at_800)
        .map_err(|e| e.message_zh())?;
    let dst_cutoff = tree_v2
        .get_param(remap_entry.target_param_id)
        .map_err(|e| e.message_zh())?;
    let recovered_hz = dst_cutoff
        .value_range
        .normalized_to_plain(norm_v2)
        .map_err(|e| e.message_zh())?;
    assert!((recovered_hz - 800.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_audit_warnings_and_fingerprint_tamper_detection() -> Result<(), String> {
    let manifest = ClapPluginParamManifest {
        plugin_id: "org.unbound.audit".to_string(),
        plugin_name: "Audit Target".to_string(),
        params: vec![
            ClapParamDescriptor {
                param_id: 1,
                name: "Bypass A".to_string(),
                module_path: String::new(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.0,
                scale: ValueScaleKind::Boolean,
                unit_kind: PhysicalUnitKind::Boolean,
                unit_label: String::new(),
                flags: ParamCapabilityFlags {
                    automatable: true,
                    bypass: true,
                    read_only: true,
                    ..ParamCapabilityFlags::default()
                },
                enum_labels: Vec::new(),
            },
            ClapParamDescriptor {
                param_id: 2,
                name: "Bypass B".to_string(),
                module_path: String::new(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.0,
                scale: ValueScaleKind::Boolean,
                unit_kind: PhysicalUnitKind::Boolean,
                unit_label: String::new(),
                flags: ParamCapabilityFlags {
                    automatable: true,
                    bypass: true,
                    non_real_time: true,
                    ..ParamCapabilityFlags::default()
                },
                enum_labels: Vec::new(),
            },
        ],
    };

    let mut tree = UnifiedParamUnitTree::build_from_clap(&manifest, &TreeMappingConfig::default())
        .map_err(|e| e.message_zh())?;
    let report = tree.audit().map_err(|e| e.message_zh())?;
    assert_eq!(report.bypass_param_count, 2);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "MULTIPLE_BYPASS_PARAMS")
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "AUTOMATABLE_READ_ONLY")
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "NON_RT_AUTOMATABLE")
    );
    let summary = report.render_summary_zh();
    assert!(summary.contains("org.unbound.audit"));
    assert!(summary.contains("校验指纹"));

    tree.fingerprint ^= 1;
    let tampered = tree.audit();
    assert!(matches!(
        tampered,
        Err(ParamUnitTreeError::IntegrityViolation { .. })
    ));
    Ok(())
}

#[test]
fn test_depth_and_capacity_limits_and_filter_visibility() -> Result<(), String> {
    let mut bad_cfg = TreeMappingConfig::default();
    bad_cfg.max_depth = 0;
    assert!(matches!(
        bad_cfg.validate(),
        Err(ParamUnitTreeError::InvalidConfig { .. })
    ));

    let deep_manifest = ClapPluginParamManifest {
        plugin_id: "org.unbound.deep".to_string(),
        plugin_name: "Deep Tree".to_string(),
        params: vec![
            ClapParamDescriptor {
                param_id: 1,
                name: "Deep Param".to_string(),
                module_path: "L1/L2/L3".to_string(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.5,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Generic,
                unit_label: String::new(),
                flags: default_auto_flags(),
                enum_labels: Vec::new(),
            },
            ClapParamDescriptor {
                param_id: 2,
                name: "Hidden Param".to_string(),
                module_path: "L1".to_string(),
                min_value: 0.0,
                max_value: 1.0,
                default_value: 0.5,
                scale: ValueScaleKind::Linear,
                unit_kind: PhysicalUnitKind::Generic,
                unit_label: String::new(),
                flags: ParamCapabilityFlags {
                    hidden: true,
                    ..default_auto_flags()
                },
                enum_labels: Vec::new(),
            },
        ],
    };

    let mut shallow_cfg = TreeMappingConfig::default();
    shallow_cfg.max_depth = 2;
    assert!(matches!(
        UnifiedParamUnitTree::build_from_clap(&deep_manifest, &shallow_cfg),
        Err(ParamUnitTreeError::MaxDepthExceeded { .. })
    ));

    let mut hide_cfg = TreeMappingConfig::default();
    hide_cfg.include_hidden_params = false;
    let tree = UnifiedParamUnitTree::build_from_clap(&deep_manifest, &hide_cfg)
        .map_err(|e| e.message_zh())?;
    assert_eq!(tree.params.len(), 1);
    assert!(tree.find_param_by_path("/L1/Hidden_Param").is_none());
    Ok(())
}

#[test]
fn test_chinese_error_messages_and_determinism() -> Result<(), String> {
    let mut m1 = sample_vst3_manifest();
    let m2 = sample_vst3_manifest();
    m1.units.reverse();
    m1.params.reverse();

    let cfg = TreeMappingConfig::default();
    let t1 = UnifiedParamUnitTree::build_from_vst3(&m1, &cfg).map_err(|e| e.message_zh())?;
    let t2 = UnifiedParamUnitTree::build_from_vst3(&m2, &cfg).map_err(|e| e.message_zh())?;
    assert_eq!(t1.fingerprint, t2.fingerprint);
    assert_eq!(t1.flatten_preorder(), t2.flatten_preorder());

    let missing_root = Vst3PluginParamManifest {
        plugin_uid: "vst3.noroot".to_string(),
        plugin_name: "No Root".to_string(),
        units: Vec::new(),
        params: Vec::new(),
    };
    let err = UnifiedParamUnitTree::build_from_vst3(&missing_root, &cfg)
        .err()
        .ok_or_else(|| "应返回缺少根单元错误".to_string())?;
    let msg = err.to_string();
    assert!(msg.contains("根单元"));
    assert!(msg.contains("VST3"));
    Ok(())
}
