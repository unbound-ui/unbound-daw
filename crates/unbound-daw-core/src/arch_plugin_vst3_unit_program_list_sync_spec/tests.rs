use super::*;

fn build_sample_program_list(id: i32, name: &str, count: usize) -> ProgramListInfo {
    let programs = (0..count)
        .map(|idx| ProgramInfo::new(ProgramIndex(idx as i32), format!("音色-{idx}")))
        .collect();
    ProgramListInfo::new(ProgramListId(id), name, count, programs)
}

fn build_valid_snapshot(revision: u64) -> UnitProgramSnapshot {
    let mut snap = UnitProgramSnapshot::new(revision);
    snap.bind_program_list(build_sample_program_list(1, "主音色库", 3));
    snap.bind_program_list(build_sample_program_list(2, "混响预设", 2));
    snap.bind_unit(UnitInfo::new(
        UnitId::root(),
        UnitId::no_parent(),
        "根单元",
        ProgramListId::none(),
    ));
    snap.bind_unit(UnitInfo::new(
        UnitId(1),
        UnitId::root(),
        "振荡器组",
        ProgramListId(1),
    ));
    snap.bind_unit(UnitInfo::new(
        UnitId(2),
        UnitId(1),
        "主振荡器",
        ProgramListId::none(),
    ));
    snap.bind_unit(UnitInfo::new(
        UnitId(3),
        UnitId::root(),
        "效果器组",
        ProgramListId(2),
    ));
    snap.bind_param_to_unit(ParamId(100), UnitId(1));
    snap.bind_param_to_unit(ParamId(101), UnitId(2));
    snap.bind_param_to_unit(ParamId(200), UnitId(3));
    snap.set_active_program(ProgramListId(1), ProgramIndex(2));
    snap.set_active_program(ProgramListId(2), ProgramIndex(1));
    snap.select_unit(UnitId(2));
    snap
}

#[test]
fn valid_snapshot_passes_and_resolves_hierarchy() {
    let snap = build_valid_snapshot(1);
    let policy = UnitSyncPolicy::default();
    assert!(validate_snapshot(&snap, &policy).is_ok());

    let path = resolve_unit_path(&snap, UnitId(2));
    assert_eq!(path, Ok(vec![UnitId::root(), UnitId(1), UnitId(2)]));

    let children = build_unit_children_map(&snap);
    assert_eq!(
        children.get(&UnitId::root()),
        Some(&vec![UnitId(1), UnitId(3)])
    );
    assert_eq!(children.get(&UnitId(1)), Some(&vec![UnitId(2)]));

    let subtree_params = snap.params_in_subtree(UnitId(1));
    assert_eq!(subtree_params, Ok(vec![ParamId(100), ParamId(101)]));
    assert_eq!(snap.params_in_unit(UnitId(3)), vec![ParamId(200)]);
    assert_eq!(
        snap.units_bound_to_program_list(ProgramListId(1)),
        vec![UnitId(1)]
    );
}

#[test]
fn missing_root_unit_and_invalid_root_parent_are_rejected() {
    let policy = UnitSyncPolicy::default();
    let mut snap = UnitProgramSnapshot::new(1);
    snap.bind_unit(UnitInfo::new(
        UnitId(1),
        UnitId::no_parent(),
        "子单元",
        ProgramListId::none(),
    ));
    snap.select_unit(UnitId(1));
    assert_eq!(
        validate_snapshot(&snap, &policy),
        Err(UnitSyncError::MissingRootUnit)
    );

    let mut bad_root = build_valid_snapshot(1);
    bad_root.bind_unit(UnitInfo::new(
        UnitId::root(),
        UnitId(1),
        "根单元",
        ProgramListId::none(),
    ));
    assert_eq!(
        validate_snapshot(&bad_root, &policy),
        Err(UnitSyncError::InvalidRootParent { parent_id: 1 })
    );
}

#[test]
fn missing_parent_cycle_and_depth_limit_are_rejected() {
    let policy = UnitSyncPolicy::default();

    let mut missing_parent = build_valid_snapshot(1);
    missing_parent.bind_unit(UnitInfo::new(
        UnitId(9),
        UnitId(99),
        "孤立单元",
        ProgramListId::none(),
    ));
    assert_eq!(
        validate_snapshot(&missing_parent, &policy),
        Err(UnitSyncError::MissingParentUnit {
            unit_id: 9,
            parent_id: 99
        })
    );

    let mut cyclic = build_valid_snapshot(1);
    cyclic.bind_unit(UnitInfo::new(
        UnitId(10),
        UnitId(11),
        "环节点甲",
        ProgramListId::none(),
    ));
    cyclic.bind_unit(UnitInfo::new(
        UnitId(11),
        UnitId(12),
        "环节点乙",
        ProgramListId::none(),
    ));
    cyclic.bind_unit(UnitInfo::new(
        UnitId(12),
        UnitId(10),
        "环节点丙",
        ProgramListId::none(),
    ));
    assert!(matches!(
        validate_snapshot(&cyclic, &policy),
        Err(UnitSyncError::UnitCycleDetected { .. })
    ));

    let shallow_policy = UnitSyncPolicy {
        max_depth: 1,
        ..UnitSyncPolicy::default()
    };
    let deep = build_valid_snapshot(1);
    assert_eq!(
        validate_snapshot(&deep, &shallow_policy),
        Err(UnitSyncError::UnitDepthLimitExceeded {
            unit_id: 2,
            depth: 2,
            limit: 1
        })
    );
}

