use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_DISPATCH, COPY_ACTION_EXPORT_CSV, COPY_ACTION_ISOLATE, COPY_COL_CHAINAGE,
    COPY_COL_COHERENCE, COPY_COL_EVENT_ID, COPY_COL_LEAK_RATE, COPY_COL_SEGMENT, COPY_COL_SEVERITY,
    COPY_COL_SLA, COPY_DEFAULT_BATCH, COPY_DEFAULT_STANDARD, COPY_EMPTY_CHECKSUM, COPY_EMPTY_ROWS,
    COPY_FILTER_ALL, COPY_FILTER_EMERGENCY, COPY_FILTER_EXCAVATION, COPY_FILTER_INSPECT,
    COPY_FILTER_SHOWN_PREFIX, COPY_ISOLATION_TAG, COPY_KPI_EMERGENCY, COPY_KPI_EXCAVATION,
    COPY_KPI_TOTAL_EVENTS, COPY_KPI_TOTAL_LEAK_RATE, COPY_LABEL_CHECKSUM, COPY_NO_SELECTION,
    COPY_PANEL_TITLE, COPY_SELECTED_PREFIX, COPY_STATUS_EMERGENCY_PREFIX, COPY_STATUS_NORMAL,
    COPY_UNIT_COUNT, COPY_UNIT_HOUR, COPY_UNIT_LPM, COPY_UNIT_METER,
};
use super::state::{
    PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS, PIPE_DISPATCH_LEDGER_MAX_VISIBLE_ROWS,
    PipeDispatchFilter, PipeDispatchLedgerViewport, PipeDispatchRenderStats, PipeDispatchRowVm,
    PipeLeakDispatchLedgerViewState,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 60.0;
const KPI_HEIGHT: f32 = 72.0;
const FILTER_HEIGHT: f32 = 44.0;
const FOOTER_HEIGHT: f32 = 54.0;
const TABLE_HEADER_HEIGHT: f32 = 34.0;
const TABLE_ROW_HEIGHT: f32 = 34.0;
const FOOTER_RESERVE_COMMANDS: usize = 16;
const PER_ROW_COMMAND_BUDGET: usize = 12;

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn safe_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn filter_label(filter: PipeDispatchFilter) -> &'static str {
    match filter {
        PipeDispatchFilter::AllEvents => COPY_FILTER_ALL,
        PipeDispatchFilter::InspectAndAbove => COPY_FILTER_INSPECT,
        PipeDispatchFilter::ExcavationAndAbove => COPY_FILTER_EXCAVATION,
        PipeDispatchFilter::EmergencyOnly => COPY_FILTER_EMERGENCY,
    }
}

fn push_card(
    cmds: &mut Vec<Draw2dCommand>,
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

fn push_hline(cmds: &mut Vec<Draw2dCommand>, x0: f32, x1: f32, y: f32, color: Draw2dColor) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y),
        end: Vec2::new(x1, y),
        color,
        width: 1.0,
        opacity: 1.0,
    });
}

fn row_severity_colors(
    row: &PipeDispatchRowVm,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    if row.is_emergency() {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    } else if row.is_excavation_tier() {
        (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        )
    } else if row.severity_rank >= 1 {
        (
            tokens.accent.soft.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
        )
    } else {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        )
    }
}

fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

fn sanitize_coherence_pct(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = value.clamp(0.0, 1.0);
    clamped * 100.0
}

