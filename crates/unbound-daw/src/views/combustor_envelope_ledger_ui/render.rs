use crate::views::combustor_envelope_ledger_ui::copy::copy_text;
use crate::views::combustor_envelope_ledger_ui::state::{
    COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS, CombustorEnvelopeLedgerViewState,
    EnvelopeLedgerFilter, EnvelopeLedgerRenderStats, EnvelopeLedgerRowVm, EnvelopeLedgerViewport,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 10.0;
const HEADER_HEIGHT: f32 = 62.0;
const KPI_HEIGHT: f32 = 58.0;
const FILTER_BAR_HEIGHT: f32 = 42.0;
const TABLE_HEADER_HEIGHT: f32 = 32.0;
const FOOTER_HEIGHT: f32 = 48.0;
const ROW_HEIGHT: f32 = 44.0;
const ROW_GAP: f32 = 4.0;
const MAX_VISIBLE_ROWS_HARD_CAP: usize = 64;
const COMMANDS_PER_ROW_BUDGET: usize = 10;
const FOOTER_RESERVED_COMMANDS: usize = 16;

fn color_token(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn format_metric(value: f32, decimals: usize) -> String {
    if !value.is_finite() {
        return String::from("--");
    }
    match decimals {
        1 => format!("{value:.1}"),
        2 => format!("{value:.2}"),
        3 => format!("{value:.3}"),
        _ => format!("{value:.0}"),
    }
}

fn severity_badge_tokens(row: &EnvelopeLedgerRowVm) -> (Token, Token, Token) {
    if row.requires_emergency_trip || row.severity_rank >= 3 {
        (Token::ERROR, Token::ERROR, Token::ON_PRIMARY)
    } else if row.severity_rank == 2 {
        (Token::WARNING_SOFT, Token::WARNING, Token::WARNING)
    } else if row.severity_rank == 1 {
        (Token::PRIMARY_SOFT, Token::PRIMARY, Token::PRIMARY)
    } else {
        (Token::SUCCESS_SOFT, Token::SUCCESS, Token::SUCCESS)
    }
}

fn pressure_token(row: &EnvelopeLedgerRowVm) -> Token {
    if row.requires_emergency_trip || row.severity_rank >= 3 {
        Token::ERROR
    } else if row.severity_rank == 2 {
        Token::WARNING
    } else if row.severity_rank == 1 {
        Token::PRIMARY
    } else {
        Token::ON_SURFACE
    }
}

fn rayleigh_token(rayleigh_index: f32) -> Token {
    if !rayleigh_index.is_finite() {
        Token::SECONDARY
    } else if rayleigh_index >= 0.65 {
        Token::ERROR
    } else if rayleigh_index >= 0.30 {
        Token::WARNING
    } else if rayleigh_index > 0.0 {
        Token::PRIMARY
    } else {
        Token::SUCCESS
    }
}

fn push_text(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: String,
    token: Token,
    size: f32,
    align_x: AlignX,
) {
    commands.push(Draw2dCommand::Text {
        rect,
        text,
        color: color_token(token),
        size,
        align_x,
        align_y: AlignY::Center,
        elide: ElideMode::End,
    });
}

pub fn render_combustor_envelope_ledger_view(
    state: &CombustorEnvelopeLedgerViewState,
    viewport: EnvelopeLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, EnvelopeLedgerRenderStats) {
    let _tokens = StudioThemeTokens::for_theme(theme);
    let vp = viewport.sanitized();
    let transparent = color_token(Token::NONE);

    let mut commands = Vec::with_capacity(256);

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, vp.width, vp.height),
        color: color_token(Token::SURFACE_SUNKEN),
    });

    let inner_x = OUTER_PAD;
    let inner_w = (vp.width - OUTER_PAD * 2.0).max(320.0);
    let mut cursor_y = OUTER_PAD;

    let header_rect = Rect::new(inner_x, cursor_y, inner_w, HEADER_HEIGHT);
    commands.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radius: 8.0,
        fill: color_token(Token::HEADER_BG),
        border: color_token(Token::OUTLINE),
        border_width: 1.0,
    });

    push_text(
        &mut commands,
        Rect::new(inner_x + 14.0, cursor_y + 8.0, inner_w * 0.58, 24.0),
        String::from(copy_text("panel_title")),
        Token::ON_SURFACE,
        17.0,
        AlignX::Left,
    );

    let campaign_line = format!(
        "{}：{}  ·  {}：{}",
        copy_text("label_campaign"),
        state.campaign_code,
        copy_text("label_standard"),
        state.standard_label_zh
    );
    push_text(
        &mut commands,
        Rect::new(inner_x + 14.0, cursor_y + 34.0, inner_w * 0.68, 20.0),
        campaign_line,
        Token::SECONDARY,
        11.5,
        AlignX::Left,
    );

    let checksum_w = (inner_w * 0.27).clamp(210.0, 320.0);
    let checksum_x = inner_x + inner_w - checksum_w - 12.0;
    let checksum_rect = Rect::new(checksum_x, cursor_y + 13.0, checksum_w, 36.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: checksum_rect,
        radius: 6.0,
        fill: color_token(Token::SURFACE_RAISED),
        border: color_token(Token::OUTLINE),
        border_width: 1.0,
    });
    push_text(
        &mut commands,
        Rect::new(checksum_x + 10.0, cursor_y + 13.0, checksum_w - 20.0, 36.0),
        format!("{}：{}", copy_text("label_checksum"), state.checksum_hex),
        Token::PRIMARY,
        11.5,
        AlignX::Right,
    );

    cursor_y += HEADER_HEIGHT + SECTION_GAP;

    let total_count = state.rows.len();
    let mut watch_count: usize = 0;
    let mut runback_count: usize = 0;
    let mut trip_count: usize = 0;
    for row in &state.rows {
        if row.requires_emergency_trip || row.severity_rank >= 3 {
            trip_count += 1;
        } else if row.severity_rank == 2 {
            runback_count += 1;
        } else if row.severity_rank == 1 {
            watch_count += 1;
        }
    }

    let kpi_items = [
        (
            copy_text("summary_total"),
            total_count,
            Token::ON_SURFACE,
            Token::OUTLINE,
        ),
        (
            copy_text("summary_watch"),
            watch_count,
            Token::PRIMARY,
            Token::PRIMARY,
        ),
        (
            copy_text("summary_runback"),
            runback_count,
            Token::WARNING,
            Token::WARNING,
        ),
        (
            copy_text("summary_trip"),
            trip_count,
            Token::ERROR,
            Token::ERROR,
        ),
    ];
    let kpi_gap = 10.0;
    let kpi_w = (inner_w - kpi_gap * 3.0) / 4.0;
    for (idx, (label, count, accent_token, border_token)) in kpi_items.iter().enumerate() {
        let card_x = inner_x + (kpi_w + kpi_gap) * idx as f32;
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(card_x, cursor_y, kpi_w, KPI_HEIGHT),
            radius: 7.0,
            fill: color_token(Token::SURFACE),
            border: color_token(*border_token),
            border_width: 1.0,
        });
        push_text(
            &mut commands,
            Rect::new(card_x + 12.0, cursor_y + 7.0, kpi_w - 24.0, 18.0),
            String::from(*label),
            Token::SECONDARY,
            11.5,
            AlignX::Left,
        );
        push_text(
            &mut commands,
            Rect::new(card_x + 12.0, cursor_y + 27.0, kpi_w - 24.0, 24.0),
            format!("{count}"),
            *accent_token,
            19.0,
            AlignX::Left,
        );
    }

    cursor_y += KPI_HEIGHT + SECTION_GAP;

    let filter_bar_rect = Rect::new(inner_x, cursor_y, inner_w, FILTER_BAR_HEIGHT);
    commands.push(Draw2dCommand::RoundedRect {
        rect: filter_bar_rect,
        radius: 7.0,
        fill: color_token(Token::SURFACE),
        border: color_token(Token::OUTLINE),
        border_width: 1.0,
    });

    let filters = [
        (EnvelopeLedgerFilter::AllRecords, copy_text("filter_all")),
        (
            EnvelopeLedgerFilter::WatchAndAbove,
            copy_text("filter_watch"),
        ),
        (
            EnvelopeLedgerFilter::RunbackAndAbove,
            copy_text("filter_runback"),
        ),
        (EnvelopeLedgerFilter::TripOnly, copy_text("filter_trip")),
    ];
    let pill_w = 132.0;
    let pill_h = 28.0;
    let pill_y = cursor_y + (FILTER_BAR_HEIGHT - pill_h) * 0.5;
    for (idx, (filter_kind, label)) in filters.iter().enumerate() {
        let active = state.filter == *filter_kind;
        let pill_x = inner_x + 10.0 + (pill_w + 8.0) * idx as f32;
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pill_x, pill_y, pill_w, pill_h),
            radius: 14.0,
            fill: color_token(if active {
                Token::PRIMARY
            } else {
                Token::SURFACE_RAISED
            }),
            border: color_token(if active {
                Token::PRIMARY
            } else {
                Token::OUTLINE
            }),
            border_width: 1.0,
        });
        push_text(
            &mut commands,
            Rect::new(pill_x + 6.0, pill_y, pill_w - 12.0, pill_h),
            String::from(*label),
            if active {
                Token::ON_PRIMARY
            } else {
                Token::ON_SURFACE
            },
            11.5,
            AlignX::Center,
        );
    }

    let filtered_rows: Vec<&EnvelopeLedgerRowVm> = state
        .rows
        .iter()
        .filter(|row| state.filter.matches_row(row))
        .collect();

    let count_badge_w = 180.0;
    push_text(
        &mut commands,
        Rect::new(
            inner_x + inner_w - count_badge_w - 12.0,
            cursor_y,
            count_badge_w,
            FILTER_BAR_HEIGHT,
        ),
        format!(
            "{}：{} / {}",
            copy_text("label_visible_rows"),
            filtered_rows.len(),
            total_count
        ),
        Token::SECONDARY,
        11.5,
        AlignX::Right,
    );

    cursor_y += FILTER_BAR_HEIGHT + SECTION_GAP;

    let footer_y = vp.height - OUTER_PAD - FOOTER_HEIGHT;
    let table_h = (footer_y - SECTION_GAP - cursor_y).max(120.0);
    let table_rect = Rect::new(inner_x, cursor_y, inner_w, table_h);
    commands.push(Draw2dCommand::RoundedRect {
        rect: table_rect,
        radius: 8.0,
        fill: color_token(Token::SURFACE),
        border: color_token(Token::OUTLINE),
        border_width: 1.0,
    });

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(
            inner_x + 1.0,
            cursor_y + 1.0,
            inner_w - 2.0,
            TABLE_HEADER_HEIGHT,
        ),
        color: color_token(Token::HEADER_BG),
    });
    commands.push(Draw2dCommand::Line {
        from: Vec2::new(inner_x + 1.0, cursor_y + TABLE_HEADER_HEIGHT),
        to: Vec2::new(inner_x + inner_w - 1.0, cursor_y + TABLE_HEADER_HEIGHT),
        color: color_token(Token::DIVIDER),
        width: 1.0,
    });

    let col_cond_x = inner_x + 14.0;
    let col_cond_w = inner_w * 0.34;
    let col_load_x = col_cond_x + col_cond_w + 8.0;
    let col_load_w = inner_w * 0.19;
    let col_press_x = col_load_x + col_load_w + 8.0;
    let col_press_w = inner_w * 0.14;
    let col_ray_x = col_press_x + col_press_w + 8.0;
    let col_ray_w = inner_w * 0.13;
    let col_grade_x = col_ray_x + col_ray_w + 8.0;
    let col_grade_w = (inner_x + inner_w - col_grade_x - 12.0).max(96.0);

    let header_cols = [
        (
            col_cond_x,
            col_cond_w,
            copy_text("col_condition"),
            AlignX::Left,
        ),
        (
            col_load_x,
            col_load_w,
            copy_text("col_load_equiv"),
            AlignX::Right,
        ),
        (
            col_press_x,
            col_press_w,
            copy_text("col_pressure"),
            AlignX::Right,
        ),
        (
            col_ray_x,
            col_ray_w,
            copy_text("col_rayleigh"),
            AlignX::Right,
        ),
        (
            col_grade_x,
            col_grade_w,
            copy_text("col_grade"),
            AlignX::Center,
        ),
    ];
    for (cx, cw, title, align) in header_cols {
        push_text(
            &mut commands,
            Rect::new(cx, cursor_y, cw, TABLE_HEADER_HEIGHT),
            String::from(title),
            Token::SECONDARY,
            11.5,
            align,
        );
    }

    let body_top = cursor_y + TABLE_HEADER_HEIGHT + 6.0;
    let body_h = (table_h - TABLE_HEADER_HEIGHT - 12.0).max(ROW_HEIGHT);
    let rows_fit_viewport = ((body_h + ROW_GAP) / (ROW_HEIGHT + ROW_GAP))
        .floor()
        .max(1.0) as usize;
    let remaining_budget_cmds = COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS
        .saturating_sub(commands.len() + FOOTER_RESERVED_COMMANDS);
    let rows_fit_budget = remaining_budget_cmds / COMMANDS_PER_ROW_BUDGET;
    let max_rows_to_render = rows_fit_viewport
        .min(rows_fit_budget)
        .min(MAX_VISIBLE_ROWS_HARD_CAP);

    let mut rows_rendered: usize = 0;

    if filtered_rows.is_empty() {
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(inner_x + 24.0, body_top + 18.0, inner_w - 48.0, 64.0),
            radius: 6.0,
            fill: color_token(Token::SURFACE_RAISED),
            border: transparent,
            border_width: 0.0,
        });
        push_text(
            &mut commands,
            Rect::new(inner_x + 32.0, body_top + 18.0, inner_w - 64.0, 64.0),
            String::from(copy_text("empty_rows")),
            Token::SECONDARY,
            13.5,
            AlignX::Center,
        );
    } else {
        for (idx, row) in filtered_rows.iter().take(max_rows_to_render).enumerate() {
            let row_y = body_top + (ROW_HEIGHT + ROW_GAP) * idx as f32;
            let selected = state.selected_record_id == Some(row.record_id);
            let row_fill = if selected {
                Token::SELECTION
            } else if idx % 2 == 0 {
                Token::SURFACE_RAISED
            } else {
                Token::SURFACE
            };
            let row_border = if selected {
                Token::OUTLINE_STRONG
            } else {
                Token::NONE
            };

            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(inner_x + 8.0, row_y, inner_w - 16.0, ROW_HEIGHT),
                radius: 6.0,
                fill: color_token(row_fill),
                border: color_token(row_border),
                border_width: if selected { 1.5 } else { 0.0 },
            });

            let condition_text = if row.requires_emergency_trip {
                format!(
                    "#{} {} [{}]",
                    row.record_id,
                    row.condition_label_zh,
                    copy_text("badge_trip_required")
                )
            } else if selected {
                format!(
                    "#{} {} [{}]",
                    row.record_id,
                    row.condition_label_zh,
                    copy_text("badge_selected")
                )
            } else {
                format!("#{} {}", row.record_id, row.condition_label_zh)
            };
            push_text(
                &mut commands,
                Rect::new(col_cond_x, row_y, col_cond_w, ROW_HEIGHT),
                condition_text,
                Token::ON_SURFACE,
                12.5,
                AlignX::Left,
            );

            let load_equiv_text = format!(
                "{}% / {}",
                format_metric(row.load_pct, 1),
                format_metric(row.equivalence_ratio, 3)
            );
            push_text(
                &mut commands,
                Rect::new(col_load_x, row_y, col_load_w, ROW_HEIGHT),
                load_equiv_text,
                Token::ON_SURFACE,
                12.0,
                AlignX::Right,
            );

            let pressure_text = format!("{} 千帕", format_metric(row.pressure_kpa_rms, 2));
            push_text(
                &mut commands,
                Rect::new(col_press_x, row_y, col_press_w, ROW_HEIGHT),
                pressure_text,
                pressure_token(row),
                12.0,
                AlignX::Right,
            );

            let rayleigh_text = format_metric(row.rayleigh_index, 3);
            push_text(
                &mut commands,
                Rect::new(col_ray_x, row_y, col_ray_w, ROW_HEIGHT),
                rayleigh_text,
                rayleigh_token(row.rayleigh_index),
                12.0,
                AlignX::Right,
            );

            let (badge_fill, badge_border, badge_fg) = severity_badge_tokens(row);
            let badge_h = 26.0;
            let badge_y = row_y + (ROW_HEIGHT - badge_h) * 0.5;
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(col_grade_x + 4.0, badge_y, col_grade_w - 8.0, badge_h),
                radius: 13.0,
                fill: color_token(badge_fill),
                border: color_token(badge_border),
                border_width: 1.0,
            });
            push_text(
                &mut commands,
                Rect::new(col_grade_x + 8.0, badge_y, col_grade_w - 16.0, badge_h),
                row.grade_label_zh.clone(),
                badge_fg,
                11.5,
                AlignX::Center,
            );

            rows_rendered += 1;
        }
    }

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, footer_y, inner_w, FOOTER_HEIGHT),
        radius: 8.0,
        fill: color_token(Token::HEADER_BG),
        border: color_token(Token::OUTLINE),
        border_width: 1.0,
    });

    let actions = [
        (
            copy_text("action_pilot_tune"),
            Token::PRIMARY_SOFT,
            Token::PRIMARY,
            Token::PRIMARY,
        ),
        (
            copy_text("action_runback"),
            Token::WARNING_SOFT,
            Token::WARNING,
            Token::WARNING,
        ),
        (
            copy_text("action_export_csv"),
            Token::SURFACE_RAISED,
            Token::OUTLINE,
            Token::ON_SURFACE,
        ),
    ];
    let btn_w = 138.0;
    let btn_h = 30.0;
    let btn_y = footer_y + (FOOTER_HEIGHT - btn_h) * 0.5;
    for (idx, (label, fill_t, border_t, fg_t)) in actions.iter().enumerate() {
        let btn_x = inner_x + 12.0 + (btn_w + 10.0) * idx as f32;
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(btn_x, btn_y, btn_w, btn_h),
            radius: 6.0,
            fill: color_token(*fill_t),
            border: color_token(*border_t),
            border_width: 1.0,
        });
        push_text(
            &mut commands,
            Rect::new(btn_x + 6.0, btn_y, btn_w - 12.0, btn_h),
            String::from(*label),
            *fg_t,
            11.5,
            AlignX::Center,
        );
    }

    let projected_total = commands.len() + 1;
    let budget_text = format!(
        "{}：{} / {}",
        copy_text("label_budget"),
        projected_total,
        COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS
    );
    push_text(
        &mut commands,
        Rect::new(inner_x + inner_w - 220.0, footer_y, 206.0, FOOTER_HEIGHT),
        budget_text,
        Token::SECONDARY,
        11.5,
        AlignX::Right,
    );

    let total_commands = commands.len();
    let stats = EnvelopeLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}
