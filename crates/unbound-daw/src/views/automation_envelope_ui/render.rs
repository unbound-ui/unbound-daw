use unbound_daw_core::automation_pro::{ProCurveKind, ValueBounds, evaluate_pro_curve};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_CURVE_BEZIER, COPY_CURVE_EXPONENTIAL, COPY_CURVE_LINEAR, COPY_CURVE_SCURVE,
    COPY_CURVE_STEP, COPY_FOOTER_HINT, COPY_LABEL_COMPRESSION, COPY_LABEL_CURVE,
    COPY_LABEL_DISABLED, COPY_LABEL_ENABLED, COPY_LABEL_LOCKED, COPY_LABEL_MAX_ERR,
    COPY_LABEL_NO_SELECTION, COPY_LABEL_NODE_ID, COPY_LABEL_ORIGINAL, COPY_LABEL_SIMPLIFIED,
    COPY_LABEL_SNAP, COPY_LABEL_TICK, COPY_LABEL_TOUCH_REC, COPY_LABEL_TOUCH_RETURN,
    COPY_LABEL_TRIM_OFFSET, COPY_LABEL_VALUE, COPY_MODE_LATCH, COPY_MODE_READ, COPY_MODE_TOUCH,
    COPY_MODE_TRIM, COPY_MODE_WRITE, COPY_PANEL_CANVAS, COPY_PANEL_INSPECTOR, COPY_PANEL_LANES,
    COPY_PANEL_THINNING, COPY_STATUS_IDLE, COPY_STATUS_OVERRIDE, COPY_STATUS_RECORDING,
    COPY_STATUS_TOUCHING, COPY_SUBTITLE, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST,
    COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, COPY_TITLE, format_bar_label, format_budget_status,
    format_ms, format_point_count, format_signed_pct, format_tick_pos, format_value_pct,
};
use super::state::{
    AutomationEnvelopeViewModel, AutomationWriteMode, EnvelopeNode, EnvelopeRenderStats,
    MAX_CURVE_SUBDIVISIONS, MAX_DRAW2D_COMMANDS_BUDGET, MAX_VISIBLE_LANES, MAX_VISIBLE_NODES,
};

#[inline]
fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[inline]
fn safe_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
fn mode_label_zh(mode: AutomationWriteMode) -> &'static str {
    match mode {
        AutomationWriteMode::Read => COPY_MODE_READ,
        AutomationWriteMode::Write => COPY_MODE_WRITE,
        AutomationWriteMode::Touch => COPY_MODE_TOUCH,
        AutomationWriteMode::Latch => COPY_MODE_LATCH,
        AutomationWriteMode::Trim => COPY_MODE_TRIM,
    }
}

#[inline]
fn curve_label_zh(curve: ProCurveKind) -> &'static str {
    match curve {
        ProCurveKind::Step => COPY_CURVE_STEP,
        ProCurveKind::Linear => COPY_CURVE_LINEAR,
        ProCurveKind::Exponential { .. } => COPY_CURVE_EXPONENTIAL,
        ProCurveKind::SCurve { .. } => COPY_CURVE_SCURVE,
        ProCurveKind::CubicBezier(_) => COPY_CURVE_BEZIER,
    }
}