#[test]
fn program_list_constraints_are_enforced() {
    let policy = UnitSyncPolicy::default();

    let mut count_mismatch = build_valid_snapshot(1);
    count_mismatch.bind_program_list(ProgramListInfo::new(
        ProgramListId(1),
        "主音色库",
        4,
        vec![ProgramInfo::new(ProgramIndex(0), "初始")],
    ));
    assert_eq!(
        validate_snapshot(&count_mismatch, &policy),
        Err(UnitSyncError::ProgramCountMismatch {
            list_id: 1,
            declared: 4,
            actual: 1
        })
    );

    let mut empty_list = build_valid_snapshot(1);
    empty_list.bind_program_list(ProgramListInfo::new(
        ProgramListId(1),
        "空列表",
        0,
        Vec::new(),
    ));
    assert_eq!(
        validate_snapshot(&empty_list, &policy),
        Err(UnitSyncError::EmptyProgramListNotAllowed { list_id: 1 })
    );

    let mut non_contiguous = build_valid_snapshot(1);
    non_contiguous.bind_program_list(ProgramListInfo::new(
        ProgramListId(1),
        "跳跃列表",
        2,
        vec![
            ProgramInfo::new(ProgramIndex(1), "第一"),
            ProgramInfo::new(ProgramIndex(0), "第二"),
        ],
    ));
    assert_eq!(
        validate_snapshot(&non_contiguous, &policy),
        Err(UnitSyncError::NonContiguousProgramIndex {
            list_id: 1,
            expected: 0,
            actual: 1
        })
    );

    let mut dup_index = build_valid_snapshot(1);
    dup_index.bind_program_list(ProgramListInfo::new(
        ProgramListId(1),
        "重复列表",
        2,
        vec![
            ProgramInfo::new(ProgramIndex(0), "甲"),
            ProgramInfo::new(ProgramIndex(0), "乙"),
        ],
    ));
    assert_eq!(
        validate_snapshot(&dup_index, &policy),
        Err(UnitSyncError::DuplicateProgramIndex {
            list_id: 1,
            index: 0
        })
    );

    let mut out_of_range = build_valid_snapshot(1);
    out_of_range.bind_program_list(ProgramListInfo::new(
        ProgramListId(1),
        "越界列表",
        2,
        vec![
            ProgramInfo::new(ProgramIndex(0), "甲"),
            ProgramInfo::new(ProgramIndex(5), "乙"),
        ],
    ));
    assert_eq!(
        validate_snapshot(&out_of_range, &policy),
        Err(UnitSyncError::ProgramIndexOutOfRange {
            list_id: 1,
            index: 5,
            count: 2
        })
    );

    let mut empty_name = build_valid_snapshot(1);
    empty_name.bind_program_list(ProgramListInfo::new(
        ProgramListId(1),
        "匿名列表",
        1,
        vec![ProgramInfo::new(ProgramIndex(0), "   ")],
    ));
    assert_eq!(
        validate_snapshot(&empty_name, &policy),
        Err(UnitSyncError::EmptyProgramName {
            list_id: 1,
            index: 0
        })
    );
}

