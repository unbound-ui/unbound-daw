use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_daw::views::hot_backup_recovery_ui::copy::{
    COPY_STATUS_CONFIRM_CANCELLED, COPY_STATUS_CONFIRM_DISCARD, COPY_STATUS_CONFIRM_RESTORE,
    COPY_STATUS_CONFIRM_SAVE_COPY, COPY_STATUS_CORRUPTED_BLOCKED, COPY_STATUS_KEPT_ORIGINAL_OK,
    COPY_STATUS_READY, COPY_STATUS_RESTORE_FAILED, COPY_STATUS_RESTORED_OK, COPY_STATUS_RESTORING,
    COPY_STATUS_SAVED_COPY_OK, COPY_STATUS_SLOT_SELECTED, COPY_STATUS_WIZARD_CANCELLED,
    format_payload_size_zh, format_restore_eta_zh, integrity_badge_copy, modal_copy_for_operation,
    phase_badge_copy,
};
use unbound_daw::views::hot_backup_recovery_ui::{
    CERT_W4_RESERVED_MAX_PRIMITIVES, CERT_W4_W5_COMBINED_MAX_PRIMITIVES, FOCUS_RING_SLOTS,
    HOT_BACKUP_RECOVERY_MAX_PRIMITIVES, HotBackupRecoveryAction, HotBackupRecoveryColors,
    HotBackupRecoveryLayoutMetrics, HotBackupRecoveryView, HotBackupRecoveryWizardState,
    HotBackupSlotIntegrity, HotBackupSlotItemVm, KEY_HOT_BACKUP_RECOVERY_CANVAS,
    KEY_HOT_BACKUP_RECOVERY_ROOT, MAX_HOT_BACKUP_SLOTS, PendingRecoveryOperation, RecoveryOutcome,
    RecoveryWizardPhase, SlotDiffPreviewVm, UI_COPY_CATALOG, apply_hot_backup_recovery_action,
    build_hot_backup_recovery_commands,
};
use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::preset::StudioThemeId;
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};

fn make_slot(slot_index: u16, integrity: HotBackupSlotIntegrity) -> HotBackupSlotItemVm {
    HotBackupSlotItemVm {
        slot_index,
        generation_seq: 100 + u64::from(slot_index),
        timestamp_unix_ms: 1_798_650_000_000 + u64::from(slot_index) * 60_000,
        timestamp_zh: format!("今天 12:{:02}:00", slot_index % 60),
        tx_lsn_start: u64::from(slot_index) * 10,
        tx_lsn_end: u64::from(slot_index) * 10 + 9,
        payload_bytes: 1_048_576 + u64::from(slot_index) * 4096,
        integrity,
        label_zh: format!("测试槽位 {}", slot_index + 1),
        diff: SlotDiffPreviewVm {
            added_tracks: slot_index % 3,
            modified_tracks: (slot_index % 5) + 1,
            added_clips: u32::from(slot_index) + 1,
            rescued_operations: u32::from(slot_index) * 2 + 4,
            automation_points_delta: if slot_index % 2 == 0 { 12 } else { -6 },
            estimated_restore_ms: 80 + u32::from(slot_index) * 5,
            last_manual_save_zh: "今天 12:00:00".to_string(),
            original_file_protected: true,
        },
    }
}

#[test]
fn default_state_matches_demo_and_canvas_keys_are_distinct() {
    let default_state = HotBackupRecoveryWizardState::default();
    let demo_state = HotBackupRecoveryWizardState::demo();
    assert_eq!(default_state, demo_state);
    assert_eq!(default_state.status_message, COPY_STATUS_READY);
    assert_eq!(default_state.theme_id, DawThemeId::Dark);
    assert!(default_state.unclean_shutdown_detected);
    assert!(default_state.discarded_corrupt_tail_bytes > 0);
    assert_ne!(KEY_HOT_BACKUP_RECOVERY_ROOT, 0);
    assert_ne!(KEY_HOT_BACKUP_RECOVERY_CANVAS, 0);
    assert_ne!(KEY_HOT_BACKUP_RECOVERY_ROOT, KEY_HOT_BACKUP_RECOVERY_CANVAS);
}

