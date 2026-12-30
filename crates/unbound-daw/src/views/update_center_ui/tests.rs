use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::update_center_ui::UPDATE_CENTER_MAX_PRIMITIVES;
use crate::views::update_center_ui::copy::{
    COPY_BADGE_UNVERIFIED, COPY_BADGE_VERIFIED, COPY_BTN_APPLY_DISABLED, COPY_BTN_APPLY_UPDATE,
    COPY_CHANNEL_LTS, COPY_CHANNEL_PREVIEW, COPY_CONFIRM_TITLE, COPY_LABEL_VERIFY_BLOCKED,
    COPY_STATE_ROLLED_BACK, UI_COPY_CATALOG,
};
use crate::views::update_center_ui::layout::{
    build_update_center_metrics, render_update_center_drawer,
};
use crate::views::update_center_ui::view_model::{
    MAX_ROLLBACK_SLOTS, ReleaseChannelOption, RollbackSlotItem, UpdateCenterAction,
    UpdateCenterViewModel,
};

fn sample_slot(slot_index: usize, version: &str, can_rollback: bool) -> RollbackSlotItem {
    RollbackSlotItem {
        slot_index,
        version: version.to_string(),
        channel_label: "稳定版".to_string(),
        installed_date: "2026-12-20".to_string(),
        verified: true,
        can_rollback,
    }
}

fn sample_vm() -> UpdateCenterViewModel {
    UpdateCenterViewModel {
        current_version: "1.4.2".to_string(),
        target_version: Some("1.5.0".to_string()),
        channel_label: "稳定版".to_string(),
        state_label: "下载中".to_string(),
        download_progress_permille: 500,
        delta_saving_percent: 92,
        signature_verified: true,
        changelog_items: vec![
            "优化多轨渲染缓存调度".to_string(),
            "新增 Ed25519 发布包验签".to_string(),
            "支持三槽位原子回滚".to_string(),
        ],
        rollback_slots: vec![
            sample_slot(0, "1.4.1", true),
            sample_slot(1, "1.4.0", true),
            sample_slot(2, "1.3.9", false),
        ],
        confirm_rollback_slot: None,
    }
}

fn collect_texts(cmds: &[Draw2dCommand]) -> Vec<String> {
    cmds.iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn all_four_themes_render_within_primitive_budget() {
    let vm = sample_vm();
    for theme_id in DawThemeId::ALL {
        let cmds = render_update_center_drawer(&vm, theme_id, 1280.0, 800.0);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= UPDATE_CENTER_MAX_PRIMITIVES);
    }
}

#[test]
fn progress_boundaries_zero_half_full_and_overflow_clamp() {
    let mut vm = sample_vm();

    vm.download_progress_permille = 0;
    let c0 = render_update_center_drawer(&vm, DawThemeId::Dark, 1024.0, 720.0);
    assert!(collect_texts(&c0).iter().any(|t| t.contains("0%")));

    vm.download_progress_permille = 500;
    let c50 = render_update_center_drawer(&vm, DawThemeId::Dark, 1024.0, 720.0);
    assert!(collect_texts(&c50).iter().any(|t| t.contains("50%")));
    assert!(c50.len() > c0.len());

    vm.download_progress_permille = 1000;
    let c100 = render_update_center_drawer(&vm, DawThemeId::Dark, 1024.0, 720.0);
    assert!(collect_texts(&c100).iter().any(|t| t.contains("100%")));

    vm.download_progress_permille = 1500;
    assert_eq!(vm.clamped_progress_permille(), 1000);
    let c_clamp = render_update_center_drawer(&vm, DawThemeId::Dark, 1024.0, 720.0);
    assert!(collect_texts(&c_clamp).iter().any(|t| t.contains("100%")));
}

#[test]
fn unverified_signature_disables_apply_button_and_shows_warning() {
    let mut vm = sample_vm();
    vm.signature_verified = false;
    assert!(!vm.can_apply_update());
    assert!(!vm.apply_action(UpdateCenterAction::ApplyUpdate));

    let cmds = render_update_center_drawer(&vm, DawThemeId::Dark, 1280.0, 800.0);
    let texts = collect_texts(&cmds);
    assert!(texts.iter().any(|t| t == COPY_BADGE_UNVERIFIED));
    assert!(texts.iter().any(|t| t == COPY_BTN_APPLY_DISABLED));
    assert!(texts.iter().any(|t| t == COPY_LABEL_VERIFY_BLOCKED));
}

#[test]
fn verified_signature_with_target_enables_apply_button() {
    let vm = sample_vm();
    assert!(vm.can_apply_update());

    let cmds = render_update_center_drawer(&vm, DawThemeId::Light, 1280.0, 800.0);
    let texts = collect_texts(&cmds);
    assert!(texts.iter().any(|t| t == COPY_BADGE_VERIFIED));
    assert!(texts.iter().any(|t| t == COPY_BTN_APPLY_UPDATE));
}

#[test]
fn missing_target_version_disables_apply_even_when_verified() {
    let mut vm = sample_vm();
    vm.target_version = None;
    vm.signature_verified = true;
    assert!(!vm.can_apply_update());

    let cmds = render_update_center_drawer(&vm, DawThemeId::WarmAnalog, 1280.0, 800.0);
    let texts = collect_texts(&cmds);
    assert!(texts.iter().any(|t| t == COPY_BTN_APPLY_DISABLED));
}

