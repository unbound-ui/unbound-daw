use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACK_NO, COPY_ACK_YES, COPY_CHECKSUM_ERR, COPY_CHECKSUM_OK, COPY_COL_ACK,
    COPY_COL_CATEGORY, COPY_COL_FLUX, COPY_COL_LEVEL, COPY_COL_TIME, COPY_DEFAULT_SHELF,
    COPY_EMPTY_LEDGER, COPY_LEVEL_ACCEL, COPY_LEVEL_ADVISORY, COPY_LEVEL_IMMINENT,
    COPY_LEVEL_NORMAL, COPY_SECTION_FOOTER, COPY_SECTION_TABLE, COPY_SUBTITLE,
    COPY_SUMMARY_MEAN_FLUX, COPY_SUMMARY_RUNOFF, COPY_SUMMARY_TOTAL, COPY_SUMMARY_UNACK,
    COPY_TITLE, COPY_UNIT_ENTRY,
};
use super::state::{
    IceShelfLedgerRenderStats, IceShelfLedgerViewModel, MAX_DRAW2D_COMMANDS_W5,
    MAX_VISIBLE_LEDGER_ROWS,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const TOP_BAR_H: f32 = 58.0;
const SUMMARY_H: f32 = 92.0;
const FOOTER_H: f32 = 56.0;
const HEADER_ROW_H: f32 = 30.0;
const DATA_ROW_H: f32 = 30.0;
const MAX_COMMANDS_PER_ROW: usize = 12;
const RESERVED_FOOTER_COMMANDS: usize = 12;

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn finite_non_negative(value: f64) -> f64 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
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

fn push_divider(cmds: &mut Vec<Draw2dCommand>, x0: f32, x1: f32, y: f32, color: Draw2dColor) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y),
        end: Vec2::new(x1, y),
        color,
        width: 1.0,
        opacity: 1.0,
    });
}

