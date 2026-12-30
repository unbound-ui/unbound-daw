use std::f32::consts::FRAC_PI_2;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::adaptive_music_graph_ui::copy::{
    COPY_CUE_CUSTOM, COPY_CUE_ENTRY, COPY_CUE_EXIT, COPY_EMPTY_LAYERS_HINT, COPY_LANE_DEST,
    COPY_LANE_SOURCE, COPY_LAYERS_HEADING, COPY_MUTE_SHORT, COPY_PREVIEW_HEADING, COPY_SOLO_SHORT,
    COPY_ZONE_CROSSFADE, COPY_ZONE_POST_EXIT, COPY_ZONE_PRE_ENTRY, format_gain_db,
    format_layers_summary,
};
use crate::views::adaptive_music_graph_ui::state::{
    ADAPTIVE_TRANSITION_PREVIEW_MAX_PRIMITIVES, AdaptiveMusicGraphLayout,
    AdaptiveMusicGraphUiState, MAX_VISIBLE_VERTICAL_LAYERS, VerticalLayerMeterVm,
};
use crate::views::adaptive_music_graph_ui::theme_bridge::AdaptiveGraphColors;

const FADE_CURVE_SAMPLES: usize = 16;
const METER_SEGMENTS: usize = 12;

pub fn push_transition_preview_commands(
    state: &AdaptiveMusicGraphUiState,
    layout: &AdaptiveMusicGraphLayout,
    colors: &AdaptiveGraphColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.preview_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.panel_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 220.0, 18.0),
        COPY_PREVIEW_HEADING,
        12.5,
        AdaptiveGraphColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 160.0,
            panel.origin.y + 10.0,
            148.0,
            14.0,
        ),
        COPY_ZONE_CROSSFADE,
        10.0,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));

    push_timeline_lanes(state, layout, colors, cmds);
    push_vertical_layer_meters(state, layout, colors, cmds, start_len);

    cmds.len() - start_len
}

