use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline_nav::copy::COPY_STATUS_JUMPED;
use crate::views::timeline_nav::follow::notify_manual_viewport_interaction;
use crate::views::timeline_nav::state::{
    MINIMAP_HANDLE_HIT_WIDTH_PX, MINIMAP_MIN_LENS_WIDTH_PX, MinimapDragMode, MinimapDragState,
    MinimapHitTarget, TimelineNavError, TimelineNavState,
};
use crate::views::timeline_nav::zoom::{clamp_pixels_per_tick, compute_project_span_ticks};
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState, track_color_draw};

const MINIMAP_RESERVED_PRIMITIVES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapLensGeometry {
    pub canvas_rect: Rect,
    pub lens_rect: Rect,
    pub left_handle_rect: Rect,
    pub right_handle_rect: Rect,
    pub total_project_ticks: u64,
    pub visible_start_tick: u64,
    pub visible_end_tick: u64,
}

pub fn minimap_background_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([20, 24, 34, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 247, 255])
    }
}

pub fn minimap_border_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([54, 62, 80, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    }
}

pub fn minimap_loop_band_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([242, 188, 66, 92])
    } else {
        Draw2dColor::Rgba([218, 148, 22, 86])
    }
}

pub fn minimap_lens_fill_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([112, 186, 255, 64])
    } else {
        Draw2dColor::Rgba([38, 114, 212, 54])
    }
}

pub fn minimap_lens_border_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([138, 206, 255, 235])
    } else {
        Draw2dColor::Rgba([26, 98, 198, 230])
    }
}

pub fn minimap_lens_handle_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([194, 230, 255, 255])
    } else {
        Draw2dColor::Rgba([20, 82, 178, 255])
    }
}

pub fn minimap_playhead_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([255, 102, 92, 255])
    } else {
        Draw2dColor::Rgba([214, 48, 42, 255])
    }
}

pub fn tick_to_minimap_x(tick: u64, canvas_width: f32, total_project_ticks: u64) -> f32 {
    if !canvas_width.is_finite() || canvas_width <= 0.0 || total_project_ticks == 0 {
        return 0.0;
    }
    let ratio = (tick as f64 / total_project_ticks as f64).clamp(0.0, 1.0);
    (ratio * f64::from(canvas_width)) as f32
}

pub fn minimap_x_to_tick(x: f32, canvas_width: f32, total_project_ticks: u64) -> u64 {
    if !x.is_finite() || !canvas_width.is_finite() || canvas_width <= 0.0 {
        return 0;
    }
    let ratio = (f64::from(x) / f64::from(canvas_width)).clamp(0.0, 1.0);
    (ratio * total_project_ticks as f64).round() as u64
}

pub fn compute_minimap_lens_geometry(
    project: &Project,
    timeline: &TimelineViewState,
    timeline_viewport_width_px: f32,
    minimap_size: Vec2,
) -> MinimapLensGeometry {
    let width = minimap_size.x.max(1.0);
    let height = minimap_size.y.max(1.0);
    let total_ticks = compute_project_span_ticks(project).max(1);
    let (visible_start, visible_end) = timeline.visible_tick_range(timeline_viewport_width_px);
    let clamped_start = visible_start.min(total_ticks);
    let clamped_end = visible_end.min(total_ticks).max(clamped_start);

    let x0 = tick_to_minimap_x(clamped_start, width, total_ticks);
    let x1 = tick_to_minimap_x(clamped_end, width, total_ticks);
    let raw_w = (x1 - x0).max(MINIMAP_MIN_LENS_WIDTH_PX).min(width);
    let lens_x = x0.min((width - raw_w).max(0.0)).max(0.0);
    let lens_rect = Rect::new(lens_x, 2.0, raw_w, (height - 4.0).max(4.0));
    let handle_w = MINIMAP_HANDLE_HIT_WIDTH_PX.min(raw_w * 0.4).max(3.0);
    let left_handle_rect = Rect::new(
        (lens_x - handle_w * 0.5).max(0.0),
        lens_rect.origin.y,
        handle_w,
        lens_rect.size.y,
    );
    let right_edge = lens_x + raw_w;
    let right_handle_rect = Rect::new(
        (right_edge - handle_w * 0.5).clamp(0.0, (width - handle_w).max(0.0)),
        lens_rect.origin.y,
        handle_w,
        lens_rect.size.y,
    );

    MinimapLensGeometry {
        canvas_rect: Rect::new(0.0, 0.0, width, height),
        lens_rect,
        left_handle_rect,
        right_handle_rect,
        total_project_ticks: total_ticks,
        visible_start_tick: clamped_start,
        visible_end_tick: clamped_end,
    }
}

