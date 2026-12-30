use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_daw::views::hot_backup_recovery_ui::copy::{
    COPY_BADGE_CORRUPTED, COPY_BADGE_TAIL_RECOVERED, COPY_BANNER_CRASH_TITLE,
    COPY_BANNER_HEALTHY_TITLE, COPY_BANNER_TAIL_INTACT, COPY_BANNER_TAIL_TRUNCATED,
    COPY_DIFF_CORRUPTED_NOTICE, COPY_DIFF_EMPTY, COPY_DIFF_PROTECTED_NOTICE,
    COPY_STATUS_CONFIRM_CANCELLED, COPY_STATUS_CORRUPTED_BLOCKED, COPY_STATUS_KEPT_ORIGINAL_OK,
    COPY_STATUS_RESTORE_FAILED, COPY_STATUS_RESTORED_OK, COPY_STATUS_RESTORING,
    COPY_STATUS_SAVED_COPY_OK, COPY_STATUS_SLOT_SELECTED, COPY_STATUS_WIZARD_CANCELLED,
    COPY_TIMELINE_EMPTY, COPY_TIMELINE_FILTER_ALL, COPY_TIMELINE_FILTER_RESTORABLE,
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
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

const ALL_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

fn make_slot(slot_index: u16, integrity: HotBackupSlotIntegrity) -> HotBackupSlotItemVm {
    HotBackupSlotItemVm {
        slot_index,
        generation_seq: 200 + u64::from(slot_index),
        timestamp_unix_ms: 1_798_650_000_000 + u64::from(slot_index) * 60_000,
        timestamp_zh: format!("今天 15:{:02}:00", slot_index % 60),
        tx_lsn_start: 100 + u64::from(slot_index) * 16,
        tx_lsn_end: 115 + u64::from(slot_index) * 16,
        payload_bytes: 1_048_576 + u64::from(slot_index) * 4096,
        integrity,
        label_zh: format!("检查点 {}", slot_index + 1),
        diff: SlotDiffPreviewVm {
            added_tracks: 1,
            modified_tracks: 2,
            added_clips: 3,
            rescued_operations: 8,
            automation_points_delta: 6,
            estimated_restore_ms: 100,
            last_manual_save_zh: "今天 14:55:00".to_string(),
            original_file_protected: true,
        },
    }
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_finite(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for pt in points {
                    assert!(pt.x.is_finite() && pt.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn collect_texts(commands: &[Draw2dCommand]) -> Vec<String> {
    let mut texts = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.clone());
        }
    }
    texts
}

fn has_simplified_chinese(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn forbidden_jargon_terms() -> [&'static str; 20] {
    [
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
        concat!("Draw", "2d"),
        concat!("View", "Builder"),
        concat!("BTree", "Map"),
        concat!("BTree", "Set"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Rg", "ba"),
        "RFC",
        "ADR",
        concat!("Pan", "ic"),
    ]
}

fn assert_clean_zh_copy(text: &str) {
    assert!(!text.trim().is_empty());
    assert!(
        has_simplified_chinese(text),
        "expected Simplified Chinese in: {text}"
    );
    for term in forbidden_jargon_terms() {
        assert!(!text.contains(term), "forbidden jargon `{term}` in: {text}");
    }
}

#[test]
fn timeline_16_slots_cap_overflow_and_empty_state() {
    let mut state = HotBackupRecoveryWizardState::demo_full_16_slots();
    assert_eq!(state.slots.len(), MAX_HOT_BACKUP_SLOTS);
    assert_eq!(state.visible_slots().len(), MAX_HOT_BACKUP_SLOTS);
    assert_eq!(state.restorable_count(), 14);
    assert_eq!(state.corrupted_count(), 2);
    assert_eq!(state.latest_healthy_slot(), Some(15));

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectPrevSlot);
    assert_eq!(state.selected_slot_index, Some(15));

    let cmds = build_hot_backup_recovery_commands(&state, Vec2::new(1280.0, 800.0), DawThemeId::Dark);
    assert_all_commands_finite(&cmds);
    let texts = collect_texts(&cmds);
    assert!(texts.iter().any(|t| t == COPY_TIMELINE_FILTER_ALL));

    for extra in 16u16..24u16 {
        state
            .slots
            .push(make_slot(extra, HotBackupSlotIntegrity::VerifiedIntact));
    }
    assert_eq!(state.visible_slots().len(), MAX_HOT_BACKUP_SLOTS);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ToggleOnlyRestorable);
    assert!(state.only_restorable);
    assert_eq!(state.visible_slots().len(), MAX_HOT_BACKUP_SLOTS);

    let cmds_filtered =
        build_hot_backup_recovery_commands(&state, Vec2::new(1280.0, 800.0), DawThemeId::Dark);
    assert!(
        collect_texts(&cmds_filtered)
            .iter()
            .any(|t| t == COPY_TIMELINE_FILTER_RESTORABLE)
    );

    let mut corrupted_only = HotBackupRecoveryWizardState::demo_full_16_slots();
    for slot in &mut corrupted_only.slots {
        slot.integrity = HotBackupSlotIntegrity::CorruptedRejected;
    }
    assert_eq!(corrupted_only.restorable_count(), 0);
    assert_eq!(corrupted_only.corrupted_count(), MAX_HOT_BACKUP_SLOTS);
    assert_eq!(corrupted_only.latest_healthy_slot(), None);

    apply_hot_backup_recovery_action(
        &mut corrupted_only,
        HotBackupRecoveryAction::ToggleOnlyRestorable,
    );
    assert!(corrupted_only.visible_slots().is_empty());
    assert_eq!(corrupted_only.selected_slot_index, None);
    assert_eq!(corrupted_only.phase, RecoveryWizardPhase::SelectingSlot);

    let empty_cmds = build_hot_backup_recovery_commands(
        &corrupted_only,
        Vec2::new(1280.0, 800.0),
        DawThemeId::Dark,
    );
    let empty_texts = collect_texts(&empty_cmds);
    assert!(empty_texts.iter().any(|t| t == COPY_TIMELINE_EMPTY));
    assert!(empty_texts.iter().any(|t| t == COPY_DIFF_EMPTY));
}

#[test]
fn corrupted_slot_isolation_and_recovery_guardrails() {
    let mut state = HotBackupRecoveryWizardState::demo_full_16_slots();
    let corrupted_indices: Vec<u16> = state
        .slots
        .iter()
        .filter(|s| !s.integrity.is_restorable())
        .map(|s| s.slot_index)
        .collect();
    assert_eq!(corrupted_indices.len(), 2);

    for bad_idx in &corrupted_indices {
        apply_hot_backup_recovery_action(
            &mut state,
            HotBackupRecoveryAction::SelectSlotByIndex(*bad_idx),
        );
        assert_eq!(state.selected_slot_index, Some(*bad_idx));
        assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

        apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
        assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
        assert_eq!(state.in_flight_operation, None);
        assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

        apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
        assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
        assert_eq!(state.in_flight_operation, None);
        assert_eq!(state.status_message, COPY_STATUS_CORRUPTED_BLOCKED);

        let cmds =
            build_hot_backup_recovery_commands(&state, Vec2::new(1280.0, 800.0), DawThemeId::Dark);
        let texts = collect_texts(&cmds);
        assert!(texts.iter().any(|t| t == COPY_BADGE_CORRUPTED));
        assert!(texts.iter().any(|t| t == COPY_DIFF_CORRUPTED_NOTICE));
        assert!(!texts.iter().any(|t| t == COPY_DIFF_PROTECTED_NOTICE));
    }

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
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CancelConfirmation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.status_message, COPY_STATUS_CONFIRM_CANCELLED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ToggleOnlyRestorable);
    assert!(state.only_restorable);
    assert_eq!(state.visible_slots().len(), 14);
    assert_eq!(state.status_message, COPY_STATUS_SLOT_SELECTED);
    assert!(
        state
            .selected_slot()
            .is_some_and(|slot| slot.integrity.is_restorable())
    );

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByIndex(15));
    assert_eq!(
        state.selected_slot().map(|s| s.integrity),
        Some(HotBackupSlotIntegrity::TailTruncatedRecovered)
    );
    let tail_cmds =
        build_hot_backup_recovery_commands(&state, Vec2::new(1280.0, 800.0), DawThemeId::Dark);
    let tail_texts = collect_texts(&tail_cmds);
    assert!(tail_texts.iter().any(|t| t == COPY_BADGE_TAIL_RECOVERED));
    assert!(tail_texts.iter().any(|t| t == COPY_DIFF_PROTECTED_NOTICE));
    assert!(tail_texts.iter().any(|t| t.contains(COPY_BANNER_TAIL_TRUNCATED)));

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    apply_hot_backup_recovery_action(
        &mut state,
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
    );
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::DismissWizard);
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);
    assert_eq!(state.status_message, COPY_STATUS_RESTORING);
}

