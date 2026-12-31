use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_CASE_EMPTY, COPY_CASE_PREFIX, COPY_CHECKSUM_EMPTY, COPY_COL_ID, COPY_COL_SEVERITY,
    COPY_DIST_ABNORMAL, COPY_DIST_NORMAL, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_RENDERED,
    COPY_KPI_LUNG_SUMMARY, COPY_KPI_PEAK_MURMUR, COPY_KPI_REVIEW_QUEUE, COPY_KPI_TOTAL_SITES,
    COPY_NO_SELECTION, COPY_SECTION_ACTIONS, COPY_SECTION_DISTRIBUTION, COPY_SECTION_INSPECTOR,
    COPY_SECTION_LEDGER, COPY_STATUS_NEED_REVIEW, COPY_STATUS_NOMINAL, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_THRESHOLD_REF, COPY_UNIT_BREATH,
    COPY_UNIT_SITE, copy_value,
};
use super::state::{
    CLINICAL_LEDGER_MAX_DRAW_COMMANDS, CRACKLE_ALERT_THRESHOLD,
    ClinicalAuscultationLedgerViewState, ClinicalLedgerFilter, ClinicalLedgerRenderStats,
    ClinicalLedgerRowVm, ClinicalLedgerViewport, MAX_RENDER_ROWS, MURMUR_ALERT_THRESHOLD,
    RowSeverityTone, WHEEZE_ALERT_THRESHOLD_PCT, classify_row_tone, filter_matches,
    sanitize_dimension, sanitize_non_negative, sanitize_percent,
};

struct LedgerThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    selection_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> LedgerThemeStyle {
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
    LedgerThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        selection_bg: Draw2dColor::Token(Token::SELECTION),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn tone_colors(
    tone: RowSeverityTone,
    style: &LedgerThemeStyle,
) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
    match tone {
        RowSeverityTone::Normal => (style.status_ok_soft, style.status_ok, style.status_ok),
        RowSeverityTone::Warning => (style.status_warn_soft, style.status_warn, style.status_warn),
        RowSeverityTone::Critical => (
            style.status_error_soft,
            style.status_error,
            style.status_error,
        ),
    }
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, style: &LedgerThemeStyle) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &LedgerThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + 2.0,
            rect.origin.y + 8.0,
            3.5,
            (rect.height() - 16.0).max(0.0),
        ),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            (rect.width() - 18.0).max(0.0),
            15.0,
        ),
        label,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 25.0,
            (rect.width() - 18.0).max(0.0),
            22.0,
        ),
        value_text,
        13.5,
        style.text_primary,
    ));
}