fn clamp_norm(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

fn push_timeline_lanes(
    state: &AdaptiveMusicGraphUiState,
    layout: &AdaptiveMusicGraphLayout,
    colors: &AdaptiveGraphColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let track = layout.timeline_track_rect();
    let entry_norm = clamp_norm(state.preview_entry_cue_norm, 0.16).clamp(0.05, 0.85);
    let exit_norm = clamp_norm(state.preview_exit_cue_norm, 0.68).clamp(entry_norm + 0.08, 0.95);
    let playhead_norm = clamp_norm(state.preview_playhead_norm, 0.5);
    let custom_norm = (entry_norm + exit_norm) * 0.5;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [6.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.plot_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for i in 1..16usize {
        let t = i as f32 / 16.0;
        let x = track.origin.x + t * track.size.x;
        let is_bar = i % 4 == 0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, track.origin.y + 1.0),
            end: Vec2::new(x, track.origin.y + track.size.y - 1.0),
            color: AdaptiveGraphColors::draw2d(if is_bar {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            width: if is_bar { 1.2 } else { 0.8 },
            opacity: if is_bar { 0.45 } else { 0.25 },
        });
    }

    let lane_gap = 6.0;
    let lane_h = ((track.size.y - 18.0 - lane_gap) * 0.5).max(18.0);
    let src_y = track.origin.y + 9.0;
    let dst_y = src_y + lane_h + lane_gap;
    let label_x = layout.timeline_rect.origin.x + 2.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(label_x, src_y + (lane_h - 14.0) * 0.5, 68.0, 14.0),
        COPY_LANE_SOURCE,
        10.5,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(label_x, dst_y + (lane_h - 14.0) * 0.5, 68.0, 14.0),
        COPY_LANE_DEST,
        10.5,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));

    let entry_x = track.origin.x + entry_norm * track.size.x;
    let exit_x = track.origin.x + exit_norm * track.size.x;
    let src_post_end_x = (exit_x + track.size.x * 0.16).min(track.origin.x + track.size.x - 4.0);
    let dst_pre_start_x = (exit_x - track.size.x * 0.14).max(track.origin.x + 4.0);
    let dst_end_x = track.origin.x + track.size.x - 4.0;

    let src_body_rect = Rect::new(
        track.origin.x + 4.0,
        src_y,
        (exit_x - (track.origin.x + 4.0)).max(12.0),
        lane_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: src_body_rect,
        radii: [4.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.soft_tint(
            colors.plot_bg,
            colors.source_lane_fill,
            0.32,
        )),
        stroke: AdaptiveGraphColors::draw2d(colors.source_lane_fill),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let src_tail_w = (src_post_end_x - exit_x).max(8.0);
    let src_tail_rect = Rect::new(exit_x, src_y, src_tail_w, lane_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: src_tail_rect,
        radii: [0.0, 4.0, 4.0, 0.0],
        fill: AdaptiveGraphColors::draw2d(colors.soft_tint(
            colors.plot_bg,
            colors.source_lane_fill,
            0.14,
        )),
        stroke: AdaptiveGraphColors::draw2d(colors.source_lane_fill),
        stroke_width: 1.0,
        opacity: 0.9,
    });

    let mut fade_out_pts = Vec::with_capacity(FADE_CURVE_SAMPLES + 1);
    for i in 0..=FADE_CURVE_SAMPLES {
        let u = i as f32 / FADE_CURVE_SAMPLES as f32;
        let gain = (u * FRAC_PI_2).cos();
        fade_out_pts.push(Vec2::new(
            src_tail_rect.origin.x + u * src_tail_rect.size.x,
            src_tail_rect.origin.y + (1.0 - gain) * (src_tail_rect.size.y - 2.0) + 1.0,
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: fade_out_pts,
        color: AdaptiveGraphColors::draw2d(colors.source_lane_fill),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            src_tail_rect.origin.x + 6.0,
            src_tail_rect.origin.y + (lane_h - 12.0) * 0.5,
            (src_tail_rect.size.x - 10.0).max(40.0),
            12.0,
        ),
        COPY_ZONE_POST_EXIT,
        9.0,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));

    let dst_pre_w = (exit_x - dst_pre_start_x).max(8.0);
    let dst_pre_rect = Rect::new(dst_pre_start_x, dst_y, dst_pre_w, lane_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: dst_pre_rect,
        radii: [4.0, 0.0, 0.0, 4.0],
        fill: AdaptiveGraphColors::draw2d(colors.soft_tint(
            colors.plot_bg,
            colors.dest_lane_fill,
            0.14,
        )),
        stroke: AdaptiveGraphColors::draw2d(colors.dest_lane_fill),
        stroke_width: 1.0,
        opacity: 0.9,
    });

    let mut fade_in_pts = Vec::with_capacity(FADE_CURVE_SAMPLES + 1);
    for i in 0..=FADE_CURVE_SAMPLES {
        let u = i as f32 / FADE_CURVE_SAMPLES as f32;
        let gain = (u * FRAC_PI_2).sin();
        fade_in_pts.push(Vec2::new(
            dst_pre_rect.origin.x + u * dst_pre_rect.size.x,
            dst_pre_rect.origin.y + (1.0 - gain) * (dst_pre_rect.size.y - 2.0) + 1.0,
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: fade_in_pts,
        color: AdaptiveGraphColors::draw2d(colors.dest_lane_fill),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            dst_pre_rect.origin.x + 6.0,
            dst_pre_rect.origin.y + (lane_h - 12.0) * 0.5,
            (dst_pre_rect.size.x - 10.0).max(36.0),
            12.0,
        ),
        COPY_ZONE_PRE_ENTRY,
        9.0,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));

    let dst_body_rect = Rect::new(exit_x, dst_y, (dst_end_x - exit_x).max(16.0), lane_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: dst_body_rect,
        radii: [0.0, 4.0, 4.0, 0.0],
        fill: AdaptiveGraphColors::draw2d(colors.soft_tint(
            colors.plot_bg,
            colors.dest_lane_fill,
            0.32,
        )),
        stroke: AdaptiveGraphColors::draw2d(colors.dest_lane_fill),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    if state.preview_crossfade_norm.is_some() {
        let overlap_rect = Rect::new(
            dst_pre_start_x,
            track.origin.y + 4.0,
            (src_post_end_x - dst_pre_start_x).max(12.0),
            track.size.y - 8.0,
        );
        cmds.push(Draw2dCommand::Rect {
            rect: overlap_rect,
            fill: AdaptiveGraphColors::draw2d(colors.selection_fill),
            stroke: AdaptiveGraphColors::draw2d(colors.selection_border),
            stroke_width: 1.0,
            opacity: 0.25,
        });
    }

    push_cue_marker(
        cmds,
        entry_x,
        track.origin.y,
        track.size.y,
        colors.status_success,
        COPY_CUE_ENTRY,
        colors,
    );
    push_cue_marker(
        cmds,
        custom_norm * track.size.x + track.origin.x,
        track.origin.y,
        track.size.y,
        colors.bridge_accent,
        COPY_CUE_CUSTOM,
        colors,
    );
    push_cue_marker(
        cmds,
        exit_x,
        track.origin.y,
        track.size.y,
        colors.status_warning,
        COPY_CUE_EXIT,
        colors,
    );

    let ph_x = track.origin.x + playhead_norm * track.size.x;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ph_x, track.origin.y - 4.0),
        end: Vec2::new(ph_x, track.origin.y + track.size.y + 2.0),
        color: AdaptiveGraphColors::draw2d(colors.playhead),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::FillPolygon {
        points: vec![
            Vec2::new(ph_x - 5.0, track.origin.y - 6.0),
            Vec2::new(ph_x + 5.0, track.origin.y - 6.0),
            Vec2::new(ph_x, track.origin.y + 1.0),
        ],
        color: colors.playhead.to_rgba_array(),
        opacity: 1.0,
    });
}

