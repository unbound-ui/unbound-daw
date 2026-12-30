use unbound_ui::widgets::Draw2dColor;

use super::copy::UI_COPY_CATALOG;
use super::state::{
    CueTimelineRowVm, ShowDmxCueTimelineViewModel, TimelineThemePalette, clamp_unit,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET: usize = 1200;

const BASE_CHROME_PRIMITIVES: usize = 18;
const EMPTY_STATE_PRIMITIVES: usize = 4;
const PRIMITIVES_PER_ROW: usize = 11;
const OVERFLOW_HINT_PRIMITIVES: usize = 1;
const HEADER_HEIGHT: f32 = 44.0;
const COLUMN_HEADER_HEIGHT: f32 = 24.0;
const ROW_HEIGHT: f32 = 30.0;
const PADDING_X: f32 = 12.0;
const RULER_TICKS: usize = 5;
const MAX_ROWS_IN_BUDGET: usize =
    (SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET - BASE_CHROME_PRIMITIVES - OVERFLOW_HINT_PRIMITIVES)
        / PRIMITIVES_PER_ROW;

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineDrawOp {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Draw2dColor,
        stroke: Draw2dColor,
        radius: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Draw2dColor,
        thickness: f32,
    },
    Polyline {
        points: Vec<[f32; 2]>,
        color: Draw2dColor,
        thickness: f32,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Draw2dColor,
        size: f32,
    },
    Badge {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &'static str,
        fill: Draw2dColor,
        text_color: Draw2dColor,
    },
}

#[must_use]
pub const fn resolve_timeline_theme(theme_id: DawThemeId) -> TimelineThemePalette {
    TimelineThemePalette::for_theme(theme_id)
}

#[must_use]
pub fn estimate_timeline_primitives(vm: &ShowDmxCueTimelineViewModel) -> usize {
    if vm.rows.is_empty() {
        return (BASE_CHROME_PRIMITIVES + EMPTY_STATE_PRIMITIVES)
            .min(SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET);
    }
    let visible = vm.rows.len().min(MAX_ROWS_IN_BUDGET);
    let overflow = usize::from(vm.rows.len() > visible);
    (BASE_CHROME_PRIMITIVES + visible * PRIMITIVES_PER_ROW + overflow)
        .min(SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET)
}

#[must_use]
pub fn build_timeline_draw_plan(
    vm: &ShowDmxCueTimelineViewModel,
    width: f32,
    height: f32,
) -> Vec<TimelineDrawOp> {
    build_timeline_draw_plan_with_theme(vm, width, height, DawThemeId::Dark)
}

