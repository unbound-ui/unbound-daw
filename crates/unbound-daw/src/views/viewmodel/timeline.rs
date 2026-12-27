use std::ops::Range;

use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::model::{MidiClip, Track};
use unbound_daw_core::timebase::PPQ;

use crate::views::viewmodel::{
    AutomationOverlayState, DEFAULT_PIXELS_PER_TICK, DEFAULT_TRACK_HEIGHT_PX, MAX_PIXELS_PER_TICK,
    MIN_PIXELS_PER_TICK, QuantizeGrid, WorkspaceAction, apply_signed_delta,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipDragMode {
    Move,
    ResizeLeft,
    ResizeRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientClipDrag {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub mode: ClipDragMode,
    pub origin_start_tick: u64,
    pub origin_duration_ticks: u64,
    pub preview_start_tick: u64,
    pub preview_duration_ticks: u64,
    pub overlap_conflict: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopBraceDragMode {
    ResizeLeft,
    ResizeRight,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientLoopDrag {
    pub mode: LoopBraceDragMode,
    pub origin_start_tick: u64,
    pub origin_end_tick: u64,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineViewState {
    pub pixels_per_tick: f32,
    pub track_height_px: f32,
    pub scroll_x_ticks: u64,
    pub scroll_y_px: f32,
    pub snap_enabled: bool,
    pub quantize_grid: QuantizeGrid,
    pub selected_track_id: Option<TrackId>,
    pub selected_clip_id: Option<ClipId>,
    pub drag_preview: Option<TransientClipDrag>,
    pub loop_drag_preview: Option<TransientLoopDrag>,
    pub automation: AutomationOverlayState,
}

impl Default for TimelineViewState {
    fn default() -> Self {
        Self {
            pixels_per_tick: DEFAULT_PIXELS_PER_TICK,
            track_height_px: DEFAULT_TRACK_HEIGHT_PX,
            scroll_x_ticks: 0,
            scroll_y_px: 0.0,
            snap_enabled: true,
            quantize_grid: QuantizeGrid::Quarter,
            selected_track_id: None,
            selected_clip_id: None,
            drag_preview: None,
            loop_drag_preview: None,
            automation: AutomationOverlayState::default(),
        }
    }
}

impl TimelineViewState {
    pub fn tick_to_x(&self, tick: u64) -> f32 {
        (tick as f64 - self.scroll_x_ticks as f64) as f32 * self.pixels_per_tick
    }

    pub fn x_to_tick(&self, x: f32) -> u64 {
        let delta = (f64::from(x) / f64::from(self.pixels_per_tick)).round();
        let raw = self.scroll_x_ticks as f64 + delta;
        if raw <= 0.0 { 0 } else { raw as u64 }
    }

    pub fn visible_tick_range(&self, viewport_width: f32) -> (u64, u64) {
        let start = self.scroll_x_ticks;
        let span =
            (f64::from(viewport_width.max(1.0)) / f64::from(self.pixels_per_tick)).ceil() as u64;
        (start, start.saturating_add(span))
    }

    pub fn visible_track_range(&self, total_tracks: usize, viewport_height: f32) -> Range<usize> {
        if total_tracks == 0 || self.track_height_px <= 0.0 {
            return 0..0;
        }
        let first = (self.scroll_y_px.max(0.0) / self.track_height_px).floor() as usize;
        let count = (viewport_height.max(1.0) / self.track_height_px).ceil() as usize + 1;
        let start = first.min(total_tracks);
        let end = first.saturating_add(count).min(total_tracks);
        start..end
    }

    pub fn snap_tick(&self, tick: u64) -> u64 {
        if self.snap_enabled {
            self.quantize_grid.quantize_tick(tick)
        } else {
            tick
        }
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.pixels_per_tick =
                (self.pixels_per_tick * factor).clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
        }
    }

    pub fn scroll_by(&mut self, delta_ticks: i64, delta_y_px: f32) {
        if delta_ticks < 0 {
            self.scroll_x_ticks = self
                .scroll_x_ticks
                .saturating_sub(delta_ticks.unsigned_abs());
        } else {
            self.scroll_x_ticks = self.scroll_x_ticks.saturating_add(delta_ticks as u64);
        }
        self.scroll_y_px = (self.scroll_y_px + delta_y_px).max(0.0);
    }

    pub fn begin_clip_drag(&mut self, track_id: TrackId, clip: &MidiClip, mode: ClipDragMode) {
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip.id);
        self.drag_preview = Some(TransientClipDrag {
            track_id,
            clip_id: clip.id,
            mode,
            origin_start_tick: clip.start.get(),
            origin_duration_ticks: clip.duration.get(),
            preview_start_tick: clip.start.get(),
            preview_duration_ticks: clip.duration.get(),
            overlap_conflict: false,
        });
    }

    pub fn update_clip_drag(&mut self, track: &Track, delta_ticks: i64) {
        let Some(mut drag) = self.drag_preview else {
            return;
        };
        let min_len = self.quantize_grid.ticks();
        match drag.mode {
            ClipDragMode::Move => {
                let raw_start = apply_signed_delta(drag.origin_start_tick, delta_ticks);
                drag.preview_start_tick = self.snap_tick(raw_start);
                drag.preview_duration_ticks = drag.origin_duration_ticks;
            }
            ClipDragMode::ResizeRight => {
                let raw_end = apply_signed_delta(
                    drag.origin_start_tick
                        .saturating_add(drag.origin_duration_ticks),
                    delta_ticks,
                );
                let snapped_end = self.snap_tick(raw_end);
                let new_dur = snapped_end
                    .saturating_sub(drag.origin_start_tick)
                    .max(min_len);
                drag.preview_start_tick = drag.origin_start_tick;
                drag.preview_duration_ticks = new_dur;
            }
            ClipDragMode::ResizeLeft => {
                let origin_end = drag
                    .origin_start_tick
                    .saturating_add(drag.origin_duration_ticks);
                let raw_start = apply_signed_delta(drag.origin_start_tick, delta_ticks);
                let max_start = origin_end.saturating_sub(min_len);
                let snapped_start = self.snap_tick(raw_start).min(max_start);
                drag.preview_start_tick = snapped_start;
                drag.preview_duration_ticks = origin_end.saturating_sub(snapped_start).max(min_len);
            }
        }
        drag.overlap_conflict = check_clip_overlap(
            track,
            Some(drag.clip_id),
            drag.preview_start_tick,
            drag.preview_duration_ticks,
        );
        self.drag_preview = Some(drag);
    }

    pub fn commit_clip_drag(&mut self) -> Option<WorkspaceAction> {
        let drag = self.drag_preview.take()?;
        if drag.overlap_conflict {
            return None;
        }
        if drag.preview_start_tick == drag.origin_start_tick
            && drag.preview_duration_ticks == drag.origin_duration_ticks
        {
            return None;
        }
        Some(WorkspaceAction::MoveMidiClip {
            track_id: drag.track_id,
            clip_id: drag.clip_id,
            start_tick: drag.preview_start_tick,
            duration_ticks: drag.preview_duration_ticks,
        })
    }

    pub fn cancel_clip_drag(&mut self) {
        self.drag_preview = None;
    }

    pub fn begin_loop_drag(&mut self, start_tick: u64, end_tick: u64) {
        self.begin_loop_brace_drag(start_tick, end_tick, LoopBraceDragMode::ResizeRight);
    }

    pub fn begin_loop_brace_drag(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        mode: LoopBraceDragMode,
    ) {
        let lo = start_tick.min(end_tick);
        let hi = start_tick.max(end_tick).max(lo.saturating_add(PPQ));
        self.loop_drag_preview = Some(TransientLoopDrag {
            mode,
            origin_start_tick: lo,
            origin_end_tick: hi,
            start_tick: lo,
            end_tick: hi,
        });
    }

    pub fn update_loop_drag(&mut self, raw_start_tick: u64, raw_end_tick: u64) {
        let s = self.snap_tick(raw_start_tick);
        let e = self.snap_tick(raw_end_tick);
        let lo = s.min(e);
        let hi = s.max(e).max(lo.saturating_add(self.quantize_grid.ticks()));
        let (mode, origin_start, origin_end) = self
            .loop_drag_preview
            .map(|p| (p.mode, p.origin_start_tick, p.origin_end_tick))
            .unwrap_or((LoopBraceDragMode::ResizeRight, lo, hi));
        self.loop_drag_preview = Some(TransientLoopDrag {
            mode,
            origin_start_tick: origin_start,
            origin_end_tick: origin_end,
            start_tick: lo,
            end_tick: hi,
        });
    }

    pub fn update_loop_brace_drag(&mut self, delta_ticks: i64) {
        let Some(mut drag) = self.loop_drag_preview else {
            return;
        };
        let min_len = self.quantize_grid.ticks().max(PPQ / 4);
        match drag.mode {
            LoopBraceDragMode::ResizeLeft => {
                let raw_start = apply_signed_delta(drag.origin_start_tick, delta_ticks);
                let max_start = drag.origin_end_tick.saturating_sub(min_len);
                drag.start_tick = self.snap_tick(raw_start).min(max_start);
                drag.end_tick = drag.origin_end_tick.max(drag.start_tick + min_len);
            }
            LoopBraceDragMode::ResizeRight => {
                let raw_end = apply_signed_delta(drag.origin_end_tick, delta_ticks);
                let min_end = drag.origin_start_tick.saturating_add(min_len);
                drag.start_tick = drag.origin_start_tick;
                drag.end_tick = self.snap_tick(raw_end).max(min_end);
            }
            LoopBraceDragMode::Move => {
                let span = drag
                    .origin_end_tick
                    .saturating_sub(drag.origin_start_tick)
                    .max(min_len);
                let raw_start = apply_signed_delta(drag.origin_start_tick, delta_ticks);
                let snapped_start = self.snap_tick(raw_start);
                drag.start_tick = snapped_start;
                drag.end_tick = snapped_start.saturating_add(span);
            }
        }
        self.loop_drag_preview = Some(drag);
    }

    pub fn commit_loop_drag(&mut self, enabled: bool) -> Option<WorkspaceAction> {
        let preview = self.loop_drag_preview.take()?;
        if preview.end_tick <= preview.start_tick {
            return None;
        }
        Some(WorkspaceAction::SetLoopRegion {
            enabled,
            start_tick: Some(preview.start_tick),
            end_tick: Some(preview.end_tick),
        })
    }

    pub fn cancel_loop_drag(&mut self) {
        self.loop_drag_preview = None;
    }

    pub fn reconcile_after_track_removal(&mut self, remaining_track_ids: &[TrackId]) {
        if let Some(selected) = self.selected_track_id
            && !remaining_track_ids.contains(&selected)
        {
            self.selected_track_id = remaining_track_ids.first().copied();
            self.selected_clip_id = None;
        }
    }
}

pub fn compute_bar_ruler_step(bar_width_px: f32) -> u64 {
    if !bar_width_px.is_finite() || bar_width_px <= 0.0 {
        return 1;
    }
    if bar_width_px >= 44.0 {
        1
    } else if bar_width_px >= 22.0 {
        2
    } else if bar_width_px >= 11.0 {
        4
    } else if bar_width_px >= 5.5 {
        8
    } else {
        16
    }
}

pub fn check_clip_overlap(
    track: &Track,
    ignore_clip_id: Option<ClipId>,
    start_tick: u64,
    duration_ticks: u64,
) -> bool {
    let end_tick = start_tick.saturating_add(duration_ticks);
    for (&clip_id, clip) in &track.clips {
        if Some(clip_id) == ignore_clip_id {
            continue;
        }
        let other_start = clip.start.get();
        let other_end = other_start.saturating_add(clip.duration.get());
        if start_tick < other_end && other_start < end_tick {
            return true;
        }
    }
    false
}
