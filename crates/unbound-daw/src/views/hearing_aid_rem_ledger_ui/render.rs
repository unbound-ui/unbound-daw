use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use super::copy::{
    COPY_ACTION_APPROVE, COPY_ACTION_EXPORT_CSV, COPY_ACTION_RETEST, COPY_CHART_TITLE,
    COPY_CHART_ZERO_REF, COPY_COL_DEVIATION, COPY_COL_FREQ, COPY_COL_REIG, COPY_COL_REUG,
    COPY_COL_VERDICT, COPY_DEFAULT_GRADE_LABEL, COPY_DEFAULT_SESSION_CODE, COPY_EMPTY_CHECKSUM,
    COPY_EMPTY_ROWS, COPY_FILTER_ALL, COPY_FILTER_EXCEEDED, COPY_FILTER_PASSED,
    COPY_FILTER_SHOWN_PREFIX, COPY_GRADE_MILD_KW, COPY_GRADE_MODERATE_KW, COPY_GRADE_NORMAL_KW,
    COPY_KPI_EXCEEDED, COPY_KPI_MAX_DEV, COPY_KPI_PASSED, COPY_KPI_TOTAL, COPY_LABEL_CHECKSUM,
    COPY_PANEL_TITLE, COPY_SECTION_LEDGER, COPY_STATUS_ALL_PASSED, COPY_STATUS_HAS_EXCEEDED,
    COPY_STATUS_NO_DATA, COPY_UNIT_COUNT, COPY_UNIT_DB, COPY_UNIT_HZ, COPY_VERDICT_EXCEEDED,
    COPY_VERDICT_PASS,
};
use super::state::{
    HEARING_AID_REM_MAX_DRAW_COMMANDS, HearingAidRemLedgerViewState, REM_LEDGER_MAX_VISIBLE_ROWS,
    RemLedgerFilter, RemLedgerRenderStats, RemLedgerRowVm, RemLedgerViewport,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const TOP_BAR_H: f32 = 54.0;
const OVERVIEW_H: f32 = 132.0;
const FOOTER_H: f32 = 64.0;
const FILTER_BAR_H: f32 = 38.0;
const HEADER_ROW_H: f32 = 30.0;
const DATA_ROW_H: f32 = 34.0;
const MAX_CHART_BARS: usize = 12;
const MAX_COMMANDS_PER_ROW: usize = 12;
const RESERVED_FOOTER_COMMANDS: usize = 24;
const DEV_CHART_MAX_DB: f32 = 10.0;

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn token_color(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn border_width(tokens: &StudioThemeTokens) -> f32 {
    if tokens.id.is_high_contrast() {
        2.0
    } else {
        1.0
    }
}

fn push_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Token,
    stroke: Token,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: token_color(fill),
        stroke: token_color(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Token,
    stroke: Token,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::Rect {
        rect,
        fill: token_color(fill),
        stroke: token_color(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_line(cmds: &mut Vec<Draw2dCommand>, start: Vec2, end: Vec2, color: Token, width: f32) {
    cmds.push(Draw2dCommand::Line {
        start,
        end,
        color: token_color(color),
        width,
        opacity: 1.0,
    });
}

fn push_dot(cmds: &mut Vec<Draw2dCommand>, center: Vec2, radius: f32, fill: Token) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: token_color(fill),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    text: impl Into<String>,
    font_size: f32,
    color: Token,
    weight: u16,
    align_x: AlignX,
) {
    cmds.push(Draw2dCommand::Text {
        bounds,
        text: text.into(),
        font_size,
        color: token_color(color),
        weight,
        align_x,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });
}

fn grade_tokens(label: &str) -> (Token, Token) {
    if label.contains(COPY_GRADE_NORMAL_KW) {
        (Token::SUCCESS_SOFT, Token::SUCCESS)
    } else if label.contains(COPY_GRADE_MILD_KW) || label.contains(COPY_GRADE_MODERATE_KW) {
        (Token::WARNING_SOFT, Token::WARNING)
    } else {
        (Token::SECONDARY_SOFT, Token::ERROR)
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HearingAidRemLedgerViewState,
    bw: f32,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, TOP_BAR_H),
        8.0,
        Token::SURFACE_RAISED,
        Token::OUTLINE,
        bw,
    );

    let (status_token, status_text) = if state.rows.is_empty() {
        (Token::DISABLED, COPY_STATUS_NO_DATA)
    } else if state.exceeded_count() > 0 {
        (Token::ERROR, COPY_STATUS_HAS_EXCEEDED)
    } else {
        (Token::SUCCESS, COPY_STATUS_ALL_PASSED)
    };

    push_dot(
        cmds,
        Vec2::new(x + 20.0, y + TOP_BAR_H * 0.5),
        5.0,
        status_token,
    );

    push_text(
        cmds,
        clamped_rect(x + 34.0, y + 8.0, 320.0, TOP_BAR_H - 16.0),
        COPY_PANEL_TITLE,
        16.0,
        Token::ON_SURFACE,
        700,
        AlignX::Left,
    );

    let session_text = if state.clinic_session_code.trim().is_empty() {
        COPY_DEFAULT_SESSION_CODE
    } else {
        state.clinic_session_code.trim()
    };
    let session_w = 200.0_f32.min((w - 580.0).max(120.0));
    let session_x = x + 362.0;
    push_card(
        cmds,
        clamped_rect(session_x, y + 11.0, session_w, TOP_BAR_H - 22.0),
        6.0,
        Token::SURFACE,
        Token::OUTLINE,
        bw,
    );
    push_text(
        cmds,
        clamped_rect(
            session_x + 10.0,
            y + 11.0,
            session_w - 20.0,
            TOP_BAR_H - 22.0,
        ),
        session_text,
        12.0,
        Token::SECONDARY,
        500,
        AlignX::Center,
    );

    let grade_text = if state.who_grade_label_zh.trim().is_empty() {
        COPY_DEFAULT_GRADE_LABEL
    } else {
        state.who_grade_label_zh.trim()
    };
    let (grade_bg, grade_fg) = grade_tokens(grade_text);
    let status_w = 166.0;
    let status_x = x + w - status_w - 12.0;
    let grade_w = 178.0;
    let grade_x = (status_x - grade_w - 10.0).max(session_x + session_w + 10.0);

    push_card(
        cmds,
        clamped_rect(grade_x, y + 11.0, grade_w, TOP_BAR_H - 22.0),
        6.0,
        grade_bg,
        grade_fg,
        bw,
    );
    push_text(
        cmds,
        clamped_rect(grade_x + 8.0, y + 11.0, grade_w - 16.0, TOP_BAR_H - 22.0),
        grade_text,
        12.0,
        grade_fg,
        600,
        AlignX::Center,
    );

    push_card(
        cmds,
        clamped_rect(status_x, y + 11.0, status_w, TOP_BAR_H - 22.0),
        6.0,
        Token::SURFACE,
        status_token,
        bw,
    );
    push_text(
        cmds,
        clamped_rect(status_x + 8.0, y + 11.0, status_w - 16.0, TOP_BAR_H - 22.0),
        status_text,
        12.0,
        status_token,
        600,
        AlignX::Center,
    );
}

fn render_kpi_tile(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    bw: f32,
    label: &str,
    value: String,
    accent: Token,
) {
    push_card(cmds, rect, 6.0, Token::SURFACE, Token::OUTLINE, bw);
    push_rect(
        cmds,
        clamped_rect(
            rect.origin.x + 1.0,
            rect.origin.y + 8.0,
            3.0,
            rect.size.y - 16.0,
        ),
        accent,
        Token::NONE,
        0.0,
    );
    push_text(
        cmds,
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 8.0,
            rect.size.x - 22.0,
            18.0,
        ),
        label,
        11.0,
        Token::SECONDARY,
        500,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 28.0,
            rect.size.x - 22.0,
            (rect.size.y - 34.0).max(18.0),
        ),
        value,
        18.0,
        accent,
        700,
        AlignX::Left,
    );
}

fn render_overview_band(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HearingAidRemLedgerViewState,
    bw: f32,
    x: f32,
    y: f32,
    w: f32,
) {
    let left_w = (w * 0.46).max(320.0);
    let right_x = x + left_w + SECTION_GAP;
    let right_w = (w - left_w - SECTION_GAP).max(260.0);

    push_card(
        cmds,
        clamped_rect(x, y, left_w, OVERVIEW_H),
        8.0,
        Token::SURFACE_RAISED,
        Token::OUTLINE,
        bw,
    );

    let pad = 10.0;
    let gap = 8.0;
    let tile_w = ((left_w - pad * 2.0 - gap) * 0.5).max(80.0);
    let tile_h = ((OVERVIEW_H - pad * 2.0 - gap) * 0.5).max(40.0);

    let total = state.rows.len();
    let passed = state.passed_count();
    let exceeded = state.exceeded_count();
    let max_dev = state.max_abs_deviation_db();

    render_kpi_tile(
        cmds,
        clamped_rect(x + pad, y + pad, tile_w, tile_h),
        bw,
        COPY_KPI_TOTAL,
        format!("{total} {COPY_UNIT_COUNT}"),
        Token::PRIMARY,
    );
    render_kpi_tile(
        cmds,
        clamped_rect(x + pad + tile_w + gap, y + pad, tile_w, tile_h),
        bw,
        COPY_KPI_PASSED,
        format!("{passed} {COPY_UNIT_COUNT}"),
        Token::SUCCESS,
    );
    render_kpi_tile(
        cmds,
        clamped_rect(x + pad, y + pad + tile_h + gap, tile_w, tile_h),
        bw,
        COPY_KPI_EXCEEDED,
        format!("{exceeded} {COPY_UNIT_COUNT}"),
        if exceeded > 0 {
            Token::ERROR
        } else {
            Token::SUCCESS
        },
    );
    render_kpi_tile(
        cmds,
        clamped_rect(
            x + pad + tile_w + gap,
            y + pad + tile_h + gap,
            tile_w,
            tile_h,
        ),
        bw,
        COPY_KPI_MAX_DEV,
        format!("{max_dev:.1} {COPY_UNIT_DB}"),
        if max_dev > 3.0 {
            Token::WARNING
        } else {
            Token::ACCENT
        },
    );

    push_card(
        cmds,
        clamped_rect(right_x, y, right_w, OVERVIEW_H),
        8.0,
        Token::SURFACE_RAISED,
        Token::OUTLINE,
        bw,
    );

    push_text(
        cmds,
        clamped_rect(right_x + 12.0, y + 8.0, right_w - 140.0, 20.0),
        COPY_CHART_TITLE,
        12.0,
        Token::ON_SURFACE,
        600,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(right_x + right_w - 124.0, y + 8.0, 112.0, 20.0),
        COPY_CHART_ZERO_REF,
        11.0,
        Token::SECONDARY,
        500,
        AlignX::Right,
    );

    let plot_x = right_x + 14.0;
    let plot_y = y + 32.0;
    let plot_w = (right_w - 28.0).max(80.0);
    let plot_h = OVERVIEW_H - 44.0;
    let mid_y = plot_y + plot_h * 0.5;

    push_rect(
        cmds,
        clamped_rect(plot_x, plot_y, plot_w, plot_h),
        Token::SURFACE_SUNKEN,
        Token::DIVIDER,
        1.0,
    );
    push_line(
        cmds,
        Vec2::new(plot_x + 4.0, mid_y),
        Vec2::new(plot_x + plot_w - 4.0, mid_y),
        Token::OUTLINE_STRONG,
        1.0,
    );

    let bar_count = state.rows.len().min(MAX_CHART_BARS);
    if bar_count > 0 {
        let slot_w = (plot_w - 16.0) / (bar_count as f32);
        let bar_w = (slot_w * 0.56).clamp(6.0, 28.0);
        let half_h = (plot_h * 0.42).max(8.0);
        for (idx, row) in state.rows.iter().take(bar_count).enumerate() {
            let err = row
                .sanitized_target_error_db()
                .clamp(-DEV_CHART_MAX_DB, DEV_CHART_MAX_DB);
            let frac = err / DEV_CHART_MAX_DB;
            let bar_h = (frac.abs() * half_h).max(3.0);
            let bx = plot_x + 8.0 + (idx as f32) * slot_w + (slot_w - bar_w) * 0.5;
            let by = if frac >= 0.0 { mid_y - bar_h } else { mid_y };
            let bar_color = if row.within_tolerance {
                Token::SUCCESS
            } else {
                Token::ERROR
            };
            push_rect(
                cmds,
                clamped_rect(bx, by, bar_w, bar_h),
                bar_color,
                Token::NONE,
                0.0,
            );
        }
    }
}

fn render_filter_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    bw: f32,
    label: &str,
    active: bool,
) {
    let (bg, border, fg) = if active {
        (Token::PRIMARY, Token::PRIMARY, Token::ON_PRIMARY)
    } else {
        (Token::SURFACE, Token::OUTLINE, Token::SECONDARY)
    };
    push_card(cmds, rect, 6.0, bg, border, bw);
    push_text(
        cmds,
        clamped_rect(
            rect.origin.x + 6.0,
            rect.origin.y,
            rect.size.x - 12.0,
            rect.size.y,
        ),
        label,
        12.0,
        fg,
        if active { 700 } else { 500 },
        AlignX::Center,
    );
}