fn level_colors(level_text: &str, tokens: &StudioThemeTokens) -> (Draw2dColor, Draw2dColor) {
    if level_text.contains(COPY_LEVEL_IMMINENT) {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        )
    } else if level_text.contains(COPY_LEVEL_ADVISORY) {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        )
    } else if level_text.contains(COPY_LEVEL_ACCEL) {
        (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        )
    } else if level_text.contains(COPY_LEVEL_NORMAL) {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    } else {
        (
            tokens.text.secondary.to_draw2d(),
            tokens.surface.overlay.to_draw2d(),
        )
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    model: &IceShelfLedgerViewModel,
    tokens: &StudioThemeTokens,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, TOP_BAR_H),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let dot_color = if model.checksum_valid {
        tokens.status.success.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 20.0, y + 22.0),
        radius: 5.5,
        fill: dot_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let title_w = (w * 0.56).max(160.0);
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 9.0, title_w, 22.0),
        COPY_TITLE,
        15.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 32.0, title_w, 18.0),
        COPY_SUBTITLE,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_w = 104.0;
    let badge_h = 26.0;
    let badge_x = x + w - badge_w - 14.0;
    let badge_y = y + (TOP_BAR_H - badge_h) * 0.5;
    let (badge_fg, badge_bg) = if model.checksum_valid {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    } else {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        )
    };
    push_card(
        cmds,
        clamped_rect(badge_x, badge_y, badge_w, badge_h),
        6.0,
        badge_bg,
        badge_fg,
        1.0,
    );
    let badge_text = if model.checksum_valid {
        COPY_CHECKSUM_OK
    } else {
        COPY_CHECKSUM_ERR
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 12.0, badge_y + 5.0, badge_w - 24.0, 18.0),
        badge_text,
        11.5,
        badge_fg,
    ));

    let shelf_label = if model.shelf_name_zh.trim().is_empty() {
        COPY_DEFAULT_SHELF
    } else {
        model.shelf_name_zh.trim()
    };
    let shelf_w = (w * 0.22).clamp(110.0, 220.0);
    let shelf_x = (badge_x - shelf_w - 10.0).max(x + 36.0);
    push_card(
        cmds,
        clamped_rect(shelf_x, badge_y, shelf_w, badge_h),
        6.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(shelf_x + 10.0, badge_y + 5.0, shelf_w - 20.0, 18.0),
        shelf_label,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn render_summary_cards(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    model: &IceShelfLedgerViewModel,
    tokens: &StudioThemeTokens,
) {
    let gap = 10.0;
    let card_w = ((w - gap * 3.0) * 0.25).max(80.0);
    let runoff = finite_non_negative(model.cumulative_freshwater_m3);
    let mean_flux = finite_non_negative(model.mean_melt_flux_kg_m2_s);

    let unack_accent = if model.unacknowledged_warnings > 0 {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let kpis = [
        (
            COPY_SUMMARY_TOTAL,
            format!("{} {COPY_UNIT_ENTRY}", model.total_entries),
            tokens.accent.primary.to_draw2d(),
        ),
        (
            COPY_SUMMARY_UNACK,
            format!("{} {COPY_UNIT_ENTRY}", model.unacknowledged_warnings),
            unack_accent,
        ),
        (
            COPY_SUMMARY_RUNOFF,
            format!("{runoff:.2}"),
            tokens.lcd.primary_digits.to_draw2d(),
        ),
        (
            COPY_SUMMARY_MEAN_FLUX,
            format!("{mean_flux:.4}"),
            tokens.lcd.primary_digits.to_draw2d(),
        ),
    ];

    for (idx, (label, value, value_color)) in kpis.iter().enumerate() {
        let cx = x + idx as f32 * (card_w + gap);
        push_card(
            cmds,
            clamped_rect(cx, y, card_w, SUMMARY_H),
            8.0,
            tokens.lcd.background.to_draw2d(),
            tokens.lcd.border.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx + 12.0, y + 1.5),
            end: Vec2::new(cx + card_w - 12.0, y + 1.5),
            color: *value_color,
            width: 2.0,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, y + 14.0, card_w - 24.0, 18.0),
            *label,
            11.0,
            tokens.lcd.secondary_label.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, y + 40.0, card_w - 24.0, 32.0),
            value.as_str(),
            19.0,
            *value_color,
        ));
    }
}

