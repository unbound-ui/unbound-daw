use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::well_cement_acceptance_ledger_ui::copy;
use crate::views::well_cement_acceptance_ledger_ui::state::{
    CementIntervalRowVm, CementLedgerFilter, CementLedgerRenderStats, CementLedgerViewport,
    LEDGER_MAX_VISIBLE_ROWS, LedgerSummaryMetrics, WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS,
    WellCementAcceptanceLedgerViewState, compute_summary_metrics, filtered_rows,
};
use unbound_ui::math::{Point, Rect};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

struct LedgerThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    is_hc: bool,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    header_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_primary: Draw2dColor,
    primary: Draw2dColor,
    primary_soft: Draw2dColor,
    selection: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> LedgerThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.75, copy::COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.75, copy::COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.85, copy::COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.5, copy::COPY_THEME_HC),
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::OUTLINE)
    };
    LedgerThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        is_hc,
        canvas_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        panel_bg: Draw2dColor::Token(Token::SURFACE),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        header_bg: Draw2dColor::Token(Token::HEADER_BG),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::ON_SURFACE),
        text_secondary: Draw2dColor::Token(Token::SECONDARY),
        text_on_primary: Draw2dColor::Token(Token::ON_PRIMARY),
        primary: Draw2dColor::Token(Token::PRIMARY),
        primary_soft: Draw2dColor::Token(Token::PRIMARY_SOFT),
        selection: Draw2dColor::Token(Token::SELECTION),
        success: Draw2dColor::Token(Token::SUCCESS),
        success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        warning: Draw2dColor::Token(Token::WARNING),
        warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        error: Draw2dColor::Token(Token::ERROR),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    cmds.push(Draw2dCommand::Text {
        bounds,
        text,
        font_size,
        color,
        weight,
        align_x,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });
}

fn grade_colors(style: &LedgerThemeStyle, rank: u8) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
    match rank {
        0 => (style.success_soft, style.success, style.success),
        1 => (style.primary_soft, style.primary, style.primary),
        2 => (style.warning_soft, style.warning, style.warning),
        _ => (style.card_bg, style.error, style.error),
    }
}

fn interface_label(row: &CementIntervalRowVm) -> &'static str {
    match row.grade_rank {
        0 => copy::COPY_IFACE_BOTH_OK,
        1 => copy::COPY_IFACE_FIRST_OK,
        2 => copy::COPY_IFACE_MICRO,
        _ => copy::COPY_IFACE_POOR,
    }
}

fn action_status_label(row: &CementIntervalRowVm) -> &'static str {
    if row.grade_rank >= 3 {
        copy::COPY_STATUS_SQUEEZE
    } else if row.grade_rank == 2 || row.requires_remediation {
        copy::COPY_STATUS_RELOG
    } else {
        copy::COPY_STATUS_READY
    }
}

fn draw_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WellCementAcceptanceLedgerViewState,
    style: &LedgerThemeStyle,
    rect: Rect,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let export_w = 132.0;
    let theme_w = 88.0;
    let right_reserved = export_w + theme_w + 38.0;
    let title_w = (rect.size.width - right_reserved).max(160.0);

    push_text(
        cmds,
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 8.0, title_w, 24.0),
        String::from(copy::COPY_PANEL_TITLE),
        17.0,
        style.text_primary,
        600,
        AlignX::Left,
    );

    let subtitle = if state.well_completion_code.trim().is_empty() {
        String::from(copy::COPY_SUBTITLE_DEFAULT)
    } else if state.standard_label_zh.trim().is_empty() {
        state.well_completion_code.clone()
    } else {
        format!(
            "{} · {}",
            state.well_completion_code.trim(),
            state.standard_label_zh.trim()
        )
    };
    push_text(
        cmds,
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 32.0, title_w, 18.0),
        subtitle,
        11.5,
        style.text_secondary,
        400,
        AlignX::Left,
    );

    let export_rect = Rect::new(
        rect.origin.x + rect.size.width - export_w - 14.0,
        rect.origin.y + 13.0,
        export_w,
        32.0,
    );
    let theme_rect = Rect::new(
        export_rect.origin.x - theme_w - 10.0,
        rect.origin.y + 13.0,
        theme_w,
        32.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    push_text(
        cmds,
        theme_rect,
        String::from(style.theme_label),
        12.0,
        style.text_secondary,
        500,
        AlignX::Center,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: export_rect,
        radii: [6.0; 4],
        fill: style.primary,
        stroke: if style.is_hc {
            style.border_strong
        } else {
            style.none
        },
        stroke_width: if style.is_hc {
            style.stroke_strong
        } else {
            0.0
        },
        opacity: 1.0,
    });
    push_text(
        cmds,
        export_rect,
        String::from(copy::COPY_ACTION_EXPORT_CSV),
        12.0,
        style.text_on_primary,
        600,
        AlignX::Center,
    );
}