#[test]
fn unit_and_binding_validation_covers_shared_list_and_unknown_refs() {
    let mut no_shared = build_valid_snapshot(1);
    no_shared.bind_unit(UnitInfo::new(
        UnitId(4),
        UnitId::root(),
        "副振荡器组",
        ProgramListId(1),
    ));
    let allow_shared_policy = UnitSyncPolicy {
        allow_shared_program_list: true,
        ..UnitSyncPolicy::default()
    };
    assert!(validate_snapshot(&no_shared, &allow_shared_policy).is_ok());

    let disallow_shared_policy = UnitSyncPolicy {
        allow_shared_program_list: false,
        ..UnitSyncPolicy::default()
    };
    assert_eq!(
        validate_snapshot(&no_shared, &disallow_shared_policy),
        Err(UnitSyncError::SharedProgramListNotAllowed {
            list_id: 1,
            first_unit_id: 1,
            second_unit_id: 4
        })
    );

    let mut missing_list = build_valid_snapshot(1);
    missing_list.bind_unit(UnitInfo::new(
        UnitId(5),
        UnitId::root(),
        "未绑定列表单元",
        ProgramListId(77),
    ));
    assert_eq!(
        validate_snapshot(&missing_list, &allow_shared_policy),
        Err(UnitSyncError::MissingBoundProgramList {
            unit_id: 5,
            list_id: 77
        })
    );

    let mut bad_param = build_valid_snapshot(1);
    bad_param.bind_param_to_unit(ParamId(999), UnitId(88));
    assert_eq!(
        validate_snapshot(&bad_param, &allow_shared_policy),
        Err(UnitSyncError::ParamBoundToUnknownUnit {
            param_id: 999,
            unit_id: 88
        })
    );

    let mut bad_active = build_valid_snapshot(1);
    bad_active.set_active_program(ProgramListId(2), ProgramIndex(5));
    assert_eq!(
        validate_snapshot(&bad_active, &allow_shared_policy),
        Err(UnitSyncError::ActiveProgramIndexOutOfRange {
            list_id: 2,
            index: 5,
            count: 2
        })
    );
}

#[test]
fn unit_and_program_list_key_mismatch_and_limits_are_rejected() {
    let policy = UnitSyncPolicy {
        max_units: 2,
        ..UnitSyncPolicy::default()
    };
    let snap = build_valid_snapshot(1);
    assert_eq!(
        validate_snapshot(&snap, &policy),
        Err(UnitSyncError::UnitCountLimitExceeded {
            actual: 4,
            limit: 2
        })
    );

    let default_policy = UnitSyncPolicy::default();
    let mut bad_unit_key = build_valid_snapshot(1);
    bad_unit_key.units.insert(
        UnitId(50),
        UnitInfo::new(
            UnitId(51),
            UnitId::root(),
            "错位单元",
            ProgramListId::none(),
        ),
    );
    assert_eq!(
        validate_snapshot(&bad_unit_key, &default_policy),
        Err(UnitSyncError::UnitKeyMismatch {
            key: 50,
            unit_id: 51
        })
    );

    let mut bad_list_key = build_valid_snapshot(1);
    bad_list_key
        .program_lists
        .insert(ProgramListId(60), build_sample_program_list(61, "错位", 1));
    assert_eq!(
        validate_snapshot(&bad_list_key, &default_policy),
        Err(UnitSyncError::ProgramListKeyMismatch {
            key: 60,
            list_id: 61
        })
    );
}

#[test]
fn hot_refresh_diffs_clamps_active_program_and_falls_back_selected_unit() {
    let previous = build_valid_snapshot(1);
    let mut next = UnitProgramSnapshot::new(2);
    let shrunk_list = ProgramListInfo::new(
        ProgramListId(1),
        "主音色库",
        2,
        vec![
            ProgramInfo::new(ProgramIndex(0), "主音色新名").with_attribute("类别", "贝斯"),
            ProgramInfo::new(ProgramIndex(1), "音色-1"),
        ],
    );
    next.bind_program_list(shrunk_list);
    next.bind_program_list(build_sample_program_list(3, "新增调制库", 1));
    next.bind_unit(UnitInfo::new(
        UnitId::root(),
        UnitId::no_parent(),
        "根单元",
        ProgramListId::none(),
    ));
    next.bind_unit(UnitInfo::new(
        UnitId(1),
        UnitId::root(),
        "振荡器核心",
        ProgramListId(1),
    ));
    next.bind_unit(UnitInfo::new(
        UnitId(3),
        UnitId(1),
        "效果器组",
        ProgramListId(3),
    ));
    next.bind_param_to_unit(ParamId(100), UnitId(3));

    let policy = UnitSyncPolicy::default();
    let applied_res = apply_hot_refresh(&previous, &next, &policy);
    assert!(applied_res.is_ok());
    if let Ok((applied, report)) = applied_res {
        assert_eq!(report.from_revision, 1);
        assert_eq!(report.to_revision, 2);
        assert!(report.requires_host_resync);
        assert_eq!(report.resolved_selected_unit, UnitId::root());
        assert_eq!(applied.selected_unit_id, UnitId::root());
        assert_eq!(
            applied.active_program_by_list.get(&ProgramListId(1)),
            Some(&ProgramIndex(1))
        );

        let kinds: BTreeSet<HotRefreshChangeKind> =
            report.changes.iter().map(|item| item.kind).collect();
        assert!(kinds.contains(&HotRefreshChangeKind::UnitRemoved));
        assert!(kinds.contains(&HotRefreshChangeKind::UnitRenamed));
        assert!(kinds.contains(&HotRefreshChangeKind::UnitReparented));
        assert!(kinds.contains(&HotRefreshChangeKind::UnitProgramListRebound));
        assert!(kinds.contains(&HotRefreshChangeKind::ProgramListRemoved));
        assert!(kinds.contains(&HotRefreshChangeKind::ProgramListAdded));
        assert!(kinds.contains(&HotRefreshChangeKind::ProgramListCountChanged));
        assert!(kinds.contains(&HotRefreshChangeKind::ProgramRenamed));
        assert!(kinds.contains(&HotRefreshChangeKind::ProgramAttributeChanged));
        assert!(kinds.contains(&HotRefreshChangeKind::ParamUnitRebound));
        assert!(kinds.contains(&HotRefreshChangeKind::ActiveProgramClamped));
        assert!(kinds.contains(&HotRefreshChangeKind::SelectedUnitFallback));
    }
}