fn rect_contains(rect: Rect, pos: Vec2) -> bool {
    pos.x >= rect.origin.x
        && pos.x <= rect.origin.x + rect.size.x
        && pos.y >= rect.origin.y
        && pos.y <= rect.origin.y + rect.size.y
}

pub fn hit_test_minimap(geom: &MinimapLensGeometry, pos: Vec2) -> MinimapHitTarget {
    if rect_contains(geom.left_handle_rect, pos) {
        MinimapHitTarget::LeftHandle
    } else if rect_contains(geom.right_handle_rect, pos) {
        MinimapHitTarget::RightHandle
    } else if rect_contains(geom.lens_rect, pos) {
        MinimapHitTarget::LensBody
    } else {
        MinimapHitTarget::Background
    }
}

pub fn begin_minimap_pointer_down(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    project: &Project,
    timeline_viewport_width_px: f32,
    minimap_size: Vec2,
    pos: Vec2,
    is_playing: bool,
) -> Result<MinimapHitTarget, TimelineNavError> {
    if !pos.x.is_finite() || !pos.y.is_finite() {
        return Err(TimelineNavError::NonFiniteInput { field: "pos" });
    }
    if !timeline_viewport_width_px.is_finite()
        || timeline_viewport_width_px <= 0.0
        || !minimap_size.x.is_finite()
        || minimap_size.x <= 0.0
        || !minimap_size.y.is_finite()
        || minimap_size.y <= 0.0
    {
        return Err(TimelineNavError::InvalidViewportSize {
            width: minimap_size.x,
            height: minimap_size.y,
        });
    }

    let geom =
        compute_minimap_lens_geometry(project, timeline, timeline_viewport_width_px, minimap_size);
    let target = hit_test_minimap(&geom, pos);
    let (vis_start, vis_end) = timeline.visible_tick_range(timeline_viewport_width_px);
    let vis_span = vis_end.saturating_sub(vis_start).max(1);

    let drag_mode = match target {
        MinimapHitTarget::LeftHandle => MinimapDragMode::ResizeLeft,
        MinimapHitTarget::RightHandle => MinimapDragMode::ResizeRight,
        MinimapHitTarget::LensBody => MinimapDragMode::PanLens,
        MinimapHitTarget::Background => {
            let clicked_tick = minimap_x_to_tick(pos.x, minimap_size.x, geom.total_project_ticks);
            let max_scroll = geom.total_project_ticks.saturating_sub(vis_span);
            timeline.scroll_x_ticks = clicked_tick.saturating_sub(vis_span / 2).min(max_scroll);
            nav.status_message = COPY_STATUS_JUMPED.to_string();
            MinimapDragMode::PanLens
        }
    };

    nav.smooth_zoom
        .sync_from_timeline(timeline.pixels_per_tick, timeline.track_height_px);
    nav.minimap_drag = Some(MinimapDragState {
        mode: drag_mode,
        origin_pointer_x: pos.x,
        origin_scroll_x_ticks: timeline.scroll_x_ticks,
        origin_visible_span_ticks: vis_span,
        origin_pixels_per_tick: timeline.pixels_per_tick,
    });
    notify_manual_viewport_interaction(nav, is_playing);
    Ok(target)
}

