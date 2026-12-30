use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_decay_console_ui::copy::{
    COPY_BAND_HIGH, COPY_BAND_LOW, COPY_BAND_MID, COPY_SECTION_RT60_HINT, COPY_SECTION_RT60_TITLE,
    COPY_XOVER_HIGH, COPY_XOVER_LOW, format_axis_freq_tick, format_axis_time_tick, format_freq_hz,
    format_rt60_seconds,
};
use crate::views::reverb_decay_console_ui::state::{
    RT60_MAX_HZ, RT60_MAX_S, RT60_MIN_HZ, RT60_MIN_S, ReverbDecayConsoleAction,
    ReverbDecayConsoleLayoutMetrics, ReverbDecayConsoleState, ReverbDecayParams, Rt60DragHandle,
};
use crate::views::reverb_decay_console_ui::theme_bridge::ReverbDecayConsoleColors;
use crate::views::studio_theme::palette::Rgba8;

const CURVE_SEGMENTS: usize = 48;
const FREQ_TICKS_HZ: [f32; 9] = [
    63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const TIME_TICKS_S: [f32; 5] = [0.2, 0.8, 2.0, 5.0, 12.0];

#[must_use]
pub fn freq_to_x(freq_hz: f32, plot: Rect) -> f32 {
    let clamped = if freq_hz.is_finite() {
        freq_hz.clamp(RT60_MIN_HZ, RT60_MAX_HZ)
    } else {
        RT60_MIN_HZ
    };
    let min_ln = RT60_MIN_HZ.ln();
    let max_ln = RT60_MAX_HZ.ln();
    let t = ((clamped.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0);
    plot.origin.x + t * plot.size.x
}

#[must_use]
pub fn x_to_freq(x: f32, plot: Rect) -> f32 {
    let safe_x = if x.is_finite() { x } else { plot.origin.x };
    let t = ((safe_x - plot.origin.x) / plot.size.x.max(1.0)).clamp(0.0, 1.0);
    let min_ln = RT60_MIN_HZ.ln();
    let max_ln = RT60_MAX_HZ.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}

#[must_use]
pub fn rt60_to_y(rt60_s: f32, plot: Rect) -> f32 {
    let clamped = if rt60_s.is_finite() {
        rt60_s.clamp(RT60_MIN_S, RT60_MAX_S)
    } else {
        1.0
    };
    let min_ln = RT60_MIN_S.ln();
    let max_ln = RT60_MAX_S.ln();
    let t = ((clamped.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0);
    plot.origin.y + (1.0 - t) * plot.size.y
}

#[must_use]
pub fn y_to_rt60(y: f32, plot: Rect) -> f32 {
    let safe_y = if y.is_finite() { y } else { plot.origin.y };
    let t = (1.0 - ((safe_y - plot.origin.y) / plot.size.y.max(1.0))).clamp(0.0, 1.0);
    let min_ln = RT60_MIN_S.ln();
    let max_ln = RT60_MAX_S.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}

#[must_use]
pub fn evaluate_rt60_curve_s(params: &ReverbDecayParams, freq_hz: f32) -> f32 {
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(RT60_MIN_HZ, RT60_MAX_HZ)
    } else {
        1_000.0
    };
    let ln_f = f.ln();
    let ln_low = params.low_crossover_hz.max(RT60_MIN_HZ).ln();
    let ln_high = params
        .high_crossover_hz
        .max(params.low_crossover_hz + 1.0)
        .ln();
    let slope = 3.2f32;
    let w_low = 1.0 / (1.0 + ((ln_f - ln_low) * slope).exp());
    let w_high = 1.0 / (1.0 + ((ln_high - ln_f) * slope).exp());
    let w_mid = (1.0 - w_low - w_high).max(0.0);
    let sum = (w_low + w_mid + w_high).max(1e-5);
    let blended =
        (w_low * params.rt60_low_s + w_mid * params.rt60_mid_s + w_high * params.rt60_high_s) / sum;
    blended.clamp(RT60_MIN_S, RT60_MAX_S)
}

fn node_anchor_freqs(params: &ReverbDecayParams) -> (f32, f32, f32) {
    let low_f = (RT60_MIN_HZ * params.low_crossover_hz).sqrt();
    let mid_f = (params.low_crossover_hz * params.high_crossover_hz).sqrt();
    let high_f = (params.high_crossover_hz * RT60_MAX_HZ).sqrt();
    (low_f, mid_f, high_f)
}

fn push_badge(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(fill),
        stroke: ReverbDecayConsoleColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 5.0,
            rect.origin.y + 4.0,
            (rect.size.x - 8.0).max(12.0),
            16.0,
        ),
        text,
        10.5,
        ReverbDecayConsoleColors::draw2d(text_color),
    ));
}

