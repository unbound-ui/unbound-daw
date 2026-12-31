use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AUDIT_DESC_ERR, COPY_AUDIT_DESC_OK, COPY_BUCKET_ABORT, COPY_BUCKET_EARLY,
    COPY_BUCKET_NOMINAL, COPY_BUCKET_OVERPOLISH, COPY_COMBINED_LIMIT_LABEL, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_RENDERED, COPY_KPI_AUDIT_STATE, COPY_KPI_SCRATCH_HOLD,
    COPY_KPI_TOTAL_WAFERS, COPY_KPI_YIELD_RATE, COPY_LOT_EMPTY, COPY_LOT_PREFIX,
    COPY_SECTION_DELTA_DIST, COPY_SECTION_LEDGER, COPY_SECTION_SEMI_BAR, COPY_SECTION_SUMMARY,
    COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_COUNT,
    COPY_UNIT_MS, COPY_UNIT_WAFER, copy_value,
};
use super::state::{
    CMP_COMBINED_MAX_DRAW_COMMANDS, CMP_LEDGER_MAX_DRAW_COMMANDS, CmpDispositionFilter,
    CmpSemiStateKind, CmpWaferDispositionKind, CmpWaferRow, CmpYieldLedgerViewState,
    MAX_RENDER_ROWS, compute_yield_percent_tenths, count_dispositions, count_endpoint_buckets,
    count_scratch_hold_tasks, row_matches_filter, sanitize_dimension,
};

struct CmpThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> CmpThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, COPY_THEME_HC),
    };
    let canvas_bg = if is_hc {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else {
        Draw2dColor::Token(Token::SURFACE)
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::CARD_BORDER)
    };
    let accent = if matches!(tokens.id, DawThemeId::WarmAnalog) {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ACCENT)
    };
    CmpThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, canvas_w: f32, canvas_h: f32) -> Rect {
    let clamped_x = x.clamp(0.0, canvas_w);
    let clamped_y = y.clamp(0.0, canvas_h);
    let max_w = (canvas_w - clamped_x).max(0.0);
    let max_h = (canvas_h - clamped_y).max(0.0);
    Rect::new(
        clamped_x,
        clamped_y,
        w.max(0.0).min(max_w),
        h.max(0.0).min(max_h),
    )
}

fn disposition_label(kind: CmpWaferDispositionKind) -> &'static str {
    match kind {
        CmpWaferDispositionKind::Pass => copy_value("disp_pass"),
        CmpWaferDispositionKind::ReworkPolish => copy_value("disp_rework"),
        CmpWaferDispositionKind::OpticalInspectHold => copy_value("disp_hold"),
        CmpWaferDispositionKind::Scrap => copy_value("disp_scrap"),
    }
}

fn disposition_colors(
    kind: CmpWaferDispositionKind,
    style: &CmpThemeStyle,
) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
    match kind {
        CmpWaferDispositionKind::Pass => (style.status_ok_soft, style.status_ok, style.status_ok),
        CmpWaferDispositionKind::ReworkPolish => (style.accent_soft, style.accent, style.accent),
        CmpWaferDispositionKind::OpticalInspectHold => {
            (style.status_warn_soft, style.status_warn, style.status_warn)
        }
        CmpWaferDispositionKind::Scrap => (
            style.status_error_soft,
            style.status_error,
            style.status_error,
        ),
    }
}

fn semi_state_label(kind: CmpSemiStateKind) -> &'static str {
    match kind {
        CmpSemiStateKind::Productive => copy_value("semi_productive"),
        CmpSemiStateKind::Standby => copy_value("semi_standby"),
        CmpSemiStateKind::Engineering => copy_value("semi_engineering"),
        CmpSemiStateKind::ScheduledDown => copy_value("semi_scheduled_down"),
        CmpSemiStateKind::UnscheduledDown => copy_value("semi_unscheduled_down"),
        CmpSemiStateKind::NonScheduled => copy_value("semi_non_scheduled"),
    }
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, style: &CmpThemeStyle) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
}

