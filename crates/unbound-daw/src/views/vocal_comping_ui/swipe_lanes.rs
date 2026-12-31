use std::f32::consts::FRAC_PI_2;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocal_comping_ui::copy::{
    COPY_COMP_TRACK_LABEL, COPY_EMPTY_LANES, format_lane_label,
};
use crate::views::vocal_comping_ui::model::{
    Draw2dList, MAX_VISIBLE_CROSSFADES, MAX_VISIBLE_TAKE_LANES, VocalCompingCanvasInput,
    VocalCompingLayout, VocalCompingRenderStats, sanitize_ratio,
};
use crate::views::vocal_comping_ui::palette::VocalCompingPalette;

const MAX_WAVEFORM_PEAKS_PER_LANE: usize = 24;
const CROSSFADE_CURVE_SEGMENTS: usize = 6;

#[must_use]
pub fn equal_power_fade_out(u: f32) -> f32 {
    (FRAC_PI_2 * sanitize_ratio(u)).cos()
}

#[must_use]
pub fn equal_power_fade_in(u: f32) -> f32 {
    (FRAC_PI_2 * sanitize_ratio(u)).sin()
}

pub fn draw_comp_track(
    input: &VocalCompingCanvasInput,
    layout: &VocalCompingLayout,
    palette: &VocalCompingPalette,
    list: &mut Draw2dList,
    stats: &mut VocalCompingRenderStats,
) {
    let r = layout.comp_track_rect;
    let _ = list.push_checked(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [5.0; 4],
        fill: VocalCompingPalette::draw2d(palette.comp_track_bg),
        stroke: VocalCompingPalette::draw2d(palette.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(
            r.origin.x + 8.0,
            r.origin.y + 8.0,
            layout.track_header_width - 12.0,
            18.0,
        ),
        COPY_COMP_TRACK_LABEL.to_owned(),
        11.0,
        VocalCompingPalette::draw2d(palette.text_primary),
    ));
    let _ = list.push_checked(Draw2dCommand::Line {
        start: Vec2::new(layout.timeline_x - 3.0, r.origin.y + 2.0),
        end: Vec2::new(layout.timeline_x - 3.0, r.origin.y + r.size.y - 2.0),
        color: VocalCompingPalette::draw2d(palette.border_subtle),
        width: 1.0,
        opacity: 1.0,
    });

    for region in input.active_regions.iter().take(MAX_VISIBLE_CROSSFADES) {
        let start_r = sanitize_ratio(region.start_ratio);
        let end_r = sanitize_ratio(region.end_ratio);
        if end_r <= start_r {
            continue;
        }
        let x0 = layout.ratio_to_x(start_r);
        let x1 = layout.ratio_to_x(end_r);
        let seg_w = (x1 - x0).max(2.0);
        let seg_rect = Rect::new(x0, r.origin.y + 4.0, seg_w, (r.size.y - 8.0).max(8.0));
        let accent = palette.lane_accent(region.take_lane_index);

        if !list.push_checked(Draw2dCommand::RoundedRect {
            rect: seg_rect,
            radii: [3.0; 4],
            fill: VocalCompingPalette::draw2d(accent),
            stroke: VocalCompingPalette::draw2d(palette.border_subtle),
            stroke_width: 0.75,
            opacity: 0.85,
        }) {
            stats.truncated_by_budget = true;
            return;
        }
        stats.rendered_regions = stats.rendered_regions.saturating_add(1);

        if region.left_fade_ratio > 0.001 || region.right_fade_ratio > 0.001 {
            let fade_span = (seg_w * 0.25).clamp(4.0, 22.0);
            let seam_x = seg_rect.origin.x;
            let top_y = seg_rect.origin.y + 2.0;
            let bot_y = seg_rect.origin.y + seg_rect.size.y - 2.0;

            let mut fade_in_pts = Vec::with_capacity(CROSSFADE_CURVE_SEGMENTS + 1);
            let mut fade_out_pts = Vec::with_capacity(CROSSFADE_CURVE_SEGMENTS + 1);
            for step in 0..=CROSSFADE_CURVE_SEGMENTS {
                let u = step as f32 / CROSSFADE_CURVE_SEGMENTS as f32;
                let px = (seam_x - fade_span * 0.5 + u * fade_span).max(layout.timeline_x);
                let in_y = bot_y - equal_power_fade_in(u) * (bot_y - top_y);
                let out_y = bot_y - equal_power_fade_out(u) * (bot_y - top_y);
                fade_in_pts.push(Vec2::new(px, in_y));
                fade_out_pts.push(Vec2::new(px, out_y));
            }

            if !list.push_checked(Draw2dCommand::Polyline {
                points: fade_in_pts,
                color: VocalCompingPalette::draw2d(palette.crossfade_curve),
                width: 1.25,
                closed: false,
            }) {
                stats.truncated_by_budget = true;
                return;
            }
            if !list.push_checked(Draw2dCommand::Polyline {
                points: fade_out_pts,
                color: VocalCompingPalette::draw2d(palette.crossfade_seam),
                width: 1.1,
                closed: false,
            }) {
                stats.truncated_by_budget = true;
                return;
            }
            if !list.push_checked(Draw2dCommand::Line {
                start: Vec2::new(seam_x, seg_rect.origin.y),
                end: Vec2::new(seam_x, seg_rect.origin.y + seg_rect.size.y),
                color: VocalCompingPalette::draw2d(palette.crossfade_seam),
                width: 1.0,
                opacity: 0.9,
            }) {
                stats.truncated_by_budget = true;
                return;
            }
            stats.rendered_crossfades = stats.rendered_crossfades.saturating_add(1);
        }
    }
}

