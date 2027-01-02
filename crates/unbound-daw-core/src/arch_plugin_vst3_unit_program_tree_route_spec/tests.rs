use super::*;

fn sample_valid_spec() -> UnitTreeSpec {
    UnitTreeSpec {
        units: vec![
            UnitNode {
                id: UnitId::root(),
                parent_id: UnitId::no_parent(),
                name: String::from("主单元"),
                program_list_id: ProgramListId::none(),
            },
            UnitNode {
                id: UnitId(1),
                parent_id: UnitId::root(),
                name: String::from("振荡器"),
                program_list_id: ProgramListId(10),
            },
            UnitNode {
                id: UnitId(2),
                parent_id: UnitId(1),
                name: String::from("波形子单元"),
                program_list_id: ProgramListId::none(),
            },
            UnitNode {
                id: UnitId(3),
                parent_id: UnitId::root(),
                name: String::from("滤波器"),
                program_list_id: ProgramListId(20),
            },
        ],
        program_lists: vec![
            ProgramListSpec {
                id: ProgramListId(10),
                name: String::from("振荡器预置"),
                programs: vec![String::from("正弦波"), String::from("锯齿波")],
            },
            ProgramListSpec {
                id: ProgramListId(20),
                name: String::from("滤波器预置"),
                programs: vec![String::from("低通"), String::from("高通")],
            },
        ],
        param_bindings: vec![
            ParamUnitBinding {
                param_id: ParamId(100),
                unit_id: UnitId(1),
                is_program_change: true,
                program_list_id: Some(ProgramListId(10)),
            },
            ParamUnitBinding {
                param_id: ParamId(101),
                unit_id: UnitId(2),
                is_program_change: false,
                program_list_id: None,
            },
            ParamUnitBinding {
                param_id: ParamId(200),
                unit_id: UnitId(3),
                is_program_change: true,
                program_list_id: None,
            },
            ParamUnitBinding {
                param_id: ParamId(201),
                unit_id: UnitId::root(),
                is_program_change: false,
                program_list_id: None,
            },
        ],
        limits: UnitTreeLimits::default(),
    }
}

#[test]
fn valid_tree_builds_routes_and_subtree_queries() {
    let spec = sample_valid_spec();
    let report = match validate_unit_program_tree(&spec) {
        Ok(value) => value,
        Err(errs) => {
            assert!(errs.is_empty(), "预期无错误，实际为：{:?}", errs);
            return;
        }
    };

    assert_eq!(report.total_units, 4);
    assert_eq!(report.total_program_lists, 2);
    assert_eq!(report.total_programs, 4);
    assert_eq!(report.total_params, 4);
    assert_eq!(report.max_depth_observed, 2);

    assert_eq!(
        report.resolve_route(UnitId(2)),
        Some(&[UnitId(0), UnitId(1), UnitId(2)][..])
    );
    assert_eq!(report.resolve_param_unit(ParamId(101)), Some(UnitId(2)));
    assert_eq!(
        report.resolve_unit_for_program_list(ProgramListId(20)),
        Some(UnitId(3))
    );
    assert_eq!(
        report.collect_subtree_units(UnitId(1)),
        vec![UnitId(1), UnitId(2)]
    );
    assert_eq!(
        report.collect_subtree_params(UnitId(1)),
        vec![ParamId(100), ParamId(101)]
    );
}

#[test]
fn empty_tree_and_missing_root_are_rejected() {
    let empty = UnitTreeSpec {
        units: Vec::new(),
        program_lists: Vec::new(),
        param_bindings: Vec::new(),
        limits: UnitTreeLimits::default(),
    };
    let errs = validate_unit_program_tree(&empty).err();
    assert!(matches!(errs, Some(list) if list.contains(&UnitTreeError::EmptyUnitTree)));

    let mut no_root = sample_valid_spec();
    no_root.units.retain(|u| !u.id.is_root());
    let errs = validate_unit_program_tree(&no_root).err();
    assert!(matches!(errs, Some(list) if list.contains(&UnitTreeError::MissingRootUnit)));
}

