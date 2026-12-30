use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_waveform_ui::copy::{
    COPY_RETRIGGER_GUARD_LABEL, COPY_THRESHOLD_LABEL, format_db_zh, format_ms_zh,
};
use crate::views::drum_trigger_waveform_ui::state::{
    DragTarget, DrumTriggerWaveformLayout, DrumTriggerWaveformUiState, MAX_VISIBLE_TRIGGER_MARKERS,
    MIN_DB_FLOOR, THRESHOLD_OVERLAY_MAX_PRIMITIVES,
};
use crate::views::drum_trigger_waveform_ui::theme_bridge::DrumTriggerWaveformColors;

pub fn push_threshold_overlay_commands(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let plot = layout.waveform_plot_rect;

    push_retrigger_guard_windows(state, layout, colors, cmds);
    push_hysteresis_and_threshold_line(state, layout, colors, cmds);
    push_primary_guard_handle(state, layout, colors, cmds);

    let _ = plot;
    let produced = cmds.len().saturating_sub(start_len);
    if produced > THRESHOLD_OVERLAY_MAX_PRIMITIVES {
        cmds.truncate(start_len + THRESHOLD_OVERLAY_MAX_PRIMITIVES);
        THRESHOLD_OVERLAY_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_retrigger_guard_windows(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let plot = layout.waveform_plot_rect;
    let plot_right = plot.origin.x + plot.size.x - 1.0;
    let stride = if state.valid_hits.len() > MAX_VISIBLE_TRIGGER_MARKERS {
        state.valid_hits.len().div_ceil(MAX_VISIBLE_TRIGGER_MARKERS)
    } else {
        1
    };

    for (idx, hit) in state.valid_hits.iter().enumerate() {
        if idx % stride != 0 {
            continue;
        }
        let start_x = layout.time_to_x(hit.time_ms, state.window_duration_ms);
        let guard_ms = if hit.guard_window_ms.is_finite() && hit.guard_window_ms > 0.0 {
            hit.guard_window_ms
        } else {
            state.retrigger_guard_ms
        };
        let end_x = layout
            .time_to_x(hit.time_ms + guard_ms, state.window_duration_ms)
            .min(plot_right);
        let width = (end_x - start_x).max(2.0);
        let is_selected = state.selected_hit_index == Some(idx);

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(start_x, plot.origin.y + 1.0, width, plot.size.y - 2.0),
            fill: DrumTriggerWaveformColors::draw2d(
                colors
                    .retrigger_guard_fill
                    .with_alpha(if is_selected { 72 } else { 42 }),
            ),
            stroke: DrumTriggerWaveformColors::draw2d(colors.retrigger_guard_border),
            stroke_width: 0.0,
            opacity: if is_selected { 0.88 } else { 0.65 },
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(end_x, plot.origin.y + 2.0),
            end: Vec2::new(end_x, plot.origin.y + plot.size.y - 2.0),
            color: DrumTriggerWaveformColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                colors.retrigger_guard_border
            }),
            width: if is_selected { 1.6 } else { 1.0 },
            opacity: if is_selected { 0.92 } else { 0.55 },
        });
    }
}

fn push_hysteresis_and_threshold_line(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let plot = layout.waveform_plot_rect;
    let thresh_y = layout.db_to_y(state.threshold_db);
    let lower_db = (state.threshold_db - state.hysteresis_db).max(MIN_DB_FLOOR);
    let lower_y = layout.db_to_y(lower_db);
    let band_h = (lower_y - thresh_y).max(2.0);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(plot.origin.x + 1.0, thresh_y, plot.size.x - 2.0, band_h),
        fill: DrumTriggerWaveformColors::draw2d(colors.hysteresis_fill.with_alpha(64)),
        stroke: DrumTriggerWaveformColors::draw2d(colors.hysteresis_fill),
        stroke_width: 0.0,
        opacity: 0.62,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 1.0, lower_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 1.0, lower_y),
        color: DrumTriggerWaveformColors::draw2d(colors.suppressed_ghost),
        width: 1.0,
        opacity: 0.65,
    });

    let dragging_thresh = state.active_drag == DragTarget::ThresholdLine;
    let line_color = if dragging_thresh {
        colors.focus_ring
    } else {
        colors.threshold_line
    };

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 1.0, thresh_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 1.0, thresh_y),
        color: DrumTriggerWaveformColors::draw2d(line_color),
        width: if dragging_thresh { 2.6 } else { 2.0 },
        opacity: 1.0,
    });

    let pill_w = 114.0;
    let pill_h = 20.0;
    let pill_x = plot.origin.x + plot.size.x - pill_w - 8.0;
    let pill_y = (thresh_y - pill_h - 4.0).clamp(
        plot.origin.y + 4.0,
        plot.origin.y + plot.size.y - pill_h - 4.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pill_x, pill_y, pill_w, pill_h),
        radii: [10.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
        stroke: DrumTriggerWaveformColors::draw2d(line_color),
        stroke_width: 1.2,
        opacity: 0.96,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pill_x + 8.0, pill_y + 3.0, pill_w - 16.0, 14.0),
        format!(
            "{} {}",
            COPY_THRESHOLD_LABEL,
            format_db_zh(state.threshold_db)
        ),
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(plot.origin.x + 8.0, thresh_y),
        radius: if dragging_thresh { 5.5 } else { 4.5 },
        fill: DrumTriggerWaveformColors::draw2d(line_color),
        stroke: DrumTriggerWaveformColors::draw2d(colors.text_on_accent),
        stroke_width: 1.2,
        opacity: 1.0,
    });
}

fn push_primary_guard_handle(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if state.valid_hits.is_empty() {
        return;
    }
    let handle = layout.guard_edge_handle_rect(state);
    let dragging_guard = state.active_drag == DragTarget::RetriggerGuardEdge;
    let accent = if dragging_guard {
        colors.focus_ring
    } else {
        colors.retrigger_guard_border
    };
    let mid_x = handle.origin.x + handle.size.x * 0.5;
    let mid_y = handle.origin.y + 18.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(mid_x - 4.0, mid_y - 10.0, 8.0, 20.0),
        radii: [4.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(accent),
        stroke: DrumTriggerWaveformColors::draw2d(colors.text_on_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let plot = layout.waveform_plot_rect;
    let tag_w = 112.0;
    let tag_x = (mid_x + 8.0).clamp(
        plot.origin.x + 4.0,
        plot.origin.x + plot.size.x - tag_w - 4.0,
    );
    let tag_y = (mid_y - 9.0).clamp(plot.origin.y + 4.0, plot.origin.y + plot.size.y - 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(tag_x, tag_y, tag_w, 18.0),
        radii: [9.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
        stroke: DrumTriggerWaveformColors::draw2d(accent),
        stroke_width: 1.0,
        opacity: 0.94,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(tag_x + 7.0, tag_y + 2.5, tag_w - 14.0, 13.0),
        format!(
            "{} {}",
            COPY_RETRIGGER_GUARD_LABEL,
            format_ms_zh(state.retrigger_guard_ms)
        ),
        9.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));
}
