use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_COL_AREA, COPY_COL_ID, COPY_COL_MATERIAL, COPY_COL_SUBTOTAL, COPY_COL_SURFACE,
    COPY_FOOTER_BUDGET_OK, COPY_FOOTER_FORMULA, COPY_FOOTER_ROWS, COPY_FOOTER_STANDARD,
    COPY_GRADE_FAIL_SHORT, COPY_GRADE_MARGINAL_SHORT, COPY_GRADE_PASS_SHORT, COPY_KPI_BASE_RT60,
    COPY_KPI_PROJ_RT60, COPY_KPI_STI, COPY_LEGEND_BASE, COPY_LEGEND_PROJ, COPY_LEGEND_TARGET,
    COPY_MATRIX_BAND, COPY_MATRIX_GRADE, COPY_MATRIX_PROJECTED, COPY_MATRIX_STI,
    COPY_MATRIX_TARGET, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_UNIT_CNY, COPY_UNIT_SEC, COPY_UNIT_SQM, OCTAVE_BAND_LABELS_ZH, copy_value,
};
use super::state::{
    ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS, AcousticRetrofitLedgerViewState, LedgerGradeBadge,
    MAX_RENDER_ROWS, OCTAVE_BAND_COUNT, RenderStats, RetrofitLedgerViewport, evaluate_band_grade,
    sanitize_finite, sanitize_positive, sanitize_unit,
};

struct LedgerThemeStyle {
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

fn grade_colors(
    grade: LedgerGradeBadge,
    style: &LedgerThemeStyle,
) -> (
    Draw2dColor,
    Draw2dColor,
    Draw2dColor,
    &'static str,
    &'static str,
) {
    match grade {
        LedgerGradeBadge::Pass => (
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
            copy_value("status_pass"),
            COPY_GRADE_PASS_SHORT,
        ),
        LedgerGradeBadge::Marginal => (
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
            copy_value("status_marginal"),
            COPY_GRADE_MARGINAL_SHORT,
        ),
        LedgerGradeBadge::Fail => (
            style.status_error_soft,
            style.status_error,
            style.status_error,
            copy_value("status_fail"),
            COPY_GRADE_FAIL_SHORT,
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
            rect.origin.y + 24.0,
            (rect.width() - 18.0).max(0.0),
            22.0,
        ),
        value_text,
        13.5,
        style.text_primary,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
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
        clamped_rect(pad + 13.0, 10.0, 460.0, 21.0),
        copy_value("title"),
        15.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 13.0, 32.0, 460.0, 16.0),
        state.project_title.clone(),
        10.5,
        style.text_secondary,
    ));

    let (badge_fill, badge_stroke, badge_text_color, badge_label, _) =
        grade_colors(state.overall_grade, style);
    let badge_w = 112.0;
    let badge_x = (width - pad - badge_w).max(pad + 480.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(badge_x, 15.0, badge_w, 28.0),
        radii: [5.0; 4],
        fill: badge_fill,
        stroke: badge_stroke,
        stroke_width: style.stroke_strong,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 12.0, 21.0, badge_w - 20.0, 16.0),
        badge_label,
        10.5,
        badge_text_color,
    ));

    let theme_w = 62.0;
    let theme_x = (badge_x - theme_w - 8.0).max(pad + 410.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(theme_x, 15.0, theme_w, 28.0),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(theme_x + 10.0, 21.0, theme_w - 16.0, 16.0),
        style.theme_label,
        10.0,
        style.text_secondary,
    ));

    let formula_w = 128.0;
    let formula_x = (theme_x - formula_w - 8.0).max(pad + 270.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(formula_x, 15.0, formula_w, 28.0),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(formula_x + 10.0, 21.0, formula_w - 18.0, 16.0),
        state.formula_label.clone(),
        10.0,
        style.text_secondary,
    ));

    let std_w = 176.0;
    let std_x = (formula_x - std_w - 8.0).max(pad + 90.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(std_x, 15.0, std_w, 28.0),
        radii: [5.0; 4],
        fill: style.accent_soft,
        stroke: style.accent,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(std_x + 10.0, 21.0, std_w - 18.0, 16.0),
        state.standard_label.clone(),
        10.0,
        style.accent,
    ));
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    x: f32,
    y: f32,
    total_w: f32,
    style: &LedgerThemeStyle,
) {
    let gap = 10.0;
    let card_w = ((total_w - gap * 4.0) / 5.0).max(110.0);
    let card_h = 54.0;
    let base_mid = (sanitize_positive(state.baseline_rt60_s[2])
        + sanitize_positive(state.baseline_rt60_s[3]))
        * 0.5;
    let proj_mid = (sanitize_positive(state.projected_rt60_s[2])
        + sanitize_positive(state.projected_rt60_s[3]))
        * 0.5;
    let base_sti = sanitize_unit(state.baseline_sti);
    let proj_sti = sanitize_unit(state.projected_sti);
    let area = sanitize_positive(state.total_area_m2);
    let budget = sanitize_positive(state.total_budget_cny);

    let cards = [
        (
            COPY_KPI_BASE_RT60,
            format!("{base_mid:.2} {COPY_UNIT_SEC}"),
            style.text_secondary,
        ),
        (
            COPY_KPI_PROJ_RT60,
            format!("{proj_mid:.2} {COPY_UNIT_SEC}"),
            style.accent,
        ),
        (
            COPY_KPI_STI,
            format!("{base_sti:.2} → {proj_sti:.2}"),
            if proj_sti >= 0.60 {
                style.status_ok
            } else {
                style.status_warn
            },
        ),
        (
            copy_value("total_area"),
            format!("{area:.1} {COPY_UNIT_SQM}"),
            style.accent,
        ),
        (
            copy_value("total_budget"),
            format!("{budget:.0} {COPY_UNIT_CNY}"),
            style.status_warn,
        ),
    ];

    for (idx, (label, val, col)) in cards.iter().enumerate() {
        let cx = x + idx as f32 * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(cx, y, card_w, card_h),
            label,
            val.clone(),
            *col,
            style,
        );
    }
}