fn push_filter_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    style: &CmpThemeStyle,
    canvas_w: f32,
    canvas_h: f32,
) {
    let (fill, stroke, text_color) = if active {
        (style.accent_soft, style.accent, style.accent)
    } else {
        (style.sunken_bg, style.border_subtle, style.text_secondary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: if active {
            style.stroke_strong
        } else {
            style.stroke_base
        },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.width() - 16.0).max(0.0),
            16.0,
            canvas_w,
            canvas_h,
        ),
        label,
        10.5,
        text_color,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CmpYieldLedgerViewState,
    width: f32,
    height: f32,
    pad: f32,
    style: &CmpThemeStyle,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: bounded_rect(0.0, 0.0, width, 58.0, width, height),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, 58.0),
        end: Vec2::new(width, 58.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounded_rect(pad, 13.0, 5.0, 32.0, width, height),
        radii: [2.5; 4],
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(pad + 13.0, 10.0, 360.0, 21.0, width, height),
        copy_value("panel_title"),
        15.5,
        style.text_primary,
    ));
    let lot_display = if state.lot_label_zh.trim().is_empty() {
        COPY_LOT_EMPTY
    } else {
        state.lot_label_zh.trim()
    };
    cmds.push(Draw2dCommand::text(
        bounded_rect(pad + 13.0, 33.0, 360.0, 16.0, width, height),
        format!("{COPY_LOT_PREFIX}：{lot_display}"),
        10.5,
        style.text_secondary,
    ));

    let theme_pill_w = 68.0;
    let theme_x = (width - pad - theme_pill_w).max(pad + 10.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounded_rect(theme_x, 15.0, theme_pill_w, 28.0, width, height),
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            theme_x + 10.0,
            21.0,
            theme_pill_w - 20.0,
            16.0,
            width,
            height,
        ),
        style.theme_label,
        10.5,
        style.text_secondary,
    ));

    let pill_w = 104.0;
    let pill_gap = 6.0;
    let total_pills_w = pill_w * 4.0 + pill_gap * 3.0;
    if theme_x >= pad + 320.0 + total_pills_w + 12.0 {
        let filter_start_x = theme_x - 12.0 - total_pills_w;
        let filters = [
            (CmpDispositionFilter::AllWafers, copy_value("filter_all")),
            (
                CmpDispositionFilter::ReworkAndHold,
                copy_value("filter_rework"),
            ),
            (
                CmpDispositionFilter::OpticalHoldOnly,
                copy_value("filter_hold"),
            ),
            (CmpDispositionFilter::ScrapOnly, copy_value("filter_scrap")),
        ];
        for (idx, (filter_kind, label)) in filters.iter().enumerate() {
            let px = filter_start_x + (idx as f32) * (pill_w + pill_gap);
            push_filter_pill(
                cmds,
                bounded_rect(px, 15.0, pill_w, 28.0, width, height),
                label,
                state.active_filter == *filter_kind,
                style,
                width,
                height,
            );
        }
    }
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &CmpThemeStyle,
    canvas: (f32, f32),
) {
    let (canvas_w, canvas_h) = canvas;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounded_rect(
            rect.origin.x + 2.0,
            rect.origin.y + 8.0,
            3.5,
            (rect.height() - 16.0).max(0.0),
            canvas_w,
            canvas_h,
        ),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            (rect.width() - 18.0).max(0.0),
            15.0,
            canvas_w,
            canvas_h,
        ),
        label,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 25.0,
            (rect.width() - 18.0).max(0.0),
            22.0,
            canvas_w,
            canvas_h,
        ),
        value_text,
        13.5,
        style.text_primary,
    ));
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CmpYieldLedgerViewState,
    rect: Rect,
    style: &CmpThemeStyle,
    canvas_w: f32,
    canvas_h: f32,
) {
    let gap = 10.0;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(0.0);
    let yield_tenths = compute_yield_percent_tenths(&state.rows);
    let yield_whole = yield_tenths / 10;
    let yield_frac = yield_tenths % 10;
    let yield_color = if state.rows.is_empty() {
        style.text_secondary
    } else if yield_tenths >= 900 {
        style.status_ok
    } else if yield_tenths >= 750 {
        style.status_warn
    } else {
        style.status_error
    };
    let scratch_holds = count_scratch_hold_tasks(&state.rows);
    let hold_color = if scratch_holds == 0 {
        style.status_ok
    } else if scratch_holds >= 4 {
        style.status_error
    } else {
        style.status_warn
    };
    let (audit_label, audit_color) = if state.checksum_valid {
        (copy_value("checksum_ok"), style.status_ok)
    } else {
        (copy_value("checksum_err"), style.status_error)
    };
    let items = [
        (
            COPY_KPI_TOTAL_WAFERS,
            format!("{} {COPY_UNIT_WAFER}", state.total_wafers),
            style.accent,
        ),
        (
            COPY_KPI_YIELD_RATE,
            format!("{yield_whole}.{yield_frac}%"),
            yield_color,
        ),
        (
            COPY_KPI_SCRATCH_HOLD,
            format!("{scratch_holds} {COPY_UNIT_WAFER}"),
            hold_color,
        ),
        (COPY_KPI_AUDIT_STATE, String::from(audit_label), audit_color),
    ];
    for (idx, (label, value_text, accent)) in items.into_iter().enumerate() {
        let cx = rect.origin.x + (idx as f32) * (card_w + gap);
        push_kpi_card(
            cmds,
            bounded_rect(cx, rect.origin.y, card_w, rect.height(), canvas_w, canvas_h),
            label,
            value_text,
            accent,
            style,
            (canvas_w, canvas_h),
        );
    }
}