#[test]
fn hot_refresh_rejects_non_monotonic_revision_unless_downgrade_allowed() {
    let previous = build_valid_snapshot(5);
    let next = build_valid_snapshot(5);
    let strict = UnitSyncPolicy::default();
    assert_eq!(
        plan_hot_refresh(&previous, &next, &strict),
        Err(UnitSyncError::RevisionNotMonotonic {
            previous: 5,
            next: 5
        })
    );

    let downgrade_allowed = UnitSyncPolicy {
        allow_hot_refresh_downgrade: true,
        ..UnitSyncPolicy::default()
    };
    let report = plan_hot_refresh(&previous, &next, &downgrade_allowed);
    assert!(report.is_ok());
    if let Ok(value) = report {
        assert!(!value.requires_host_resync);
        assert!(value.changes.is_empty());
    }
}

#[test]
fn all_error_messages_are_non_empty_simplified_chinese() {
    let samples = vec![
        UnitSyncError::InvalidUnitId { unit_id: -2 },
        UnitSyncError::EmptyUnitName { unit_id: 1 },
        UnitSyncError::UnitKeyMismatch { key: 1, unit_id: 2 },
        UnitSyncError::UnitCountLimitExceeded {
            actual: 10,
            limit: 4,
        },
        UnitSyncError::MissingRootUnit,
        UnitSyncError::InvalidRootParent { parent_id: 3 },
        UnitSyncError::MissingParentUnit {
            unit_id: 2,
            parent_id: 9,
        },
        UnitSyncError::UnitCycleDetected { unit_id: 4 },
        UnitSyncError::UnitDepthLimitExceeded {
            unit_id: 5,
            depth: 6,
            limit: 3,
        },
        UnitSyncError::InvalidProgramListId { list_id: -3 },
        UnitSyncError::EmptyProgramListName { list_id: 1 },
        UnitSyncError::ProgramListKeyMismatch { key: 1, list_id: 2 },
        UnitSyncError::ProgramListCountLimitExceeded {
            actual: 5,
            limit: 2,
        },
        UnitSyncError::ProgramsPerListLimitExceeded {
            list_id: 1,
            actual: 8,
            limit: 4,
        },
        UnitSyncError::ProgramCountMismatch {
            list_id: 1,
            declared: 3,
            actual: 2,
        },
        UnitSyncError::EmptyProgramListNotAllowed { list_id: 1 },
        UnitSyncError::ProgramIndexOutOfRange {
            list_id: 1,
            index: 9,
            count: 3,
        },
        UnitSyncError::DuplicateProgramIndex {
            list_id: 1,
            index: 0,
        },
        UnitSyncError::NonContiguousProgramIndex {
            list_id: 1,
            expected: 0,
            actual: 2,
        },
        UnitSyncError::EmptyProgramName {
            list_id: 1,
            index: 0,
        },
        UnitSyncError::MissingBoundProgramList {
            unit_id: 1,
            list_id: 9,
        },
        UnitSyncError::SharedProgramListNotAllowed {
            list_id: 1,
            first_unit_id: 1,
            second_unit_id: 2,
        },
        UnitSyncError::ParamBoundToUnknownUnit {
            param_id: 10,
            unit_id: 7,
        },
        UnitSyncError::SelectedUnitNotFound { unit_id: 8 },
        UnitSyncError::ActiveProgramListNotFound { list_id: 6 },
        UnitSyncError::ActiveProgramIndexOutOfRange {
            list_id: 1,
            index: 4,
            count: 2,
        },
        UnitSyncError::RevisionNotMonotonic {
            previous: 3,
            next: 2,
        },
    ];

    for err in samples {
        let msg = err.to_string();
        assert!(!msg.trim().is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
