use super::{
    BypassMappingKind, BypassTransitionPhase, ProgramChangeMode, ProgramEntry, ProgramListInfo,
    SoftBypassPolicy, Vst3ParameterFlags, Vst3ParameterInfo, Vst3UnitInfo, Vst3UnitSpecError,
    Vst3UnitTopology,
};

fn default_flags() -> Vst3ParameterFlags {
    Vst3ParameterFlags {
        is_bypass: false,
        is_program_change: false,
        can_automate: true,
        is_read_only: false,
        is_list: false,
        is_hidden: false,
    }
}

fn bypass_flags() -> Vst3ParameterFlags {
    Vst3ParameterFlags {
        is_bypass: true,
        is_program_change: false,
        can_automate: true,
        is_read_only: false,
        is_list: false,
        is_hidden: false,
    }
}

fn program_flags() -> Vst3ParameterFlags {
    Vst3ParameterFlags {
        is_bypass: false,
        is_program_change: true,
        can_automate: false,
        is_read_only: false,
        is_list: true,
        is_hidden: false,
    }
}

fn sample_topology() -> Result<Vst3UnitTopology, Vst3UnitSpecError> {
    let units = vec![
        Vst3UnitInfo {
            id: 0,
            parent_unit_id: -1,
            name: String::from("主单元"),
            program_list_id: 0,
        },
        Vst3UnitInfo {
            id: 1,
            parent_unit_id: 0,
            name: String::from("均衡器"),
            program_list_id: 1,
        },
        Vst3UnitInfo {
            id: 2,
            parent_unit_id: 0,
            name: String::from("压缩器"),
            program_list_id: -1,
        },
        Vst3UnitInfo {
            id: 3,
            parent_unit_id: 1,
            name: String::from("高频频段"),
            program_list_id: -1,
        },
    ];

    let program_lists = vec![
        ProgramListInfo {
            id: 0,
            name: String::from("出厂全局预设"),
            program_count: 3,
            programs: vec![
                ProgramEntry {
                    index: 0,
                    name: String::from("初始化"),
                    pitch_name_table_id: None,
                },
                ProgramEntry {
                    index: 1,
                    name: String::from("温暖总线"),
                    pitch_name_table_id: None,
                },
                ProgramEntry {
                    index: 2,
                    name: String::from("通透母带"),
                    pitch_name_table_id: Some(10),
                },
            ],
        },
        ProgramListInfo {
            id: 1,
            name: String::from("均衡曲线"),
            program_count: 2,
            programs: vec![
                ProgramEntry {
                    index: 0,
                    name: String::from("平直"),
                    pitch_name_table_id: None,
                },
                ProgramEntry {
                    index: 1,
                    name: String::from("人声提亮"),
                    pitch_name_table_id: None,
                },
            ],
        },
    ];

    let parameters = vec![
        Vst3ParameterInfo {
            id: 100,
            unit_id: 0,
            title: String::from("全局旁通"),
            short_title: String::from("旁通"),
            units: String::new(),
            step_count: 1,
            default_normalized_value: 0.0,
            flags: bypass_flags(),
        },
        Vst3ParameterInfo {
            id: 101,
            unit_id: 0,
            title: String::from("全局预设切换"),
            short_title: String::from("预设"),
            units: String::new(),
            step_count: 2,
            default_normalized_value: 0.0,
            flags: program_flags(),
        },
        Vst3ParameterInfo {
            id: 200,
            unit_id: 1,
            title: String::from("均衡旁通"),
            short_title: String::from("EQ旁通"),
            units: String::new(),
            step_count: 1,
            default_normalized_value: 0.0,
            flags: bypass_flags(),
        },
        Vst3ParameterInfo {
            id: 201,
            unit_id: 1,
            title: String::from("均衡预设"),
            short_title: String::from("EQ预设"),
            units: String::new(),
            step_count: 1,
            default_normalized_value: 0.0,
            flags: program_flags(),
        },
        Vst3ParameterInfo {
            id: 300,
            unit_id: 3,
            title: String::from("高频增益"),
            short_title: String::from("HF"),
            units: String::from("dB"),
            step_count: 0,
            default_normalized_value: 0.5,
            flags: default_flags(),
        },
    ];

    Vst3UnitTopology::build(units, program_lists, parameters)
}

#[test]
fn build_valid_topology_and_audit() -> Result<(), Vst3UnitSpecError> {
    let topology = sample_topology()?;
    let summary = topology.audit_summary();
    assert_eq!(summary.unit_count, 4);
    assert_eq!(summary.max_depth, 2);
    assert_eq!(summary.program_list_count, 2);
    assert_eq!(summary.total_program_entries, 5);
    assert_eq!(summary.parameter_count, 5);
    assert_eq!(summary.native_bypass_unit_count, 2);
    assert_eq!(summary.linked_program_change_count, 2);

    let hf_node = match topology.unit_node(3) {
        Some(node) => node,
        None => return Err(Vst3UnitSpecError::MissingUnit { unit_id: 3 }),
    };
    assert_eq!(hf_node.path, vec![0, 1, 3]);
    assert_eq!(hf_node.depth, 2);
    assert_eq!(topology.subtree_units(1), vec![1, 3]);
    assert_eq!(topology.parameters_for_unit(1, true).len(), 3);
    assert_eq!(topology.parameters_for_unit(1, false).len(), 2);
    Ok(())
}

