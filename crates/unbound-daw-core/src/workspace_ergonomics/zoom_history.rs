use serde::{Deserialize, Serialize};

use crate::timebase::{PPQ, Tick};
use crate::workspace_ergonomics::adaptive_grid::{
    MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, clamp_pixels_per_tick,
};

pub const DEFAULT_ZOOM_HISTORY_CAPACITY: usize = 64;
pub const MAX_ZOOM_HISTORY_CAPACITY: usize = 64;
pub const MIN_TRACK_HEIGHT_PX: f64 = 24.0;
pub const MAX_TRACK_HEIGHT_PX: f64 = 240.0;
pub const DEFAULT_TRACK_HEIGHT_PX: f64 = 72.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewportSnapshot {
    pub scroll_x_ticks: f64,
    pub scroll_y_px: f64,
    pub pixels_per_tick: f64,
    pub track_height_px: f64,
    pub label: String,
}

impl ViewportSnapshot {
    pub fn new(
        scroll_x_ticks: f64,
        scroll_y_px: f64,
        pixels_per_tick: f64,
        track_height_px: f64,
        label: impl Into<String>,
    ) -> Self {
        Self {
            scroll_x_ticks: if scroll_x_ticks.is_finite() {
                scroll_x_ticks.max(0.0)
            } else {
                0.0
            },
            scroll_y_px: if scroll_y_px.is_finite() {
                scroll_y_px.max(0.0)
            } else {
                0.0
            },
            pixels_per_tick: clamp_pixels_per_tick(pixels_per_tick),
            track_height_px: if track_height_px.is_finite() {
                track_height_px.clamp(MIN_TRACK_HEIGHT_PX, MAX_TRACK_HEIGHT_PX)
            } else {
                DEFAULT_TRACK_HEIGHT_PX
            },
            label: label.into(),
        }
    }

    pub fn pixels_per_beat(&self) -> f64 {
        self.pixels_per_tick * (PPQ as f64)
    }

    pub fn approx_eq(&self, other: &Self) -> bool {
        (self.scroll_x_ticks - other.scroll_x_ticks).abs() < 1e-3
            && (self.scroll_y_px - other.scroll_y_px).abs() < 1e-3
            && (self.pixels_per_tick - other.pixels_per_tick).abs() < 1e-6
            && (self.track_height_px - other.track_height_px).abs() < 1e-3
    }
}

impl Default for ViewportSnapshot {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.12, DEFAULT_TRACK_HEIGHT_PX, "默认视口")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoomHistoryStack {
    entries: Vec<ViewportSnapshot>,
    cursor: usize,
    capacity: usize,
}

impl Default for ZoomHistoryStack {
    fn default() -> Self {
        Self::new(ViewportSnapshot::default(), DEFAULT_ZOOM_HISTORY_CAPACITY)
    }
}

