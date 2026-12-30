use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::hot_backup_recovery_ui::copy::{
    COPY_TIMELINE_EMPTY, COPY_TIMELINE_FILTER_ALL, COPY_TIMELINE_FILTER_RESTORABLE,
    COPY_TIMELINE_TITLE, format_payload_size_zh, integrity_badge_copy,
};
use crate::views::hot_backup_recovery_ui::state::{
    HotBackupRecoveryWizardState, HotBackupSlotIntegrity,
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

pub fn push_timeline_list_commands(
    state: &HotBackupRecoveryWizardState,
    rect: Rect,
    colors: &HotBackupRecoveryColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let list_focused = state.focus_index == 0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.card_bg),
        stroke: HotBackupRecoveryColors::draw2d(if list_focused {
            colors.focus_ring
        } else {
            colors.border_subtle
        }),
        stroke_width: if list_focused { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 10.0,
            (rect.size.x - 140.0).max(120.0),
            18.0,
        ),
        COPY_TIMELINE_TITLE,
        12.0,
        HotBackupRecoveryColors::draw2d(colors.text_primary),
    ));

    let filter_rect = Rect::new(
        rect.origin.x + rect.size.x - 122.0,
        rect.origin.y + 8.0,
        110.0,
        22.0,
    );
    let filter_focused = state.focus_index == 4;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: filter_rect,
        radii: [5.0; 4],
        fill: HotBackupRecoveryColors::draw2d(if state.only_restorable {
            colors.selection_fill
        } else {
            colors.panel_bg
        }),
        stroke: HotBackupRecoveryColors::draw2d(if filter_focused {
            colors.focus_ring
        } else if state.only_restorable {
            colors.selection_border
        } else {
            colors.control_border
        }),
        stroke_width: if filter_focused { 1.5 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            filter_rect.origin.x + 6.0,
            filter_rect.origin.y + 4.0,
            98.0,
            14.0,
        ),
        if state.only_restorable {
            COPY_TIMELINE_FILTER_RESTORABLE
        } else {
            COPY_TIMELINE_FILTER_ALL
        },
        10.0,
        HotBackupRecoveryColors::draw2d(colors.text_primary),
    ));

    let summary_text = format!(
        "可恢复 {} 个 · 已隔离损坏 {} 个",
        state.restorable_count(),
        state.corrupted_count()
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 30.0,
            rect.size.x - 24.0,
            14.0,
        ),
        summary_text,
        10.0,
        HotBackupRecoveryColors::draw2d(colors.text_secondary),
    ));

    let visible = state.visible_slots();
    if visible.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 56.0,
                rect.size.x - 24.0,
                18.0,
            ),
            COPY_TIMELINE_EMPTY,
            11.0,
            HotBackupRecoveryColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start;
    }

    let list_top = rect.origin.y + 50.0;
    let avail_h = (rect.size.y - 60.0).max(160.0);
    let slot_count = visible.len();
    let row_gap = 4.0;
    let max_row_h = ((avail_h - row_gap * (slot_count.saturating_sub(1) as f32))
        / (slot_count as f32))
        .clamp(28.0, 48.0);
    let compact = max_row_h < 38.0;
    let row_w = (rect.size.x - 20.0).max(160.0);

    for (idx, slot) in visible.iter().enumerate() {
        let row_y = list_top + (idx as f32) * (max_row_h + row_gap);
        if row_y + max_row_h > rect.origin.y + rect.size.y - 6.0 {
            break;
        }
        let selected = state.selected_slot_index == Some(slot.slot_index);
        let badge_color = integrity_color(slot.integrity, colors);
        let row_fill = if selected {
            colors.selection_fill
        } else {
            colors.panel_bg
        };
        let row_stroke = if selected {
            colors.selection_border
        } else {
            colors.divider
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 10.0, row_y, row_w, max_row_h),
            radii: [5.0; 4],
            fill: HotBackupRecoveryColors::draw2d(row_fill),
            stroke: HotBackupRecoveryColors::draw2d(row_stroke),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let badge_w = 96.0;
        let text_w = (row_w - badge_w - 22.0).max(80.0);
        let header_line = format!("{} · {}", slot.label_zh, slot.timestamp_zh);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 18.0,
                row_y + if compact { 4.0 } else { 6.0 },
                text_w,
                14.0,
            ),
            header_line,
            if compact { 10.0 } else { 11.0 },
            HotBackupRecoveryColors::draw2d(if slot.integrity.is_restorable() {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));

        if !compact {
            let meta_line = format!(
                "操作区间 {}–{} · {}",
                slot.tx_lsn_start,
                slot.tx_lsn_end,
                format_payload_size_zh(slot.payload_bytes)
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 18.0, row_y + 23.0, text_w, 13.0),
                meta_line,
                9.5,
                HotBackupRecoveryColors::draw2d(colors.text_secondary),
            ));
        }

        let badge_x = rect.origin.x + 10.0 + row_w - badge_w - 6.0;
        let badge_y = row_y + (max_row_h - 18.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(badge_x, badge_y, badge_w, 18.0),
            radii: [4.0; 4],
            fill: HotBackupRecoveryColors::draw2d(colors.overlay_bg),
            stroke: HotBackupRecoveryColors::draw2d(badge_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x + 4.0, badge_y + 2.0, badge_w - 8.0, 14.0),
            integrity_badge_copy(slot.integrity),
            9.5,
            HotBackupRecoveryColors::draw2d(badge_color),
        ));
    }

    cmds.len() - start
}