fn push_filter_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    style: &LedgerThemeStyle,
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
        clamped_rect(
            rect.origin.x + 10.0,
            rect.origin.y + 6.0,
            (rect.width() - 20.0).max(0.0),
            16.0,
        ),
        label,
        11.0,
        text_color,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    width: f32,
    pad: f32,
    style: &LedgerThemeStyle,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, 58.0),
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
        rect: clamped_rect(pad, 13.0, 5.0, 32.0),
        radii: [2.5; 4],
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 13.0, 10.0, 420.0, 21.0),
        copy_value("panel_title"),
        15.5,
        style.text_primary,
    ));
    let case_display = if state.archive_case_id.trim().is_empty() {
        COPY_CASE_EMPTY
    } else {
        state.archive_case_id.trim()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 13.0, 33.0, 420.0, 16.0),
        format!("{COPY_CASE_PREFIX}：{case_display}"),
        10.5,
        style.text_secondary,
    ));

    let theme_pill_w = 72.0;
    let theme_x = (width - pad - theme_pill_w).max(pad + 440.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(theme_x, 15.0, theme_pill_w, 28.0),
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(theme_x + 12.0, 21.0, theme_pill_w - 24.0, 16.0),
        style.theme_label,
        11.0,
        style.text_secondary,
    ));

    let pill_w = 112.0;
    let pill_gap = 8.0;
    let filter_start_x = (theme_x - 14.0 - (pill_w * 3.0 + pill_gap * 2.0)).max(pad + 430.0);
    let filters = [
        (ClinicalLedgerFilter::AllSites, copy_value("filter_all")),
        (
            ClinicalLedgerFilter::NormalOnly,
            copy_value("filter_normal"),
        ),
        (
            ClinicalLedgerFilter::AbnormalOnly,
            copy_value("filter_abnormal"),
        ),
    ];
    for (idx, (filter_kind, label)) in filters.iter().enumerate() {
        let px = filter_start_x + (idx as f32) * (pill_w + pill_gap);
        push_filter_pill(
            cmds,
            clamped_rect(px, 15.0, pill_w, 28.0),
            label,
            state.filter == *filter_kind,
            style,
        );
    }
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    filtered_rows: &[&ClinicalLedgerRowVm],
    rect: Rect,
    style: &LedgerThemeStyle,
) {
    let gap = 10.0;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(0.0);
    let total_all = state.rows.len();
    let total_filtered = filtered_rows.len();
    let abnormal_count = state.rows.iter().filter(|r| r.needs_review).count();

    let mut peak_murmur = 0.0_f32;
    let mut sum_wheeze = 0.0_f32;
    let mut sum_crackle = 0.0_f32;
    for row in filtered_rows {
        peak_murmur = peak_murmur.max(sanitize_non_negative(row.murmur_ratio));
        sum_wheeze += sanitize_percent(row.wheeze_duty_pct);
        sum_crackle += sanitize_non_negative(row.crackle_count);
    }
    let denom = (total_filtered.max(1)) as f32;
    let avg_wheeze = sum_wheeze / denom;
    let avg_crackle = sum_crackle / denom;

    let review_accent = if abnormal_count == 0 {
        style.status_ok
    } else if abnormal_count >= 3 {
        style.status_error
    } else {
        style.status_warn
    };
    let murmur_accent = if peak_murmur >= 0.45 {
        style.status_error
    } else if peak_murmur >= MURMUR_ALERT_THRESHOLD {
        style.status_warn
    } else {
        style.status_ok
    };
    let lung_accent =
        if avg_wheeze >= WHEEZE_ALERT_THRESHOLD_PCT || avg_crackle >= CRACKLE_ALERT_THRESHOLD {
            style.status_warn
        } else {
            style.accent
        };

    let items = [
        (
            COPY_KPI_TOTAL_SITES,
            format!("{total_filtered} / {total_all} {COPY_UNIT_SITE}"),
            style.accent,
        ),
        (
            COPY_KPI_REVIEW_QUEUE,
            if abnormal_count == 0 {
                String::from(COPY_STATUS_NOMINAL)
            } else {
                format!("{abnormal_count} {COPY_UNIT_SITE} · {COPY_STATUS_NEED_REVIEW}")
            },
            review_accent,
        ),
        (
            COPY_KPI_PEAK_MURMUR,
            format!("{peak_murmur:.3}"),
            murmur_accent,
        ),
        (
            COPY_KPI_LUNG_SUMMARY,
            format!("{avg_wheeze:.1}% · {avg_crackle:.1} {COPY_UNIT_BREATH}"),
            lung_accent,
        ),
    ];

    for (idx, (label, val, accent)) in items.into_iter().enumerate() {
        let cx = rect.origin.x + (idx as f32) * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(cx, rect.origin.y, card_w, rect.height()),
            label,
            val,
            accent,
            style,
        );
    }
}

