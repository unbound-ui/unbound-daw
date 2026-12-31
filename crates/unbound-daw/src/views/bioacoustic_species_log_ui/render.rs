use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_CONFIRM, COPY_ACTION_REJECT, COPY_ACTION_UNCERTAIN, COPY_ALERT_ACTIVE_PREFIX,
    COPY_ALERT_CLEAR, COPY_CHECKSUM_OK, COPY_COL_FREQ, COPY_COL_ID, COPY_COL_SNR, COPY_COL_SPECIES,
    COPY_COL_STATE, COPY_COL_TIME, COPY_DETAIL_PEAK_FREQ, COPY_DETAIL_RECORD_ID, COPY_DETAIL_SNR,
    COPY_DETAIL_SPECIES, COPY_DETAIL_STATE, COPY_DETAIL_TIMESTAMP, COPY_EMPTY_CHECKSUM,
    COPY_EMPTY_RECORDS, COPY_FILTER_CONFIRMED, COPY_FILTER_PENDING, COPY_FILTER_REJECTED,
    COPY_LABEL_ALERTS, COPY_LABEL_CHECKSUM, COPY_NO_SELECTION, COPY_SECTION_INSPECTOR,
    COPY_SECTION_SUMMARY, COPY_SECTION_TABLE, COPY_STATE_UNCERTAIN, COPY_SUBTITLE, COPY_TITLE,
    COPY_UNIT_DB, COPY_UNIT_HZ, COPY_UNIT_ITEMS,
};
use super::state::{
    BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS, BIOACOUSTIC_SPECIES_LOG_MAX_VISIBLE_ROWS,
    BioacousticSpeciesLogViewState, SpeciesLogFilter, SpeciesLogRenderStats, SpeciesLogRowItem,
    SpeciesLogViewport,
};

const OUTER_PAD: f32 = 16.0;
const TOP_BAR_H: f32 = 58.0;
const FILTER_BAR_H: f32 = 44.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_ROW_H: f32 = 30.0;
const DATA_ROW_H: f32 = 32.0;
const INSPECTOR_RATIO: f32 = 0.30;
const INSPECTOR_MIN_W: f32 = 280.0;
const INSPECTOR_MAX_W: f32 = 370.0;
const MAX_COMMANDS_PER_ROW: usize = 10;
const RESERVED_INSPECTOR_COMMANDS: usize = 56;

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

fn state_colors(state_label: &str, tokens: &StudioThemeTokens) -> (Draw2dColor, Draw2dColor) {
    if state_label == COPY_FILTER_CONFIRMED {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    } else if state_label == COPY_FILTER_REJECTED {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        )
    } else if state_label == COPY_STATE_UNCERTAIN || state_label == COPY_FILTER_PENDING {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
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
    state: &BioacousticSpeciesLogViewState,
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

    let indicator_color = if state.alert_count > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 20.0, y + 23.0),
        radius: 5.5,
        fill: indicator_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 34.0, y + 11.0, (w * 0.45).max(160.0), 22.0),
        COPY_TITLE,
        16.0,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 34.0, y + 34.0, (w * 0.50).max(160.0), 16.0),
        COPY_SUBTITLE,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let checksum_w = (w * 0.20).clamp(160.0, 230.0);
    let alert_w = (w * 0.14).clamp(120.0, 168.0);
    let checksum_x = x + w - checksum_w - 12.0;
    let alert_x = checksum_x - alert_w - 10.0;
    let badge_y = y + 13.0;
    let badge_h = 32.0;

    let (alert_fg, alert_bg) = if state.alert_count > 0 {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    };
    push_card(
        cmds,
        clamped_rect(alert_x, badge_y, alert_w, badge_h),
        6.0,
        alert_bg,
        alert_fg,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            alert_x + 10.0,
            badge_y + 8.0,
            (alert_w - 20.0).max(0.0),
            16.0,
        ),
        format!(
            "{COPY_LABEL_ALERTS}：{} {COPY_UNIT_ITEMS}",
            state.alert_count
        ),
        11.5,
        alert_fg,
    ));

    push_card(
        cmds,
        clamped_rect(checksum_x, badge_y, checksum_w, badge_h),
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );
    let checksum_label = if state.checksum_hex.trim().is_empty() {
        COPY_EMPTY_CHECKSUM
    } else {
        state.checksum_hex.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            checksum_x + 10.0,
            badge_y + 8.0,
            (checksum_w - 20.0).max(0.0),
            16.0,
        ),
        format!("{COPY_LABEL_CHECKSUM}：{checksum_label}"),
        11.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
}

