use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline_nav::state::{
    MinimapDragMode, TimelineNavError, TimelineViewportWindow,
};
use crate::views::timeline_nav::zoom::ZoomBounds;
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, track_color_draw};

pub const MINIMAP_MAX_PRIMITIVES_BUDGET: usize = 512;
pub const MINIMAP_MIN_SPAN_TICKS: u64 = PPQ * 16;
pub const MINIMAP_CONTENT_PAD_X_PX: f32 = 4.0;
pub const MINIMAP_CONTENT_PAD_Y_PX: f32 = 4.0;
pub const MINIMAP_MIN_LENS_WIDTH_PX: f32 = 18.0;
pub const MINIMAP_HANDLE_HIT_WIDTH_PX: f32 = 8.0;
pub const MINIMAP_HANDLE_VISUAL_WIDTH_PX: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinimapHitZone {
    LensLeftHandle,
    LensRightHandle,
    LensBody,
    OverviewTrack,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapGeometry {
    pub canvas_width_px: f32,
    pub canvas_height_px: f32,
    pub content_pad_x_px: f32,
    pub content_pad_y_px: f32,
    pub total_span_ticks: u64,
}

impl MinimapGeometry {
    pub fn new(
        canvas_width_px: f32,
        canvas_height_px: f32,
        total_span_ticks: u64,
    ) -> Result<Self, TimelineNavError> {
        if !canvas_width_px.is_finite()
            || !canvas_height_px.is_finite()
            || canvas_width_px <= MINIMAP_CONTENT_PAD_X_PX * 2.0 + 4.0
            || canvas_height_px <= MINIMAP_CONTENT_PAD_Y_PX * 2.0 + 4.0
        {
            return Err(TimelineNavError::InvalidViewportSize {
                width_px: canvas_width_px,
                height_px: canvas_height_px,
            });
        }
        if total_span_ticks == 0 {
            return Err(TimelineNavError::InvalidTickRange {
                start_tick: 0,
                end_tick: 0,
            });
        }
        Ok(Self {
            canvas_width_px,
            canvas_height_px,
            content_pad_x_px: MINIMAP_CONTENT_PAD_X_PX,
            content_pad_y_px: MINIMAP_CONTENT_PAD_Y_PX,
            total_span_ticks,
        })
    }

    pub fn inner_rect(&self) -> Rect {
        Rect::new(
            self.content_pad_x_px,
            self.content_pad_y_px,
            (self.canvas_width_px - self.content_pad_x_px * 2.0).max(1.0),
            (self.canvas_height_px - self.content_pad_y_px * 2.0).max(1.0),
        )
    }

    pub fn tick_to_x(&self, tick: u64) -> f32 {
        let inner = self.inner_rect();
        let clamped_tick = tick.min(self.total_span_ticks);
        let norm = (clamped_tick as f64 / self.total_span_ticks as f64).clamp(0.0, 1.0);
        inner.origin.x + (norm * f64::from(inner.size.x)) as f32
    }

    pub fn x_to_tick(&self, x_px: f32) -> u64 {
        let inner = self.inner_rect();
        if !x_px.is_finite() || inner.size.x <= 0.0 {
            return 0;
        }
        let norm = ((f64::from(x_px) - f64::from(inner.origin.x)) / f64::from(inner.size.x))
            .clamp(0.0, 1.0);
        (norm * self.total_span_ticks as f64).round() as u64
    }

    pub fn lens_rect(&self, scroll_x_ticks: u64, visible_span_ticks: u64) -> Rect {
        let inner = self.inner_rect();
        let vis_end = scroll_x_ticks.saturating_add(visible_span_ticks);
        let raw_x0 = self.tick_to_x(scroll_x_ticks);
        let raw_x1 = self.tick_to_x(vis_end);
        let min_w = MINIMAP_MIN_LENS_WIDTH_PX.min(inner.size.x);
        let lens_w = (raw_x1 - raw_x0).clamp(min_w, inner.size.x);
        let max_x = inner.origin.x + inner.size.x - lens_w;
        let lens_x = raw_x0.clamp(inner.origin.x, max_x.max(inner.origin.x));
        Rect::new(lens_x, inner.origin.y, lens_w, inner.size.y)
    }
}

pub fn compute_project_overview_span_ticks(
    project: &Project,
    playhead_tick: u64,
    visible_end_tick: u64,
) -> u64 {
    let beats_per_bar = u64::from(project.timebase.time_signature().numerator().max(1));
    let bar_ticks = PPQ.saturating_mul(beats_per_bar).max(PPQ);
    let mut max_tick = playhead_tick.max(visible_end_tick);

    if let Some(loop_range) = project.loop_region {
        max_tick = max_tick.max(loop_range.end().get());
    }
    for track in project.tracks.values() {
        for clip in track.clips.values() {
            let end = clip.start.get().saturating_add(clip.duration.get());
            max_tick = max_tick.max(end);
        }
        for audio_clip in track.audio_clips.values() {
            let end = audio_clip
                .start
                .get()
                .saturating_add(audio_clip.duration.get());
            max_tick = max_tick.max(end);
        }
    }

    let padded = max_tick.saturating_add(bar_ticks.saturating_mul(2));
    let aligned_bars = padded.div_ceil(bar_ticks);
    aligned_bars
        .saturating_mul(bar_ticks)
        .max(MINIMAP_MIN_SPAN_TICKS)
}

pub fn compute_project_content_end_tick(project: &Project) -> u64 {
    let mut max_tick = 0u64;
    for track in project.tracks.values() {
        for clip in track.clips.values() {
            max_tick = max_tick.max(clip.start.get().saturating_add(clip.duration.get()));
        }
        for audio_clip in track.audio_clips.values() {
            max_tick = max_tick.max(
                audio_clip
                    .start
                    .get()
                    .saturating_add(audio_clip.duration.get()),
            );
        }
    }
    if max_tick == 0
        && let Some(loop_range) = project.loop_region
    {
        max_tick = loop_range.end().get();
    }
    max_tick.max(MINIMAP_MIN_SPAN_TICKS)
}

pub fn hit_test_minimap(
    geom: &MinimapGeometry,
    lens_rect: Rect,
    pointer_pos: Vec2,
) -> Option<MinimapHitZone> {
    if !pointer_pos.x.is_finite() || !pointer_pos.y.is_finite() {
        return None;
    }
    let outer = Rect::new(0.0, 0.0, geom.canvas_width_px, geom.canvas_height_px);
    if !rect_contains_point(outer, pointer_pos) {
        return None;
    }

    let handle_w = MINIMAP_HANDLE_HIT_WIDTH_PX
        .min(lens_rect.size.x * 0.35)
        .max(3.0);
    let left_handle = Rect::new(
        (lens_rect.origin.x - 2.0).max(0.0),
        lens_rect.origin.y,
        handle_w + 2.0,
        lens_rect.size.y,
    );
    if rect_contains_point(left_handle, pointer_pos) {
        return Some(MinimapHitZone::LensLeftHandle);
    }

    let right_handle = Rect::new(
        (lens_rect.origin.x + lens_rect.size.x - handle_w).max(lens_rect.origin.x),
        lens_rect.origin.y,
        handle_w + 2.0,
        lens_rect.size.y,
    );
    if rect_contains_point(right_handle, pointer_pos) {
        return Some(MinimapHitZone::LensRightHandle);
    }

    if rect_contains_point(lens_rect, pointer_pos) {
        return Some(MinimapHitZone::LensBody);
    }

    Some(MinimapHitZone::OverviewTrack)
}

pub fn compute_click_seek_scroll(
    geom: &MinimapGeometry,
    click_x_px: f32,
    visible_span_ticks: u64,
) -> Result<u64, TimelineNavError> {
    if !click_x_px.is_finite() {
        return Err(TimelineNavError::InvalidCoordinate(click_x_px));
    }
    let target_center = geom.x_to_tick(click_x_px);
    let half_span = visible_span_ticks / 2;
    let max_scroll = geom.total_span_ticks.saturating_sub(visible_span_ticks);
    Ok(target_center.saturating_sub(half_span).min(max_scroll))
}

pub fn compute_lens_drag_scroll(
    geom: &MinimapGeometry,
    origin_scroll_x_ticks: u64,
    delta_x_px: f32,
    visible_span_ticks: u64,
) -> Result<u64, TimelineNavError> {
    if !delta_x_px.is_finite() {
        return Err(TimelineNavError::InvalidCoordinate(delta_x_px));
    }
    let inner = geom.inner_rect();
    let ticks_per_px = geom.total_span_ticks as f64 / f64::from(inner.size.x);
    let delta_ticks = (f64::from(delta_x_px) * ticks_per_px).round();
    let max_scroll = geom.total_span_ticks.saturating_sub(visible_span_ticks);
    let next = (origin_scroll_x_ticks as f64 + delta_ticks).clamp(0.0, max_scroll as f64);
    Ok(next.round() as u64)
}

pub fn compute_lens_edge_zoom(
    geom: &MinimapGeometry,
    is_left_edge: bool,
    origin_start_tick: u64,
    origin_end_tick: u64,
    delta_x_px: f32,
    timeline_viewport_width_px: f32,
    bounds: ZoomBounds,
) -> Result<(u64, f32), TimelineNavError> {
    bounds.validate()?;
    if !delta_x_px.is_finite() {
        return Err(TimelineNavError::InvalidCoordinate(delta_x_px));
    }
    if !timeline_viewport_width_px.is_finite() || timeline_viewport_width_px <= 0.0 {
        return Err(TimelineNavError::InvalidViewportSize {
            width_px: timeline_viewport_width_px,
            height_px: 1.0,
        });
    }
    if origin_end_tick <= origin_start_tick {
        return Err(TimelineNavError::InvalidTickRange {
            start_tick: origin_start_tick,
            end_tick: origin_end_tick,
        });
    }

    let inner = geom.inner_rect();
    let ticks_per_px = geom.total_span_ticks as f64 / f64::from(inner.size.x);
    let delta_ticks = (f64::from(delta_x_px) * ticks_per_px).round();

    let min_span = (f64::from(timeline_viewport_width_px) / f64::from(bounds.max_pixels_per_tick))
        .ceil() as u64;
    let max_span = (f64::from(timeline_viewport_width_px) / f64::from(bounds.min_pixels_per_tick))
        .floor() as u64;
    let clamped_min_span = min_span.max(1);
    let clamped_max_span = max_span.max(clamped_min_span);

    let (new_start, new_end) = if is_left_edge {
        let raw_start = (origin_start_tick as f64 + delta_ticks).max(0.0).round() as u64;
        let max_start = origin_end_tick.saturating_sub(clamped_min_span);
        let min_start = origin_end_tick.saturating_sub(clamped_max_span);
        let clamped_start = raw_start.clamp(min_start, max_start);
        (clamped_start, origin_end_tick)
    } else {
        let raw_end = (origin_end_tick as f64 + delta_ticks)
            .clamp(0.0, geom.total_span_ticks as f64)
            .round() as u64;
        let min_end = origin_start_tick.saturating_add(clamped_min_span);
        let max_end = origin_start_tick
            .saturating_add(clamped_max_span)
            .min(geom.total_span_ticks.max(min_end));
        let clamped_end = raw_end.clamp(min_end, max_end);
        (origin_start_tick, clamped_end)
    };

    let span = new_end.saturating_sub(new_start).max(1);
    let new_ppt =
        bounds.clamp_horizontal((f64::from(timeline_viewport_width_px) / span as f64) as f32);
    Ok((new_start, new_ppt))
}

pub fn build_minimap_draw_commands(
    project: &Project,
    viewport: &TimelineViewportWindow,
    playhead_tick: u64,
    geom: &MinimapGeometry,
    is_dark: bool,
    hovered_zone: Option<MinimapHitZone>,
    active_drag: Option<MinimapDragMode>,
) -> Vec<Draw2dCommand> {
    let budget = MINIMAP_MAX_PRIMITIVES_BUDGET.min(MAX_FRAME_PRIMITIVES_BUDGET);
    let mut cmds = Vec::with_capacity(96.min(budget));
    let inner = geom.inner_rect();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, geom.canvas_width_px, geom.canvas_height_px),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let beats_per_bar = u64::from(project.timebase.time_signature().numerator().max(1));
    let bar_ticks = PPQ.saturating_mul(beats_per_bar).max(PPQ);
    let total_bars = (geom.total_span_ticks / bar_ticks).max(1);
    let bar_step = (total_bars / 16).max(1);
    let mut bar = bar_step;
    while bar < total_bars && cmds.len() + 24 < budget {
        let tick = bar.saturating_mul(bar_ticks);
        let x = geom.tick_to_x(tick);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, inner.origin.y),
            end: Vec2::new(x, inner.origin.y + inner.size.y),
            color: Draw2dColor::Token(Token::GRID),
            width: 0.75,
            opacity: 0.35,
        });
        bar = bar.saturating_add(bar_step);
    }

    if let Some(loop_range) = project.loop_region
        && cmds.len() + 16 < budget
    {
        let lx0 = geom.tick_to_x(loop_range.start().get());
        let lx1 = geom.tick_to_x(loop_range.end().get());
        if lx1 > lx0 + 1.0 {
            let loop_fill = if project.loop_enabled {
                Token::PRIMARY
            } else {
                Token::OUTLINE_STRONG
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(lx0, inner.origin.y, (lx1 - lx0).max(2.0), inner.size.y),
                fill: Draw2dColor::Token(loop_fill),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: if project.loop_enabled { 0.16 } else { 0.08 },
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(lx0, inner.origin.y, (lx1 - lx0).max(2.0), 2.5),
                fill: Draw2dColor::Token(loop_fill),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: if project.loop_enabled { 0.9 } else { 0.45 },
            });
        }
    }

    let track_count = project.tracks.len();
    if track_count > 0 {
        let track_band_top = inner.origin.y + 4.0;
        let track_band_h = (inner.size.y - 8.0).max(4.0);
        let lane_h = (track_band_h / track_count as f32).clamp(2.0, 8.0);
        let lane_gap = if track_count > 1 { 1.0 } else { 0.0 };
        let clip_budget_limit = budget.saturating_sub(12);

        for (idx, track) in project.tracks.values().enumerate() {
            if cmds.len() >= clip_budget_limit {
                break;
            }
            let y = track_band_top + (idx as f32 / track_count as f32) * track_band_h;
            let h = (lane_h - lane_gap)
                .max(1.5)
                .min(track_band_top + track_band_h - y);
            if h <= 0.5 {
                continue;
            }
            let color = if track.mute {
                Draw2dColor::Token(Token::DISABLED)
            } else {
                track_color_draw(track.color_index, is_dark)
            };

            for clip in track.clips.values() {
                if cmds.len() >= clip_budget_limit {
                    break;
                }
                let x0 = geom.tick_to_x(clip.start.get());
                let x1 = geom.tick_to_x(clip.start.get().saturating_add(clip.duration.get()));
                let cw = (x1 - x0).max(2.0).min(inner.origin.x + inner.size.x - x0);
                if cw > 0.5 {
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(x0, y, cw, h),
                        fill: color,
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: if track.mute { 0.45 } else { 0.85 },
                    });
                }
            }

            for audio_clip in track.audio_clips.values() {
                if cmds.len() >= clip_budget_limit {
                    break;
                }
                let x0 = geom.tick_to_x(audio_clip.start.get());
                let x1 = geom.tick_to_x(
                    audio_clip
                        .start
                        .get()
                        .saturating_add(audio_clip.duration.get()),
                );
                let cw = (x1 - x0).max(2.0).min(inner.origin.x + inner.size.x - x0);
                if cw > 0.5 {
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(x0, y, cw, h),
                        fill: color,
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: if track.mute || audio_clip.muted {
                            0.4
                        } else {
                            0.72
                        },
                    });
                }
            }
        }
    }

    let visible_span = viewport.visible_span_ticks();
    let lens = geom.lens_rect(viewport.scroll_x_ticks, visible_span);
    let lens_active = active_drag.is_some()
        || matches!(
            hovered_zone,
            Some(
                MinimapHitZone::LensBody
                    | MinimapHitZone::LensLeftHandle
                    | MinimapHitZone::LensRightHandle
            )
        );

    if cmds.len() + 5 <= budget {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: lens,
            radii: [3.0; 4],
            fill: Draw2dColor::Token(Token::ACCENT_SOFT),
            stroke: Draw2dColor::Token(if lens_active {
                Token::PRIMARY_HOVER
            } else {
                Token::PRIMARY
            }),
            stroke_width: if lens_active { 1.75 } else { 1.25 },
            opacity: if lens_active { 0.34 } else { 0.24 },
        });

        let handle_w = MINIMAP_HANDLE_VISUAL_WIDTH_PX
            .min(lens.size.x * 0.25)
            .max(2.0);
        let left_active = active_drag == Some(MinimapDragMode::ResizeLeftEdge)
            || hovered_zone == Some(MinimapHitZone::LensLeftHandle);
        let right_active = active_drag == Some(MinimapDragMode::ResizeRightEdge)
            || hovered_zone == Some(MinimapHitZone::LensRightHandle);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                lens.origin.x + 1.0,
                lens.origin.y + 3.0,
                handle_w,
                (lens.size.y - 6.0).max(4.0),
            ),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(if left_active {
                Token::ON_PRIMARY
            } else {
                Token::PRIMARY
            }),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if left_active { 0.95 } else { 0.78 },
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                (lens.origin.x + lens.size.x - handle_w - 1.0).max(lens.origin.x + 1.0),
                lens.origin.y + 3.0,
                handle_w,
                (lens.size.y - 6.0).max(4.0),
            ),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(if right_active {
                Token::ON_PRIMARY
            } else {
                Token::PRIMARY
            }),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if right_active { 0.95 } else { 0.78 },
        });
    }

    if cmds.len() < budget {
        let px = geom.tick_to_x(playhead_tick);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, inner.origin.y),
            end: Vec2::new(px, inner.origin.y + inner.size.y),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds
}

fn rect_contains_point(rect: Rect, pos: Vec2) -> bool {
    pos.x >= rect.origin.x
        && pos.x <= rect.origin.x + rect.size.x
        && pos.y >= rect.origin.y
        && pos.y <= rect.origin.y + rect.size.y
}