#[inline]
fn theme_label_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[inline]
fn mode_accent_colors(
    mode: AutomationWriteMode,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match mode {
        AutomationWriteMode::Read => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        AutomationWriteMode::Write => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
        AutomationWriteMode::Touch => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        AutomationWriteMode::Latch => (
            tokens.status.collab_diff.to_draw2d(),
            tokens.status.collab_diff_soft.to_draw2d(),
        ),
        AutomationWriteMode::Trim => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EnvelopeLayout {
    root: Rect,
    header: Rect,
    toolbar: Rect,
    lanes_card: Rect,
    canvas_card: Rect,
    canvas_plot: Rect,
    inspector_card: Rect,
    footer: Rect,
}

impl EnvelopeLayout {
    fn compute(width_px: f32, height_px: f32) -> Self {
        let width = safe_f32(width_px).max(960.0);
        let height = safe_f32(height_px).max(600.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 56.0_f32;
        let toolbar_h = 40.0_f32;
        let footer_h = 28.0_f32;
        let inner_w = (width - pad * 2.0).max(680.0);

        let root = Rect::new(0.0, 0.0, width, height);
        let header = Rect::new(pad, pad, inner_w, header_h);
        let toolbar = Rect::new(pad, header.origin.y + header_h + gap, inner_w, toolbar_h);
        let footer = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);

        let body_y = toolbar.origin.y + toolbar_h + gap;
        let body_h = (footer.origin.y - gap - body_y).max(260.0);

        let lanes_w = 196.0_f32.min(inner_w * 0.22);
        let inspector_w = 228.0_f32.min(inner_w * 0.25);
        let canvas_w = (inner_w - lanes_w - inspector_w - gap * 2.0).max(260.0);

        let lanes_card = Rect::new(pad, body_y, lanes_w, body_h);
        let canvas_card = Rect::new(pad + lanes_w + gap, body_y, canvas_w, body_h);
        let canvas_plot = Rect::new(
            canvas_card.origin.x + 14.0,
            canvas_card.origin.y + 38.0,
            (canvas_card.size.x - 28.0).max(160.0),
            (canvas_card.size.y - 62.0).max(120.0),
        );
        let inspector_card = Rect::new(
            canvas_card.origin.x + canvas_w + gap,
            body_y,
            inspector_w,
            body_h,
        );

        Self {
            root,
            header,
            toolbar,
            lanes_card,
            canvas_card,
            canvas_plot,
            inspector_card,
            footer,
        }
    }
}

#[inline]
fn can_push(cmds: &[Draw2dCommand], reserve: usize) -> bool {
    cmds.len().saturating_add(reserve) <= MAX_DRAW2D_COMMANDS_BUDGET
}

fn tick_to_x(tick: u64, start_tick: u64, end_tick: u64, plot: Rect) -> f32 {
    let span = end_tick.saturating_sub(start_tick).max(1) as f64;
    let rel = tick.saturating_sub(start_tick) as f64 / span;
    plot.origin.x + (rel as f32).clamp(0.0, 1.0) * plot.size.x
}

fn value_to_y(value: f64, bounds: ValueBounds, plot: Rect) -> f32 {
    let pad = 8.0_f32.min(plot.size.y * 0.12);
    let inner_h = (plot.size.y - pad * 2.0).max(8.0);
    let norm = if value.is_finite() {
        bounds.normalize(value) as f32
    } else {
        0.0
    };
    plot.origin.y + pad + (1.0 - norm.clamp(0.0, 1.0)) * inner_h
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    model: &AutomationEnvelopeViewModel,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    if !can_push(cmds, 14) {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let (status_color, status_soft, status_label) = if model.is_recording_pass {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STATUS_RECORDING,
        )
    } else if model.is_touch_active {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STATUS_TOUCHING,
        )
    } else if model.override_active {
        (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
            COPY_STATUS_OVERRIDE,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_STATUS_IDLE,
        )
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 20.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.5,
        fill: status_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 8.0, 320.0, 20.0),
        COPY_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 30.0, 360.0, 16.0),
        COPY_SUBTITLE,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let pill_h = 26.0_f32;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;
    let right_x = rect.origin.x + rect.size.x - 12.0;

    let theme_rect = Rect::new(right_x - 74.0, pill_y, 74.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(theme_rect.origin.x + 10.0, pill_y + 5.0, 56.0, 16.0),
        theme_label_zh(theme),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let status_rect = Rect::new(theme_rect.origin.x - 108.0, pill_y, 98.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_rect,
        radii: [6.0; 4],
        fill: status_soft,
        stroke: status_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(status_rect.origin.x + 10.0, pill_y + 5.0, 80.0, 16.0),
        status_label,
        10.5,
        status_color,
    ));

    let (mode_fg, mode_bg) = mode_accent_colors(model.mode, tokens);
    let mode_rect = Rect::new(status_rect.origin.x - 84.0, pill_y, 74.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mode_rect,
        radii: [6.0; 4],
        fill: mode_bg,
        stroke: mode_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(mode_rect.origin.x + 14.0, pill_y + 5.0, 48.0, 16.0),
        mode_label_zh(model.mode),
        10.5,
        mode_fg,
    ));
}