fn render_filter_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSpeciesLogViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FILTER_BAR_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let pill_w = 132.0;
    let pill_h = 28.0;
    let pill_gap = 8.0;
    let pill_y = y + 8.0;

    for (idx, filter) in SpeciesLogFilter::ALL.iter().copied().enumerate() {
        let px = x + 12.0 + idx as f32 * (pill_w + pill_gap);
        let active = state.filter == filter;
        let count = state.count_by_filter(filter);
        let (fill, stroke, text_color) = if active {
            (
                tokens.accent.soft.to_draw2d(),
                tokens.accent.selection_border.to_draw2d(),
                tokens.text.primary.to_draw2d(),
            )
        } else {
            (
                tokens.surface.overlay.to_draw2d(),
                tokens.border.subtle.to_draw2d(),
                tokens.text.secondary.to_draw2d(),
            )
        };
        push_card(
            cmds,
            clamped_rect(px, pill_y, pill_w, pill_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(px + 10.0, pill_y + 6.0, pill_w - 20.0, 16.0),
            format!("{} ({count})", filter.label_zh()),
            11.5,
            text_color,
        ));
    }

    let total = state.rows.len();
    let visible = state.count_by_filter(state.filter);
    let summary_text = format!("筛选结果：{visible} / {total} {COPY_UNIT_ITEMS}");
    let sum_w = 190.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + w - sum_w - 14.0, y + 14.0, sum_w, 16.0),
        summary_text,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