pub fn update_minimap_pointer_move(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    project: &Project,
    timeline_viewport_width_px: f32,
    minimap_size: Vec2,
    pos: Vec2,
) -> Result<bool, TimelineNavError> {
    if !pos.x.is_finite() || !pos.y.is_finite() {
        return Err(TimelineNavError::NonFiniteInput { field: "pos" });
    }
    if !timeline_viewport_width_px.is_finite()
        || timeline_viewport_width_px <= 0.0
        || !minimap_size.x.is_finite()
        || minimap_size.x <= 0.0
    {
        return Err(TimelineNavError::InvalidViewportSize {
            width: minimap_size.x,
            height: minimap_size.y,
        });
    }
    let Some(drag) = nav.minimap_drag else {
        return Ok(false);
    };

    let total_ticks = compute_project_span_ticks(project).max(1);
    let delta_x = pos.x - drag.origin_pointer_x;
    let delta_ticks = (f64::from(delta_x) / f64::from(minimap_size.x) * total_ticks as f64).round();
    let min_span_ticks = (f64::from(timeline_viewport_width_px)
        / f64::from(clamp_pixels_per_tick(f32::MAX)))
    .ceil()
    .max(1.0) as u64;
    let max_span_ticks = (f64::from(timeline_viewport_width_px)
        / f64::from(clamp_pixels_per_tick(0.0)))
    .floor()
    .max(min_span_ticks as f64) as u64;

    match drag.mode {
        MinimapDragMode::PanLens => {
            let max_scroll = total_ticks.saturating_sub(drag.origin_visible_span_ticks);
            let raw = drag.origin_scroll_x_ticks as f64 + delta_ticks;
            timeline.scroll_x_ticks = raw.clamp(0.0, max_scroll as f64).round() as u64;
            timeline.pixels_per_tick = clamp_pixels_per_tick(drag.origin_pixels_per_tick);
        }
        MinimapDragMode::ResizeLeft => {
            let fixed_end = drag
                .origin_scroll_x_ticks
                .saturating_add(drag.origin_visible_span_ticks);
            let raw_start = (drag.origin_scroll_x_ticks as f64 + delta_ticks).max(0.0) as u64;
            let max_start = fixed_end.saturating_sub(min_span_ticks);
            let min_start = fixed_end.saturating_sub(max_span_ticks);
            let new_start = raw_start.clamp(min_start, max_start);
            let new_span = fixed_end.saturating_sub(new_start).max(min_span_ticks);
            timeline.scroll_x_ticks = new_start;
            timeline.pixels_per_tick =
                clamp_pixels_per_tick(timeline_viewport_width_px / new_span as f32);
        }
        MinimapDragMode::ResizeRight => {
            let fixed_start = drag.origin_scroll_x_ticks;
            let origin_end = fixed_start.saturating_add(drag.origin_visible_span_ticks);
            let raw_end = (origin_end as f64 + delta_ticks).max(0.0) as u64;
            let min_end = fixed_start.saturating_add(min_span_ticks);
            let max_end = fixed_start
                .saturating_add(max_span_ticks)
                .min(total_ticks.max(min_end));
            let new_end = raw_end.clamp(min_end, max_end);
            let new_span = new_end.saturating_sub(fixed_start).max(min_span_ticks);
            timeline.scroll_x_ticks = fixed_start;
            timeline.pixels_per_tick =
                clamp_pixels_per_tick(timeline_viewport_width_px / new_span as f32);
        }
    }

    nav.smooth_zoom
        .sync_from_timeline(timeline.pixels_per_tick, timeline.track_height_px);
    Ok(true)
}

pub fn end_minimap_pointer_up(nav: &mut TimelineNavState) -> bool {
    nav.minimap_drag.take().is_some()
}