fn push_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    filtered_rows: &[&ClinicalLedgerRowVm],
    rect: Rect,
    style: &LedgerThemeStyle,
) -> usize {
    push_card(cmds, rect, style);
    let pad = 14.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + pad,
            rect.origin.y + 10.0,
            rect.width() - pad * 2.0,
            18.0,
        ),
        COPY_SECTION_LEDGER,
        12.5,
        style.text_primary,
    ));

    let header_y = rect.origin.y + 34.0;
    let header_h = 26.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(rect.origin.x + pad, header_y, inner_w, header_h),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let col_x_id = rect.origin.x + pad + 8.0;
    let col_x_site = rect.origin.x + pad + 64.0;
    let col_x_murmur = rect.origin.x + pad + inner_w * 0.40;
    let col_x_wheeze = rect.origin.x + pad + inner_w * 0.56;
    let col_x_crackle = rect.origin.x + pad + inner_w * 0.71;
    let col_x_sev = rect.origin.x + pad + inner_w * 0.84;

    let headers = [
        (col_x_id, 52.0, COPY_COL_ID),
        (col_x_site, inner_w * 0.30, copy_value("col_site")),
        (col_x_murmur, inner_w * 0.15, copy_value("col_murmur")),
        (col_x_wheeze, inner_w * 0.14, copy_value("col_wheeze")),
        (col_x_crackle, inner_w * 0.12, copy_value("col_crackle")),
        (col_x_sev, inner_w * 0.15, COPY_COL_SEVERITY),
    ];
    for (hx, hw, label) in headers {
        cmds.push(Draw2dCommand::text(
            clamped_rect(hx, header_y + 6.0, hw, 15.0),
            label,
            10.5,
            style.text_secondary,
        ));
    }

    let body_top = header_y + header_h + 6.0;
    let body_h = (rect.origin.y + rect.height() - pad - body_top).max(0.0);

    if filtered_rows.is_empty() {
        let empty_h = 84.0_f32.min(body_h);
        let empty_y = body_top + ((body_h - empty_h) * 0.5).max(0.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(rect.origin.x + pad + 24.0, empty_y, inner_w - 48.0, empty_h),
            radii: [6.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + pad + 40.0,
                empty_y + (empty_h - 18.0) * 0.5,
                (inner_w - 80.0).max(0.0),
                18.0,
            ),
            copy_value("empty_rows"),
            12.0,
            style.text_secondary,
        ));
        return 0;
    }

    let render_count = filtered_rows.len().min(MAX_RENDER_ROWS);
    let row_h = (body_h / (render_count as f32)).clamp(14.0, 32.0);
    let text_size = if row_h < 18.0 { 9.5 } else { 11.0 };
    let text_offset_y = ((row_h - text_size) * 0.42).max(1.0);

    for (idx, row) in filtered_rows.iter().take(render_count).enumerate() {
        let ry = body_top + (idx as f32) * row_h;
        let is_selected = state.selected_observation_id == Some(row.observation_id);
        let tone = classify_row_tone(row);
        let (pill_bg, pill_stroke, pill_text) = tone_colors(tone, style);

        if is_selected {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(
                    rect.origin.x + pad,
                    ry + 1.0,
                    inner_w,
                    (row_h - 2.0).max(0.0),
                ),
                radii: [4.0; 4],
                fill: style.selection_bg,
                stroke: style.accent,
                stroke_width: style.stroke_base,
                opacity: 1.0,
            });
        } else if idx % 2 == 1 {
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(rect.origin.x + pad, ry, inner_w, row_h),
                fill: style.sunken_bg,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 0.55,
            });
        } else {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(rect.origin.x + pad, ry + row_h),
                end: Vec2::new(rect.origin.x + pad + inner_w, ry + row_h),
                color: style.divider,
                width: 0.75,
                opacity: 0.65,
            });
        }

        let murmur = sanitize_non_negative(row.murmur_ratio);
        let wheeze = sanitize_percent(row.wheeze_duty_pct);
        let crackle = sanitize_non_negative(row.crackle_count);

        cmds.push(Draw2dCommand::text(
            clamped_rect(col_x_id, ry + text_offset_y, 52.0, row_h),
            format!("#{:03}", row.observation_id),
            text_size,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_x_site, ry + text_offset_y, inner_w * 0.30, row_h),
            row.site_label_zh.clone(),
            text_size,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_x_murmur, ry + text_offset_y, inner_w * 0.14, row_h),
            format!("{murmur:.3}"),
            text_size,
            if murmur >= MURMUR_ALERT_THRESHOLD {
                style.status_warn
            } else {
                style.text_primary
            },
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_x_wheeze, ry + text_offset_y, inner_w * 0.13, row_h),
            format!("{wheeze:.1}%"),
            text_size,
            if wheeze >= WHEEZE_ALERT_THRESHOLD_PCT {
                style.status_warn
            } else {
                style.text_primary
            },
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_x_crackle, ry + text_offset_y, inner_w * 0.11, row_h),
            format!("{crackle:.1}"),
            text_size,
            if crackle >= CRACKLE_ALERT_THRESHOLD {
                style.status_warn
            } else {
                style.text_primary
            },
        ));

        let pill_h = (row_h - 4.0).clamp(11.0, 20.0);
        let pill_y = ry + ((row_h - pill_h) * 0.5).max(0.0);
        let pill_w = (inner_w * 0.15 - 4.0).max(48.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(col_x_sev, pill_y, pill_w, pill_h),
            radii: [4.0; 4],
            fill: pill_bg,
            stroke: pill_stroke,
            stroke_width: 0.85,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                col_x_sev + 6.0,
                pill_y + ((pill_h - text_size) * 0.35).max(0.5),
                pill_w - 10.0,
                pill_h,
            ),
            row.severity_label_zh.clone(),
            (text_size - 0.5).max(8.5),
            pill_text,
        ));
    }

    render_count
}

