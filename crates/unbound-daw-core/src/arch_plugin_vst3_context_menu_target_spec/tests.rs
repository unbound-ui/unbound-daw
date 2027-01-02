use super::*;

fn default_targets() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    set.insert("host.automation".to_string());
    set.insert("host.parameter".to_string());
    set
}

fn contains_zh_error(errors: &[MenuValidationError], expected: &MenuValidationError) -> bool {
    errors.iter().any(|err| err == expected)
}

#[test]
fn valid_grouped_context_menu_passes_and_dispatches() {
    let items = vec![
        MenuItemSpec::action(
            1,
            "打开自动化曲线",
            MenuItemFlags::plain(),
            Some("host.automation"),
        ),
        MenuItemSpec::separator(2),
        MenuItemSpec::group_start(3, "参数操作"),
        MenuItemSpec::action(
            4,
            "重置为默认值",
            MenuItemFlags::plain(),
            Some("host.parameter"),
        ),
        MenuItemSpec::action(
            5,
            "启用参数锁定",
            MenuItemFlags::checked(),
            Some("host.parameter"),
        ),
        MenuItemSpec::group_end(6),
    ];
    let routes = vec![
        MenuTargetRoute::new(1, "host.automation", "automation.open", true),
        MenuTargetRoute::new(4, "host.parameter", "parameter.reset", true),
        MenuTargetRoute::new(5, "host.parameter", "parameter.lock", true),
    ];
    let validated = match validate_context_menu_strict(&items, &routes, &default_targets()) {
        Ok(menu) => menu,
        Err(errs) => {
            assert!(errs.is_empty(), "预期通过校验，实际错误：{errs:?}");
            return;
        }
    };
    assert_eq!(validated.item_count(), 6);
    assert_eq!(validated.action_count(), 3);
    assert_eq!(validated.separator_count(), 1);
    assert_eq!(validated.group_count(), 1);
    assert_eq!(validated.max_observed_depth(), 1);
    assert_eq!(
        validated
            .resolve_dispatch(4)
            .ok()
            .map(|r| r.command_id.as_str()),
        Some("parameter.reset")
    );
}

