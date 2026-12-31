use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use super::copy::{
    COPY_ACTION_APPROVE, COPY_ACTION_CLOSE, COPY_ACTION_EXPORT, COPY_CHECKSUM_PENDING,
    COPY_COL_ACTION, COPY_COL_CATEGORY, COPY_COL_STATUS, COPY_COL_TIME, COPY_COL_ZONE,
    COPY_COOLDOWN_TAG, COPY_EMPTY_HINT, COPY_EMPTY_ROWS, COPY_FILTER_ALL, COPY_FILTER_COOLDOWN,
    COPY_FILTER_PATCH, COPY_FILTER_TRIM, COPY_FOOTER_BUDGET_PREFIX, COPY_FOOTER_OF_PREFIX,
    COPY_FOOTER_SHOWN_PREFIX, COPY_KPI_COOLDOWN, COPY_KPI_PATCH, COPY_KPI_TOTAL, COPY_KPI_TRIM,
    COPY_LABEL_CHECKSUM, COPY_NO_SELECTION, COPY_PANEL_TITLE, COPY_SELECTED_PREFIX,
    COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_PREFIX,
    COPY_UNIT_RECORD,
};
use super::state::{
    KILN_LEDGER_MAX_DRAW_COMMANDS, KilnDispositionLedgerViewState, KilnLedgerFilter,
    KilnLedgerRenderStats, KilnLedgerRowVm, KilnLedgerViewport, MAX_VISIBLE_KILN_ROWS,
    filtered_rows, summarize_kiln_counts,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 10.0;
const TOP_BAR_H: f32 = 48.0;
const KPI_ROW_H: f32 = 62.0;
const FILTER_BAR_H: f32 = 34.0;
const HEADER_ROW_H: f32 = 28.0;
const DATA_ROW_H: f32 = 26.0;
const FOOTER_H: f32 = 76.0;

struct LedgerThemePalette {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    on_accent: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    selection: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_palette(theme: DawThemeId) -> LedgerThemePalette {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.5, COPY_THEME_HIGH_CONTRAST),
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
    LedgerThemePalette {
        stroke_base,
        stroke_strong,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        selection: Draw2dColor::Token(Token::SELECTION),
        success: Draw2dColor::Token(Token::SUCCESS),
        success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        warning: Draw2dColor::Token(Token::WARNING),
        warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        error: Draw2dColor::Token(Token::ERROR),
        error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn format_record_time(record_id: u64) -> String {
    let total_secs = (record_id.saturating_mul(37)) % 86_400;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

fn push_rounded(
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

fn push_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::Rect {
        rect,
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_line(cmds: &mut Vec<Draw2dCommand>, x0: f32, x1: f32, y: f32, color: Draw2dColor) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y),
        end: Vec2::new(x1, y),
        color,
        width: 1.0,
        opacity: 1.0,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    cmds.push(Draw2dCommand::Text {
        bounds: rect,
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

fn row_severity_colors(
    row: &KilnLedgerRowVm,
    palette: &LedgerThemePalette,
) -> (Draw2dColor, Draw2dColor) {
    if row.requires_cooldown || row.severity_rank >= 3 {
        (palette.error, palette.error_soft)
    } else if row.severity_rank == 2 {
        (palette.warning, palette.warning_soft)
    } else if row.severity_rank == 1 {
        (palette.accent, palette.accent_soft)
    } else {
        (palette.success, palette.success_soft)
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &KilnDispositionLedgerViewState,
    palette: &LedgerThemePalette,
    x: f32,
    y: f32,
    w: f32,
) {
    push_rounded(
        cmds,
        clamped_rect(x, y, w, TOP_BAR_H),
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        palette.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(x + 14.0, y + 6.0, (w * 0.48).max(160.0), 36.0),
        String::from(COPY_PANEL_TITLE),
        16.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );
    let unit_text = if state.plant_unit_code.is_empty() {
        String::from(COPY_UNIT_PREFIX)
    } else {
        format!("{COPY_UNIT_PREFIX}{}", state.plant_unit_code)
    };
    push_text(
        cmds,
        clamped_rect(x + w * 0.50, y + 10.0, (w * 0.28).max(120.0), 28.0),
        unit_text,
        12.0,
        palette.text_secondary,
        400,
        AlignX::Left,
    );
    let theme_w = 88.0;
    let theme_x = (x + w - theme_w - 14.0).max(x);
    push_rounded(
        cmds,
        clamped_rect(theme_x, y + 11.0, theme_w, 26.0),
        13.0,
        palette.accent_soft,
        palette.accent,
        palette.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(theme_x + 4.0, y + 11.0, theme_w - 8.0, 26.0),
        String::from(palette.theme_label),
        11.0,
        palette.accent,
        600,
        AlignX::Center,
    );
}

fn render_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    state: &KilnDispositionLedgerViewState,
    palette: &LedgerThemePalette,
    x: f32,
    y: f32,
    w: f32,
) {
    let counts = summarize_kiln_counts(&state.rows);
    let gap = 10.0;
    let card_w = ((w - gap * 3.0) / 4.0).max(80.0);
    let items: [(&str, usize, Draw2dColor); 4] = [
        (COPY_KPI_TOTAL, counts.total, palette.accent),
        (COPY_KPI_TRIM, counts.trim, palette.accent),
        (COPY_KPI_PATCH, counts.patch, palette.warning),
        (COPY_KPI_COOLDOWN, counts.cooldown, palette.error),
    ];
    for (idx, (label, count, accent)) in items.iter().enumerate() {
        let cx = x + (card_w + gap) * (idx as f32);
        push_rounded(
            cmds,
            clamped_rect(cx, y, card_w, KPI_ROW_H),
            8.0,
            palette.card_bg,
            palette.border_subtle,
            palette.stroke_base,
        );
        push_rect(
            cmds,
            clamped_rect(cx, y + 10.0, 3.0, KPI_ROW_H - 20.0),
            *accent,
            palette.none,
            0.0,
        );
        push_text(
            cmds,
            clamped_rect(cx + 12.0, y + 8.0, card_w - 20.0, 18.0),
            String::from(*label),
            11.0,
            palette.text_secondary,
            400,
            AlignX::Left,
        );
        push_text(
            cmds,
            clamped_rect(cx + 12.0, y + 28.0, card_w - 20.0, 26.0),
            format!("{count} {COPY_UNIT_RECORD}"),
            18.0,
            palette.text_primary,
            600,
            AlignX::Left,
        );
    }
}

fn render_filter_bar(
    cmds: &mut Vec<Draw2dCommand>,
    active: KilnLedgerFilter,
    palette: &LedgerThemePalette,
    x: f32,
    y: f32,
    w: f32,
) {
    push_rounded(
        cmds,
        clamped_rect(x, y, w, FILTER_BAR_H),
        6.0,
        palette.sunken_bg,
        palette.border_subtle,
        palette.stroke_base,
    );
    let filters: [(KilnLedgerFilter, &str); 4] = [
        (KilnLedgerFilter::AllRecords, COPY_FILTER_ALL),
        (KilnLedgerFilter::TrimAndAbove, COPY_FILTER_TRIM),
        (KilnLedgerFilter::PatchAndAbove, COPY_FILTER_PATCH),
        (KilnLedgerFilter::CooldownOnly, COPY_FILTER_COOLDOWN),
    ];
    let gap = 8.0;
    let pill_w = ((w - 16.0 - gap * 3.0) / 4.0).clamp(76.0, 176.0);
    for (idx, (filter_kind, label)) in filters.iter().enumerate() {
        let px = x + 8.0 + (pill_w + gap) * (idx as f32);
        let is_active = *filter_kind == active;
        let fill = if is_active {
            palette.accent
        } else {
            palette.card_bg
        };
        let border = if is_active {
            palette.border_strong
        } else {
            palette.border_subtle
        };
        let fg = if is_active {
            palette.on_accent
        } else {
            palette.text_primary
        };
        push_rounded(
            cmds,
            clamped_rect(px, y + 4.0, pill_w, FILTER_BAR_H - 8.0),
            12.0,
            fill,
            border,
            palette.stroke_base,
        );
        push_text(
            cmds,
            clamped_rect(px + 6.0, y + 4.0, pill_w - 12.0, FILTER_BAR_H - 8.0),
            String::from(*label),
            11.0,
            fg,
            if is_active { 600 } else { 400 },
            AlignX::Center,
        );
    }
}

fn render_table_header(
    cmds: &mut Vec<Draw2dCommand>,
    palette: &LedgerThemePalette,
    x: f32,
    y: f32,
    w: f32,
) {
    push_rect(
        cmds,
        clamped_rect(x, y, w, HEADER_ROW_H),
        palette.panel_bg,
        palette.border_subtle,
        palette.stroke_base,
    );
    let cols: [(&str, f32, f32, AlignX); 5] = [
        (COPY_COL_TIME, 0.02, 0.12, AlignX::Left),
        (COPY_COL_ZONE, 0.15, 0.21, AlignX::Left),
        (COPY_COL_CATEGORY, 0.37, 0.23, AlignX::Left),
        (COPY_COL_ACTION, 0.61, 0.18, AlignX::Center),
        (COPY_COL_STATUS, 0.81, 0.17, AlignX::Right),
    ];
    for (label, frac_x, frac_w, align) in cols {
        push_text(
            cmds,
            clamped_rect(x + w * frac_x, y + 2.0, w * frac_w, HEADER_ROW_H - 4.0),
            String::from(label),
            11.0,
            palette.text_secondary,
            600,
            align,
        );
    }
    push_line(cmds, x, x + w, y + HEADER_ROW_H, palette.divider);
}

fn render_data_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &KilnLedgerRowVm,
    selected: bool,
    palette: &LedgerThemePalette,
    x: f32,
    y: f32,
    w: f32,
) {
    let (sev_fg, sev_bg) = row_severity_colors(row, palette);
    let row_bg = if selected {
        palette.selection
    } else {
        palette.card_bg
    };
    let row_stroke = if selected {
        palette.border_strong
    } else {
        palette.none
    };
    push_rounded(
        cmds,
        clamped_rect(x, y, w, DATA_ROW_H - 1.0),
        3.0,
        row_bg,
        row_stroke,
        if selected { palette.stroke_strong } else { 0.0 },
    );
    push_rect(
        cmds,
        clamped_rect(x, y + 2.0, 3.0, DATA_ROW_H - 5.0),
        sev_fg,
        palette.none,
        0.0,
    );
    push_text(
        cmds,
        clamped_rect(x + w * 0.02, y + 1.0, w * 0.12, DATA_ROW_H - 3.0),
        format_record_time(row.record_id),
        11.0,
        palette.text_secondary,
        400,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(x + w * 0.15, y + 1.0, w * 0.21, DATA_ROW_H - 3.0),
        row.zone_label_zh.clone(),
        12.0,
        palette.text_primary,
        400,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(x + w * 0.37, y + 1.0, w * 0.23, DATA_ROW_H - 3.0),
        row.category_label_zh.clone(),
        11.0,
        palette.text_primary,
        400,
        AlignX::Left,
    );
    let badge_w = (w * 0.16).max(88.0);
    let badge_x = x + w * 0.62;
    let badge_label = if row.requires_cooldown {
        format!("{}·{}", row.action_label_zh, COPY_COOLDOWN_TAG)
    } else {
        row.action_label_zh.clone()
    };
    push_rounded(
        cmds,
        clamped_rect(badge_x, y + 3.0, badge_w, DATA_ROW_H - 7.0),
        9.0,
        sev_bg,
        sev_fg,
        palette.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(badge_x + 4.0, y + 3.0, badge_w - 8.0, DATA_ROW_H - 7.0),
        badge_label,
        10.5,
        sev_fg,
        600,
        AlignX::Center,
    );
    push_text(
        cmds,
        clamped_rect(x + w * 0.81, y + 1.0, w * 0.17, DATA_ROW_H - 3.0),
        row.status_label_zh.clone(),
        11.0,
        if row.requires_cooldown {
            palette.error
        } else {
            palette.text_secondary
        },
        if row.requires_cooldown { 600 } else { 400 },
        AlignX::Right,
    );
    push_line(cmds, x, x + w, y + DATA_ROW_H - 1.0, palette.divider);
}

fn render_empty_state(
    cmds: &mut Vec<Draw2dCommand>,
    palette: &LedgerThemePalette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let box_h = h.max(72.0);
    push_rounded(
        cmds,
        clamped_rect(x, y + 6.0, w, box_h - 12.0),
        8.0,
        palette.sunken_bg,
        palette.border_subtle,
        palette.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(x + 16.0, y + box_h * 0.5 - 20.0, w - 32.0, 22.0),
        String::from(COPY_EMPTY_ROWS),
        14.0,
        palette.text_primary,
        600,
        AlignX::Center,
    );
    push_text(
        cmds,
        clamped_rect(x + 16.0, y + box_h * 0.5 + 4.0, w - 32.0, 18.0),
        String::from(COPY_EMPTY_HINT),
        11.0,
        palette.text_secondary,
        400,
        AlignX::Center,
    );
}

struct FooterRenderMetrics {
    rows_rendered: usize,
    total_filtered: usize,
    command_count_estimate: usize,
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &KilnDispositionLedgerViewState,
    metrics: FooterRenderMetrics,
    palette: &LedgerThemePalette,
    bounds: Rect,
) {
    let x = bounds.origin.x;
    let y = bounds.origin.y;
    let w = bounds.size.x;
    let rows_rendered = metrics.rows_rendered;
    let total_filtered = metrics.total_filtered;
    let command_count_estimate = metrics.command_count_estimate;
    push_rounded(
        cmds,
        clamped_rect(x, y, w, FOOTER_H),
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        palette.stroke_base,
    );
    let selected_text = match state.selected_record_id {
        Some(id) => format!("{COPY_SELECTED_PREFIX}{id}"),
        None => String::from(COPY_NO_SELECTION),
    };
    push_text(
        cmds,
        clamped_rect(x + 14.0, y + 10.0, (w * 0.34).max(140.0), 22.0),
        selected_text,
        12.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );
    let actions: [(&str, Draw2dColor, Draw2dColor); 3] = [
        (COPY_ACTION_APPROVE, palette.accent_soft, palette.accent),
        (COPY_ACTION_CLOSE, palette.success_soft, palette.success),
        (COPY_ACTION_EXPORT, palette.card_bg, palette.text_primary),
    ];
    let btn_w = 114.0;
    let btn_gap = 8.0;
    let total_btn_w = btn_w * 3.0 + btn_gap * 2.0;
    let btn_start_x = (x + w - total_btn_w - 14.0).max(x + 14.0);
    for (idx, (label, bg, fg)) in actions.iter().enumerate() {
        let bx = btn_start_x + (btn_w + btn_gap) * (idx as f32);
        push_rounded(
            cmds,
            clamped_rect(bx, y + 8.0, btn_w, 28.0),
            6.0,
            *bg,
            palette.border_subtle,
            palette.stroke_base,
        );
        push_text(
            cmds,
            clamped_rect(bx + 6.0, y + 8.0, btn_w - 12.0, 28.0),
            String::from(*label),
            11.0,
            *fg,
            600,
            AlignX::Center,
        );
    }
    push_line(cmds, x + 12.0, x + w - 12.0, y + 42.0, palette.divider);
    let checksum_val = if state.checksum_hex.is_empty() {
        COPY_CHECKSUM_PENDING
    } else {
        state.checksum_hex.as_str()
    };
    push_text(
        cmds,
        clamped_rect(x + 14.0, y + 48.0, (w * 0.45).max(160.0), 20.0),
        format!("{COPY_LABEL_CHECKSUM}：{checksum_val}"),
        11.0,
        palette.text_secondary,
        400,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(x + w * 0.48, y + 48.0, (w * 0.25).max(110.0), 20.0),
        format!(
            "{COPY_FOOTER_SHOWN_PREFIX}{rows_rendered}{COPY_FOOTER_OF_PREFIX}{total_filtered} {COPY_UNIT_RECORD}"
        ),
        11.0,
        palette.text_secondary,
        400,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(x + w * 0.74, y + 48.0, (w * 0.24).max(100.0), 20.0),
        format!(
            "{COPY_FOOTER_BUDGET_PREFIX}{command_count_estimate}/{KILN_LEDGER_MAX_DRAW_COMMANDS}"
        ),
        11.0,
        palette.text_secondary,
        400,
        AlignX::Right,
    );
}

pub fn render_kiln_disposition_ledger_view(
    state: &KilnDispositionLedgerViewState,
    viewport: KilnLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, KilnLedgerRenderStats) {
    let palette = resolve_theme_palette(theme);
    let vw = viewport.width.max(320.0);
    let vh = viewport.height.max(320.0);
    let inner_w = (vw - OUTER_PAD * 2.0).max(280.0);
    let mut cmds = Vec::with_capacity(256);

    push_rect(
        &mut cmds,
        clamped_rect(0.0, 0.0, vw, vh),
        palette.canvas_bg,
        palette.none,
        0.0,
    );

    let top_y = OUTER_PAD;
    render_top_bar(&mut cmds, state, &palette, OUTER_PAD, top_y, inner_w);

    let kpi_y = top_y + TOP_BAR_H + SECTION_GAP;
    render_kpi_row(&mut cmds, state, &palette, OUTER_PAD, kpi_y, inner_w);

    let filter_y = kpi_y + KPI_ROW_H + SECTION_GAP;
    render_filter_bar(
        &mut cmds,
        state.filter,
        &palette,
        OUTER_PAD,
        filter_y,
        inner_w,
    );

    let header_y = filter_y + FILTER_BAR_H + SECTION_GAP;
    render_table_header(&mut cmds, &palette, OUTER_PAD, header_y, inner_w);

    let rows_y = header_y + HEADER_ROW_H;
    let footer_y = (vh - OUTER_PAD - FOOTER_H).max(rows_y + 72.0);
    let body_h = (footer_y - rows_y - SECTION_GAP).max(72.0);
    let viewport_row_cap = ((body_h / DATA_ROW_H).floor() as usize).max(1);
    let matching = filtered_rows(state);
    let row_cap = matching
        .len()
        .min(MAX_VISIBLE_KILN_ROWS)
        .min(viewport_row_cap);
    let mut rows_rendered = 0usize;

    if matching.is_empty() {
        render_empty_state(&mut cmds, &palette, OUTER_PAD, rows_y, inner_w, body_h);
    } else {
        let mut cursor_y = rows_y;
        for row in matching.iter().take(row_cap) {
            if cmds.len().saturating_add(40) > KILN_LEDGER_MAX_DRAW_COMMANDS {
                break;
            }
            let selected = state.selected_record_id == Some(row.record_id);
            render_data_row(
                &mut cmds, row, selected, &palette, OUTER_PAD, cursor_y, inner_w,
            );
            cursor_y += DATA_ROW_H;
            rows_rendered = rows_rendered.saturating_add(1);
        }
    }

    let estimated_total = cmds.len().saturating_add(12);
    render_footer(
        &mut cmds,
        state,
        FooterRenderMetrics {
            rows_rendered,
            total_filtered: matching.len(),
            command_count_estimate: estimated_total,
        },
        &palette,
        clamped_rect(OUTER_PAD, footer_y, inner_w, FOOTER_H),
    );

    let total_commands = cmds.len();
    let stats = KilnLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= KILN_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