struct MetricBarSpec<'a> {
    label: &'a str,
    value_text: String,
    ratio: f32,
    threshold_ratio: f32,
    bar_color: Draw2dColor,
}

fn push_metric_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    spec: MetricBarSpec<'_>,
    style: &LedgerThemeStyle,
) {
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x, rect.origin.y, rect.width() * 0.62, 15.0),
        spec.label,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + rect.width() * 0.62,
            rect.origin.y,
            rect.width() * 0.38,
            15.0,
        ),
        spec.value_text,
        10.5,
        style.text_primary,
    ));
    let track_y = rect.origin.y + 19.0;
    let track_h = 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(rect.origin.x, track_y, rect.width(), track_h),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: 0.75,
        opacity: 1.0,
    });
    let fill_w = (rect.width() * spec.ratio.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(rect.origin.x, track_y, fill_w, track_h),
            radii: [4.0; 4],
            fill: spec.bar_color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    let tick_x = rect.origin.x + rect.width() * spec.threshold_ratio.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(tick_x, track_y - 2.0),
        end: Vec2::new(tick_x, track_y + track_h + 2.0),
        color: style.border_strong,
        width: 1.4,
        opacity: 1.0,
    });
}

fn push_inspector_column(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    filtered_rows: &[&ClinicalLedgerRowVm],
    rect: Rect,
    style: &LedgerThemeStyle,
) {
    let gap = 10.0;
    let detail_h = (rect.height() * 0.50).max(200.0);
    let dist_h = 106.0;
    let actions_h = (rect.height() - detail_h - dist_h - gap * 2.0).max(110.0);

    let detail_rect = clamped_rect(rect.origin.x, rect.origin.y, rect.width(), detail_h);
    push_card(cmds, detail_rect, style);
    let pad = 14.0;
    let inner_w = (detail_rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            detail_rect.origin.x + pad,
            detail_rect.origin.y + 10.0,
            inner_w,
            18.0,
        ),
        COPY_SECTION_INSPECTOR,
        12.5,
        style.text_primary,
    ));

    let selected_row = state
        .selected_observation_id
        .and_then(|id| {
            filtered_rows
                .iter()
                .copied()
                .find(|r| r.observation_id == id)
        })
        .or_else(|| filtered_rows.first().copied());

    if let Some(row) = selected_row {
        let tone = classify_row_tone(row);
        let (pill_bg, pill_stroke, pill_text) = tone_colors(tone, style);
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                detail_rect.origin.x + pad,
                detail_rect.origin.y + 36.0,
                inner_w * 0.68,
                18.0,
            ),
            format!("#{:03} · {}", row.observation_id, row.site_label_zh),
            12.0,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                detail_rect.origin.x + pad + inner_w * 0.70,
                detail_rect.origin.y + 34.0,
                inner_w * 0.30,
                22.0,
            ),
            radii: [5.0; 4],
            fill: pill_bg,
            stroke: pill_stroke,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                detail_rect.origin.x + pad + inner_w * 0.70 + 8.0,
                detail_rect.origin.y + 39.0,
                (inner_w * 0.30 - 16.0).max(0.0),
                14.0,
            ),
            row.severity_label_zh.clone(),
            10.0,
            pill_text,
        ));

        let murmur = sanitize_non_negative(row.murmur_ratio);
        let wheeze = sanitize_percent(row.wheeze_duty_pct);
        let crackle = sanitize_non_negative(row.crackle_count);

        push_metric_bar(
            cmds,
            clamped_rect(
                detail_rect.origin.x + pad,
                detail_rect.origin.y + 72.0,
                inner_w,
                36.0,
            ),
            MetricBarSpec {
                label: copy_value("col_murmur"),
                value_text: format!(
                    "{murmur:.3} ({COPY_THRESHOLD_REF} {MURMUR_ALERT_THRESHOLD:.2})"
                ),
                ratio: murmur / 0.80,
                threshold_ratio: MURMUR_ALERT_THRESHOLD / 0.80,
                bar_color: if murmur >= MURMUR_ALERT_THRESHOLD {
                    style.status_warn
                } else {
                    style.status_ok
                },
            },
            style,
        );
        push_metric_bar(
            cmds,
            clamped_rect(
                detail_rect.origin.x + pad,
                detail_rect.origin.y + 120.0,
                inner_w,
                36.0,
            ),
            MetricBarSpec {
                label: copy_value("col_wheeze"),
                value_text: format!(
                    "{wheeze:.1}% ({COPY_THRESHOLD_REF} {WHEEZE_ALERT_THRESHOLD_PCT:.0}%)"
                ),
                ratio: wheeze / 100.0,
                threshold_ratio: WHEEZE_ALERT_THRESHOLD_PCT / 100.0,
                bar_color: if wheeze >= WHEEZE_ALERT_THRESHOLD_PCT {
                    style.status_warn
                } else {
                    style.accent
                },
            },
            style,
        );
        push_metric_bar(
            cmds,
            clamped_rect(
                detail_rect.origin.x + pad,
                detail_rect.origin.y + 168.0,
                inner_w,
                36.0,
            ),
            MetricBarSpec {
                label: copy_value("col_crackle"),
                value_text: format!("{crackle:.1} {COPY_UNIT_BREATH}"),
                ratio: crackle / 8.0,
                threshold_ratio: CRACKLE_ALERT_THRESHOLD / 8.0,
                bar_color: if crackle >= CRACKLE_ALERT_THRESHOLD {
                    style.status_error
                } else {
                    style.status_ok
                },
            },
            style,
        );
    } else {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                detail_rect.origin.x + pad,
                detail_rect.origin.y + 46.0,
                inner_w,
                72.0,
            ),
            radii: [6.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                detail_rect.origin.x + pad + 12.0,
                detail_rect.origin.y + 73.0,
                (inner_w - 24.0).max(0.0),
                18.0,
            ),
            COPY_NO_SELECTION,
            11.0,
            style.text_secondary,
        ));
    }

    let dist_y = detail_rect.origin.y + detail_h + gap;
    let dist_rect = clamped_rect(rect.origin.x, dist_y, rect.width(), dist_h);
    push_card(cmds, dist_rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            dist_rect.origin.x + pad,
            dist_rect.origin.y + 10.0,
            inner_w,
            16.0,
        ),
        COPY_SECTION_DISTRIBUTION,
        11.5,
        style.text_primary,
    ));
    let total_all = state.rows.len();
    let abnormal_all = state.rows.iter().filter(|r| r.needs_review).count();
    let normal_all = total_all.saturating_sub(abnormal_all);
    let normal_ratio = if total_all == 0 {
        0.5
    } else {
        (normal_all as f32) / (total_all as f32)
    };
    let bar_y = dist_rect.origin.y + 40.0;
    let bar_h = 14.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(dist_rect.origin.x + pad, bar_y, inner_w, bar_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: 0.75,
        opacity: 1.0,
    });
    if total_all > 0 {
        let normal_w = inner_w * normal_ratio;
        if normal_w > 0.5 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(dist_rect.origin.x + pad, bar_y, normal_w, bar_h),
                radii: [6.0; 4],
                fill: style.status_ok,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        let abnormal_w = (inner_w - normal_w).max(0.0);
        if abnormal_w > 0.5 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(
                    dist_rect.origin.x + pad + normal_w,
                    bar_y,
                    abnormal_w,
                    bar_h,
                ),
                radii: [6.0; 4],
                fill: style.status_warn,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
    cmds.push(Draw2dCommand::text(
        clamped_rect(dist_rect.origin.x + pad, bar_y + 24.0, inner_w * 0.5, 16.0),
        format!("{COPY_DIST_NORMAL}：{normal_all} {COPY_UNIT_SITE}"),
        10.5,
        style.status_ok,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            dist_rect.origin.x + pad + inner_w * 0.5,
            bar_y + 24.0,
            inner_w * 0.5,
            16.0,
        ),
        format!("{COPY_DIST_ABNORMAL}：{abnormal_all} {COPY_UNIT_SITE}"),
        10.5,
        style.status_warn,
    ));

    let act_y = dist_y + dist_h + gap;
    let act_rect = clamped_rect(rect.origin.x, act_y, rect.width(), actions_h);
    push_card(cmds, act_rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            act_rect.origin.x + pad,
            act_rect.origin.y + 10.0,
            inner_w,
            16.0,
        ),
        COPY_SECTION_ACTIONS,
        11.5,
        style.text_primary,
    ));

    let btn_h = 30.0;
    let btn_y1 = act_rect.origin.y + 34.0;
    let half_w = ((inner_w - 8.0) * 0.5).max(0.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(act_rect.origin.x + pad, btn_y1, half_w, btn_h),
        radii: [6.0; 4],
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            act_rect.origin.x + pad + 10.0,
            btn_y1 + 7.0,
            (half_w - 20.0).max(0.0),
            16.0,
        ),
        copy_value("action_verify"),
        11.0,
        style.on_accent,
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            act_rect.origin.x + pad + half_w + 8.0,
            btn_y1,
            half_w,
            btn_h,
        ),
        radii: [6.0; 4],
        fill: style.status_warn_soft,
        stroke: style.status_warn,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            act_rect.origin.x + pad + half_w + 18.0,
            btn_y1 + 7.0,
            (half_w - 20.0).max(0.0),
            16.0,
        ),
        copy_value("action_recapture"),
        11.0,
        style.status_warn,
    ));

    let btn_y2 = btn_y1 + btn_h + 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(act_rect.origin.x + pad, btn_y2, inner_w, btn_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            act_rect.origin.x + pad + 12.0,
            btn_y2 + 7.0,
            (inner_w - 24.0).max(0.0),
            16.0,
        ),
        copy_value("action_export_csv"),
        11.0,
        style.text_primary,
    ));
}