fn push_compare_chart_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    rect: Rect,
    style: &LedgerThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 11.0, 260.0, 18.0),
        copy_value("compare_section"),
        12.5,
        style.text_primary,
    ));

    let plot_x = rect.origin.x + 44.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.width() - 60.0).max(120.0);
    let plot_h = (rect.height() - 80.0).max(80.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let mut max_rt = 2.6_f32;
    for i in 0..OCTAVE_BAND_COUNT {
        max_rt = max_rt
            .max(sanitize_positive(state.baseline_rt60_s[i]))
            .max(sanitize_positive(state.projected_rt60_s[i]))
            .max(sanitize_positive(state.target_max_rt60_s[i]));
    }
    let scale_max = (max_rt * 1.15).max(1.0);

    for step_idx in 0..=4 {
        let ratio = step_idx as f32 / 4.0;
        let gy = plot_y + plot_h * (1.0 - ratio);
        let val = scale_max * ratio;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.9,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(rect.origin.x + 8.0, gy - 7.0, 32.0, 14.0),
            format!("{val:.1}"),
            9.0,
            style.text_secondary,
        ));
    }

    let slot_w = plot_w / OCTAVE_BAND_COUNT as f32;
    let bar_w = (slot_w * 0.27).clamp(10.0, 24.0);
    let pair_gap = 4.0;
    for i in 0..OCTAVE_BAND_COUNT {
        let center_x = plot_x + slot_w * (i as f32 + 0.5);
        let base_v = sanitize_positive(state.baseline_rt60_s[i]);
        let proj_v = sanitize_positive(state.projected_rt60_s[i]);
        let tmin = sanitize_positive(state.target_min_rt60_s[i]);
        let tmax = sanitize_positive(state.target_max_rt60_s[i]).max(tmin);

        let y_tmin = plot_y + plot_h * (1.0 - (tmin / scale_max).clamp(0.0, 1.0));
        let y_tmax = plot_y + plot_h * (1.0 - (tmax / scale_max).clamp(0.0, 1.0));
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(
                center_x - bar_w - pair_gap - 4.0,
                y_tmax,
                bar_w * 2.0 + pair_gap + 8.0,
                (y_tmin - y_tmax).max(2.0),
            ),
            fill: style.status_ok_soft,
            stroke: style.status_ok,
            stroke_width: 0.9,
            opacity: 0.45,
        });

        let base_h = (base_v / scale_max).clamp(0.0, 1.0) * plot_h;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                center_x - bar_w - pair_gap * 0.5,
                plot_y + plot_h - base_h,
                bar_w,
                base_h.max(2.0),
            ),
            radii: [2.5; 4],
            fill: style.text_secondary,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.68,
        });

        let proj_h = (proj_v / scale_max).clamp(0.0, 1.0) * plot_h;
        let band_grade = evaluate_band_grade(proj_v, tmin, tmax);
        let proj_color = match band_grade {
            LedgerGradeBadge::Pass => style.accent,
            LedgerGradeBadge::Marginal => style.status_warn,
            LedgerGradeBadge::Fail => style.status_error,
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                center_x + pair_gap * 0.5,
                plot_y + plot_h - proj_h,
                bar_w,
                proj_h.max(2.0),
            ),
            radii: [2.5; 4],
            fill: proj_color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.96,
        });

        cmds.push(Draw2dCommand::text(
            clamped_rect(
                center_x - slot_w * 0.46,
                plot_y + plot_h + 5.0,
                slot_w * 0.92,
                14.0,
            ),
            OCTAVE_BAND_LABELS_ZH[i],
            8.5,
            style.text_secondary,
        ));
    }

    let leg_y = rect.origin.y + rect.height() - 22.0;
    let legend = [
        (style.text_secondary, COPY_LEGEND_BASE),
        (style.accent, COPY_LEGEND_PROJ),
        (style.status_ok, COPY_LEGEND_TARGET),
    ];
    for (idx, (col, text)) in legend.iter().enumerate() {
        let lx = plot_x + idx as f32 * 108.0;
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(lx, leg_y + 2.0, 9.0, 9.0),
            fill: *col,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(lx + 13.0, leg_y, 88.0, 14.0),
            *text,
            9.5,
            style.text_secondary,
        ));
    }
}

