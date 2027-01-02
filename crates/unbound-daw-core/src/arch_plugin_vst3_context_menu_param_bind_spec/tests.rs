use super::{
    AutomationWriteMode, ComponentHandler3Spec, ConflictPolicy, ContextMenuSpecError,
    HostActionEffect, HostActionKind, HostContextMenuConfig, MenuAnchor, MenuItemFlags,
    MenuItemSpec, MenuSessionState, ParamDescriptor, ParamKey, ThreadKind, validate_menu_items,
};

fn sample_param(param_id: u32) -> ParamDescriptor {
    ParamDescriptor {
        param_id,
        title: String::from("截止频率"),
        default_normalized: 0.5,
        current_normalized: 0.75,
        is_automatable: true,
        is_read_only: false,
        is_hidden: false,
        is_bypass: false,
    }
}

fn setup_handler() -> ComponentHandler3Spec {
    let mut handler = ComponentHandler3Spec::new(HostContextMenuConfig::default());
    let registered = handler.register_param(10, sample_param(42));
    assert!(registered.is_ok());
    handler
}

#[test]
fn quick_mount_automation_lifecycle_succeeds() {
    let mut handler = setup_handler();
    let session_id = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 42) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建菜单失败：{err}");
            return;
        }
    };
    let items = match handler.build_default_host_items(10, 42, 2) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "构建菜单失败：{err}");
            return;
        }
    };
    assert!(
        handler
            .populate_menu(ThreadKind::UiMain, session_id, items)
            .is_ok()
    );
    assert!(
        handler
            .popup_menu(
                ThreadKind::UiMain,
                session_id,
                MenuAnchor { x: 120, y: 240 }
            )
            .is_ok()
    );
    let effect = handler.execute_menu_item(ThreadKind::UiMain, session_id, 1001);
    match effect {
        Ok(HostActionEffect::AutomationQuickMounted {
            record,
            created_new,
        }) => {
            assert!(created_new);
            assert_eq!(record.track_id, 1);
            assert_eq!(record.lane_index, 1);
            assert_eq!(record.mode, AutomationWriteMode::Read);
            assert!((record.baseline_normalized - 0.75).abs() < 1e-9);
        }
        other => assert!(false, "未返回预期快捷挂载结果：{other:?}"),
    }
    assert_eq!(handler.audit_log().len(), 1);
    assert!(handler.release_menu(ThreadKind::UiMain, session_id).is_ok());
    assert_eq!(
        handler.session(session_id).map(|s| s.state),
        Some(MenuSessionState::Released)
    );
}

#[test]
fn rejects_non_ui_thread_access() {
    let mut handler = setup_handler();
    let res = handler.create_context_menu(ThreadKind::AudioRealtime, 1, 10, 42);
    assert_eq!(
        res,
        Err(ContextMenuSpecError::InvalidThread {
            actual: ThreadKind::AudioRealtime
        })
    );
}

#[test]
fn midi_learn_and_conflict_rejection() {
    let mut handler = setup_handler();
    assert!(handler.register_param(10, sample_param(99)).is_ok());

    let s1 = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 42) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            return;
        }
    };
    let items1 = match handler.build_default_host_items(10, 42, 0) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "构建菜单失败：{err}");
            return;
        }
    };
    assert!(
        handler
            .populate_menu(ThreadKind::UiMain, s1, items1)
            .is_ok()
    );
    assert!(
        handler
            .popup_menu(ThreadKind::UiMain, s1, MenuAnchor { x: 10, y: 20 })
            .is_ok()
    );
    assert!(
        handler
            .execute_menu_item(ThreadKind::UiMain, s1, 1004)
            .is_ok()
    );
    assert_eq!(
        handler.pending_midi_learn_target(),
        Some(ParamKey {
            instance_id: 10,
            param_id: 42
        })
    );
    assert!(
        handler
            .complete_midi_learn(ThreadKind::UiMain, 0, 74)
            .is_ok()
    );

    let s2 = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 99) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            return;
        }
    };
    let items2 = match handler.build_default_host_items(10, 99, 0) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "构建菜单失败：{err}");
            return;
        }
    };
    assert!(
        handler
            .populate_menu(ThreadKind::UiMain, s2, items2)
            .is_ok()
    );
    assert!(
        handler
            .popup_menu(ThreadKind::UiMain, s2, MenuAnchor { x: 10, y: 20 })
            .is_ok()
    );
    assert!(
        handler
            .execute_menu_item(ThreadKind::UiMain, s2, 1004)
            .is_ok()
    );
    let conflict = handler.complete_midi_learn(ThreadKind::UiMain, 0, 74);
    assert_eq!(
        conflict,
        Err(ContextMenuSpecError::MidiCcConflict {
            channel: 0,
            cc_number: 74,
            existing_param_id: 42
        })
    );
}

