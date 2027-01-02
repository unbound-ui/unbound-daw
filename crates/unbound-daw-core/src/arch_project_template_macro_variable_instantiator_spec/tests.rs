use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn build_band_template() -> ProjectTemplateSpec {
    let mut genres = BTreeSet::new();
    genres.insert(String::from("pop"));
    genres.insert(String::from("rock"));
    genres.insert(String::from("orchestral"));

    ProjectTemplateSpec {
        template_id: String::from("tpl_modern_band"),
        display_name: String::from("现代乐队混音模板"),
        version: String::from("2.1.0"),
        default_sample_rate: SampleRateHz::Hz48000,
        default_bpm_milli: 124_000,
        default_time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        default_key: MusicalKey::A,
        variables: vec![
            MacroVariableSpec {
                name: String::from("artist"),
                display_label: String::from("艺人名称"),
                value_type: MacroValueType::Text,
                required: true,
                default_value: None,
                derived_expression: None,
                constraints: vec![MacroConstraint::TextLength {
                    min_chars: 1,
                    max_chars: 32,
                }],
            },
            MacroVariableSpec {
                name: String::from("genre"),
                display_label: String::from("风格"),
                value_type: MacroValueType::EnumOption,
                required: false,
                default_value: Some(MacroValue::EnumOption(String::from("pop"))),
                derived_expression: None,
                constraints: vec![MacroConstraint::AllowedOptions(genres)],
            },
            MacroVariableSpec {
                name: String::from("vocal_count"),
                display_label: String::from("人声轨数量"),
                value_type: MacroValueType::Integer,
                required: false,
                default_value: Some(MacroValue::Integer(2)),
                derived_expression: None,
                constraints: vec![MacroConstraint::IntRange {
                    min: 0,
                    max: 8,
                    step: Some(1),
                }],
            },
            MacroVariableSpec {
                name: String::from("include_reverb"),
                display_label: String::from("启用混响发送"),
                value_type: MacroValueType::Boolean,
                required: false,
                default_value: Some(MacroValue::Boolean(true)),
                derived_expression: None,
                constraints: Vec::new(),
            },
            MacroVariableSpec {
                name: String::from("project_slug"),
                display_label: String::from("工程代号"),
                value_type: MacroValueType::Text,
                required: false,
                default_value: None,
                derived_expression: Some(String::from("${artist|slug}_${genre|lower}")),
                constraints: vec![MacroConstraint::AsciiSlugOnly],
            },
        ],
        vcas: vec![
            VcaBlueprint {
                key_template: String::from("vca_vocals"),
                name_template: String::from("人声 VCA (${artist|upper})"),
                initial_gain_millidb: 0,
                condition: ConditionExpr::VarIntAtLeast {
                    var: String::from("vocal_count"),
                    threshold: 1,
                },
            },
            VcaBlueprint {
                key_template: String::from("vca_unused"),
                name_template: String::from("备用 VCA"),
                initial_gain_millidb: 0,
                condition: ConditionExpr::Always,
            },
        ],
        buses: vec![
            BusBlueprint {
                key_template: String::from("bus_master"),
                name_template: String::from("主母线 ${project_slug}"),
                role: TrackRole::MasterOut,
                channel_layout: ChannelLayout::Stereo,
                color_role: PaletteRole::MasterBus,
                output_bus_key_template: None,
                initial_volume_millidb: 0,
                condition: ConditionExpr::Always,
                inserts: vec![InsertSlotBlueprint {
                    slot_index: 0,
                    plugin_uid: String::from("ub.limiter.pro"),
                    preset_template: String::from("master_${genre|lower}"),
                    bypassed_by_default: false,
                    estimated_latency_samples: 256,
                    condition: ConditionExpr::Always,
                }],
                sends: Vec::new(),
            },
            BusBlueprint {
                key_template: String::from("bus_vox"),
                name_template: String::from("人声编组母线"),
                role: TrackRole::AuxBus,
                channel_layout: ChannelLayout::Stereo,
                color_role: PaletteRole::SubmixBus,
                output_bus_key_template: Some(String::from("bus_master")),
                initial_volume_millidb: -1_500,
                condition: ConditionExpr::Always,
                inserts: vec![InsertSlotBlueprint {
                    slot_index: 0,
                    plugin_uid: String::from("ub.comp.vca"),
                    preset_template: String::from("vox_glue"),
                    bypassed_by_default: false,
                    estimated_latency_samples: 128,
                    condition: ConditionExpr::Always,
                }],
                sends: vec![SendBlueprint {
                    target_bus_key_template: String::from("fx_reverb"),
                    level_millidb: -12_000,
                    tap_point: SendTapPoint::PostFader,
                    muted_by_default: false,
                    is_sidechain: false,
                    condition: ConditionExpr::VarBoolTrue {
                        var: String::from("include_reverb"),
                    },
                }],
            },
            BusBlueprint {
                key_template: String::from("fx_reverb"),
                name_template: String::from("大厅混响返回"),
                role: TrackRole::FxReturn,
                channel_layout: ChannelLayout::Stereo,
                color_role: PaletteRole::FxSend,
                output_bus_key_template: Some(String::from("bus_master")),
                initial_volume_millidb: -6_000,
                condition: ConditionExpr::VarBoolTrue {
                    var: String::from("include_reverb"),
                },
                inserts: vec![InsertSlotBlueprint {
                    slot_index: 0,
                    plugin_uid: String::from("ub.reverb.hall"),
                    preset_template: String::from("warm_hall"),
                    bypassed_by_default: false,
                    estimated_latency_samples: 64,
                    condition: ConditionExpr::Always,
                }],
                sends: Vec::new(),
            },
        ],
        tracks: vec![
            TrackBlueprint {
                key_template: String::from("folder_vox"),
                name_template: String::from("人声文件夹"),
                role: TrackRole::Folder,
                channel_layout: ChannelLayout::Stereo,
                color_role: PaletteRole::Vocals,
                parent_folder_key_template: None,
                output_bus_key_template: String::from("bus_vox"),
                vca_group_key_template: None,
                initial_volume_millidb: 0,
                initial_pan_permille: 0,
                record_armed: false,
                input_monitoring: false,
                repeat: RepeatSpec::Fixed(1),
                condition: ConditionExpr::Always,
                inserts: Vec::new(),
                sends: Vec::new(),
            },
            TrackBlueprint {
                key_template: String::from("vox_${index_pad2}"),
                name_template: String::from("人声 ${index_pad2} (${artist|upper})"),
                role: TrackRole::Audio,
                channel_layout: ChannelLayout::Mono,
                color_role: PaletteRole::Vocals,
                parent_folder_key_template: Some(String::from("folder_vox")),
                output_bus_key_template: String::from("bus_vox"),
                vca_group_key_template: Some(String::from("vca_vocals")),
                initial_volume_millidb: -3_000,
                initial_pan_permille: 0,
                record_armed: true,
                input_monitoring: true,
                repeat: RepeatSpec::FromMacroVar {
                    var_name: String::from("vocal_count"),
                    min_clamp: 0,
                    max_clamp: 8,
                },
                condition: ConditionExpr::VarIntAtLeast {
                    var: String::from("vocal_count"),
                    threshold: 1,
                },
                inserts: vec![InsertSlotBlueprint {
                    slot_index: 0,
                    plugin_uid: String::from("ub.eq.pro"),
                    preset_template: String::from("vocal_clean_${index1|pad2}"),
                    bypassed_by_default: false,
                    estimated_latency_samples: 48,
                    condition: ConditionExpr::Always,
                }],
                sends: Vec::new(),
            },
        ],
        markers: vec![
            MarkerBlueprint {
                name_template: String::from("前奏 - ${artist}"),
                bar_number: 1,
                beat_offset_ticks: 0,
                condition: ConditionExpr::Always,
            },
            MarkerBlueprint {
                name_template: String::from("副歌"),
                bar_number: 17,
                beat_offset_ticks: 0,
                condition: ConditionExpr::VarEquals {
                    var: String::from("genre"),
                    value: MacroValue::EnumOption(String::from("pop")),
                },
            },
        ],
    }
}