fn draw_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    metrics: LedgerSummaryMetrics,
    style: &LedgerThemeStyle,
    rect: Rect,
) {
    let gap = 12.0;
    let card_w = ((rect.size.width - gap * 3.0) / 4.0).max(80.0);

    let cards = [
        (
            copy::COPY_KPI_TOTAL_ZONES,
            format!("{} {}", metrics.total_count, copy::COPY_KPI_UNIT_SEG),
            copy::COPY_KPI_SUB_TOTAL,
            style.primary,
        ),
        (
            copy::COPY_KPI_QUALIFIED_RATE,
            format!("{:.1}%", metrics.qualified_percent),
            copy::COPY_KPI_SUB_QUALIFIED,
            style.success,
        ),
        (
            copy::COPY_KPI_REMEDIATION,
            format!("{} {}", metrics.remediation_count, copy::COPY_KPI_UNIT_SEG),
            copy::COPY_KPI_SUB_REMEDIATION,
            if metrics.channeling_count > 0 {
                style.error
            } else if metrics.remediation_count > 0 {
                style.warning
            } else {
                style.success
            },
        ),
        (
            copy::COPY_KPI_MEAN_BI,
            format!("{:.2}", metrics.mean_bond_index),
            copy::COPY_KPI_SUB_MEAN_BI,
            style.primary,
        ),
    ];

    for (idx, (label, value, sub, accent)) in cards.iter().enumerate() {
        let card_x = rect.origin.x + (idx as f32) * (card_w + gap);
        let card_rect = Rect::new(card_x, rect.origin.y, card_w, rect.size.height);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [8.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                card_x + 12.0,
                rect.origin.y + 12.0,
                3.0,
                rect.size.height - 24.0,
            ),
            fill: *accent,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        push_text(
            cmds,
            Rect::new(card_x + 24.0, rect.origin.y + 10.0, card_w - 34.0, 18.0),
            String::from(*label),
            12.0,
            style.text_secondary,
            500,
            AlignX::Left,
        );
        push_text(
            cmds,
            Rect::new(card_x + 24.0, rect.origin.y + 30.0, card_w - 34.0, 28.0),
            value.clone(),
            22.0,
            style.text_primary,
            700,
            AlignX::Left,
        );
        push_text(
            cmds,
            Rect::new(card_x + 24.0, rect.origin.y + 60.0, card_w - 34.0, 16.0),
            String::from(*sub),
            11.0,
            style.text_secondary,
            400,
            AlignX::Left,
        );
    }
}

fn draw_filter_and_action_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WellCementAcceptanceLedgerViewState,
    style: &LedgerThemeStyle,
    rect: Rect,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let filters = [
        (
            CementLedgerFilter::AllIntervals,
            copy::COPY_FILTER_ALL,
            110.0,
        ),
        (
            CementLedgerFilter::QualifiedOnly,
            copy::COPY_FILTER_QUALIFIED,
            122.0,
        ),
        (
            CementLedgerFilter::MicroannulusAndPoor,
            copy::COPY_FILTER_MICROANNULUS,
            112.0,
        ),
        (
            CementLedgerFilter::ChannelingRejectOnly,
            copy::COPY_FILTER_CHANNELING,
            124.0,
        ),
    ];

    let mut cursor_x = rect.origin.x + 12.0;
    let pill_y = rect.origin.y + 9.0;
    let pill_h = 30.0;

    for (filter_kind, label, width) in filters {
        let active = state.filter == filter_kind;
        let pill_rect = Rect::new(cursor_x, pill_y, width, pill_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [6.0; 4],
            fill: if active {
                style.primary_soft
            } else {
                style.card_bg
            },
            stroke: if active {
                style.primary
            } else {
                style.border_subtle
            },
            stroke_width: if active {
                style.stroke_strong
            } else {
                style.stroke_base
            },
            opacity: 1.0,
        });
        push_text(
            cmds,
            pill_rect,
            String::from(label),
            12.0,
            if active {
                style.primary
            } else {
                style.text_secondary
            },
            if active { 600 } else { 500 },
            AlignX::Center,
        );
        cursor_x += width + 8.0;
    }

    let squeeze_w = 128.0;
    let accept_w = 118.0;
    let squeeze_rect = Rect::new(
        rect.origin.x + rect.size.width - squeeze_w - 12.0,
        pill_y,
        squeeze_w,
        pill_h,
    );
    let accept_rect = Rect::new(
        squeeze_rect.origin.x - accept_w - 8.0,
        pill_y,
        accept_w,
        pill_h,
    );

    if accept_rect.origin.x > cursor_x + 8.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: accept_rect,
            radii: [6.0; 4],
            fill: style.success_soft,
            stroke: style.success,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        push_text(
            cmds,
            accept_rect,
            String::from(copy::COPY_ACTION_ACCEPT),
            12.0,
            style.success,
            600,
            AlignX::Center,
        );

        cmds.push(Draw2dCommand::RoundedRect {
            rect: squeeze_rect,
            radii: [6.0; 4],
            fill: style.warning_soft,
            stroke: style.warning,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        push_text(
            cmds,
            squeeze_rect,
            String::from(copy::COPY_ACTION_SQUEEZE),
            12.0,
            style.warning,
            600,
            AlignX::Center,
        );
    }
}