#[test]
fn recovery_wizard_state_machine_and_focus_ring() {
    let mut state = HotBackupRecoveryWizardState::demo();
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::SelectSlotByListPos(1));
    assert_eq!(state.selected_slot_index, Some(14));

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestAtomicRestore);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::AtomicRestoreSelected {
            slot_index: 14,
        })
    );
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    assert_eq!(state.phase, RecoveryWizardPhase::Restoring);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::Completed(RecoveryOutcome::RestoredSlot { slot_index: 14 })
    );
    assert_eq!(state.status_message, COPY_STATUS_RESTORED_OK);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::FailActiveOperation);
    assert_eq!(state.phase, RecoveryWizardPhase::PreviewingDiff);
    assert_eq!(state.in_flight_operation, None);
    assert_eq!(state.status_message, COPY_STATUS_RESTORE_FAILED);

    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::RequestSaveAsNewCopy);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::ConfirmPendingAction);
    apply_hot_backup_recovery_action(&mut state, HotBackupRecoveryAction::CompleteActiveOperation);
    assert_eq!(
        state.phase,
        RecoveryWizardPhase::Completed(RecoveryOutcome::SavedNewCopy { slot_index: 14 })
    );
    assert_eq!(state.status_message, COPY_STATUS_SAVED_COPY_OK);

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

    let mut focus_state = HotBackupRecoveryWizardState::demo();
    focus_state.focus_index = FOCUS_RING_SLOTS - 1;
    apply_hot_backup_recovery_action(&mut focus_state, HotBackupRecoveryAction::FocusNext);
    assert_eq!(focus_state.focus_index, 0);
    apply_hot_backup_recovery_action(&mut focus_state, HotBackupRecoveryAction::FocusPrev);
    assert_eq!(focus_state.focus_index, FOCUS_RING_SLOTS - 1);

    focus_state.focus_index = 1;
    apply_hot_backup_recovery_action(&mut focus_state, HotBackupRecoveryAction::ActivateFocused);
    assert!(matches!(
        focus_state.phase,
        RecoveryWizardPhase::ConfirmingAction(
            PendingRecoveryOperation::AtomicRestoreSelected { .. }
        )
    ));
    focus_state.focus_index = 4;
    apply_hot_backup_recovery_action(&mut focus_state, HotBackupRecoveryAction::ActivateFocused);
    assert_eq!(focus_state.phase, RecoveryWizardPhase::PreviewingDiff);
}