#[must_use]
pub fn build_timeline_draw_plan_with_theme(
    vm: &ShowDmxCueTimelineViewModel,
    width: f32,
    height: f32,
    theme_id: DawThemeId,
) -> Vec<TimelineDrawOp> {
    let palette = resolve_timeline_theme(theme_id);
    let safe_w = if width.is_finite() {
        width.max(320.0)
    } else {
        800.0
    };
    let safe_h = if height.is_finite() {
        height.max(120.0)
    } else {
        480.0
    };

    let mut ops = Vec::with_capacity(estimate_timeline_primitives(vm));
    let transparent = palette.transparent_color();

    ops.push(TimelineDrawOp::Rect {
        x: 0.0,
        y: 0.0,
        w: safe_w,
        h: safe_h,
        fill: palette.canvas_color(),
        stroke: palette.outline_color(),
        radius: 6.0,
    });

    ops.push(TimelineDrawOp::Rect {
        x: 0.0,
        y: 0.0,
        w: safe_w,
        h: HEADER_HEIGHT,
        fill: palette.header_color(),
        stroke: transparent,
        radius: 6.0,
    });

    let title_text = if vm.title.is_empty() {
        UI_COPY_CATALOG.panel_title.to_string()
    } else {
        vm.title.clone()
    };

    ops.push(TimelineDrawOp::Text {
        x: PADDING_X,
        y: 12.0,
        text: title_text,
        color: palette.text_primary_color(),
        size: 15.0,
    });

    ops.push(TimelineDrawOp::Text {
        x: PADDING_X,
        y: 28.0,
        text: UI_COPY_CATALOG.panel_subtitle.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });

    let count_text = format!(
        "{} {} {}",
        UI_COPY_CATALOG.cue_count_prefix, vm.total_cues, UI_COPY_CATALOG.cue_count_suffix
    );
    ops.push(TimelineDrawOp::Text {
        x: safe_w - 110.0,
        y: 16.0,
        text: count_text,
        color: palette.text_secondary_color(),
        size: 11.0,
    });

    ops.push(TimelineDrawOp::Line {
        x1: 0.0,
        y1: HEADER_HEIGHT,
        x2: safe_w,
        y2: HEADER_HEIGHT,
        color: palette.divider_color(),
        thickness: 1.0,
    });

    let col_y = HEADER_HEIGHT;
    ops.push(TimelineDrawOp::Rect {
        x: 0.0,
        y: col_y,
        w: safe_w,
        h: COLUMN_HEADER_HEIGHT,
        fill: palette.card_color(),
        stroke: transparent,
        radius: 0.0,
    });

    let num_x = PADDING_X;
    let name_x = num_x + 56.0;
    let curve_x = name_x + 128.0;
    let lane_x = curve_x + 68.0;
    let status_w = 64.0;
    let lane_w = (safe_w - lane_x - status_w - PADDING_X * 2.0).max(80.0);
    let status_x = lane_x + lane_w + PADDING_X;

    ops.push(TimelineDrawOp::Text {
        x: num_x,
        y: col_y + 7.0,
        text: UI_COPY_CATALOG.col_cue_number.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: name_x,
        y: col_y + 7.0,
        text: UI_COPY_CATALOG.col_cue_name.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: curve_x,
        y: col_y + 7.0,
        text: UI_COPY_CATALOG.col_curve.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: lane_x,
        y: col_y + 7.0,
        text: UI_COPY_CATALOG.col_timeline.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: status_x,
        y: col_y + 7.0,
        text: UI_COPY_CATALOG.col_status.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });

    let body_top = HEADER_HEIGHT + COLUMN_HEADER_HEIGHT;
    ops.push(TimelineDrawOp::Line {
        x1: 0.0,
        y1: body_top,
        x2: safe_w,
        y2: body_top,
        color: palette.divider_color(),
        thickness: 1.0,
    });

    let mut tick_idx = 0;
    while tick_idx < RULER_TICKS {
        let ratio = tick_idx as f32 / (RULER_TICKS - 1) as f32;
        let gx = lane_x + ratio * lane_w;
        ops.push(TimelineDrawOp::Line {
            x1: gx,
            y1: body_top,
            x2: gx,
            y2: safe_h,
            color: palette.grid_color(),
            thickness: 1.0,
        });
        tick_idx += 1;
    }

    if vm.rows.is_empty() {
        let card_w = (safe_w - PADDING_X * 4.0).max(160.0);
        let card_x = (safe_w - card_w) * 0.5;
        let card_y = body_top + 24.0;
        ops.push(TimelineDrawOp::Rect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: 64.0,
            fill: palette.card_color(),
            stroke: palette.border_color(false),
            radius: 6.0,
        });
        ops.push(TimelineDrawOp::Text {
            x: card_x + 16.0,
            y: card_y + 20.0,
            text: UI_COPY_CATALOG.empty_title.to_string(),
            color: palette.text_primary_color(),
            size: 13.0,
        });
        ops.push(TimelineDrawOp::Text {
            x: card_x + 16.0,
            y: card_y + 42.0,
            text: UI_COPY_CATALOG.empty_hint.to_string(),
            color: palette.text_secondary_color(),
            size: 11.0,
        });
    } else {
        let visible_count = vm.rows.len().min(MAX_ROWS_IN_BUDGET);
        let mut row_idx = 0;
        while row_idx < visible_count {
            let row = &vm.rows[row_idx];
            let ry = body_top + row_idx as f32 * ROW_HEIGHT;
            push_cue_row(
                &mut ops, row, &palette, safe_w, ry, num_x, name_x, curve_x, lane_x, lane_w,
                status_x, status_w,
            );
            row_idx += 1;
        }

        if vm.rows.len() > visible_count {
            let hint_y = body_top + visible_count as f32 * ROW_HEIGHT + 12.0;
            ops.push(TimelineDrawOp::Text {
                x: PADDING_X,
                y: hint_y,
                text: UI_COPY_CATALOG.budget_overflow_hint.to_string(),
                color: palette.text_secondary_color(),
                size: 11.0,
            });
        }
    }

    let playhead_ratio = clamp_unit(vm.playhead_ratio);
    let playhead_x = lane_x + playhead_ratio * lane_w;
    ops.push(TimelineDrawOp::Line {
        x1: playhead_x,
        y1: HEADER_HEIGHT,
        x2: playhead_x,
        y2: safe_h,
        color: palette.playhead_color(),
        thickness: 2.0,
    });

    ops.truncate(SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET);
    ops
}

