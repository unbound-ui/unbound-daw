use super::{
    AuV3ParameterDef, AuV3ParameterFlags, AuV3ParameterGroup, AuV3ParameterTreeSpec,
    AuV3ParameterUnit, AuV3TreeValidationError,
};

fn make_float_param(
    identifier: &str,
    display_name: &str,
    address: u64,
    min_value: f64,
    max_value: f64,
    default_value: f64,
    unit: AuV3ParameterUnit,
) -> AuV3ParameterDef {
    AuV3ParameterDef {
        identifier: identifier.to_string(),
        display_name: display_name.to_string(),
        address,
        min_value,
        max_value,
        default_value,
        unit,
        unit_name: None,
        value_strings: Vec::new(),
        flags: AuV3ParameterFlags::default_automatable(),
        clump_id: None,
    }
}

fn build_sample_tree() -> AuV3ParameterTreeSpec {
    let mut bypass = make_float_param(
        "bypass",
        "旁通",
        1,
        0.0,
        1.0,
        0.0,
        AuV3ParameterUnit::Boolean,
    );
    bypass.clump_id = Some(1);
    bypass.flags.has_clump_id = true;

    let mut cutoff = make_float_param(
        "cutoff",
        "截止频率",
        100,
        20.0,
        20_000.0,
        1_000.0,
        AuV3ParameterUnit::Hertz,
    );
    cutoff.flags.is_log_scale = true;
    cutoff.clump_id = Some(2);
    cutoff.flags.has_clump_id = true;

    let mut mode = make_float_param(
        "mode",
        "滤波模式",
        101,
        0.0,
        2.0,
        0.0,
        AuV3ParameterUnit::Indexed,
    );
    mode.value_strings = vec!["低通".to_string(), "带通".to_string(), "高通".to_string()];
    mode.flags.values_have_strings = true;
    mode.clump_id = Some(2);
    mode.flags.has_clump_id = true;

    let mut drive = make_float_param(
        "drive",
        "激励",
        200,
        0.0,
        100.0,
        25.0,
        AuV3ParameterUnit::CustomUnit,
    );
    drive.unit_name = Some("饱和度".to_string());

    let mut spec = AuV3ParameterTreeSpec::new("主合成器参数树");
    spec.root_parameters.push(bypass);
    spec.root_groups.push(AuV3ParameterGroup {
        identifier: "filter".to_string(),
        display_name: "滤波器".to_string(),
        parameters: vec![cutoff, mode],
        subgroups: vec![AuV3ParameterGroup {
            identifier: "saturation".to_string(),
            display_name: "饱和".to_string(),
            parameters: vec![drive],
            subgroups: Vec::new(),
        }],
    });
    spec
}

#[test]
fn unit_code_roundtrip_covers_all_variants() {
    for code in 0..=26 {
        let unit = AuV3ParameterUnit::from_code(code);
        assert!(unit.is_some());
        if let Some(u) = unit {
            assert_eq!(u.code(), code);
            let _ = u.display_symbol();
        }
    }
    assert_eq!(AuV3ParameterUnit::from_code(999), None);
    assert!(AuV3ParameterUnit::Indexed.is_discrete());
    assert!(AuV3ParameterUnit::Boolean.is_discrete());
    assert!(!AuV3ParameterUnit::Hertz.is_discrete());
    assert!(AuV3ParameterUnit::CustomUnit.requires_unit_name());
}

#[test]
fn valid_hierarchical_tree_builds_bijective_maps_and_report() {
    let spec = build_sample_tree();
    let tree = spec.validate();
    assert!(tree.is_ok());
    let Ok(tree) = tree else {
        return;
    };

    assert_eq!(tree.total_groups, 2);
    assert_eq!(tree.total_parameters, 4);
    assert_eq!(tree.max_observed_depth, 3);
    assert_eq!(tree.lookup_keypath_by_address(1), Some("bypass"));
    assert_eq!(tree.lookup_keypath_by_address(100), Some("filter.cutoff"));
    assert_eq!(
        tree.lookup_keypath_by_address(200),
        Some("filter.saturation.drive")
    );
    assert_eq!(tree.lookup_address_by_keypath("filter.mode"), Some(101));
    assert_eq!(tree.parameter_count_by_unit(AuV3ParameterUnit::Hertz), 1);
    assert_eq!(
        tree.parameter_count_by_unit(AuV3ParameterUnit::CustomUnit),
        1
    );
    assert_eq!(tree.addresses_in_clump(2).map(|s| s.len()), Some(2));
    assert_eq!(
        tree.sorted_keypaths(),
        vec![
            "bypass".to_string(),
            "filter.cutoff".to_string(),
            "filter.mode".to_string(),
            "filter.saturation.drive".to_string(),
        ]
    );
    let report = tree.summary_report();
    assert!(report.address_bijection_ok);
    assert_eq!(report.clump_count, 2);
    assert_eq!(report.distinct_unit_count, 4);
}

