use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;

use crate::views::timeline_nav::copy::{
    COPY_STATUS_FIT_LOOP, COPY_STATUS_FIT_PROJECT, COPY_STATUS_NO_LOOP, COPY_STATUS_ZOOM_UPDATED,
};
use crate::views::timeline_nav::state::{
    DEFAULT_MIN_PROJECT_SPAN_TICKS, MAX_TRACK_HEIGHT_PX, MIN_TRACK_HEIGHT_PX, TimelineNavError,
    TimelineNavState,
};
use crate::views::viewmodel::{MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, TimelineViewState};

pub fn clamp_pixels_per_tick(value: f32) -> f32 {
    if !value.is_finite() {
        return MIN_PIXELS_PER_TICK;
    }
    value.clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK)
}

pub fn clamp_track_height_px(value: f32) -> f32 {
    if !value.is_finite() {
        return MIN_TRACK_HEIGHT_PX;
    }
    value.clamp(MIN_TRACK_HEIGHT_PX, MAX_TRACK_HEIGHT_PX)
}

pub fn compute_project_span_ticks(project: &Project) -> u64 {
    let mut max_tick = DEFAULT_MIN_PROJECT_SPAN_TICKS;
    for track in project.tracks.values() {
        for clip in track.clips.values() {
            let end = clip.start.get().saturating_add(clip.duration.get());
            if end > max_tick {
                max_tick = end;
            }
        }
        for audio_clip in track.audio_clips.values() {
            let end = audio_clip
                .start
                .get()
                .saturating_add(audio_clip.duration.get());
            if end > max_tick {
                max_tick = end;
            }
        }
    }
    if let Some(region) = &project.loop_region {
        let loop_end = region.end().get();
        if loop_end > max_tick {
            max_tick = loop_end;
        }
    }
    let beats_per_bar = u64::from(project.timebase.time_signature().numerator().max(1));
    let bar_ticks = PPQ.saturating_mul(beats_per_bar).max(PPQ);
    max_tick.saturating_add(bar_ticks)
}

pub fn anchor_scroll_x_for_zoom(
    anchor_tick: u64,
    anchor_x_px: f32,
    new_pixels_per_tick: f32,
) -> u64 {
    let ppt = clamp_pixels_per_tick(new_pixels_per_tick);
    let offset_ticks = f64::from(anchor_x_px.max(0.0)) / f64::from(ppt);
    let raw = anchor_tick as f64 - offset_ticks;
    if raw <= 0.0 || !raw.is_finite() {
        0
    } else {
        raw.round() as u64
    }
}

pub fn anchor_scroll_y_for_zoom(
    anchor_track_pos: f32,
    anchor_y_px: f32,
    new_track_height_px: f32,
) -> f32 {
    let track_h = clamp_track_height_px(new_track_height_px);
    let raw = anchor_track_pos * track_h - anchor_y_px.max(0.0);
    if !raw.is_finite() || raw <= 0.0 {
        0.0
    } else {
        raw
    }
}

pub fn request_horizontal_zoom(
    nav: &mut TimelineNavState,
    timeline: &TimelineViewState,
    factor: f32,
    anchor_x_px: f32,
) -> Result<(), TimelineNavError> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err(TimelineNavError::InvalidZoomFactor { factor });
    }
    if !anchor_x_px.is_finite() {
        return Err(TimelineNavError::NonFiniteInput {
            field: "anchor_x_px",
        });
    }
    let clamped_x = anchor_x_px.max(0.0);
    let base_ppt = if nav.smooth_zoom.horizontal_active {
        nav.smooth_zoom.target_pixels_per_tick
    } else {
        timeline.pixels_per_tick
    };
    let next_target = clamp_pixels_per_tick(base_ppt * factor);
    nav.smooth_zoom.target_pixels_per_tick = next_target;
    nav.smooth_zoom.anchor_x_px = clamped_x;
    nav.smooth_zoom.anchor_tick = timeline.x_to_tick(clamped_x);
    nav.smooth_zoom.horizontal_active = true;
    nav.status_message = COPY_STATUS_ZOOM_UPDATED.to_string();
    Ok(())
}

pub fn request_vertical_zoom(
    nav: &mut TimelineNavState,
    timeline: &TimelineViewState,
    factor: f32,
    anchor_y_px: f32,
) -> Result<(), TimelineNavError> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err(TimelineNavError::InvalidZoomFactor { factor });
    }
    if !anchor_y_px.is_finite() {
        return Err(TimelineNavError::NonFiniteInput {
            field: "anchor_y_px",
        });
    }
    let clamped_y = anchor_y_px.max(0.0);
    let current_h = clamp_track_height_px(timeline.track_height_px);
    let base_h = if nav.smooth_zoom.vertical_active {
        nav.smooth_zoom.target_track_height_px
    } else {
        current_h
    };
    let next_target = clamp_track_height_px(base_h * factor);
    nav.smooth_zoom.target_track_height_px = next_target;
    nav.smooth_zoom.anchor_y_px = clamped_y;
    nav.smooth_zoom.anchor_track_pos = (timeline.scroll_y_px.max(0.0) + clamped_y) / current_h;
    nav.smooth_zoom.vertical_active = true;
    nav.status_message = COPY_STATUS_ZOOM_UPDATED.to_string();
    Ok(())
}