#[test]
fn four_themes_primitive_budget_palette_and_modal_states() {
    assert_ne!(KEY_HOT_BACKUP_RECOVERY_ROOT, 0);
    assert_ne!(KEY_HOT_BACKUP_RECOVERY_CANVAS, 0);
    assert_ne!(KEY_HOT_BACKUP_RECOVERY_ROOT, KEY_HOT_BACKUP_RECOVERY_CANVAS);

    let combined_budget = CERT_W4_RESERVED_MAX_PRIMITIVES + HOT_BACKUP_RECOVERY_MAX_PRIMITIVES;
    assert!(combined_budget <= CERT_W4_W5_COMBINED_MAX_PRIMITIVES);
    assert!(combined_budget <= 2400);

    let mut canvas_colors = BTreeSet::new();
    let mut panel_colors = BTreeSet::new();

    for theme_id in ALL_THEMES {
        let colors = HotBackupRecoveryColors::for_theme(theme_id);
        canvas_colors.insert(colors.canvas_bg.to_rgba_array());
        panel_colors.insert(colors.panel_bg.to_rgba_array());

        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);
        assert!(contrast_ratio(colors.status_success, colors.overlay_bg) >= 3.0);
        assert!(contrast_ratio(colors.status_warning, colors.overlay_bg) >= 3.0);
        assert!(contrast_ratio(colors.status_error, colors.overlay_bg) >= 3.0);

        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut preview_state = HotBackupRecoveryWizardState::demo_full_16_slots();
        preview_state.theme_id = theme_id;

        let mut confirm_state = preview_state.clone();
        apply_hot_backup_recovery_action(
            &mut confirm_state,
            HotBackupRecoveryAction::RequestAtomicRestore,
        );

        let mut restoring_state = confirm_state.clone();
        apply_hot_backup_recovery_action(
            &mut restoring_state,
            HotBackupRecoveryAction::ConfirmPendingAction,
        );

        for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
            let rect = Rect::new(0.0, 0.0, w, h);
            for (state, expect_modal) in [
                (&preview_state, false),
                (&confirm_state, true),
                (&restoring_state, true),
            ] {
                let mut cmds = Vec::new();
                let stats = HotBackupRecoveryView::render_with_stats(&mut cmds, rect, theme, state);
                assert_eq!(cmds.len(), stats.total_primitives);
                assert_eq!(
                    stats.total_primitives,
                    1 + stats.banner_primitives
                        + stats.timeline_primitives
                        + stats.detail_primitives
                        + stats.footer_primitives
                        + stats.modal_primitives
                );
                assert!(stats.total_primitives <= HOT_BACKUP_RECOVERY_MAX_PRIMITIVES);
                assert_eq!(stats.modal_primitives > 0, expect_modal);
                assert_all_commands_finite(&cmds);

                let expected_fill = theme.surface.canvas.to_draw2d();
                assert!(matches!(
                    cmds.first(),
                    Some(Draw2dCommand::RoundedRect { fill, .. }) if *fill == expected_fill
                ));

                let built = build_hot_backup_recovery_commands(state, Vec2::new(w, h), theme_id);
                assert_eq!(built.len(), stats.total_primitives);
            }
        }
    }

    assert_eq!(canvas_colors.len(), ALL_THEMES.len());
    assert_eq!(panel_colors.len(), ALL_THEMES.len());
}