fn push_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    filtered_rows: &[&CmpWaferRow],
    rect: Rect,
    style: &CmpThemeStyle,
    canvas_w: f32,
    canvas_h: f32,
) -> usize {
    push_card(cmds, rect, style);
    let pad = 14.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + pad,
            rect.origin.y + 10.0,
            inner_w,
            18.0,
            canvas_w,
            canvas_h,
        ),
        COPY_SECTION_LEDGER,
        12.5,
        style.text_primary,
    ));

    let header_y = rect.origin.y + 34.0;
    let header_h = 26.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounded_rect(
            rect.origin.x + pad,
            header_y,
            inner_w,
            header_h,
            canvas_w,
            canvas_h,
        ),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let col_wafer = rect.origin.x + pad + 8.0;
    let col_scratch = rect.origin.x + pad + inner_w * 0.25;
    let col_delta = rect.origin.x + pad + inner_w * 0.41;
    let col_semi = rect.origin.x + pad + inner_w * 0.59;
    let col_disp = rect.origin.x + pad + inner_w * 0.78;

    let headers = [
        (col_wafer, inner_w * 0.23, copy_value("col_wafer")),
        (col_scratch, inner_w * 0.15, copy_value("col_scratch")),
        (col_delta, inner_w * 0.17, copy_value("col_delta")),
        (col_semi, inner_w * 0.18, copy_value("col_semi_state")),
        (col_disp, inner_w * 0.21, copy_value("col_disposition")),
    ];
    for (hx, hw, label) in headers {
        cmds.push(Draw2dCommand::text(
            bounded_rect(hx, header_y + 6.0, hw, 15.0, canvas_w, canvas_h),
            label,
            10.5,
            style.text_secondary,
        ));
    }

    let body_top = header_y + header_h + 6.0;
    let body_h = (rect.origin.y + rect.height() - pad - body_top).max(0.0);

    if filtered_rows.is_empty() {
        let empty_h = 80.0_f32.min(body_h);
        let empty_y = body_top + ((body_h - empty_h) * 0.5).max(0.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounded_rect(
                rect.origin.x + pad + 18.0,
                empty_y,
                (inner_w - 36.0).max(0.0),
                empty_h,
                canvas_w,
                canvas_h,
            ),
            radii: [6.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + pad + 32.0,
                empty_y + (empty_h * 0.5 - 8.0).max(4.0),
                (inner_w - 64.0).max(0.0),
                18.0,
                canvas_w,
                canvas_h,
            ),
            copy_value("empty_rows"),
            11.5,
            style.text_secondary,
        ));
        return 0;
    }

    let row_h = 25.0;
    let row_gap = 3.0;
    let fit_rows = ((body_h + row_gap) / (row_h + row_gap)).floor().max(0.0) as usize;
    let render_count = filtered_rows.len().min(MAX_RENDER_ROWS).min(fit_rows);

    for (idx, row) in filtered_rows.iter().take(render_count).enumerate() {
        let ry = body_top + (idx as f32) * (row_h + row_gap);
        let row_bg = if idx % 2 == 0 {
            style.card_bg
        } else {
            style.sunken_bg
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounded_rect(rect.origin.x + pad, ry, inner_w, row_h, canvas_w, canvas_h),
            radii: [4.0; 4],
            fill: row_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                col_wafer,
                ry + 5.0,
                inner_w * 0.23,
                15.0,
                canvas_w,
                canvas_h,
            ),
            row.wafer_code_zh.as_str(),
            10.5,
            style.text_primary,
        ));
        let scratch_color = if row.scratch_events == 0 {
            style.text_secondary
        } else if row.scratch_events >= 3 {
            style.status_error
        } else {
            style.status_warn
        };
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                col_scratch,
                ry + 5.0,
                inner_w * 0.15,
                15.0,
                canvas_w,
                canvas_h,
            ),
            format!("{} {COPY_UNIT_COUNT}", row.scratch_events),
            10.5,
            scratch_color,
        ));
        let delta_text = if row.endpoint_delta_ms >= 0 {
            format!("+{} {COPY_UNIT_MS}", row.endpoint_delta_ms)
        } else {
            format!("{} {COPY_UNIT_MS}", row.endpoint_delta_ms)
        };
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                col_delta,
                ry + 5.0,
                inner_w * 0.17,
                15.0,
                canvas_w,
                canvas_h,
            ),
            delta_text,
            10.5,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            bounded_rect(col_semi, ry + 5.0, inner_w * 0.18, 15.0, canvas_w, canvas_h),
            semi_state_label(row.semi_state),
            10.5,
            style.text_secondary,
        ));

        let (pill_bg, pill_border, pill_text) = disposition_colors(row.disposition, style);
        let pill_w = (inner_w * 0.21 - 6.0).max(0.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounded_rect(col_disp, ry + 3.0, pill_w, row_h - 6.0, canvas_w, canvas_h),
            radii: [4.0; 4],
            fill: pill_bg,
            stroke: pill_border,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                col_disp + 6.0,
                ry + 5.0,
                (pill_w - 12.0).max(0.0),
                15.0,
                canvas_w,
                canvas_h,
            ),
            disposition_label(row.disposition),
            10.0,
            pill_text,
        ));
    }

    render_count
}