pub fn render_rt60_curve(
    state: &ReverbDecayConsoleState,
    layout: &ReverbDecayConsoleLayoutMetrics,
    colors: &ReverbDecayConsoleColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.rt60_panel_rect;
    let plot = layout.rt60_plot_rect;
    let params = &state.active_snapshot().params;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(colors.panel_bg),
        stroke: ReverbDecayConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 160.0, 20.0),
        COPY_SECTION_RT60_TITLE,
        13.0,
        ReverbDecayConsoleColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 174.0, panel.origin.y + 12.0, 320.0, 18.0),
        COPY_SECTION_RT60_HINT,
        10.5,
        ReverbDecayConsoleColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 112.0f32;
    let badge_h = 22.0f32;
    let badge_gap = 6.0f32;
    let badge_y = panel.origin.y + 8.0;
    let right_x = panel.origin.x + panel.size.x - 12.0;

    let high_badge_rect = Rect::new(right_x - badge_w, badge_y, badge_w, badge_h);
    let mid_badge_rect = Rect::new(
        high_badge_rect.origin.x - badge_gap - badge_w,
        badge_y,
        badge_w,
        badge_h,
    );
    let low_badge_rect = Rect::new(
        mid_badge_rect.origin.x - badge_gap - badge_w,
        badge_y,
        badge_w,
        badge_h,
    );

    let low_text = format!(
        "{} {}",
        COPY_BAND_LOW,
        format_rt60_seconds(params.rt60_low_s)
    );
    let mid_text = format!(
        "{} {}",
        COPY_BAND_MID,
        format_rt60_seconds(params.rt60_mid_s)
    );
    let high_text = format!(
        "{} {}",
        COPY_BAND_HIGH,
        format_rt60_seconds(params.rt60_high_s)
    );

    push_badge(
        cmds,
        low_badge_rect,
        &low_text,
        colors.card_bg,
        colors.low_band_accent,
        colors.text_primary,
    );
    push_badge(
        cmds,
        mid_badge_rect,
        &mid_text,
        colors.card_bg,
        colors.mid_band_accent,
        colors.text_primary,
    );
    push_badge(
        cmds,
        high_badge_rect,
        &high_text,
        colors.card_bg,
        colors.high_band_accent,
        colors.text_primary,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(colors.card_bg),
        stroke: ReverbDecayConsoleColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for &tick_s in &TIME_TICKS_S {
        let y = rt60_to_y(tick_s, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: ReverbDecayConsoleColors::draw2d(colors.divider),
            width: 1.0,
            opacity: 1.0,
        });
        let label = format_axis_time_tick(tick_s);
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 10.0, y - 7.0, 42.0, 15.0),
            &label,
            10.0,
            ReverbDecayConsoleColors::draw2d(colors.text_secondary),
        ));
    }

    for &tick_hz in &FREQ_TICKS_HZ {
        let x = freq_to_x(tick_hz, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: ReverbDecayConsoleColors::draw2d(colors.divider),
            width: 1.0,
            opacity: 1.0,
        });
        let label = format_axis_freq_tick(tick_hz);
        let label_x = (x - 14.0).clamp(plot.origin.x, plot.origin.x + plot.size.x - 28.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, plot.origin.y + plot.size.y + 5.0, 34.0, 15.0),
            &label,
            10.0,
            ReverbDecayConsoleColors::draw2d(colors.text_secondary),
        ));
    }

    let xover_low_x = freq_to_x(params.low_crossover_hz, plot);
    let xover_high_x = freq_to_x(params.high_crossover_hz, plot);

    let xover_specs = [
        (
            xover_low_x,
            format!(
                "{} {}",
                COPY_XOVER_LOW,
                format_freq_hz(params.low_crossover_hz)
            ),
            state.active_rt60_handle == Some(Rt60DragHandle::LowCrossover),
        ),
        (
            xover_high_x,
            format!(
                "{} {}",
                COPY_XOVER_HIGH,
                format_freq_hz(params.high_crossover_hz)
            ),
            state.active_rt60_handle == Some(Rt60DragHandle::HighCrossover),
        ),
    ];

    for (x, label, is_active) in xover_specs {
        let line_color = if is_active {
            colors.focus_ring
        } else {
            colors.xover_line
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 2.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 2.0),
            color: ReverbDecayConsoleColors::draw2d(line_color),
            width: if is_active { 2.0 } else { 1.5 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, plot.origin.y + 12.0),
            radius: 4.5,
            fill: ReverbDecayConsoleColors::draw2d(line_color),
            stroke: ReverbDecayConsoleColors::draw2d(colors.card_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let lbl_x = (x + 6.0).clamp(plot.origin.x + 4.0, plot.origin.x + plot.size.x - 116.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(lbl_x, plot.origin.y + 6.0, 112.0, 15.0),
            &label,
            10.0,
            ReverbDecayConsoleColors::draw2d(colors.text_primary),
        ));
    }

    let mut prev_pt = Vec2::new(
        plot.origin.x,
        rt60_to_y(evaluate_rt60_curve_s(params, RT60_MIN_HZ), plot),
    );
    for seg in 1..=CURVE_SEGMENTS {
        let t = (seg as f32) / (CURVE_SEGMENTS as f32);
        let x = plot.origin.x + t * plot.size.x;
        let f = x_to_freq(x, plot);
        let rt60 = evaluate_rt60_curve_s(params, f);
        let y = rt60_to_y(rt60, plot);
        let next_pt = Vec2::new(x, y);
        cmds.push(Draw2dCommand::Line {
            start: prev_pt,
            end: next_pt,
            color: ReverbDecayConsoleColors::draw2d(colors.curve_stroke),
            width: 2.6,
            opacity: 1.0,
        });
        prev_pt = next_pt;
    }

    let (low_f, mid_f, high_f) = node_anchor_freqs(params);
    let nodes = [
        (
            Rt60DragHandle::LowNode,
            low_f,
            params.rt60_low_s,
            colors.low_band_accent,
        ),
        (
            Rt60DragHandle::MidNode,
            mid_f,
            params.rt60_mid_s,
            colors.mid_band_accent,
        ),
        (
            Rt60DragHandle::HighNode,
            high_f,
            params.rt60_high_s,
            colors.high_band_accent,
        ),
    ];

    for (handle, freq, rt60_s, accent) in nodes {
        let cx = freq_to_x(freq, plot);
        let cy = rt60_to_y(rt60_s, plot);
        let is_selected = state.active_rt60_handle == Some(handle);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: if is_selected { 9.5 } else { 7.5 },
            fill: ReverbDecayConsoleColors::draw2d(colors.card_bg),
            stroke: ReverbDecayConsoleColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                accent
            }),
            stroke_width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 4.0,
            fill: ReverbDecayConsoleColors::draw2d(accent),
            stroke: ReverbDecayConsoleColors::draw2d(accent),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let readout = format_rt60_seconds(rt60_s);
        let tag_w = 56.0f32;
        let tag_h = 18.0f32;
        let tag_x = (cx - tag_w * 0.5).clamp(
            plot.origin.x + 4.0,
            plot.origin.x + plot.size.x - tag_w - 4.0,
        );
        let tag_y = if cy - 26.0 >= plot.origin.y + 4.0 {
            cy - 26.0
        } else {
            (cy + 12.0).min(plot.origin.y + plot.size.y - tag_h - 4.0)
        };
        push_badge(
            cmds,
            Rect::new(tag_x, tag_y, tag_w, tag_h),
            &readout,
            colors.card_bg,
            accent,
            colors.text_primary,
        );
    }

    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn hit_test_rt60_curve(
    state: &ReverbDecayConsoleState,
    layout: &ReverbDecayConsoleLayoutMetrics,
    point: Vec2,
) -> Option<ReverbDecayConsoleAction> {
    let plot = layout.rt60_plot_rect;
    if point.x < plot.origin.x
        || point.x > plot.origin.x + plot.size.x
        || point.y < plot.origin.y
        || point.y > plot.origin.y + plot.size.y
    {
        return None;
    }

    let params = &state.active_snapshot().params;
    let (low_f, mid_f, high_f) = node_anchor_freqs(params);
    let node_centers = [
        (
            Rt60DragHandle::LowNode,
            Vec2::new(freq_to_x(low_f, plot), rt60_to_y(params.rt60_low_s, plot)),
        ),
        (
            Rt60DragHandle::MidNode,
            Vec2::new(freq_to_x(mid_f, plot), rt60_to_y(params.rt60_mid_s, plot)),
        ),
        (
            Rt60DragHandle::HighNode,
            Vec2::new(freq_to_x(high_f, plot), rt60_to_y(params.rt60_high_s, plot)),
        ),
    ];

    let target_rt60 = y_to_rt60(point.y, plot);
    for (handle, center) in node_centers {
        let dx = point.x - center.x;
        let dy = point.y - center.y;
        if dx * dx + dy * dy <= 18.0 * 18.0 {
            return Some(ReverbDecayConsoleAction::SetRt60Band {
                handle,
                rt60_s: target_rt60,
            });
        }
    }

    let low_x = freq_to_x(params.low_crossover_hz, plot);
    if (point.x - low_x).abs() <= 10.0 {
        return Some(ReverbDecayConsoleAction::SetCrossoverHz {
            is_high: false,
            freq_hz: x_to_freq(point.x, plot),
        });
    }

    let high_x = freq_to_x(params.high_crossover_hz, plot);
    if (point.x - high_x).abs() <= 10.0 {
        return Some(ReverbDecayConsoleAction::SetCrossoverHz {
            is_high: true,
            freq_hz: x_to_freq(point.x, plot),
        });
    }

    let freq_at_x = x_to_freq(point.x, plot);
    let handle = if freq_at_x < params.low_crossover_hz {
        Rt60DragHandle::LowNode
    } else if freq_at_x > params.high_crossover_hz {
        Rt60DragHandle::HighNode
    } else {
        Rt60DragHandle::MidNode
    };

    Some(ReverbDecayConsoleAction::SetRt60Band {
        handle,
        rt60_s: target_rt60,
    })
}
