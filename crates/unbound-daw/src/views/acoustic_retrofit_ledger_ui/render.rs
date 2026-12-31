use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_BADGE_FAIL, COPY_BADGE_MARGINAL, COPY_BADGE_PASS, COPY_COL_BAND, COPY_COL_BASELINE,
    COPY_COL_ENVELOPE, COPY_COL_PROJECTED, COPY_COL_STATUS, COPY_COMPARE_SECTION,
    COPY_DEFAULT_FORMULA, COPY_DEFAULT_PROJECT, COPY_DEFAULT_STANDARD, COPY_EMPTY_PATCHES,
    COPY_EXPORT_LEDGER, COPY_LEDGER_COL_AREA, COPY_LEDGER_COL_ID, COPY_LEDGER_COL_MATERIAL,
    COPY_LEDGER_COL_SHARE, COPY_LEDGER_COL_SUBTOTAL, COPY_LEDGER_COL_SURFACE, COPY_LEDGER_SECTION,
    COPY_LEGEND_BASELINE, COPY_LEGEND_ENVELOPE, COPY_LEGEND_PROJECTED, COPY_STANDARD_SECTION,
    COPY_STATUS_FAIL, COPY_STATUS_MARGINAL, COPY_STATUS_PASS, COPY_STI_LABEL, COPY_TITLE,
    COPY_TOTAL_AREA, COPY_TOTAL_BUDGET, COPY_UNIT_CNY, COPY_UNIT_HZ, COPY_UNIT_ROW, COPY_UNIT_SEC,
    COPY_UNIT_SQM, OCTAVE_LABELS_ZH,
};
use super::state::{
    ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS, ACOUSTIC_RETROFIT_MAX_VISIBLE_ROWS,
    AcousticRetrofitLedgerViewState, LedgerGradeBadge, OCTAVE_BAND_COUNT, RenderStats,
    RetrofitLedgerViewport, RetrofitPatchRowVm,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const TOP_BAR_H: f32 = 54.0;
const UPPER_SECTION_H: f32 = 248.0;
const FOOTER_H: f32 = 74.0;
const HEADER_ROW_H: f32 = 26.0;
const MATRIX_ROW_H: f32 = 29.0;
const DATA_ROW_H: f32 = 28.0;
const MAX_COMMANDS_PER_ROW: usize = 10;
const RESERVED_FOOTER_COMMANDS: usize = 20;

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn safe_val(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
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

fn push_line(
    cmds: &mut Vec<Draw2dCommand>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Draw2dColor,
    width: f32,
) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y0),
        end: Vec2::new(x1, y1),
        color,
        width,
        opacity: 1.0,
    });
}

