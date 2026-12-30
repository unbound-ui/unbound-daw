use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multitap_delay_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_LABEL_POLARITY_FULL_INVERTED, COPY_LABEL_POLARITY_FULL_NORMAL,
    COPY_LABEL_POLARITY_INVERTED, COPY_LABEL_POLARITY_NORMAL, COPY_SECTION_TIMELINE,
    COPY_TIMELINE_MS_TICKS, COPY_TIMELINE_SYNC_TICKS, format_active_taps_zh, format_tap_delay_zh,
    format_tap_gain_zh, format_tap_pan_zh, format_tap_title_zh,
};
use crate::views::multitap_delay_canvas_ui::state::{
    CanvasTimeDisplayMode, DelayCanvasIntent, MODFX_CANVAS_TAP_COUNT, MODFX_MAX_GAIN_DB,
    MODFX_MIN_GAIN_DB, MultiTapDelayCanvasState, clamp_finite,
};
use crate::views::multitap_delay_canvas_ui::theme_bridge::DelayCanvasColors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TapTimelineStats {
    pub total_primitives: usize,
    pub rendered_taps: usize,
    pub envelope_segments: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapTimelineLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub enable_rects: [Rect; MODFX_CANVAS_TAP_COUNT],
    pub polarity_rects: [Rect; MODFX_CANVAS_TAP_COUNT],
    pub pan_rects: [Rect; MODFX_CANVAS_TAP_COUNT],
}

impl TapTimelineLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = panel_rect.origin.x;
        let py = panel_rect.origin.y;
        let pw = panel_rect.size.x;
        let ph = panel_rect.size.y;

        let pad = 12.0_f32;
        let header_h = 30.0_f32;
        let left_axis_w = 54.0_f32;
        let right_pad = 14.0_f32;
        let strip_h = 54.0_f32;
        let axis_label_h = 16.0_f32;

        let plot_x = px + pad + left_axis_w;
        let plot_y = py + header_h;
        let plot_w = (pw - pad - left_axis_w - right_pad).max(240.0);
        let plot_h = (ph - header_h - axis_label_h - strip_h - pad).max(96.0);
        let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

        let strip_y = plot_y + plot_h + axis_label_h + 4.0;
        let col_gap = 4.0_f32;
        let col_w = ((plot_w - col_gap * ((MODFX_CANVAS_TAP_COUNT - 1) as f32))
            / (MODFX_CANVAS_TAP_COUNT as f32))
            .max(12.0);

        let mut enable_rects = [Rect::ZERO; MODFX_CANVAS_TAP_COUNT];
        let mut polarity_rects = [Rect::ZERO; MODFX_CANVAS_TAP_COUNT];
        let mut pan_rects = [Rect::ZERO; MODFX_CANVAS_TAP_COUNT];

        for idx in 0..MODFX_CANVAS_TAP_COUNT {
            let cx = plot_x + (idx as f32) * (col_w + col_gap);
            enable_rects[idx] = Rect::new(cx, strip_y, col_w, 18.0);
            polarity_rects[idx] = Rect::new(cx, strip_y + 20.0, col_w, 15.0);
            pan_rects[idx] = Rect::new(cx, strip_y + 38.0, col_w, 10.0);
        }

        Self {
            panel_rect,
            plot_rect,
            enable_rects,
            polarity_rects,
            pan_rects,
        }
    }

    #[must_use]
    pub fn tap_handle_center(&self, delay_norm: f32, gain_db: f32) -> Vec2 {
        let norm_x = clamp_finite(delay_norm, 0.0, 1.0);
        let norm_y = ((clamp_finite(gain_db, MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB)
            - MODFX_MIN_GAIN_DB)
            / (MODFX_MAX_GAIN_DB - MODFX_MIN_GAIN_DB))
            .clamp(0.0, 1.0);
        let inner_x = self.plot_rect.origin.x + 8.0;
        let inner_w = (self.plot_rect.size.x - 16.0).max(20.0);
        let inner_y = self.plot_rect.origin.y + 10.0;
        let inner_h = (self.plot_rect.size.y - 20.0).max(20.0);
        Vec2::new(
            inner_x + norm_x * inner_w,
            inner_y + (1.0 - norm_y) * inner_h,
        )
    }
}

