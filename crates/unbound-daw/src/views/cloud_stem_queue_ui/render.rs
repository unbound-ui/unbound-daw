use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    UI_COPY_CATALOG, format_bandwidth_label, format_chunk_progress, format_direction_priority,
    format_retry_count, format_summary_label,
};
use super::layout::{bounded_rect, compute_layout};
use super::state::{
    CloudStemQueuePalette, CloudStemQueueRowView, CloudStemQueueViewModel,
    MAX_DRAW2D_PRIMITIVES_W4, QueueFilterTab,
};

pub type Draw2dCommandList = Vec<Draw2dCommand>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudStemQueueRenderStats {
    pub total_primitives: usize,
    pub rendered_rows: usize,
    pub peak_alert_rows: usize,
}

fn push_rect(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn status_colors(
    palette: &CloudStemQueuePalette,
    status_label: &str,
) -> (Draw2dColor, Draw2dColor) {
    if status_label == UI_COPY_CATALOG.status_verified {
        (palette.status_success_soft, palette.status_success)
    } else if status_label == UI_COPY_CATALOG.status_failed {
        (palette.status_error_soft, palette.status_error)
    } else if status_label == UI_COPY_CATALOG.status_retrying {
        (palette.status_warning_soft, palette.status_warning)
    } else if status_label == UI_COPY_CATALOG.status_uploading
        || status_label == UI_COPY_CATALOG.status_downloading
        || status_label == UI_COPY_CATALOG.status_verifying
    {
        (palette.accent_soft, palette.accent_primary)
    } else {
        (palette.overlay_bg, palette.border_subtle)
    }
}

fn render_header(
    cmds: &mut Draw2dCommandList,
    vm: &CloudStemQueueViewModel,
    palette: &CloudStemQueuePalette,
    rect: Rect,
) {
    push_rect(
        cmds,
        rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 10.0,
            (rect.size.x * 0.45).max(120.0),
            22.0,
            rect,
        ),
        UI_COPY_CATALOG.title,
        16.0,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 34.0,
            (rect.size.x * 0.56).max(160.0),
            18.0,
            rect,
        ),
        UI_COPY_CATALOG.subtitle,
        11.0,
        palette.text_secondary,
    ));

    let badge_w = (rect.size.x * 0.30).clamp(112.0, 210.0);
    let badge_rect = bounded_rect(
        rect.origin.x + rect.size.x - badge_w - 12.0,
        rect.origin.y + 10.0,
        badge_w,
        22.0,
        rect,
    );
    push_rect(
        cmds,
        badge_rect,
        6.0,
        palette.accent_soft,
        palette.accent_primary,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 4.0,
            (badge_rect.size.x - 16.0).max(0.0),
            14.0,
            badge_rect,
        ),
        format_bandwidth_label(vm.bandwidth_kbps),
        10.0,
        palette.text_primary,
    ));

    cmds.push(Draw2dCommand::text(
        bounded_rect(
            badge_rect.origin.x,
            rect.origin.y + 36.0,
            badge_w,
            16.0,
            rect,
        ),
        format_summary_label(vm.active_task_count, vm.failed_task_count, vm.rows.len()),
        10.0,
        palette.text_secondary,
    ));
}

fn render_tabs(
    cmds: &mut Draw2dCommandList,
    active_filter: QueueFilterTab,
    palette: &CloudStemQueuePalette,
    tab_rects: &[Rect; 6],
) {
    for (idx, tab) in QueueFilterTab::ALL.iter().enumerate() {
        let is_active = *tab == active_filter;
        let rect = tab_rects[idx];
        push_rect(
            cmds,
            rect,
            6.0,
            if is_active {
                palette.accent_soft
            } else {
                palette.card_bg
            },
            if is_active {
                palette.accent_primary
            } else {
                palette.border_control
            },
            if is_active { 1.5 } else { 1.0 },
        );
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 6.0,
                rect.origin.y + 6.0,
                (rect.size.x - 12.0).max(0.0),
                16.0,
                rect,
            ),
            tab.label(),
            11.0,
            if is_active {
                palette.text_primary
            } else {
                palette.text_secondary
            },
        ));
    }
}