fn push_semi_e10_panel(
    cmds: &mut Vec<Draw2dCommand>,
    minutes: [u32; 6],
    rect: Rect,
    style: &CmpThemeStyle,
    canvas_w: f32,
    canvas_h: f32,
) {
    push_card(cmds, rect, style);
    let pad = 14.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + pad,
            rect.origin.y + 10.0,
            inner_w,
            18.0,
            canvas_w,
            canvas_h,
        ),
        COPY_SECTION_SEMI_BAR,
        12.0,
        style.text_primary,
    ));

    let bar_y = rect.origin.y + 36.0;
    let bar_h = 18.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounded_rect(
            rect.origin.x + pad,
            bar_y,
            inner_w,
            bar_h,
            canvas_w,
            canvas_h,
        ),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let total: u64 = minutes.iter().map(|m| *m as u64).sum();
    let colors = [
        style.status_ok,
        style.accent,
        style.accent_soft,
        style.status_warn,
        style.status_error,
        style.text_secondary,
    ];
    let labels = [
        copy_value("semi_productive"),
        copy_value("semi_standby"),
        copy_value("semi_engineering"),
        copy_value("semi_scheduled_down"),
        copy_value("semi_unscheduled_down"),
        copy_value("semi_non_scheduled"),
    ];

    if total > 0 {
        let mut cur_x = rect.origin.x + pad;
        let right_edge = rect.origin.x + pad + inner_w;
        for (idx, val) in minutes.iter().enumerate() {
            if *val == 0 {
                continue;
            }
            let frac = (*val as f32) / (total as f32);
            let seg_w = (inner_w * frac).min((right_edge - cur_x).max(0.0));
            if seg_w >= 1.0 {
                cmds.push(Draw2dCommand::Rect {
                    rect: bounded_rect(cur_x, bar_y + 1.0, seg_w, bar_h - 2.0, canvas_w, canvas_h),
                    fill: colors[idx],
                    stroke: style.none,
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                cur_x += seg_w;
            }
        }
    }

    let legend_top = bar_y + bar_h + 12.0;
    let col_w = (inner_w * 0.5).max(0.0);
    for (idx, label) in labels.iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let lx = rect.origin.x + pad + col * col_w;
        let ly = legend_top + row * 26.0;
        let pct = match (minutes[idx] as u64).saturating_mul(100).checked_div(total) {
            Some(val) => val as u32,
            None => 0,
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                (lx + 5.0).clamp(0.0, canvas_w),
                (ly + 8.0).clamp(0.0, canvas_h),
            ),
            radius: 4.0,
            fill: colors[idx],
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                lx + 14.0,
                ly + 1.0,
                (col_w - 18.0).max(0.0),
                15.0,
                canvas_w,
                canvas_h,
            ),
            format!("{label} {pct}%"),
            10.0,
            style.text_secondary,
        ));
    }
}