#[test]
fn narrow_viewport_sections_do_not_overlap() {
    let m = build_update_center_metrics(360.0, 640.0);
    assert!(m.compact);
    assert!(!m.header.intersects(m.channel_bar));
    assert!(!m.channel_bar.intersects(m.status_card));
    assert!(!m.status_card.intersects(m.changelog_card));
    assert!(!m.changelog_card.intersects(m.rollback_card));

    let vm = sample_vm();
    let cmds = render_update_center_drawer(&vm, DawThemeId::HighContrast, 360.0, 640.0);
    assert!(cmds.len() <= UPDATE_CENTER_MAX_PRIMITIVES);
}

#[test]
fn wide_viewport_sections_do_not_overlap() {
    let m = build_update_center_metrics(1440.0, 900.0);
    assert!(!m.compact);
    assert!(!m.header.intersects(m.channel_bar));
    assert!(!m.channel_bar.intersects(m.status_card));
    assert!(!m.status_card.intersects(m.changelog_card));
    assert!(!m.changelog_card.intersects(m.rollback_card));
}

#[test]
fn rollback_slots_are_capped_to_max_three() {
    let mut vm = sample_vm();
    vm.rollback_slots.push(sample_slot(3, "1.3.8", true));
    vm.rollback_slots.push(sample_slot(4, "1.3.7", true));
    assert_eq!(vm.visible_rollback_slots().len(), MAX_ROLLBACK_SLOTS);
    assert!(!vm.apply_action(UpdateCenterAction::RequestRollback(3)));
}

#[test]
fn confirm_rollback_drawer_renders_warning_and_stays_in_budget() {
    let mut vm = sample_vm();
    let base_cmds = render_update_center_drawer(&vm, DawThemeId::Dark, 1280.0, 800.0);
    assert!(vm.apply_action(UpdateCenterAction::RequestRollback(1)));

    let modal_cmds = render_update_center_drawer(&vm, DawThemeId::Dark, 1280.0, 800.0);
    assert!(modal_cmds.len() > base_cmds.len());
    assert!(modal_cmds.len() <= UPDATE_CENTER_MAX_PRIMITIVES);
    assert!(
        collect_texts(&modal_cmds)
            .iter()
            .any(|t| t == COPY_CONFIRM_TITLE)
    );
}

#[test]
fn confirm_and_cancel_rollback_actions_transition_state_cleanly() {
    let mut vm = sample_vm();
    assert!(!vm.apply_action(UpdateCenterAction::RequestRollback(2)));
    assert!(vm.apply_action(UpdateCenterAction::RequestRollback(0)));
    assert!(vm.apply_action(UpdateCenterAction::CancelRollback));
    assert_eq!(vm.confirm_rollback_slot, None);

    assert!(vm.apply_action(UpdateCenterAction::RequestRollback(1)));
    assert!(vm.apply_action(UpdateCenterAction::ConfirmRollback(1)));
    assert_eq!(vm.current_version, "1.4.0");
    assert_eq!(vm.state_label, COPY_STATE_ROLLED_BACK);
    assert_eq!(vm.confirm_rollback_slot, None);
    assert_eq!(vm.target_version, None);
    assert_eq!(vm.download_progress_permille, 0);
}

#[test]
fn invalid_confirm_rollback_slot_is_safely_ignored() {
    let mut vm = sample_vm();
    vm.confirm_rollback_slot = Some(99);
    assert!(vm.pending_rollback_item().is_none());
    let cmds = render_update_center_drawer(&vm, DawThemeId::Dark, 1280.0, 800.0);
    assert!(!collect_texts(&cmds).iter().any(|t| t == COPY_CONFIRM_TITLE));
}

#[test]
fn channel_switch_updates_active_label() {
    let mut vm = sample_vm();
    assert!(vm.apply_action(UpdateCenterAction::SelectChannel(
        ReleaseChannelOption::Preview
    )));
    assert_eq!(vm.channel_label, COPY_CHANNEL_PREVIEW);
    assert!(vm.is_channel_active(ReleaseChannelOption::Preview));

    assert!(vm.apply_action(UpdateCenterAction::SelectChannel(
        ReleaseChannelOption::LongTermSupport
    )));
    assert_eq!(vm.channel_label, COPY_CHANNEL_LTS);
    assert!(vm.is_channel_active(ReleaseChannelOption::LongTermSupport));
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn source_files_respect_zero_rgba_literal_redline() {
    let forbidden_rgba = concat!("Draw2dColor", "::", "Rgba");
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("view_model.rs"),
        include_str!("layout.rs"),
    ];
    let forbidden_unsafe = concat!("un", "safe ");
    let forbidden_extern = concat!("ex", "tern ");
    let forbidden_hashmap = concat!("Hash", "Map");
    let forbidden_hashset = concat!("Hash", "Set");
    for src in sources {
        assert!(!src.contains(forbidden_rgba));
        assert!(!src.contains(forbidden_unsafe));
        assert!(!src.contains(forbidden_extern));
        assert!(!src.contains(forbidden_hashmap));
        assert!(!src.contains(forbidden_hashset));
    }
}