fn render_table_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &RemLedgerRowVm,
    idx: usize,
    x: f32,
    y: f32,
    w: f32,
    col_x: [f32; 5],
    col_w: [f32; 5],
) {
    let row_bg = if idx % 2 == 0 {
        Token::SURFACE
    } else {
        Token::SURFACE_RAISED
    };
    push_rect(
        cmds,
        clamped_rect(x + 2.0, y, w - 4.0, DATA_ROW_H - 1.0),
        row_bg,
        Token::NONE,
        0.0,
    );
    push_line(
        cmds,
        Vec2::new(x + 8.0, y + DATA_ROW_H - 1.0),
        Vec2::new(x + w - 8.0, y + DATA_ROW_H - 1.0),
        Token::DIVIDER,
        1.0,
    );

    let reug = row.sanitized_reug_db();
    let reig = row.sanitized_reig_db();
    let err = row.sanitized_target_error_db();

    push_text(
        cmds,
        clamped_rect(col_x[0] + 10.0, y, col_w[0] - 16.0, DATA_ROW_H),
        format!("{} {COPY_UNIT_HZ}", row.freq_hz),
        12.0,
        Token::ON_SURFACE,
        600,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(col_x[1] + 8.0, y, col_w[1] - 16.0, DATA_ROW_H),
        format!("{reug:+.1} {COPY_UNIT_DB}"),
        12.0,
        Token::SECONDARY,
        500,
        AlignX::Right,
    );
    push_text(
        cmds,
        clamped_rect(col_x[2] + 8.0, y, col_w[2] - 16.0, DATA_ROW_H),
        format!("{reig:+.1} {COPY_UNIT_DB}"),
        12.0,
        Token::ON_SURFACE,
        600,
        AlignX::Right,
    );

    let (badge_bg, badge_fg, verdict_text) = if row.within_tolerance {
        (Token::SUCCESS_SOFT, Token::SUCCESS, COPY_VERDICT_PASS)
    } else {
        (Token::SECONDARY_SOFT, Token::ERROR, COPY_VERDICT_EXCEEDED)
    };

    push_text(
        cmds,
        clamped_rect(col_x[3] + 8.0, y, col_w[3] - 16.0, DATA_ROW_H),
        format!("{err:+.1} {COPY_UNIT_DB}"),
        12.0,
        badge_fg,
        700,
        AlignX::Right,
    );

    let pill_w = 92.0_f32.min((col_w[4] - 16.0).max(56.0));
    let pill_x = col_x[4] + (col_w[4] - pill_w) * 0.5;
    push_card(
        cmds,
        clamped_rect(pill_x, y + 6.0, pill_w, DATA_ROW_H - 12.0),
        5.0,
        badge_bg,
        badge_fg,
        1.0,
    );
    push_text(
        cmds,
        clamped_rect(pill_x + 4.0, y + 6.0, pill_w - 8.0, DATA_ROW_H - 12.0),
        verdict_text,
        11.0,
        badge_fg,
        600,
        AlignX::Center,
    );
}

