use unbound_app::Edges;
use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::crash_recovery_ui::copy::{
    COPY_ACC_DIALOG_CANVAS, COPY_ACTION_CANCEL_DISCARD, COPY_ACTION_CLOSE_DIALOG,
    COPY_ACTION_CONFIRM_DISCARD, COPY_ACTION_HIDE_DIAGNOSTICS, COPY_ACTION_IGNORE_AND_CLEAN,
    COPY_ACTION_INSPECT_DIAGNOSTICS, COPY_ACTION_RESTORE_LATEST, COPY_ACTION_RETRY_RECOVERY,
    COPY_ACTION_SAFE_SKIP, COPY_ACTION_SAVE_AS_COPY, COPY_DIAG_EMPTY,
    COPY_DIAG_REASON_CHECKSUM_MISMATCH, COPY_DIAG_REASON_HEADER_DAMAGED,
    COPY_DIAG_REASON_SEQUENCE_GAP, COPY_DIAG_REASON_TRUNCATED_TAIL, COPY_DIAG_SECTION_TITLE,
    COPY_DIALOG_APPLYING, COPY_DIALOG_COMPLETED, COPY_DIALOG_FAILED, COPY_DIALOG_HIDDEN,
    COPY_DIALOG_SCANNING, COPY_DIALOG_SUBTITLE, COPY_DIALOG_TITLE, COPY_DISCARD_WARNING_BODY,
    COPY_DISCARD_WARNING_TITLE, COPY_ERR_CLEANUP_FAILED, COPY_ERR_COPY_TARGET_DENIED,
    COPY_ERR_INTEGRITY_BLOCKED, COPY_ERR_IO_READ, COPY_INTEGRITY_INTACT,
    COPY_INTEGRITY_PARTIAL_CORRUPT, COPY_INTEGRITY_TAIL_REPAIRED, COPY_INTEGRITY_UNREADABLE,
    COPY_TAIL_HEALED_NO, COPY_TAIL_HEALED_YES, format_crash_time_zh, format_discard_summary_zh,
    format_version_delta_zh,
};
use crate::views::crash_recovery_ui::state::{
    CrashRecoveryPalette, CrashRecoveryUiAction, KEY_RECOVERY_ACTION_ROW,
    KEY_RECOVERY_BTN_CANCEL_DISCARD, KEY_RECOVERY_BTN_CLOSE, KEY_RECOVERY_BTN_CONFIRM_DISCARD,
    KEY_RECOVERY_BTN_DIAGNOSTICS, KEY_RECOVERY_BTN_DISCARD, KEY_RECOVERY_BTN_RESTORE,
    KEY_RECOVERY_BTN_RETRY, KEY_RECOVERY_BTN_SAFE_SKIP, KEY_RECOVERY_BTN_SAVE_COPY,
    KEY_RECOVERY_DIALOG_CANVAS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalIntegrityLevel {
    Intact,
    TailRepaired,
    PartialCorrupt,
    Unreadable,
}

impl WalIntegrityLevel {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Intact => COPY_INTEGRITY_INTACT,
            Self::TailRepaired => COPY_INTEGRITY_TAIL_REPAIRED,
            Self::PartialCorrupt => COPY_INTEGRITY_PARTIAL_CORRUPT,
            Self::Unreadable => COPY_INTEGRITY_UNREADABLE,
        }
    }

    #[must_use]
    pub const fn allows_direct_restore(self) -> bool {
        matches!(self, Self::Intact | Self::TailRepaired)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorruptFrameReason {
    TruncatedTail,
    ChecksumMismatch,
    SequenceGap,
    HeaderDamaged,
}

impl CorruptFrameReason {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TruncatedTail => COPY_DIAG_REASON_TRUNCATED_TAIL,
            Self::ChecksumMismatch => COPY_DIAG_REASON_CHECKSUM_MISMATCH,
            Self::SequenceGap => COPY_DIAG_REASON_SEQUENCE_GAP,
            Self::HeaderDamaged => COPY_DIAG_REASON_HEADER_DAMAGED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorruptFrameDiagnostic {
    pub frame_index: u64,
    pub byte_offset: u64,
    pub reason: CorruptFrameReason,
    pub auto_healed: bool,
    pub preserved_prefix_txs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoverySessionCard {
    pub session_id: String,
    pub project_name: String,
    pub saved_version: u64,
    pub wal_recoverable_version: u64,
    pub delta_transaction_count: u64,
    pub crash_timestamp_label: String,
    pub crash_timestamp_unix_secs: u64,
    pub integrity_level: WalIntegrityLevel,
    pub tail_frame_healed: bool,
    pub diagnostics: Vec<CorruptFrameDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryUserChoice {
    RestoreLatestUnsaved { session_id: String },
    SaveAsNewProjectCopy { session_id: String },
    InspectCorruptFrameDiagnostics { session_id: String },
    IgnoreAndCleanDraft { session_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoverySummary {
    pub choice: RecoveryUserChoice,
    pub project_name: String,
    pub restored_version: u64,
    pub replayed_transactions: u64,
    pub created_copy: bool,
    pub cleaned_drafts: usize,
    pub can_enter_workspace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryErrorKind {
    IoReadFailure,
    CopyTargetDenied,
    IntegrityBlocked,
    CleanupFailure,
}

impl RecoveryErrorKind {
    #[must_use]
    pub const fn default_message(self) -> &'static str {
        match self {
            Self::IoReadFailure => COPY_ERR_IO_READ,
            Self::CopyTargetDenied => COPY_ERR_COPY_TARGET_DENIED,
            Self::IntegrityBlocked => COPY_ERR_INTEGRITY_BLOCKED,
            Self::CleanupFailure => COPY_ERR_CLEANUP_FAILED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryErrorNotice {
    pub kind: RecoveryErrorKind,
    pub message: String,
    pub can_retry_prompting: bool,
    pub wal_preserved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingDiscardConfirmation {
    pub session_id: String,
    pub project_name: String,
    pub unsaved_transaction_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryDialogState {
    Hidden,
    Scanning,
    Prompting(Vec<RecoverySessionCard>),
    ApplyingAction(RecoveryUserChoice),
    Completed(RecoverySummary),
    Failed(RecoveryErrorNotice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryDialogEvent {
    StartScan,
    ScanFinished(Vec<RecoverySessionCard>),
    ScanFailed(RecoveryErrorNotice),
    SelectSession(String),
    ChooseRestoreLatest { session_id: String },
    ChooseSaveAsCopy { session_id: String },
    ChooseInspectDiagnostics { session_id: String },
    CloseDiagnostics,
    RequestIgnoreAndClean { session_id: String },
    ConfirmIgnoreAndClean { session_id: String },
    CancelIgnoreAndClean,
    ActionSucceeded(RecoverySummary),
    ActionFailed(RecoveryErrorNotice),
    RetryToPrompting,
    SafeSkipToWorkspace,
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryFsmEffect {
    None,
    BeginStartupScan,
    PromptReady { candidate_count: usize },
    DiagnosticsOpened { session_id: String },
    DiagnosticsClosed,
    AwaitingDiscardConfirmation { session_id: String },
    DiscardConfirmationCancelled,
    DispatchChoice(RecoveryUserChoice),
    FlowCompleted { can_enter_workspace: bool },
    RecoveredToSafePrompting,
    StartupUnblockedHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryTransitionError {
    InvalidStateForEvent,
    SessionNotFound,
    DiscardConfirmationRequired,
    DiscardSessionMismatch,
    EmptySessionId,
    IntegrityRequiresCopyOrDiagnostics,
}

#[derive(Debug, Clone)]
pub struct RecoveryDialogFsm {
    state: RecoveryDialogState,
    selected_session_id: Option<String>,
    pending_discard: Option<PendingDiscardConfirmation>,
    diagnostic_drawer_open: bool,
    cached_cards: Vec<RecoverySessionCard>,
    wal_protected: bool,
    transition_count: u64,
}

impl Default for RecoveryDialogFsm {
    fn default() -> Self {
        Self::new()
    }
}

impl RecoveryDialogFsm {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: RecoveryDialogState::Hidden,
            selected_session_id: None,
            pending_discard: None,
            diagnostic_drawer_open: false,
            cached_cards: Vec::new(),
            wal_protected: true,
            transition_count: 0,
        }
    }

    #[must_use]
    pub const fn state(&self) -> &RecoveryDialogState {
        &self.state
    }

    #[must_use]
    pub fn selected_session_id(&self) -> Option<&str> {
        self.selected_session_id.as_deref()
    }

    #[must_use]
    pub const fn pending_discard_confirmation(&self) -> Option<&PendingDiscardConfirmation> {
        self.pending_discard.as_ref()
    }

    #[must_use]
    pub const fn is_diagnostic_drawer_open(&self) -> bool {
        self.diagnostic_drawer_open
    }

    #[must_use]
    pub const fn is_wal_protected(&self) -> bool {
        self.wal_protected
    }

    #[must_use]
    pub const fn transition_count(&self) -> u64 {
        self.transition_count
    }

    #[must_use]
    pub fn cached_cards(&self) -> &[RecoverySessionCard] {
        &self.cached_cards
    }

    #[must_use]
    pub fn selected_card(&self) -> Option<&RecoverySessionCard> {
        let target = self.selected_session_id.as_deref()?;
        self.active_cards()
            .iter()
            .find(|card| card.session_id == target)
    }

    #[must_use]
    pub fn active_cards(&self) -> &[RecoverySessionCard] {
        match &self.state {
            RecoveryDialogState::Prompting(cards) => cards.as_slice(),
            _ => self.cached_cards.as_slice(),
        }
    }

    #[must_use]
    pub const fn is_blocking_startup(&self) -> bool {
        matches!(
            self.state,
            RecoveryDialogState::Scanning
                | RecoveryDialogState::Prompting(_)
                | RecoveryDialogState::ApplyingAction(_)
        )
    }

    pub fn transition(
        &mut self,
        event: RecoveryDialogEvent,
    ) -> Result<RecoveryFsmEffect, RecoveryTransitionError> {
        match event {
            RecoveryDialogEvent::StartScan => match self.state {
                RecoveryDialogState::Hidden | RecoveryDialogState::Completed(_) => {
                    self.state = RecoveryDialogState::Scanning;
                    self.pending_discard = None;
                    self.diagnostic_drawer_open = false;
                    self.wal_protected = true;
                    self.transition_count = self.transition_count.saturating_add(1);
                    Ok(RecoveryFsmEffect::BeginStartupScan)
                }
                _ => Err(RecoveryTransitionError::InvalidStateForEvent),
            },
            RecoveryDialogEvent::ScanFinished(cards) => {
                if !matches!(self.state, RecoveryDialogState::Scanning) {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                }
                self.pending_discard = None;
                self.diagnostic_drawer_open = false;
                if cards.is_empty() {
                    self.cached_cards.clear();
                    self.selected_session_id = None;
                    self.state = RecoveryDialogState::Hidden;
                    self.transition_count = self.transition_count.saturating_add(1);
                    Ok(RecoveryFsmEffect::StartupUnblockedHidden)
                } else {
                    let count = cards.len();
                    self.selected_session_id = cards.first().map(|c| c.session_id.clone());
                    self.cached_cards = cards.clone();
                    self.state = RecoveryDialogState::Prompting(cards);
                    self.transition_count = self.transition_count.saturating_add(1);
                    Ok(RecoveryFsmEffect::PromptReady {
                        candidate_count: count,
                    })
                }
            }
            RecoveryDialogEvent::ScanFailed(mut notice) => {
                if !matches!(self.state, RecoveryDialogState::Scanning) {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                }
                notice.wal_preserved = true;
                self.wal_protected = true;
                self.pending_discard = None;
                self.state = RecoveryDialogState::Failed(notice);
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::None)
            }
            RecoveryDialogEvent::SelectSession(session_id) => {
                if session_id.trim().is_empty() {
                    return Err(RecoveryTransitionError::EmptySessionId);
                }
                let RecoveryDialogState::Prompting(cards) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                if !cards.iter().any(|c| c.session_id == session_id) {
                    return Err(RecoveryTransitionError::SessionNotFound);
                }
                self.selected_session_id = Some(session_id);
                self.pending_discard = None;
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::None)
            }
            RecoveryDialogEvent::ChooseRestoreLatest { session_id } => {
                if session_id.trim().is_empty() {
                    return Err(RecoveryTransitionError::EmptySessionId);
                }
                let RecoveryDialogState::Prompting(cards) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                let Some(card) = cards.iter().find(|c| c.session_id == session_id) else {
                    return Err(RecoveryTransitionError::SessionNotFound);
                };
                if !card.integrity_level.allows_direct_restore() {
                    return Err(RecoveryTransitionError::IntegrityRequiresCopyOrDiagnostics);
                }
                self.selected_session_id = Some(session_id.clone());
                self.pending_discard = None;
                let choice = RecoveryUserChoice::RestoreLatestUnsaved { session_id };
                self.state = RecoveryDialogState::ApplyingAction(choice.clone());
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::DispatchChoice(choice))
            }
            RecoveryDialogEvent::ChooseSaveAsCopy { session_id } => {
                if session_id.trim().is_empty() {
                    return Err(RecoveryTransitionError::EmptySessionId);
                }
                let RecoveryDialogState::Prompting(cards) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                if !cards.iter().any(|c| c.session_id == session_id) {
                    return Err(RecoveryTransitionError::SessionNotFound);
                }
                self.selected_session_id = Some(session_id.clone());
                self.pending_discard = None;
                let choice = RecoveryUserChoice::SaveAsNewProjectCopy { session_id };
                self.state = RecoveryDialogState::ApplyingAction(choice.clone());
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::DispatchChoice(choice))
            }
            RecoveryDialogEvent::ChooseInspectDiagnostics { session_id } => {
                if session_id.trim().is_empty() {
                    return Err(RecoveryTransitionError::EmptySessionId);
                }
                let RecoveryDialogState::Prompting(cards) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                if !cards.iter().any(|c| c.session_id == session_id) {
                    return Err(RecoveryTransitionError::SessionNotFound);
                }
                self.selected_session_id = Some(session_id.clone());
                self.diagnostic_drawer_open = true;
                self.pending_discard = None;
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::DiagnosticsOpened { session_id })
            }
            RecoveryDialogEvent::CloseDiagnostics => {
                if !matches!(self.state, RecoveryDialogState::Prompting(_)) {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                }
                self.diagnostic_drawer_open = false;
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::DiagnosticsClosed)
            }
            RecoveryDialogEvent::RequestIgnoreAndClean { session_id } => {
                if session_id.trim().is_empty() {
                    return Err(RecoveryTransitionError::EmptySessionId);
                }
                let RecoveryDialogState::Prompting(cards) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                let Some(card) = cards.iter().find(|c| c.session_id == session_id) else {
                    return Err(RecoveryTransitionError::SessionNotFound);
                };
                self.selected_session_id = Some(session_id.clone());
                self.pending_discard = Some(PendingDiscardConfirmation {
                    session_id: session_id.clone(),
                    project_name: card.project_name.clone(),
                    unsaved_transaction_count: card.delta_transaction_count,
                });
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::AwaitingDiscardConfirmation { session_id })
            }
            RecoveryDialogEvent::ConfirmIgnoreAndClean { session_id } => {
                if session_id.trim().is_empty() {
                    return Err(RecoveryTransitionError::EmptySessionId);
                }
                if !matches!(self.state, RecoveryDialogState::Prompting(_)) {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                }
                let Some(pending) = &self.pending_discard else {
                    return Err(RecoveryTransitionError::DiscardConfirmationRequired);
                };
                if pending.session_id != session_id {
                    return Err(RecoveryTransitionError::DiscardSessionMismatch);
                }
                self.pending_discard = None;
                self.diagnostic_drawer_open = false;
                let choice = RecoveryUserChoice::IgnoreAndCleanDraft { session_id };
                self.state = RecoveryDialogState::ApplyingAction(choice.clone());
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::DispatchChoice(choice))
            }
            RecoveryDialogEvent::CancelIgnoreAndClean => {
                if !matches!(self.state, RecoveryDialogState::Prompting(_)) {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                }
                if self.pending_discard.is_none() {
                    return Err(RecoveryTransitionError::DiscardConfirmationRequired);
                }
                self.pending_discard = None;
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::DiscardConfirmationCancelled)
            }
            RecoveryDialogEvent::ActionSucceeded(summary) => {
                let RecoveryDialogState::ApplyingAction(active_choice) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                if matches!(
                    active_choice,
                    RecoveryUserChoice::IgnoreAndCleanDraft { .. }
                ) {
                    self.wal_protected = false;
                }
                let can_enter = summary.can_enter_workspace;
                self.pending_discard = None;
                self.diagnostic_drawer_open = false;
                self.state = RecoveryDialogState::Completed(summary);
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::FlowCompleted {
                    can_enter_workspace: can_enter,
                })
            }
            RecoveryDialogEvent::ActionFailed(mut notice) => {
                if !matches!(self.state, RecoveryDialogState::ApplyingAction(_)) {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                }
                notice.wal_preserved = true;
                self.wal_protected = true;
                self.pending_discard = None;
                self.state = RecoveryDialogState::Failed(notice);
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::None)
            }
            RecoveryDialogEvent::RetryToPrompting => {
                let RecoveryDialogState::Failed(notice) = &self.state else {
                    return Err(RecoveryTransitionError::InvalidStateForEvent);
                };
                if !notice.can_retry_prompting || self.cached_cards.is_empty() {
                    self.state = RecoveryDialogState::Hidden;
                    self.transition_count = self.transition_count.saturating_add(1);
                    return Ok(RecoveryFsmEffect::StartupUnblockedHidden);
                }
                self.pending_discard = None;
                self.state = RecoveryDialogState::Prompting(self.cached_cards.clone());
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(RecoveryFsmEffect::RecoveredToSafePrompting)
            }
            RecoveryDialogEvent::SafeSkipToWorkspace => match self.state {
                RecoveryDialogState::Prompting(_)
                | RecoveryDialogState::Failed(_)
                | RecoveryDialogState::Scanning => {
                    self.pending_discard = None;
                    self.diagnostic_drawer_open = false;
                    self.wal_protected = true;
                    self.state = RecoveryDialogState::Hidden;
                    self.transition_count = self.transition_count.saturating_add(1);
                    Ok(RecoveryFsmEffect::StartupUnblockedHidden)
                }
                _ => Err(RecoveryTransitionError::InvalidStateForEvent),
            },
            RecoveryDialogEvent::Dismiss => match self.state {
                RecoveryDialogState::Completed(_) | RecoveryDialogState::Failed(_) => {
                    self.pending_discard = None;
                    self.diagnostic_drawer_open = false;
                    self.state = RecoveryDialogState::Hidden;
                    self.transition_count = self.transition_count.saturating_add(1);
                    Ok(RecoveryFsmEffect::StartupUnblockedHidden)
                }
                _ => Err(RecoveryTransitionError::InvalidStateForEvent),
            },
        }
    }
}

#[must_use]
pub fn build_recovery_dialog_commands(
    fsm: &RecoveryDialogFsm,
    palette: CrashRecoveryPalette,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(640.0);
    let h = canvas_size.y.max(200.0);
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: palette.border_strong.to_draw2d(),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let header_title = match fsm.state() {
        RecoveryDialogState::Hidden => COPY_DIALOG_HIDDEN,
        RecoveryDialogState::Scanning => COPY_DIALOG_SCANNING,
        RecoveryDialogState::Prompting(_) => COPY_DIALOG_TITLE,
        RecoveryDialogState::ApplyingAction(_) => COPY_DIALOG_APPLYING,
        RecoveryDialogState::Completed(_) => COPY_DIALOG_COMPLETED,
        RecoveryDialogState::Failed(_) => COPY_DIALOG_FAILED,
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 10.0, w - 28.0, 20.0),
        header_title,
        if compact { 13.0 } else { 14.0 },
        palette.text_primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 30.0, w - 28.0, 16.0),
        COPY_DIALOG_SUBTITLE,
        10.5,
        palette.text_secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(12.0, 50.0),
        end: Vec2::new(w - 12.0, 50.0),
        color: palette.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let content_top = 58.0;
    let content_h = (h - content_top - 12.0).max(110.0);

    match fsm.state() {
        RecoveryDialogState::Prompting(cards) => {
            let show_diag = fsm.is_diagnostic_drawer_open();
            let show_discard = fsm.pending_discard_confirmation().is_some();
            let list_w = if show_diag || show_discard {
                (w - 36.0) * 0.58
            } else {
                w - 28.0
            };

            let card_gap = 8.0;
            let visible_cards = cards.iter().take(3).collect::<Vec<_>>();
            let card_h = ((content_h - card_gap * 2.0) / 2.2).clamp(62.0, 86.0);

            for (idx, card) in visible_cards.iter().enumerate() {
                let y = content_top + (idx as f32) * (card_h + card_gap);
                if y + card_h > h - 8.0 {
                    break;
                }
                let is_selected = fsm.selected_session_id() == Some(card.session_id.as_str());
                let card_rect = Rect::new(14.0, y, list_w, card_h);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: card_rect,
                    radii: [6.0; 4],
                    fill: if is_selected {
                        palette.card_selected_bg.to_draw2d()
                    } else {
                        palette.card_bg.to_draw2d()
                    },
                    stroke: if is_selected {
                        palette.focus_ring.to_draw2d()
                    } else {
                        palette.border_subtle.to_draw2d()
                    },
                    stroke_width: if is_selected { 1.8 } else { 1.0 },
                    opacity: 1.0,
                });

                let badge_color = match card.integrity_level {
                    WalIntegrityLevel::Intact => palette.status_normal,
                    WalIntegrityLevel::TailRepaired => palette.status_high,
                    WalIntegrityLevel::PartialCorrupt | WalIntegrityLevel::Unreadable => {
                        palette.status_critical
                    }
                };
                let badge_w = 112.0;
                let badge_rect = Rect::new(
                    card_rect.origin.x + card_rect.size.x - badge_w - 10.0,
                    card_rect.origin.y + 8.0,
                    badge_w,
                    20.0,
                );
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: badge_rect,
                    radii: [4.0; 4],
                    fill: badge_color.with_alpha(44).to_draw2d(),
                    stroke: badge_color.to_draw2d(),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        badge_rect.origin.x + 6.0,
                        badge_rect.origin.y + 3.0,
                        badge_w - 12.0,
                        14.0,
                    ),
                    card.integrity_level.label(),
                    9.8,
                    palette.text_primary.to_draw2d(),
                ));

                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        card_rect.origin.x + 10.0,
                        card_rect.origin.y + 8.0,
                        card_rect.size.x - badge_w - 26.0,
                        16.0,
                    ),
                    card.project_name.clone(),
                    12.0,
                    palette.text_primary.to_draw2d(),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        card_rect.origin.x + 10.0,
                        card_rect.origin.y + 27.0,
                        card_rect.size.x - 20.0,
                        15.0,
                    ),
                    format_version_delta_zh(
                        card.saved_version,
                        card.wal_recoverable_version,
                        card.delta_transaction_count,
                    ),
                    10.2,
                    palette.text_secondary.to_draw2d(),
                ));
                let tail_note = if card.tail_frame_healed {
                    COPY_TAIL_HEALED_YES
                } else {
                    COPY_TAIL_HEALED_NO
                };
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        card_rect.origin.x + 10.0,
                        card_rect.origin.y + 45.0,
                        card_rect.size.x - 20.0,
                        14.0,
                    ),
                    format!(
                        "{} · {}",
                        format_crash_time_zh(&card.crash_timestamp_label),
                        tail_note
                    ),
                    9.8,
                    palette.text_secondary.to_draw2d(),
                ));
            }

            if let Some(pending) = fsm.pending_discard_confirmation() {
                let side_x = 14.0 + list_w + 10.0;
                let side_w = (w - side_x - 14.0).max(200.0);
                let side_rect = Rect::new(side_x, content_top, side_w, content_h);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: side_rect,
                    radii: [6.0; 4],
                    fill: palette.status_critical_soft.to_draw2d(),
                    stroke: palette.status_critical.to_draw2d(),
                    stroke_width: 1.5,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(side_x + 10.0, content_top + 10.0, side_w - 20.0, 18.0),
                    COPY_DISCARD_WARNING_TITLE,
                    12.0,
                    palette.text_primary.to_draw2d(),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(side_x + 10.0, content_top + 34.0, side_w - 20.0, 18.0),
                    format_discard_summary_zh(
                        &pending.project_name,
                        pending.unsaved_transaction_count,
                    ),
                    10.5,
                    palette.text_primary.to_draw2d(),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(side_x + 10.0, content_top + 58.0, side_w - 20.0, 32.0),
                    COPY_DISCARD_WARNING_BODY,
                    10.0,
                    palette.text_secondary.to_draw2d(),
                ));
            } else if show_diag {
                let side_x = 14.0 + list_w + 10.0;
                let side_w = (w - side_x - 14.0).max(200.0);
                let side_rect = Rect::new(side_x, content_top, side_w, content_h);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: side_rect,
                    radii: [6.0; 4],
                    fill: palette.lcd_bg.to_draw2d(),
                    stroke: palette.lcd_border.to_draw2d(),
                    stroke_width: 1.2,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(side_x + 10.0, content_top + 8.0, side_w - 20.0, 16.0),
                    COPY_DIAG_SECTION_TITLE,
                    11.5,
                    palette.lcd_primary.to_draw2d(),
                ));
                let diagnostics = fsm
                    .selected_card()
                    .map(|c| c.diagnostics.as_slice())
                    .unwrap_or(&[]);
                if diagnostics.is_empty() {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(side_x + 10.0, content_top + 32.0, side_w - 20.0, 20.0),
                        COPY_DIAG_EMPTY,
                        10.2,
                        palette.lcd_secondary.to_draw2d(),
                    ));
                } else {
                    for (idx, diag) in diagnostics.iter().take(4).enumerate() {
                        let dy = content_top + 30.0 + (idx as f32) * 32.0;
                        cmds.push(Draw2dCommand::text(
                            Rect::new(side_x + 10.0, dy, side_w - 20.0, 14.0),
                            format!(
                                "第 {} 帧 · 偏移 {} 字节 · 保留 {} 笔前置编辑",
                                diag.frame_index, diag.byte_offset, diag.preserved_prefix_txs
                            ),
                            10.0,
                            palette.lcd_primary.to_draw2d(),
                        ));
                        cmds.push(Draw2dCommand::text(
                            Rect::new(side_x + 10.0, dy + 14.0, side_w - 20.0, 14.0),
                            diag.reason.label(),
                            9.6,
                            palette.lcd_secondary.to_draw2d(),
                        ));
                    }
                }
            }
        }
        RecoveryDialogState::Completed(summary) => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(14.0, content_top, w - 28.0, 74.0),
                radii: [6.0; 4],
                fill: palette.status_normal_soft.to_draw2d(),
                stroke: palette.status_normal.to_draw2d(),
                stroke_width: 1.2,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(26.0, content_top + 14.0, w - 52.0, 18.0),
                format!(
                    "工程「{}」已恢复至第 {} 版（重放 {} 笔未保存编辑）",
                    summary.project_name, summary.restored_version, summary.replayed_transactions
                ),
                11.5,
                palette.text_primary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(26.0, content_top + 40.0, w - 52.0, 16.0),
                COPY_DIALOG_COMPLETED,
                10.2,
                palette.text_secondary.to_draw2d(),
            ));
        }
        RecoveryDialogState::Failed(notice) => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(14.0, content_top, w - 28.0, 74.0),
                radii: [6.0; 4],
                fill: palette.status_critical_soft.to_draw2d(),
                stroke: palette.status_critical.to_draw2d(),
                stroke_width: 1.4,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(26.0, content_top + 14.0, w - 52.0, 18.0),
                notice.message.clone(),
                11.2,
                palette.text_primary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(26.0, content_top + 40.0, w - 52.0, 16.0),
                COPY_DIALOG_FAILED,
                10.2,
                palette.text_secondary.to_draw2d(),
            ));
        }
        RecoveryDialogState::Hidden
        | RecoveryDialogState::Scanning
        | RecoveryDialogState::ApplyingAction(_) => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(14.0, content_top, w - 28.0, 56.0),
                radii: [6.0; 4],
                fill: palette.card_bg.to_draw2d(),
                stroke: palette.border_subtle.to_draw2d(),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(26.0, content_top + 18.0, w - 52.0, 18.0),
                header_title,
                11.0,
                palette.text_secondary.to_draw2d(),
            ));
        }
    }

    cmds
}