#[test]
fn all_themes_and_all_phases_respect_primitive_budget() {
    let phases = [
        RecoveryWizardPhase::SelectingSlot,
        RecoveryWizardPhase::PreviewingDiff,
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::AtomicRestoreSelected {
            slot_index: 15,
        }),
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::SaveAsNewCopy {
            slot_index: 15,
        }),
        RecoveryWizardPhase::ConfirmingAction(
            PendingRecoveryOperation::KeepOriginalAndDiscardDraft,
        ),
        RecoveryWizardPhase::Restoring,
        RecoveryWizardPhase::Completed(RecoveryOutcome::RestoredSlot { slot_index: 15 }),
        RecoveryWizardPhase::Completed(RecoveryOutcome::SavedNewCopy { slot_index: 15 }),
        RecoveryWizardPhase::Completed(RecoveryOutcome::KeptOriginalFile),
        RecoveryWizardPhase::Cancelled,
    ];

    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let combined_budget = CERT_W4_RESERVED_MAX_PRIMITIVES + HOT_BACKUP_RECOVERY_MAX_PRIMITIVES;
    assert!(combined_budget <= CERT_W4_W5_COMBINED_MAX_PRIMITIVES);
    assert!(combined_budget <= 2400);

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        for phase in phases {
            let mut state = HotBackupRecoveryWizardState::demo_full_16_slots();
            state.phase = phase;
            state.theme_id = theme_id;
            if matches!(phase, RecoveryWizardPhase::SelectingSlot) {
                state.selected_slot_index = None;
            }
            let mut cmds = Vec::new();
            let stats = HotBackupRecoveryView::render_with_stats(&mut cmds, rect, theme, &state);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.total_primitives <= HOT_BACKUP_RECOVERY_MAX_PRIMITIVES);
            assert!(stats.banner_primitives > 0);
            assert!(stats.timeline_primitives > 0);
            assert!(stats.detail_primitives > 0);
            assert!(stats.footer_primitives > 0);
            if matches!(
                phase,
                RecoveryWizardPhase::ConfirmingAction(_) | RecoveryWizardPhase::Restoring
            ) {
                assert!(stats.modal_primitives > 0);
            } else {
                assert_eq!(stats.modal_primitives, 0);
            }

            let built =
                build_hot_backup_recovery_commands(&state, Vec2::new(1280.0, 800.0), theme_id);
            assert_eq!(built.len(), stats.total_primitives);
        }
    }
}

#[test]
fn theme_bridge_and_contrast_cover_all_theme_ids() {
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = HotBackupRecoveryColors::for_theme(theme_id);
        assert_eq!(colors, HotBackupRecoveryColors::from_tokens(tokens));
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(
            HotBackupRecoveryColors::draw2d(colors.canvas_bg),
            colors.canvas_bg.to_draw2d()
        );
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);
        assert!(contrast_ratio(colors.status_success, colors.overlay_bg) >= 3.0);
        assert!(contrast_ratio(colors.status_warning, colors.overlay_bg) >= 3.0);
        assert!(contrast_ratio(colors.status_error, colors.overlay_bg) >= 3.0);
    }

    assert_eq!(
        HotBackupRecoveryColors::for_studio_theme(StudioThemeId::MidnightStudio).theme_id,
        DawThemeId::Dark
    );
    assert_eq!(
        HotBackupRecoveryColors::for_studio_theme(StudioThemeId::WarmAnalog).theme_id,
        DawThemeId::WarmAnalog
    );
    assert_eq!(
        HotBackupRecoveryColors::for_studio_theme(StudioThemeId::DaylightHighContrast).theme_id,
        DawThemeId::Light
    );
}

#[test]
fn layout_metrics_clamp_safely_and_never_overlap() {
    for (w, h) in [
        (400.0_f32, 300.0_f32),
        (640.0_f32, 480.0_f32),
        (1024.0_f32, 720.0_f32),
        (1280.0_f32, 800.0_f32),
        (1920.0_f32, 1080.0_f32),
    ] {
        let layout = HotBackupRecoveryLayoutMetrics::compute(Rect::new(0.0, 0.0, w, h));
        assert!(layout.banner_rect.size.x >= 600.0);
        assert!(layout.timeline_rect.size.x >= 260.0);
        assert!(layout.detail_rect.size.x >= 280.0);
        assert!(layout.timeline_rect.size.y >= 320.0);
        assert!(layout.detail_rect.size.y >= 320.0);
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
        assert!(layout.confirm_modal_rect.size.x >= 380.0);
        assert!(layout.confirm_modal_rect.size.x <= 560.0);
        assert!(layout.confirm_modal_rect.size.y > 0.0);
    }
}

