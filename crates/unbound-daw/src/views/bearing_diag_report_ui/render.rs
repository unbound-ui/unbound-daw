use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_EXPORT_CSV, COPY_COL_ASSET, COPY_COL_ERROR_PCT, COPY_COL_EXPECTED_HZ,
    COPY_COL_FAULT, COPY_COL_HARMONIC, COPY_COL_OBSERVED_HZ, COPY_DEFAULT_ASSET,
    COPY_EMPTY_MATCHES, COPY_PANEL_TITLE, COPY_SECTION_ISO, COPY_SECTION_MATCHES,
    COPY_SECTION_WORKORDERS, COPY_TREND_STABLE, COPY_TREND_TITLE, COPY_TREND_URGENT,
    COPY_TREND_WATCH, COPY_UNIT_COUNT, COPY_UNIT_HZ, COPY_ZONE_A, COPY_ZONE_B, COPY_ZONE_C,
    COPY_ZONE_D,
};
use super::state::{
    BEARING_REPORT_MAX_DRAW_COMMANDS, BEARING_REPORT_MAX_VISIBLE_ROWS, BearingDiagReportViewState,
    FaultMatchRowVm, ReportRenderStats, ReportViewport,
};

const OUTER_PAD: f32 = 16.0;
const TOP_BAR_H: f32 = 46.0;
const SECTION_GAP: f32 = 12.0;
const ISO_SECTION_H: f32 = 114.0;
const FOOTER_H: f32 = 96.0;
const HEADER_ROW_H: f32 = 28.0;
const DATA_ROW_H: f32 = 28.0;
const MAX_COMMANDS_PER_ROW: usize = 8;
const RESERVED_FOOTER_COMMANDS: usize = 16;

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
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

fn push_divider(cmds: &mut Vec<Draw2dCommand>, x0: f32, x1: f32, y: f32, color: Draw2dColor) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y),
        end: Vec2::new(x1, y),
        color,
        width: 1.0,
        opacity: 1.0,
    });
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BearingDiagReportViewState,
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

    let indicator_color = if state.has_critical_zone() {
        tokens.status.error.to_draw2d()
    } else if state.zone_c_count > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 18.0, y + TOP_BAR_H * 0.5),
        radius: 5.0,
        fill: indicator_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 32.0, y + 12.0, (w * 0.58).max(120.0), 24.0),
        COPY_PANEL_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_w = (w * 0.30).clamp(140.0, 260.0);
    let badge_x = x + w - badge_w - 12.0;
    let badge_y = y + 9.0;
    push_card(
        cmds,
        clamped_rect(badge_x, badge_y, badge_w, 28.0),
        6.0,
        tokens.accent.soft.to_draw2d(),
        tokens.accent.selection_border.to_draw2d(),
        1.0,
    );

    let asset_label = if state.active_asset_label.trim().is_empty() {
        COPY_DEFAULT_ASSET
    } else {
        state.active_asset_label.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            badge_x + 10.0,
            badge_y + 6.0,
            (badge_w - 20.0).max(0.0),
            18.0,
        ),
        asset_label,
        11.5,
        tokens.text.primary.to_draw2d(),
    ));
}

