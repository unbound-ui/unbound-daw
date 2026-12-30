use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foley_timeline_canvas_ui::copy::{
    COPY_AUDITION_COMPOSITE, COPY_BTN_ALIGN_SHORT, COPY_BTN_LOCK_SHORT, COPY_BTN_MUTE_SHORT,
    COPY_BTN_POLARITY_SHORT, COPY_BTN_SOLO_SHORT, COPY_CANVAS_TITLE, COPY_SYNC_ANCHOR_LABEL,
    COPY_TRANSIENT_SNAP_OFF, COPY_TRANSIENT_SNAP_ON, format_gain_db_readout,
    format_offset_ms_readout, format_tick_ms_label,
};
use crate::views::foley_timeline_canvas_ui::state::{
    FOLEY_LAYER_COUNT, FOLEY_WAVEFORM_PEAK_COUNT, FoleyTimelineCanvasState,
    FoleyTimelineLayoutMetrics, sanitize_finite,
};
use crate::views::foley_timeline_canvas_ui::theme_bridge::FoleyTimelineColors;

pub const MAX_RULER_PRIMITIVES: usize = 110;
pub const MAX_LAYERS_PRIMITIVES: usize = 880;
const RULER_TICK_COUNT: usize = 7;

pub fn push_ruler_and_anchor_commands(
    state: &FoleyTimelineCanvasState,
    metrics: &FoleyTimelineLayoutMetrics,
    colors: &FoleyTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.canvas_bg),
        stroke: FoleyTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.ruler_rect,
        radii: [8.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.card_bg),
        stroke: FoleyTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.ruler_rect.origin.x + 8.0,
            metrics.ruler_rect.origin.y + 3.0,
            metrics.header_width - 12.0,
            14.0,
        ),
        COPY_CANVAS_TITLE,
        11.0,
        FoleyTimelineColors::draw2d(colors.text_primary),
    ));

    let snap_fill = if state.transient_snap_enabled {
        colors.accent_primary
    } else {
        colors.panel_bg
    };
    let snap_text_color = if state.transient_snap_enabled {
        colors.text_on_accent
    } else {
        colors.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.snap_btn_rect,
        radii: [4.0; 4],
        fill: FoleyTimelineColors::draw2d(snap_fill),
        stroke: FoleyTimelineColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.snap_btn_rect.origin.x + 6.0,
            metrics.snap_btn_rect.origin.y + 3.0,
            metrics.snap_btn_rect.size.x - 12.0,
            14.0,
        ),
        if state.transient_snap_enabled {
            COPY_TRANSIENT_SNAP_ON
        } else {
            COPY_TRANSIENT_SNAP_OFF
        },
        9.5,
        FoleyTimelineColors::draw2d(snap_text_color),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.audition_btn_rect,
        radii: [4.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.accent_soft),
        stroke: FoleyTimelineColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.audition_btn_rect.origin.x + 6.0,
            metrics.audition_btn_rect.origin.y + 3.0,
            metrics.audition_btn_rect.size.x - 12.0,
            14.0,
        ),
        COPY_AUDITION_COMPOSITE,
        9.5,
        FoleyTimelineColors::draw2d(colors.text_primary),
    ));

    let (win_start, win_span) = state.valid_time_window();
    let grid_bottom = metrics.composite_rect.origin.y - 4.0;
    for tick_idx in 0..RULER_TICK_COUNT {
        let frac = tick_idx as f32 / (RULER_TICK_COUNT - 1) as f32;
        let ms = win_start + frac * win_span;
        let x = metrics.timeline_x + frac * metrics.timeline_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, metrics.ruler_rect.origin.y + 24.0),
            end: Vec2::new(x, metrics.ruler_rect.origin.y + metrics.ruler_rect.size.y),
            color: FoleyTimelineColors::draw2d(colors.grid_major),
            width: 1.0,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, metrics.lanes_top),
            end: Vec2::new(x, grid_bottom),
            color: FoleyTimelineColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.45,
        });
        let label_x = (x + 3.0).min(metrics.timeline_x + metrics.timeline_w - 58.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, metrics.ruler_rect.origin.y + 6.0, 56.0, 14.0),
            format_tick_ms_label(ms),
            9.0,
            FoleyTimelineColors::draw2d(colors.text_secondary),
        ));
    }

    let anchor_x = metrics
        .ms_to_x(state, state.anchor_ms)
        .clamp(metrics.timeline_x, metrics.timeline_x + metrics.timeline_w);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(anchor_x, metrics.ruler_rect.origin.y + 20.0),
        end: Vec2::new(anchor_x, grid_bottom),
        color: FoleyTimelineColors::draw2d(colors.sync_anchor),
        width: 1.8,
        opacity: 0.95,
    });
    let anchor_badge_x = (anchor_x - 28.0).clamp(
        metrics.timeline_x,
        metrics.timeline_x + metrics.timeline_w - 56.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            anchor_badge_x,
            metrics.ruler_rect.origin.y + 22.0,
            56.0,
            16.0,
        ),
        radii: [3.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.sync_anchor),
        stroke: FoleyTimelineColors::draw2d(colors.canvas_bg),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            anchor_badge_x + 4.0,
            metrics.ruler_rect.origin.y + 24.0,
            48.0,
            12.0,
        ),
        COPY_SYNC_ANCHOR_LABEL,
        8.5,
        FoleyTimelineColors::draw2d(colors.text_on_accent),
    ));

    if let Some(playhead_ms) = state.playhead_ms {
        let px = metrics.ms_to_x(state, playhead_ms);
        if px >= metrics.timeline_x && px <= metrics.timeline_x + metrics.timeline_w {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(px, metrics.ruler_rect.origin.y + 4.0),
                end: Vec2::new(px, grid_bottom),
                color: FoleyTimelineColors::draw2d(colors.playhead),
                width: 1.5,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(px, metrics.ruler_rect.origin.y + 8.0),
                radius: 3.5,
                fill: FoleyTimelineColors::draw2d(colors.playhead),
                stroke: FoleyTimelineColors::draw2d(colors.canvas_bg),
                stroke_width: 0.75,
                opacity: 1.0,
            });
        }
    }

    cmds.len() - start_len
}