#[test]
fn duplicate_address_is_rejected_with_chinese_message() {
    let mut spec = build_sample_tree();
    spec.root_parameters.push(make_float_param(
        "dup_gain",
        "重复地址增益",
        100,
        -24.0,
        12.0,
        0.0,
        AuV3ParameterUnit::Decibels,
    ));

    let err = spec.validate();
    assert!(err.is_err());
    let Err(errors) = err else {
        return;
    };
    let found = errors.iter().find(|e| {
        matches!(
            e,
            AuV3TreeValidationError::DuplicateAddress { address: 100, .. }
        )
    });
    assert!(found.is_some());
    if let Some(item) = found {
        assert!(item.to_string().contains("重复映射"));
    }
}

#[test]
fn duplicate_sibling_and_empty_group_are_rejected() {
    let mut spec = AuV3ParameterTreeSpec::new("校验测试");
    spec.root_parameters.push(make_float_param(
        "gain",
        "增益甲",
        1,
        -60.0,
        12.0,
        0.0,
        AuV3ParameterUnit::Decibels,
    ));
    spec.root_parameters.push(make_float_param(
        "gain",
        "增益乙",
        2,
        -60.0,
        12.0,
        0.0,
        AuV3ParameterUnit::Decibels,
    ));
    spec.root_groups.push(AuV3ParameterGroup {
        identifier: "empty_grp".to_string(),
        display_name: "空组".to_string(),
        parameters: Vec::new(),
        subgroups: Vec::new(),
    });

    let err = spec.validate();
    assert!(err.is_err());
    let Err(errors) = err else {
        return;
    };
    assert!(errors.iter().any(|e| matches!(
        e,
        AuV3TreeValidationError::DuplicateSiblingIdentifier { .. }
    )));
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::EmptyGroup { .. }))
    );
}

#[test]
fn unit_and_flag_constraints_are_enforced() {
    let mut spec = AuV3ParameterTreeSpec::new("单位与标志校验");

    let custom_missing = make_float_param(
        "custom_p",
        "自定义",
        1,
        0.0,
        10.0,
        5.0,
        AuV3ParameterUnit::CustomUnit,
    );
    let bool_bad = make_float_param(
        "bool_p",
        "开关",
        2,
        0.0,
        2.0,
        1.0,
        AuV3ParameterUnit::Boolean,
    );
    let mut indexed_bad = make_float_param(
        "idx_p",
        "索引",
        3,
        0.0,
        2.0,
        0.0,
        AuV3ParameterUnit::Indexed,
    );
    indexed_bad.value_strings = vec!["仅一项".to_string()];

    let mut log_bad = make_float_param(
        "log_p",
        "对数",
        4,
        0.0,
        100.0,
        10.0,
        AuV3ParameterUnit::Hertz,
    );
    log_bad.flags.is_log_scale = true;

    let mut meter_bad = make_float_param(
        "meter_p",
        "电平",
        5,
        -60.0,
        6.0,
        -60.0,
        AuV3ParameterUnit::Decibels,
    );
    meter_bad.flags = AuV3ParameterFlags::read_only_meter();
    meter_bad.flags.rampable = true;

    let mut clump_bad = make_float_param(
        "clump_p",
        "分组",
        6,
        0.0,
        1.0,
        0.5,
        AuV3ParameterUnit::Percent,
    );
    clump_bad.clump_id = Some(9);

    spec.root_parameters = vec![
        custom_missing,
        bool_bad,
        indexed_bad,
        log_bad,
        meter_bad,
        clump_bad,
    ];

    let err = spec.validate();
    assert!(err.is_err());
    let Err(errors) = err else {
        return;
    };
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::MissingCustomUnitName { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::InvalidBooleanParameter { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::IndexedSpanMismatch { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::InvalidLogScaleMin { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::RampableRequiresWritable { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, AuV3TreeValidationError::ClumpIdFlagMismatch { .. }))
    );
}

#[test]
fn depth_limit_and_address_diff_work() {
    let mut spec = build_sample_tree();
    let baseline = spec.validate();
    assert!(baseline.is_ok());
    let Ok(baseline) = baseline else {
        return;
    };

    spec.max_depth = 2;
    let shallow_err = spec.validate();
    assert!(shallow_err.is_err());
    if let Err(errors) = shallow_err {
        assert!(
            errors
                .iter()
                .any(|e| matches!(e, AuV3TreeValidationError::MaxDepthExceeded { .. }))
        );
    }

    let mut evolved = build_sample_tree();
    evolved.root_parameters.clear();
    evolved.root_groups[0].parameters[0].identifier = "freq".to_string();
    evolved.root_groups.push(AuV3ParameterGroup {
        identifier: "env".to_string(),
        display_name: "包络".to_string(),
        parameters: vec![make_float_param(
            "attack",
            "起音",
            300,
            0.0,
            5_000.0,
            10.0,
            AuV3ParameterUnit::Milliseconds,
        )],
        subgroups: Vec::new(),
    });
    let evolved_tree = evolved.validate();
    assert!(evolved_tree.is_ok());
    let Ok(evolved_tree) = evolved_tree else {
        return;
    };

    let diff = baseline.diff_addresses_against(&evolved_tree);
    assert!(diff.added.contains(&300));
    assert!(diff.removed.contains(&1));
    assert_eq!(
        diff.remapped_keypaths.get(&100),
        Some(&("filter.cutoff".to_string(), "filter.freq".to_string()))
    );
}
