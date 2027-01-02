use super::*;

fn sample_input() -> UnitInfoTreeInput {
    let mut lead_tags = BTreeSet::new();
    lead_tags.insert(String::from("主音"));
    lead_tags.insert(String::from("模拟"));

    let program_lists = vec![
        ProgramListInfo {
            id: ProgramListId(10),
            name: String::from("主合成器音色库"),
            programs: vec![
                ProgramEntry {
                    index: 1,
                    name: String::from("温暖方波"),
                    is_bypass: false,
                    tags: BTreeSet::new(),
                },
                ProgramEntry {
                    index: 0,
                    name: String::from("旁路直通"),
                    is_bypass: true,
                    tags: BTreeSet::new(),
                },
                ProgramEntry {
                    index: 2,
                    name: String::from("模拟主音"),
                    is_bypass: false,
                    tags: lead_tags,
                },
            ],
        },
        ProgramListInfo {
            id: ProgramListId(20),
            name: String::from("效果器预设库"),
            programs: vec![ProgramEntry {
                index: 0,
                name: String::from("大厅混响"),
                is_bypass: false,
                tags: BTreeSet::new(),
            }],
        },
    ];

    let units = vec![
        UnitInfo {
            id: UnitId::root(),
            name: String::from("根单元"),
            parent_unit_id: UnitId::root(),
            program_list_id: ProgramListId::none(),
            parameter_ids: BTreeSet::from([ParamId(1), ParamId(2)]),
        },
        UnitInfo {
            id: UnitId(1),
            name: String::from("振荡器组"),
            parent_unit_id: UnitId::root(),
            program_list_id: ProgramListId(10),
            parameter_ids: BTreeSet::from([ParamId(101), ParamId(102)]),
        },
        UnitInfo {
            id: UnitId(2),
            name: String::from("子振荡器A"),
            parent_unit_id: UnitId(1),
            program_list_id: ProgramListId(10),
            parameter_ids: BTreeSet::from([ParamId(201)]),
        },
        UnitInfo {
            id: UnitId(3),
            name: String::from("空间效果"),
            parent_unit_id: UnitId::root(),
            program_list_id: ProgramListId(20),
            parameter_ids: BTreeSet::from([ParamId(301)]),
        },
    ];

    let buses = vec![
        BusDescriptor {
            index: BusIndex(0),
            name: String::from("主立体声输出"),
            media_type: BusMediaType::Audio,
            direction: BusDirection::Output,
            layout: ChannelLayout::Stereo,
            owner_unit_id: UnitId::root(),
        },
        BusDescriptor {
            index: BusIndex(1),
            name: String::from("环绕声分轨输出"),
            media_type: BusMediaType::Audio,
            direction: BusDirection::Output,
            layout: ChannelLayout::Surround51,
            owner_unit_id: UnitId(3),
        },
        BusDescriptor {
            index: BusIndex(0),
            name: String::from("主音符输入"),
            media_type: BusMediaType::Event,
            direction: BusDirection::Input,
            layout: ChannelLayout::Mono,
            owner_unit_id: UnitId(1),
        },
    ];

    UnitInfoTreeInput::new(units, program_lists, buses)
}