fn render_table_header(cmds: &mut Draw2dCommandList, palette: &CloudStemQueuePalette, rect: Rect) {
    push_rect(cmds, rect, 6.0, palette.overlay_bg, palette.divider, 1.0);
    let w = rect.size.x;
    let x0 = rect.origin.x;
    let y = rect.origin.y + 7.0;
    let cols = [
        (0.02, 0.22, UI_COPY_CATALOG.col_stem),
        (0.25, 0.17, UI_COPY_CATALOG.col_direction),
        (0.43, 0.27, UI_COPY_CATALOG.col_progress),
        (0.71, 0.13, UI_COPY_CATALOG.col_status),
        (0.85, 0.13, UI_COPY_CATALOG.col_retries),
    ];
    for (fx, fw, label) in cols {
        cmds.push(Draw2dCommand::text(
            bounded_rect(x0 + w * fx, y, w * fw, 14.0, rect),
            label,
            10.0,
            palette.text_secondary,
        ));
    }
}

fn render_row(
    cmds: &mut Draw2dCommandList,
    row: &CloudStemQueueRowView,
    palette: &CloudStemQueuePalette,
    rect: Rect,
) {
    let (status_bg, status_fg) = status_colors(palette, &row.status_label);
    push_rect(
        cmds,
        rect,
        6.0,
        palette.card_bg,
        if row.peak_alert {
            palette.status_warning
        } else {
            palette.border_subtle
        },
        1.0,
    );
    let w = rect.size.x;
    let x0 = rect.origin.x;

    cmds.push(Draw2dCommand::text(
        bounded_rect(x0 + w * 0.02, rect.origin.y + 11.0, w * 0.16, 16.0, rect),
        row.stem_name.as_str(),
        11.0,
        palette.text_primary,
    ));

    if row.peak_alert {
        let alert_rect = bounded_rect(
            x0 + w * 0.17,
            rect.origin.y + 9.0,
            (w * 0.07).max(46.0),
            18.0,
            rect,
        );
        push_rect(
            cmds,
            alert_rect,
            4.0,
            palette.status_warning_soft,
            palette.status_warning,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                alert_rect.origin.x + 4.0,
                alert_rect.origin.y + 3.0,
                (alert_rect.size.x - 8.0).max(0.0),
                12.0,
                alert_rect,
            ),
            UI_COPY_CATALOG.badge_peak_alert,
            9.0,
            palette.text_primary,
        ));
    }

    cmds.push(Draw2dCommand::text(
        bounded_rect(x0 + w * 0.25, rect.origin.y + 11.0, w * 0.17, 16.0, rect),
        format_direction_priority(&row.direction_label, &row.priority_label),
        10.0,
        palette.text_secondary,
    ));

    let bar_x = x0 + w * 0.43;
    let bar_w = (w * 0.24).max(40.0);
    let bar_bg = bounded_rect(bar_x, rect.origin.y + 8.0, bar_w, 8.0, rect);
    push_rect(
        cmds,
        bar_bg,
        4.0,
        palette.overlay_bg,
        palette.border_subtle,
        1.0,
    );
    let ratio = (row.progress_percent.min(100) as f32) / 100.0;
    let fill_w = (bar_bg.size.x * ratio).max(0.0);
    if fill_w > 0.0 {
        let fill_rect = bounded_rect(
            bar_bg.origin.x,
            bar_bg.origin.y,
            fill_w,
            bar_bg.size.y,
            bar_bg,
        );
        push_rect(
            cmds,
            fill_rect,
            4.0,
            status_fg,
            Draw2dColor::Token(Token::NONE),
            0.0,
        );
    }
    cmds.push(Draw2dCommand::text(
        bounded_rect(bar_x, rect.origin.y + 20.0, bar_w, 12.0, rect),
        format_chunk_progress(row.verified_chunks, row.total_chunks, row.progress_percent),
        9.0,
        palette.text_secondary,
    ));

    let badge_rect = bounded_rect(
        x0 + w * 0.71,
        rect.origin.y + 9.0,
        (w * 0.12).max(52.0),
        20.0,
        rect,
    );
    push_rect(cmds, badge_rect, 4.0, status_bg, status_fg, 1.0);
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            badge_rect.origin.x + 6.0,
            badge_rect.origin.y + 4.0,
            (badge_rect.size.x - 12.0).max(0.0),
            12.0,
            badge_rect,
        ),
        row.status_label.as_str(),
        10.0,
        palette.text_primary,
    ));

    cmds.push(Draw2dCommand::text(
        bounded_rect(x0 + w * 0.85, rect.origin.y + 11.0, w * 0.13, 16.0, rect),
        format_retry_count(row.retry_attempts),
        10.0,
        if row.retry_attempts > 0 {
            palette.status_warning
        } else {
            palette.text_secondary
        },
    ));
}