fn grade_palette(
    grade: LedgerGradeBadge,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str, &'static str) {
    match grade {
        LedgerGradeBadge::Pass => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_STATUS_PASS,
            COPY_BADGE_PASS,
        ),
        LedgerGradeBadge::Marginal => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STATUS_MARGINAL,
            COPY_BADGE_MARGINAL,
        ),
        LedgerGradeBadge::Fail => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STATUS_FAIL,
            COPY_BADGE_FAIL,
        ),
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, TOP_BAR_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let (grade_fg, grade_bg, grade_text, _) = grade_palette(state.overall_grade, tokens);

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 20.0, y + TOP_BAR_H * 0.5),
        radius: 5.5,
        fill: grade_fg,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 8.0, (w * 0.42).max(160.0), 22.0),
        COPY_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let proj_label = if state.project_title.trim().is_empty() {
        COPY_DEFAULT_PROJECT
    } else {
        state.project_title.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 30.0, (w * 0.42).max(160.0), 16.0),
        proj_label,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_y = y + 13.0;
    let grade_w = 112.0;
    let grade_x = x + w - grade_w - 14.0;
    push_card(
        cmds,
        clamped_rect(grade_x, badge_y, grade_w, 28.0),
        6.0,
        grade_bg,
        grade_fg,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(grade_x + 12.0, badge_y + 6.0, grade_w - 24.0, 16.0),
        grade_text,
        11.5,
        grade_fg,
    ));

    let formula_w = (w * 0.17).clamp(130.0, 210.0);
    let formula_x = grade_x - formula_w - 10.0;
    push_card(
        cmds,
        clamped_rect(formula_x, badge_y, formula_w, 28.0),
        6.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let formula_text = if state.formula_label.trim().is_empty() {
        COPY_DEFAULT_FORMULA
    } else {
        state.formula_label.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(formula_x + 10.0, badge_y + 6.0, formula_w - 20.0, 16.0),
        formula_text,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let std_w = (w * 0.18).clamp(130.0, 220.0);
    let std_x = formula_x - std_w - 10.0;
    push_card(
        cmds,
        clamped_rect(std_x, badge_y, std_w, 28.0),
        6.0,
        tokens.accent.soft.to_draw2d(),
        tokens.accent.selection_border.to_draw2d(),
        1.0,
    );
    let std_text = if state.standard_label.trim().is_empty() {
        COPY_DEFAULT_STANDARD
    } else {
        state.standard_label.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(std_x + 10.0, badge_y + 6.0, std_w - 20.0, 16.0),
        std_text,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
}

fn render_compliance_matrix(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 20.0),
        COPY_STANDARD_SECTION,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let hdr_y = y + 36.0;
    push_card(
        cmds,
        clamped_rect(inner_x, hdr_y, inner_w, HEADER_ROW_H),
        4.0,
        tokens.surface.overlay.to_draw2d(),
        none_color(),
        0.0,
    );

    let offsets: [f32; 5] = [0.00, 0.21, 0.39, 0.57, 0.80];
    let widths: [f32; 5] = [0.20, 0.17, 0.17, 0.22, 0.19];
    let headers: [&str; 5] = [
        COPY_COL_BAND,
        COPY_COL_BASELINE,
        COPY_COL_PROJECTED,
        COPY_COL_ENVELOPE,
        COPY_COL_STATUS,
    ];

    for idx in 0..5 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[idx] + 6.0,
                hdr_y + 5.0,
                (inner_w * widths[idx] - 8.0).max(0.0),
                16.0,
            ),
            headers[idx],
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = hdr_y + HEADER_ROW_H + 4.0;
    for band in 0..OCTAVE_BAND_COUNT {
        let ry = body_y + band as f32 * MATRIX_ROW_H;
        if band % 2 == 1 {
            push_card(
                cmds,
                clamped_rect(inner_x, ry, inner_w, MATRIX_ROW_H - 2.0),
                3.0,
                tokens.surface.overlay.to_draw2d(),
                none_color(),
                0.0,
            );
        }

        let (fg, bg, _, badge_short) = grade_palette(state.band_grade(band), tokens);
        let band_str = format!("{} {COPY_UNIT_HZ}", OCTAVE_LABELS_ZH[band]);
        let base_str = format!(
            "{:.2} {COPY_UNIT_SEC}",
            safe_val(state.baseline_rt60_s[band])
        );
        let proj_str = format!(
            "{:.2} {COPY_UNIT_SEC}",
            safe_val(state.projected_rt60_s[band])
        );
        let env_str = format!(
            "{:.2}~{:.2}",
            safe_val(state.target_min_rt60_s[band]),
            safe_val(state.target_max_rt60_s[band])
        );

        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[0] + 6.0,
                ry + 6.0,
                inner_w * widths[0],
                16.0,
            ),
            band_str,
            10.5,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[1] + 6.0,
                ry + 6.0,
                inner_w * widths[1],
                16.0,
            ),
            base_str,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[2] + 6.0,
                ry + 6.0,
                inner_w * widths[2],
                16.0,
            ),
            proj_str,
            10.5,
            fg,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[3] + 6.0,
                ry + 6.0,
                inner_w * widths[3],
                16.0,
            ),
            env_str,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));

        let pill_x = inner_x + inner_w * offsets[4] + 2.0;
        let pill_w = (inner_w * widths[4] - 6.0).max(36.0);
        push_card(
            cmds,
            clamped_rect(pill_x, ry + 4.0, pill_w, MATRIX_ROW_H - 10.0),
            4.0,
            bg,
            fg,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(pill_x + 8.0, ry + 6.0, (pill_w - 16.0).max(0.0), 15.0),
            badge_short,
            10.0,
            fg,
        ));
    }
}