pub fn push_tap_timeline(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MultiTapDelayCanvasState,
    layout: &TapTimelineLayout,
    colors: &DelayCanvasColors,
) -> TapTimelineStats {
    let start_len = cmds.len();
    let px = layout.panel_rect.origin.x;
    let py = layout.panel_rect.origin.y;
    let pw = layout.panel_rect.size.x;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.panel_rect,
        radii: [8.0; 4],
        fill: DelayCanvasColors::draw2d(colors.panel_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(px + 12.0, py + 7.0, 220.0, 18.0),
        COPY_SECTION_TIMELINE,
        13.0,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));

    let active_count = state.taps.iter().filter(|t| t.enabled).count();
    let active_text = format_active_taps_zh(active_count, MODFX_CANVAS_TAP_COUNT);
    cmds.push(Draw2dCommand::text(
        Rect::new(px + pw - 148.0, py + 8.0, 136.0, 16.0),
        &active_text,
        10.5,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));

    let pr = layout.plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [6.0; 4],
        fill: DelayCanvasColors::draw2d(colors.meter_track_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    for (row_idx, label) in COPY_DB_TICKS.iter().enumerate() {
        let t = (row_idx as f32) / ((COPY_DB_TICKS.len() - 1) as f32);
        let y = pr.origin.y + 10.0 + t * (pr.size.y - 20.0).max(20.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pr.origin.x + 2.0, y),
            end: Vec2::new(pr.origin.x + pr.size.x - 2.0, y),
            color: DelayCanvasColors::draw2d_alpha(colors.grid_beat, 150),
            width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(px + 8.0, y - 6.0, 52.0, 13.0),
            *label,
            9.5,
            DelayCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let inner_x = pr.origin.x + 8.0;
    let inner_w = (pr.size.x - 16.0).max(20.0);
    for sub in 0..=16 {
        let frac = (sub as f32) / 16.0;
        let x = inner_x + frac * inner_w;
        let is_major = sub % 4 == 0;
        let line_color = if is_major {
            DelayCanvasColors::draw2d_alpha(colors.grid_bar, 190)
        } else {
            DelayCanvasColors::draw2d_alpha(colors.grid_subdivision, 150)
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, pr.origin.y + 2.0),
            end: Vec2::new(x, pr.origin.y + pr.size.y - 2.0),
            color: line_color,
            width: if is_major { 1.0 } else { 0.6 },
            opacity: 1.0,
        });
    }

    let x_ticks = match state.time_mode {
        CanvasTimeDisplayMode::TempoSync => &COPY_TIMELINE_SYNC_TICKS,
        CanvasTimeDisplayMode::Milliseconds => &COPY_TIMELINE_MS_TICKS,
    };
    for (idx, tick) in x_ticks.iter().enumerate() {
        let frac = (idx as f32) / ((x_ticks.len() - 1) as f32);
        let x =
            (inner_x + frac * inner_w - 18.0).clamp(pr.origin.x, pr.origin.x + pr.size.x - 56.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(x, pr.origin.y + pr.size.y + 2.0, 56.0, 13.0),
            *tick,
            9.5,
            DelayCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let mut tap_centers = [Vec2::ZERO; MODFX_CANVAS_TAP_COUNT];
    for idx in 0..MODFX_CANVAS_TAP_COUNT {
        let tap = state.taps[idx];
        tap_centers[idx] = layout.tap_handle_center(tap.delay_norm, tap.gain_db);
    }

    let mut envelope_segments = 0usize;
    let mut prev_enabled: Option<Vec2> = None;
    for idx in 0..MODFX_CANVAS_TAP_COUNT {
        if state.taps[idx].enabled {
            let pt = tap_centers[idx];
            if let Some(p0) = prev_enabled {
                cmds.push(Draw2dCommand::Line {
                    start: p0,
                    end: pt,
                    color: DelayCanvasColors::draw2d_alpha(colors.envelope_line, 200),
                    width: 1.4,
                    opacity: 1.0,
                });
                envelope_segments += 1;
            }
            prev_enabled = Some(pt);
        }
    }

    let plot_bottom = pr.origin.y + pr.size.y - 4.0;
    for idx in 0..MODFX_CANVAS_TAP_COUNT {
        let tap = state.taps[idx];
        let center = tap_centers[idx];
        let is_selected = state.selected_tap == Some(idx as u8);
        let is_hovered = state.hovered_tap == Some(idx as u8);
        let accent = colors.tap_accent(idx);
        let fill = colors.tap_fill(idx);

        let bar_w = if is_selected { 8.0 } else { 6.0 };
        let bar_h = (plot_bottom - center.y).max(4.0);
        let stem_color = if tap.enabled {
            if is_selected {
                colors.accent_primary
            } else {
                accent
            }
        } else {
            colors.meter_segment_off
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(center.x - bar_w * 0.5, center.y, bar_w, bar_h),
            radii: [3.0; 4],
            fill: DelayCanvasColors::draw2d_alpha(stem_color, if tap.enabled { 185 } else { 110 }),
            stroke: DelayCanvasColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                stem_color
            }),
            stroke_width: if is_selected { 1.1 } else { 0.6 },
            opacity: 1.0,
        });

        if tap.enabled {
            let live_norm = clamp_finite(tap.live_level, 0.0, 1.0);
            let live_h = (bar_h * live_norm).max(2.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    center.x - (bar_w - 2.0) * 0.5,
                    plot_bottom - live_h,
                    (bar_w - 2.0).max(2.0),
                    live_h,
                ),
                radii: [2.0; 4],
                fill: DelayCanvasColors::draw2d(colors.envelope_node),
                stroke: DelayCanvasColors::draw2d(colors.envelope_node),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let handle_radius = if is_selected {
            7.0
        } else if is_hovered {
            6.2
        } else {
            5.0
        };
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: handle_radius,
            fill: DelayCanvasColors::draw2d(if tap.enabled {
                if is_selected {
                    colors.accent_primary
                } else {
                    fill
                }
            } else {
                colors.card_bg
            }),
            stroke: DelayCanvasColors::draw2d(if is_selected || is_hovered {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: if is_selected { 1.8 } else { 1.1 },
            opacity: 1.0,
        });

        let en_r = layout.enable_rects[idx];
        let en_bg = if is_selected {
            colors.accent_primary
        } else if tap.enabled {
            fill
        } else {
            colors.card_bg
        };
        let en_fg = if is_selected {
            colors.best_readable_text_on(en_bg)
        } else if tap.enabled {
            colors.tap_label_on_fill(idx)
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: en_r,
            radii: [4.0; 4],
            fill: DelayCanvasColors::draw2d(en_bg),
            stroke: DelayCanvasColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: if is_selected { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        let idx_str = format!("{}", idx + 1);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                en_r.origin.x + 4.0,
                en_r.origin.y + 3.0,
                (en_r.size.x - 8.0).max(8.0),
                12.0,
            ),
            &idx_str,
            10.0,
            DelayCanvasColors::draw2d(en_fg),
        ));

        let pol_r = layout.polarity_rects[idx];
        let pol_bg = if tap.invert_polarity {
            colors.status_warning
        } else {
            colors.card_bg
        };
        let pol_fg = if tap.invert_polarity {
            colors.best_readable_text_on(pol_bg)
        } else {
            colors.text_secondary
        };
        let pol_label = if tap.invert_polarity {
            COPY_LABEL_POLARITY_INVERTED
        } else {
            COPY_LABEL_POLARITY_NORMAL
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pol_r,
            radii: [3.0; 4],
            fill: DelayCanvasColors::draw2d(pol_bg),
            stroke: DelayCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.7,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pol_r.origin.x + 4.0,
                pol_r.origin.y + 2.0,
                (pol_r.size.x - 8.0).max(8.0),
                11.0,
            ),
            pol_label,
            9.0,
            DelayCanvasColors::draw2d(pol_fg),
        ));

        let pan_r = layout.pan_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pan_r,
            radii: [4.0; 4],
            fill: DelayCanvasColors::draw2d(colors.meter_track_bg),
            stroke: DelayCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        let pan_norm = (clamp_finite(tap.pan, -1.0, 1.0) + 1.0) * 0.5;
        let dot_x = pan_r.origin.x + 3.0 + pan_norm * (pan_r.size.x - 6.0).max(4.0);
        let dot_y = pan_r.origin.y + pan_r.size.y * 0.5;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(dot_x, dot_y),
            radius: 3.0,
            fill: DelayCanvasColors::draw2d(if tap.enabled {
                accent
            } else {
                colors.text_disabled
            }),
            stroke: DelayCanvasColors::draw2d(colors.control_border),
            stroke_width: 0.5,
            opacity: 1.0,
        });
    }

    if let Some(focus_idx) = state.hovered_tap.or(state.selected_tap) {
        let idx = (focus_idx as usize).min(MODFX_CANVAS_TAP_COUNT - 1);
        let tap = state.taps[idx];
        let anchor = tap_centers[idx];
        let card_w = 216.0_f32;
        let card_h = 66.0_f32;
        let card_x = if anchor.x + 14.0 + card_w <= pr.origin.x + pr.size.x - 6.0 {
            anchor.x + 14.0
        } else {
            (anchor.x - 14.0 - card_w).max(pr.origin.x + 6.0)
        };
        let card_y = (anchor.y - card_h * 0.5)
            .clamp(pr.origin.y + 6.0, pr.origin.y + pr.size.y - card_h - 6.0);
        let card_rect = Rect::new(card_x, card_y, card_w, card_h);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: DelayCanvasColors::draw2d(colors.overlay_bg),
            stroke: DelayCanvasColors::draw2d(colors.focus_ring),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        let title = format_tap_title_zh(tap.tap_index, tap.enabled);
        let delay_str = format_tap_delay_zh(state.time_mode, tap.delay_norm, tap.delay_ms);
        let pol_full = if tap.invert_polarity {
            COPY_LABEL_POLARITY_FULL_INVERTED
        } else {
            COPY_LABEL_POLARITY_FULL_NORMAL
        };
        let gain_pan = format!(
            "{} · {} · {pol_full}",
            format_tap_gain_zh(tap.gain_db),
            format_tap_pan_zh(tap.pan),
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 8.0, card_y + 6.0, card_w - 16.0, 14.0),
            &title,
            10.5,
            DelayCanvasColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 8.0, card_y + 25.0, card_w - 16.0, 14.0),
            &delay_str,
            9.5,
            DelayCanvasColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 8.0, card_y + 44.0, card_w - 16.0, 14.0),
            &gain_pan,
            9.5,
            DelayCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    TapTimelineStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        rendered_taps: MODFX_CANVAS_TAP_COUNT,
        envelope_segments,
    }
}