#[test]
fn empty_menu_is_rejected_with_chinese_message() {
    let result = validate_context_menu_strict(&[], &[], &default_targets());
    let errors = match result {
        Ok(_) => {
            assert!(false, "空菜单应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(contains_zh_error(&errors, &MenuValidationError::EmptyMenu));
    assert_eq!(errors[0].to_string(), "上下文菜单不能为空");
}

#[test]
fn duplicate_and_negative_item_tags_are_rejected() {
    let items = vec![
        MenuItemSpec::action(
            -1,
            "非法负标识",
            MenuItemFlags::plain(),
            Some("host.parameter"),
        ),
        MenuItemSpec::action(10, "项目甲", MenuItemFlags::plain(), Some("host.parameter")),
        MenuItemSpec::action(10, "项目乙", MenuItemFlags::plain(), Some("host.parameter")),
    ];
    let routes = vec![
        MenuTargetRoute::new(-1, "host.parameter", "cmd.neg", true),
        MenuTargetRoute::new(10, "host.parameter", "cmd.dup", true),
    ];
    let errors = match validate_context_menu_strict(&items, &routes, &default_targets()) {
        Ok(_) => {
            assert!(false, "重复与负数标识应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::NegativeItemTag { tag: -1 }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::DuplicateItemTag { tag: 10 }
    ));
}

#[test]
fn group_nesting_depth_and_balance_are_validated() {
    let mut policy = MenuValidationPolicy::default();
    policy.max_group_depth = 2;
    let items = vec![
        MenuItemSpec::group_start(1, "一级"),
        MenuItemSpec::group_start(2, "二级"),
        MenuItemSpec::group_start(3, "三级"),
        MenuItemSpec::action(4, "动作", MenuItemFlags::plain(), Some("host.parameter")),
        MenuItemSpec::group_end(5),
        MenuItemSpec::group_end(6),
    ];
    let routes = vec![MenuTargetRoute::new(4, "host.parameter", "cmd.deep", true)];
    let errors = match validate_context_menu(&items, &routes, &default_targets(), &policy) {
        Ok(_) => {
            assert!(false, "超深与未闭合分组应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::GroupDepthExceeded {
            tag: 3,
            depth: 3,
            max_depth: 2,
        }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::UnclosedGroup { unclosed_count: 1 }
    ));
}

#[test]
fn empty_group_and_unmatched_group_end_are_rejected() {
    let items = vec![
        MenuItemSpec::group_start(1, "空分组"),
        MenuItemSpec::group_end(2),
        MenuItemSpec::group_end(3),
    ];
    let errors = match validate_context_menu_strict(&items, &[], &default_targets()) {
        Ok(_) => {
            assert!(false, "空分组与多余结束项应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::EmptyGroup { start_tag: 1 }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::UnmatchedGroupEnd { tag: 3 }
    ));
}

#[test]
fn separator_boundaries_are_enforced() {
    let items = vec![
        MenuItemSpec::separator(1),
        MenuItemSpec::action(2, "动作", MenuItemFlags::plain(), Some("host.parameter")),
        MenuItemSpec::separator(3),
        MenuItemSpec::separator(4),
        MenuItemSpec::separator(5),
    ];
    let routes = vec![MenuTargetRoute::new(2, "host.parameter", "cmd.ok", true)];
    let errors = match validate_context_menu_strict(&items, &routes, &default_targets()) {
        Ok(_) => {
            assert!(false, "非法分隔符边界应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::SeparatorAtStart { tag: 1, depth: 0 }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::ConsecutiveSeparator {
            tag: 4,
            prev_tag: 3,
        }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::SeparatorAtEnd { tag: 5, depth: 0 }
    ));
}

#[test]
fn disabled_and_checked_flag_conflicts_are_rejected() {
    let conflict_flags = MenuItemFlags {
        is_separator: false,
        is_disabled: true,
        is_checked: true,
        is_group_start: false,
        is_group_end: false,
    };
    let bad_separator_flags = MenuItemFlags {
        is_separator: true,
        is_disabled: false,
        is_checked: true,
        is_group_start: false,
        is_group_end: false,
    };
    let items = vec![
        MenuItemSpec::action(1, "冲突动作", conflict_flags, Some("host.parameter")),
        MenuItemSpec::action(2, "分隔符标题", bad_separator_flags, None),
    ];
    let routes = vec![MenuTargetRoute::new(
        1,
        "host.parameter",
        "cmd.conflict",
        true,
    )];
    let errors = match validate_context_menu_strict(&items, &routes, &default_targets()) {
        Ok(_) => {
            assert!(false, "互斥标志组合应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::DisabledAndCheckedConflict { tag: 1 }
    ));
    assert!(errors.iter().any(|err| matches!(
        err,
        MenuValidationError::InvalidFlagCombination { tag: 2, .. }
    )));
}

#[test]
fn route_validation_catches_unregistered_mismatch_duplicate_and_missing() {
    let items = vec![
        MenuItemSpec::action(1, "动作一", MenuItemFlags::plain(), Some("host.parameter")),
        MenuItemSpec::action(2, "动作二", MenuItemFlags::plain(), Some("host.automation")),
        MenuItemSpec::separator(3),
        MenuItemSpec::action(4, "动作三", MenuItemFlags::plain(), Some("host.parameter")),
    ];
    let routes = vec![
        MenuTargetRoute::new(1, "host.automation", "cmd.mismatch", true),
        MenuTargetRoute::new(1, "host.parameter", "cmd.dup", true),
        MenuTargetRoute::new(3, "host.parameter", "cmd.sep", true),
        MenuTargetRoute::new(99, "host.missing", "cmd.unknown", true),
    ];
    let errors = match validate_context_menu_strict(&items, &routes, &default_targets()) {
        Ok(_) => {
            assert!(false, "非法回调路由应返回错误");
            return;
        }
        Err(errs) => errs,
    };
    assert!(
        errors
            .iter()
            .any(|err| matches!(err, MenuValidationError::RouteTargetMismatch { tag: 1, .. }))
    );
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::DuplicateRouteTag { tag: 1 }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::RouteOnNonActionItem {
            tag: 3,
            kind: MenuItemKind::Separator,
        }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::RouteTargetUnknownItem { tag: 99 }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::TargetNotRegistered {
            target_id: "host.missing".to_string(),
        }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::MissingRouteForAction { tag: 2 }
    ));
    assert!(contains_zh_error(
        &errors,
        &MenuValidationError::MissingRouteForAction { tag: 4 }
    ));
}

#[test]
fn dispatch_blocks_disabled_checked_and_non_action_items() {
    let items = vec![
        MenuItemSpec::action(
            1,
            "禁用项",
            MenuItemFlags::disabled(),
            Some("host.parameter"),
        ),
        MenuItemSpec::separator(2),
        MenuItemSpec::action(
            3,
            "已勾选项",
            MenuItemFlags::checked(),
            Some("host.parameter"),
        ),
    ];
    let routes = vec![
        MenuTargetRoute::new(1, "host.parameter", "cmd.disabled", true),
        MenuTargetRoute::new(3, "host.parameter", "cmd.checked", false),
    ];
    let validated = match validate_context_menu_strict(&items, &routes, &default_targets()) {
        Ok(menu) => menu,
        Err(errs) => {
            assert!(errs.is_empty(), "菜单定义本身合法：{errs:?}");
            return;
        }
    };
    assert_eq!(
        validated.resolve_dispatch(1),
        Err(MenuValidationError::DispatchItemDisabled { tag: 1 })
    );
    assert_eq!(
        validated.resolve_dispatch(2),
        Err(MenuValidationError::DispatchItemNotActionable {
            tag: 2,
            kind: MenuItemKind::Separator,
        })
    );
    assert_eq!(
        validated.resolve_dispatch(3),
        Err(MenuValidationError::DispatchCheckedBlocked { tag: 3 })
    );
    assert_eq!(
        validated.resolve_dispatch(404),
        Err(MenuValidationError::DispatchItemNotFound { tag: 404 })
    );
}