#[test]
fn macro_interpolation_filters_and_derived_variables() {
    let spec = build_band_template();
    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Nova Star!")),
    );
    inputs.insert(
        String::from("genre"),
        MacroValue::EnumOption(String::from("rock")),
    );
    inputs.insert(String::from("vocal_count"), MacroValue::Integer(3));

    let resolved = match resolve_macro_variables(&spec, &inputs, 8) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };

    assert_eq!(
        resolved.get("project_slug"),
        Some(&MacroValue::Text(String::from("nova_star_rock")))
    );
    assert_eq!(
        resolved.get("template_id"),
        Some(&MacroValue::Text(String::from("tpl_modern_band")))
    );

    let rendered = match interpolate_macro_string(
        "${missing_var|default:备选}|${vocal_count|pad3}|${artist|lower}",
        &resolved,
        "测试插值",
    ) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };
    assert_eq!(rendered, "备选|003|nova star!");
}

#[test]
fn cyclic_macro_dependency_is_detected() {
    let mut spec = build_band_template();
    spec.variables.push(MacroVariableSpec {
        name: String::from("var_a"),
        display_label: String::from("甲"),
        value_type: MacroValueType::Text,
        required: false,
        default_value: None,
        derived_expression: Some(String::from("${var_b}")),
        constraints: Vec::new(),
    });
    spec.variables.push(MacroVariableSpec {
        name: String::from("var_b"),
        display_label: String::from("乙"),
        value_type: MacroValueType::Text,
        required: false,
        default_value: None,
        derived_expression: Some(String::from("${var_a}")),
        constraints: Vec::new(),
    });

    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Echo")),
    );

    let result = resolve_macro_variables(&spec, &inputs, 8);
    assert!(matches!(
        result,
        Err(TemplateInstantiatorError::CyclicMacroDependency { .. })
    ));
    if let Err(err) = result {
        assert!(err.to_string().contains("循环依赖"));
    }
}