fn push_toolbar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    model: &AutomationEnvelopeViewModel,
    tokens: &StudioThemeTokens,
) {
    if !can_push(cmds, 18) {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pill_h = 26.0_f32;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;
    let mut cursor_x = rect.origin.x + 10.0;
    for mode in AutomationWriteMode::ALL {
        let is_active = model.mode == mode;
        let (active_fg, active_bg) = mode_accent_colors(mode, tokens);
        let fill = if is_active {
            active_bg
        } else {
            tokens.surface.panel.to_draw2d()
        };
        let stroke = if is_active {
            active_fg
        } else {
            tokens.border.subtle.to_draw2d()
        };
        let label_color = if is_active {
            active_fg
        } else {
            tokens.text.secondary.to_draw2d()
        };
        let pill_rect = Rect::new(cursor_x, pill_y, 64.0, pill_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [5.0; 4],
            fill,
            stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pill_rect.origin.x + 16.0, pill_y + 5.0, 40.0, 16.0),
            mode_label_zh(mode),
            10.5,
            label_color,
        ));
        cursor_x += 72.0;
    }

    let snap_text = if model.snap_enabled {
        format!("{COPY_LABEL_SNAP} · {COPY_LABEL_ENABLED}")
    } else {
        format!("{COPY_LABEL_SNAP} · {COPY_LABEL_DISABLED}")
    };
    let snap_rect = Rect::new(rect.origin.x + rect.size.x - 134.0, pill_y, 122.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: snap_rect,
        radii: [5.0; 4],
        fill: if model.snap_enabled {
            tokens.accent.soft.to_draw2d()
        } else {
            tokens.surface.panel.to_draw2d()
        },
        stroke: if model.snap_enabled {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(snap_rect.origin.x + 10.0, pill_y + 5.0, 104.0, 16.0),
        snap_text,
        10.0,
        if model.snap_enabled {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));
}

fn push_lanes_panel(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    model: &AutomationEnvelopeViewModel,
    tokens: &StudioThemeTokens,
) -> usize {
    if !can_push(cmds, 8) {
        return 0;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 160.0, 18.0),
        COPY_PANEL_LANES,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));

    let row_h = 54.0_f32;
    let gap = 8.0_f32;
    let mut y = rect.origin.y + 38.0;
    let mut rendered = 0usize;

    for lane in model.lanes.iter().take(MAX_VISIBLE_LANES) {
        if y + row_h > rect.origin.y + rect.size.y - 10.0 || !can_push(cmds, 6) {
            break;
        }
        let is_active = lane.lane_id == model.active_lane_id;
        let swatch = tokens.track_swatch(lane.color_index);
        let row_rect = Rect::new(rect.origin.x + 10.0, y, rect.size.x - 20.0, row_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [7.0; 4],
            fill: if is_active {
                tokens.accent.soft.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            stroke: if is_active {
                swatch.accent_bar_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(row_rect.origin.x + 12.0, row_rect.origin.y + 18.0),
            radius: 4.0,
            fill: if lane.enabled {
                swatch.accent_bar_draw2d()
            } else {
                tokens.text.disabled.to_draw2d()
            },
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 24.0,
                row_rect.origin.y + 9.0,
                row_rect.size.x - 32.0,
                16.0,
            ),
            lane.lane_name_zh.as_str(),
            11.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 24.0,
                row_rect.origin.y + 29.0,
                row_rect.size.x - 84.0,
                14.0,
            ),
            lane.target_name_zh.as_str(),
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x - 54.0,
                row_rect.origin.y + 29.0,
                46.0,
                14.0,
            ),
            format_point_count(lane.point_count),
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
        y += row_h + gap;
        rendered += 1;
    }

    rendered
}