fn render_table(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    model: &IceShelfLedgerViewModel,
    tokens: &StudioThemeTokens,
) -> usize {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 9.0, (w * 0.5).max(140.0), 20.0),
        COPY_SECTION_TABLE,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let inner_x = x + 12.0;
    let inner_w = (w - 24.0).max(200.0);
    let col_time_w = inner_w * 0.16;
    let col_cat_w = inner_w * 0.24;
    let col_level_w = inner_w * 0.22;
    let col_flux_w = inner_w * 0.22;
    let col_ack_w = (inner_w - col_time_w - col_cat_w - col_level_w - col_flux_w).max(64.0);

    let col_time_x = inner_x;
    let col_cat_x = col_time_x + col_time_w;
    let col_level_x = col_cat_x + col_cat_w;
    let col_flux_x = col_level_x + col_level_w;
    let col_ack_x = col_flux_x + col_flux_w;

    let header_y = y + 34.0;
    push_card(
        cmds,
        clamped_rect(inner_x, header_y, inner_w, HEADER_ROW_H),
        5.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.divider.to_draw2d(),
        1.0,
    );

    let hdr_fg = tokens.text.secondary.to_draw2d();
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_time_x + 8.0, header_y + 7.0, col_time_w - 10.0, 18.0),
        COPY_COL_TIME,
        11.0,
        hdr_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_cat_x + 6.0, header_y + 7.0, col_cat_w - 10.0, 18.0),
        COPY_COL_CATEGORY,
        11.0,
        hdr_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_level_x + 6.0, header_y + 7.0, col_level_w - 10.0, 18.0),
        COPY_COL_LEVEL,
        11.0,
        hdr_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_flux_x + 6.0, header_y + 7.0, col_flux_w - 10.0, 18.0),
        COPY_COL_FLUX,
        11.0,
        hdr_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_ack_x + 6.0, header_y + 7.0, col_ack_w - 10.0, 18.0),
        COPY_COL_ACK,
        11.0,
        hdr_fg,
    ));

    let body_y = header_y + HEADER_ROW_H + 4.0;
    let body_h = (y + h - 10.0 - body_y).max(0.0);

    if model.visible_rows.is_empty() {
        let empty_h = body_h.clamp(48.0, 110.0);
        push_card(
            cmds,
            clamped_rect(inner_x, body_y + 6.0, inner_w, empty_h),
            6.0,
            tokens.surface.overlay.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(inner_x + 24.0, body_y + 6.0 + empty_h * 0.5),
            radius: 5.0,
            fill: tokens.text.secondary.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.7,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 40.0,
                body_y + empty_h * 0.5 - 3.0,
                inner_w - 56.0,
                22.0,
            ),
            COPY_EMPTY_LEDGER,
            12.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let max_rows_by_height = (body_h / DATA_ROW_H).floor().max(0.0) as usize;
    let max_rows_by_budget = MAX_DRAW2D_COMMANDS_W5
        .saturating_sub(cmds.len())
        .saturating_sub(RESERVED_FOOTER_COMMANDS)
        / MAX_COMMANDS_PER_ROW;
    let row_cap = model
        .visible_rows
        .len()
        .min(MAX_VISIBLE_LEDGER_ROWS)
        .min(max_rows_by_height)
        .min(max_rows_by_budget);

    let mut rendered = 0usize;
    for (idx, (time_s, category_zh, level_zh, flux_text, acknowledged)) in
        model.visible_rows.iter().take(row_cap).enumerate()
    {
        let ry = body_y + idx as f32 * DATA_ROW_H;
        let row_fill = if idx % 2 == 0 {
            tokens.surface.card.to_draw2d()
        } else {
            tokens.surface.overlay.to_draw2d()
        };
        push_card(
            cmds,
            clamped_rect(inner_x, ry, inner_w, DATA_ROW_H - 2.0),
            4.0,
            row_fill,
            none_color(),
            0.0,
        );

        let (lvl_fg, lvl_bg) = level_colors(level_zh, tokens);
        push_card(
            cmds,
            clamped_rect(
                col_level_x + 4.0,
                ry + 4.0,
                (col_level_w - 14.0).max(40.0),
                20.0,
            ),
            4.0,
            lvl_bg,
            lvl_fg,
            1.0,
        );

        let (ack_fg, ack_bg, ack_text) = if *acknowledged {
            (
                tokens.status.success.to_draw2d(),
                tokens.status.success_soft.to_draw2d(),
                COPY_ACK_YES,
            )
        } else {
            (
                tokens.status.warning.to_draw2d(),
                tokens.status.warning_soft.to_draw2d(),
                COPY_ACK_NO,
            )
        };
        push_card(
            cmds,
            clamped_rect(
                col_ack_x + 4.0,
                ry + 4.0,
                (col_ack_w - 14.0).max(40.0),
                20.0,
            ),
            4.0,
            ack_bg,
            ack_fg,
            1.0,
        );

        cmds.push(Draw2dCommand::text(
            clamped_rect(col_time_x + 8.0, ry + 7.0, col_time_w - 10.0, 18.0),
            time_s.as_str(),
            11.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_cat_x + 6.0, ry + 7.0, col_cat_w - 10.0, 18.0),
            category_zh.as_str(),
            11.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_level_x + 10.0, ry + 7.0, col_level_w - 22.0, 18.0),
            level_zh.as_str(),
            10.5,
            lvl_fg,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_flux_x + 6.0, ry + 7.0, col_flux_w - 10.0, 18.0),
            flux_text.as_str(),
            11.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_ack_x + 10.0, ry + 7.0, col_ack_w - 22.0, 18.0),
            ack_text,
            10.5,
            ack_fg,
        ));

        push_divider(
            cmds,
            inner_x + 4.0,
            inner_x + inner_w - 4.0,
            ry + DATA_ROW_H - 1.5,
            tokens.border.divider.to_draw2d(),
        );
        rendered = rendered.saturating_add(1);
    }

    rendered
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    model: &IceShelfLedgerViewModel,
    rendered_rows: usize,
    tokens: &StudioThemeTokens,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FOOTER_H),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w * 0.45).max(160.0), 18.0),
        COPY_SECTION_FOOTER,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));
    let status_text = if model.checksum_valid {
        COPY_CHECKSUM_OK
    } else {
        COPY_CHECKSUM_ERR
    };
    let summary = format!(
        "{COPY_SUMMARY_TOTAL}：{} {COPY_UNIT_ENTRY} · 可见：{rendered_rows} {COPY_UNIT_ENTRY} · {COPY_SUMMARY_UNACK}：{} {COPY_UNIT_ENTRY} · {status_text}",
        model.total_entries, model.unacknowledged_warnings
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 30.0, (w - 28.0).max(160.0), 18.0),
        summary.as_str(),
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