fn render_ledger_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HearingAidRemLedgerViewState,
    bw: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> usize {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        Token::SURFACE,
        Token::OUTLINE,
        bw,
    );

    let filtered = state.filtered_rows();

    push_text(
        cmds,
        clamped_rect(x + 14.0, y + 6.0, 220.0, FILTER_BAR_H - 8.0),
        COPY_SECTION_LEDGER,
        13.0,
        Token::ON_SURFACE,
        700,
        AlignX::Left,
    );

    let pill_w = 88.0;
    let pill_h = 26.0;
    let pill_y = y + 7.0;
    let pill_x0 = x + 236.0;
    render_filter_pill(
        cmds,
        clamped_rect(pill_x0, pill_y, pill_w, pill_h),
        bw,
        COPY_FILTER_ALL,
        state.filter == RemLedgerFilter::All,
    );
    render_filter_pill(
        cmds,
        clamped_rect(pill_x0 + pill_w + 8.0, pill_y, pill_w, pill_h),
        bw,
        COPY_FILTER_PASSED,
        state.filter == RemLedgerFilter::PassedOnly,
    );
    render_filter_pill(
        cmds,
        clamped_rect(pill_x0 + (pill_w + 8.0) * 2.0, pill_y, pill_w, pill_h),
        bw,
        COPY_FILTER_EXCEEDED,
        state.filter == RemLedgerFilter::ExceededOnly,
    );

    push_text(
        cmds,
        clamped_rect(x + w - 180.0, y + 6.0, 166.0, FILTER_BAR_H - 8.0),
        format!(
            "{COPY_FILTER_SHOWN_PREFIX} {} {COPY_UNIT_COUNT}",
            filtered.len()
        ),
        11.0,
        Token::SECONDARY,
        500,
        AlignX::Right,
    );

    let header_y = y + FILTER_BAR_H;
    push_rect(
        cmds,
        clamped_rect(x + 1.0, header_y, w - 2.0, HEADER_ROW_H),
        Token::HEADER_BG,
        Token::DIVIDER,
        1.0,
    );

    let fractions: [f32; 5] = [0.20, 0.21, 0.21, 0.20, 0.18];
    let mut col_x = [0.0_f32; 5];
    let mut col_w = [0.0_f32; 5];
    let mut cursor_x = x;
    for i in 0..5 {
        col_x[i] = cursor_x;
        col_w[i] = w * fractions[i];
        cursor_x += col_w[i];
    }

    let headers = [
        (COPY_COL_FREQ, AlignX::Left),
        (COPY_COL_REUG, AlignX::Right),
        (COPY_COL_REIG, AlignX::Right),
        (COPY_COL_DEVIATION, AlignX::Right),
        (COPY_COL_VERDICT, AlignX::Center),
    ];
    for (i, (label, align)) in headers.into_iter().enumerate() {
        push_text(
            cmds,
            clamped_rect(col_x[i] + 8.0, header_y, col_w[i] - 16.0, HEADER_ROW_H),
            label,
            12.0,
            Token::SECONDARY,
            600,
            align,
        );
    }

    let body_y = header_y + HEADER_ROW_H;
    let body_h = (y + h - body_y - 6.0).max(0.0);

    if filtered.is_empty() {
        let empty_w = 340.0_f32.min((w - 40.0).max(120.0));
        let empty_h = 56.0_f32.min(body_h.max(36.0));
        let empty_x = x + (w - empty_w) * 0.5;
        let empty_y = body_y + ((body_h - empty_h) * 0.5).max(8.0);
        push_card(
            cmds,
            clamped_rect(empty_x, empty_y, empty_w, empty_h),
            8.0,
            Token::SURFACE_RAISED,
            Token::OUTLINE,
            bw,
        );
        push_text(
            cmds,
            clamped_rect(
                empty_x + 12.0,
                empty_y + 8.0,
                empty_w - 24.0,
                empty_h - 16.0,
            ),
            COPY_EMPTY_ROWS,
            13.0,
            Token::SECONDARY,
            600,
            AlignX::Center,
        );
        return 0;
    }

    let max_fit_rows = ((body_h / DATA_ROW_H).floor() as usize).min(REM_LEDGER_MAX_VISIBLE_ROWS);
    let mut rendered = 0usize;
    for (idx, row) in filtered.into_iter().take(max_fit_rows).enumerate() {
        if cmds.len() + MAX_COMMANDS_PER_ROW + RESERVED_FOOTER_COMMANDS
            > HEARING_AID_REM_MAX_DRAW_COMMANDS
        {
            break;
        }
        let ry = body_y + (idx as f32) * DATA_ROW_H;
        render_table_row(cmds, row, idx, x, ry, w, col_x, col_w);
        rendered += 1;
    }
    rendered
}