#[allow(clippy::too_many_arguments)]
fn render_table_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSpeciesLogViewState,
    filtered: &[&SpeciesLogRowItem],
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
        clamped_rect(x + 14.0, y + 12.0, (w - 28.0).max(0.0), 18.0),
        COPY_SECTION_TABLE,
        12.5,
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

    let col_offsets: [f32; 6] = [0.00, 0.12, 0.40, 0.58, 0.72, 0.85];
    let col_widths: [f32; 6] = [0.11, 0.27, 0.17, 0.13, 0.12, 0.14];
    let headers: [&str; 6] = [
        COPY_COL_ID,
        COPY_COL_SPECIES,
        COPY_COL_TIME,
        COPY_COL_FREQ,
        COPY_COL_SNR,
        COPY_COL_STATE,
    ];

    for idx in 0..6 {
        let cx = inner_x + inner_w * col_offsets[idx] + 6.0;
        let cw = (inner_w * col_widths[idx] - 8.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, hdr_y + 7.0, cw, 16.0),
            headers[idx],
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = hdr_y + HEADER_ROW_H + 6.0;
    let body_h = (y + h - 12.0 - body_y).max(0.0);

    if filtered.is_empty() {
        let empty_h = body_h.clamp(68.0, 120.0);
        push_card(
            cmds,
            clamped_rect(inner_x, body_y + 12.0, inner_w, empty_h),
            6.0,
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(inner_x + 26.0, body_y + 12.0 + empty_h * 0.5),
            radius: 5.0,
            fill: tokens.text.secondary.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 42.0,
                body_y + 12.0 + empty_h * 0.5 - 9.0,
                (inner_w - 56.0).max(0.0),
                20.0,
            ),
            COPY_EMPTY_RECORDS,
            12.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let max_rows_by_height = (body_h / DATA_ROW_H).floor().max(0.0) as usize;
    let row_cap = max_rows_by_height.min(BIOACOUSTIC_SPECIES_LOG_MAX_VISIBLE_ROWS);
    let mut rows_rendered = 0usize;

    for (idx, row) in filtered.iter().take(row_cap).enumerate() {
        let budget_limit =
            BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS.saturating_sub(RESERVED_INSPECTOR_COMMANDS);
        if cmds.len().saturating_add(MAX_COMMANDS_PER_ROW) > budget_limit {
            break;
        }
        let is_selected = state.selected_record_id == Some(row.record_id);
        render_log_row(
            cmds,
            row,
            tokens,
            idx,
            is_selected,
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
fn render_log_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &SpeciesLogRowItem,
    tokens: &StudioThemeTokens,
    idx: usize,
    is_selected: bool,
    inner_x: f32,
    ry: f32,
    inner_w: f32,
    col_offsets: &[f32; 6],
    col_widths: &[f32; 6],
) {
    let (row_bg, row_stroke, stroke_w) = if is_selected {
        (
            tokens.accent.soft.to_draw2d(),
            tokens.accent.selection_border.to_draw2d(),
            1.0,
        )
    } else if idx % 2 == 0 {
        (tokens.surface.panel.to_draw2d(), none_color(), 0.0)
    } else {
        (tokens.surface.overlay.to_draw2d(), none_color(), 0.0)
    };

    push_card(
        cmds,
        clamped_rect(inner_x, ry, inner_w, DATA_ROW_H - 3.0),
        4.0,
        row_bg,
        row_stroke,
        stroke_w,
    );

    let (state_fg, _) = state_colors(&row.state_label_zh, tokens);
    let snr_color = if row.snr_db >= 15.0 {
        tokens.status.success.to_draw2d()
    } else if row.snr_db >= 8.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };

    let id_str = format!("#{:04}", row.record_id);
    let freq_str = format!("{:.0} {COPY_UNIT_HZ}", row.peak_freq_hz);
    let snr_str = format!("{:+.1} {COPY_UNIT_DB}", row.snr_db);

    let values: [(&str, Draw2dColor); 6] = [
        (id_str.as_str(), tokens.text.secondary.to_draw2d()),
        (
            row.species_name_zh.as_str(),
            tokens.text.primary.to_draw2d(),
        ),
        (
            row.timestamp_label.as_str(),
            tokens.text.secondary.to_draw2d(),
        ),
        (freq_str.as_str(), tokens.text.primary.to_draw2d()),
        (snr_str.as_str(), snr_color),
        (row.state_label_zh.as_str(), state_fg),
    ];

    for (col_idx, &(val, color)) in values.iter().enumerate() {
        let cx = inner_x + inner_w * col_offsets[col_idx] + 6.0;
        let cw = (inner_w * col_widths[col_idx] - 8.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, ry + 6.5, cw, 16.0),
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

#[allow(clippy::too_many_arguments)]
fn render_inspector_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSpeciesLogViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let summary_h = 132.0;
    let detail_h = (h - summary_h - SECTION_GAP).max(200.0);

    push_card(
        cmds,
        clamped_rect(x, y, w, detail_h),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 12.0, (w - 28.0).max(0.0), 18.0),
        COPY_SECTION_INSPECTOR,
        12.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);

    if let Some(selected) = state.selected_row() {
        let (state_fg, state_bg) = state_colors(&selected.state_label_zh, tokens);
        push_card(
            cmds,
            clamped_rect(inner_x, y + 38.0, inner_w, 52.0),
            6.0,
            state_bg,
            state_fg,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x + 12.0, y + 46.0, (inner_w - 24.0).max(0.0), 18.0),
            selected.species_name_zh.as_str(),
            14.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x + 12.0, y + 68.0, (inner_w - 24.0).max(0.0), 16.0),
            format!("{COPY_DETAIL_STATE}：{}", selected.state_label_zh),
            11.0,
            state_fg,
        ));

        let rows: [(&str, String); 4] = [
            (COPY_DETAIL_RECORD_ID, format!("#{:04}", selected.record_id)),
            (COPY_DETAIL_TIMESTAMP, selected.timestamp_label.clone()),
            (
                COPY_DETAIL_PEAK_FREQ,
                format!("{:.1} {COPY_UNIT_HZ}", selected.peak_freq_hz),
            ),
            (
                COPY_DETAIL_SNR,
                format!("{:+.1} {COPY_UNIT_DB}", selected.snr_db),
            ),
        ];

        let mut ry = y + 104.0;
        for (label, value) in &rows {
            cmds.push(Draw2dCommand::text(
                clamped_rect(inner_x + 4.0, ry, inner_w * 0.44, 16.0),
                *label,
                11.0,
                tokens.text.secondary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(inner_x + inner_w * 0.46, ry, inner_w * 0.52, 16.0),
                value.as_str(),
                11.5,
                tokens.text.primary.to_draw2d(),
            ));
            push_divider(
                cmds,
                inner_x,
                inner_x + inner_w,
                ry + 22.0,
                tokens.border.divider.to_draw2d(),
            );
            ry += 28.0;
        }
    } else {
        push_card(
            cmds,
            clamped_rect(inner_x, y + 40.0, inner_w, 120.0),
            6.0,
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x + 12.0, y + 88.0, (inner_w - 24.0).max(0.0), 20.0),
            COPY_NO_SELECTION,
            11.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let _ = COPY_DETAIL_SPECIES;

    let btn_h = 34.0;
    let btn_gap = 8.0;
    let btn_start_y = (y + detail_h - 14.0 - (btn_h * 3.0 + btn_gap * 2.0)).max(y + 230.0);
    let buttons: [(&str, Draw2dColor, Draw2dColor, Draw2dColor); 3] = [
        (
            COPY_ACTION_CONFIRM,
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.text.on_accent.to_draw2d(),
        ),
        (
            COPY_ACTION_REJECT,
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
        ),
        (
            COPY_ACTION_UNCERTAIN,
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
    ];

    for (idx, &(label, fill, stroke, fg)) in buttons.iter().enumerate() {
        let by = btn_start_y + idx as f32 * (btn_h + btn_gap);
        if by + btn_h > y + detail_h - 6.0 {
            break;
        }
        push_card(
            cmds,
            clamped_rect(inner_x, by, inner_w, btn_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x + 14.0, by + 9.0, (inner_w - 28.0).max(0.0), 16.0),
            label,
            12.0,
            fg,
        ));
    }

    let sy = y + detail_h + SECTION_GAP;
    let actual_summary_h = (y + h - sy).max(0.0);
    if actual_summary_h >= 60.0 {
        push_card(
            cmds,
            clamped_rect(x, sy, w, actual_summary_h),
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x, sy + 10.0, inner_w, 16.0),
            COPY_SECTION_SUMMARY,
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));

        let lcd_y = sy + 32.0;
        let lcd_h = (actual_summary_h - 46.0).clamp(48.0, 86.0);
        push_card(
            cmds,
            clamped_rect(inner_x, lcd_y, inner_w, lcd_h),
            6.0,
            tokens.lcd.background.to_draw2d(),
            tokens.lcd.border.to_draw2d(),
            1.0,
        );
        let checksum_text = if state.checksum_hex.trim().is_empty() {
            COPY_EMPTY_CHECKSUM
        } else {
            state.checksum_hex.as_str()
        };
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 10.0,
                lcd_y + 10.0,
                (inner_w - 20.0).max(0.0),
                16.0,
            ),
            format!("{COPY_LABEL_CHECKSUM}：{checksum_text}"),
            11.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
        let alert_line = if state.alert_count > 0 {
            format!(
                "{COPY_ALERT_ACTIVE_PREFIX}：{} {COPY_UNIT_ITEMS}",
                state.alert_count
            )
        } else {
            String::from(COPY_ALERT_CLEAR)
        };
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 10.0,
                lcd_y + 30.0,
                (inner_w - 20.0).max(0.0),
                16.0,
            ),
            alert_line,
            11.0,
            if state.alert_count > 0 {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.status.success.to_draw2d()
            },
        ));
        if lcd_h >= 72.0 {
            cmds.push(Draw2dCommand::text(
                clamped_rect(
                    inner_x + 10.0,
                    lcd_y + 50.0,
                    (inner_w - 20.0).max(0.0),
                    14.0,
                ),
                COPY_CHECKSUM_OK,
                10.5,
                tokens.lcd.secondary_label.to_draw2d(),
            ));
        }
    }
}