pub fn push_layer_lanes_commands(
    state: &FoleyTimelineCanvasState,
    metrics: &FoleyTimelineLayoutMetrics,
    colors: &FoleyTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    for lane_idx in 0..FOLEY_LAYER_COUNT {
        let lane = &state.layers[lane_idx];
        let geom = metrics.lanes[lane_idx];
        let accent = colors.layer_accent(lane_idx);
        let selected = state.selected_layer_index as usize == lane_idx;
        let audible = state.is_layer_audible(lane_idx);

        let row_fill = if selected {
            colors.lane_selected_bg
        } else if lane_idx % 2 == 0 {
            colors.lane_bg_even
        } else {
            colors.lane_bg_odd
        };
        let row_stroke = if selected {
            colors.focus_ring
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: geom.row_rect,
            radii: [6.0; 4],
            fill: FoleyTimelineColors::draw2d(row_fill),
            stroke: FoleyTimelineColors::draw2d(row_stroke),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                geom.header_rect.origin.x + 1.0,
                geom.header_rect.origin.y + 3.0,
                4.0,
                (geom.header_rect.size.y - 6.0).max(8.0),
            ),
            radii: [2.0; 4],
            fill: FoleyTimelineColors::draw2d(accent),
            stroke: FoleyTimelineColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: if audible { 1.0 } else { 0.4 },
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.header_rect.origin.x + 9.0,
                geom.header_rect.origin.y + 4.0,
                geom.header_rect.size.x - 66.0,
                14.0,
            ),
            lane.role_label_zh.as_str(),
            10.5,
            FoleyTimelineColors::draw2d(if audible {
                colors.text_primary
            } else {
                colors.text_disabled
            }),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.header_rect.origin.x + geom.header_rect.size.x - 62.0,
                geom.header_rect.origin.y + 4.0,
                58.0,
                14.0,
            ),
            format_offset_ms_readout(lane.offset_ms),
            9.0,
            FoleyTimelineColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.header_rect.origin.x + 9.0,
                geom.header_rect.origin.y + 18.0,
                geom.header_rect.size.x - 64.0,
                13.0,
            ),
            lane.asset_name_zh.as_str(),
            9.0,
            FoleyTimelineColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.header_rect.origin.x + geom.header_rect.size.x - 58.0,
                geom.header_rect.origin.y + 18.0,
                54.0,
                13.0,
            ),
            format_gain_db_readout(lane.gain_db),
            8.5,
            FoleyTimelineColors::draw2d(colors.text_secondary),
        ));

        push_control_pill(
            cmds,
            geom.solo_btn,
            COPY_BTN_SOLO_SHORT,
            lane.soloed,
            colors.solo_active,
            colors,
        );
        push_control_pill(
            cmds,
            geom.mute_btn,
            COPY_BTN_MUTE_SHORT,
            lane.muted,
            colors.mute_active,
            colors,
        );
        push_control_pill(
            cmds,
            geom.polarity_btn,
            COPY_BTN_POLARITY_SHORT,
            lane.polarity_invert,
            colors.polarity_active,
            colors,
        );
        push_control_pill(
            cmds,
            geom.align_btn,
            COPY_BTN_ALIGN_SHORT,
            false,
            colors.accent_primary,
            colors,
        );

        if lane.seed_locked {
            let lock_rect = Rect::new(
                geom.align_btn.origin.x + 26.0,
                geom.align_btn.origin.y,
                22.0,
                geom.align_btn.size.y,
            );
            push_control_pill(
                cmds,
                lock_rect,
                COPY_BTN_LOCK_SHORT,
                true,
                colors.lock_active,
                colors,
            );
        }

        let meter_x = geom.header_rect.origin.x + geom.header_rect.size.x - 42.0;
        let meter_y = geom.align_btn.origin.y + 6.0;
        let meter_w = 34.0;
        let meter_h = 6.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x, meter_y, meter_w, meter_h),
            radii: [3.0; 4],
            fill: FoleyTimelineColors::draw2d(colors.meter_bg),
            stroke: FoleyTimelineColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let peak_norm = sanitize_finite(lane.peak_level_norm, 0.0).clamp(0.0, 1.0);
        let fill_w = (meter_w * peak_norm).max(2.0);
        let meter_color = if peak_norm > 0.92 {
            colors.meter_hot
        } else if peak_norm > 0.78 {
            colors.meter_warn
        } else {
            colors.meter_safe
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x, meter_y, fill_w, meter_h),
            radii: [3.0; 4],
            fill: FoleyTimelineColors::draw2d(meter_color),
            stroke: FoleyTimelineColors::draw2d(meter_color),
            stroke_width: 0.0,
            opacity: if audible { 0.95 } else { 0.35 },
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: geom.timeline_rect,
            radii: [5.0; 4],
            fill: FoleyTimelineColors::draw2d(colors.canvas_bg),
            stroke: FoleyTimelineColors::draw2d(colors.border_subtle),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        let center_y = geom.timeline_rect.origin.y + geom.timeline_rect.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(geom.timeline_rect.origin.x + 2.0, center_y),
            end: Vec2::new(
                geom.timeline_rect.origin.x + geom.timeline_rect.size.x - 2.0,
                center_y,
            ),
            color: FoleyTimelineColors::draw2d(colors.grid_minor),
            width: 0.75,
            opacity: 0.55,
        });

        let clip = metrics.clip_rect(state, lane_idx);
        let clip_opacity = if audible { 1.0 } else { 0.38 };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clip,
            radii: [5.0; 4],
            fill: FoleyTimelineColors::draw2d(colors.card_bg),
            stroke: FoleyTimelineColors::draw2d(accent),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: clip_opacity,
        });

        let wave_cy = clip.origin.y + clip.size.y * 0.5;
        let max_half_h = (clip.size.y * 0.42).max(4.0);
        let step_x = clip.size.x / FOLEY_WAVEFORM_PEAK_COUNT as f32;
        let sign_flip = if lane.polarity_invert {
            -1.0_f32
        } else {
            1.0_f32
        };
        for (bin, &raw_peak) in lane.waveform_peaks.iter().enumerate() {
            let p = sanitize_finite(raw_peak, 0.0).clamp(0.02, 1.0);
            let x = clip.origin.x + (bin as f32 + 0.5) * step_x;
            let half_h = (p * max_half_h).max(1.2);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, wave_cy - half_h * sign_flip),
                end: Vec2::new(x, wave_cy + half_h * sign_flip),
                color: FoleyTimelineColors::draw2d(accent),
                width: (step_x * 0.65).clamp(1.2, 3.2),
                opacity: if audible { 0.88 } else { 0.32 },
            });
        }

        let fade_in_handle = metrics.fade_in_handle_rect(state, lane_idx);
        let fade_in_cx = fade_in_handle.origin.x + fade_in_handle.size.x * 0.5;
        let fade_in_cy = fade_in_handle.origin.y + fade_in_handle.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(clip.origin.x, clip.origin.y + clip.size.y),
            end: Vec2::new(fade_in_cx, clip.origin.y),
            color: FoleyTimelineColors::draw2d(colors.fade_ramp),
            width: 1.5,
            opacity: clip_opacity,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(fade_in_cx, fade_in_cy),
            radius: 3.5,
            fill: FoleyTimelineColors::draw2d(colors.fade_handle),
            stroke: FoleyTimelineColors::draw2d(colors.canvas_bg),
            stroke_width: 1.0,
            opacity: clip_opacity,
        });

        let fade_out_handle = metrics.fade_out_handle_rect(state, lane_idx);
        let fade_out_cx = fade_out_handle.origin.x + fade_out_handle.size.x * 0.5;
        let fade_out_cy = fade_out_handle.origin.y + fade_out_handle.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fade_out_cx, clip.origin.y),
            end: Vec2::new(clip.origin.x + clip.size.x, clip.origin.y + clip.size.y),
            color: FoleyTimelineColors::draw2d(colors.fade_ramp),
            width: 1.5,
            opacity: clip_opacity,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(fade_out_cx, fade_out_cy),
            radius: 3.5,
            fill: FoleyTimelineColors::draw2d(colors.fade_handle),
            stroke: FoleyTimelineColors::draw2d(colors.canvas_bg),
            stroke_width: 1.0,
            opacity: clip_opacity,
        });
    }

    cmds.len() - start_len
}

fn push_control_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_color: crate::views::studio_theme::palette::Rgba8,
    colors: &FoleyTimelineColors,
) {
    let fill = if active { active_color } else { colors.card_bg };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [3.0; 4],
        fill: FoleyTimelineColors::draw2d(fill),
        stroke: FoleyTimelineColors::draw2d(colors.border_strong),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 5.0,
            rect.origin.y + 2.0,
            rect.size.x - 8.0,
            14.0,
        ),
        label,
        9.0,
        FoleyTimelineColors::draw2d(text_color),
    ));
}
