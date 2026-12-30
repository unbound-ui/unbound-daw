use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};

use crate::views::hot_backup_recovery_ui::copy::{
    COPY_STATUS_CONFIRM_CANCELLED, COPY_STATUS_CORRUPTED_BLOCKED, COPY_STATUS_KEPT_ORIGINAL_OK,
    COPY_STATUS_RESTORE_FAILED, COPY_STATUS_RESTORED_OK, COPY_STATUS_RESTORING,
    COPY_STATUS_SAVED_COPY_OK, COPY_STATUS_WIZARD_CANCELLED, format_payload_size_zh,
    format_restore_eta_zh,
};
use crate::views::hot_backup_recovery_ui::{
    CERT_W4_RESERVED_MAX_PRIMITIVES, CERT_W4_W5_COMBINED_MAX_PRIMITIVES,
    HOT_BACKUP_RECOVERY_MAX_PRIMITIVES, HotBackupRecoveryAction, HotBackupRecoveryColors,
    HotBackupRecoveryLayoutMetrics, HotBackupRecoveryView, HotBackupRecoveryWizardState,
    HotBackupSlotIntegrity, MAX_HOT_BACKUP_SLOTS, PendingRecoveryOperation, RecoveryOutcome,
    RecoveryWizardPhase, UI_COPY_CATALOG, apply_hot_backup_recovery_action,
    build_hot_backup_recovery_commands,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn four_themes_full_16_slots_and_modal_primitive_budget() {
    let mut state = HotBackupRecoveryWizardState::demo_full_16_slots();
    assert_eq!(state.slots.len(), MAX_HOT_BACKUP_SLOTS);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    assert!(matches!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(
            PendingRecoveryOperation::AtomicRestoreSelected { .. }
        )
    ));

    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = HotBackupRecoveryView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives > 0);
        assert!(stats.banner_primitives > 0);
        assert!(stats.timeline_primitives > 0);
        assert!(stats.detail_primitives > 0);
        assert!(stats.modal_primitives > 0);
        assert!(stats.footer_primitives > 0);
        assert!(stats.total_primitives <= HOT_BACKUP_RECOVERY_MAX_PRIMITIVES);

        let combined_budget = CERT_W4_RESERVED_MAX_PRIMITIVES + HOT_BACKUP_RECOVERY_MAX_PRIMITIVES;
        assert!(combined_budget <= CERT_W4_W5_COMBINED_MAX_PRIMITIVES);
        assert!(combined_budget <= 2400);

        let built = build_hot_backup_recovery_commands(&state, Vec2::new(1280.0, 800.0), theme_id);
        assert_eq!(built.len(), stats.total_primitives);
    }
}

#[test]
fn four_themes_contrast_compliance() {
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let colors = HotBackupRecoveryColors::for_theme(theme_id);
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);
        assert!(contrast_ratio(colors.status_success, colors.overlay_bg) >= 3.0);
        assert!(contrast_ratio(colors.status_warning, colors.overlay_bg) >= 3.0);
        assert!(contrast_ratio(colors.status_error, colors.overlay_bg) >= 3.0);
    }
}

#[test]
fn viewport_layout_1280x800_and_1024x720_no_overlap() {
    for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
        let rect = Rect::new(0.0, 0.0, w, h);
        let layout = HotBackupRecoveryLayoutMetrics::compute(rect);
        assert!(layout.banner_rect.size.x > 0.0 && layout.banner_rect.size.y > 0.0);
        assert!(
            layout.timeline_rect.origin.y
                >= layout.banner_rect.origin.y + layout.banner_rect.size.y
        );
        assert!(
            layout.detail_rect.origin.x
                >= layout.timeline_rect.origin.x + layout.timeline_rect.size.x
        );
        assert!(
            layout.footer_rect.origin.y
                >= layout.timeline_rect.origin.y + layout.timeline_rect.size.y
        );
        assert!(
            layout.footer_rect.origin.y >= layout.detail_rect.origin.y + layout.detail_rect.size.y
        );
    }
}