#[must_use]
pub fn render_bioacoustic_species_log_view(
    state: &BioacousticSpeciesLogViewState,
    viewport: SpeciesLogViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, SpeciesLogRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), SpeciesLogRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(160);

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

    let filter_y = top_y + TOP_BAR_H + SECTION_GAP;
    render_filter_bar(&mut cmds, state, tokens, content_x, filter_y, content_w);

    let body_y = filter_y + FILTER_BAR_H + SECTION_GAP;
    let body_h = (viewport.height - OUTER_PAD - body_y).max(200.0);

    let inspector_w = (content_w * INSPECTOR_RATIO).clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W);
    let table_w = (content_w - inspector_w - SECTION_GAP).max(320.0);
    let inspector_x = content_x + table_w + SECTION_GAP;

    let filtered = state.filtered_rows();
    let rows_rendered = render_table_section(
        &mut cmds, state, &filtered, tokens, content_x, body_y, table_w, body_h,
    );

    render_inspector_panel(
        &mut cmds,
        state,
        tokens,
        inspector_x,
        body_y,
        inspector_w,
        body_h,
    );

    let total_commands = cmds.len();
    let within_budget = total_commands <= BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS;
    let stats = SpeciesLogRenderStats {
        total_commands,
        rows_rendered,
        filtered_count: filtered.len(),
        within_budget,
    };
    (cmds, stats)
}