impl ZoomHistoryStack {
    pub fn new(initial: ViewportSnapshot, capacity: usize) -> Self {
        let bounded = capacity.clamp(1, MAX_ZOOM_HISTORY_CAPACITY);
        Self {
            entries: vec![initial],
            cursor: 0,
            capacity: bounded,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn cursor_index(&self) -> usize {
        self.cursor
    }

    pub fn current(&self) -> &ViewportSnapshot {
        &self.entries[self.cursor]
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    pub fn undo_steps_available(&self) -> usize {
        self.cursor
    }

    pub fn redo_steps_available(&self) -> usize {
        self.entries.len().saturating_sub(self.cursor + 1)
    }

    pub fn push(&mut self, snapshot: ViewportSnapshot) -> bool {
        if self.current().approx_eq(&snapshot) {
            return false;
        }
        if self.cursor + 1 < self.entries.len() {
            self.entries.truncate(self.cursor + 1);
        }
        self.entries.push(snapshot);
        if self.entries.len() > self.capacity {
            let overflow = self.entries.len() - self.capacity;
            self.entries.drain(0..overflow);
        }
        self.cursor = self.entries.len().saturating_sub(1);
        true
    }

    pub fn undo(&mut self) -> Option<&ViewportSnapshot> {
        if !self.can_undo() {
            return None;
        }
        self.cursor -= 1;
        Some(&self.entries[self.cursor])
    }

    pub fn redo(&mut self) -> Option<&ViewportSnapshot> {
        if !self.can_redo() {
            return None;
        }
        self.cursor += 1;
        Some(&self.entries[self.cursor])
    }

    pub fn zoom_anchored_at_cursor(
        &mut self,
        cursor_x_px: f64,
        zoom_factor: f64,
        label: impl Into<String>,
    ) -> ViewportSnapshot {
        let cur = self.current().clone();
        let factor = if zoom_factor.is_finite() && zoom_factor > 0.0 {
            zoom_factor
        } else {
            1.0
        };
        let cursor_x = if cursor_x_px.is_finite() {
            cursor_x_px.max(0.0)
        } else {
            0.0
        };
        let anchor_tick = cur.scroll_x_ticks + (cursor_x / cur.pixels_per_tick);
        let new_ppt = clamp_pixels_per_tick(cur.pixels_per_tick * factor);
        let new_scroll_x = (anchor_tick - (cursor_x / new_ppt)).max(0.0);
        let next = ViewportSnapshot::new(
            new_scroll_x,
            cur.scroll_y_px,
            new_ppt,
            cur.track_height_px,
            label,
        );
        self.push(next.clone());
        next
    }

    pub fn ruler_vertical_drag_zoom(
        &mut self,
        anchor_x_px: f64,
        drag_delta_y_px: f64,
    ) -> ViewportSnapshot {
        let delta = if drag_delta_y_px.is_finite() {
            drag_delta_y_px.clamp(-400.0, 400.0)
        } else {
            0.0
        };
        let factor = (delta * 0.012).exp();
        self.zoom_anchored_at_cursor(anchor_x_px, factor, "标尺拖拽缩放")
    }

    pub fn zoom_vertical_track_height(&mut self, delta_px: f64) -> ViewportSnapshot {
        let cur = self.current().clone();
        let delta = if delta_px.is_finite() { delta_px } else { 0.0 };
        let next_height =
            (cur.track_height_px + delta).clamp(MIN_TRACK_HEIGHT_PX, MAX_TRACK_HEIGHT_PX);
        let next = ViewportSnapshot::new(
            cur.scroll_x_ticks,
            cur.scroll_y_px,
            cur.pixels_per_tick,
            next_height,
            "轨高缩放",
        );
        self.push(next.clone());
        next
    }

    pub fn zoom_to_selection(
        &mut self,
        start_tick: Tick,
        end_tick: Tick,
        viewport_width_px: f64,
        padding_ratio: f64,
    ) -> Option<ViewportSnapshot> {
        if end_tick <= start_tick || !viewport_width_px.is_finite() || viewport_width_px <= 16.0 {
            return None;
        }
        let span_ticks = (end_tick.get() - start_tick.get()) as f64;
        let pad = if padding_ratio.is_finite() {
            padding_ratio.clamp(0.0, 0.35)
        } else {
            0.08
        };
        let usable_width = viewport_width_px * (1.0 - pad * 2.0);
        let raw_ppt = usable_width / span_ticks;
        let ppt = raw_ppt.clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
        let margin_ticks = (viewport_width_px * pad) / ppt;
        let scroll_x = (start_tick.get() as f64 - margin_ticks).max(0.0);
        let cur = self.current().clone();
        let next = ViewportSnapshot::new(
            scroll_x,
            cur.scroll_y_px,
            ppt,
            cur.track_height_px,
            "缩放到选区",
        );
        self.push(next.clone());
        Some(next)
    }

    pub fn fit_full_project(
        &mut self,
        project_end_tick: Tick,
        viewport_width_px: f64,
    ) -> ViewportSnapshot {
        let min_span = PPQ * 16;
        let span_ticks = project_end_tick.get().max(min_span) as f64;
        let width = if viewport_width_px.is_finite() && viewport_width_px > 16.0 {
            viewport_width_px
        } else {
            800.0
        };
        let ppt = ((width * 0.94) / span_ticks).clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
        let cur = self.current().clone();
        let next = ViewportSnapshot::new(0.0, 0.0, ppt, cur.track_height_px, "全工程适配");
        self.push(next.clone());
        next
    }
}