#[test]
fn full_instantiation_pdc_latency_and_routing_dag() {
    let mut engine = TemplateWorkspaceEngine::new(
        InstantiationPolicy::default(),
        TrackColorPalette::studio_default(),
    );
    let spec = build_band_template();
    assert!(engine.register_template(spec).is_ok());

    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Luna")),
    );
    inputs.insert(String::from("vocal_count"), MacroValue::Integer(3));

    let plan = match engine.preview_instantiation("tpl_modern_band", &inputs, "song1") {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };

    assert_eq!(plan.tracks.len(), 4);
    assert_eq!(plan.buses.len(), 3);
    assert_eq!(plan.vcas.len(), 2);
    assert_eq!(plan.markers.len(), 2);
    assert_eq!(plan.max_routing_depth, 3);
    assert_eq!(plan.total_project_latency_samples, 48 + 128 + 64 + 256);

    let vox_vca = match plan.vcas.get("song1::vca_vocals") {
        Some(v) => v,
        None => {
            assert_eq!("missing", "present");
            return;
        }
    };
    assert_eq!(
        vox_vca.member_track_keys,
        vec![
            String::from("song1::vox_01"),
            String::from("song1::vox_02"),
            String::from("song1::vox_03"),
        ]
    );

    assert!(plan.warnings.iter().any(|w| matches!(
        w,
        InstantiationWarning::ChannelAdaptationApplied {
            adaptation: ChannelAdaptation::Upmix,
            ..
        }
    )));
    assert!(
        plan.warnings
            .iter()
            .any(|w| matches!(w, InstantiationWarning::UnusedVcaGroup { .. }))
    );

    let summary = render_plan_summary_zh(&plan);
    assert!(summary.contains("tpl_modern_band"));
    assert!(summary.contains("496"));
}