fn push_endpoint_delta_panel(
    cmds: &mut Vec<Draw2dCommand>,
    bucket_counts: [usize; 4],
    rect: Rect,
    style: &CmpThemeStyle,
    canvas_w: f32,
    canvas_h: f32,
) {
    push_card(cmds, rect, style);
    let pad = 14.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + pad,
            rect.origin.y + 10.0,
            inner_w,
            18.0,
            canvas_w,
            canvas_h,
        ),
        COPY_SECTION_DELTA_DIST,
        12.0,
        style.text_primary,
    ));

    let mut max_raw = 1usize;
    for count in bucket_counts {
        if count > max_raw {
            max_raw = count;
        }
    }
    let max_count = max_raw as f32;
    let rows = [
        (COPY_BUCKET_EARLY, bucket_counts[0], style.accent),
        (COPY_BUCKET_NOMINAL, bucket_counts[1], style.status_ok),
        (COPY_BUCKET_OVERPOLISH, bucket_counts[2], style.status_warn),
        (COPY_BUCKET_ABORT, bucket_counts[3], style.status_error),
    ];

    let start_y = rect.origin.y + 38.0;
    let track_x = rect.origin.x + pad + 72.0;
    let track_w = (inner_w - 118.0).max(0.0);
    for (idx, (label, count, color)) in rows.into_iter().enumerate() {
        let ry = start_y + (idx as f32) * 30.0;
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + pad,
                ry + 2.0,
                68.0,
                15.0,
                canvas_w,
                canvas_h,
            ),
            label,
            10.5,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounded_rect(track_x, ry + 3.0, track_w, 12.0, canvas_w, canvas_h),
            radii: [3.0; 4],
            fill: style.sunken_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = if count == 0 {
            0.0
        } else {
            (track_w * ((count as f32) / max_count))
                .max(4.0)
                .min(track_w)
        };
        if fill_w > 0.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: bounded_rect(track_x, ry + 3.0, fill_w, 12.0, canvas_w, canvas_h),
                radii: [3.0; 4],
                fill: color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                track_x + track_w + 8.0,
                ry + 2.0,
                38.0,
                15.0,
                canvas_w,
                canvas_h,
            ),
            format!("{count} {COPY_UNIT_WAFER}"),
            10.0,
            style.text_primary,
        ));
    }
}