#[test]
fn visible_slots_cap_at_16_and_filter_all_corrupted_cleanly() {
    let mut state = HotBackupRecoveryWizardState::demo();
    state.slots = (0..(MAX_HOT_BACKUP_SLOTS as u16 + 4))
        .map(|i| make_slot(i, HotBackupSlotIntegrity::VerifiedIntact))
        .collect();
    assert_eq!(state.visible_slots().len(), MAX_HOT_BACKUP_SLOTS);
    assert_eq!(state.restorable_count(), MAX_HOT_BACKUP_SLOTS + 4);
    assert_eq!(state.corrupted_count(), 0);

    let mut all_bad = HotBackupRecoveryWizardState::demo();
    all_bad.slots = vec![
        make_slot(0, HotBackupSlotIntegrity::CorruptedRejected),
        make_slot(1, HotBackupSlotIntegrity::CorruptedRejected),
    ];
    all_bad.selected_slot_index = Some(0);
    assert_eq!(all_bad.latest_healthy_slot(), None);
    assert_eq!(all_bad.restorable_count(), 0);
    assert_eq!(all_bad.corrupted_count(), 2);

    apply_hot_backup_recovery_action(&mut all_bad, HotBackupRecoveryAction::ToggleOnlyRestorable);
    assert!(all_bad.only_restorable);
    assert!(all_bad.visible_slots().is_empty());
    assert_eq!(all_bad.selected_slot_index, None);
    assert_eq!(all_bad.phase, RecoveryWizardPhase::SelectingSlot);

    apply_hot_backup_recovery_action(&mut all_bad, HotBackupRecoveryAction::SelectPrevSlot);
    apply_hot_backup_recovery_action(&mut all_bad, HotBackupRecoveryAction::SelectNextSlot);
    assert_eq!(all_bad.selected_slot_index, None);

    let cmds =
        build_hot_backup_recovery_commands(&all_bad, Vec2::new(640.0, 480.0), DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= HOT_BACKUP_RECOVERY_MAX_PRIMITIVES);
}

#[test]
fn toggle_filter_switches_from_corrupted_to_first_healthy_slot() {
    let mut state = HotBackupRecoveryWizardState::demo();
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByIndex(12));
    assert_eq!(state.selected_slot_index, Some(12));
    assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ToggleOnlyRestorable);
    assert!(state.only_restorable);
    assert_eq!(state.selected_slot_index, Some(15));
    assert_eq!(state.status_message, COPY_STATUS_SLOT_SELECTED);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
}

#[test]
fn state_machine_guards_during_restoring_and_invalid_transitions() {
    let mut state = HotBackupRecoveryWizardState::demo();

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CancelConfirmation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FailActiveOperation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByIndex(999));
    assert_eq!(state.selected_slot_index, Some(15));
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByListPos(99));
    assert_eq!(state.selected_slot_index, Some(15));

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    assert_eq!(state.status_message, COPY_STATUS_CONFIRM_RESTORE);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);
    assert_eq!(state.status_message, COPY_STATUS_RESTORING);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
    );
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::DismissWizard);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByIndex(14));
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);
    assert_eq!(state.selected_slot_index, Some(14));
    assert_eq!(
        state.in_flight_operation,
        Some(PendingRecoveryOperation::AtomicRestoreSelected { slot_index: 15 })
    );

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FailActiveOperation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.in_flight_operation, None);
    assert_eq!(state.status_message, COPY_STATUS_RESTORE_FAILED);
}

#[test]
fn full_recovery_outcomes_and_cancel_fallback_to_selecting_slot() {
    let mut state = HotBackupRecoveryWizardState::demo();
    state.selected_slot_index = None;
    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
    );
    assert_eq!(state.status_message, COPY_STATUS_CONFIRM_DISCARD);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CancelConfirmation);
    assert_eq!(state.phase, RecoveryWizardPhase::SelectingSlot);
    assert_eq!(state.status_message, COPY_STATUS_CONFIRM_CANCELLED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByIndex(13));
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    assert_eq!(state.status_message, COPY_STATUS_CONFIRM_SAVE_COPY);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.last_outcome,
        Some(RecoveryOutcome::SavedNewCopy { slot_index: 13 })
    );
    assert_eq!(state.status_message, COPY_STATUS_SAVED_COPY_OK);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.last_outcome,
        Some(RecoveryOutcome::RestoredSlot { slot_index: 13 })
    );
    assert_eq!(state.status_message, COPY_STATUS_RESTORED_OK);

    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
    );
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(state.last_outcome, Some(RecoveryOutcome::KeptOriginalFile));
    assert_eq!(state.status_message, COPY_STATUS_KEPT_ORIGINAL_OK);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::DismissWizard);
    assert_eq!(state.phase, RecoveryWizardPhase::Cancelled);
    assert_eq!(state.status_message, COPY_STATUS_WIZARD_CANCELLED);
}