#[test]
fn viewport_layout_no_overlap_and_clamping() {
    for (w, h) in [
        (1024.0_f32, 720.0_f32),
        (1280.0_f32, 800.0_f32),
        (1920.0_f32, 1080.0_f32),
        (3840.0_f32, 2160.0_f32),
    ] {
        let root = Rect::new(0.0, 0.0, w, h);
        let layout = HotBackupRecoveryLayoutMetrics::compute(root);
        assert!(rect_is_finite(layout.banner_rect));
        assert!(rect_is_finite(layout.timeline_rect));
        assert!(rect_is_finite(layout.detail_rect));
        assert!(rect_is_finite(layout.footer_rect));
        assert!(rect_is_finite(layout.confirm_modal_rect));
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
        assert!(layout.confirm_modal_rect.origin.x >= root.origin.x);
        assert!(layout.confirm_modal_rect.origin.y >= root.origin.y);
        assert!(
            layout.confirm_modal_rect.origin.x + layout.confirm_modal_rect.size.x
                <= root.origin.x + root.size.x
        );
        assert!(
            layout.confirm_modal_rect.origin.y + layout.confirm_modal_rect.size.y
                <= root.origin.y + root.size.y
        );
    }

    let tiny = HotBackupRecoveryLayoutMetrics::compute(Rect::new(0.0, 0.0, 320.0, 240.0));
    assert!(rect_is_finite(tiny.banner_rect));
    assert!(rect_is_finite(tiny.timeline_rect));
    assert!(rect_is_finite(tiny.detail_rect));
    assert!(rect_is_finite(tiny.footer_rect));
    assert!(rect_is_finite(tiny.confirm_modal_rect));
}