fn push_compliance_matrix_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    rect: Rect,
    style: &LedgerThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 11.0, 260.0, 18.0),
        copy_value("standard_section"),
        12.5,
        style.text_primary,
    ));

    let tx = rect.origin.x + 14.0;
    let ty = rect.origin.y + 36.0;
    let tw = (rect.width() - 28.0).max(160.0);
    let col_band = tx + 8.0;
    let col_target = tx + tw * 0.25;
    let col_proj = tx + tw * 0.56;
    let col_grade = tx + tw * 0.78;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(tx, ty, tw, 24.0),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_band, ty + 5.0, 90.0, 14.0),
        COPY_MATRIX_BAND,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_target, ty + 5.0, 120.0, 14.0),
        COPY_MATRIX_TARGET,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_proj, ty + 5.0, 90.0, 14.0),
        COPY_MATRIX_PROJECTED,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_grade, ty + 5.0, 90.0, 14.0),
        COPY_MATRIX_GRADE,
        9.5,
        style.text_secondary,
    ));

    let avail_h = (rect.height() - 72.0).max(140.0);
    let row_h = (avail_h / 7.0).clamp(20.0, 30.0);

    for i in 0..OCTAVE_BAND_COUNT {
        let ry = ty + 26.0 + i as f32 * row_h;
        if i % 2 == 1 {
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(tx, ry, tw, row_h),
                fill: style.sunken_bg,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 0.45,
            });
        }
        let tmin = sanitize_positive(state.target_min_rt60_s[i]);
        let tmax = sanitize_positive(state.target_max_rt60_s[i]).max(tmin);
        let proj = sanitize_positive(state.projected_rt60_s[i]);
        let grade = evaluate_band_grade(proj, tmin, tmax);
        let (pill_fill, pill_stroke, pill_text_col, _, short_label) = grade_colors(grade, style);

        cmds.push(Draw2dCommand::text(
            clamped_rect(col_band, ry + (row_h - 14.0) * 0.5, 92.0, 14.0),
            OCTAVE_BAND_LABELS_ZH[i],
            9.5,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_target, ry + (row_h - 14.0) * 0.5, 130.0, 14.0),
            format!("{tmin:.2}–{tmax:.2} {COPY_UNIT_SEC}"),
            9.5,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_proj, ry + (row_h - 14.0) * 0.5, 88.0, 14.0),
            format!("{proj:.2} {COPY_UNIT_SEC}"),
            9.5,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(col_grade, ry + (row_h - 17.0) * 0.5, 62.0, 17.0),
            radii: [4.0; 4],
            fill: pill_fill,
            stroke: pill_stroke,
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_grade + 16.0, ry + (row_h - 13.0) * 0.5, 36.0, 13.0),
            short_label,
            8.5,
            pill_text_col,
        ));
    }

    let sti_ry = ty + 26.0 + OCTAVE_BAND_COUNT as f32 * row_h;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(tx, sti_ry),
        end: Vec2::new(tx + tw, sti_ry),
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.85,
    });
    let sti = sanitize_unit(state.projected_sti);
    let sti_grade = if sti >= 0.60 {
        LedgerGradeBadge::Pass
    } else if sti >= 0.50 {
        LedgerGradeBadge::Marginal
    } else {
        LedgerGradeBadge::Fail
    };
    let (sti_fill, sti_stroke, sti_text_col, _, sti_label) = grade_colors(sti_grade, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_band, sti_ry + (row_h - 14.0) * 0.5, 110.0, 14.0),
        COPY_MATRIX_STI,
        9.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_target, sti_ry + (row_h - 14.0) * 0.5, 120.0, 14.0),
        "不低于 0.60",
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_proj, sti_ry + (row_h - 14.0) * 0.5, 88.0, 14.0),
        format!("{sti:.2}"),
        9.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(col_grade, sti_ry + (row_h - 17.0) * 0.5, 62.0, 17.0),
        radii: [4.0; 4],
        fill: sti_fill,
        stroke: sti_stroke,
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_grade + 16.0, sti_ry + (row_h - 13.0) * 0.5, 36.0, 13.0),
        sti_label,
        8.5,
        sti_text_col,
    ));
}

