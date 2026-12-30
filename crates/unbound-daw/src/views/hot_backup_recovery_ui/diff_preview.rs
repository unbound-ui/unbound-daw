use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::hot_backup_recovery_ui::copy::{
    COPY_BTN_CANCEL_BACK, COPY_BTN_CONFIRM_EXEC, COPY_BTN_KEEP_ORIGINAL, COPY_BTN_RESTORE_SELECTED,
    COPY_BTN_SAVE_NEW_COPY, COPY_DIFF_CORRUPTED_NOTICE, COPY_DIFF_EMPTY,
    COPY_DIFF_METRIC_ADDED_CLIPS, COPY_DIFF_METRIC_ADDED_TRACKS, COPY_DIFF_METRIC_AUTOMATION,
    COPY_DIFF_METRIC_ETA, COPY_DIFF_METRIC_MODIFIED_TRACKS, COPY_DIFF_METRIC_RESCUED_OPS,
    COPY_DIFF_PROTECTED_NOTICE, COPY_DIFF_TITLE, COPY_PHASE_RESTORING, format_payload_size_zh,
    format_restore_eta_zh, integrity_badge_copy, modal_copy_for_operation,
};
use crate::views::hot_backup_recovery_ui::state::{
    HotBackupRecoveryWizardState, HotBackupSlotIntegrity, RecoveryWizardPhase,
};
use crate::views::hot_backup_recovery_ui::theme_bridge::HotBackupRecoveryColors;
use crate::views::studio_theme::palette::Rgba8;

fn integrity_color(integrity: HotBackupSlotIntegrity, colors: &HotBackupRecoveryColors) -> Rgba8 {
    match integrity {
        HotBackupSlotIntegrity::VerifiedIntact => colors.status_success,
        HotBackupSlotIntegrity::TailTruncatedRecovered => colors.status_warning,
        HotBackupSlotIntegrity::CorruptedRejected => colors.status_error,
    }
}