fn push_cue_marker(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    height: f32,
    color: crate::views::studio_theme::palette::Rgba8,
    label: &str,
    colors: &AdaptiveGraphColors,
) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x, y),
        end: Vec2::new(x, y + height),
        color: AdaptiveGraphColors::draw2d(color),
        width: 1.6,
        opacity: 0.95,
    });
    let flag_rect = Rect::new(x - 28.0, y - 15.0, 56.0, 14.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: flag_rect,
        radii: [3.0; 4],
        fill: AdaptiveGraphColors::draw2d(color),
        stroke: AdaptiveGraphColors::draw2d(color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            flag_rect.origin.x + 2.0,
            flag_rect.origin.y + 0.5,
            52.0,
            12.0,
        ),
        label,
        8.5,
        AdaptiveGraphColors::draw2d(colors.text_on_accent),
    ));
}

fn push_vertical_layer_meters(
    state: &AdaptiveMusicGraphUiState,
    layout: &AdaptiveMusicGraphLayout,
    colors: &AdaptiveGraphColors,
    cmds: &mut Vec<Draw2dCommand>,
    section_start: usize,
) {
    let meters = layout.meters_rect;
    let visible_count = state.layers.len().min(MAX_VISIBLE_VERTICAL_LAYERS);

    cmds.push(Draw2dCommand::text(
        Rect::new(meters.origin.x, meters.origin.y + 2.0, 180.0, 16.0),
        COPY_LAYERS_HEADING,
        11.5,
        AdaptiveGraphColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            meters.origin.x + meters.size.x - 120.0,
            meters.origin.y + 3.0,
            118.0,
            14.0,
        ),
        format_layers_summary(visible_count, state.layers.len()),
        10.0,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));

    if visible_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                meters.origin.x + 12.0,
                meters.origin.y + 36.0,
                (meters.size.x - 24.0).max(100.0),
                18.0,
            ),
            COPY_EMPTY_LAYERS_HINT,
            11.5,
            AdaptiveGraphColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, layer) in state
        .layers
        .iter()
        .take(MAX_VISIBLE_VERTICAL_LAYERS)
        .enumerate()
    {
        if cmds.len() - section_start + 22 > ADAPTIVE_TRANSITION_PREVIEW_MAX_PRIMITIVES {
            break;
        }
        let row_rect = layout.layer_row_rect(idx);
        push_layer_meter_row(cmds, idx, layer, row_rect, layout, colors);
    }
}