struct FooterLayout {
    width: f32,
    height: f32,
    pad: f32,
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    rows_rendered: usize,
    filtered_count: usize,
    layout: FooterLayout,
    style: &LedgerThemeStyle,
) {
    let footer_h = 40.0;
    let footer_y = (layout.height - footer_h).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, footer_y, layout.width, footer_h),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, footer_y),
        end: Vec2::new(layout.width, footer_y),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    let checksum_display = if state.checksum_hex.trim().is_empty() {
        COPY_CHECKSUM_EMPTY
    } else {
        state.checksum_hex.trim()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(layout.pad, footer_y + 12.0, layout.width * 0.44, 16.0),
        format!("{}：{}", copy_value("label_checksum"), checksum_display),
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            layout.width * 0.48,
            footer_y + 12.0,
            layout.width * 0.30,
            16.0,
        ),
        format!(
            "{COPY_FOOTER_RENDERED}：{rows_rendered} / {filtered_count}（总计 {}）",
            state.rows.len()
        ),
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            (layout.width - layout.pad - 140.0).max(layout.width * 0.78),
            footer_y + 12.0,
            140.0,
            16.0,
        ),
        COPY_FOOTER_BUDGET_OK,
        10.5,
        style.status_ok,
    ));
}

pub fn render_clinical_auscultation_ledger_view(
    state: &ClinicalAuscultationLedgerViewState,
    viewport: ClinicalLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, ClinicalLedgerRenderStats) {
    let style = resolve_theme_style(theme);
    let width = sanitize_dimension(viewport.width, 1280.0);
    let height = sanitize_dimension(viewport.height, 760.0);
    let pad = 16.0;

    let filtered_rows: Vec<&ClinicalLedgerRowVm> = state
        .rows
        .iter()
        .filter(|row| filter_matches(row, state.filter))
        .collect();

    let mut cmds = Vec::with_capacity(420);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, width, pad, &style);

    let kpi_rect = clamped_rect(pad, 70.0, (width - pad * 2.0).max(0.0), 56.0);
    push_kpi_strip(&mut cmds, state, &filtered_rows, kpi_rect, &style);

    let content_top = 138.0;
    let content_h = (height - content_top - 52.0).max(200.0);
    let content_w = (width - pad * 2.0).max(0.0);
    let col_gap = 12.0;
    let left_w = ((content_w - col_gap) * 0.66).max(0.0);
    let right_w = (content_w - col_gap - left_w).max(0.0);

    let table_rect = clamped_rect(pad, content_top, left_w, content_h);
    let rows_rendered = push_ledger_table(&mut cmds, state, &filtered_rows, table_rect, &style);

    let inspector_rect = clamped_rect(pad + left_w + col_gap, content_top, right_w, content_h);
    push_inspector_column(&mut cmds, state, &filtered_rows, inspector_rect, &style);

    push_footer(
        &mut cmds,
        state,
        rows_rendered,
        filtered_rows.len(),
        FooterLayout { width, height, pad },
        &style,
    );

    let total_commands = cmds.len();
    let stats = ClinicalLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