pub fn step_smooth_zoom(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    dt_seconds: f32,
) -> Result<bool, TimelineNavError> {
    if !dt_seconds.is_finite() || dt_seconds < 0.0 {
        return Err(TimelineNavError::InvalidDeltaTime { dt_seconds });
    }
    if dt_seconds == 0.0 || !nav.smooth_zoom.is_animating() {
        return Ok(false);
    }

    let lambda = nav.smooth_zoom.damping_lambda.clamp(1.0, 60.0);
    let alpha = (1.0 - (-lambda * dt_seconds).exp()).clamp(0.0, 1.0);
    let mut changed = false;

    if nav.smooth_zoom.horizontal_active {
        let current = clamp_pixels_per_tick(timeline.pixels_per_tick);
        let target = clamp_pixels_per_tick(nav.smooth_zoom.target_pixels_per_tick);
        let next = if (target - current).abs() <= 0.0002 {
            nav.smooth_zoom.horizontal_active = false;
            target
        } else {
            let log_cur = current.ln();
            let log_tgt = target.ln();
            clamp_pixels_per_tick((log_cur + (log_tgt - log_cur) * alpha).exp())
        };
        timeline.pixels_per_tick = next;
        timeline.scroll_x_ticks = anchor_scroll_x_for_zoom(
            nav.smooth_zoom.anchor_tick,
            nav.smooth_zoom.anchor_x_px,
            next,
        );
        changed = true;
    }

    if nav.smooth_zoom.vertical_active {
        let current = clamp_track_height_px(timeline.track_height_px);
        let target = clamp_track_height_px(nav.smooth_zoom.target_track_height_px);
        let next = if (target - current).abs() <= 0.05 {
            nav.smooth_zoom.vertical_active = false;
            target
        } else {
            clamp_track_height_px(current + (target - current) * alpha)
        };
        timeline.track_height_px = next;
        timeline.scroll_y_px = anchor_scroll_y_for_zoom(
            nav.smooth_zoom.anchor_track_pos,
            nav.smooth_zoom.anchor_y_px,
            next,
        );
        changed = true;
    }

    Ok(changed)
}

pub fn fit_to_project(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    project: &Project,
    viewport_width_px: f32,
) -> Result<(), TimelineNavError> {
    if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
        return Err(TimelineNavError::InvalidViewportSize {
            width: viewport_width_px,
            height: nav.viewport_height,
        });
    }
    let span = compute_project_span_ticks(project).max(1);
    let ppt = clamp_pixels_per_tick(viewport_width_px / span as f32);
    timeline.scroll_x_ticks = 0;
    timeline.pixels_per_tick = ppt;
    nav.smooth_zoom
        .sync_from_timeline(timeline.pixels_per_tick, timeline.track_height_px);
    nav.status_message = COPY_STATUS_FIT_PROJECT.to_string();
    Ok(())
}

pub fn fit_to_loop(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    project: &Project,
    viewport_width_px: f32,
) -> Result<(), TimelineNavError> {
    if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
        return Err(TimelineNavError::InvalidViewportSize {
            width: viewport_width_px,
            height: nav.viewport_height,
        });
    }
    let Some(region) = &project.loop_region else {
        nav.status_message = COPY_STATUS_NO_LOOP.to_string();
        return Err(TimelineNavError::LoopRegionUnavailable);
    };
    let start = region.start().get();
    let end = region.end().get();
    if end <= start {
        nav.status_message = COPY_STATUS_NO_LOOP.to_string();
        return Err(TimelineNavError::LoopRegionUnavailable);
    }
    let span = end.saturating_sub(start).max(1);
    let padding = ((span as f64) * 0.06).round() as u64;
    let padded_start = start.saturating_sub(padding);
    let padded_span = span.saturating_add(padding.saturating_mul(2)).max(1);
    let ppt = clamp_pixels_per_tick(viewport_width_px / padded_span as f32);
    timeline.scroll_x_ticks = padded_start;
    timeline.pixels_per_tick = ppt;
    nav.smooth_zoom
        .sync_from_timeline(timeline.pixels_per_tick, timeline.track_height_px);
    nav.status_message = COPY_STATUS_FIT_LOOP.to_string();
    Ok(())
}