pub fn push_diff_preview_commands(
    state: &HotBackupRecoveryWizardState,
    rect: Rect,
    colors: &HotBackupRecoveryColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.card_bg),
        stroke: HotBackupRecoveryColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 240.0, 18.0),
        COPY_DIFF_TITLE,
        13.0,
        HotBackupRecoveryColors::draw2d(colors.text_primary),
    ));

    let Some(slot) = state.selected_slot() else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + 44.0,
                rect.size.x - 28.0,
                18.0,
            ),
            COPY_DIFF_EMPTY,
            11.0,
            HotBackupRecoveryColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start;
    };

    let badge_color = integrity_color(slot.integrity, colors);
    let badge_w = 112.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            rect.origin.x + rect.size.x - badge_w - 14.0,
            rect.origin.y + 8.0,
            badge_w,
            22.0,
        ),
        radii: [5.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.overlay_bg),
        stroke: HotBackupRecoveryColors::draw2d(badge_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - badge_w - 8.0,
            rect.origin.y + 11.0,
            badge_w - 12.0,
            16.0,
        ),
        integrity_badge_copy(slot.integrity),
        10.0,
        HotBackupRecoveryColors::draw2d(badge_color),
    ));

    let header_meta = format!(
        "{} · {} · {} · 对照上次手动保存（{}）",
        slot.label_zh,
        slot.timestamp_zh,
        format_payload_size_zh(slot.payload_bytes),
        slot.diff.last_manual_save_zh
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 34.0,
            rect.size.x - 28.0,
            16.0,
        ),
        header_meta,
        10.5,
        HotBackupRecoveryColors::draw2d(colors.text_secondary),
    ));

    let inner_x = rect.origin.x + 14.0;
    let inner_w = (rect.size.x - 28.0).max(220.0);
    let notice_rect = Rect::new(inner_x, rect.origin.y + 56.0, inner_w, 30.0);
    let notice_accent = if slot.integrity.is_restorable() {
        colors.status_success
    } else {
        colors.status_error
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: notice_rect,
        radii: [6.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.overlay_bg),
        stroke: HotBackupRecoveryColors::draw2d(notice_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            notice_rect.origin.x + 10.0,
            notice_rect.origin.y + 7.0,
            inner_w - 20.0,
            16.0,
        ),
        if slot.integrity.is_restorable() {
            COPY_DIFF_PROTECTED_NOTICE
        } else {
            COPY_DIFF_CORRUPTED_NOTICE
        },
        10.5,
        HotBackupRecoveryColors::draw2d(notice_accent),
    ));

    let auto_delta_str = if slot.diff.automation_points_delta >= 0 {
        format!("+{} 个", slot.diff.automation_points_delta)
    } else {
        format!("{} 个", slot.diff.automation_points_delta)
    };
    let rows = [
        (
            COPY_DIFF_METRIC_ADDED_TRACKS,
            format!("+{} 轨", slot.diff.added_tracks),
        ),
        (
            COPY_DIFF_METRIC_MODIFIED_TRACKS,
            format!("{} 轨", slot.diff.modified_tracks),
        ),
        (
            COPY_DIFF_METRIC_ADDED_CLIPS,
            format!("+{} 个", slot.diff.added_clips),
        ),
        (
            COPY_DIFF_METRIC_RESCUED_OPS,
            format!("{} 步", slot.diff.rescued_operations),
        ),
        (COPY_DIFF_METRIC_AUTOMATION, auto_delta_str),
        (
            COPY_DIFF_METRIC_ETA,
            format_restore_eta_zh(slot.diff.estimated_restore_ms),
        ),
    ];

    let rows_top = rect.origin.y + 96.0;
    for (idx, (label, value)) in rows.iter().enumerate() {
        let row_y = rows_top + (idx as f32) * 28.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(inner_x, row_y, inner_w, 24.0),
            radii: [4.0; 4],
            fill: HotBackupRecoveryColors::draw2d(colors.panel_bg),
            stroke: HotBackupRecoveryColors::draw2d(colors.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 10.0, row_y + 4.0, inner_w * 0.56, 16.0),
            *label,
            11.0,
            HotBackupRecoveryColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + inner_w * 0.60, row_y + 4.0, inner_w * 0.36, 16.0),
            value.clone(),
            11.0,
            HotBackupRecoveryColors::draw2d(if slot.integrity.is_restorable() {
                colors.text_primary
            } else {
                colors.text_disabled
            }),
        ));
    }

    let btn_gap = 8.0;
    let btn_w = ((inner_w - btn_gap * 2.0) / 3.0).max(88.0);
    let btn_h = 32.0;
    let btn_y = (rect.origin.y + rect.size.y - btn_h - 14.0).max(rows_top + 176.0);
    let restorable = slot.integrity.is_restorable();

    let buttons = [
        (
            COPY_BTN_RESTORE_SELECTED,
            if restorable {
                colors.accent_primary
            } else {
                colors.panel_bg
            },
            if restorable {
                colors.text_on_accent
            } else {
                colors.text_disabled
            },
            if restorable {
                colors.accent_primary
            } else {
                colors.border_subtle
            },
            state.focus_index == 1,
        ),
        (
            COPY_BTN_SAVE_NEW_COPY,
            colors.panel_bg,
            if restorable {
                colors.text_primary
            } else {
                colors.text_disabled
            },
            if restorable {
                colors.control_border
            } else {
                colors.border_subtle
            },
            state.focus_index == 2,
        ),
        (
            COPY_BTN_KEEP_ORIGINAL,
            colors.panel_bg,
            colors.status_warning,
            colors.status_warning,
            state.focus_index == 3,
        ),
    ];

    for (idx, (label, fill, text_color, base_stroke, focused)) in buttons.iter().enumerate() {
        let bx = inner_x + (idx as f32) * (btn_w + btn_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, btn_y, btn_w, btn_h),
            radii: [6.0; 4],
            fill: HotBackupRecoveryColors::draw2d(*fill),
            stroke: HotBackupRecoveryColors::draw2d(if *focused {
                colors.focus_ring
            } else {
                *base_stroke
            }),
            stroke_width: if *focused { 2.0 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 8.0, btn_y + 8.0, btn_w - 16.0, 16.0),
            *label,
            11.0,
            HotBackupRecoveryColors::draw2d(*text_color),
        ));
    }

    cmds.len() - start
}