fn push_canvas_curve(
    cmds: &mut Vec<Draw2dCommand>,
    nodes: &[EnvelopeNode],
    bounds: ValueBounds,
    start_tick: u64,
    end_tick: u64,
    plot: Rect,
    stroke: Draw2dColor,
) -> usize {
    if nodes.len() < 2 {
        return 0;
    }
    let mut segment_count = 0usize;
    let mut sampled: Vec<Vec2> = Vec::with_capacity(nodes.len() * MAX_CURVE_SUBDIVISIONS + 1);
    for pair in nodes.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dt = b.tick.saturating_sub(a.tick);
        for step in 0..MAX_CURVE_SUBDIVISIONS {
            let progress = step as f64 / MAX_CURVE_SUBDIVISIONS as f64;
            let tick = a.tick.saturating_add((dt as f64 * progress).round() as u64);
            let val = evaluate_pro_curve(a.value, b.value, progress, a.curve);
            sampled.push(Vec2::new(
                tick_to_x(tick, start_tick, end_tick, plot),
                value_to_y(val, bounds, plot),
            ));
        }
    }
    if let Some(last) = nodes.last() {
        sampled.push(Vec2::new(
            tick_to_x(last.tick, start_tick, end_tick, plot),
            value_to_y(last.value, bounds, plot),
        ));
    }
    for seg in sampled.windows(2) {
        if !can_push(cmds, 140) {
            break;
        }
        cmds.push(Draw2dCommand::Line {
            start: seg[0],
            end: seg[1],
            color: stroke,
            width: 2.0,
            opacity: 1.0,
        });
        segment_count += 1;
    }
    segment_count
}

fn push_canvas_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    plot: Rect,
    model: &AutomationEnvelopeViewModel,
    tokens: &StudioThemeTokens,
) -> (usize, usize) {
    if !can_push(cmds, 12) {
        return (0, 0);
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, card.origin.y + 10.0, 220.0, 18.0),
        COPY_PANEL_CANVAS,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::Rect {
        rect: plot,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let bounds = model.active_bounds();
    let vis_start = model.visible_start_tick;
    let vis_end = model
        .visible_end_tick
        .max(vis_start.saturating_add(model.ticks_per_beat.max(1)));
    let ticks_per_beat = model.ticks_per_beat.max(1);
    let ticks_per_bar = ticks_per_beat.saturating_mul(model.beats_per_bar.max(1));

    for pct_step in 0..=4 {
        if !can_push(cmds, 120) {
            break;
        }
        let norm = pct_step as f64 * 0.25;
        let y = value_to_y(bounds.denormalize(norm), bounds, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: tokens.timeline.grid_subdivision.to_draw2d(),
            width: 0.75,
            opacity: 1.0,
        });
    }

    let mut tick = vis_start.saturating_sub(vis_start % ticks_per_beat);
    let mut bar_counter = 1u64;
    while tick <= vis_end && can_push(cmds, 120) {
        let x = tick_to_x(tick, vis_start, vis_end, plot);
        let is_bar = tick.is_multiple_of(ticks_per_bar);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: if is_bar {
                tokens.timeline.grid_bar.to_draw2d()
            } else {
                tokens.timeline.grid_beat.to_draw2d()
            },
            width: if is_bar { 1.4 } else { 0.8 },
            opacity: 1.0,
        });
        if is_bar {
            cmds.push(Draw2dCommand::text(
                Rect::new(x + 3.0, plot.origin.y + plot.size.y + 4.0, 56.0, 14.0),
                format_bar_label(bar_counter),
                9.0,
                tokens.timeline.ruler_text.to_draw2d(),
            ));
            bar_counter = bar_counter.saturating_add(1);
        }
        tick = tick.saturating_add(ticks_per_beat);
    }

    if model.selection.active && can_push(cmds, 32) {
        let sel_x0 = tick_to_x(model.selection.start_tick, vis_start, vis_end, plot);
        let sel_x1 = tick_to_x(model.selection.end_tick, vis_start, vis_end, plot);
        if sel_x1 > sel_x0 + 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(sel_x0, plot.origin.y, sel_x1 - sel_x0, plot.size.y),
                fill: tokens.accent.selection_fill.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 0.25,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sel_x0, plot.origin.y),
                end: Vec2::new(sel_x0, plot.origin.y + plot.size.y),
                color: tokens.accent.selection_border.to_draw2d(),
                width: 1.2,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sel_x1, plot.origin.y),
                end: Vec2::new(sel_x1, plot.origin.y + plot.size.y),
                color: tokens.accent.selection_border.to_draw2d(),
                width: 1.2,
                opacity: 1.0,
            });
        }
    }

    let playhead_x = tick_to_x(model.playhead_tick, vis_start, vis_end, plot);
    if can_push(cmds, 16) {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(playhead_x, plot.origin.y),
            end: Vec2::new(playhead_x, plot.origin.y + plot.size.y),
            color: tokens.timeline.playhead.to_draw2d(),
            width: 1.8,
            opacity: 1.0,
        });
    }

    let visible_nodes: Vec<EnvelopeNode> = model
        .nodes
        .iter()
        .copied()
        .take(MAX_VISIBLE_NODES)
        .collect();
    let curve_segments = push_canvas_curve(
        cmds,
        &visible_nodes,
        bounds,
        vis_start,
        vis_end,
        plot,
        tokens.waveform.envelope_line.to_draw2d(),
    );

    let mut rendered_nodes = 0usize;
    for (idx, node) in visible_nodes.iter().enumerate() {
        if !can_push(cmds, 8) {
            break;
        }
        let px = tick_to_x(node.tick, vis_start, vis_end, plot);
        let py = value_to_y(node.value, bounds, plot);

        if node.selected
            && let ProCurveKind::CubicBezier(ctrl) = node.curve
            && let Some(next_node) = visible_nodes.get(idx + 1)
            && can_push(cmds, 6)
        {
            let nx = tick_to_x(next_node.tick, vis_start, vis_end, plot);
            let ny = value_to_y(next_node.value, bounds, plot);
            let c1x = px + (nx - px) * ctrl.c1_t as f32;
            let c1y = py + (ny - py) * ctrl.c1_v as f32;
            let c2x = px + (nx - px) * ctrl.c2_t as f32;
            let c2y = py + (ny - py) * ctrl.c2_v as f32;
            let handle_color = tokens.border.focus_ring.to_draw2d();
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(px, py),
                end: Vec2::new(c1x, c1y),
                color: handle_color,
                width: 1.0,
                opacity: 0.85,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(nx, ny),
                end: Vec2::new(c2x, c2y),
                color: handle_color,
                width: 1.0,
                opacity: 0.85,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(c1x, c1y),
                radius: 3.5,
                fill: tokens.surface.card.to_draw2d(),
                stroke: handle_color,
                stroke_width: 1.2,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(c2x, c2y),
                radius: 3.5,
                fill: tokens.surface.card.to_draw2d(),
                stroke: handle_color,
                stroke_width: 1.2,
                opacity: 1.0,
            });
        }

        let fill = if node.locked {
            tokens.text.disabled.to_draw2d()
        } else if node.is_touch_recorded {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.waveform.envelope_node.to_draw2d()
        };
        let stroke = if node.selected {
            tokens.border.focus_ring.to_draw2d()
        } else {
            tokens.surface.canvas.to_draw2d()
        };
        let radius = if node.selected { 5.8 } else { 4.2 };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(px, py),
            radius,
            fill,
            stroke,
            stroke_width: if node.selected { 2.0 } else { 1.0 },
            opacity: 1.0,
        });
        rendered_nodes += 1;
    }

    (curve_segments, rendered_nodes)
}