fn push_layer_meter_row(
    cmds: &mut Vec<Draw2dCommand>,
    idx: usize,
    layer: &VerticalLayerMeterVm,
    row_rect: Rect,
    layout: &AdaptiveMusicGraphLayout,
    colors: &AdaptiveGraphColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: row_rect,
        radii: [5.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.card_bg),
        stroke: AdaptiveGraphColors::draw2d(if layer.soloed {
            colors.status_warning
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: if layer.muted { 0.65 } else { 1.0 },
    });

    let accent = colors.track_accent(idx);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            row_rect.origin.x + 10.0,
            row_rect.origin.y + row_rect.size.y * 0.5,
        ),
        radius: 3.5,
        fill: AdaptiveGraphColors::draw2d(accent),
        stroke: AdaptiveGraphColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let name_w = if row_rect.size.x >= 500.0 {
        112.0
    } else {
        94.0
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            row_rect.origin.x + 18.0,
            row_rect.origin.y + (row_rect.size.y - 14.0) * 0.5,
            name_w,
            14.0,
        ),
        layer.name_zh.as_str(),
        10.5,
        AdaptiveGraphColors::draw2d(if layer.muted {
            colors.text_disabled
        } else {
            colors.text_primary
        }),
    ));

    let mute_rect = layout.layer_mute_rect(row_rect);
    let solo_rect = layout.layer_solo_rect(row_rect);

    let bar_x = row_rect.origin.x + 22.0 + name_w;
    let bar_right = mute_rect.origin.x - 10.0;
    let bar_w = (bar_right - bar_x).max(40.0);
    let bar_h = (row_rect.size.y * 0.42).clamp(6.0, 11.0);
    let bar_y = row_rect.origin.y + (row_rect.size.y - bar_h) * 0.5;
    let bar_rect = Rect::new(bar_x, bar_y, bar_w, bar_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [3.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.meter_track_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let rms = if layer.muted {
        0.0
    } else {
        clamp_norm(layer.rms_norm, 0.0)
    };
    let lit_segments = (rms * METER_SEGMENTS as f32).round() as usize;
    let seg_gap = 2.0;
    let seg_w =
        ((bar_w - 4.0 - seg_gap * (METER_SEGMENTS as f32 - 1.0)) / METER_SEGMENTS as f32).max(2.0);
    for s in 0..METER_SEGMENTS {
        let sx = bar_rect.origin.x + 2.0 + s as f32 * (seg_w + seg_gap);
        let level_frac = (s + 1) as f32 / METER_SEGMENTS as f32;
        let seg_color = if s < lit_segments {
            colors.meter_color(level_frac)
        } else {
            colors.meter_segment_off
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sx, bar_rect.origin.y + 1.5, seg_w, (bar_h - 3.0).max(2.0)),
            fill: AdaptiveGraphColors::draw2d(seg_color),
            stroke: AdaptiveGraphColors::draw2d(seg_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    if rms > 0.02 {
        let peak_x = bar_rect.origin.x + 2.0 + rms * (bar_rect.size.x - 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(peak_x, bar_rect.origin.y),
            end: Vec2::new(peak_x, bar_rect.origin.y + bar_rect.size.y),
            color: AdaptiveGraphColors::draw2d(colors.meter_peak_hold),
            width: 1.5,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: mute_rect,
        radii: [4.0; 4],
        fill: AdaptiveGraphColors::draw2d(if layer.muted {
            colors.status_error
        } else {
            colors.panel_bg
        }),
        stroke: AdaptiveGraphColors::draw2d(if layer.muted {
            colors.status_error
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mute_rect.origin.x + 2.0,
            mute_rect.origin.y + (mute_rect.size.y - 12.0) * 0.5,
            (mute_rect.size.x - 4.0).max(10.0),
            12.0,
        ),
        COPY_MUTE_SHORT,
        9.5,
        AdaptiveGraphColors::draw2d(if layer.muted {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: solo_rect,
        radii: [4.0; 4],
        fill: AdaptiveGraphColors::draw2d(if layer.soloed {
            colors.status_warning
        } else {
            colors.panel_bg
        }),
        stroke: AdaptiveGraphColors::draw2d(if layer.soloed {
            colors.status_warning
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            solo_rect.origin.x + 2.0,
            solo_rect.origin.y + (solo_rect.size.y - 12.0) * 0.5,
            (solo_rect.size.x - 4.0).max(10.0),
            12.0,
        ),
        COPY_SOLO_SHORT,
        9.5,
        AdaptiveGraphColors::draw2d(if layer.soloed {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            row_rect.origin.x + row_rect.size.x - 56.0,
            row_rect.origin.y + (row_rect.size.y - 13.0) * 0.5,
            52.0,
            13.0,
        ),
        format_gain_db(layer.effective_gain_db, layer.muted),
        9.5,
        AdaptiveGraphColors::draw2d(if layer.muted {
            colors.text_disabled
        } else {
            colors.text_secondary
        }),
    ));
}
