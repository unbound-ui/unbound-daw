use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::master_delivery_console_ui::copy::{
    COPY_ACTION_APPROVED_HINT, COPY_ACTION_BLOCKED_HINT, COPY_BTN_APPROVE, COPY_BTN_NEXT_PAGE,
    COPY_BTN_PREV_PAGE, COPY_BTN_RECHECK, COPY_BTN_REQUEST_CHANGES, COPY_BTN_SUBMIT_QC,
    COPY_BTN_THEME_CYCLE, COPY_BTN_TOGGLE_DETAILS, COPY_CLIP_TAG, COPY_COL_DYNAMICS,
    COPY_COL_FORMAT, COPY_COL_INDEX, COPY_COL_LOUDNESS, COPY_COL_SILENCE, COPY_COL_SPEC,
    COPY_COL_STATUS, COPY_COL_TITLE, COPY_DETAIL_EMPTY, COPY_DETAIL_TITLE, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_PASSED_TAG, COPY_SUMMARY_BLOCKED_BADGE, COPY_SUMMARY_READY_BADGE,
    COPY_TABLE_EMPTY, filter_label_zh, format_dc_offset_zh, format_label_zh, format_lra_zh,
    format_lufs_dbtp_zh, format_page_indicator_zh, format_sample_spec_zh, format_silence_window_zh,
    format_summary_counts_zh, severity_label_zh, sign_off_state_label_zh,
};
use crate::views::master_delivery_console_ui::layout::compute_master_delivery_layout;
use crate::views::master_delivery_console_ui::state::{
    MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES, MasterDeliveryConsoleState, MasterSignOffState,
    QcFilterMode, QcIssueSeverity,
};
use crate::views::master_delivery_console_ui::theme_bridge::MasterDeliveryColors;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterDeliveryRenderStats {
    pub background_primitives: usize,
    pub header_primitives: usize,
    pub table_primitives: usize,
    pub detail_action_primitives: usize,
    pub total_primitives: usize,
    pub visible_row_count: usize,
    pub budget_ceiling: usize,
}

fn rounded_box(
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    }
}

fn draw_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
) {
    cmds.push(rounded_box(rect, 5.0, fill, stroke, 1.0));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.size.x - 16.0).max(20.0),
            (rect.size.y - 10.0).max(14.0),
        ),
        label,
        11.0,
        text_color,
    ));
}

#[must_use]
pub fn build_master_delivery_console_commands(
    state: &MasterDeliveryConsoleState,
    viewport_size: Vec2,
) -> Vec<Draw2dCommand> {
    build_master_delivery_console_commands_with_stats(state, viewport_size).0
}