#[test]
fn quick_control_conflict_policy_is_enforced() {
    let config = HostContextMenuConfig {
        quick_control_conflict_policy: ConflictPolicy::RejectConflict,
        ..HostContextMenuConfig::default()
    };
    let mut handler = ComponentHandler3Spec::new(config);
    assert!(handler.register_param(10, sample_param(1)).is_ok());
    assert!(handler.register_param(10, sample_param(2)).is_ok());

    let s1 = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 1) {
        Ok(id) => id,
        Err(_) => return assert!(false),
    };
    let items1 = match handler.build_default_host_items(10, 1, 3) {
        Ok(list) => list,
        Err(_) => return assert!(false),
    };
    assert!(
        handler
            .populate_menu(ThreadKind::UiMain, s1, items1)
            .is_ok()
    );
    assert!(
        handler
            .popup_menu(ThreadKind::UiMain, s1, MenuAnchor { x: 0, y: 0 })
            .is_ok()
    );
    assert!(
        handler
            .execute_menu_item(ThreadKind::UiMain, s1, 1006)
            .is_ok()
    );

    let s2 = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 2) {
        Ok(id) => id,
        Err(_) => return assert!(false),
    };
    let items2 = match handler.build_default_host_items(10, 2, 3) {
        Ok(list) => list,
        Err(_) => return assert!(false),
    };
    assert!(
        handler
            .populate_menu(ThreadKind::UiMain, s2, items2)
            .is_ok()
    );
    assert!(
        handler
            .popup_menu(ThreadKind::UiMain, s2, MenuAnchor { x: 0, y: 0 })
            .is_ok()
    );
    let err = handler.execute_menu_item(ThreadKind::UiMain, s2, 1006);
    assert_eq!(
        err,
        Err(ContextMenuSpecError::QuickControlSlotOccupied {
            slot: 3,
            existing_param_id: 1
        })
    );
}

#[test]
fn validates_group_balance_and_plugin_tag_range() {
    let unbalanced = vec![MenuItemSpec {
        tag: 2001,
        title: String::from("扩展分组"),
        action: HostActionKind::CustomPluginItem,
        flags: MenuItemFlags::group_start(),
        quick_control_slot: None,
        target_lane_mode: None,
    }];
    assert_eq!(
        validate_menu_items(&unbalanced),
        Err(ContextMenuSpecError::UnbalancedMenuGroup)
    );

    let bad_tag = vec![MenuItemSpec {
        tag: 500,
        title: String::from("非法标签"),
        action: HostActionKind::CustomPluginItem,
        flags: MenuItemFlags::none(),
        quick_control_slot: None,
        target_lane_mode: None,
    }];
    assert_eq!(
        validate_menu_items(&bad_tag),
        Err(ContextMenuSpecError::InvalidMenuTagRange {
            tag: 500,
            action: HostActionKind::CustomPluginItem
        })
    );
}

#[test]
fn copy_and_reset_param_value() {
    let mut handler = setup_handler();
    let s1 = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 42) {
        Ok(id) => id,
        Err(_) => return assert!(false),
    };
    let items = match handler.build_default_host_items(10, 42, 0) {
        Ok(list) => list,
        Err(_) => return assert!(false),
    };
    assert!(handler.populate_menu(ThreadKind::UiMain, s1, items).is_ok());
    assert!(
        handler
            .popup_menu(ThreadKind::UiMain, s1, MenuAnchor { x: 50, y: 60 })
            .is_ok()
    );
    assert!(
        handler
            .execute_menu_item(ThreadKind::UiMain, s1, 1008)
            .is_ok()
    );
    assert_eq!(handler.clipboard_value(), Some(0.75));

    let s2 = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 42) {
        Ok(id) => id,
        Err(_) => return assert!(false),
    };
    let items2 = match handler.build_default_host_items(10, 42, 0) {
        Ok(list) => list,
        Err(_) => return assert!(false),
    };
    assert!(
        handler
            .populate_menu(ThreadKind::UiMain, s2, items2)
            .is_ok()
    );
    assert!(
        handler
            .popup_menu(ThreadKind::UiMain, s2, MenuAnchor { x: 50, y: 60 })
            .is_ok()
    );
    assert!(
        handler
            .execute_menu_item(ThreadKind::UiMain, s2, 1009)
            .is_ok()
    );
    assert_eq!(
        handler.param_current_value(ParamKey {
            instance_id: 10,
            param_id: 42
        }),
        Some(0.5)
    );
}

#[test]
fn active_session_conflict_when_supersede_disabled() {
    let config = HostContextMenuConfig {
        allow_supersede_active_menu: false,
        ..HostContextMenuConfig::default()
    };
    let mut handler = ComponentHandler3Spec::new(config);
    assert!(handler.register_param(10, sample_param(42)).is_ok());
    let first = match handler.create_context_menu(ThreadKind::UiMain, 1, 10, 42) {
        Ok(id) => id,
        Err(_) => return assert!(false),
    };
    let second = handler.create_context_menu(ThreadKind::UiMain, 1, 10, 42);
    assert_eq!(
        second,
        Err(ContextMenuSpecError::ActiveSessionConflict {
            instance_id: 10,
            existing_session_id: first
        })
    );
}
