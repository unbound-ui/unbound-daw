use super::*;

fn sample_param(param_id: u32) -> ParameterContext {
    ParameterContext {
        param_id: ParamId(param_id),
        display_title: "主输出增益".to_string(),
        units: "dB".to_string(),
        normalized_value: 0.75,
        default_normalized_value: 0.5,
        is_automatable: true,
        is_read_only: false,
        is_bypass: false,
        has_midi_mapping: false,
        has_clipboard_value: false,
    }
}

fn plugin_item(tag: i32, name: &str) -> ContextMenuItem {
    ContextMenuItem {
        tag: MenuItemTag(tag),
        name: name.to_string(),
        flags: MenuItemFlags::default(),
        origin: ContextMenuItemOrigin::PluginProvided,
    }
}

fn separator_item() -> ContextMenuItem {
    ContextMenuItem {
        tag: MenuItemTag(0),
        name: String::new(),
        flags: MenuItemFlags::separator(),
        origin: ContextMenuItemOrigin::Separator,
    }
}

fn default_viewport() -> ViewportBounds {
    ViewportBounds {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    }
}

#[test]
fn flags_roundtrip_bitmask() {
    let flags = MenuItemFlags {
        is_separator: false,
        is_disabled: true,
        is_checked: true,
        is_group_start: true,
        is_group_end: false,
    };
    let mask = flags.to_vst3_bitmask();
    assert_eq!(MenuItemFlags::from_vst3_bitmask(mask), flags);
    assert_eq!(mask, (1 << 1) | (1 << 2) | (1 << 3));
}

#[test]
fn clamp_popup_keeps_menu_within_viewport() {
    let vp = default_viewport();
    let clamped = vp.clamp_popup(MenuPoint { x: 1850, y: 1020 }, 240, 180);
    assert_eq!(clamped, Ok(MenuPoint { x: 1680, y: 900 }));

    let clamped_neg = vp.clamp_popup(MenuPoint { x: -40, y: -15 }, 200, 120);
    assert_eq!(clamped_neg, Ok(MenuPoint { x: 0, y: 0 }));

    assert_eq!(
        ViewportBounds {
            left: 10,
            top: 10,
            right: 10,
            bottom: 100
        }
        .validate(),
        Err(ContextMenuSpecError::InvalidViewportBounds)
    );
}

#[test]
fn open_session_injects_host_items_and_normalizes_separators() {
    let mut registry = ContextMenuRegistry::default();
    assert_eq!(registry.register_parameter(sample_param(42)), Ok(()));

    let plugin_items = vec![
        separator_item(),
        plugin_item(1, "打开插件预置"),
        separator_item(),
        separator_item(),
        plugin_item(2, "切换旁通"),
        separator_item(),
    ];

    let session_id = registry.open_session(
        Some(ParamId(42)),
        &plugin_items,
        &[HostMenuAction::CustomAction(7)],
        MenuPoint { x: 320, y: 240 },
        default_viewport(),
        220,
        300,
    );
    assert!(session_id.is_ok());
    let sid = match session_id {
        Ok(value) => value,
        Err(_) => return,
    };

    let snapshot = match registry.session(sid) {
        Ok(value) => value,
        Err(_) => return,
    };
    let summary = snapshot.summarize();
    assert_eq!(summary.plugin_items, 2);
    assert_eq!(summary.host_items, 9);
    assert_eq!(summary.separator_count, 2);
    assert_eq!(summary.enabled_count, 9);
    assert_eq!(summary.disabled_count, 2);
    assert!(!snapshot.items[0].flags.is_separator);
    assert!(!snapshot.items[snapshot.items.len() - 1].flags.is_separator);
}

#[test]
fn execute_host_and_plugin_items_enforces_lifecycle() {
    let mut registry = ContextMenuRegistry::default();
    let mut param = sample_param(101);
    param.has_midi_mapping = true;
    param.has_clipboard_value = true;
    assert_eq!(registry.register_parameter(param), Ok(()));

    let sid = match registry.open_session(
        Some(ParamId(101)),
        &[plugin_item(10, "插件自有操作")],
        &[],
        MenuPoint { x: 100, y: 120 },
        default_viewport(),
        200,
        240,
    ) {
        Ok(value) => value,
        Err(_) => return,
    };

    let host_tag =
        MenuItemTag(registry.limits().host_tag_base + HostMenuAction::UnbindMidiLearn.tag_offset());
    let action = registry.execute_item(sid, host_tag);
    assert_eq!(
        action,
        Ok(ResolvedMenuAction::HostTarget {
            session_id: sid,
            action: HostMenuAction::UnbindMidiLearn,
            param_id: Some(ParamId(101)),
        })
    );

    assert_eq!(
        registry.execute_item(sid, MenuItemTag(10)),
        Err(ContextMenuSpecError::SessionClosed { session_id: sid.0 })
    );
    assert!(registry.active_session_ids().is_empty());
}

#[test]
fn read_only_and_non_automatable_param_filters_host_actions() {
    let mut registry = ContextMenuRegistry::default();
    let mut param = sample_param(77);
    param.is_automatable = false;
    param.is_read_only = true;
    assert_eq!(registry.register_parameter(param), Ok(()));

    let items = match registry.build_host_items_for_param(ParamId(77), &[]) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(items.iter().all(|entry| !matches!(
        entry.origin,
        ContextMenuItemOrigin::HostInjected {
            action: HostMenuAction::ShowAutomationLane,
            ..
        }
    )));

    let reset_item = items.iter().find(|entry| {
        matches!(
            entry.origin,
            ContextMenuItemOrigin::HostInjected {
                action: HostMenuAction::ResetToDefault,
                ..
            }
        )
    });
    assert!(reset_item.is_some_and(|entry| entry.flags.is_disabled));
}

#[test]
fn rejects_tag_collision_duplicate_tag_and_unbalanced_groups() {
    let registry = ContextMenuRegistry::default();
    assert_eq!(
        registry.validate_plugin_items(&[plugin_item(registry.limits().host_tag_base, "冲突项")]),
        Err(ContextMenuSpecError::ReservedHostTagCollision {
            tag: registry.limits().host_tag_base
        })
    );

    assert_eq!(
        registry.validate_plugin_items(&[plugin_item(5, "甲"), plugin_item(5, "乙")]),
        Err(ContextMenuSpecError::DuplicateMenuTag { tag: 5 })
    );

    let mut unbalanced = plugin_item(6, "分组开始");
    unbalanced.flags = MenuItemFlags::group_start();
    assert_eq!(
        registry.validate_plugin_items(&[unbalanced]),
        Err(ContextMenuSpecError::UnbalancedGroupNesting)
    );
}

#[test]
fn error_display_is_simplified_chinese() {
    let msg = ContextMenuSpecError::ParameterNotFound { param_id: 9 }.to_string();
    assert!(msg.contains("未定位到目标参数"));
    assert!(msg.contains('9'));
}
