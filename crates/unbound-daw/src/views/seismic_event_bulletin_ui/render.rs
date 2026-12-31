use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_CONFIRM, COPY_ACTION_ESCALATE, COPY_ACTION_REJECT, COPY_CHECKSUM_EMPTY,
    COPY_COL_ARRIVAL, COPY_COL_AZIMUTH, COPY_COL_EVENT_ID, COPY_COL_KIND, COPY_COL_PRESSURE,
    COPY_COL_REVIEW, COPY_EMPTY_ENTRIES, COPY_FILTER_CONFIRMED, COPY_FILTER_ESCALATED,
    COPY_FILTER_REJECTED, COPY_LABEL_ALERTS, COPY_LABEL_CHECKSUM, COPY_SECTION_LEDGER,
    COPY_SECTION_REVIEW, COPY_SELECTED_NONE, COPY_SELECTED_PREFIX, COPY_SUBTITLE,
    COPY_SUMMARY_PREFIX, COPY_TITLE, COPY_UNIT_DEG, COPY_UNIT_ENTRIES, COPY_UNIT_ITEMS,
    COPY_UNIT_PA,
};
use super::state::{
    BulletinFilter, BulletinRenderStats, BulletinRowItem, BulletinViewport,
    SEISMIC_BULLETIN_MAX_DRAW_COMMANDS, SEISMIC_BULLETIN_MAX_VISIBLE_ROWS,
    SeismicEventBulletinViewState, visible_rows,
};

const OUTER_PAD: f32 = 16.0;
const TOP_BAR_H: f32 = 54.0;
const FILTER_BAR_H: f32 = 48.0;
const FOOTER_H: f32 = 88.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_ROW_H: f32 = 28.0;
const DATA_ROW_H: f32 = 30.0;
const MAX_COMMANDS_PER_ROW: usize = 9;
const RESERVED_FOOTER_COMMANDS: usize = 20;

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

fn review_status_color(tokens: &StudioThemeTokens, review_label_zh: &str) -> Draw2dColor {
    if review_label_zh == COPY_FILTER_ESCALATED {
        tokens.status.error.to_draw2d()
    } else if review_label_zh == COPY_FILTER_CONFIRMED {
        tokens.status.success.to_draw2d()
    } else if review_label_zh == COPY_FILTER_REJECTED {
        tokens.text.secondary.to_draw2d()
    } else {
        tokens.status.warning.to_draw2d()
    }
}

fn pressure_color(tokens: &StudioThemeTokens, peak_pressure_pa: f32) -> Draw2dColor {
    if !peak_pressure_pa.is_finite() {
        tokens.text.secondary.to_draw2d()
    } else if peak_pressure_pa >= 5.0 {
        tokens.status.error.to_draw2d()
    } else if peak_pressure_pa >= 2.5 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SeismicEventBulletinViewState,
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
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 20.0, y + TOP_BAR_H * 0.5),
        radius: 5.5,
        fill: indicator_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 9.0, (w * 0.44).max(120.0), 22.0),
        COPY_TITLE,
        15.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 31.0, (w * 0.48).max(120.0), 16.0),
        COPY_SUBTITLE,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let checksum_w = (w * 0.24).clamp(180.0, 280.0);
    let checksum_x = x + w - checksum_w - 14.0;
    let badge_y = y + 12.0;
    let badge_h = 30.0;
    push_card(
        cmds,
        clamped_rect(checksum_x, badge_y, checksum_w, badge_h),
        6.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let checksum_value = if state.checksum_hex.trim().is_empty() {
        COPY_CHECKSUM_EMPTY
    } else {
        state.checksum_hex.as_str()
    };
    let checksum_label = format!("{COPY_LABEL_CHECKSUM}: {checksum_value}");
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            checksum_x + 10.0,
            badge_y + 7.0,
            (checksum_w - 20.0).max(0.0),
            16.0,
        ),
        checksum_label,
        11.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let alert_w = (w * 0.14).clamp(120.0, 170.0);
    let alert_x = checksum_x - alert_w - 10.0;
    let (alert_bg, alert_fg) = if state.alert_count > 0 {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    } else {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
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
    let alert_label = format!(
        "{COPY_LABEL_ALERTS}: {} {COPY_UNIT_ITEMS}",
        state.alert_count
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            alert_x + 10.0,
            badge_y + 7.0,
            (alert_w - 20.0).max(0.0),
            16.0,
        ),
        alert_label,
        11.5,
        alert_fg,
    ));
}