pub fn draw_take_lanes(
    input: &VocalCompingCanvasInput,
    layout: &VocalCompingLayout,
    palette: &VocalCompingPalette,
    list: &mut Draw2dList,
    stats: &mut VocalCompingRenderStats,
) {
    let area = layout.lanes_area_rect;
    let _ = list.push_checked(Draw2dCommand::RoundedRect {
        rect: area,
        radii: [5.0; 4],
        fill: VocalCompingPalette::draw2d(palette.canvas_bg),
        stroke: VocalCompingPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if input.take_lanes.is_empty() {
        let _ = list.push_checked(Draw2dCommand::text(
            Rect::new(
                area.origin.x + 12.0,
                area.origin.y + 12.0,
                area.size.x - 24.0,
                20.0,
            ),
            COPY_EMPTY_LANES.to_owned(),
            12.0,
            VocalCompingPalette::draw2d(palette.text_secondary),
        ));
        return;
    }

    for (vis_idx, lane) in input
        .take_lanes
        .iter()
        .take(MAX_VISIBLE_TAKE_LANES)
        .enumerate()
    {
        let r = layout.lane_rect(vis_idx);
        let bg = if vis_idx % 2 == 0 {
            palette.lane_even_bg
        } else {
            palette.lane_odd_bg
        };
        let accent = palette.lane_accent(lane.lane_index);

        if !list.push_checked(Draw2dCommand::Rect {
            rect: r,
            fill: VocalCompingPalette::draw2d(bg),
            stroke: VocalCompingPalette::draw2d(palette.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        }) {
            stats.truncated_by_budget = true;
            return;
        }
        let _ = list.push_checked(Draw2dCommand::Rect {
            rect: Rect::new(r.origin.x, r.origin.y + 1.0, 4.0, (r.size.y - 2.0).max(2.0)),
            fill: VocalCompingPalette::draw2d(accent),
            stroke: VocalCompingPalette::draw2d(accent),
            stroke_width: 0.0,
            opacity: if lane.muted { 0.4 } else { 1.0 },
        });
        let label_text = if lane.label.is_empty() {
            format_lane_label(lane.lane_index)
        } else {
            lane.label.clone()
        };
        let _ = list.push_checked(Draw2dCommand::text(
            Rect::new(
                r.origin.x + 10.0,
                r.origin.y + (r.size.y - 16.0) * 0.5,
                layout.track_header_width - 14.0,
                16.0,
            ),
            label_text,
            10.5,
            VocalCompingPalette::draw2d(if lane.muted {
                palette.text_disabled
            } else {
                palette.text_primary
            }),
        ));

        let mid_y = r.origin.y + r.size.y * 0.5;
        let _ = list.push_checked(Draw2dCommand::Line {
            start: Vec2::new(layout.timeline_x, mid_y),
            end: Vec2::new(layout.timeline_x + layout.timeline_width, mid_y),
            color: VocalCompingPalette::draw2d(palette.border_subtle),
            width: 0.6,
            opacity: 0.7,
        });

        let peak_count = lane.peaks.len().min(MAX_WAVEFORM_PEAKS_PER_LANE);
        if peak_count > 0 {
            let max_amp_px = (r.size.y * 0.42).max(3.0);
            let wave_color = if lane.selected && !lane.muted {
                palette.waveform_active
            } else {
                palette.waveform_inactive
            };
            for (p_idx, &(lo, hi)) in lane.peaks.iter().take(peak_count).enumerate() {
                let ratio = (p_idx as f32 + 0.5) / peak_count as f32;
                let px = layout.ratio_to_x(ratio);
                let lo_c = if lo.is_finite() {
                    lo.clamp(-1.0, 0.0)
                } else {
                    0.0
                };
                let hi_c = if hi.is_finite() {
                    hi.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let y0 = mid_y + lo_c * max_amp_px;
                let y1 = mid_y + hi_c * max_amp_px;
                if !list.push_checked(Draw2dCommand::Line {
                    start: Vec2::new(px, y0),
                    end: Vec2::new(px, y1),
                    color: VocalCompingPalette::draw2d(wave_color),
                    width: 2.0,
                    opacity: if lane.muted { 0.35 } else { 0.85 },
                }) {
                    stats.truncated_by_budget = true;
                    return;
                }
            }
        }
        stats.rendered_lanes = stats.rendered_lanes.saturating_add(1);
    }

    for region in input.active_regions.iter().take(MAX_VISIBLE_CROSSFADES) {
        let Some(vis_idx) = input
            .take_lanes
            .iter()
            .take(MAX_VISIBLE_TAKE_LANES)
            .position(|l| l.lane_index == region.take_lane_index)
        else {
            continue;
        };
        let r = layout.lane_rect(vis_idx);
        let x0 = layout.ratio_to_x(region.start_ratio);
        let x1 = layout.ratio_to_x(region.end_ratio);
        if x1 <= x0 {
            continue;
        }
        let hl_rect = Rect::new(
            x0,
            r.origin.y + 2.0,
            (x1 - x0).max(2.0),
            (r.size.y - 4.0).max(4.0),
        );
        if !list.push_checked(Draw2dCommand::RoundedRect {
            rect: hl_rect,
            radii: [2.0; 4],
            fill: VocalCompingPalette::draw2d(palette.selection_fill),
            stroke: VocalCompingPalette::draw2d(palette.selection_border),
            stroke_width: 1.0,
            opacity: 0.72,
        }) {
            stats.truncated_by_budget = true;
            return;
        }
        if !list.push_checked(Draw2dCommand::Line {
            start: Vec2::new(x1, r.origin.y + 1.0),
            end: Vec2::new(x1, r.origin.y + r.size.y - 1.0),
            color: VocalCompingPalette::draw2d(palette.focus_ring),
            width: 1.6,
            opacity: 0.95,
        }) {
            stats.truncated_by_budget = true;
            return;
        }
    }
}
