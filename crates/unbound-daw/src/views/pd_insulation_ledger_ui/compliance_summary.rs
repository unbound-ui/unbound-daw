use unbound_ui::math::Rect;
use unbound_ui::widgets::{AlignX, Draw2dCommand};

use crate::views::pd_insulation_ledger_ui::copy::{
    COPY_BTN_ACKNOWLEDGE, COPY_FILTER_ABNORMAL, COPY_FILTER_ALL, COPY_FILTER_ATTENTION,
    COPY_FILTER_CRITICAL, COPY_KPI_ABNORMAL, COPY_KPI_ATTENTION, COPY_KPI_CRITICAL, COPY_KPI_TOTAL,
    COPY_RANGE_PREFIX, COPY_RANGE_TOTAL, COPY_UNIT_DEVICE,
};
use crate::views::pd_insulation_ledger_ui::state::{
    LedgerSeverityFilter, PdLedgerViewState, visible_rows,
};
use crate::views::pd_insulation_ledger_ui::{LedgerThemeStyle, push_text};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ComplianceSummaryRects {
    pub(crate) kpi_area: Rect,
    pub(crate) toolbar_area: Rect,
}

pub(crate) fn draw_compliance_summary(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PdLedgerViewState,
    style: &LedgerThemeStyle,
    rects: &ComplianceSummaryRects,
) {
    let gap = 12.0;
    let card_w = (rects.kpi_area.size.x - gap * 3.0) / 4.0;
    let total_denom = state.total_monitored_count.max(1) as f32;

    let items = [
        (
            COPY_KPI_TOTAL,
            state.total_monitored_count,
            1.0_f32,
            style.success,
            style.success_soft,
        ),
        (
            COPY_KPI_ATTENTION,
            state.attention_count,
            (state.attention_count as f32 / total_denom).clamp(0.0, 1.0),
            style.primary,
            style.primary_soft,
        ),
        (
            COPY_KPI_ABNORMAL,
            state.abnormal_count,
            (state.abnormal_count as f32 / total_denom).clamp(0.0, 1.0),
            style.warning,
            style.warning_soft,
        ),
        (
            COPY_KPI_CRITICAL,
            state.critical_count,
            (state.critical_count as f32 / total_denom).clamp(0.0, 1.0),
            style.error,
            style.selection,
        ),
    ];

    for (idx, (label, count, ratio, bar_color, badge_bg)) in items.into_iter().enumerate() {
        let x = rects.kpi_area.origin.x + (idx as f32) * (card_w + gap);
        let card = Rect::new(x, rects.kpi_area.origin.y, card_w, rects.kpi_area.size.y);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [8.0; 4],
            fill: style.panel_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });

        let accent_strip = Rect::new(card.origin.x + 12.0, card.origin.y + 12.0, 4.0, 16.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: accent_strip,
            radii: [2.0; 4],
            fill: bar_color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        push_text(
            cmds,
            Rect::new(
                card.origin.x + 22.0,
                card.origin.y + 10.0,
                (card.size.x - 86.0).max(40.0),
                20.0,
            ),
            String::from(label),
            12.0,
            style.text_secondary,
            500,
            AlignX::Left,
        );

        let pct = (ratio * 100.0).round() as u32;
        let pct_pill = Rect::new(
            card.origin.x + card.size.x - 60.0,
            card.origin.y + 10.0,
            48.0,
            20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pct_pill,
            radii: [4.0; 4],
            fill: badge_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        push_text(
            cmds,
            pct_pill,
            format!("{pct}%"),
            11.0,
            style.text_primary,
            600,
            AlignX::Center,
        );

        push_text(
            cmds,
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 34.0,
                (card.size.x - 28.0).max(40.0),
                34.0,
            ),
            format!("{count} {COPY_UNIT_DEVICE}"),
            24.0,
            style.text_primary,
            700,
            AlignX::Left,
        );

        let track = Rect::new(
            card.origin.x + 14.0,
            card.origin.y + card.size.y - 14.0,
            (card.size.x - 28.0).max(40.0),
            5.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [2.5; 4],
            fill: style.card_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let fill_w = (track.size.x * ratio).max(if count > 0 { 6.0 } else { 0.0 });
        if fill_w > 0.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    track.origin.x,
                    track.origin.y,
                    fill_w.min(track.size.x),
                    track.size.y,
                ),
                radii: [2.5; 4],
                fill: bar_color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let tb = rects.toolbar_area;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tb,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let filters = [
        (LedgerSeverityFilter::All, COPY_FILTER_ALL, 88.0),
        (
            LedgerSeverityFilter::AttentionAndAbove,
            COPY_FILTER_ATTENTION,
            100.0,
        ),
        (
            LedgerSeverityFilter::AbnormalAndAbove,
            COPY_FILTER_ABNORMAL,
            100.0,
        ),
        (
            LedgerSeverityFilter::CriticalOnly,
            COPY_FILTER_CRITICAL,
            80.0,
        ),
    ];

    let mut fx = tb.origin.x + 12.0;
    for (filter, label, pill_w) in filters {
        let active = state.active_filter == filter;
        let rect = Rect::new(fx, tb.origin.y + 10.0, pill_w, 32.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: if active { style.primary } else { style.card_bg },
            stroke: if active {
                style.border_strong
            } else {
                style.border_subtle
            },
            stroke_width: if active && style.is_hc {
                style.stroke_strong
            } else {
                style.stroke_base
            },
            opacity: 1.0,
        });
        push_text(
            cmds,
            rect,
            String::from(label),
            12.0,
            if active {
                style.text_on_primary
            } else {
                style.text_primary
            },
            if active { 600 } else { 500 },
            AlignX::Center,
        );
        fx += pill_w + 8.0;
    }

    let ack_w = 112.0;
    let ack_rect = Rect::new(
        tb.origin.x + tb.size.x - ack_w - 12.0,
        tb.origin.y + 10.0,
        ack_w,
        32.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ack_rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    push_text(
        cmds,
        ack_rect,
        String::from(COPY_BTN_ACKNOWLEDGE),
        12.0,
        style.text_primary,
        500,
        AlignX::Center,
    );

    let (slice, offset, total) = visible_rows(state);
    let range_text = if total == 0 {
        format!("{COPY_RANGE_PREFIX}0 / 0{COPY_RANGE_TOTAL}")
    } else {
        format!(
            "{COPY_RANGE_PREFIX}{}-{} / {}{COPY_RANGE_TOTAL}",
            offset + 1,
            offset + slice.len(),
            total
        )
    };
    push_text(
        cmds,
        Rect::new(ack_rect.origin.x - 166.0, tb.origin.y + 10.0, 156.0, 32.0),
        range_text,
        12.0,
        style.text_secondary,
        500,
        AlignX::Right,
    );

    let dist_x = fx + 12.0;
    let dist_w = (ack_rect.origin.x - 178.0 - dist_x).max(0.0);
    if dist_w >= 120.0 {
        let bar_y = tb.origin.y + 21.0;
        let bar_h = 10.0;
        let normal_count = state
            .total_monitored_count
            .saturating_sub(state.attention_count)
            .saturating_sub(state.abnormal_count)
            .saturating_sub(state.critical_count);
        let segments = [
            (normal_count, style.success),
            (state.attention_count, style.primary),
            (state.abnormal_count, style.warning),
            (state.critical_count, style.error),
        ];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(dist_x, bar_y, dist_w, bar_h),
            radii: [5.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        let mut sx = dist_x;
        for (seg_count, seg_color) in segments {
            let sw = dist_w * (seg_count as f32 / total_denom);
            if sw >= 2.0 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(sx, bar_y, sw.min(dist_x + dist_w - sx), bar_h),
                    fill: seg_color,
                    stroke: style.none,
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                sx += sw;
            }
        }
    }
}