#[test]
fn slot_selection_filtering_and_corrupted_slot_guard() {
    let mut state = HotBackupRecoveryWizardState::demo();
    assert_eq!(state.selected_slot_index, Some(15));
    assert_eq!(state.latest_healthy_slot(), Some(15));
    assert_eq!(state.restorable_count(), 3);
    assert_eq!(state.corrupted_count(), 1);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectNextSlot);
    assert_eq!(state.selected_slot_index, Some(14));
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectPrevSlot);
    assert_eq!(state.selected_slot_index, Some(15));

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByIndex(12));
    assert_eq!(state.selected_slot_index, Some(12));
    assert_eq!(
        state.selected_slot().map(|s| s.integrity),
        Some(HotBackupSlotIntegrity::CorruptedRejected)
    );
    assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ToggleOnlyRestorable);
    assert!(state.only_restorable);
    assert_eq!(state.visible_slots().len(), 3);
    assert_eq!(state.selected_slot_index, Some(15));
}

#[test]
fn wizard_state_machine_select_preview_confirm_restore_and_cancel() {
    let mut state = HotBackupRecoveryWizardState::demo();

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByListPos(1));
    assert_eq!(state.selected_slot_index, Some(14));
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::AtomicRestoreSelected {
            slot_index: 14,
        })
    );

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CancelConfirmation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.status_message, COPY_STATUS_CONFIRM_CANCELLED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);
    assert_eq!(state.status_message, COPY_STATUS_RESTORING);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::Completed(RecoveryOutcome::RestoredSlot { slot_index: 14 })
    );
    assert_eq!(
        state.last_outcome,
        Some(RecoveryOutcome::RestoredSlot { slot_index: 14 })
    );
    assert_eq!(state.status_message, COPY_STATUS_RESTORED_OK);
}

#[test]
fn wizard_state_machine_save_copy_discard_fail_and_dismiss() {
    let mut state = HotBackupRecoveryWizardState::demo();

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FailActiveOperation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.status_message, COPY_STATUS_RESTORE_FAILED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::Completed(RecoveryOutcome::SavedNewCopy { slot_index: 15 })
    );
    assert_eq!(state.status_message, COPY_STATUS_SAVED_COPY_OK);

    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
    );
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(
            PendingRecoveryOperation::KeepOriginalAndDiscardDraft
        )
    );
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::DismissWizard);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);

    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
    );
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::Completed(RecoveryOutcome::KeptOriginalFile)
    );
    assert_eq!(state.status_message, COPY_STATUS_KEPT_ORIGINAL_OK);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::DismissWizard);
    assert_eq!(state.phase, RecoveryWizardPhase::Cancelled);
    assert_eq!(state.status_message, COPY_STATUS_WIZARD_CANCELLED);
}

#[test]
fn keyboard_focus_ring_and_theme_switch() {
    let mut state = HotBackupRecoveryWizardState::demo();
    assert_eq!(state.focus_index, 0);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FocusNext);
    assert_eq!(state.focus_index, 1);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert!(matches!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(
            PendingRecoveryOperation::AtomicRestoreSelected { .. }
        )
    ));

    state.focus_index = 4;
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FocusPrev);
    assert_eq!(state.focus_index, 3);
    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::SetTheme(DawThemeId::WarmAnalog),
    );
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);

    assert_eq!(format_payload_size_zh(512), "512 字节");
    assert_eq!(format_payload_size_zh(4096), "4 千字节");
    assert_eq!(format_payload_size_zh(2 * 1024 * 1024), "2.0 兆字节");
    assert_eq!(format_restore_eta_zh(180), "约 180 毫秒");
    assert_eq!(format_restore_eta_zh(1250), "约 1.25 秒");
}

#[test]
fn ui_copy_catalog_100_percent_zh_and_zero_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "WAL",
        "CRC32C",
        "SHA-256",
        "FNV",
        "LSN",
        "RPO",
        "RTO",
        "JSON",
        "Schema",
        "CERT-W",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        "Rgba",
        "RFC",
        "ADR",
        "Panic",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/hot_backup_recovery_ui");
    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                ".unwrap(",
                ".expect(",
                "panic!(",
                "Rgba8::new",
                concat!("Draw2dColor::", "Rgba"),
                concat!("Draw2dColor::", "rgba"),
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 8);
}