#[test]
fn focus_ring_wraps_and_activates_every_slot_and_theme_switches() {
    let mut state = HotBackupRecoveryWizardState::demo();
    assert_eq!(state.focus_index, 0);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FocusPrev);
    assert_eq!(state.focus_index, FOCUS_RING_SLOTS - 1);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert!(state.only_restorable);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FocusNext);
    assert_eq!(state.focus_index, 0);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert_eq!(state.selected_slot_index, Some(14));

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FocusNext);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert!(matches!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::AtomicRestoreSelected {
            slot_index: 14
        })
    ));
    state.focus_index = 4;
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);

    state.focus_index = 2;
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert!(matches!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::SaveAsNewCopy {
            slot_index: 14
        })
    ));
    state.focus_index = 1;
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ActivateFocused);
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);

    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::SetTheme(DawThemeId::HighContrast),
    );
    assert_eq!(state.theme_id, DawThemeId::HighContrast);
}

#[test]
fn clean_shutdown_render_and_copy_helpers_work_end_to_end() {
    let mut state = HotBackupRecoveryWizardState::demo();
    state.unclean_shutdown_detected = false;
    state.discarded_corrupt_tail_bytes = 0;
    let cmds =
        build_hot_backup_recovery_commands(&state, Vec2::new(1024.0, 720.0), DawThemeId::Light);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= HOT_BACKUP_RECOVERY_MAX_PRIMITIVES);

    assert!(HotBackupSlotIntegrity::VerifiedIntact.is_restorable());
    assert!(HotBackupSlotIntegrity::TailTruncatedRecovered.is_restorable());
    assert!(!HotBackupSlotIntegrity::CorruptedRejected.is_restorable());

    for integrity in [
        HotBackupSlotIntegrity::VerifiedIntact,
        HotBackupSlotIntegrity::TailTruncatedRecovered,
        HotBackupSlotIntegrity::CorruptedRejected,
    ] {
        assert!(!integrity_badge_copy(integrity).is_empty());
    }

    for phase in [
        RecoveryWizardPhase::SelectingSlot,
        RecoveryWizardPhase::PreviewingDiff,
        RecoveryWizardPhase::ConfirmingAction(
            PendingRecoveryOperation::KeepOriginalAndDiscardDraft,
        ),
        RecoveryWizardPhase::Restoring,
        RecoveryWizardPhase::Completed(RecoveryOutcome::KeptOriginalFile),
        RecoveryWizardPhase::Cancelled,
    ] {
        assert!(!phase_badge_copy(phase).is_empty());
    }

    for op in [
        PendingRecoveryOperation::AtomicRestoreSelected { slot_index: 1 },
        PendingRecoveryOperation::SaveAsNewCopy { slot_index: 2 },
        PendingRecoveryOperation::KeepOriginalAndDiscardDraft,
    ] {
        let (title, desc) = modal_copy_for_operation(op);
        assert!(!title.is_empty());
        assert!(!desc.is_empty());
    }

    assert_eq!(format_payload_size_zh(0), "0 字节");
    assert_eq!(format_payload_size_zh(2048), "2 千字节");
    assert_eq!(format_payload_size_zh(1_572_864), "1.5 兆字节");
    assert_eq!(format_restore_eta_zh(250), "约 250 毫秒");
    assert_eq!(format_restore_eta_zh(1500), "约 1.50 秒");

    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());
}

#[test]
fn integration_module_source_hygiene_check() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/hot_backup_recovery_ui");
    let entries = fs::read_dir(&dir).unwrap();
    let mut rs_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        rs_files += 1;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains(concat!("/", "/")), "line comment in {name}");
        assert!(!text.contains(concat!("/", "*")), "block comment in {name}");
        if name != "tests.rs" {
            for banned in [
                concat!("un", "safe"),
                concat!("ext", "ern "),
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                concat!("Draw2dColor::", "Rgba"),
                concat!("Draw2dColor::", "rgba"),
            ] {
                assert!(!text.contains(banned), "banned token in {name}");
            }
        }
    }
    assert!(rs_files >= 8);
}
