pub mod copy;
pub mod dialog_fsm;
pub mod export_progress;
pub mod memory_hud;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role, TextStyle,
    ViewBuilder,
};
use unbound_ui::theme::Token;

pub use crate::views::crash_recovery_ui::copy::UI_COPY_CATALOG;
pub use crate::views::crash_recovery_ui::dialog_fsm::{
    CorruptFrameDiagnostic, CorruptFrameReason, PendingDiscardConfirmation, RecoveryDialogEvent,
    RecoveryDialogFsm, RecoveryDialogState, RecoveryErrorKind, RecoveryErrorNotice,
    RecoveryFsmEffect, RecoverySessionCard, RecoverySummary, RecoveryTransitionError,
    RecoveryUserChoice, WalIntegrityLevel, build_recovery_dialog_commands,
    build_recovery_dialog_section,
};
pub use crate::views::crash_recovery_ui::export_progress::{
    DiskPreflightStatus, ExportCompletionReport, ExportStage, StemExportProgressItem,
    StemExportStatus, StreamingExportMonitorState, build_export_monitor_commands,
    build_export_monitor_section,
};
pub use crate::views::crash_recovery_ui::memory_hud::{
    MemoryBudgetHudState, MemoryPressureLevel, MemoryReleaseCommand, MemoryReleaseResult,
    build_memory_hud_commands, build_memory_hud_section,
};
pub use crate::views::crash_recovery_ui::state::{
    CRASH_RECOVERY_MAX_FRAME_PRIMITIVES, CrashRecoveryPalette, CrashRecoveryUiAction,
    CrashRecoveryViewportMetrics, CrashRecoveryWorkspaceState, KEY_RECOVERY_HEADER,
    KEY_RECOVERY_LOWER_ROW, KEY_RECOVERY_ROOT, crash_recovery_key, indexed_recovery_key,
    lerp_rgba8,
};

#[must_use]
pub fn count_full_frame_primitives(
    state: &CrashRecoveryWorkspaceState,
    metrics: CrashRecoveryViewportMetrics,
) -> usize {
    let palette = CrashRecoveryPalette::from_theme(state.theme_id);
    let dialog_cmds = build_recovery_dialog_commands(
        &state.dialog_fsm,
        palette,
        metrics.dialog_canvas_size,
        metrics.compact,
    );
    let memory_cmds = build_memory_hud_commands(
        &state.memory_hud,
        palette,
        metrics.memory_canvas_size,
        metrics.compact,
    );
    let export_cmds = build_export_monitor_commands(
        &state.export_monitor,
        palette,
        metrics.export_canvas_size,
        metrics.compact,
    );
    dialog_cmds.len() + memory_cmds.len() + export_cmds.len()
}

pub fn build_crash_recovery_workspace_view(
    state: &CrashRecoveryWorkspaceState,
    metrics: CrashRecoveryViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let palette = CrashRecoveryPalette::from_theme(state.theme_id);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(14.0, 10.0, 14.0, 10.0))
        .gap(8.0);
    view.container(KEY_RECOVERY_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(2.0);
        root.container(KEY_RECOVERY_HEADER, header_desc, |hdr| {
            hdr.text(
                KEY_RECOVERY_HEADER ^ 1,
                copy::COPY_WORKSPACE_TITLE,
                TextStyle::sized(15.0),
            );
            hdr.text(
                KEY_RECOVERY_HEADER ^ 2,
                copy::COPY_WORKSPACE_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });

        build_recovery_dialog_section(
            &state.dialog_fsm,
            palette,
            metrics.dialog_canvas_size,
            metrics.compact,
            root,
        );

        let lower_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        root.container(KEY_RECOVERY_LOWER_ROW, lower_row_desc, |row| {
            build_memory_hud_section(
                &state.memory_hud,
                palette,
                metrics.memory_canvas_size,
                metrics.compact,
                row,
            );
            build_export_monitor_section(
                &state.export_monitor,
                palette,
                metrics.export_canvas_size,
                metrics.compact,
                row,
            );
        });

        root.declare_semantic(
            KEY_RECOVERY_ROOT,
            Role::Group,
            copy::COPY_ACC_WORKSPACE_ROOT,
        );
    });
}

pub struct CrashRecoveryHarnessApp {
    pub initial_state: CrashRecoveryWorkspaceState,
    pub metrics: CrashRecoveryViewportMetrics,
}

impl CrashRecoveryHarnessApp {
    #[must_use]
    pub fn new(
        state: CrashRecoveryWorkspaceState,
        width: f32,
        height: f32,
        scale_factor: f32,
    ) -> Self {
        Self {
            initial_state: state,
            metrics: CrashRecoveryViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for CrashRecoveryHarnessApp {
    type State = CrashRecoveryWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<CrashRecoveryUiAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_crash_recovery_workspace_view(state, self.metrics, builder);
    }
}