#[must_use]
pub fn render_ice_shelf_ledger_draw2d_with_stats(
    model: &IceShelfLedgerViewModel,
    width_px: f32,
    height_px: f32,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, IceShelfLedgerRenderStats) {
    if !width_px.is_finite() || !height_px.is_finite() || width_px <= 0.0 || height_px <= 0.0 {
        return (Vec::new(), IceShelfLedgerRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(192);

    push_card(
        &mut cmds,
        clamped_rect(0.0, 0.0, width_px, height_px),
        10.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let inner_x = OUTER_PAD;
    let inner_w = (width_px - OUTER_PAD * 2.0).max(200.0);
    let mut cursor_y = OUTER_PAD;

    render_top_bar(&mut cmds, inner_x, cursor_y, inner_w, model, &tokens);
    cursor_y += TOP_BAR_H + SECTION_GAP;

    render_summary_cards(&mut cmds, inner_x, cursor_y, inner_w, model, &tokens);
    cursor_y += SUMMARY_H + SECTION_GAP;

    let table_h = (height_px - cursor_y - FOOTER_H - SECTION_GAP - OUTER_PAD).max(120.0);
    let rows_rendered = render_table(
        &mut cmds, inner_x, cursor_y, inner_w, table_h, model, &tokens,
    );
    cursor_y += table_h + SECTION_GAP;

    if cmds.len().saturating_add(4) <= MAX_DRAW2D_COMMANDS_W5 {
        render_footer(
            &mut cmds,
            inner_x,
            cursor_y,
            inner_w,
            model,
            rows_rendered,
            &tokens,
        );
    }

    let stats = IceShelfLedgerRenderStats {
        total_commands: cmds.len(),
        rows_rendered,
        within_budget: cmds.len() <= MAX_DRAW2D_COMMANDS_W5,
    };
    (cmds, stats)
}

#[must_use]
pub fn render_ice_shelf_ledger_draw2d_themed(
    model: &IceShelfLedgerViewModel,
    width_px: f32,
    height_px: f32,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    render_ice_shelf_ledger_draw2d_with_stats(model, width_px, height_px, theme_id).0
}

#[must_use]
pub fn render_ice_shelf_ledger_draw2d(
    model: &IceShelfLedgerViewModel,
    width_px: f32,
    height_px: f32,
) -> Vec<Draw2dCommand> {
    render_ice_shelf_ledger_draw2d_themed(model, width_px, height_px, DawThemeId::Dark)
}