#[must_use]
pub fn hit_test_tap_timeline(
    state: &MultiTapDelayCanvasState,
    layout: &TapTimelineLayout,
    x: f32,
    y: f32,
) -> Option<DelayCanvasIntent> {
    for (idx, tap) in state.taps.iter().enumerate() {
        let c = layout.tap_handle_center(tap.delay_norm, tap.gain_db);
        let dx = x - c.x;
        let dy = y - c.y;
        if dx * dx + dy * dy <= 144.0 {
            let pr = layout.plot_rect;
            let inner_x = pr.origin.x + 8.0;
            let inner_w = (pr.size.x - 16.0).max(20.0);
            let inner_y = pr.origin.y + 10.0;
            let inner_h = (pr.size.y - 20.0).max(20.0);
            let norm_x = ((x - inner_x) / inner_w).clamp(0.0, 1.0);
            let norm_y = (1.0 - ((y - inner_y) / inner_h)).clamp(0.0, 1.0);
            let gain_db = MODFX_MIN_GAIN_DB + norm_y * (MODFX_MAX_GAIN_DB - MODFX_MIN_GAIN_DB);
            return Some(DelayCanvasIntent::MoveTap {
                tap_index: idx as u8,
                delay_norm: norm_x,
                gain_db,
            });
        }
    }

    for idx in 0..MODFX_CANVAS_TAP_COUNT {
        if rect_contains(layout.enable_rects[idx], x, y) {
            return Some(DelayCanvasIntent::ToggleTapEnabled(idx as u8));
        }
        if rect_contains(layout.polarity_rects[idx], x, y) {
            return Some(DelayCanvasIntent::ToggleTapPolarity(idx as u8));
        }
        if rect_contains(layout.pan_rects[idx], x, y) {
            let r = layout.pan_rects[idx];
            let t = ((x - r.origin.x) / r.size.x.max(1.0)).clamp(0.0, 1.0);
            let pan = (t * 2.0 - 1.0).clamp(-1.0, 1.0);
            return Some(DelayCanvasIntent::SetTapPan {
                tap_index: idx as u8,
                pan,
            });
        }
    }

    if rect_contains(layout.plot_rect, x, y) {
        let mut nearest_idx = 0usize;
        let mut nearest_dist = f32::INFINITY;
        for (idx, tap) in state.taps.iter().enumerate() {
            let c = layout.tap_handle_center(tap.delay_norm, tap.gain_db);
            let d = (x - c.x).abs();
            if d < nearest_dist {
                nearest_dist = d;
                nearest_idx = idx;
            }
        }
        if nearest_dist <= 22.0 {
            return Some(DelayCanvasIntent::SelectTap(Some(nearest_idx as u8)));
        }
        return Some(DelayCanvasIntent::SelectTap(None));
    }

    None
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