pub fn build_recovery_dialog_section(
    fsm: &RecoveryDialogFsm,
    palette: CrashRecoveryPalette,
    canvas_size: Vec2,
    compact: bool,
    view: &mut ViewBuilder<'_>,
) {
    let cmds = build_recovery_dialog_commands(fsm, palette, canvas_size, compact);
    view.canvas_draw_list(KEY_RECOVERY_DIALOG_CANVAS, Some(canvas_size), cmds);
    view.declare_semantic(
        KEY_RECOVERY_DIALOG_CANVAS,
        Role::Group,
        COPY_ACC_DIALOG_CANVAS,
    );

    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(8.0);
    view.container(KEY_RECOVERY_ACTION_ROW, row_desc, |row| match fsm.state() {
        RecoveryDialogState::Prompting(_) => {
            if fsm.pending_discard_confirmation().is_some() {
                let confirm_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_CONFIRM_DISCARD)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_ACTION_CONFIRM_DISCARD);
                row.button_action(
                    KEY_RECOVERY_BTN_CONFIRM_DISCARD,
                    confirm_btn,
                    CrashRecoveryUiAction::ConfirmIgnoreAndClean,
                );
                let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_CANCEL_DISCARD)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACTION_CANCEL_DISCARD);
                row.button_action(
                    KEY_RECOVERY_BTN_CANCEL_DISCARD,
                    cancel_btn,
                    CrashRecoveryUiAction::CancelIgnoreAndClean,
                );
            } else {
                let restore_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_RESTORE_LATEST)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_ACTION_RESTORE_LATEST);
                row.button_action(
                    KEY_RECOVERY_BTN_RESTORE,
                    restore_btn,
                    CrashRecoveryUiAction::TriggerRestoreLatest,
                );

                let copy_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_SAVE_AS_COPY)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACTION_SAVE_AS_COPY);
                row.button_action(
                    KEY_RECOVERY_BTN_SAVE_COPY,
                    copy_btn,
                    CrashRecoveryUiAction::TriggerSaveAsCopy,
                );

                let diag_label = if fsm.is_diagnostic_drawer_open() {
                    COPY_ACTION_HIDE_DIAGNOSTICS
                } else {
                    COPY_ACTION_INSPECT_DIAGNOSTICS
                };
                let diag_btn = ButtonDesc::new(Rect::ZERO, diag_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(diag_label);
                row.button_action(
                    KEY_RECOVERY_BTN_DIAGNOSTICS,
                    diag_btn,
                    CrashRecoveryUiAction::ToggleDiagnostics,
                );

                let discard_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_IGNORE_AND_CLEAN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACTION_IGNORE_AND_CLEAN);
                row.button_action(
                    KEY_RECOVERY_BTN_DISCARD,
                    discard_btn,
                    CrashRecoveryUiAction::RequestIgnoreAndClean,
                );
            }
        }
        RecoveryDialogState::Failed(_) => {
            let retry_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_RETRY_RECOVERY)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACTION_RETRY_RECOVERY);
            row.button_action(
                KEY_RECOVERY_BTN_RETRY,
                retry_btn,
                CrashRecoveryUiAction::RetryFromFailure,
            );
            let skip_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_SAFE_SKIP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACTION_SAFE_SKIP);
            row.button_action(
                KEY_RECOVERY_BTN_SAFE_SKIP,
                skip_btn,
                CrashRecoveryUiAction::SafeSkipRecovery,
            );
        }
        RecoveryDialogState::Completed(_) => {
            let close_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_CLOSE_DIALOG)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACTION_CLOSE_DIALOG);
            row.button_action(
                KEY_RECOVERY_BTN_CLOSE,
                close_btn,
                CrashRecoveryUiAction::CloseDialog,
            );
        }
        RecoveryDialogState::Hidden
        | RecoveryDialogState::Scanning
        | RecoveryDialogState::ApplyingAction(_) => {
            let skip_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_SAFE_SKIP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACTION_SAFE_SKIP);
            row.button_action(
                KEY_RECOVERY_BTN_SAFE_SKIP,
                skip_btn,
                CrashRecoveryUiAction::SafeSkipRecovery,
            );
        }
    });
}
