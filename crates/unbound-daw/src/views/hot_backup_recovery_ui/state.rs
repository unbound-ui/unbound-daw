use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::hot_backup_recovery_ui::copy::{
    COPY_STATUS_CONFIRM_CANCELLED, COPY_STATUS_CONFIRM_DISCARD, COPY_STATUS_CONFIRM_RESTORE,
    COPY_STATUS_CONFIRM_SAVE_COPY, COPY_STATUS_CORRUPTED_BLOCKED, COPY_STATUS_KEPT_ORIGINAL_OK,
    COPY_STATUS_READY, COPY_STATUS_RESTORE_FAILED, COPY_STATUS_RESTORED_OK, COPY_STATUS_RESTORING,
    COPY_STATUS_SAVED_COPY_OK, COPY_STATUS_SLOT_SELECTED, COPY_STATUS_WIZARD_CANCELLED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const HOT_BACKUP_RECOVERY_MAX_PRIMITIVES: usize = 950;
pub const CERT_W4_RESERVED_MAX_PRIMITIVES: usize = 1150;
pub const CERT_W4_W5_COMBINED_MAX_PRIMITIVES: usize = 2100;
pub const MAX_HOT_BACKUP_SLOTS: usize = 16;
pub const FOCUS_RING_SLOTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotBackupSlotIntegrity {
    VerifiedIntact,
    TailTruncatedRecovered,
    CorruptedRejected,
}

impl HotBackupSlotIntegrity {
    #[must_use]
    pub const fn is_restorable(self) -> bool {
        matches!(self, Self::VerifiedIntact | Self::TailTruncatedRecovered)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotDiffPreviewVm {
    pub added_tracks: u16,
    pub modified_tracks: u16,
    pub added_clips: u32,
    pub rescued_operations: u32,
    pub automation_points_delta: i32,
    pub estimated_restore_ms: u32,
    pub last_manual_save_zh: String,
    pub original_file_protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotBackupSlotItemVm {
    pub slot_index: u16,
    pub generation_seq: u64,
    pub timestamp_unix_ms: u64,
    pub timestamp_zh: String,
    pub tx_lsn_start: u64,
    pub tx_lsn_end: u64,
    pub payload_bytes: u64,
    pub integrity: HotBackupSlotIntegrity,
    pub label_zh: String,
    pub diff: SlotDiffPreviewVm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingRecoveryOperation {
    AtomicRestoreSelected { slot_index: u16 },
    SaveAsNewCopy { slot_index: u16 },
    KeepOriginalAndDiscardDraft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryOutcome {
    RestoredSlot { slot_index: u16 },
    SavedNewCopy { slot_index: u16 },
    KeptOriginalFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryWizardPhase {
    SelectingSlot,
    PreviewingDiff,
    ConfirmingAction(PendingRecoveryOperation),
    Restoring,
    Completed(RecoveryOutcome),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotBackupRecoveryWizardState {
    pub theme_id: DawThemeId,
    pub unclean_shutdown_detected: bool,
    pub last_unclean_exit_zh: String,
    pub recovered_tx_count: u32,
    pub discarded_corrupt_tail_bytes: u64,
    pub slots: Vec<HotBackupSlotItemVm>,
    pub selected_slot_index: Option<u16>,
    pub only_restorable: bool,
    pub phase: RecoveryWizardPhase,
    pub in_flight_operation: Option<PendingRecoveryOperation>,
    pub last_outcome: Option<RecoveryOutcome>,
    pub focus_index: usize,
    pub status_message: &'static str,
}

impl Default for HotBackupRecoveryWizardState {
    fn default() -> Self {
        Self::demo()
    }
}

impl HotBackupRecoveryWizardState {
    #[must_use]
    pub fn demo() -> Self {
        let slots = vec![
            HotBackupSlotItemVm {
                slot_index: 15,
                generation_seq: 48,
                timestamp_unix_ms: 1_798_654_920_000,
                timestamp_zh: "今天 14:22:00".to_string(),
                tx_lsn_start: 1089,
                tx_lsn_end: 1124,
                payload_bytes: 3_670_016,
                integrity: HotBackupSlotIntegrity::TailTruncatedRecovered,
                label_zh: "崩溃前最新热备份".to_string(),
                diff: SlotDiffPreviewVm {
                    added_tracks: 2,
                    modified_tracks: 7,
                    added_clips: 11,
                    rescued_operations: 36,
                    automation_points_delta: 48,
                    estimated_restore_ms: 140,
                    last_manual_save_zh: "今天 14:05:12".to_string(),
                    original_file_protected: true,
                },
            },
            HotBackupSlotItemVm {
                slot_index: 14,
                generation_seq: 47,
                timestamp_unix_ms: 1_798_654_620_000,
                timestamp_zh: "今天 14:17:00".to_string(),
                tx_lsn_start: 1041,
                tx_lsn_end: 1088,
                payload_bytes: 3_512_320,
                integrity: HotBackupSlotIntegrity::VerifiedIntact,
                label_zh: "人声总线混音检查点".to_string(),
                diff: SlotDiffPreviewVm {
                    added_tracks: 1,
                    modified_tracks: 5,
                    added_clips: 8,
                    rescued_operations: 24,
                    automation_points_delta: 32,
                    estimated_restore_ms: 115,
                    last_manual_save_zh: "今天 14:05:12".to_string(),
                    original_file_protected: true,
                },
            },
            HotBackupSlotItemVm {
                slot_index: 13,
                generation_seq: 46,
                timestamp_unix_ms: 1_798_654_320_000,
                timestamp_zh: "今天 14:12:00".to_string(),
                tx_lsn_start: 1001,
                tx_lsn_end: 1040,
                payload_bytes: 3_210_240,
                integrity: HotBackupSlotIntegrity::VerifiedIntact,
                label_zh: "鼓组压缩与总线调整".to_string(),
                diff: SlotDiffPreviewVm {
                    added_tracks: 0,
                    modified_tracks: 3,
                    added_clips: 4,
                    rescued_operations: 12,
                    automation_points_delta: 14,
                    estimated_restore_ms: 95,
                    last_manual_save_zh: "今天 14:05:12".to_string(),
                    original_file_protected: true,
                },
            },
            HotBackupSlotItemVm {
                slot_index: 12,
                generation_seq: 45,
                timestamp_unix_ms: 1_798_654_020_000,
                timestamp_zh: "今天 14:07:00".to_string(),
                tx_lsn_start: 980,
                tx_lsn_end: 1000,
                payload_bytes: 2_980_000,
                integrity: HotBackupSlotIntegrity::CorruptedRejected,
                label_zh: "异常断电损坏槽".to_string(),
                diff: SlotDiffPreviewVm {
                    added_tracks: 0,
                    modified_tracks: 0,
                    added_clips: 0,
                    rescued_operations: 0,
                    automation_points_delta: 0,
                    estimated_restore_ms: 0,
                    last_manual_save_zh: "今天 14:05:12".to_string(),
                    original_file_protected: true,
                },
            },
        ];

        Self {
            theme_id: DawThemeId::Dark,
            unclean_shutdown_detected: true,
            last_unclean_exit_zh: "今天 14:22:18".to_string(),
            recovered_tx_count: 36,
            discarded_corrupt_tail_bytes: 1840,
            slots,
            selected_slot_index: Some(15),
            only_restorable: false,
            phase: RecoveryWizardPhase::PreviewingDiff,
            in_flight_operation: None,
            last_outcome: None,
            focus_index: 0,
            status_message: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn demo_full_16_slots() -> Self {
        let mut slots = Vec::with_capacity(MAX_HOT_BACKUP_SLOTS);
        for idx in 0..MAX_HOT_BACKUP_SLOTS {
            let slot_index = (MAX_HOT_BACKUP_SLOTS - 1 - idx) as u16;
            let integrity = match idx {
                0 => HotBackupSlotIntegrity::TailTruncatedRecovered,
                5 | 11 => HotBackupSlotIntegrity::CorruptedRejected,
                _ => HotBackupSlotIntegrity::VerifiedIntact,
            };
            let tx_start = 500 + u64::from(slot_index) * 32;
            let tx_end = tx_start + 31;
            let minute = 59usize.saturating_sub(idx * 3);
            slots.push(HotBackupSlotItemVm {
                slot_index,
                generation_seq: 100 + u64::from(slot_index),
                timestamp_unix_ms: 1_798_650_000_000 + u64::from(slot_index) * 180_000,
                timestamp_zh: format!("今天 13:{minute:02}:00"),
                tx_lsn_start: tx_start,
                tx_lsn_end: tx_end,
                payload_bytes: 2_097_152 + u64::from(slot_index) * 98_304,
                integrity,
                label_zh: format!("热备份槽位 {}", slot_index + 1),
                diff: SlotDiffPreviewVm {
                    added_tracks: (idx % 4) as u16,
                    modified_tracks: (idx % 7 + 1) as u16,
                    added_clips: (idx as u32) + 2,
                    rescued_operations: 16 + (slot_index as u32) * 2,
                    automation_points_delta: 20 + (idx as i32) * 4,
                    estimated_restore_ms: 90 + (slot_index as u32) * 6,
                    last_manual_save_zh: "今天 13:05:00".to_string(),
                    original_file_protected: true,
                },
            });
        }

        Self {
            theme_id: DawThemeId::Dark,
            unclean_shutdown_detected: true,
            last_unclean_exit_zh: "今天 13:59:42".to_string(),
            recovered_tx_count: 46,
            discarded_corrupt_tail_bytes: 2496,
            slots,
            selected_slot_index: Some(15),
            only_restorable: false,
            phase: RecoveryWizardPhase::PreviewingDiff,
            in_flight_operation: None,
            last_outcome: None,
            focus_index: 0,
            status_message: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn visible_slots(&self) -> Vec<&HotBackupSlotItemVm> {
        self.slots
            .iter()
            .filter(|slot| !self.only_restorable || slot.integrity.is_restorable())
            .take(MAX_HOT_BACKUP_SLOTS)
            .collect()
    }

    #[must_use]
    pub fn selected_slot(&self) -> Option<&HotBackupSlotItemVm> {
        let target = self.selected_slot_index?;
        self.slots.iter().find(|slot| slot.slot_index == target)
    }

    #[must_use]
    pub fn latest_healthy_slot(&self) -> Option<u16> {
        self.slots
            .iter()
            .find(|slot| slot.integrity.is_restorable())
            .map(|slot| slot.slot_index)
    }

    #[must_use]
    pub fn restorable_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.integrity.is_restorable())
            .count()
    }

    #[must_use]
    pub fn corrupted_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| !slot.integrity.is_restorable())
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotBackupRecoveryAction {
    SelectSlotByIndex(u16),
    SelectSlotByListPos(usize),
    SelectPrevSlot,
    SelectNextSlot,
    ToggleOnlyRestorable,
    RequestAtomicRestore,
    RequestSaveAsNewCopy,
    RequestKeepOriginalDiscardDraft,
    ConfirmPendingAction,
    CancelConfirmation,
    CompleteActiveOperation,
    FailActiveOperation,
    DismissWizard,
    FocusNext,
    FocusPrev,
    ActivateFocused,
    SetTheme(DawThemeId),
}

fn select_slot_internal(state: &mut HotBackupRecoveryWizardState, slot_index: u16) {
    if let Some(slot) = state.slots.iter().find(|s| s.slot_index == slot_index) {
        let restorable = slot.integrity.is_restorable();
        state.selected_slot_index = Some(slot_index);
        if !matches!(state.phase, RecoveryWizardPhase::Restoring) {
            state.phase = RecoveryWizardPhase::PreviewingDiff;
        }
        state.status_message = if restorable {
            COPY_STATUS_SLOT_SELECTED
        } else {
            COPY_STATUS_CORRUPTED_BLOCKED
        };
    }
}

pub fn apply_hot_backup_recovery_action(
    state: &mut HotBackupRecoveryWizardState,
    action: HotBackupRecoveryAction,
) {
    match action {
        HotBackupRecoveryAction::SelectSlotByIndex(slot_index) => {
            select_slot_internal(state, slot_index);
        }
        HotBackupRecoveryAction::SelectSlotByListPos(pos) => {
            let visible = state.visible_slots();
            if let Some(slot) = visible.get(pos) {
                let idx = slot.slot_index;
                select_slot_internal(state, idx);
            }
        }
        HotBackupRecoveryAction::SelectPrevSlot => {
            let visible = state.visible_slots();
            if visible.is_empty() {
                return;
            }
            let current_pos = state
                .selected_slot_index
                .and_then(|idx| visible.iter().position(|s| s.slot_index == idx))
                .unwrap_or(0);
            let next_pos = current_pos.saturating_sub(1);
            let target = visible[next_pos].slot_index;
            select_slot_internal(state, target);
        }
        HotBackupRecoveryAction::SelectNextSlot => {
            let visible = state.visible_slots();
            if visible.is_empty() {
                return;
            }
            let current_pos = state
                .selected_slot_index
                .and_then(|idx| visible.iter().position(|s| s.slot_index == idx))
                .unwrap_or(0);
            let next_pos = (current_pos + 1).min(visible.len() - 1);
            let target = visible[next_pos].slot_index;
            select_slot_internal(state, target);
        }
        HotBackupRecoveryAction::ToggleOnlyRestorable => {
            state.only_restorable = !state.only_restorable;
            let visible = state.visible_slots();
            let still_visible = state
                .selected_slot_index
                .is_some_and(|idx| visible.iter().any(|s| s.slot_index == idx));
            if !still_visible {
                if let Some(first) = visible.first() {
                    let idx = first.slot_index;
                    select_slot_internal(state, idx);
                } else {
                    state.selected_slot_index = None;
                    state.phase = RecoveryWizardPhase::SelectingSlot;
                }
            }
        }
        HotBackupRecoveryAction::RequestAtomicRestore => {
            if matches!(state.phase, RecoveryWizardPhase::Restoring) {
                return;
            }
            match state.selected_slot() {
                Some(slot) if slot.integrity.is_restorable() => {
                    let slot_index = slot.slot_index;
                    state.phase = RecoveryWizardPhase::ConfirmingAction(
                        PendingRecoveryOperation::AtomicRestoreSelected { slot_index },
                    );
                    state.status_message = COPY_STATUS_CONFIRM_RESTORE;
                }
                _ => {
                    state.status_message = COPY_STATUS_CORRUPTED_BLOCKED;
                }
            }
        }
        HotBackupRecoveryAction::RequestSaveAsNewCopy => {
            if matches!(state.phase, RecoveryWizardPhase::Restoring) {
                return;
            }
            match state.selected_slot() {
                Some(slot) if slot.integrity.is_restorable() => {
                    let slot_index = slot.slot_index;
                    state.phase = RecoveryWizardPhase::ConfirmingAction(
                        PendingRecoveryOperation::SaveAsNewCopy { slot_index },
                    );
                    state.status_message = COPY_STATUS_CONFIRM_SAVE_COPY;
                }
                _ => {
                    state.status_message = COPY_STATUS_CORRUPTED_BLOCKED;
                }
            }
        }
        HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft => {
            if matches!(state.phase, RecoveryWizardPhase::Restoring) {
                return;
            }
            state.phase = RecoveryWizardPhase::ConfirmingAction(
                PendingRecoveryOperation::KeepOriginalAndDiscardDraft,
            );
            state.status_message = COPY_STATUS_CONFIRM_DISCARD;
        }
        HotBackupRecoveryAction::ConfirmPendingAction => {
            if let RecoveryWizardPhase::ConfirmingAction(op) = state.phase {
                state.in_flight_operation = Some(op);
                state.phase = RecoveryWizardPhase::Restoring;
                state.status_message = COPY_STATUS_RESTORING;
            }
        }
        HotBackupRecoveryAction::CancelConfirmation => {
            if matches!(state.phase, RecoveryWizardPhase::ConfirmingAction(_)) {
                state.phase = if state.selected_slot_index.is_some() {
                    RecoveryWizardPhase::PreviewingDiff
                } else {
                    RecoveryWizardPhase::SelectingSlot
                };
                state.status_message = COPY_STATUS_CONFIRM_CANCELLED;
            }
        }
        HotBackupRecoveryAction::CompleteActiveOperation => {
            if matches!(state.phase, RecoveryWizardPhase::Restoring)
                && let Some(op) = state.in_flight_operation.take()
            {
                let (outcome, status) = match op {
                    PendingRecoveryOperation::AtomicRestoreSelected { slot_index } => (
                        RecoveryOutcome::RestoredSlot { slot_index },
                        COPY_STATUS_RESTORED_OK,
                    ),
                    PendingRecoveryOperation::SaveAsNewCopy { slot_index } => (
                        RecoveryOutcome::SavedNewCopy { slot_index },
                        COPY_STATUS_SAVED_COPY_OK,
                    ),
                    PendingRecoveryOperation::KeepOriginalAndDiscardDraft => (
                        RecoveryOutcome::KeptOriginalFile,
                        COPY_STATUS_KEPT_ORIGINAL_OK,
                    ),
                };
                state.last_outcome = Some(outcome);
                state.phase = RecoveryWizardPhase::Completed(outcome);
                state.status_message = status;
            }
        }
        HotBackupRecoveryAction::FailActiveOperation => {
            if matches!(state.phase, RecoveryWizardPhase::Restoring) {
                state.in_flight_operation = None;
                state.phase = if state.selected_slot_index.is_some() {
                    RecoveryWizardPhase::PreviewingDiff
                } else {
                    RecoveryWizardPhase::SelectingSlot
                };
                state.status_message = COPY_STATUS_RESTORE_FAILED;
            }
        }
        HotBackupRecoveryAction::DismissWizard => {
            if matches!(state.phase, RecoveryWizardPhase::ConfirmingAction(_)) {
                apply_hot_backup_recovery_action(
                    state,
                    HotBackupRecoveryAction::CancelConfirmation,
                );
            } else if !matches!(state.phase, RecoveryWizardPhase::Restoring) {
                state.phase = RecoveryWizardPhase::Cancelled;
                state.status_message = COPY_STATUS_WIZARD_CANCELLED;
            }
        }
        HotBackupRecoveryAction::FocusNext => {
            state.focus_index = (state.focus_index + 1) % FOCUS_RING_SLOTS;
        }
        HotBackupRecoveryAction::FocusPrev => {
            state.focus_index = if state.focus_index == 0 {
                FOCUS_RING_SLOTS - 1
            } else {
                state.focus_index - 1
            };
        }
        HotBackupRecoveryAction::ActivateFocused => {
            if matches!(state.phase, RecoveryWizardPhase::ConfirmingAction(_)) {
                if state.focus_index == 4 {
                    apply_hot_backup_recovery_action(
                        state,
                        HotBackupRecoveryAction::CancelConfirmation,
                    );
                } else {
                    apply_hot_backup_recovery_action(
                        state,
                        HotBackupRecoveryAction::ConfirmPendingAction,
                    );
                }
                return;
            }
            match state.focus_index {
                0 => {
                    apply_hot_backup_recovery_action(state, HotBackupRecoveryAction::SelectNextSlot)
                }
                1 => apply_hot_backup_recovery_action(
                    state,
                    HotBackupRecoveryAction::RequestAtomicRestore,
                ),
                2 => apply_hot_backup_recovery_action(
                    state,
                    HotBackupRecoveryAction::RequestSaveAsNewCopy,
                ),
                3 => apply_hot_backup_recovery_action(
                    state,
                    HotBackupRecoveryAction::RequestKeepOriginalDiscardDraft,
                ),
                _ => apply_hot_backup_recovery_action(
                    state,
                    HotBackupRecoveryAction::ToggleOnlyRestorable,
                ),
            }
        }
        HotBackupRecoveryAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotBackupRecoveryLayoutMetrics {
    pub root_rect: Rect,
    pub banner_rect: Rect,
    pub timeline_rect: Rect,
    pub detail_rect: Rect,
    pub footer_rect: Rect,
    pub confirm_modal_rect: Rect,
}

impl HotBackupRecoveryLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_w = (rect.size.x - pad * 2.0).max(600.0);
        let banner_h = 64.0;
        let footer_h = 34.0;

        let banner_y = rect.origin.y + pad;
        let body_y = banner_y + banner_h + gap;
        let used_h = (body_y - rect.origin.y) + gap + footer_h + pad;
        let body_h = (rect.size.y - used_h).max(320.0);
        let footer_y = body_y + body_h + gap;

        let left_w = ((inner_w - gap) * 0.44).max(260.0);
        let right_w = (inner_w - gap - left_w).max(280.0);

        let modal_w = (inner_w * 0.56).clamp(380.0, 560.0);
        let modal_h = 196.0;
        let modal_x = rect.origin.x + (rect.size.x - modal_w) * 0.5;
        let modal_y = rect.origin.y + (rect.size.y - modal_h) * 0.5;

        Self {
            root_rect: rect,
            banner_rect: Rect::new(rect.origin.x + pad, banner_y, inner_w, banner_h),
            timeline_rect: Rect::new(rect.origin.x + pad, body_y, left_w, body_h),
            detail_rect: Rect::new(rect.origin.x + pad + left_w + gap, body_y, right_w, body_h),
            footer_rect: Rect::new(rect.origin.x + pad, footer_y, inner_w, footer_h),
            confirm_modal_rect: Rect::new(modal_x, modal_y, modal_w, modal_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotBackupRecoveryRenderStats {
    pub banner_primitives: usize,
    pub timeline_primitives: usize,
    pub detail_primitives: usize,
    pub modal_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}