fn draw_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WellCementAcceptanceLedgerViewState,
    rows: &[&CementIntervalRowVm],
    style: &LedgerThemeStyle,
    rect: Rect,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let header_h = 34.0;
    let header_rect = Rect::new(
        rect.origin.x + 1.0,
        rect.origin.y + 1.0,
        rect.size.width - 2.0,
        header_h,
    );
    cmds.push(Draw2dCommand::Rect {
        rect: header_rect,
        fill: style.header_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Point::new(rect.origin.x, rect.origin.y + header_h),
        end: Point::new(rect.origin.x + rect.size.width, rect.origin.y + header_h),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    let w = rect.size.width - 24.0;
    let col_zone_x = rect.origin.x + 12.0;
    let col_zone_w = w * 0.25;
    let col_depth_x = col_zone_x + col_zone_w;
    let col_depth_w = w * 0.16;
    let col_bi_x = col_depth_x + col_depth_w;
    let col_bi_w = w * 0.15;
    let col_vdl_x = col_bi_x + col_bi_w;
    let col_vdl_w = w * 0.14;
    let col_iface_x = col_vdl_x + col_vdl_w;
    let col_iface_w = w * 0.10;
    let col_grade_x = col_iface_x + col_iface_w;
    let col_grade_w = w * 0.11;
    let col_act_x = col_grade_x + col_grade_w;
    let col_act_w = (w * 0.09).max(60.0);

    let header_cols = [
        (col_zone_x, col_zone_w, copy::COPY_COL_ZONE, AlignX::Left),
        (
            col_depth_x,
            col_depth_w,
            copy::COPY_COL_DEPTH_SPAN,
            AlignX::Left,
        ),
        (col_bi_x, col_bi_w, copy::COPY_COL_BOND_INDEX, AlignX::Left),
        (
            col_vdl_x,
            col_vdl_w,
            copy::COPY_COL_VDL_FORMATION,
            AlignX::Left,
        ),
        (
            col_iface_x,
            col_iface_w,
            copy::COPY_COL_INTERFACES,
            AlignX::Center,
        ),
        (
            col_grade_x,
            col_grade_w,
            copy::COPY_COL_GRADE,
            AlignX::Center,
        ),
        (
            col_act_x,
            col_act_w,
            copy::COPY_COL_ACTION_STATUS,
            AlignX::Right,
        ),
    ];

    for (x, cw, label, align) in header_cols {
        push_text(
            cmds,
            Rect::new(x, rect.origin.y + 1.0, cw, header_h),
            String::from(label),
            12.0,
            style.text_secondary,
            600,
            align,
        );
    }

    let body_y = rect.origin.y + header_h + 2.0;
    let body_h = (rect.size.height - header_h - 6.0).max(40.0);

    if rows.is_empty() {
        let empty_box = Rect::new(
            rect.origin.x + 24.0,
            body_y + (body_h * 0.5 - 38.0).max(12.0),
            (rect.size.width - 48.0).max(120.0),
            76.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_box,
            radii: [8.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        push_text(
            cmds,
            Rect::new(
                empty_box.origin.x + 12.0,
                empty_box.origin.y + 14.0,
                empty_box.size.width - 24.0,
                24.0,
            ),
            String::from(copy::COPY_EMPTY_ROWS),
            14.0,
            style.text_primary,
            600,
            AlignX::Center,
        );
        push_text(
            cmds,
            Rect::new(
                empty_box.origin.x + 12.0,
                empty_box.origin.y + 42.0,
                empty_box.size.width - 24.0,
                20.0,
            ),
            String::from(copy::COPY_EMPTY_HINT),
            11.5,
            style.text_secondary,
            400,
            AlignX::Center,
        );
        return 0;
    }

    let row_h = 34.0;
    let max_fit = ((body_h / row_h).floor() as usize).max(1);
    let visible_count = rows.len().min(LEDGER_MAX_VISIBLE_ROWS).min(max_fit);

    for (idx, row) in rows.iter().take(visible_count).enumerate() {
        let y = body_y + (idx as f32) * row_h;
        let row_rect = Rect::new(rect.origin.x + 4.0, y, rect.size.width - 8.0, row_h - 2.0);
        let selected = state.selected_interval_id == Some(row.interval_id);

        if selected {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [5.0; 4],
                fill: style.selection,
                stroke: style.primary,
                stroke_width: style.stroke_base,
                opacity: 1.0,
            });
        } else if idx % 2 == 1 {
            cmds.push(Draw2dCommand::Rect {
                rect: row_rect,
                fill: style.card_bg,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 0.65,
            });
        }

        push_text(
            cmds,
            Rect::new(col_zone_x, y, col_zone_w - 8.0, row_h - 2.0),
            format!("#{} {}", row.interval_id, row.zone_label_zh),
            12.0,
            style.text_primary,
            if selected { 600 } else { 500 },
            AlignX::Left,
        );

        let top_d = if row.top_depth_m.is_finite() {
            row.top_depth_m
        } else {
            0.0
        };
        let bot_d = if row.bottom_depth_m.is_finite() {
            row.bottom_depth_m
        } else {
            0.0
        };
        push_text(
            cmds,
            Rect::new(col_depth_x, y, col_depth_w - 8.0, row_h - 2.0),
            format!("{:.1}–{:.1} 米", top_d, bot_d),
            11.5,
            style.text_secondary,
            400,
            AlignX::Left,
        );

        let bi = if row.bond_index.is_finite() {
            row.bond_index.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (badge_bg, badge_border, badge_text) = grade_colors(style, row.grade_rank);
        let bar_w = (col_bi_w - 58.0).clamp(32.0, 96.0);
        let bar_y = y + (row_h - 8.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(col_bi_x, bar_y, bar_w, 6.0),
            radii: [3.0; 4],
            fill: style.header_bg,
            stroke: style.divider,
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(col_bi_x, bar_y, (bar_w * bi).max(3.0), 6.0),
            radii: [3.0; 4],
            fill: badge_text,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        push_text(
            cmds,
            Rect::new(col_bi_x + bar_w + 6.0, y, 44.0, row_h - 2.0),
            format!("{:.2}", bi),
            11.5,
            style.text_primary,
            600,
            AlignX::Left,
        );

        let vdl = if row.formation_wave_ratio.is_finite() {
            row.formation_wave_ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        push_text(
            cmds,
            Rect::new(col_vdl_x, y, col_vdl_w - 8.0, row_h - 2.0),
            format!("{:.0}%", vdl * 100.0),
            11.5,
            style.text_primary,
            500,
            AlignX::Left,
        );

        push_text(
            cmds,
            Rect::new(col_iface_x, y, col_iface_w, row_h - 2.0),
            String::from(interface_label(row)),
            11.0,
            style.text_secondary,
            500,
            AlignX::Center,
        );

        let pill_w = (col_grade_w - 14.0).clamp(62.0, 96.0);
        let pill_x = col_grade_x + (col_grade_w - pill_w) * 0.5;
        let pill_rect = Rect::new(pill_x, y + 5.0, pill_w, row_h - 12.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [10.0; 4],
            fill: badge_bg,
            stroke: badge_border,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        push_text(
            cmds,
            pill_rect,
            row.grade_label_zh.clone(),
            11.0,
            badge_text,
            600,
            AlignX::Center,
        );

        push_text(
            cmds,
            Rect::new(col_act_x, y, col_act_w, row_h - 2.0),
            String::from(action_status_label(row)),
            11.0,
            if row.requires_remediation || row.grade_rank >= 2 {
                badge_text
            } else {
                style.text_secondary
            },
            500,
            AlignX::Right,
        );

        cmds.push(Draw2dCommand::Line {
            start: Point::new(rect.origin.x + 8.0, y + row_h - 1.0),
            end: Point::new(rect.origin.x + rect.size.width - 8.0, y + row_h - 1.0),
            color: style.divider,
            width: 0.75,
            opacity: 0.7,
        });
    }

    visible_count
}

fn draw_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WellCementAcceptanceLedgerViewState,
    style: &LedgerThemeStyle,
    rect: Rect,
    rows_rendered: usize,
    filtered_len: usize,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let selected_text = match state.selected_interval_id {
        Some(id) => match state.rows.iter().find(|r| r.interval_id == id) {
            Some(row) => format!(
                "{}：#{} {}（{:.1}–{:.1} 米 · 胶结指数 {:.2} · {}）",
                copy::COPY_DETAIL_HEADING,
                row.interval_id,
                row.zone_label_zh,
                row.top_depth_m,
                row.bottom_depth_m,
                row.bond_index.clamp(0.0, 1.0),
                row.grade_label_zh
            ),
            None => String::from(copy::COPY_DETAIL_NONE),
        },
        None => String::from(copy::COPY_DETAIL_NONE),
    };

    let left_w = (rect.size.width * 0.46).max(160.0);
    push_text(
        cmds,
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y,
            left_w,
            rect.size.height,
        ),
        selected_text,
        11.5,
        style.text_primary,
        500,
        AlignX::Left,
    );

    let checksum_display = if state.checksum_hex.trim().is_empty() {
        format!("{}：未生成", copy::COPY_LABEL_CHECKSUM)
    } else {
        format!(
            "{}：{}",
            copy::COPY_LABEL_CHECKSUM,
            state.checksum_hex.trim()
        )
    };
    let mid_w = (rect.size.width * 0.28).max(120.0);
    push_text(
        cmds,
        Rect::new(
            rect.origin.x + 14.0 + left_w,
            rect.origin.y,
            mid_w,
            rect.size.height,
        ),
        checksum_display,
        11.0,
        style.text_secondary,
        400,
        AlignX::Center,
    );

    let predicted_total = cmds.len() + 1;
    let right_w = (rect.size.width - left_w - mid_w - 28.0).max(110.0);
    push_text(
        cmds,
        Rect::new(
            rect.origin.x + rect.size.width - right_w - 12.0,
            rect.origin.y,
            right_w,
            rect.size.height,
        ),
        format!(
            "{}{}/{} · {}{}/{}",
            copy::COPY_FOOTER_VISIBLE,
            rows_rendered,
            filtered_len,
            copy::COPY_FOOTER_BUDGET,
            predicted_total,
            WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS
        ),
        11.0,
        style.text_secondary,
        500,
        AlignX::Right,
    );
}

pub fn render_well_cement_acceptance_ledger_view(
    state: &WellCementAcceptanceLedgerViewState,
    viewport: CementLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CementLedgerRenderStats) {
    let width = viewport.width;
    let height = viewport.height;
    if !width.is_finite() || !height.is_finite() || width < 320.0 || height < 240.0 {
        return (
            Vec::new(),
            CementLedgerRenderStats {
                total_commands: 0,
                rows_rendered: 0,
                within_budget: true,
            },
        );
    }

    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 16.0;
    let content_w = (width - pad * 2.0).max(200.0);

    let header_rect = Rect::new(pad, 14.0, content_w, 58.0);
    draw_header(&mut cmds, state, &style, header_rect);

    let filtered = filtered_rows(state);
    let metrics = compute_summary_metrics(state, filtered.len());

    let kpi_rect = Rect::new(pad, 84.0, content_w, 86.0);
    draw_kpi_row(&mut cmds, metrics, &style, kpi_rect);

    let bar_rect = Rect::new(pad, 182.0, content_w, 48.0);
    draw_filter_and_action_bar(&mut cmds, state, &style, bar_rect);

    let footer_h = 38.0;
    let table_y = 242.0;
    let table_h = (height - table_y - footer_h - 24.0).max(120.0);
    let table_rect = Rect::new(pad, table_y, content_w, table_h);
    let rows_rendered = draw_ledger_table(&mut cmds, state, &filtered, &style, table_rect);

    let footer_rect = Rect::new(pad, height - footer_h - 12.0, content_w, footer_h);
    draw_footer(
        &mut cmds,
        state,
        &style,
        footer_rect,
        rows_rendered,
        filtered.len(),
    );

    if cmds.len() > WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS {
        cmds.truncate(WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS);
    }

    let total_commands = cmds.len();
    let stats = CementLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