fn push_audit_summary_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CmpYieldLedgerViewState,
    disp_counts: [usize; 4],
    rect: Rect,
    style: &CmpThemeStyle,
    canvas_w: f32,
    canvas_h: f32,
) {
    push_card(cmds, rect, style);
    let pad = 14.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + pad,
            rect.origin.y + 10.0,
            inner_w,
            18.0,
            canvas_w,
            canvas_h,
        ),
        COPY_SECTION_SUMMARY,
        12.0,
        style.text_primary,
    ));

    let (badge_fill, badge_border, badge_text, badge_label, desc_text) = if state.checksum_valid {
        (
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
            copy_value("checksum_ok"),
            COPY_AUDIT_DESC_OK,
        )
    } else {
        (
            style.status_error_soft,
            style.status_error,
            style.status_error,
            copy_value("checksum_err"),
            COPY_AUDIT_DESC_ERR,
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounded_rect(
            rect.origin.x + pad,
            rect.origin.y + 36.0,
            122.0,
            24.0,
            canvas_w,
            canvas_h,
        ),
        radii: [5.0; 4],
        fill: badge_fill,
        stroke: badge_border,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + pad + 10.0,
            rect.origin.y + 41.0,
            102.0,
            15.0,
            canvas_w,
            canvas_h,
        ),
        badge_label,
        10.5,
        badge_text,
    ));
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + pad,
            rect.origin.y + 68.0,
            inner_w,
            16.0,
            canvas_w,
            canvas_h,
        ),
        desc_text,
        10.0,
        style.text_secondary,
    ));

    let summary_items = [
        (copy_value("disp_pass"), disp_counts[0], style.status_ok),
        (copy_value("disp_rework"), disp_counts[1], style.accent),
        (copy_value("disp_hold"), disp_counts[2], style.status_warn),
        (copy_value("disp_scrap"), disp_counts[3], style.status_error),
    ];
    let col_w = (inner_w * 0.5).max(0.0);
    let base_y = rect.origin.y + 96.0;
    for (idx, (label, count, color)) in summary_items.into_iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let ix = rect.origin.x + pad + col * col_w;
        let iy = base_y + row * 28.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounded_rect(ix, iy + 3.0, 4.0, 14.0, canvas_w, canvas_h),
            radii: [2.0; 4],
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                ix + 10.0,
                iy + 2.0,
                (col_w - 14.0).max(0.0),
                16.0,
                canvas_w,
                canvas_h,
            ),
            format!("{label}：{count} {COPY_UNIT_WAFER}"),
            10.5,
            style.text_primary,
        ));
    }
}

