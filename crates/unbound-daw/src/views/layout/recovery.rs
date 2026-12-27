use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::autosave::{RecoveryAction, RecoveryCandidate};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::layout::{
    HiDpiLayoutMetrics, KEY_RECOVERY_BANNER, KEY_RECOVERY_DISCARD_BTN,
    KEY_RECOVERY_KEEP_BACKUP_BTN, KEY_RECOVERY_RESTORE_BTN, elide_middle_preserving_extension,
};
use crate::views::viewmodel::WorkspaceAction;

pub const RECOVERY_BANNER_NARROW_WIDTH_PX: f32 = 1100.0;
pub const RECOVERY_BANNER_BUTTON_GAP_PX: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryBannerLayoutMode {
    WideSingleRow,
    NarrowTwoRow,
}

pub fn compute_recovery_banner_layout(
    viewport_width: f32,
    scale_factor: f32,
) -> (RecoveryBannerLayoutMode, f32, usize) {
    let metrics = HiDpiLayoutMetrics::for_scale(scale_factor);
    let logical_w = if viewport_width.is_finite() && viewport_width > 0.0 {
        viewport_width
    } else {
        1280.0
    };
    let mode = if logical_w < RECOVERY_BANNER_NARROW_WIDTH_PX {
        RecoveryBannerLayoutMode::NarrowTwoRow
    } else {
        RecoveryBannerLayoutMode::WideSingleRow
    };
    let max_name_chars = match mode {
        RecoveryBannerLayoutMode::WideSingleRow => {
            (((logical_w - 460.0).max(160.0)) / 9.0).floor() as usize
        }
        RecoveryBannerLayoutMode::NarrowTwoRow => {
            (((logical_w - 180.0).max(140.0)) / 8.5).floor() as usize
        }
    }
    .clamp(16, 48);
    (
        mode,
        metrics
            .recovery_button_gap_px
            .max(RECOVERY_BANNER_BUTTON_GAP_PX),
        max_name_chars,
    )
}

pub fn format_recovery_timestamp_label(saved_at_unix_ms: u64) -> String {
    let total_secs = saved_at_unix_ms / 1_000;
    let hours = (total_secs / 3_600) % 24;
    let mins = (total_secs / 60) % 60;
    format!("{hours:02}:{mins:02}")
}

pub fn build_recovery_banner(candidate: &RecoveryCandidate, view: &mut ViewBuilder<'_>) {
    build_recovery_banner_for_viewport(candidate, 1280.0, true, view);
}

pub fn build_recovery_banner_for_viewport(
    candidate: &RecoveryCandidate,
    viewport_width: f32,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let (layout_mode, button_gap, max_name_chars) =
        compute_recovery_banner_layout(viewport_width, 1.0);
    let time_label = format_recovery_timestamp_label(candidate.saved_at_unix_ms);
    let display_name = elide_middle_preserving_extension(&candidate.project_name, max_name_chars);
    let text = format!("检测到未保存的工程快照 · {display_name}（{time_label}）");
    let fill_token = if is_dark {
        Token::WARNING_SOFT
    } else {
        Token::SURFACE_RAISED
    };

    match layout_mode {
        RecoveryBannerLayoutMode::WideSingleRow => {
            let banner_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .fill(fill_token.raw())
                .gap(button_gap);
            view.container(KEY_RECOVERY_BANNER, banner_desc, |row| {
                let msg_wrap = RawNodeDesc::container().flex_grow(1.0);
                row.container(ui_key!("daw_recovery_msg_wrap"), msg_wrap, |mw| {
                    mw.text(ui_key!("daw_recovery_msg"), text, TextStyle::sized(12.0));
                });
                build_recovery_action_buttons(button_gap, row);
            });
        }
        RecoveryBannerLayoutMode::NarrowTwoRow => {
            let banner_desc = RawNodeDesc::container()
                .width(Dim::percent(100.0))
                .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
                .fill(fill_token.raw())
                .gap(4.0);
            view.container(KEY_RECOVERY_BANNER, banner_desc, |col| {
                col.text(ui_key!("daw_recovery_msg"), text, TextStyle::sized(12.0));
                build_recovery_action_buttons(button_gap, col);
            });
        }
    }
}

fn build_recovery_action_buttons(button_gap: f32, view: &mut ViewBuilder<'_>) {
    let actions_desc = RawNodeDesc::container().row().gap(button_gap);
    view.container(ui_key!("daw_recovery_actions"), actions_desc, |row| {
        let restore_btn = ButtonDesc::new(Rect::ZERO, "立即恢复")
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name("立即恢复自动保存的工程快照");
        row.button_action(
            KEY_RECOVERY_RESTORE_BTN,
            restore_btn,
            WorkspaceAction::TriggerRecoveryAction(RecoveryAction::Recover),
        );

        let keep_btn = ButtonDesc::new(Rect::ZERO, "保留备份")
            .with_variant(ButtonVariant::Secondary)
            .compact()
            .with_accessible_name("保留自动保存备份并新建空白工程");
        row.button_action(
            KEY_RECOVERY_KEEP_BACKUP_BTN,
            keep_btn,
            WorkspaceAction::TriggerRecoveryAction(RecoveryAction::KeepBackup),
        );

        let discard_btn = ButtonDesc::new(Rect::ZERO, "忽略")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("忽略并清理自动保存快照");
        row.button_action(
            KEY_RECOVERY_DISCARD_BTN,
            discard_btn,
            WorkspaceAction::TriggerRecoveryAction(RecoveryAction::Discard),
        );
    });
}