fn push_inspector_row(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: String,
    tokens: &StudioThemeTokens,
) {
    if !can_push(cmds, 4) {
        return;
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(x, y, w * 0.48, 16.0),
        label,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + w * 0.48, y, w * 0.52, 16.0),
        value,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));
}

fn push_inspector_panel(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    model: &AutomationEnvelopeViewModel,
    tokens: &StudioThemeTokens,
) {
    if !can_push(cmds, 10) {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 180.0, 18.0),
        COPY_PANEL_INSPECTOR,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));

    let x = rect.origin.x + 12.0;
    let w = (rect.size.x - 24.0).max(120.0);
    let mut y = rect.origin.y + 38.0;

    if let Some(node) = model.selected_node() {
        let bounds = model.active_bounds();
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_NODE_ID,
            format!("#{}", node.id),
            tokens,
        );
        y += 22.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_TICK,
            format_tick_pos(node.tick),
            tokens,
        );
        y += 22.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_VALUE,
            format_value_pct(bounds.normalize(node.value)),
            tokens,
        );
        y += 22.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_CURVE,
            curve_label_zh(node.curve).to_string(),
            tokens,
        );
        y += 22.0;
        let flag_text = if node.locked {
            COPY_LABEL_LOCKED
        } else if node.is_touch_recorded {
            COPY_LABEL_TOUCH_REC
        } else {
            COPY_LABEL_ENABLED
        };
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_CURVE,
            flag_text.to_string(),
            tokens,
        );
        y += 26.0;
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, y, w, 18.0),
            COPY_LABEL_NO_SELECTION,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        y += 30.0;
    }

    push_inspector_row(
        cmds,
        x,
        y,
        w,
        COPY_LABEL_TOUCH_RETURN,
        format_ms(model.touch_return_ms),
        tokens,
    );
    y += 22.0;
    push_inspector_row(
        cmds,
        x,
        y,
        w,
        COPY_LABEL_TRIM_OFFSET,
        format_signed_pct(model.trim_offset_norm),
        tokens,
    );
    y += 30.0;

    if can_push(cmds, 14) {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, y),
            end: Vec2::new(x + w, y),
            color: tokens.border.divider.to_draw2d(),
            width: 1.0,
            opacity: 1.0,
        });
        y += 12.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(x, y, w, 18.0),
            COPY_PANEL_THINNING,
            11.5,
            tokens.text.primary.to_draw2d(),
        ));
        y += 24.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_ORIGINAL,
            format_point_count(model.thinning_metrics.original_count),
            tokens,
        );
        y += 22.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_SIMPLIFIED,
            format_point_count(model.thinning_metrics.simplified_count),
            tokens,
        );
        y += 22.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_COMPRESSION,
            format!(
                "{:.1}%",
                model
                    .thinning_metrics
                    .compression_ratio_pct
                    .clamp(0.0, 100.0)
            ),
            tokens,
        );
        y += 22.0;
        push_inspector_row(
            cmds,
            x,
            y,
            w,
            COPY_LABEL_MAX_ERR,
            format!(
                "{:.2}%",
                model
                    .thinning_metrics
                    .max_vertical_error_pct
                    .clamp(0.0, 100.0)
            ),
            tokens,
        );
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    tokens: &StudioThemeTokens,
    primitive_count: usize,
) {
    if !can_push(cmds, 3) {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 6.0, 460.0, 16.0),
        COPY_FOOTER_HINT,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    let used = primitive_count.saturating_add(1);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 144.0,
            rect.origin.y + 6.0,
            134.0,
            16.0,
        ),
        format_budget_status(used, MAX_DRAW2D_COMMANDS_BUDGET),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