fn render_comparison_chart(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w * 0.45).max(140.0), 20.0),
        COPY_COMPARE_SECTION,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let legend_items: [(&str, Draw2dColor); 3] = [
        (COPY_LEGEND_BASELINE, tokens.text.secondary.to_draw2d()),
        (COPY_LEGEND_PROJECTED, tokens.status.success.to_draw2d()),
        (COPY_LEGEND_ENVELOPE, tokens.accent.soft.to_draw2d()),
    ];
    let mut lx = x + w - 266.0;
    for (label, color) in legend_items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx, y + 19.0),
            radius: 4.0,
            fill: color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(lx + 8.0, y + 12.0, 74.0, 15.0),
            label,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
        lx += 88.0;
    }

    let plot_x = x + 46.0;
    let plot_y = y + 40.0;
    let plot_w = (w - 64.0).max(120.0);
    let plot_h = (h - 98.0).max(80.0);

    let mut max_rt = 3.0_f32;
    for idx in 0..OCTAVE_BAND_COUNT {
        max_rt = max_rt
            .max(safe_val(state.baseline_rt60_s[idx]))
            .max(safe_val(state.projected_rt60_s[idx]))
            .max(safe_val(state.target_max_rt60_s[idx]));
    }
    let y_scale_max = (max_rt * 1.12).max(1.0);

    for step in 0..=3 {
        let ratio = step as f32 / 3.0;
        let gy = plot_y + plot_h * (1.0 - ratio);
        push_line(
            cmds,
            plot_x,
            gy,
            plot_x + plot_w,
            gy,
            tokens.border.divider.to_draw2d(),
            1.0,
        );
        let tick_val = y_scale_max * ratio;
        let tick_str = format!("{tick_val:.1}");
        cmds.push(Draw2dCommand::text(
            clamped_rect(x + 12.0, gy - 7.0, 30.0, 14.0),
            tick_str,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let slot_w = plot_w / OCTAVE_BAND_COUNT as f32;
    let bar_w = (slot_w * 0.28).clamp(10.0, 26.0);
    let bar_gap = 6.0;

    for band in 0..OCTAVE_BAND_COUNT {
        let sx = plot_x + band as f32 * slot_w;
        let env_min = safe_val(state.target_min_rt60_s[band]).min(y_scale_max);
        let env_max = safe_val(state.target_max_rt60_s[band]).min(y_scale_max);
        let env_top = plot_y + plot_h * (1.0 - env_max / y_scale_max);
        let env_bot = plot_y + plot_h * (1.0 - env_min / y_scale_max);
        let env_h = (env_bot - env_top).max(2.0);
        push_card(
            cmds,
            clamped_rect(sx + 8.0, env_top, (slot_w - 16.0).max(8.0), env_h),
            3.0,
            tokens.accent.soft.to_draw2d(),
            tokens.accent.selection_border.to_draw2d(),
            0.75,
        );

        let group_w = bar_w * 2.0 + bar_gap;
        let gx = sx + (slot_w - group_w) * 0.5;

        let base_val = safe_val(state.baseline_rt60_s[band]).min(y_scale_max);
        let base_h = (plot_h * (base_val / y_scale_max)).max(2.0);
        push_card(
            cmds,
            clamped_rect(gx, plot_y + plot_h - base_h, bar_w, base_h),
            3.0,
            tokens.text.secondary.to_draw2d(),
            none_color(),
            0.0,
        );

        let proj_val = safe_val(state.projected_rt60_s[band]).min(y_scale_max);
        let proj_h = (plot_h * (proj_val / y_scale_max)).max(2.0);
        let (proj_fg, _, _, _) = grade_palette(state.band_grade(band), tokens);
        push_card(
            cmds,
            clamped_rect(
                gx + bar_w + bar_gap,
                plot_y + plot_h - proj_h,
                bar_w,
                proj_h,
            ),
            3.0,
            proj_fg,
            none_color(),
            0.0,
        );

        cmds.push(Draw2dCommand::text(
            clamped_rect(
                sx + 6.0,
                plot_y + plot_h + 6.0,
                (slot_w - 12.0).max(16.0),
                14.0,
            ),
            OCTAVE_LABELS_ZH[band],
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let sti_y = y + h - 32.0;
    let sti_label = format!(
        "{COPY_STI_LABEL}：{:.2} -> {:.2}",
        safe_val(state.baseline_sti),
        safe_val(state.projected_sti)
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, sti_y + 2.0, 210.0, 16.0),
        sti_label,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    let meter_x = x + 230.0;
    let meter_w = (x + w - 16.0 - meter_x).max(60.0);
    push_card(
        cmds,
        clamped_rect(meter_x, sti_y + 4.0, meter_w, 10.0),
        5.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let proj_sti_ratio = safe_val(state.projected_sti).clamp(0.0, 1.0);
    if proj_sti_ratio > 0.0 {
        let sti_color = if proj_sti_ratio >= 0.60 {
            tokens.status.success.to_draw2d()
        } else if proj_sti_ratio >= 0.45 {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        };
        push_card(
            cmds,
            clamped_rect(meter_x, sti_y + 4.0, meter_w * proj_sti_ratio, 10.0),
            5.0,
            sti_color,
            none_color(),
            0.0,
        );
    }
}

fn render_ledger_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> usize {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w * 0.55).max(160.0), 20.0),
        COPY_LEDGER_SECTION,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let count_badge = format!("共 {} {COPY_UNIT_ROW}", state.rows.len());
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + w - 134.0, y + 11.0, 120.0, 18.0),
        count_badge,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let hdr_y = y + 36.0;
    push_card(
        cmds,
        clamped_rect(inner_x, hdr_y, inner_w, HEADER_ROW_H),
        4.0,
        tokens.surface.overlay.to_draw2d(),
        none_color(),
        0.0,
    );

    let offsets: [f32; 6] = [0.00, 0.08, 0.28, 0.55, 0.70, 0.85];
    let widths: [f32; 6] = [0.07, 0.19, 0.26, 0.14, 0.14, 0.14];
    let headers: [&str; 6] = [
        COPY_LEDGER_COL_ID,
        COPY_LEDGER_COL_SURFACE,
        COPY_LEDGER_COL_MATERIAL,
        COPY_LEDGER_COL_AREA,
        COPY_LEDGER_COL_SUBTOTAL,
        COPY_LEDGER_COL_SHARE,
    ];

    for idx in 0..6 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[idx] + 6.0,
                hdr_y + 5.0,
                (inner_w * widths[idx] - 8.0).max(0.0),
                16.0,
            ),
            headers[idx],
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = hdr_y + HEADER_ROW_H + 4.0;
    let body_h = (y + h - 10.0 - body_y).max(0.0);

    if state.rows.is_empty() {
        let empty_h = body_h.clamp(56.0, 120.0);
        push_card(
            cmds,
            clamped_rect(inner_x, body_y + 8.0, inner_w, empty_h),
            6.0,
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(inner_x + 24.0, body_y + 8.0 + empty_h * 0.5),
            radius: 4.5,
            fill: tokens.accent.primary.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 38.0,
                body_y + 8.0 + empty_h * 0.5 - 9.0,
                (inner_w - 52.0).max(0.0),
                20.0,
            ),
            COPY_EMPTY_PATCHES,
            12.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let area_sum = if state.total_area_m2 > 0.0 && state.total_area_m2.is_finite() {
        state.total_area_m2
    } else {
        state
            .rows
            .iter()
            .map(|r| safe_val(r.area_m2))
            .sum::<f32>()
            .max(1.0)
    };

    let max_by_height = (body_h / DATA_ROW_H).floor().max(0.0) as usize;
    let row_cap = max_by_height.min(ACOUSTIC_RETROFIT_MAX_VISIBLE_ROWS);
    let mut rows_rendered = 0usize;

    for (idx, row) in state.rows.iter().take(row_cap).enumerate() {
        let budget_limit =
            ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS.saturating_sub(RESERVED_FOOTER_COMMANDS);
        if cmds.len().saturating_add(MAX_COMMANDS_PER_ROW) > budget_limit {
            break;
        }
        render_patch_row(
            cmds,
            row,
            tokens,
            idx,
            inner_x,
            body_y + idx as f32 * DATA_ROW_H,
            inner_w,
            area_sum,
            &offsets,
            &widths,
        );
        rows_rendered = rows_rendered.saturating_add(1);
    }

    rows_rendered
}

#[allow(clippy::too_many_arguments)]
fn render_patch_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &RetrofitPatchRowVm,
    tokens: &StudioThemeTokens,
    idx: usize,
    inner_x: f32,
    ry: f32,
    inner_w: f32,
    area_sum: f32,
    offsets: &[f32; 6],
    widths: &[f32; 6],
) {
    let row_bg = if idx % 2 == 0 {
        tokens.surface.panel.to_draw2d()
    } else {
        tokens.surface.overlay.to_draw2d()
    };

    push_card(
        cmds,
        clamped_rect(inner_x, ry, inner_w, DATA_ROW_H - 2.0),
        3.0,
        row_bg,
        none_color(),
        0.0,
    );

    let id_str = format!("#{:03}", row.patch_id);
    let area_val = safe_val(row.area_m2);
    let area_str = format!("{area_val:.1} {COPY_UNIT_SQM}");
    let cost_str = format!("{:.0} {COPY_UNIT_CNY}", safe_val(row.subtotal_cny));

    let values: [(&str, Draw2dColor); 5] = [
        (id_str.as_str(), tokens.text.secondary.to_draw2d()),
        (row.surface_label.as_str(), tokens.text.primary.to_draw2d()),
        (row.material_label.as_str(), tokens.text.primary.to_draw2d()),
        (area_str.as_str(), tokens.text.secondary.to_draw2d()),
        (cost_str.as_str(), tokens.text.primary.to_draw2d()),
    ];

    for (col_idx, &(val, color)) in values.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * offsets[col_idx] + 6.0,
                ry + 6.0,
                (inner_w * widths[col_idx] - 8.0).max(0.0),
                15.0,
            ),
            val,
            10.5,
            color,
        ));
    }

    let share = (area_val / area_sum).clamp(0.0, 1.0);
    let bar_x = inner_x + inner_w * offsets[5] + 6.0;
    let bar_w = (inner_w * widths[5] - 18.0).max(32.0);
    push_card(
        cmds,
        clamped_rect(bar_x, ry + 9.0, bar_w, 8.0),
        4.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        0.5,
    );
    if share > 0.0 {
        push_card(
            cmds,
            clamped_rect(bar_x, ry + 9.0, (bar_w * share).max(3.0), 8.0),
            4.0,
            tokens.accent.primary.to_draw2d(),
            none_color(),
            0.0,
        );
    }

    push_line(
        cmds,
        inner_x,
        ry + DATA_ROW_H - 1.0,
        inner_x + inner_w,
        ry + DATA_ROW_H - 1.0,
        tokens.border.divider.to_draw2d(),
        1.0,
    );
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticRetrofitLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FOOTER_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let lcd_w = (w * 0.68).max(240.0);
    let lcd_x = x + 14.0;
    let lcd_y = y + 12.0;
    let lcd_h = FOOTER_H - 24.0;
    push_card(
        cmds,
        clamped_rect(lcd_x, lcd_y, lcd_w, lcd_h),
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );

    let area_line = format!(
        "{COPY_TOTAL_AREA}：{:.1} {COPY_UNIT_SQM}",
        safe_val(state.total_area_m2)
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 14.0, lcd_y + 15.0, (lcd_w * 0.34).max(120.0), 20.0),
        area_line,
        13.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let budget_line = format!(
        "{COPY_TOTAL_BUDGET}：{:.0} {COPY_UNIT_CNY}",
        safe_val(state.total_budget_cny)
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            lcd_x + lcd_w * 0.37,
            lcd_y + 15.0,
            (lcd_w * 0.35).max(120.0),
            20.0,
        ),
        budget_line,
        13.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let sti_line = format!(
        "{COPY_STI_LABEL}：{:.2} / {:.2}",
        safe_val(state.baseline_sti),
        safe_val(state.projected_sti)
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            lcd_x + lcd_w * 0.72,
            lcd_y + 16.0,
            (lcd_w * 0.26).max(90.0),
            18.0,
        ),
        sti_line,
        11.5,
        tokens.lcd.secondary_label.to_draw2d(),
    ));

    let btn_x = lcd_x + lcd_w + 18.0;
    let btn_w = (x + w - 14.0 - btn_x).max(120.0);
    let btn_y = y + 18.0;
    let btn_h = FOOTER_H - 36.0;
    push_card(
        cmds,
        clamped_rect(btn_x, btn_y, btn_w, btn_h),
        6.0,
        tokens.accent.primary.to_draw2d(),
        tokens.accent.hover.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(btn_x + 16.0, btn_y + 11.0, (btn_w - 32.0).max(0.0), 18.0),
        COPY_EXPORT_LEDGER,
        12.5,
        tokens.text.on_accent.to_draw2d(),
    ));
}