pub fn build_minimap_draw_commands(
    project: &Project,
    timeline: &TimelineViewState,
    playhead_tick: u64,
    timeline_viewport_width_px: f32,
    minimap_size: Vec2,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let geom =
        compute_minimap_lens_geometry(project, timeline, timeline_viewport_width_px, minimap_size);
    let width = geom.canvas_rect.size.x;
    let height = geom.canvas_rect.size.y;
    let total_ticks = geom.total_project_ticks.max(1);
    let max_budget = MAX_FRAME_PRIMITIVES_BUDGET;
    let clip_budget = (max_budget / 2).saturating_sub(MINIMAP_RESERVED_PRIMITIVES);

    let mut cmds = Vec::with_capacity(64);
    cmds.push(Draw2dCommand::Rect {
        rect: geom.canvas_rect,
        fill: minimap_background_color(is_dark),
        stroke: minimap_border_color(is_dark),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let track_count = project.tracks.len();
    if track_count > 0 {
        let total_clips: usize = project
            .tracks
            .values()
            .map(|t| t.clips.len() + t.audio_clips.len())
            .sum();
        let stride = if total_clips > clip_budget && clip_budget > 0 {
            total_clips.div_ceil(clip_budget)
        } else {
            1
        };
        let inner_top = 4.0;
        let inner_h = (height - 8.0).max(4.0);
        let lane_h = (inner_h / track_count as f32).max(1.5);
        let clip_h = (lane_h - 1.0).max(1.2);
        let mut seen = 0usize;
        let mut emitted = 0usize;

        for (track_idx, track) in project.tracks.values().enumerate() {
            let y = inner_top + track_idx as f32 * lane_h;
            let color = track_color_draw(track.color_index, is_dark);
            let opacity = if track.mute { 0.35 } else { 0.85 };

            for clip in track.clips.values() {
                if emitted >= clip_budget {
                    break;
                }
                let emit_this = seen.is_multiple_of(stride);
                seen += 1;
                if !emit_this {
                    continue;
                }
                let x0 = tick_to_minimap_x(clip.start.get(), width, total_ticks);
                let x1 = tick_to_minimap_x(
                    clip.start.get().saturating_add(clip.duration.get()),
                    width,
                    total_ticks,
                );
                let w = (x1 - x0).max(2.0).min((width - x0).max(1.0));
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x0, y, w, clip_h),
                    fill: color,
                    stroke: color,
                    stroke_width: 0.0,
                    opacity,
                });
                emitted += 1;
            }

            for audio_clip in track.audio_clips.values() {
                if emitted >= clip_budget {
                    break;
                }
                let emit_this = seen.is_multiple_of(stride);
                seen += 1;
                if !emit_this {
                    continue;
                }
                let x0 = tick_to_minimap_x(audio_clip.start.get(), width, total_ticks);
                let x1 = tick_to_minimap_x(
                    audio_clip
                        .start
                        .get()
                        .saturating_add(audio_clip.duration.get()),
                    width,
                    total_ticks,
                );
                let w = (x1 - x0).max(2.0).min((width - x0).max(1.0));
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x0, y, w, clip_h),
                    fill: color,
                    stroke: color,
                    stroke_width: 0.0,
                    opacity: if audio_clip.muted { 0.3 } else { opacity },
                });
                emitted += 1;
            }
        }
    }

    if project.loop_enabled
        && let Some(region) = &project.loop_region
    {
        let start = region.start().get();
        let end = region.end().get();
        if end > start {
            let lx0 = tick_to_minimap_x(start, width, total_ticks);
            let lx1 = tick_to_minimap_x(end, width, total_ticks);
            let lw = (lx1 - lx0).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(lx0, 1.0, lw, 5.0),
                fill: minimap_loop_band_color(is_dark),
                stroke: minimap_loop_band_color(is_dark),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }
    }

    cmds.push(Draw2dCommand::Rect {
        rect: geom.lens_rect,
        fill: minimap_lens_fill_color(is_dark),
        stroke: minimap_lens_border_color(is_dark),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let handle_color = minimap_lens_handle_color(is_dark);
    let visual_handle_w = 3.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            geom.lens_rect.origin.x,
            geom.lens_rect.origin.y + 3.0,
            visual_handle_w,
            (geom.lens_rect.size.y - 6.0).max(2.0),
        ),
        fill: handle_color,
        stroke: handle_color,
        stroke_width: 0.0,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            (geom.lens_rect.origin.x + geom.lens_rect.size.x - visual_handle_w).max(0.0),
            geom.lens_rect.origin.y + 3.0,
            visual_handle_w,
            (geom.lens_rect.size.y - 6.0).max(2.0),
        ),
        fill: handle_color,
        stroke: handle_color,
        stroke_width: 0.0,
        opacity: 0.95,
    });

    let ph_x =
        tick_to_minimap_x(playhead_tick, width, total_ticks).clamp(1.0, (width - 1.0).max(1.0));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ph_x, 1.0),
        end: Vec2::new(ph_x, (height - 1.0).max(1.0)),
        color: minimap_playhead_color(is_dark),
        width: 1.75,
        opacity: 1.0,
    });

    cmds.truncate(max_budget);
    cmds
}