#[must_use]
pub fn render_automation_envelope_with_stats(
    model: &AutomationEnvelopeViewModel,
    theme: DawThemeId,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, EnvelopeRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = EnvelopeLayout::compute(width_px, height_px);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, layout.header, model, tokens, theme);
    push_toolbar(&mut cmds, layout.toolbar, model, tokens);
    let lane_count = push_lanes_panel(&mut cmds, layout.lanes_card, model, tokens);
    let (curve_segment_count, node_count) = push_canvas_panel(
        &mut cmds,
        layout.canvas_card,
        layout.canvas_plot,
        model,
        tokens,
    );
    push_inspector_panel(&mut cmds, layout.inspector_card, model, tokens);

    let projected_count = cmds.len();
    push_footer(&mut cmds, layout.footer, tokens, projected_count);

    let primitive_count = cmds.len();
    let stats = EnvelopeRenderStats {
        primitive_count,
        budget_limit: MAX_DRAW2D_COMMANDS_BUDGET,
        within_budget: primitive_count <= MAX_DRAW2D_COMMANDS_BUDGET,
        curve_segment_count,
        node_count,
        lane_count,
    };

    (cmds, stats)
}

#[must_use]
pub fn render_automation_envelope_draw2d_with_theme(
    model: &AutomationEnvelopeViewModel,
    theme: DawThemeId,
    width_px: f32,
    height_px: f32,
) -> Vec<Draw2dCommand> {
    let (cmds, _) = render_automation_envelope_with_stats(model, theme, width_px, height_px);
    cmds
}

#[must_use]
pub fn render_automation_envelope_draw2d(
    model: &AutomationEnvelopeViewModel,
    width_px: f32,
    height_px: f32,
) -> Vec<Draw2dCommand> {
    render_automation_envelope_draw2d_with_theme(model, model.theme, width_px, height_px)
}