#[must_use]
pub fn render_pipe_leak_dispatch_ledger_view(
    state: &PipeLeakDispatchLedgerViewState,
    viewport: PipeDispatchLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PipeDispatchRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), PipeDispatchRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(256);

    let full_rect = safe_rect(0.0, 0.0, viewport.width, viewport.height);
    push_card(
        &mut cmds,
        full_rect,
        0.0,
        tokens.surface.canvas.to_draw2d(),
        none_color(),
        0.0,
    );

    let content_x = OUTER_PAD;
    let content_w = (viewport.width - OUTER_PAD * 2.0).max(0.0);
    let mut cursor_y = OUTER_PAD;

    let emergency_count = state.emergency_count();
    let excavation_count = state.excavation_count();
    let total_count = state.rows.len();
    let total_leak_lpm = state.total_leak_rate_lpm();

    let header_rect = safe_rect(content_x, cursor_y, content_w, HEADER_HEIGHT);
    push_card(
        &mut cmds,
        header_rect,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let status_dot_color = if emergency_count > 0 {
        tokens.status.error.to_draw2d()
    } else if excavation_count > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(content_x + 22.0, cursor_y + HEADER_HEIGHT * 0.5),
        radius: 6.0,
        fill: status_dot_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        safe_rect(
            content_x + 38.0,
            cursor_y + 9.0,
            (content_w - 250.0).max(0.0),
            24.0,
        ),
        COPY_PANEL_TITLE,
        17.0,
        tokens.text.primary.to_draw2d(),
    ));

    let batch_display = if state.patrol_batch_code.trim().is_empty() {
        COPY_DEFAULT_BATCH
    } else {
        state.patrol_batch_code.as_str()
    };
    let standard_display = if state.standard_label_zh.trim().is_empty() {
        COPY_DEFAULT_STANDARD
    } else {
        state.standard_label_zh.as_str()
    };
    let subtitle = format!("{batch_display}  ·  {standard_display}");
    cmds.push(Draw2dCommand::text(
        safe_rect(
            content_x + 38.0,
            cursor_y + 34.0,
            (content_w - 250.0).max(0.0),
            18.0,
        ),
        subtitle,
        12.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_w = 176.0_f32.min((content_w * 0.35).max(0.0));
    let badge_x = content_x + content_w - badge_w - 14.0;
    let badge_rect = safe_rect(badge_x, cursor_y + 15.0, badge_w, 30.0);
    let (badge_fill, badge_text_color, badge_label) = if emergency_count > 0 {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            format!("{COPY_STATUS_EMERGENCY_PREFIX} {emergency_count} {COPY_UNIT_COUNT}"),
        )
    } else {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            COPY_STATUS_NORMAL.to_string(),
        )
    };
    push_card(
        &mut cmds,
        badge_rect,
        6.0,
        badge_fill,
        badge_text_color,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        safe_rect(
            badge_x + 12.0,
            cursor_y + 21.0,
            (badge_w - 24.0).max(0.0),
            18.0,
        ),
        badge_label,
        12.0,
        badge_text_color,
    ));

    cursor_y += HEADER_HEIGHT + SECTION_GAP;

    let kpi_gap = 12.0;
    let kpi_w = ((content_w - kpi_gap * 3.0) / 4.0).max(0.0);
    let kpi_items: [(&str, String, Draw2dColor, Draw2dColor); 4] = [
        (
            COPY_KPI_TOTAL_EVENTS,
            format!("{total_count} {COPY_UNIT_COUNT}"),
            tokens.surface.panel.to_draw2d(),
            tokens.text.primary.to_draw2d(),
        ),
        (
            COPY_KPI_EMERGENCY,
            format!("{emergency_count} {COPY_UNIT_COUNT}"),
            if emergency_count > 0 {
                tokens.status.error_soft.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            if emergency_count > 0 {
                tokens.status.error.to_draw2d()
            } else {
                tokens.text.primary.to_draw2d()
            },
        ),
        (
            COPY_KPI_EXCAVATION,
            format!("{excavation_count} {COPY_UNIT_COUNT}"),
            if excavation_count > 0 {
                tokens.status.warning_soft.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            if excavation_count > 0 {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.text.primary.to_draw2d()
            },
        ),
        (
            COPY_KPI_TOTAL_LEAK_RATE,
            format!("{total_leak_lpm:.1} {COPY_UNIT_LPM}"),
            tokens.surface.panel.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
        ),
    ];

    for (idx, (label, value, fill, val_color)) in kpi_items.into_iter().enumerate() {
        let kx = content_x + (idx as f32) * (kpi_w + kpi_gap);
        push_card(
            &mut cmds,
            safe_rect(kx, cursor_y, kpi_w, KPI_HEIGHT),
            8.0,
            fill,
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            safe_rect(kx + 14.0, cursor_y + 12.0, (kpi_w - 28.0).max(0.0), 16.0),
            label,
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            safe_rect(kx + 14.0, cursor_y + 34.0, (kpi_w - 28.0).max(0.0), 26.0),
            value,
            20.0,
            val_color,
        ));
    }

    cursor_y += KPI_HEIGHT + SECTION_GAP;

    let filter_bar_rect = safe_rect(content_x, cursor_y, content_w, FILTER_HEIGHT);
    push_card(
        &mut cmds,
        filter_bar_rect,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let filtered = state.filtered_rows();
    let mut pill_x = content_x + 12.0;
    let pill_w = 136.0;
    let pill_h = 28.0;
    let pill_y = cursor_y + (FILTER_HEIGHT - pill_h) * 0.5;
    for filter_item in PipeDispatchFilter::ALL {
        let is_active = state.filter == filter_item;
        let (fill, stroke, text_color) = if is_active {
            (
                tokens.accent.selection_fill.to_draw2d(),
                tokens.accent.selection_border.to_draw2d(),
                tokens.text.primary.to_draw2d(),
            )
        } else {
            (
                tokens.surface.card.to_draw2d(),
                tokens.border.control_border.to_draw2d(),
                tokens.text.secondary.to_draw2d(),
            )
        };
        push_card(
            &mut cmds,
            safe_rect(pill_x, pill_y, pill_w, pill_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            safe_rect(pill_x + 10.0, pill_y + 6.0, pill_w - 20.0, 16.0),
            filter_label(filter_item),
            12.0,
            text_color,
        ));
        pill_x += pill_w + 8.0;
    }

    let shown_summary = format!(
        "{COPY_FILTER_SHOWN_PREFIX} {} / {} {COPY_UNIT_COUNT}",
        filtered.len(),
        total_count
    );
    let summary_w = 190.0_f32.min((content_w * 0.3).max(0.0));
    cmds.push(Draw2dCommand::text(
        safe_rect(
            content_x + content_w - summary_w - 14.0,
            cursor_y + 13.0,
            summary_w,
            18.0,
        ),
        shown_summary,
        12.0,
        tokens.text.secondary.to_draw2d(),
    ));

    cursor_y += FILTER_HEIGHT + SECTION_GAP;

    let footer_y =
        (viewport.height - OUTER_PAD - FOOTER_HEIGHT).max(cursor_y + TABLE_HEADER_HEIGHT);
    let table_h = (footer_y - SECTION_GAP - cursor_y).max(TABLE_HEADER_HEIGHT);
    let table_rect = safe_rect(content_x, cursor_y, content_w, table_h);
    push_card(
        &mut cmds,
        table_rect,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    push_card(
        &mut cmds,
        safe_rect(
            content_x + 1.0,
            cursor_y + 1.0,
            (content_w - 2.0).max(0.0),
            TABLE_HEADER_HEIGHT,
        ),
        6.0,
        tokens.surface.card.to_draw2d(),
        none_color(),
        0.0,
    );
    push_hline(
        &mut cmds,
        content_x,
        content_x + content_w,
        cursor_y + TABLE_HEADER_HEIGHT,
        tokens.border.divider.to_draw2d(),
    );

    let col_specs: [(&str, f32, f32); 7] = [
        (COPY_COL_EVENT_ID, 0.00, 0.10),
        (COPY_COL_SEGMENT, 0.10, 0.24),
        (COPY_COL_CHAINAGE, 0.34, 0.13),
        (COPY_COL_LEAK_RATE, 0.47, 0.13),
        (COPY_COL_COHERENCE, 0.60, 0.11),
        (COPY_COL_SLA, 0.71, 0.10),
        (COPY_COL_SEVERITY, 0.81, 0.19),
    ];

    for (col_title, start_frac, width_frac) in col_specs {
        let cx = content_x + content_w * start_frac + 12.0;
        let cw = (content_w * width_frac - 16.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            safe_rect(cx, cursor_y + 9.0, cw, 16.0),
            col_title,
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_top = cursor_y + TABLE_HEADER_HEIGHT;
    let body_h = (table_h - TABLE_HEADER_HEIGHT).max(0.0);
    let mut rows_rendered: usize = 0;

    if filtered.is_empty() {
        let empty_box_w = 380.0_f32.min((content_w - 32.0).max(0.0));
        let empty_box_h = 56.0_f32.min(body_h);
        let empty_x = content_x + (content_w - empty_box_w) * 0.5;
        let empty_y = body_top + (body_h - empty_box_h) * 0.5;
        push_card(
            &mut cmds,
            safe_rect(empty_x, empty_y, empty_box_w, empty_box_h),
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            safe_rect(
                empty_x + 20.0,
                empty_y + 18.0,
                (empty_box_w - 40.0).max(0.0),
                20.0,
            ),
            COPY_EMPTY_ROWS,
            14.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        let viewport_row_cap = (body_h / TABLE_ROW_HEIGHT).floor().max(0.0) as usize;
        let max_rows = viewport_row_cap.min(PIPE_DISPATCH_LEDGER_MAX_VISIBLE_ROWS);

        for (idx, row) in filtered.iter().take(max_rows).enumerate() {
            if cmds.len() + PER_ROW_COMMAND_BUDGET + FOOTER_RESERVE_COMMANDS
                > PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS
            {
                break;
            }

            let ry = body_top + (idx as f32) * TABLE_ROW_HEIGHT;
            let is_selected = state.selected_event_id == Some(row.event_id);
            if is_selected {
                push_card(
                    &mut cmds,
                    safe_rect(
                        content_x + 4.0,
                        ry + 2.0,
                        (content_w - 8.0).max(0.0),
                        TABLE_ROW_HEIGHT - 4.0,
                    ),
                    5.0,
                    tokens.accent.selection_fill.to_draw2d(),
                    tokens.accent.selection_border.to_draw2d(),
                    1.0,
                );
            } else if idx % 2 == 1 {
                push_card(
                    &mut cmds,
                    safe_rect(
                        content_x + 4.0,
                        ry + 1.0,
                        (content_w - 8.0).max(0.0),
                        TABLE_ROW_HEIGHT - 2.0,
                    ),
                    4.0,
                    tokens.surface.card.to_draw2d(),
                    none_color(),
                    0.0,
                );
            }

            push_hline(
                &mut cmds,
                content_x + 8.0,
                content_x + content_w - 8.0,
                ry + TABLE_ROW_HEIGHT,
                tokens.border.divider.to_draw2d(),
            );

            let text_y = ry + 9.0;
            let row_text_color = tokens.text.primary.to_draw2d();
            let row_muted_color = tokens.text.secondary.to_draw2d();

            cmds.push(Draw2dCommand::text(
                safe_rect(
                    content_x + content_w * 0.00 + 12.0,
                    text_y,
                    (content_w * 0.10 - 16.0).max(0.0),
                    16.0,
                ),
                format!("#{:04}", row.event_id),
                12.0,
                row_muted_color,
            ));

            cmds.push(Draw2dCommand::text(
                safe_rect(
                    content_x + content_w * 0.10 + 12.0,
                    text_y,
                    (content_w * 0.24 - 16.0).max(0.0),
                    16.0,
                ),
                row.segment_label_zh.as_str(),
                12.0,
                row_text_color,
            ));

            cmds.push(Draw2dCommand::text(
                safe_rect(
                    content_x + content_w * 0.34 + 12.0,
                    text_y,
                    (content_w * 0.13 - 16.0).max(0.0),
                    16.0,
                ),
                format!(
                    "{:.1} {COPY_UNIT_METER}",
                    sanitize_non_negative(row.chainage_m)
                ),
                12.0,
                row_text_color,
            ));

            cmds.push(Draw2dCommand::text(
                safe_rect(
                    content_x + content_w * 0.47 + 12.0,
                    text_y,
                    (content_w * 0.13 - 16.0).max(0.0),
                    16.0,
                ),
                format!(
                    "{:.1} {COPY_UNIT_LPM}",
                    sanitize_non_negative(row.leak_rate_lpm)
                ),
                12.0,
                row_text_color,
            ));

            cmds.push(Draw2dCommand::text(
                safe_rect(
                    content_x + content_w * 0.60 + 12.0,
                    text_y,
                    (content_w * 0.11 - 16.0).max(0.0),
                    16.0,
                ),
                format!("{:.1}%", sanitize_coherence_pct(row.coherence_score)),
                12.0,
                row_text_color,
            ));

            cmds.push(Draw2dCommand::text(
                safe_rect(
                    content_x + content_w * 0.71 + 12.0,
                    text_y,
                    (content_w * 0.10 - 16.0).max(0.0),
                    16.0,
                ),
                format!("{} {COPY_UNIT_HOUR}", row.response_sla_hours),
                12.0,
                row_text_color,
            ));

            let (sev_fill, sev_text) = row_severity_colors(row, tokens);
            let sev_x = content_x + content_w * 0.81 + 12.0;
            let sev_w = (content_w * 0.19 - 24.0).max(0.0);
            push_card(
                &mut cmds,
                safe_rect(sev_x, ry + 5.0, sev_w, TABLE_ROW_HEIGHT - 10.0),
                5.0,
                sev_fill,
                sev_text,
                1.0,
            );
            let sev_label = if row.requires_emergency_isolation {
                format!("{} · {COPY_ISOLATION_TAG}", row.severity_label_zh)
            } else {
                row.severity_label_zh.clone()
            };
            cmds.push(Draw2dCommand::text(
                safe_rect(sev_x + 8.0, text_y, (sev_w - 16.0).max(0.0), 16.0),
                sev_label,
                11.0,
                sev_text,
            ));

            rows_rendered += 1;
        }
    }

    if cmds.len() + FOOTER_RESERVE_COMMANDS <= PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS {
        let footer_rect = safe_rect(content_x, footer_y, content_w, FOOTER_HEIGHT);
        push_card(
            &mut cmds,
            footer_rect,
            8.0,
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );

        let btn_y = footer_y + 11.0;
        let btn_h = 32.0;
        let btn_w = 128.0;
        let buttons: [(&str, Draw2dColor, Draw2dColor, Draw2dColor); 3] = [
            (
                COPY_ACTION_DISPATCH,
                tokens.accent.primary.to_draw2d(),
                tokens.accent.primary.to_draw2d(),
                tokens.text.on_accent.to_draw2d(),
            ),
            (
                COPY_ACTION_ISOLATE,
                tokens.status.error_soft.to_draw2d(),
                tokens.status.error.to_draw2d(),
                tokens.status.error.to_draw2d(),
            ),
            (
                COPY_ACTION_EXPORT_CSV,
                tokens.surface.card.to_draw2d(),
                tokens.border.control_border.to_draw2d(),
                tokens.text.primary.to_draw2d(),
            ),
        ];

        for (idx, (label, fill, stroke, text_color)) in buttons.into_iter().enumerate() {
            let bx = content_x + 12.0 + (idx as f32) * (btn_w + 10.0);
            push_card(
                &mut cmds,
                safe_rect(bx, btn_y, btn_w, btn_h),
                6.0,
                fill,
                stroke,
                1.0,
            );
            cmds.push(Draw2dCommand::text(
                safe_rect(bx + 14.0, btn_y + 8.0, btn_w - 28.0, 16.0),
                label,
                12.0,
                text_color,
            ));
        }

        let selected_label = match state.selected_event_id {
            Some(id) => format!("{COPY_SELECTED_PREFIX} #{id:04}"),
            None => COPY_NO_SELECTION.to_string(),
        };
        let checksum_val = if state.checksum_hex.trim().is_empty() {
            COPY_EMPTY_CHECKSUM
        } else {
            state.checksum_hex.as_str()
        };
        let footer_meta = format!("{selected_label}  |  {COPY_LABEL_CHECKSUM}: {checksum_val}");
        let meta_x = content_x + 12.0 + 3.0 * (btn_w + 10.0) + 12.0;
        let meta_w = (content_x + content_w - meta_x - 14.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            safe_rect(meta_x, footer_y + 18.0, meta_w, 18.0),
            footer_meta,
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    if cmds.len() > PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS {
        cmds.truncate(PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS);
    }

    let total_commands = cmds.len();
    let stats = PipeDispatchRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS,
    };

    (cmds, stats)
}