fn push_cue_row(
    ops: &mut Vec<TimelineDrawOp>,
    row: &CueTimelineRowVm,
    palette: &TimelineThemePalette,
    safe_w: f32,
    ry: f32,
    num_x: f32,
    name_x: f32,
    curve_x: f32,
    lane_x: f32,
    lane_w: f32,
    status_x: f32,
    status_w: f32,
) {
    let transparent = palette.transparent_color();
    ops.push(TimelineDrawOp::Rect {
        x: 0.0,
        y: ry,
        w: safe_w,
        h: ROW_HEIGHT,
        fill: palette.row_color(row.is_active, row.is_selected),
        stroke: transparent,
        radius: 0.0,
    });
    ops.push(TimelineDrawOp::Line {
        x1: 0.0,
        y1: ry + ROW_HEIGHT,
        x2: safe_w,
        y2: ry + ROW_HEIGHT,
        color: palette.divider_color(),
        thickness: 1.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: num_x,
        y: ry + 9.0,
        text: row.number_label.clone(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: name_x,
        y: ry + 9.0,
        text: row.name.clone(),
        color: palette.text_primary_color(),
        size: 12.0,
    });
    ops.push(TimelineDrawOp::Text {
        x: curve_x,
        y: ry + 9.0,
        text: row.curve_label.to_string(),
        color: palette.text_secondary_color(),
        size: 11.0,
    });

    let start = clamp_unit(row.start_ratio);
    let dur = clamp_unit(row.duration_ratio).min(1.0 - start).max(0.02);
    let bar_x = lane_x + start * lane_w;
    let bar_w = (dur * lane_w).max(6.0);
    let bar_y = ry + 6.0;
    let bar_h = ROW_HEIGHT - 12.0;

    ops.push(TimelineDrawOp::Rect {
        x: bar_x,
        y: bar_y,
        w: bar_w,
        h: bar_h,
        fill: palette.row_color(row.is_active, row.is_selected),
        stroke: palette.border_color(row.is_selected),
        radius: 3.0,
    });

    let fade_in_frac = clamp_unit(row.fade_in_ratio).min(0.5);
    let fade_out_frac = clamp_unit(row.fade_out_ratio).min(0.5);
    let fi_x = bar_x + bar_w * fade_in_frac;
    let fo_x = bar_x + bar_w * (1.0 - fade_out_frac);

    ops.push(TimelineDrawOp::Polyline {
        points: vec![
            [bar_x, bar_y + bar_h],
            [fi_x, bar_y + 2.0],
            [fo_x, bar_y + 2.0],
            [bar_x + bar_w, bar_y + bar_h],
        ],
        color: palette.accent_color(),
        thickness: 1.5,
    });

    ops.push(TimelineDrawOp::Line {
        x1: fi_x,
        y1: bar_y,
        x2: fi_x,
        y2: bar_y + bar_h,
        color: palette.grid_color(),
        thickness: 1.0,
    });
    ops.push(TimelineDrawOp::Line {
        x1: fo_x,
        y1: bar_y,
        x2: fo_x,
        y2: bar_y + bar_h,
        color: palette.grid_color(),
        thickness: 1.0,
    });

    let status_label = if row.is_active {
        UI_COPY_CATALOG.status_active
    } else if row.is_selected {
        UI_COPY_CATALOG.status_selected
    } else {
        UI_COPY_CATALOG.status_standby
    };
    let text_color = if row.is_active || row.is_selected {
        palette.text_on_accent_color()
    } else {
        palette.text_primary_color()
    };

    ops.push(TimelineDrawOp::Badge {
        x: status_x,
        y: ry + 6.0,
        w: status_w,
        h: 18.0,
        label: status_label,
        fill: palette.status_color(row.is_active, row.is_selected),
        text_color,
    });

    ops.push(TimelineDrawOp::Rect {
        x: bar_x,
        y: bar_y + bar_h - 2.0,
        w: bar_w,
        h: 2.0,
        fill: palette.accent_color(),
        stroke: transparent,
        radius: 1.0,
    });
}
