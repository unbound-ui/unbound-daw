use crate::views::timeline_nav::state::{PlayheadFollowMode, TimelineNavError, TimelineNavState};
use crate::views::timeline_nav::zoom::clamp_pixels_per_tick;
use crate::views::viewmodel::TimelineViewState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowUpdateOutcome {
    pub changed: bool,
    pub new_scroll_x_ticks: u64,
    pub paused_by_user: bool,
}

pub fn notify_manual_viewport_interaction(nav: &mut TimelineNavState, is_playing: bool) -> bool {
    nav.mark_manual_interaction(is_playing)
}

pub fn resume_playhead_follow(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    playhead_tick: u64,
    viewport_width_px: f32,
) -> Result<bool, TimelineNavError> {
    if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
        return Err(TimelineNavError::InvalidViewportSize {
            width: viewport_width_px,
            height: nav.viewport_height,
        });
    }
    let was_paused = nav.follow_paused_by_user;
    nav.clear_follow_pause();
    let ppt = clamp_pixels_per_tick(timeline.pixels_per_tick);
    let visible_span = (f64::from(viewport_width_px) / f64::from(ppt)).max(1.0);
    let prev = timeline.scroll_x_ticks;
    match nav.follow_mode {
        PlayheadFollowMode::SmoothScroll => {
            let anchor_ratio = f64::from(nav.smooth_anchor_ratio.clamp(0.1, 0.85));
            let anchor_offset = (visible_span * anchor_ratio).round() as u64;
            timeline.scroll_x_ticks = playhead_tick.saturating_sub(anchor_offset);
        }
        PlayheadFollowMode::PageTurn => {
            let margin = (visible_span * 0.05).round() as u64;
            timeline.scroll_x_ticks = playhead_tick.saturating_sub(margin);
        }
        PlayheadFollowMode::Off => {}
    }
    Ok(was_paused || timeline.scroll_x_ticks != prev)
}

pub fn update_playhead_follow(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    playhead_tick: u64,
    is_playing: bool,
    viewport_width_px: f32,
    dt_seconds: f32,
) -> Result<FollowUpdateOutcome, TimelineNavError> {
    if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
        return Err(TimelineNavError::InvalidViewportSize {
            width: viewport_width_px,
            height: nav.viewport_height,
        });
    }
    if !dt_seconds.is_finite() || dt_seconds < 0.0 {
        return Err(TimelineNavError::InvalidDeltaTime { dt_seconds });
    }
    if !is_playing || nav.follow_mode == PlayheadFollowMode::Off || nav.follow_paused_by_user {
        return Ok(FollowUpdateOutcome {
            changed: false,
            new_scroll_x_ticks: timeline.scroll_x_ticks,
            paused_by_user: nav.is_follow_temporarily_paused(),
        });
    }

    let ppt = clamp_pixels_per_tick(timeline.pixels_per_tick);
    let visible_span = (f64::from(viewport_width_px) / f64::from(ppt)).max(1.0);
    let visible_span_ticks = visible_span.round() as u64;
    let prev_scroll = timeline.scroll_x_ticks;

    match nav.follow_mode {
        PlayheadFollowMode::SmoothScroll => {
            let anchor_ratio = f64::from(nav.smooth_anchor_ratio.clamp(0.1, 0.85));
            let anchor_offset = (visible_span * anchor_ratio).round() as u64;
            let target_scroll = playhead_tick.saturating_sub(anchor_offset);
            let outside_left = playhead_tick < prev_scroll;
            let passed_anchor = playhead_tick >= prev_scroll.saturating_add(anchor_offset);
            if outside_left || passed_anchor {
                let alpha = if dt_seconds == 0.0 {
                    1.0
                } else {
                    (1.0 - f64::from((-12.0 * dt_seconds).exp())).clamp(0.0, 1.0)
                };
                let delta = target_scroll as f64 - prev_scroll as f64;
                let next = if delta.abs() <= 1.0 || alpha >= 0.999 {
                    target_scroll
                } else {
                    (prev_scroll as f64 + delta * alpha).round().max(0.0) as u64
                };
                timeline.scroll_x_ticks = next;
            }
        }
        PlayheadFollowMode::PageTurn => {
            let right_edge = prev_scroll.saturating_add(visible_span_ticks.max(1));
            let margin = (visible_span * 0.05).round() as u64;
            if playhead_tick >= right_edge || playhead_tick < prev_scroll {
                timeline.scroll_x_ticks = playhead_tick.saturating_sub(margin);
            }
        }
        PlayheadFollowMode::Off => {}
    }

    Ok(FollowUpdateOutcome {
        changed: timeline.scroll_x_ticks != prev_scroll,
        new_scroll_x_ticks: timeline.scroll_x_ticks,
        paused_by_user: false,
    })
}