fn render_footer_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HearingAidRemLedgerViewState,
    bw: f32,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FOOTER_H),
        8.0,
        Token::SURFACE_RAISED,
        Token::OUTLINE,
        bw,
    );

    push_text(
        cmds,
        clamped_rect(x + 14.0, y + 10.0, 140.0, 18.0),
        COPY_LABEL_CHECKSUM,
        11.0,
        Token::SECONDARY,
        600,
        AlignX::Left,
    );

    let checksum_text = if state.checksum_hex.trim().is_empty() {
        COPY_EMPTY_CHECKSUM
    } else {
        state.checksum_hex.trim()
    };
    push_text(
        cmds,
        clamped_rect(x + 14.0, y + 30.0, 340.0, 22.0),
        checksum_text,
        12.0,
        Token::ACCENT,
        600,
        AlignX::Left,
    );

    let btn_h = 34.0;
    let btn_y = y + (FOOTER_H - btn_h) * 0.5;
    let btn_w = 132.0;
    let gap = 10.0;
    let export_x = x + w - btn_w - 14.0;
    let retest_x = export_x - btn_w - gap;
    let approve_x = retest_x - btn_w - gap;

    push_card(
        cmds,
        clamped_rect(approve_x, btn_y, btn_w, btn_h),
        6.0,
        Token::PRIMARY,
        Token::PRIMARY,
        bw,
    );
    push_text(
        cmds,
        clamped_rect(approve_x + 6.0, btn_y, btn_w - 12.0, btn_h),
        COPY_ACTION_APPROVE,
        12.0,
        Token::ON_PRIMARY,
        700,
        AlignX::Center,
    );

    push_card(
        cmds,
        clamped_rect(retest_x, btn_y, btn_w, btn_h),
        6.0,
        Token::WARNING_SOFT,
        Token::WARNING,
        bw,
    );
    push_text(
        cmds,
        clamped_rect(retest_x + 6.0, btn_y, btn_w - 12.0, btn_h),
        COPY_ACTION_RETEST,
        12.0,
        Token::WARNING,
        600,
        AlignX::Center,
    );

    push_card(
        cmds,
        clamped_rect(export_x, btn_y, btn_w, btn_h),
        6.0,
        Token::SURFACE,
        Token::OUTLINE_STRONG,
        bw,
    );
    push_text(
        cmds,
        clamped_rect(export_x + 6.0, btn_y, btn_w - 12.0, btn_h),
        COPY_ACTION_EXPORT_CSV,
        12.0,
        Token::ON_SURFACE,
        600,
        AlignX::Center,
    );
}