fn push_ledger_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    rect: Rect,
    style: &LedgerThemeStyle,
) -> usize {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 11.0, 280.0, 18.0),
        copy_value("ledger_section"),
        12.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + rect.width() - 126.0,
            rect.origin.y + 13.0,
            112.0,
            15.0,
        ),
        format!(
            "{} {} 条",
            COPY_FOOTER_ROWS,
            state.rows.len().min(MAX_RENDER_ROWS)
        ),
        9.5,
        style.text_secondary,
    ));

    let tx = rect.origin.x + 14.0;
    let ty = rect.origin.y + 36.0;
    let tw = (rect.width() - 28.0).max(220.0);
    let col_id = tx + 6.0;
    let col_surf = tx + 48.0;
    let col_mat = tx + tw * 0.34;
    let col_area = tx + tw * 0.68;
    let col_sub = tx + tw * 0.82;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(tx, ty, tw, 24.0),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_id, ty + 5.0, 38.0, 14.0),
        COPY_COL_ID,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_surf, ty + 5.0, 120.0, 14.0),
        COPY_COL_SURFACE,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_mat, ty + 5.0, 160.0, 14.0),
        COPY_COL_MATERIAL,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_area, ty + 5.0, 74.0, 14.0),
        COPY_COL_AREA,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_sub, ty + 5.0, 96.0, 14.0),
        COPY_COL_SUBTOTAL,
        9.5,
        style.text_secondary,
    ));

    let body_y = ty + 28.0;
    let body_h = (rect.height() - 120.0).max(160.0);
    let mut rendered = 0usize;

    if state.rows.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(tx + tw * 0.12, body_y + body_h * 0.36, tw * 0.76, 44.0),
            radii: [6.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_strong,
            stroke_width: style.stroke_base,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                tx + tw * 0.16,
                body_y + body_h * 0.36 + 14.0,
                tw * 0.68,
                16.0,
            ),
            copy_value("empty_patches"),
            11.0,
            style.text_secondary,
        ));
    } else {
        let count = state.rows.len().min(MAX_RENDER_ROWS);
        let row_h = (body_h / count.max(1) as f32).clamp(13.5, 28.0);
        let font_sz = if row_h < 17.0 { 8.5 } else { 9.5 };
        for (idx, row) in state.rows.iter().take(MAX_RENDER_ROWS).enumerate() {
            if cmds.len() + 6 > ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS - 24 {
                break;
            }
            let ry = body_y + idx as f32 * row_h;
            if idx % 2 == 1 {
                cmds.push(Draw2dCommand::Rect {
                    rect: clamped_rect(tx, ry, tw, row_h),
                    fill: style.sunken_bg,
                    stroke: style.none,
                    stroke_width: 0.0,
                    opacity: 0.42,
                });
            }
            let text_y = ry + (row_h - 12.0).max(0.0) * 0.5;
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_id, text_y, 38.0, 13.0),
                format!("{:02}", row.patch_id),
                font_sz,
                style.text_secondary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_surf, text_y, tw * 0.25, 13.0),
                row.surface_label.clone(),
                font_sz,
                style.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_mat, text_y, tw * 0.32, 13.0),
                row.material_label.clone(),
                font_sz,
                style.text_secondary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_area, text_y, tw * 0.13, 13.0),
                format!("{:.1}", sanitize_positive(row.area_m2)),
                font_sz,
                style.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_sub, text_y, tw * 0.17, 13.0),
                format!("{:.0} {COPY_UNIT_CNY}", sanitize_positive(row.subtotal_cny)),
                font_sz,
                style.accent,
            ));
            rendered += 1;
        }
    }

    let sum_y = rect.origin.y + rect.height() - 48.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(tx, sum_y),
        end: Vec2::new(tx + tw, sum_y),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(tx + 6.0, sum_y + 14.0, 190.0, 16.0),
        format!(
            "{} {:.1} {COPY_UNIT_SQM}",
            copy_value("total_area"),
            sanitize_positive(state.total_area_m2)
        ),
        10.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(tx + 206.0, sum_y + 14.0, 210.0, 16.0),
        format!(
            "{} {:.0} {COPY_UNIT_CNY}",
            copy_value("total_budget"),
            sanitize_positive(state.total_budget_cny)
        ),
        10.5,
        style.status_warn,
    ));

    let btn_w = 148.0;
    let btn_x = (tx + tw - btn_w).max(tx + 380.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(btn_x, sum_y + 8.0, btn_w, 30.0),
        radii: [5.0; 4],
        fill: style.accent,
        stroke: style.accent,
        stroke_width: style.stroke_strong,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(btn_x + 18.0, sum_y + 15.0, btn_w - 28.0, 16.0),
        copy_value("export_ledger"),
        10.5,
        style.on_accent,
    ));

    rendered
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    width: f32,
    height: f32,
    pad: f32,
    rows_rendered: usize,
    style: &LedgerThemeStyle,
) {
    let fh = 28.0;
    let fy = (height - fh).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, fy, width, fh),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, fy),
        end: Vec2::new(width, fy),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    let summary = format!(
        "{COPY_FOOTER_ROWS} {rows_rendered} · {COPY_FOOTER_STANDARD} {} · {COPY_FOOTER_FORMULA} {}",
        state.standard_label, state.formula_label
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad, fy + 6.0, (width - 200.0).max(160.0), 16.0),
        summary,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(width - pad - 140.0, fy + 6.0, 140.0, 16.0),
        COPY_FOOTER_BUDGET_OK,
        10.0,
        style.status_ok,
    ));
}