#[test]
fn hierarchy_cycle_is_detected() {
    let spec = UnitTreeSpec {
        units: vec![
            UnitNode {
                id: UnitId::root(),
                parent_id: UnitId::no_parent(),
                name: String::from("根单元"),
                program_list_id: ProgramListId::none(),
            },
            UnitNode {
                id: UnitId(1),
                parent_id: UnitId(2),
                name: String::from("节点甲"),
                program_list_id: ProgramListId::none(),
            },
            UnitNode {
                id: UnitId(2),
                parent_id: UnitId(1),
                name: String::from("节点乙"),
                program_list_id: ProgramListId::none(),
            },
        ],
        program_lists: Vec::new(),
        param_bindings: Vec::new(),
        limits: UnitTreeLimits::default(),
    };

    let errs = validate_unit_program_tree(&spec).err();
    assert!(matches!(
        errs,
        Some(list) if list.iter().any(|e| matches!(e, UnitTreeError::UnitHierarchyCycle { .. }))
    ));
}

#[test]
fn depth_limit_and_invalid_root_parent_are_rejected() {
    let mut spec = sample_valid_spec();
    spec.limits.max_depth = 1;
    spec.units[0].parent_id = UnitId(3);

    let errs = validate_unit_program_tree(&spec).err();
    let list = errs.unwrap_or_default();
    assert!(list.contains(&UnitTreeError::InvalidRootParent { parent_id: 3 }));
    assert!(list.contains(&UnitTreeError::UnitDepthExceeded {
        unit_id: 2,
        depth: 2,
        max_depth: 1,
    }));
}

#[test]
fn program_list_reference_errors_are_detected() {
    let mut spec = sample_valid_spec();
    spec.units[1].program_list_id = ProgramListId(99);
    spec.units[2].program_list_id = ProgramListId(20);

    let errs = validate_unit_program_tree(&spec).err();
    let list = errs.unwrap_or_default();
    assert!(list.contains(&UnitTreeError::MissingProgramListRef {
        unit_id: 1,
        list_id: 99,
    }));
    assert!(list.contains(&UnitTreeError::DuplicateProgramListRef {
        list_id: 20,
        first_unit_id: 2,
        second_unit_id: 3,
    }));
}

#[test]
fn param_binding_and_program_change_errors_are_detected() {
    let mut spec = sample_valid_spec();
    spec.param_bindings.push(ParamUnitBinding {
        param_id: ParamId(100),
        unit_id: UnitId(1),
        is_program_change: false,
        program_list_id: None,
    });
    spec.param_bindings.push(ParamUnitBinding {
        param_id: ParamId(300),
        unit_id: UnitId(2),
        is_program_change: true,
        program_list_id: None,
    });
    spec.param_bindings.push(ParamUnitBinding {
        param_id: ParamId(301),
        unit_id: UnitId(1),
        is_program_change: true,
        program_list_id: Some(ProgramListId(20)),
    });
    spec.param_bindings.push(ParamUnitBinding {
        param_id: ParamId(302),
        unit_id: UnitId(77),
        is_program_change: false,
        program_list_id: None,
    });

    let errs = validate_unit_program_tree(&spec).err();
    let list = errs.unwrap_or_default();
    assert!(list.contains(&UnitTreeError::DuplicateParamBinding { param_id: 100 }));
    assert!(list.contains(&UnitTreeError::ProgramChangeWithoutList {
        param_id: 300,
        unit_id: 2,
    }));
    assert!(list.contains(&UnitTreeError::ProgramChangeListMismatch {
        param_id: 301,
        unit_id: 1,
        binding_list_id: 20,
        unit_list_id: 10,
    }));
    assert!(list.contains(&UnitTreeError::DuplicateProgramChangeInUnit {
        unit_id: 1,
        first_param_id: 100,
        second_param_id: 301,
    }));
    assert!(list.contains(&UnitTreeError::MissingParamUnit {
        param_id: 302,
        unit_id: 77,
    }));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = UnitTreeError::MissingParentUnit {
        unit_id: 5,
        parent_id: 9,
    };
    let text = err.to_string();
    assert!(text.contains("单元 5"));
    assert!(text.contains("父单元 9"));
}
