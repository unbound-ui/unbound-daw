pub mod copy;
pub mod diff_preview;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod timeline_list;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::hot_backup_recovery_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::hot_backup_recovery_ui::render::render_hot_backup_recovery_with_stats;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    CERT_W4_RESERVED_MAX_PRIMITIVES, CERT_W4_W5_COMBINED_MAX_PRIMITIVES, Draw2dContext, Draw2dRect,
    FOCUS_RING_SLOTS, HOT_BACKUP_RECOVERY_MAX_PRIMITIVES, HotBackupRecoveryAction,
    HotBackupRecoveryLayoutMetrics, HotBackupRecoveryRenderStats, HotBackupRecoveryWizardState,
    HotBackupSlotIntegrity, HotBackupSlotItemVm, MAX_HOT_BACKUP_SLOTS, PendingRecoveryOperation,
    RecoveryOutcome, RecoveryWizardPhase, SlotDiffPreviewVm, apply_hot_backup_recovery_action,
};
pub use theme_bridge::HotBackupRecoveryColors;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_HOT_BACKUP_RECOVERY_ROOT: u64 = canvas_key("daw_hot_backup_recovery_root");
pub const KEY_HOT_BACKUP_RECOVERY_CANVAS: u64 = canvas_key("daw_hot_backup_recovery_canvas");

pub struct HotBackupRecoveryView;

impl HotBackupRecoveryView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &HotBackupRecoveryWizardState,
    ) -> HotBackupRecoveryRenderStats {
        render_hot_backup_recovery_with_stats(ctx, rect, theme, state)
    }
}

#[must_use]
pub fn build_hot_backup_recovery_commands(
    state: &HotBackupRecoveryWizardState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);
    let _ = HotBackupRecoveryView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_hot_backup_recovery_view(
    state: &HotBackupRecoveryWizardState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = HotBackupRecoveryColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = HotBackupRecoveryView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_HOT_BACKUP_RECOVERY_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_HOT_BACKUP_RECOVERY_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_HOT_BACKUP_RECOVERY_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_HOT_BACKUP_RECOVERY_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