#[test]
fn build_valid_tree_and_audit_report() {
    let spec = match UnitInfoTreeSpec::validate_and_build(sample_input()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    let report = spec.audit_report();
    assert_eq!(report.unit_count, 4);
    assert_eq!(report.max_observed_depth, 2);
    assert_eq!(report.program_list_count, 2);
    assert_eq!(report.total_program_count, 4);
    assert_eq!(report.bus_count, 3);
    assert_eq!(report.total_audio_channels, 8);
    assert_eq!(report.total_event_channels, 1);
    assert_eq!(report.leaf_unit_ids, BTreeSet::from([UnitId(2), UnitId(3)]));
    assert_eq!(
        report.shared_program_list_ids,
        BTreeSet::from([ProgramListId(10)])
    );
}

#[test]
fn traversal_ancestors_paths_and_program_lookup() {
    let spec = match UnitInfoTreeSpec::validate_and_build(sample_input()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    assert_eq!(
        spec.preorder_traversal(),
        vec![UnitId::root(), UnitId(1), UnitId(2), UnitId(3)]
    );
    assert_eq!(spec.children(UnitId::root()), &[UnitId(1), UnitId(3)]);
    assert_eq!(
        spec.ancestors(UnitId(2)),
        Ok(vec![UnitId(1), UnitId::root()])
    );
    assert_eq!(spec.depth(UnitId(2)), Ok(2));
    assert_eq!(spec.is_descendant(UnitId(2), UnitId::root()), Ok(true));
    assert_eq!(spec.is_descendant(UnitId(1), UnitId(3)), Ok(false));
    assert_eq!(
        spec.unit_path(UnitId(2)),
        Ok(String::from("根单元 / 振荡器组 / 子振荡器A"))
    );
    assert_eq!(
        spec.units_for_program_list(ProgramListId(10)),
        vec![UnitId(1), UnitId(2)]
    );
    assert_eq!(spec.owner_unit_for_param(ParamId(201)), Some(UnitId(2)));
    assert_eq!(
        spec.resolve_program_name(UnitId(1), 2),
        Ok(Some("模拟主音"))
    );
    assert_eq!(spec.resolve_program_name(UnitId::root(), 0), Ok(None));
}

#[test]
fn bus_ownership_and_data_binding_validation() {
    let spec = match UnitInfoTreeSpec::validate_and_build(sample_input()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    let surround_key = BusKey {
        media_type: BusMediaType::Audio,
        direction: BusDirection::Output,
        index: BusIndex(1),
    };
    assert_eq!(spec.owner_unit_for_bus(surround_key), Some(UnitId(3)));
    assert_eq!(spec.validate_bus_ownership(surround_key, UnitId(3)), Ok(()));
    assert_eq!(
        spec.validate_bus_ownership(surround_key, UnitId(1)),
        Err(UnitTreeError::BusUnitOwnershipConflict {
            key: surround_key,
            expected_unit: UnitId(1),
            actual_unit: UnitId(3),
        })
    );
    assert_eq!(spec.buses_for_unit(UnitId(3)).len(), 1);

    assert_eq!(
        spec.validate_data_binding(&UnitDataBinding {
            unit_id: UnitId(1),
            selected_program_index: Some(2),
        }),
        Ok(())
    );
    assert_eq!(
        spec.validate_data_binding(&UnitDataBinding {
            unit_id: UnitId(1),
            selected_program_index: Some(99),
        }),
        Err(UnitTreeError::InvalidSelectedProgram {
            unit_id: UnitId(1),
            list_id: ProgramListId(10),
            program_index: 99,
        })
    );
    assert_eq!(
        spec.validate_data_binding(&UnitDataBinding {
            unit_id: UnitId::root(),
            selected_program_index: Some(0),
        }),
        Err(UnitTreeError::SelectedProgramWithoutList {
            unit_id: UnitId::root(),
        })
    );
}

#[test]
fn rejects_missing_root_and_invalid_root_parent() {
    let mut input = sample_input();
    input.units.retain(|unit| !unit.id.is_root());
    assert_eq!(
        UnitInfoTreeSpec::validate_and_build(input),
        Err(UnitTreeError::MissingRootUnit)
    );

    let mut bad_parent = sample_input();
    if let Some(root) = bad_parent.units.first_mut() {
        root.parent_unit_id = UnitId(1);
    }
    assert_eq!(
        UnitInfoTreeSpec::validate_and_build(bad_parent),
        Err(UnitTreeError::InvalidRootParent {
            parent_id: UnitId(1),
        })
    );
}

#[test]
fn rejects_cycles_and_depth_limit() {
    let cycle_input = UnitInfoTreeInput::new(
        vec![
            UnitInfo {
                id: UnitId::root(),
                name: String::from("根单元"),
                parent_unit_id: UnitId::root(),
                program_list_id: ProgramListId::none(),
                parameter_ids: BTreeSet::new(),
            },
            UnitInfo {
                id: UnitId(1),
                name: String::from("节点甲"),
                parent_unit_id: UnitId(2),
                program_list_id: ProgramListId::none(),
                parameter_ids: BTreeSet::new(),
            },
            UnitInfo {
                id: UnitId(2),
                name: String::from("节点乙"),
                parent_unit_id: UnitId(1),
                program_list_id: ProgramListId::none(),
                parameter_ids: BTreeSet::new(),
            },
        ],
        Vec::new(),
        Vec::new(),
    );
    assert!(matches!(
        UnitInfoTreeSpec::validate_and_build(cycle_input),
        Err(UnitTreeError::CycleDetected { .. })
    ));

    let mut shallow = sample_input();
    shallow.max_depth = 1;
    assert_eq!(
        UnitInfoTreeSpec::validate_and_build(shallow),
        Err(UnitTreeError::MaxDepthExceeded {
            unit_id: UnitId(2),
            depth: 2,
            max_depth: 1,
        })
    );
}

#[test]
fn rejects_shared_program_list_when_disallowed_and_duplicate_params() {
    let mut strict_input = sample_input();
    strict_input.allow_shared_program_lists = false;
    assert_eq!(
        UnitInfoTreeSpec::validate_and_build(strict_input),
        Err(UnitTreeError::ProgramListOwnershipAmbiguous {
            list_id: ProgramListId(10),
            units: vec![UnitId(1), UnitId(2)],
        })
    );

    let mut dup_param = sample_input();
    if let Some(unit) = dup_param.units.get_mut(2) {
        unit.parameter_ids.insert(ParamId(101));
    }
    assert_eq!(
        UnitInfoTreeSpec::validate_and_build(dup_param),
        Err(UnitTreeError::DuplicateParameterOwner {
            param_id: ParamId(101),
            first_unit: UnitId(1),
            second_unit: UnitId(2),
        })
    );
}

#[test]
fn error_display_is_chinese_and_informative() {
    let err = UnitTreeError::BusUnitOwnershipConflict {
        key: BusKey {
            media_type: BusMediaType::Audio,
            direction: BusDirection::Output,
            index: BusIndex(1),
        },
        expected_unit: UnitId(1),
        actual_unit: UnitId(3),
    };
    let text = err.to_string();
    assert!(text.contains("音频输出总线"));
    assert!(text.contains("归属冲突"));
}
