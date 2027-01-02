use super::{
    ControlCurve, ControlPolarity, HardwareEncoderMode, HardwareProfile, LayoutSpecError,
    MacroBinding, MacroCurveMode, MacroKnob, ParameterSpec, RemoteControlPage, RemoteControlSlot,
    RemoteControlsLayoutSpec, SectionPath, max_bindings_per_macro, max_macros_per_bank,
    max_pages_per_plugin, remote_controls_count,
};

fn make_param(id: u32, min_value: f64, max_value: f64, default_value: f64) -> ParameterSpec {
    ParameterSpec {
        param_id: id,
        min_value,
        max_value,
        default_value,
        automatable: true,
        read_only: false,
        stepped_count: None,
    }
}

fn make_slot(slot_index: u8, param_id: Option<u32>, label: &str) -> RemoteControlSlot {
    RemoteControlSlot {
        slot_index,
        param_id,
        label: label.to_string(),
        short_label: label.to_string(),
        polarity: ControlPolarity::Unipolar,
        curve: ControlCurve::Linear,
        encoder_mode: HardwareEncoderMode::Absolute,
        default_normalized: 0.5,
        is_locked: false,
    }
}

fn build_demo_layout() -> Result<RemoteControlsLayoutSpec, LayoutSpecError> {
    let mut layout = RemoteControlsLayoutSpec::new("com.unbound.synth.va")?;
    layout.register_parameter(make_param(10, 20.0, 20000.0, 1200.0))?;
    layout.register_parameter(make_param(11, 0.0, 1.0, 0.2))?;
    layout.register_parameter(make_param(12, -24.0, 24.0, 0.0))?;
    layout.register_parameter(ParameterSpec {
        param_id: 13,
        min_value: 0.0,
        max_value: 3.0,
        default_value: 1.0,
        automatable: true,
        read_only: false,
        stepped_count: Some(4),
    })?;
    let mut read_only = make_param(99, 0.0, 1.0, 0.0);
    read_only.read_only = true;
    read_only.automatable = false;
    layout.register_parameter(read_only)?;

    let filter_section = SectionPath::parse("合成器/滤波器")?;
    let env_section = SectionPath::parse("合成器/包络")?;
    let mut page1 = RemoteControlPage::new(1, "滤波器主页", Some(filter_section));
    page1.slots[0] = Some(make_slot(0, Some(10), "截止频率"));
    page1.slots[1] = Some(make_slot(1, Some(11), "共振"));
    layout.add_page(page1)?;

    let mut page2 = RemoteControlPage::new(2, "驱动与模式", Some(env_section));
    page2.slots[0] = Some(make_slot(0, Some(12), "增益偏移"));
    layout.add_page(page2)?;
    Ok(layout)
}

#[test]
fn test_constants_and_section_path_validation() {
    assert_eq!(remote_controls_count(), 8);
    assert_eq!(max_pages_per_plugin(), 64);
    assert_eq!(max_macros_per_bank(), 16);
    assert_eq!(max_bindings_per_macro(), 8);

    let parsed = SectionPath::parse(" 合成器 / 滤波器 / 主控 ");
    assert!(parsed.is_ok());
    if let Ok(path) = parsed {
        assert_eq!(path.as_canonical(), "合成器/滤波器/主控");
        assert!(path.matches_prefix("合成器/滤波器"));
        assert!(!path.matches_prefix("合成器/效果器"));
    }

    assert!(matches!(
        SectionPath::parse(""),
        Err(LayoutSpecError::InvalidSectionPath(_))
    ));
    assert!(matches!(
        SectionPath::parse("a/ /b"),
        Err(LayoutSpecError::InvalidSectionPath(_))
    ));
    assert!(matches!(
        SectionPath::parse("a/b/c/d/e"),
        Err(LayoutSpecError::InvalidSectionPath(_))
    ));
}

#[test]
fn test_slot_assign_swap_lock_and_clear() -> Result<(), LayoutSpecError> {
    let mut layout = build_demo_layout()?;
    let mut locked_slot = make_slot(2, Some(13), "波形模式");
    locked_slot.is_locked = true;
    layout.assign_slot(1, locked_slot)?;

    let clear_locked = layout.clear_slot(1, 2);
    assert!(matches!(
        clear_locked,
        Err(LayoutSpecError::SlotLocked {
            page_id: 1,
            slot_index: 2
        })
    ));

    let readonly_assign = layout.assign_slot(1, make_slot(3, Some(99), "只读表头"));
    assert!(matches!(
        readonly_assign,
        Err(LayoutSpecError::ParamReadOnly(99))
    ));

    layout.swap_slots(1, 0, 1)?;
    let hits = layout.find_pages_for_param(10);
    assert_eq!(hits, vec![(1, 1)]);
    layout.clear_slot(1, 1)?;
    assert!(layout.find_pages_for_param(10).is_empty());
    Ok(())
}