#[test]
fn routing_cycle_is_rejected_with_chinese_error() {
    let mut spec = build_band_template();
    spec.buses[0].output_bus_key_template = Some(String::from("bus_vox"));

    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Loop")),
    );

    let result = instantiate_template_spec(
        &spec,
        &inputs,
        "",
        &InstantiationPolicy::default(),
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    );
    assert!(matches!(
        result,
        Err(TemplateInstantiatorError::RoutingCycleDetected { .. })
    ));
    if let Err(err) = result {
        assert!(err.to_string().contains("路由环路"));
    }
}

#[test]
fn channel_width_mismatch_enforces_policy() {
    let spec = build_band_template();
    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Strict")),
    );

    let strict_policy = InstantiationPolicy {
        allow_channel_upmix: false,
        allow_channel_downmix: false,
        ..InstantiationPolicy::default()
    };

    let result = instantiate_template_spec(
        &spec,
        &inputs,
        "",
        &strict_policy,
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    );
    assert!(matches!(
        result,
        Err(TemplateInstantiatorError::ChannelWidthMismatch {
            source_layout: ChannelLayout::Mono,
            target_layout: ChannelLayout::Stereo,
            ..
        })
    ));
}

#[test]
fn strict_preset_catalog_and_quota_enforcement() {
    let mut engine = TemplateWorkspaceEngine::new(
        InstantiationPolicy {
            strict_preset_catalog: true,
            ..InstantiationPolicy::default()
        },
        TrackColorPalette::studio_default(),
    );
    assert!(engine.register_template(build_band_template()).is_ok());

    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Cat")),
    );
    inputs.insert(String::from("vocal_count"), MacroValue::Integer(1));

    let missing_err = engine.preview_instantiation("tpl_modern_band", &inputs, "");
    assert!(matches!(
        missing_err,
        Err(TemplateInstantiatorError::PluginPresetMissing { .. })
    ));

    engine.register_plugin_preset("ub.limiter.pro", "master_pop");
    engine.register_plugin_preset("ub.comp.vca", "vox_glue");
    engine.register_plugin_preset("ub.reverb.hall", "warm_hall");
    engine.register_plugin_preset("ub.eq.pro", "vocal_clean_01");

    assert!(
        engine
            .preview_instantiation("tpl_modern_band", &inputs, "")
            .is_ok()
    );

    let small_quota = InstantiationPolicy {
        max_tracks: 1,
        ..InstantiationPolicy::default()
    };
    let quota_err = instantiate_template_spec(
        &build_band_template(),
        &inputs,
        "",
        &small_quota,
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    );
    assert!(matches!(
        quota_err,
        Err(TemplateInstantiatorError::TrackQuotaExceeded {
            actual: 2,
            limit: 1
        })
    ));
}

#[test]
fn commit_namespace_collision_and_atomic_rollback() {
    let mut engine = TemplateWorkspaceEngine::new(
        InstantiationPolicy::default(),
        TrackColorPalette::studio_default(),
    );
    assert!(engine.register_template(build_band_template()).is_ok());

    let initial_checksum = engine.workspace().checksum();
    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Atlas")),
    );
    inputs.insert(String::from("vocal_count"), MacroValue::Integer(2));

    let receipt = match engine.commit_instantiation("tpl_modern_band", &inputs, "take_a") {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };
    assert_eq!(receipt.track_count_added, 3);
    assert_eq!(receipt.bus_count_added, 3);
    assert_ne!(receipt.workspace_checksum, initial_checksum);

    let collision = engine.commit_instantiation("tpl_modern_band", &inputs, "take_a");
    assert!(matches!(
        collision,
        Err(TemplateInstantiatorError::NamespaceCollision { .. })
    ));

    let summary = match engine.rollback_instantiation(receipt.token_id) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };
    assert_eq!(summary.restored_checksum, initial_checksum);
    assert_eq!(summary.removed_tracks, 3);
    assert!(engine.workspace().tracks.is_empty());
    assert!(engine.workspace().buses.is_empty());
    assert!(engine.audit_log().len() >= 3);
}