pub fn push_confirm_modal_commands(
    state: &HotBackupRecoveryWizardState,
    rect: Rect,
    colors: &HotBackupRecoveryColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    match state.phase {
        RecoveryWizardPhase::ConfirmingAction(op) => {
            let (title, desc) = modal_copy_for_operation(op);
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [10.0; 4],
                fill: HotBackupRecoveryColors::draw2d(colors.overlay_bg),
                stroke: HotBackupRecoveryColors::draw2d(colors.status_warning),
                stroke_width: 2.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 18.0,
                    rect.origin.y + 16.0,
                    rect.size.x - 36.0,
                    20.0,
                ),
                title,
                13.5,
                HotBackupRecoveryColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 18.0,
                    rect.origin.y + 48.0,
                    rect.size.x - 36.0,
                    44.0,
                ),
                desc,
                11.5,
                HotBackupRecoveryColors::draw2d(colors.text_secondary),
            ));

            let btn_w = 136.0;
            let btn_h = 32.0;
            let btn_y = rect.origin.y + rect.size.y - btn_h - 18.0;
            let confirm_x = rect.origin.x + rect.size.x - btn_w * 2.0 - 28.0;
            let cancel_x = rect.origin.x + rect.size.x - btn_w - 18.0;

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(confirm_x, btn_y, btn_w, btn_h),
                radii: [6.0; 4],
                fill: HotBackupRecoveryColors::draw2d(colors.accent_primary),
                stroke: HotBackupRecoveryColors::draw2d(if state.focus_index != 4 {
                    colors.focus_ring
                } else {
                    colors.accent_primary
                }),
                stroke_width: if state.focus_index != 4 { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(confirm_x + 16.0, btn_y + 8.0, btn_w - 32.0, 16.0),
                COPY_BTN_CONFIRM_EXEC,
                11.5,
                HotBackupRecoveryColors::draw2d(colors.text_on_accent),
            ));

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(cancel_x, btn_y, btn_w, btn_h),
                radii: [6.0; 4],
                fill: HotBackupRecoveryColors::draw2d(colors.panel_bg),
                stroke: HotBackupRecoveryColors::draw2d(if state.focus_index == 4 {
                    colors.focus_ring
                } else {
                    colors.control_border
                }),
                stroke_width: if state.focus_index == 4 { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(cancel_x + 16.0, btn_y + 8.0, btn_w - 32.0, 16.0),
                COPY_BTN_CANCEL_BACK,
                11.5,
                HotBackupRecoveryColors::draw2d(colors.text_primary),
            ));
        }
        RecoveryWizardPhase::Restoring => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [10.0; 4],
                fill: HotBackupRecoveryColors::draw2d(colors.overlay_bg),
                stroke: HotBackupRecoveryColors::draw2d(colors.accent_primary),
                stroke_width: 2.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 18.0,
                    rect.origin.y + 24.0,
                    rect.size.x - 36.0,
                    22.0,
                ),
                COPY_PHASE_RESTORING,
                14.0,
                HotBackupRecoveryColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 18.0,
                    rect.origin.y + 60.0,
                    rect.size.x - 36.0,
                    24.0,
                ),
                state.status_message,
                11.5,
                HotBackupRecoveryColors::draw2d(colors.text_secondary),
            ));
        }
        _ => {}
    }

    cmds.len() - start
}
