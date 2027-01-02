use std::collections::BTreeSet;

use super::{
    ClapRemoteControlsError, ClapRemoteControlsPage, ClapRemotePageRegistry, ClapRemotePageScope,
    ClapRemoteSlot,
};

#[test]
fn creates_valid_page_and_empty_slots() {
    let page = ClapRemoteControlsPage::new(
        10,
        "Oscillator / Main",
        "波形主控",
        ClapRemotePageScope::PluginGlobal,
    );
    assert!(page.is_ok());
    if let Ok(p) = page {
        assert_eq!(p.page_id, 10);
        assert_eq!(p.section_name, "Oscillator/Main");
        assert_eq!(p.page_name, "波形主控");
        assert_eq!(p.slots.len(), 8);
        assert_eq!(p.assigned_count(), 0);
        assert_eq!(p.empty_count(), 8);
        assert_eq!(p.section_segments(), vec!["Oscillator", "Main"]);
    }
}

#[test]
fn rejects_invalid_page_name_and_section_path() {
    let empty_name =
        ClapRemoteControlsPage::new(1, "Filter", "   ", ClapRemotePageScope::PluginGlobal);
    assert_eq!(empty_name, Err(ClapRemoteControlsError::EmptyPageName));

    let leading_slash =
        ClapRemoteControlsPage::new(2, "/Filter", "滤波", ClapRemotePageScope::PluginGlobal);
    assert!(matches!(
        leading_slash,
        Err(ClapRemoteControlsError::InvalidSectionPath(_))
    ));

    let empty_segment_path = ["Synth", "", "Filter"].join("/");
    let double_slash = ClapRemoteControlsPage::new(
        3,
        empty_segment_path,
        "滤波",
        ClapRemotePageScope::PluginGlobal,
    );
    assert!(matches!(
        double_slash,
        Err(ClapRemoteControlsError::InvalidSectionPath(_))
    ));

    let too_deep =
        ClapRemoteControlsPage::new(4, "A/B/C/D/E", "过深", ClapRemotePageScope::PluginGlobal);
    assert_eq!(
        too_deep,
        Err(ClapRemoteControlsError::SectionDepthExceeded { max: 4, actual: 5 })
    );

    let bad_slot = ClapRemoteSlot::empty(8);
    assert_eq!(bad_slot, Err(ClapRemoteControlsError::InvalidSlotIndex(8)));
}

#[test]
fn registers_assigns_swaps_and_clears_slots() {
    let mut reg = ClapRemotePageRegistry::new();
    let page = match ClapRemoteControlsPage::new(
        1,
        "Filter/Ladder",
        "梯形滤波",
        ClapRemotePageScope::PluginGlobal,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(reg.register_page(page.clone()), Ok(()));
    assert_eq!(
        reg.register_page(page),
        Err(ClapRemoteControlsError::DuplicatePageId(1))
    );

    assert_eq!(
        reg.assign_slot(1, 0, 100, Some("截止".to_string()), false),
        Ok(())
    );
    assert_eq!(
        reg.assign_slot(1, 1, 101, Some("共振".to_string()), true),
        Ok(())
    );
    assert_eq!(
        reg.assign_slot(1, 2, 100, None, false),
        Err(ClapRemoteControlsError::DuplicateParamInPage {
            page_id: 1,
            param_id: 100,
        })
    );

    assert_eq!(reg.slot_param_id(1, 0), Ok(100));
    assert_eq!(reg.swap_slots(1, 0, 1), Ok(()));
    assert_eq!(reg.slot_param_id(1, 0), Ok(101));
    assert_eq!(reg.slot_param_id(1, 1), Ok(100));

    assert_eq!(reg.find_pages_for_param(100), BTreeSet::from([1]));
    assert_eq!(reg.clear_slot(1, 1), Ok(Some(100)));
    assert!(reg.find_pages_for_param(100).is_empty());
    assert_eq!(
        reg.slot_param_id(1, 1),
        Err(ClapRemoteControlsError::ParamNotAssigned {
            page_id: 1,
            slot_index: 1,
        })
    );
}

#[test]
fn validates_navigation_order_hardware_bank_and_binding_report() {
    let mut reg = ClapRemotePageRegistry::new();
    let global_page = match ClapRemoteControlsPage::new(
        20,
        "Output",
        "总输出",
        ClapRemotePageScope::PluginGlobal,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    let preset_page = match ClapRemoteControlsPage::new(
        10,
        "Macro",
        "预设宏",
        ClapRemotePageScope::CurrentPreset,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };

    assert_eq!(reg.register_page(global_page), Ok(()));
    assert_eq!(reg.register_page(preset_page), Ok(()));
    assert_eq!(reg.assign_slot(20, 0, 500, None, false), Ok(()));
    assert_eq!(reg.assign_slot(10, 0, 600, None, true), Ok(()));
    assert_eq!(reg.assign_slot(10, 1, 999, None, false), Ok(()));

    assert_eq!(reg.build_navigation_order(true), vec![10, 20]);
    assert_eq!(reg.build_navigation_order(false), vec![20, 10]);

    let bank = reg.hardware_bank_view(0, true);
    assert!(bank.is_ok());
    if let Ok(view) = bank {
        assert_eq!(view.page_id, 10);
        assert_eq!(view.encoder_slots.len(), 8);
    }

    assert_eq!(
        reg.hardware_bank_view(2, true),
        Err(ClapRemoteControlsError::HardwareBankOutOfRange {
            page_index: 2,
            total_pages: 2,
        })
    );

    let known = BTreeSet::from([500, 600, 700]);
    let report = reg.validate_binding(&known);
    assert!(!report.is_clean());
    assert_eq!(report.total_pages, 2);
    assert_eq!(report.total_assigned_slots, 3);
    assert_eq!(report.total_empty_slots, 13);
    assert_eq!(report.orphan_bindings.get(&10), Some(&vec![999]));
    assert_eq!(report.unmapped_params, BTreeSet::from([700]));

    let summaries = reg.export_section_summaries();
    assert_eq!(summaries.len(), 2);
    assert_eq!(summaries[0].section_name, "Macro");
    assert_eq!(summaries[0].assigned_slots, 2);
    assert_eq!(summaries[1].section_name, "Output");
    assert_eq!(summaries[1].assigned_slots, 1);
}

#[test]
fn removes_page_and_cleans_reverse_index() {
    let mut reg = ClapRemotePageRegistry::new();
    let page =
        match ClapRemoteControlsPage::new(5, "Mod", "调制", ClapRemotePageScope::PluginGlobal) {
            Ok(p) => p,
            Err(_) => return,
        };
    assert_eq!(reg.register_page(page), Ok(()));
    assert_eq!(reg.assign_slot(5, 3, 42, None, true), Ok(()));
    assert_eq!(reg.find_pages_for_param(42), BTreeSet::from([5]));

    assert!(reg.remove_page(5).is_ok());
    assert!(reg.find_pages_for_param(42).is_empty());
    assert_eq!(reg.page_count(), 0);
    assert_eq!(
        reg.remove_page(5),
        Err(ClapRemoteControlsError::PageNotFound(5))
    );
}