#[test]
fn plan_diff_detects_conditional_branch_deltas() {
    let spec = build_band_template();
    let policy = InstantiationPolicy::default();
    let palette = TrackColorPalette::studio_default();
    let catalog = BTreeMap::new();

    let mut inputs_a = BTreeMap::new();
    inputs_a.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Iris")),
    );
    inputs_a.insert(String::from("vocal_count"), MacroValue::Integer(1));
    inputs_a.insert(String::from("include_reverb"), MacroValue::Boolean(false));

    let mut inputs_b = inputs_a.clone();
    inputs_b.insert(String::from("vocal_count"), MacroValue::Integer(3));
    inputs_b.insert(String::from("include_reverb"), MacroValue::Boolean(true));

    let plan_a = match instantiate_template_spec(&spec, &inputs_a, "", &policy, &palette, &catalog)
    {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };
    let plan_b = match instantiate_template_spec(&spec, &inputs_b, "", &policy, &palette, &catalog)
    {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };

    let diff = diff_plans(&plan_a, &plan_b);
    assert_eq!(
        diff.added_tracks,
        vec![String::from("vox_02"), String::from("vox_03")]
    );
    assert_eq!(diff.added_buses, vec![String::from("fx_reverb")]);
    assert_eq!(diff.modified_buses, vec![String::from("bus_vox")]);
    assert!(!diff.added_edges.is_empty());
    assert!(diff.variable_changes.contains_key("vocal_count"));
    assert!(diff.variable_changes.contains_key("include_reverb"));
}

#[test]
fn snapshot_encode_decode_roundtrip_and_tamper_detection() {
    let spec = build_band_template();
    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("A|B%C")),
    );
    inputs.insert(String::from("vocal_count"), MacroValue::Integer(2));

    let plan = match instantiate_template_spec(
        &spec,
        &inputs,
        "ns1",
        &InstantiationPolicy::default(),
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    ) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };

    let encoded = encode_plan_snapshot(&plan);
    let decoded = match decode_plan_snapshot(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };

    assert_eq!(decoded.template_id, "tpl_modern_band");
    assert_eq!(decoded.namespace_prefix, "ns1");
    assert_eq!(
        decoded.variables.get("artist"),
        Some(&String::from("A|B%C"))
    );
    assert_eq!(decoded.track_keys.len(), 3);
    assert_eq!(decoded.bus_keys.len(), 3);
    assert_eq!(decoded.routing_edges, plan.routing_edges);

    let tampered = encoded.replace("BPM_MILLI=124000", "BPM_MILLI=128000");
    let err = decode_plan_snapshot(&tampered);
    assert!(matches!(
        err,
        Err(TemplateInstantiatorError::SnapshotChecksumMismatch { .. })
    ));
}