fn render_iso_overview(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BearingDiagReportViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, ISO_SECTION_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 20.0),
        COPY_SECTION_ISO,
        12.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let card_gap = 10.0;
    let card_w = ((inner_w - card_gap * 3.0) / 4.0).max(0.0);
    let card_y = y + 34.0;
    let card_h = 48.0;

    let zones: [(&str, usize, Draw2dColor, Draw2dColor); 4] = [
        (
            COPY_ZONE_A,
            state.zone_a_count,
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        (
            COPY_ZONE_B,
            state.zone_b_count,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        (
            COPY_ZONE_C,
            state.zone_c_count,
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        (
            COPY_ZONE_D,
            state.zone_d_count,
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    ];

    for (idx, &(label, count, fg, bg)) in zones.iter().enumerate() {
        let cx = inner_x + idx as f32 * (card_w + card_gap);
        push_card(
            cmds,
            clamped_rect(cx, card_y, card_w, card_h),
            6.0,
            bg,
            fg,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 10.0, card_y + 6.0, (card_w - 20.0).max(0.0), 16.0),
            label,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        let count_text = format!("{count} {COPY_UNIT_COUNT}");
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 10.0, card_y + 24.0, (card_w - 20.0).max(0.0), 18.0),
            count_text,
            13.5,
            fg,
        ));
    }

    let bar_y = y + 92.0;
    let bar_h = 10.0;
    push_card(
        cmds,
        clamped_rect(inner_x, bar_y, inner_w, bar_h),
        5.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let total = state.total_zone_count();
    if total > 0 && inner_w > 0.0 {
        let mut cursor = inner_x;
        let denom = total as f32;
        for &(_, count, fg, _) in &zones {
            if count == 0 {
                continue;
            }
            let seg_w = (inner_w * (count as f32 / denom)).max(2.0);
            let remaining = (inner_x + inner_w - cursor).max(0.0);
            let clamped_w = seg_w.min(remaining);
            if clamped_w <= 0.0 {
                break;
            }
            push_card(
                cmds,
                clamped_rect(cursor, bar_y, clamped_w, bar_h),
                3.0,
                fg,
                none_color(),
                0.0,
            );
            cursor += clamped_w;
        }
    }
}

fn render_matches_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BearingDiagReportViewState,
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
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 20.0),
        COPY_SECTION_MATCHES,
        12.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let hdr_y = y + 34.0;
    push_card(
        cmds,
        clamped_rect(inner_x, hdr_y, inner_w, HEADER_ROW_H),
        4.0,
        tokens.surface.overlay.to_draw2d(),
        none_color(),
        0.0,
    );

    let col_offsets: [f32; 6] = [0.00, 0.16, 0.44, 0.56, 0.71, 0.86];
    let col_widths: [f32; 6] = [0.15, 0.27, 0.11, 0.14, 0.14, 0.13];
    let headers: [&str; 6] = [
        COPY_COL_ASSET,
        COPY_COL_FAULT,
        COPY_COL_HARMONIC,
        COPY_COL_EXPECTED_HZ,
        COPY_COL_OBSERVED_HZ,
        COPY_COL_ERROR_PCT,
    ];

    for idx in 0..6 {
        let cx = inner_x + inner_w * col_offsets[idx] + 6.0;
        let cw = (inner_w * col_widths[idx] - 8.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, hdr_y + 6.0, cw, 16.0),
            headers[idx],
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = hdr_y + HEADER_ROW_H + 4.0;
    let body_h = (y + h - 10.0 - body_y).max(0.0);

    if state.matches.is_empty() {
        let empty_h = body_h.clamp(48.0, 96.0);
        push_card(
            cmds,
            clamped_rect(inner_x, body_y + 8.0, inner_w, empty_h),
            6.0,
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(inner_x + 22.0, body_y + 8.0 + empty_h * 0.5),
            radius: 4.5,
            fill: tokens.status.success.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 36.0,
                body_y + 8.0 + empty_h * 0.5 - 9.0,
                (inner_w - 48.0).max(0.0),
                20.0,
            ),
            COPY_EMPTY_MATCHES,
            12.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let max_rows_by_height = (body_h / DATA_ROW_H).floor().max(0.0) as usize;
    let row_cap = max_rows_by_height.min(BEARING_REPORT_MAX_VISIBLE_ROWS);
    let mut rows_rendered = 0usize;

    for (idx, row) in state.matches.iter().take(row_cap).enumerate() {
        let budget_limit =
            BEARING_REPORT_MAX_DRAW_COMMANDS.saturating_sub(RESERVED_FOOTER_COMMANDS);
        if cmds.len().saturating_add(MAX_COMMANDS_PER_ROW) > budget_limit {
            break;
        }
        render_match_row(
            cmds,
            row,
            tokens,
            idx,
            inner_x,
            body_y + idx as f32 * DATA_ROW_H,
            inner_w,
            &col_offsets,
            &col_widths,
        );
        rows_rendered = rows_rendered.saturating_add(1);
    }

    rows_rendered
}

#[allow(clippy::too_many_arguments)]
fn render_match_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &FaultMatchRowVm,
    tokens: &StudioThemeTokens,
    idx: usize,
    inner_x: f32,
    ry: f32,
    inner_w: f32,
    col_offsets: &[f32; 6],
    col_widths: &[f32; 6],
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

    let err_abs = row.error_pct.abs();
    let err_color = if err_abs >= 5.0 {
        tokens.status.error.to_draw2d()
    } else if err_abs >= 2.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let harmonic_str = format!("{}x", row.harmonic_order);
    let expected_str = format!("{:.1} {}", row.expected_hz, COPY_UNIT_HZ);
    let observed_str = format!("{:.1} {}", row.observed_hz, COPY_UNIT_HZ);
    let err_str = format!("{:+.2}%", row.error_pct);

    let values: [(&str, Draw2dColor); 6] = [
        (row.asset_id.as_str(), tokens.text.primary.to_draw2d()),
        (row.fault_label_zh.as_str(), tokens.text.primary.to_draw2d()),
        (harmonic_str.as_str(), tokens.text.secondary.to_draw2d()),
        (expected_str.as_str(), tokens.text.secondary.to_draw2d()),
        (observed_str.as_str(), tokens.text.primary.to_draw2d()),
        (err_str.as_str(), err_color),
    ];

    for (col_idx, &(val, color)) in values.iter().enumerate() {
        let cx = inner_x + inner_w * col_offsets[col_idx] + 6.0;
        let cw = (inner_w * col_widths[col_idx] - 8.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, ry + 5.0, cw, 16.0),
            val,
            11.0,
            color,
        ));
    }

    push_divider(
        cmds,
        inner_x,
        inner_x + inner_w,
        ry + DATA_ROW_H - 1.0,
        tokens.border.divider.to_draw2d(),
    );
}