fn render_filter_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SeismicEventBulletinViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    visible_count: usize,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FILTER_BAR_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let mut pill_x = x + 14.0;
    let pill_y = y + 9.0;
    let pill_h = 30.0;
    let pill_gap = 8.0;

    for filter in BulletinFilter::ALL {
        let is_active = state.filter == filter;
        let pill_w = if filter == BulletinFilter::EscalatedOnly {
            106.0
        } else {
            88.0
        };
        let (fill, stroke, text_color) = if is_active {
            (
                tokens.accent.primary.to_draw2d(),
                tokens.accent.selection_border.to_draw2d(),
                tokens.text.on_accent.to_draw2d(),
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
            clamped_rect(pill_x, pill_y, pill_w, pill_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(pill_x + 10.0, pill_y + 7.0, pill_w - 20.0, 16.0),
            filter.label_zh(),
            11.5,
            text_color,
        ));
        pill_x += pill_w + pill_gap;
    }

    let summary_w = 210.0;
    let summary_x = (x + w - summary_w - 14.0).max(pill_x + 8.0);
    let summary_text = format!(
        "{COPY_SUMMARY_PREFIX} {visible_count} / {} {COPY_UNIT_ENTRIES}",
        state.rows.len()
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(summary_x, pill_y + 7.0, summary_w, 16.0),
        summary_text,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn render_ledger_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SeismicEventBulletinViewState,
    filtered: &[&BulletinRowItem],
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
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 18.0),
        COPY_SECTION_LEDGER,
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

    let col_offsets: [f32; 6] = [0.00, 0.12, 0.30, 0.52, 0.66, 0.82];
    let col_widths: [f32; 6] = [0.11, 0.17, 0.21, 0.13, 0.15, 0.17];
    let headers: [&str; 6] = [
        COPY_COL_EVENT_ID,
        COPY_COL_KIND,
        COPY_COL_ARRIVAL,
        COPY_COL_AZIMUTH,
        COPY_COL_PRESSURE,
        COPY_COL_REVIEW,
    ];

    for idx in 0..6 {
        let cx = inner_x + inner_w * col_offsets[idx] + 8.0;
        let cw = (inner_w * col_widths[idx] - 12.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, hdr_y + 6.0, cw, 16.0),
            headers[idx],
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = hdr_y + HEADER_ROW_H + 4.0;
    let body_h = (y + h - 10.0 - body_y).max(0.0);

    if filtered.is_empty() {
        let empty_h = body_h.clamp(56.0, 112.0);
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
            COPY_EMPTY_ENTRIES,
            12.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let max_rows_by_height = (body_h / DATA_ROW_H).floor().max(0.0) as usize;
    let row_cap = max_rows_by_height.min(SEISMIC_BULLETIN_MAX_VISIBLE_ROWS);
    let mut rows_rendered = 0usize;

    for (idx, row) in filtered.iter().take(row_cap).enumerate() {
        let budget_limit =
            SEISMIC_BULLETIN_MAX_DRAW_COMMANDS.saturating_sub(RESERVED_FOOTER_COMMANDS);
        if cmds.len().saturating_add(MAX_COMMANDS_PER_ROW) > budget_limit {
            break;
        }
        let is_selected = state.selected_event_id == Some(row.event_id);
        render_bulletin_row(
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
fn render_bulletin_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &BulletinRowItem,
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
        clamped_rect(inner_x, ry, inner_w, DATA_ROW_H - 2.0),
        4.0,
        row_bg,
        row_stroke,
        stroke_w,
    );

    let id_text = format!("#{:05}", row.event_id);
    let az_text = if row.azimuth_deg.is_finite() {
        format!("{:.1}{COPY_UNIT_DEG}", row.azimuth_deg.rem_euclid(360.0))
    } else {
        String::from("--")
    };
    let pa_text = if row.peak_pressure_pa.is_finite() {
        format!("{:.2} {COPY_UNIT_PA}", row.peak_pressure_pa.max(0.0))
    } else {
        String::from("--")
    };
    let p_color = pressure_color(tokens, row.peak_pressure_pa);
    let r_color = review_status_color(tokens, row.review_label_zh.as_str());

    let dot_x = inner_x + inner_w * col_offsets[5] + 10.0;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(dot_x, ry + (DATA_ROW_H - 2.0) * 0.5),
        radius: 3.5,
        fill: r_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let values: [(&str, Draw2dColor, f32); 6] = [
        (id_text.as_str(), tokens.text.secondary.to_draw2d(), 8.0),
        (
            row.kind_label_zh.as_str(),
            tokens.text.primary.to_draw2d(),
            8.0,
        ),
        (
            row.arrival_label.as_str(),
            tokens.text.secondary.to_draw2d(),
            8.0,
        ),
        (az_text.as_str(), tokens.text.primary.to_draw2d(), 8.0),
        (pa_text.as_str(), p_color, 8.0),
        (row.review_label_zh.as_str(), r_color, 20.0),
    ];

    for (col_idx, &(val, color, pad_left)) in values.iter().enumerate() {
        let cx = inner_x + inner_w * col_offsets[col_idx] + pad_left;
        let cw = (inner_w * col_widths[col_idx] - pad_left - 4.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, ry + 6.0, cw, 16.0),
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

fn render_review_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SeismicEventBulletinViewState,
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
        clamped_rect(x + 14.0, y + 10.0, (w * 0.56).max(120.0), 18.0),
        COPY_SECTION_REVIEW,
        12.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let lcd_w = (w * 0.54).max(180.0);
    let lcd_x = x + 14.0;
    let lcd_y = y + 32.0;
    let lcd_h = 44.0;
    push_card(
        cmds,
        clamped_rect(lcd_x, lcd_y, lcd_w, lcd_h),
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );

    let selected_line = match state.selected_event_id {
        Some(event_id) => match state.rows.iter().find(|item| item.event_id == event_id) {
            Some(row) => format!(
                "{COPY_SELECTED_PREFIX}: #{:05} {} · {:.2} {COPY_UNIT_PA} · {}",
                row.event_id, row.kind_label_zh, row.peak_pressure_pa, row.review_label_zh
            ),
            None => format!("{COPY_SELECTED_PREFIX}: #{:05}", event_id),
        },
        None => String::from(COPY_SELECTED_NONE),
    };
    let checksum_val = if state.checksum_hex.trim().is_empty() {
        COPY_CHECKSUM_EMPTY
    } else {
        state.checksum_hex.as_str()
    };
    let integrity_line = format!(
        "{COPY_LABEL_CHECKSUM}: {checksum_val}  |  {COPY_LABEL_ALERTS}: {} {COPY_UNIT_ITEMS}",
        state.alert_count
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 12.0, lcd_y + 6.0, (lcd_w - 24.0).max(0.0), 16.0),
        selected_line,
        11.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 12.0, lcd_y + 24.0, (lcd_w - 24.0).max(0.0), 14.0),
        integrity_line,
        10.5,
        tokens.lcd.secondary_label.to_draw2d(),
    ));

    let btn_gap = 10.0;
    let avail_w = (w - lcd_w - 42.0).max(240.0);
    let btn_w = ((avail_w - btn_gap * 2.0) / 3.0).clamp(80.0, 148.0);
    let btn_h = 38.0;
    let btn_y = y + 35.0;
    let total_btn_w = btn_w * 3.0 + btn_gap * 2.0;
    let start_x = x + w - total_btn_w - 14.0;

    let buttons: [(&str, Draw2dColor, Draw2dColor, Draw2dColor); 3] = [
        (
            COPY_ACTION_CONFIRM,
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.text.on_accent.to_draw2d(),
        ),
        (
            COPY_ACTION_REJECT,
            tokens.surface.overlay.to_draw2d(),
            tokens.border.strong.to_draw2d(),
            tokens.text.primary.to_draw2d(),
        ),
        (
            COPY_ACTION_ESCALATE,
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.text.on_accent.to_draw2d(),
        ),
    ];

    for (idx, &(label, fill, stroke, fg)) in buttons.iter().enumerate() {
        let bx = start_x + idx as f32 * (btn_w + btn_gap);
        push_card(
            cmds,
            clamped_rect(bx, btn_y, btn_w, btn_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(bx + 12.0, btn_y + 10.0, (btn_w - 24.0).max(0.0), 18.0),
            label,
            12.0,
            fg,
        ));
    }
}

#[must_use]
pub fn render_seismic_event_bulletin_view(
    state: &SeismicEventBulletinViewState,
    viewport: BulletinViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, BulletinRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), BulletinRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(192);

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

    let filtered = visible_rows(state);
    let filter_y = top_y + TOP_BAR_H + SECTION_GAP;
    render_filter_bar(
        &mut cmds,
        state,
        tokens,
        content_x,
        filter_y,
        content_w,
        filtered.len(),
    );

    let footer_y =
        (viewport.height - OUTER_PAD - FOOTER_H).max(filter_y + FILTER_BAR_H + SECTION_GAP);
    let ledger_y = filter_y + FILTER_BAR_H + SECTION_GAP;
    let ledger_h = (footer_y - SECTION_GAP - ledger_y).max(112.0);

    let rows_rendered = render_ledger_section(
        &mut cmds, state, &filtered, tokens, content_x, ledger_y, content_w, ledger_h,
    );

    render_review_footer(&mut cmds, state, tokens, content_x, footer_y, content_w);

    let total_commands = cmds.len();
    let within_budget = total_commands <= SEISMIC_BULLETIN_MAX_DRAW_COMMANDS;
    let stats = BulletinRenderStats {
        total_commands,
        rows_rendered,
        within_budget,
    };
    (cmds, stats)
}