#[test]
fn auto_create_missing_master_and_orphan_bus_warning() {
    let spec = ProjectTemplateSpec {
        template_id: String::from("tpl_minimal"),
        display_name: String::from("极简模板"),
        version: String::from("1.0.0"),
        default_sample_rate: SampleRateHz::Hz44100,
        default_bpm_milli: 100_000,
        default_time_signature: TimeSignature {
            numerator: 3,
            denominator: 4,
        },
        default_key: MusicalKey::C,
        variables: Vec::new(),
        vcas: Vec::new(),
        buses: vec![BusBlueprint {
            key_template: String::from("bus_orphan"),
            name_template: String::from("空置辅组"),
            role: TrackRole::AuxBus,
            channel_layout: ChannelLayout::Stereo,
            color_role: PaletteRole::SubmixBus,
            output_bus_key_template: Some(String::from("bus_master")),
            initial_volume_millidb: 0,
            condition: ConditionExpr::Always,
            inserts: Vec::new(),
            sends: Vec::new(),
        }],
        tracks: vec![TrackBlueprint {
            key_template: String::from("trk_piano"),
            name_template: String::from("钢琴"),
            role: TrackRole::Instrument,
            channel_layout: ChannelLayout::Stereo,
            color_role: PaletteRole::Keys,
            parent_folder_key_template: None,
            output_bus_key_template: String::from("bus_master"),
            vca_group_key_template: None,
            initial_volume_millidb: 0,
            initial_pan_permille: 0,
            record_armed: false,
            input_monitoring: false,
            repeat: RepeatSpec::Fixed(1),
            condition: ConditionExpr::Always,
            inserts: Vec::new(),
            sends: Vec::new(),
        }],
        markers: Vec::new(),
    };

    let policy = InstantiationPolicy {
        auto_create_missing_master: true,
        ..InstantiationPolicy::default()
    };

    let plan = match instantiate_template_spec(
        &spec,
        &BTreeMap::new(),
        "",
        &policy,
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    ) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "__不可能匹配__");
            return;
        }
    };

    assert!(plan.buses.contains_key("bus_master"));
    assert!(
        plan.warnings
            .iter()
            .any(|w| matches!(w, InstantiationWarning::AutoCreatedMasterBus { .. }))
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| matches!(w, InstantiationWarning::OrphanBus { .. }))
    );
}

#[test]
fn variable_constraints_and_time_signature_validation() {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(TimeSignature::new(7, 8).is_ok());

    let spec = build_band_template();
    let mut bad_inputs = BTreeMap::new();
    bad_inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Valid")),
    );
    bad_inputs.insert(String::from("vocal_count"), MacroValue::Integer(99));

    let err = resolve_macro_variables(&spec, &bad_inputs, 8);
    assert!(matches!(
        err,
        Err(TemplateInstantiatorError::VariableConstraintViolation { .. })
    ));

    let mut wrong_type = BTreeMap::new();
    wrong_type.insert(String::from("artist"), MacroValue::Integer(42));
    let type_err = resolve_macro_variables(&spec, &wrong_type, 8);
    assert!(matches!(
        type_err,
        Err(TemplateInstantiatorError::VariableTypeMismatch { .. })
    ));
}

#[test]
fn self_routing_and_invalid_gain_pan_are_rejected() {
    let mut spec = build_band_template();
    spec.buses[1].output_bus_key_template = Some(String::from("bus_vox"));

    let mut inputs = BTreeMap::new();
    inputs.insert(
        String::from("artist"),
        MacroValue::Text(String::from("Self")),
    );

    let self_err = instantiate_template_spec(
        &spec,
        &inputs,
        "",
        &InstantiationPolicy::default(),
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    );
    assert!(matches!(
        self_err,
        Err(TemplateInstantiatorError::SelfRoutingForbidden { .. })
    ));

    let mut bad_gain_spec = build_band_template();
    bad_gain_spec.tracks[0].initial_volume_millidb = 25_000;
    let gain_err = instantiate_template_spec(
        &bad_gain_spec,
        &inputs,
        "",
        &InstantiationPolicy::default(),
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    );
    assert!(matches!(
        gain_err,
        Err(TemplateInstantiatorError::InvalidGainMillidb { .. })
    ));

    let mut bad_pan_spec = build_band_template();
    bad_pan_spec.tracks[0].initial_pan_permille = 1500;
    let pan_err = instantiate_template_spec(
        &bad_pan_spec,
        &inputs,
        "",
        &InstantiationPolicy::default(),
        &TrackColorPalette::studio_default(),
        &BTreeMap::new(),
    );
    assert!(matches!(
        pan_err,
        Err(TemplateInstantiatorError::InvalidPanPermille { .. })
    ));
}