#[test]
fn reject_missing_root_and_cycle() {
    let no_root = Vst3UnitTopology::build(
        vec![Vst3UnitInfo {
            id: 1,
            parent_unit_id: -1,
            name: String::from("非根单元"),
            program_list_id: -1,
        }],
        Vec::new(),
        Vec::new(),
    );
    assert!(matches!(no_root, Err(Vst3UnitSpecError::MissingRootUnit)));

    let cycle = Vst3UnitTopology::build(
        vec![
            Vst3UnitInfo {
                id: 0,
                parent_unit_id: -1,
                name: String::from("根"),
                program_list_id: -1,
            },
            Vst3UnitInfo {
                id: 1,
                parent_unit_id: 2,
                name: String::from("甲"),
                program_list_id: -1,
            },
            Vst3UnitInfo {
                id: 2,
                parent_unit_id: 1,
                name: String::from("乙"),
                program_list_id: -1,
            },
        ],
        Vec::new(),
        Vec::new(),
    );
    assert!(matches!(
        cycle,
        Err(Vst3UnitSpecError::UnitHierarchyCycle { .. })
    ));
}

#[test]
fn bypass_resolution_and_soft_ramp_progression() -> Result<(), Vst3UnitSpecError> {
    let mut topology = sample_topology()?;
    let policy = SoftBypassPolicy {
        ramp_duration_ms: 10.0,
        sample_rate_hz: 48_000.0,
        preserve_tail_on_bypass: true,
        host_fallback_allowed: true,
    };
    assert_eq!(policy.ramp_samples()?, 480);

    let eq_map = topology.resolve_bypass_mapping(1, &policy)?;
    assert_eq!(eq_map.kind, BypassMappingKind::PluginNativeUnitBypass);
    assert_eq!(eq_map.param_id, Some(200));

    let hf_map = topology.resolve_bypass_mapping(3, &policy)?;
    assert_eq!(hf_map.kind, BypassMappingKind::PluginNativeAncestorBypass);
    assert_eq!(hf_map.source_unit_id, Some(1));
    assert_eq!(hf_map.param_id, Some(200));

    let start = topology.apply_bypass_request(3, true, &policy)?;
    assert_eq!(start.phase, BypassTransitionPhase::RampingToBypass);
    assert_eq!(start.remaining_ramp_samples, 480);
    assert!((start.current_wet_mix - 1.0).abs() < 1e-9);

    let mid = topology.advance_bypass_ramp(3, 240, &policy)?;
    assert_eq!(mid.phase, BypassTransitionPhase::RampingToBypass);
    assert_eq!(mid.remaining_ramp_samples, 240);
    assert!((mid.current_wet_mix - 0.5).abs() < 1e-9);

    let done = topology.advance_bypass_ramp(3, 240, &policy)?;
    assert_eq!(done.phase, BypassTransitionPhase::Bypassed);
    assert!((done.current_wet_mix - 0.0).abs() < 1e-9);

    let back = topology.apply_bypass_request(3, false, &policy)?;
    assert_eq!(back.phase, BypassTransitionPhase::RampingToActive);
    let active = topology.advance_bypass_ramp(3, 480, &policy)?;
    assert_eq!(active.phase, BypassTransitionPhase::Active);
    assert!((active.current_wet_mix - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn host_soft_bypass_fallback_policy() -> Result<(), Vst3UnitSpecError> {
    let topology = Vst3UnitTopology::build(
        vec![
            Vst3UnitInfo {
                id: 0,
                parent_unit_id: -1,
                name: String::from("根"),
                program_list_id: -1,
            },
            Vst3UnitInfo {
                id: 1,
                parent_unit_id: 0,
                name: String::from("子模块"),
                program_list_id: -1,
            },
        ],
        Vec::new(),
        Vec::new(),
    )?;

    let allow_policy = SoftBypassPolicy {
        ramp_duration_ms: 5.0,
        sample_rate_hz: 44_100.0,
        preserve_tail_on_bypass: false,
        host_fallback_allowed: true,
    };
    let mapped = topology.resolve_bypass_mapping(1, &allow_policy)?;
    assert_eq!(mapped.kind, BypassMappingKind::HostSoftBypassFallback);
    assert_eq!(mapped.param_id, None);

    let deny_policy = SoftBypassPolicy {
        host_fallback_allowed: false,
        ..allow_policy
    };
    let denied = topology.resolve_bypass_mapping(1, &deny_policy);
    assert!(matches!(
        denied,
        Err(Vst3UnitSpecError::HostFallbackDisabled { unit_id: 1 })
    ));
    Ok(())
}

#[test]
fn program_list_switch_and_normalization_mapping() -> Result<(), Vst3UnitSpecError> {
    let mut topology = sample_topology()?;
    let plan = topology.apply_program_change(0, 2, ProgramChangeMode::HybridSync)?;
    assert_eq!(plan.from_index, Some(0));
    assert_eq!(plan.to_index, 2);
    assert_eq!(plan.program_name, "通透母带");
    assert_eq!(plan.linked_param_id, Some(101));
    assert!((plan.normalized_value - 1.0).abs() < 1e-9);
    assert_eq!(topology.active_program_index(0), Some(2));

    let list = match topology.program_list(0) {
        Some(item) => item,
        None => {
            return Err(Vst3UnitSpecError::MissingProgramList {
                unit_id: 0,
                list_id: 0,
            });
        }
    };
    assert_eq!(Vst3UnitTopology::normalized_to_program_index(list, 0.0)?, 0);
    assert_eq!(Vst3UnitTopology::normalized_to_program_index(list, 0.5)?, 1);
    assert_eq!(Vst3UnitTopology::normalized_to_program_index(list, 1.0)?, 2);
    assert!((Vst3UnitTopology::program_index_to_normalized(list, 1)? - 0.5).abs() < 1e-9);

    let oob = topology.apply_program_change(0, 5, ProgramChangeMode::DiscreteParam);
    assert!(matches!(
        oob,
        Err(Vst3UnitSpecError::ProgramIndexOutOfRange {
            list_id: 0,
            index: 5,
            count: 3
        })
    ));

    let no_list = topology.apply_program_change(2, 0, ProgramChangeMode::UnitProgramData);
    assert!(matches!(
        no_list,
        Err(Vst3UnitSpecError::UnitHasNoProgramList { unit_id: 2 })
    ));
    Ok(())
}

#[test]
fn reject_invalid_bypass_step_count_and_duplicate_bypass() {
    let invalid_step = Vst3UnitTopology::build(
        vec![Vst3UnitInfo {
            id: 0,
            parent_unit_id: -1,
            name: String::from("根"),
            program_list_id: -1,
        }],
        Vec::new(),
        vec![Vst3ParameterInfo {
            id: 1,
            unit_id: 0,
            title: String::from("错误旁通"),
            short_title: String::from("BP"),
            units: String::new(),
            step_count: 0,
            default_normalized_value: 0.0,
            flags: bypass_flags(),
        }],
    );
    assert!(matches!(
        invalid_step,
        Err(Vst3UnitSpecError::InvalidBypassStepCount {
            param_id: 1,
            step_count: 0
        })
    ));

    let duplicate = Vst3UnitTopology::build(
        vec![Vst3UnitInfo {
            id: 0,
            parent_unit_id: -1,
            name: String::from("根"),
            program_list_id: -1,
        }],
        Vec::new(),
        vec![
            Vst3ParameterInfo {
                id: 1,
                unit_id: 0,
                title: String::from("旁通甲"),
                short_title: String::from("BP1"),
                units: String::new(),
                step_count: 1,
                default_normalized_value: 0.0,
                flags: bypass_flags(),
            },
            Vst3ParameterInfo {
                id: 2,
                unit_id: 0,
                title: String::from("旁通乙"),
                short_title: String::from("BP2"),
                units: String::new(),
                step_count: 1,
                default_normalized_value: 0.0,
                flags: bypass_flags(),
            },
        ],
    );
    assert!(matches!(
        duplicate,
        Err(Vst3UnitSpecError::DuplicateBypassForUnit {
            unit_id: 0,
            existing_param_id: 1,
            incoming_param_id: 2
        })
    ));
}

#[test]
fn bypass_normalized_conversions_and_error_messages() -> Result<(), Vst3UnitSpecError> {
    assert!(!Vst3UnitTopology::normalized_to_bypass_bool(10, 0.0)?);
    assert!(!Vst3UnitTopology::normalized_to_bypass_bool(10, 0.49)?);
    assert!(Vst3UnitTopology::normalized_to_bypass_bool(10, 0.5)?);
    assert!(Vst3UnitTopology::normalized_to_bypass_bool(10, 1.0)?);
    assert!((Vst3UnitTopology::bypass_bool_to_normalized(false) - 0.0).abs() < 1e-9);
    assert!((Vst3UnitTopology::bypass_bool_to_normalized(true) - 1.0).abs() < 1e-9);

    let err = Vst3UnitSpecError::InvalidNormalizedValue {
        param_id: 42,
        value: 1.5,
    };
    assert!(err.to_string().contains("必须在 0.0 到 1.0 之间"));
    Ok(())
}