pub fn render_acoustic_retrofit_ledger_view(
    state: &AcousticRetrofitLedgerViewState,
    viewport: RetrofitLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RenderStats) {
    let width = sanitize_finite(viewport.width, 1280.0).max(640.0);
    let height = sanitize_finite(viewport.height, 760.0).max(480.0);
    let style = resolve_theme_style(theme);
    let pad = 16.0;
    let content_w = (width - pad * 2.0).max(240.0);
    let mut cmds = Vec::with_capacity(420);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, width, pad, &style);
    push_kpi_strip(&mut cmds, state, pad, 70.0, content_w, &style);

    let body_y = 138.0;
    let body_h = (height - body_y - 40.0).max(260.0);
    let col_gap = 14.0;
    let left_w = (content_w * 0.46).max(260.0);
    let right_x = pad + left_w + col_gap;
    let right_w = (content_w - left_w - col_gap).max(280.0);
    let chart_h = (body_h * 0.52).max(160.0);
    let matrix_y = body_y + chart_h + 12.0;
    let matrix_h = (body_h - chart_h - 12.0).max(150.0);

    push_compare_chart_panel(
        &mut cmds,
        state,
        clamped_rect(pad, body_y, left_w, chart_h),
        &style,
    );
    push_compliance_matrix_panel(
        &mut cmds,
        state,
        clamped_rect(pad, matrix_y, left_w, matrix_h),
        &style,
    );
    let rows_rendered = push_ledger_panel(
        &mut cmds,
        state,
        clamped_rect(right_x, body_y, right_w, body_h),
        &style,
    );
    push_footer(&mut cmds, state, width, height, pad, rows_rendered, &style);

    let stats = RenderStats {
        total_commands: cmds.len(),
        rows_rendered,
        within_budget: cmds.len() <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