fn render_workorder_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BearingDiagReportViewState,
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

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w * 0.60).max(120.0), 18.0),
        COPY_SECTION_WORKORDERS,
        12.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let lcd_w = (w * 0.64).max(160.0);
    let lcd_x = x + 14.0;
    let lcd_y = y + 34.0;
    let lcd_h = 46.0;
    push_card(
        cmds,
        clamped_rect(lcd_x, lcd_y, lcd_w, lcd_h),
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );

    let (summary_text, bar_ratio, bar_color, advice_text) = match state.estimated_days_to_limit {
        Some(days) if days.is_finite() => {
            let clamped_days = days.max(0.0);
            let ratio = (1.0 - (clamped_days / 90.0)).clamp(0.08, 1.0);
            let (color, advice) = if clamped_days <= 14.0 {
                (tokens.status.error.to_draw2d(), COPY_TREND_URGENT)
            } else if clamped_days <= 45.0 {
                (tokens.status.warning.to_draw2d(), COPY_TREND_WATCH)
            } else {
                (tokens.status.success.to_draw2d(), COPY_TREND_STABLE)
            };
            (
                format!("{COPY_TREND_TITLE}：距报警限值约 {clamped_days:.1} 天"),
                ratio,
                color,
                advice,
            )
        }
        _ => (
            format!("{COPY_TREND_TITLE}：{COPY_TREND_STABLE}"),
            0.08,
            tokens.status.success.to_draw2d(),
            COPY_TREND_STABLE,
        ),
    };

    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 12.0, lcd_y + 6.0, (lcd_w - 24.0).max(0.0), 16.0),
        summary_text,
        11.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 12.0, lcd_y + 22.0, (lcd_w - 24.0).max(0.0), 14.0),
        advice_text,
        10.5,
        tokens.lcd.secondary_label.to_draw2d(),
    ));

    let track_w = (lcd_w - 24.0).max(0.0);
    let track_y = lcd_y + 38.0;
    push_card(
        cmds,
        clamped_rect(lcd_x + 12.0, track_y, track_w, 4.0),
        2.0,
        tokens.surface.overlay.to_draw2d(),
        none_color(),
        0.0,
    );
    push_card(
        cmds,
        clamped_rect(lcd_x + 12.0, track_y, track_w * bar_ratio, 4.0),
        2.0,
        bar_color,
        none_color(),
        0.0,
    );

    let btn_w = (w - lcd_w - 44.0).clamp(120.0, 220.0);
    let btn_x = x + w - btn_w - 14.0;
    let btn_y = y + 38.0;
    let btn_h = 38.0;
    push_card(
        cmds,
        clamped_rect(btn_x, btn_y, btn_w, btn_h),
        6.0,
        tokens.accent.primary.to_draw2d(),
        tokens.accent.hover.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(btn_x + 12.0, btn_y + 10.0, (btn_w - 24.0).max(0.0), 18.0),
        COPY_ACTION_EXPORT_CSV,
        12.5,
        tokens.text.on_accent.to_draw2d(),
    ));
}

#[must_use]
pub fn render_bearing_diag_report_view(
    state: &BearingDiagReportViewState,
    viewport: ReportViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, ReportRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), ReportRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(128);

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

    let iso_y = top_y + TOP_BAR_H + SECTION_GAP;
    render_iso_overview(&mut cmds, state, tokens, content_x, iso_y, content_w);

    let footer_y =
        (viewport.height - OUTER_PAD - FOOTER_H).max(iso_y + ISO_SECTION_H + SECTION_GAP);
    let matches_y = iso_y + ISO_SECTION_H + SECTION_GAP;
    let matches_h = (footer_y - SECTION_GAP - matches_y).max(96.0);

    let rows_rendered = render_matches_section(
        &mut cmds, state, tokens, content_x, matches_y, content_w, matches_h,
    );

    render_workorder_footer(&mut cmds, state, tokens, content_x, footer_y, content_w);

    let total_commands = cmds.len();
    let within_budget = total_commands <= BEARING_REPORT_MAX_DRAW_COMMANDS;
    let stats = ReportRenderStats {
        total_commands,
        rows_rendered,
        within_budget,
    };
    (cmds, stats)
}