fn render_footer(
    cmds: &mut Draw2dCommandList,
    palette: &CloudStemQueuePalette,
    footer_rect: Rect,
    action_rects: &[Rect; 4],
) {
    push_rect(
        cmds,
        footer_rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        1.0,
    );
    let actions = [
        (
            UI_COPY_CATALOG.action_pause,
            palette.card_bg,
            palette.border_control,
        ),
        (
            UI_COPY_CATALOG.action_resume,
            palette.accent_soft,
            palette.accent_primary,
        ),
        (
            UI_COPY_CATALOG.action_retry,
            palette.status_warning_soft,
            palette.status_warning,
        ),
        (
            UI_COPY_CATALOG.action_cancel,
            palette.status_error_soft,
            palette.status_error,
        ),
    ];
    for (idx, (label, bg, border)) in actions.iter().enumerate() {
        let rect = action_rects[idx];
        push_rect(cmds, rect, 6.0, *bg, *border, 1.0);
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 7.0,
                (rect.size.x - 16.0).max(0.0),
                14.0,
                rect,
            ),
            *label,
            11.0,
            palette.text_primary,
        ));
    }
}

pub fn render_cloud_stem_queue_with_stats(
    vm: &CloudStemQueueViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, CloudStemQueueRenderStats) {
    let palette = CloudStemQueuePalette::for_theme(vm.theme_id);
    let filtered_indices = vm.filtered_indices();
    let layout = compute_layout(viewport_w, viewport_h, filtered_indices.len());
    let mut cmds = Vec::with_capacity(256);

    push_rect(
        &mut cmds,
        layout.root_rect,
        0.0,
        palette.canvas_bg,
        Draw2dColor::Token(Token::NONE),
        0.0,
    );
    render_header(&mut cmds, vm, &palette, layout.header_rect);
    render_tabs(
        &mut cmds,
        vm.active_filter,
        &palette,
        &layout.filter_tab_rects,
    );
    push_rect(
        &mut cmds,
        layout.table_rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        1.0,
    );
    render_table_header(&mut cmds, &palette, layout.table_header_rect);

    let mut rendered_rows = 0usize;
    let mut peak_alert_rows = 0usize;
    if filtered_indices.is_empty() {
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                layout.list_rect.origin.x + 12.0,
                layout.list_rect.origin.y + 12.0,
                (layout.list_rect.size.x - 24.0).max(0.0),
                18.0,
                layout.list_rect,
            ),
            UI_COPY_CATALOG.empty_state,
            11.0,
            palette.text_secondary,
        ));
    } else {
        for (slot_idx, row_rect) in layout.row_rects.iter().enumerate() {
            let Some(row_idx) = filtered_indices.get(slot_idx).copied() else {
                break;
            };
            let Some(row) = vm.rows.get(row_idx) else {
                break;
            };
            render_row(&mut cmds, row, &palette, *row_rect);
            rendered_rows = rendered_rows.saturating_add(1);
            if row.peak_alert {
                peak_alert_rows = peak_alert_rows.saturating_add(1);
            }
        }
    }

    render_footer(
        &mut cmds,
        &palette,
        layout.footer_rect,
        &layout.action_rects,
    );
    cmds.truncate(MAX_DRAW2D_PRIMITIVES_W4);

    let stats = CloudStemQueueRenderStats {
        total_primitives: cmds.len(),
        rendered_rows,
        peak_alert_rows,
    };
    (cmds, stats)
}

pub fn build_cloud_stem_queue_draw_list(
    vm: &CloudStemQueueViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> Draw2dCommandList {
    render_cloud_stem_queue_with_stats(vm, viewport_w, viewport_h).0
}