#[test]
fn test_macro_binding_curves_and_stepped_conversion() -> Result<(), LayoutSpecError> {
    let mut layout = build_demo_layout()?;
    layout.add_macro(MacroKnob {
        macro_id: 1,
        name: "宏旋钮 1".to_string(),
        value_normalized: 0.75,
        bindings: vec![
            MacroBinding {
                param_id: 11,
                page_id: Some(1),
                slot_index: Some(1),
                min_normalized: 0.0,
                max_normalized: 1.0,
                curve_mode: MacroCurveMode::Direct,
                weight: 1.0,
                enabled: true,
            },
            MacroBinding {
                param_id: 12,
                page_id: Some(2),
                slot_index: Some(0),
                min_normalized: 0.0,
                max_normalized: 1.0,
                curve_mode: MacroCurveMode::Inverted,
                weight: 1.0,
                enabled: true,
            },
            MacroBinding {
                param_id: 13,
                page_id: None,
                slot_index: None,
                min_normalized: 0.0,
                max_normalized: 1.0,
                curve_mode: MacroCurveMode::CenteredSplit,
                weight: 1.0,
                enabled: true,
            },
        ],
    })?;

    let evaluated = layout.evaluate_macro(1)?;
    assert_eq!(evaluated.len(), 3);
    assert!((evaluated[0].normalized - 0.75).abs() < 1e-9);
    assert!((evaluated[1].normalized - 0.25).abs() < 1e-9);
    assert!((evaluated[2].plain_value - 2.0).abs() < 1e-9);

    let clamped = layout.set_macro_value(1, 1.5)?;
    assert!(clamped[0].clamped);
    assert!((clamped[0].normalized - 1.0).abs() < 1e-9);

    let dup = layout.bind_macro(
        1,
        MacroBinding {
            param_id: 11,
            page_id: None,
            slot_index: None,
            min_normalized: 0.0,
            max_normalized: 1.0,
            curve_mode: MacroCurveMode::Direct,
            weight: 1.0,
            enabled: true,
        },
    );
    assert!(matches!(
        dup,
        Err(LayoutSpecError::DuplicateMacroBinding {
            macro_id: 1,
            param_id: 11
        })
    ));

    layout.unbind_macro_param(1, 12)?;
    assert_eq!(layout.evaluate_macro(1)?.len(), 2);
    Ok(())
}

#[test]
fn test_hardware_profile_bank_resolution_and_navigation() -> Result<(), LayoutSpecError> {
    let mut layout = build_demo_layout()?;
    let profile = HardwareProfile {
        profile_id: "hw-4enc".to_string(),
        device_name: "四旋钮便携控制器".to_string(),
        encoder_count: 4,
        supports_bipolar_led: true,
        supports_motorized_feedback: false,
        page_order: vec![2],
    };
    let applied_order = layout.apply_hardware_profile(profile)?;
    assert_eq!(applied_order, vec![2, 1]);
    assert_eq!(layout.next_page(2)?, 1);
    assert_eq!(layout.next_page(1)?, 2);
    assert_eq!(layout.prev_page(2)?, 1);

    let bank = layout.resolve_page_for_encoder_bank(1, 4, 0)?;
    assert_eq!(bank.len(), 4);
    assert!(bank[0].is_some());
    assert!(bank[1].is_some());
    assert!(bank[2].is_none());

    assert!(matches!(
        layout.resolve_page_for_encoder_bank(1, 0, 0),
        Err(LayoutSpecError::InvalidEncoderCount(0))
    ));
    assert!(matches!(
        layout.resolve_page_for_encoder_bank(1, 4, 8),
        Err(LayoutSpecError::InvalidBankOffset(8))
    ));
    Ok(())
}

#[test]
fn test_layout_report_section_query_and_snapshot_restore() -> Result<(), LayoutSpecError> {
    let mut layout = build_demo_layout()?;
    let report = layout.build_layout_report();
    assert_eq!(report.page_count, 2);
    assert_eq!(report.mapped_slot_count, 3);
    assert_eq!(report.empty_slot_count, 13);
    assert_eq!(report.unmapped_automatable_params, vec![13]);
    assert_eq!(layout.pages_by_section("合成器/滤波器").len(), 1);

    let snap = layout.snapshot_state();
    layout.remove_page(2)?;
    assert_eq!(layout.page_order(), &[1]);
    layout.restore_state(&snap)?;
    assert_eq!(layout.page_order(), &[1, 2]);

    let mut wrong_plugin = snap.clone();
    wrong_plugin.plugin_id = "com.other.plugin".to_string();
    assert!(matches!(
        layout.restore_state(&wrong_plugin),
        Err(LayoutSpecError::SnapshotPluginMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_chinese_error_display_messages() {
    let err = LayoutSpecError::SlotOutOfBounds(9);
    assert!(err.to_string().contains("槽位索引越界"));
    let err2 = LayoutSpecError::PageNotFound(42);
    assert!(err2.to_string().contains("未找到分页"));
}