#[test]
fn zh_cn_copy_catalog_and_rendered_text_audit() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert_clean_zh_copy(entry);
        assert!(seen.insert(entry), "duplicate copy entry: {entry}");
    }

    for integrity in [
        HotBackupSlotIntegrity::VerifiedIntact,
        HotBackupSlotIntegrity::TailTruncatedRecovered,
        HotBackupSlotIntegrity::CorruptedRejected,
    ] {
        assert_clean_zh_copy(integrity_badge_copy(integrity));
    }

    for phase in [
        RecoveryWizardPhase::SelectingSlot,
        RecoveryWizardPhase::PreviewingDiff,
        RecoveryWizardPhase::ConfirmingAction(PendingRecoveryOperation::AtomicRestoreSelected {
            slot_index: 0,
        }),
        RecoveryWizardPhase::Restoring,
        RecoveryWizardPhase::Completed(RecoveryOutcome::KeptOriginalFile),
        RecoveryWizardPhase::Cancelled,
    ] {
        assert_clean_zh_copy(phase_badge_copy(phase));
    }

    for op in [
        PendingRecoveryOperation::AtomicRestoreSelected { slot_index: 15 },
        PendingRecoveryOperation::SaveAsNewCopy { slot_index: 15 },
        PendingRecoveryOperation::KeepOriginalAndDiscardDraft,
    ] {
        let (title, desc) = modal_copy_for_operation(op);
        assert_clean_zh_copy(title);
        assert_clean_zh_copy(desc);
    }

    assert_eq!(format_payload_size_zh(0), "0 字节");
    assert_eq!(format_payload_size_zh(512), "512 字节");
    assert_eq!(format_payload_size_zh(2048), "2 千字节");
    assert_eq!(format_payload_size_zh(3 * 1024 * 1024), "3.0 兆字节");
    assert_eq!(format_restore_eta_zh(140), "约 140 毫秒");
    assert_eq!(format_restore_eta_zh(1500), "约 1.50 秒");

    let mut clean_state = HotBackupRecoveryWizardState::demo_full_16_slots();
    clean_state.unclean_shutdown_detected = false;
    clean_state.discarded_corrupt_tail_bytes = 0;
    let clean_texts = collect_texts(&build_hot_backup_recovery_commands(
        &clean_state,
        Vec2::new(1280.0, 800.0),
        DawThemeId::Light,
    ));
    assert!(clean_texts.iter().any(|t| t.contains(COPY_BANNER_HEALTHY_TITLE)));
    assert!(clean_texts.iter().any(|t| t.contains(COPY_BANNER_TAIL_INTACT)));
    for text in &clean_texts {
        assert_clean_zh_copy(text);
    }

    let mut crash_state = HotBackupRecoveryWizardState::demo_full_16_slots();
    apply_hot_backup_recovery_action(&mut crash_state, HotBackupRecoveryAction::RequestAtomicRestore);
    let crash_texts = collect_texts(&build_hot_backup_recovery_commands(
        &crash_state,
        Vec2::new(1280.0, 800.0),
        DawThemeId::WarmAnalog,
    ));
    assert!(crash_texts.iter().any(|t| t.contains(COPY_BANNER_CRASH_TITLE)));
    for text in &crash_texts {
        assert_clean_zh_copy(text);
    }
}

#[test]
fn hot_backup_recovery_ui_source_redlines() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/hot_backup_recovery_ui");
    let entries_result = fs::read_dir(&dir);
    assert!(entries_result.is_ok(), "failed to read hot_backup_recovery_ui directory");
    let Ok(entries) = entries_result else {
        return;
    };
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content_result = fs::read_to_string(&path);
        assert!(content_result.is_ok(), "failed to read {name}");
        let Ok(content) = content_result else {
            return;
        };
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                concat!("un", "safe"),
                concat!("ex", "tern "),
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                concat!(".un", "wrap("),
                concat!(".ex", "pect("),
                concat!("pan", "ic!("),
                concat!("Rgba8::", "new"),
                concat!("Draw2dColor::", "Rgba"),
                concat!("Draw2dColor::", "rgba"),
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token `{forbidden}` in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 8);
}