#[must_use]
pub fn render_acoustic_retrofit_ledger_view(
    state: &AcousticRetrofitLedgerViewState,
    viewport: RetrofitLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), RenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(320);

    push_card(
        &mut cmds,
        clamped_rect(0.0, 0.0, viewport.width, viewport.height),
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let content_x = OUTER_PAD;
    let content_w = (viewport.width - OUTER_PAD * 2.0).max(0.0);
    let top_y = OUTER_PAD;

    render_top_bar(&mut cmds, state, tokens, content_x, top_y, content_w);

    let upper_y = top_y + TOP_BAR_H + SECTION_GAP;
    let matrix_w = ((content_w - SECTION_GAP) * 0.42).max(260.0);
    let chart_x = content_x + matrix_w + SECTION_GAP;
    let chart_w = (content_x + content_w - chart_x).max(280.0);

    render_compliance_matrix(
        &mut cmds,
        state,
        tokens,
        content_x,
        upper_y,
        matrix_w,
        UPPER_SECTION_H,
    );
    render_comparison_chart(
        &mut cmds,
        state,
        tokens,
        chart_x,
        upper_y,
        chart_w,
        UPPER_SECTION_H,
    );

    let footer_y =
        (viewport.height - OUTER_PAD - FOOTER_H).max(upper_y + UPPER_SECTION_H + SECTION_GAP);
    let ledger_y = upper_y + UPPER_SECTION_H + SECTION_GAP;
    let ledger_h = (footer_y - SECTION_GAP - ledger_y).max(96.0);

    let rows_rendered = render_ledger_section(
        &mut cmds, state, tokens, content_x, ledger_y, content_w, ledger_h,
    );

    render_footer(&mut cmds, state, tokens, content_x, footer_y, content_w);

    let total_commands = cmds.len();
    let stats = RenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