#[must_use]
pub fn build_master_delivery_console_commands_with_stats(
    state: &MasterDeliveryConsoleState,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, MasterDeliveryRenderStats) {
    let colors = MasterDeliveryColors::for_theme(state.theme_id);
    let visible_rows = state.visible_rows();
    let layout =
        compute_master_delivery_layout(viewport_size, visible_rows.len(), state.details_expanded);
    let mut cmds = Vec::with_capacity(384);

    let bg_start = cmds.len();
    cmds.push(rounded_box(
        layout.viewport,
        0.0,
        MasterDeliveryColors::draw2d(colors.canvas_bg),
        MasterDeliveryColors::draw2d(colors.canvas_bg),
        0.0,
    ));
    cmds.push(rounded_box(
        layout.panel_rect,
        10.0,
        MasterDeliveryColors::draw2d(colors.panel_bg),
        MasterDeliveryColors::draw2d(colors.border_strong),
        1.0,
    ));
    let background_primitives = cmds.len() - bg_start;

    let hdr_start = cmds.len();
    cmds.push(rounded_box(
        layout.header_rect,
        8.0,
        MasterDeliveryColors::draw2d(colors.card_bg),
        MasterDeliveryColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 10.0,
            260.0,
            22.0,
        ),
        COPY_PANEL_TITLE,
        15.0,
        MasterDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 34.0,
            320.0,
            18.0,
        ),
        COPY_PANEL_SUBTITLE,
        11.0,
        MasterDeliveryColors::draw2d(colors.text_secondary),
    ));

    let (state_bg, state_fg) = match state.sign_off_state {
        MasterSignOffState::ApprovedForRelease => {
            (colors.status_success_soft, colors.status_success)
        }
        MasterSignOffState::ChangesRequired => (colors.status_error_soft, colors.status_error),
        MasterSignOffState::PendingQc => (colors.status_warning_soft, colors.status_warning),
        MasterSignOffState::Draft | MasterSignOffState::Superseded => {
            (colors.overlay_bg, colors.text_secondary)
        }
    };
    cmds.push(rounded_box(
        layout.state_badge_rect,
        5.0,
        MasterDeliveryColors::draw2d(state_bg),
        MasterDeliveryColors::draw2d(state_fg),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.state_badge_rect.origin.x + 10.0,
            layout.state_badge_rect.origin.y + 7.0,
            (layout.state_badge_rect.size.x - 20.0).max(20.0),
            18.0,
        ),
        sign_off_state_label_zh(state.sign_off_state),
        11.0,
        MasterDeliveryColors::draw2d(state_fg),
    ));

    let counts = state.summary_counts();
    let summary_text = format_summary_counts_zh(counts.passed, counts.warning, counts.blocker);
    let summary_accent = if counts.blocker > 0 {
        colors.status_error
    } else if counts.warning > 0 {
        colors.status_warning
    } else {
        colors.status_success
    };
    cmds.push(rounded_box(
        layout.summary_badge_rect,
        5.0,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(summary_accent),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.summary_badge_rect.origin.x + 10.0,
            layout.summary_badge_rect.origin.y + 7.0,
            (layout.summary_badge_rect.size.x - 20.0).max(20.0),
            18.0,
        ),
        summary_text,
        11.0,
        MasterDeliveryColors::draw2d(colors.text_primary),
    ));

    draw_button(
        &mut cmds,
        layout.theme_btn_rect,
        COPY_BTN_THEME_CYCLE,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(colors.control_border),
        MasterDeliveryColors::draw2d(colors.text_primary),
    );

    cmds.push(rounded_box(
        layout.filter_bar_rect,
        6.0,
        MasterDeliveryColors::draw2d(colors.card_bg),
        MasterDeliveryColors::draw2d(colors.border_subtle),
        1.0,
    ));
    for (idx, mode) in QcFilterMode::ALL.iter().enumerate() {
        let pill_rect = layout.filter_pills[idx];
        let active = *mode == state.filter_mode;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.overlay_bg
        };
        let stroke = if active {
            colors.accent_primary
        } else {
            colors.control_border
        };
        let fg = if active {
            colors.text_on_accent
        } else {
            colors.text_secondary
        };
        draw_button(
            &mut cmds,
            pill_rect,
            filter_label_zh(*mode),
            MasterDeliveryColors::draw2d(fill),
            MasterDeliveryColors::draw2d(stroke),
            MasterDeliveryColors::draw2d(fg),
        );
    }

    let badge_text = if counts.blocker > 0 {
        COPY_SUMMARY_BLOCKED_BADGE
    } else {
        COPY_SUMMARY_READY_BADGE
    };
    let badge_rect = Rect::new(
        layout.filter_bar_rect.origin.x + layout.filter_bar_rect.size.x - 116.0,
        layout.filter_bar_rect.origin.y + 7.0,
        104.0,
        24.0,
    );
    cmds.push(rounded_box(
        badge_rect,
        4.0,
        MasterDeliveryColors::draw2d_alpha(
            if counts.blocker > 0 {
                colors.status_error_soft
            } else {
                colors.status_success_soft
            },
            220,
        ),
        MasterDeliveryColors::draw2d(if counts.blocker > 0 {
            colors.status_error
        } else {
            colors.status_success
        }),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 5.0,
            88.0,
            16.0,
        ),
        badge_text,
        10.5,
        MasterDeliveryColors::draw2d(if counts.blocker > 0 {
            colors.status_error
        } else {
            colors.status_success
        }),
    ));
    let header_primitives = cmds.len() - hdr_start;

    let tbl_start = cmds.len();
    cmds.push(rounded_box(
        layout.table_rect,
        8.0,
        MasterDeliveryColors::draw2d(colors.card_bg),
        MasterDeliveryColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(rounded_box(
        layout.table_header_rect,
        6.0,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(colors.divider),
        1.0,
    ));

    let col_x = layout.table_header_rect.origin.x;
    let col_w = layout.table_header_rect.size.x;
    let cols = [
        (col_x + 12.0, 0.05 * col_w, COPY_COL_INDEX),
        (col_x + 0.06 * col_w, 0.16 * col_w, COPY_COL_TITLE),
        (col_x + 0.23 * col_w, 0.13 * col_w, COPY_COL_FORMAT),
        (col_x + 0.37 * col_w, 0.15 * col_w, COPY_COL_SPEC),
        (col_x + 0.53 * col_w, 0.15 * col_w, COPY_COL_LOUDNESS),
        (col_x + 0.69 * col_w, 0.11 * col_w, COPY_COL_DYNAMICS),
        (col_x + 0.81 * col_w, 0.10 * col_w, COPY_COL_SILENCE),
        (col_x + 0.91 * col_w, 0.08 * col_w, COPY_COL_STATUS),
    ];
    for (x, w, label) in cols {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                x,
                layout.table_header_rect.origin.y + 8.0,
                w.max(36.0),
                18.0,
            ),
            label,
            10.5,
            MasterDeliveryColors::draw2d(colors.text_secondary),
        ));
    }

    if visible_rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.table_rect.origin.x + 24.0,
                layout.table_rect.origin.y + 72.0,
                (layout.table_rect.size.x - 48.0).max(160.0),
                24.0,
            ),
            COPY_TABLE_EMPTY,
            12.0,
            MasterDeliveryColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (idx, row) in visible_rows.iter().enumerate() {
            let Some(row_rect) = layout.row_rects.get(idx).copied() else {
                break;
            };
            let is_selected = state.selected_track_id.as_deref() == Some(row.track_id.as_str());
            let row_fill = if is_selected {
                colors.selection_fill
            } else {
                colors.panel_bg
            };
            let row_stroke = if is_selected {
                colors.selection_border
            } else {
                colors.border_subtle
            };
            cmds.push(rounded_box(
                row_rect,
                5.0,
                MasterDeliveryColors::draw2d(row_fill),
                MasterDeliveryColors::draw2d(row_stroke),
                if is_selected { 1.5 } else { 0.8 },
            ));

            let text_y = row_rect.origin.y + (row_rect.size.y - 16.0).max(0.0) * 0.5;
            let row_x = row_rect.origin.x;
            let row_w = row_rect.size.x;
            let primary = MasterDeliveryColors::draw2d(colors.text_primary);
            let secondary = MasterDeliveryColors::draw2d(colors.text_secondary);

            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 8.0, text_y, (0.05 * row_w).max(28.0), 16.0),
                format!("{:02}", row.track_number),
                11.0,
                secondary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 0.06 * row_w, text_y, (0.16 * row_w).max(60.0), 16.0),
                row.title.as_str(),
                11.0,
                primary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 0.23 * row_w, text_y, (0.13 * row_w).max(60.0), 16.0),
                format_label_zh(row.format),
                10.5,
                secondary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 0.37 * row_w, text_y, (0.15 * row_w).max(64.0), 16.0),
                format_sample_spec_zh(row.sample_rate_hz, row.bit_depth, row.channel_count),
                10.5,
                secondary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 0.53 * row_w, text_y, (0.15 * row_w).max(64.0), 16.0),
                format_lufs_dbtp_zh(row.integrated_lufs, row.true_peak_dbtp),
                10.5,
                primary,
            ));
            let dyn_text = if row.clipped_samples > 0 {
                format!(
                    "{} {} {}",
                    format_lra_zh(row.lra_lu),
                    COPY_CLIP_TAG,
                    row.clipped_samples
                )
            } else {
                format!(
                    "{} / {}",
                    format_lra_zh(row.lra_lu),
                    format_dc_offset_zh(row.dc_offset_abs)
                )
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 0.69 * row_w, text_y, (0.11 * row_w).max(48.0), 16.0),
                dyn_text,
                10.0,
                secondary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(row_x + 0.81 * row_w, text_y, (0.10 * row_w).max(44.0), 16.0),
                format_silence_window_zh(row.head_silence_ms, row.tail_silence_ms),
                10.0,
                secondary,
            ));

            let (status_bg, status_fg, status_label) = match row.severity {
                QcIssueSeverity::Blocker => (
                    colors.status_error_soft,
                    colors.status_error,
                    severity_label_zh(row.severity),
                ),
                QcIssueSeverity::Warning => (
                    colors.status_warning_soft,
                    colors.status_warning,
                    severity_label_zh(row.severity),
                ),
                QcIssueSeverity::Info => {
                    if row.passed {
                        (
                            colors.status_success_soft,
                            colors.status_success,
                            COPY_PASSED_TAG,
                        )
                    } else {
                        (
                            colors.overlay_bg,
                            colors.text_secondary,
                            severity_label_zh(row.severity),
                        )
                    }
                }
            };
            let pill_rect = Rect::new(
                row_x + 0.91 * row_w,
                row_rect.origin.y + (row_rect.size.y - 20.0).max(0.0) * 0.5,
                (0.08 * row_w).max(42.0),
                20.0,
            );
            cmds.push(rounded_box(
                pill_rect,
                4.0,
                MasterDeliveryColors::draw2d(status_bg),
                MasterDeliveryColors::draw2d(status_fg),
                0.8,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pill_rect.origin.x + 8.0,
                    pill_rect.origin.y + 3.0,
                    (pill_rect.size.x - 12.0).max(24.0),
                    14.0,
                ),
                status_label,
                10.0,
                MasterDeliveryColors::draw2d(status_fg),
            ));
        }
    }

    cmds.push(rounded_box(
        layout.pagination_rect,
        6.0,
        MasterDeliveryColors::draw2d(colors.card_bg),
        MasterDeliveryColors::draw2d(colors.border_subtle),
        1.0,
    ));
    draw_button(
        &mut cmds,
        layout.prev_page_rect,
        COPY_BTN_PREV_PAGE,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(colors.control_border),
        MasterDeliveryColors::draw2d(colors.text_primary),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.page_indicator_rect.origin.x + 8.0,
            layout.page_indicator_rect.origin.y + 6.0,
            (layout.page_indicator_rect.size.x - 16.0).max(40.0),
            16.0,
        ),
        format_page_indicator_zh(state.page_index, state.total_pages()),
        11.0,
        MasterDeliveryColors::draw2d(colors.text_secondary),
    ));
    draw_button(
        &mut cmds,
        layout.next_page_rect,
        COPY_BTN_NEXT_PAGE,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(colors.control_border),
        MasterDeliveryColors::draw2d(colors.text_primary),
    );
    let table_primitives = cmds.len() - tbl_start;

    let det_start = cmds.len();
    cmds.push(rounded_box(
        layout.detail_bar_rect,
        8.0,
        MasterDeliveryColors::draw2d(colors.card_bg),
        MasterDeliveryColors::draw2d(colors.border_subtle),
        1.0,
    ));
    let finding_line = if let Some(item) = state.active_finding() {
        format!(
            "{}：[{}] {}",
            COPY_DETAIL_TITLE,
            severity_label_zh(item.severity),
            item.message_zh
        )
    } else {
        format!("{}：{}", COPY_DETAIL_TITLE, COPY_DETAIL_EMPTY)
    };
    cmds.push(Draw2dCommand::text(
        layout.detail_text_rect,
        finding_line,
        11.5,
        MasterDeliveryColors::draw2d(colors.text_primary),
    ));
    if state.details_expanded {
        let hint_text = if counts.blocker > 0 {
            COPY_ACTION_BLOCKED_HINT
        } else {
            COPY_ACTION_APPROVED_HINT
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.detail_bar_rect.origin.x + 12.0,
                layout.detail_bar_rect.origin.y + 34.0,
                (layout.detail_bar_rect.size.x - 24.0).max(160.0),
                18.0,
            ),
            hint_text,
            10.5,
            MasterDeliveryColors::draw2d(if counts.blocker > 0 {
                colors.status_error
            } else {
                colors.status_success
            }),
        ));
    }

    draw_button(
        &mut cmds,
        layout.btn_toggle_details_rect,
        COPY_BTN_TOGGLE_DETAILS,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(colors.control_border),
        MasterDeliveryColors::draw2d(colors.text_primary),
    );
    draw_button(
        &mut cmds,
        layout.btn_recheck_rect,
        COPY_BTN_RECHECK,
        MasterDeliveryColors::draw2d(colors.overlay_bg),
        MasterDeliveryColors::draw2d(colors.control_border),
        MasterDeliveryColors::draw2d(colors.text_primary),
    );
    draw_button(
        &mut cmds,
        layout.btn_submit_qc_rect,
        COPY_BTN_SUBMIT_QC,
        MasterDeliveryColors::draw2d(colors.accent_soft),
        MasterDeliveryColors::draw2d(colors.accent_primary),
        MasterDeliveryColors::draw2d(colors.text_primary),
    );
    draw_button(
        &mut cmds,
        layout.btn_request_changes_rect,
        COPY_BTN_REQUEST_CHANGES,
        MasterDeliveryColors::draw2d(colors.status_warning_soft),
        MasterDeliveryColors::draw2d(colors.status_warning),
        MasterDeliveryColors::draw2d(colors.status_warning),
    );
    let approve_enabled = state.can_approve_release();
    draw_button(
        &mut cmds,
        layout.btn_approve_rect,
        COPY_BTN_APPROVE,
        MasterDeliveryColors::draw2d(if approve_enabled {
            colors.status_success
        } else {
            colors.overlay_bg
        }),
        MasterDeliveryColors::draw2d(if approve_enabled {
            colors.status_success
        } else {
            colors.border_subtle
        }),
        MasterDeliveryColors::draw2d(if approve_enabled {
            colors.text_on_accent
        } else {
            colors.text_disabled
        }),
    );
    let detail_action_primitives = cmds.len() - det_start;

    if cmds.len() > MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES {
        cmds.truncate(MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES);
    }

    let stats = MasterDeliveryRenderStats {
        background_primitives,
        header_primitives,
        table_primitives,
        detail_action_primitives,
        total_primitives: cmds.len(),
        visible_row_count: visible_rows.len(),
        budget_ceiling: MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES,
    };
    (cmds, stats)
}