pub fn render_cmp_yield_ledger_view(
    state: &CmpYieldLedgerViewState,
    width: f32,
    height: f32,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, usize) {
    let canvas_w = sanitize_dimension(width, 1280.0);
    let canvas_h = sanitize_dimension(height, 760.0);
    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::Rect {
        rect: bounded_rect(0.0, 0.0, canvas_w, canvas_h, canvas_w, canvas_h),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 16.0;
    push_header(&mut cmds, state, canvas_w, canvas_h, pad, &style);

    let kpi_rect = bounded_rect(
        pad,
        70.0,
        (canvas_w - pad * 2.0).max(0.0),
        56.0,
        canvas_w,
        canvas_h,
    );
    push_kpi_strip(&mut cmds, state, kpi_rect, &style, canvas_w, canvas_h);

    let footer_h = 34.0;
    let body_top = 138.0;
    let body_h = (canvas_h - footer_h - pad - body_top).max(0.0);
    let col_gap = 12.0;
    let right_w = ((canvas_w - pad * 2.0) * 0.34).clamp(240.0, 420.0);
    let left_w = (canvas_w - pad * 2.0 - right_w - col_gap).max(0.0);

    let filtered_rows: Vec<&CmpWaferRow> = state
        .rows
        .iter()
        .filter(|row| row_matches_filter(row, state.active_filter))
        .collect();

    let table_rect = bounded_rect(pad, body_top, left_w, body_h, canvas_w, canvas_h);
    let rendered_rows = push_ledger_table(
        &mut cmds,
        &filtered_rows,
        table_rect,
        &style,
        canvas_w,
        canvas_h,
    );

    let right_x = pad + left_w + col_gap;
    let panel_gap = 10.0;
    let semi_h = 152.0_f32.min(body_h);
    let delta_h = 172.0_f32.min((body_h - semi_h - panel_gap).max(0.0));
    let summary_y = body_top + semi_h + panel_gap + delta_h + panel_gap;
    let summary_h = (body_top + body_h - summary_y).max(0.0);

    push_semi_e10_panel(
        &mut cmds,
        state.semi_state_minutes,
        bounded_rect(right_x, body_top, right_w, semi_h, canvas_w, canvas_h),
        &style,
        canvas_w,
        canvas_h,
    );

    let bucket_counts = count_endpoint_buckets(&state.rows);
    push_endpoint_delta_panel(
        &mut cmds,
        bucket_counts,
        bounded_rect(
            right_x,
            body_top + semi_h + panel_gap,
            right_w,
            delta_h,
            canvas_w,
            canvas_h,
        ),
        &style,
        canvas_w,
        canvas_h,
    );

    let disp_counts = count_dispositions(&state.rows);
    push_audit_summary_panel(
        &mut cmds,
        state,
        disp_counts,
        bounded_rect(right_x, summary_y, right_w, summary_h, canvas_w, canvas_h),
        &style,
        canvas_w,
        canvas_h,
    );

    let footer_y = (canvas_h - footer_h).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: bounded_rect(0.0, footer_y, canvas_w, footer_h, canvas_w, canvas_h),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, footer_y),
        end: Vec2::new(canvas_w, footer_y),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    let projected_total = cmds.len().saturating_add(3);
    let (budget_text, budget_color) = if projected_total <= CMP_LEDGER_MAX_DRAW_COMMANDS {
        (COPY_FOOTER_BUDGET_OK, style.status_ok)
    } else {
        (COPY_FOOTER_BUDGET_OVER, style.status_error)
    };
    cmds.push(Draw2dCommand::text(
        bounded_rect(pad, footer_y + 9.0, 260.0, 16.0, canvas_w, canvas_h),
        format!(
            "{COPY_FOOTER_RENDERED}：{rendered_rows} / {} {COPY_UNIT_WAFER}",
            filtered_rows.len()
        ),
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        bounded_rect(pad + 280.0, footer_y + 9.0, 280.0, 16.0, canvas_w, canvas_h),
        format!("{budget_text}：{projected_total} / {CMP_LEDGER_MAX_DRAW_COMMANDS}"),
        10.5,
        budget_color,
    ));
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            (canvas_w - pad - 240.0).max(pad),
            footer_y + 9.0,
            240.0,
            16.0,
            canvas_w,
            canvas_h,
        ),
        format!("{COPY_COMBINED_LIMIT_LABEL}：{CMP_COMBINED_MAX_DRAW_COMMANDS}"),
        10.5,
        style.text_secondary,
    ));

    let count = cmds.len();
    (cmds, count)
}