#[must_use]
pub fn render_hearing_aid_rem_ledger_view(
    state: &HearingAidRemLedgerViewState,
    viewport: RemLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RemLedgerRenderStats) {
    if !viewport.is_valid() {
        return (
            Vec::new(),
            RemLedgerRenderStats {
                total_commands: 0,
                rows_rendered: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let bw = border_width(tokens);
    let w = viewport.width.max(760.0);
    let h = viewport.height.max(460.0);

    let mut cmds = Vec::with_capacity(256);

    push_card(
        &mut cmds,
        clamped_rect(0.0, 0.0, w, h),
        10.0,
        Token::SURFACE_SUNKEN,
        Token::OUTLINE,
        bw,
    );

    let inner_x = OUTER_PAD;
    let inner_w = (w - OUTER_PAD * 2.0).max(320.0);

    let top_y = OUTER_PAD;
    render_top_bar(&mut cmds, state, bw, inner_x, top_y, inner_w);

    let overview_y = top_y + TOP_BAR_H + SECTION_GAP;
    render_overview_band(&mut cmds, state, bw, inner_x, overview_y, inner_w);

    let footer_y = h - OUTER_PAD - FOOTER_H;
    let ledger_y = overview_y + OVERVIEW_H + SECTION_GAP;
    let ledger_h = (footer_y - SECTION_GAP - ledger_y).max(120.0);

    let rows_rendered =
        render_ledger_section(&mut cmds, state, bw, inner_x, ledger_y, inner_w, ledger_h);

    render_footer_bar(&mut cmds, state, bw, inner_x, footer_y, inner_w);

    let total_commands = cmds.len();
    let stats = RemLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= HEARING_AID_REM_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
