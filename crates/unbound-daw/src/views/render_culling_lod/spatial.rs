use std::cmp::Ordering;

pub const DEFAULT_RENDER_FRAME_SOFT_BUDGET: usize = 1_800;
pub const RENDER_FRAME_ALERT_THRESHOLD: usize = 2_400;
pub const MIN_VALID_PIXELS_PER_TICK: f32 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportBounds {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_y: f32,
    pub end_y: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub pixels_per_tick: f32,
    pub pitch_range: Option<(u8, u8)>,
}

impl ViewportBounds {
    #[must_use]
    pub fn new(
        start_tick: u64,
        width_px: f32,
        height_px: f32,
        start_y: f32,
        pixels_per_tick: f32,
    ) -> Self {
        let safe_width = if width_px.is_finite() {
            width_px.max(1.0)
        } else {
            1.0
        };
        let safe_height = if height_px.is_finite() {
            height_px.max(1.0)
        } else {
            1.0
        };
        let safe_start_y = if start_y.is_finite() {
            start_y.max(0.0)
        } else {
            0.0
        };
        let safe_ppt = if pixels_per_tick.is_finite() {
            pixels_per_tick.max(MIN_VALID_PIXELS_PER_TICK)
        } else {
            MIN_VALID_PIXELS_PER_TICK
        };
        let visible_ticks = (f64::from(safe_width) / f64::from(safe_ppt))
            .ceil()
            .max(1.0) as u64;
        let end_tick = start_tick.saturating_add(visible_ticks);
        Self {
            start_tick,
            end_tick,
            start_y: safe_start_y,
            end_y: safe_start_y + safe_height,
            width_px: safe_width,
            height_px: safe_height,
            pixels_per_tick: safe_ppt,
            pitch_range: None,
        }
    }

    #[must_use]
    pub fn with_pitch_range(mut self, min_pitch: u8, max_pitch: u8) -> Self {
        let low = min_pitch.min(max_pitch);
        let high = min_pitch.max(max_pitch);
        self.pitch_range = Some((low, high));
        self
    }

    #[must_use]
    pub fn visible_tick_span(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick).max(1)
    }

    #[must_use]
    pub fn ticks_per_pixel(&self) -> f32 {
        1.0 / self.pixels_per_tick.max(MIN_VALID_PIXELS_PER_TICK)
    }

    #[must_use]
    pub fn tick_to_x(&self, tick: u64) -> f32 {
        let delta = tick as f64 - self.start_tick as f64;
        (delta * f64::from(self.pixels_per_tick)) as f32
    }

    #[must_use]
    pub fn x_to_tick(&self, x_px: f32) -> u64 {
        if !x_px.is_finite() || x_px <= 0.0 {
            return self.start_tick;
        }
        let delta = (f64::from(x_px) / f64::from(self.pixels_per_tick)).round();
        self.start_tick.saturating_add(delta.max(0.0) as u64)
    }

    #[must_use]
    pub fn is_tick_range_visible(&self, span_start: u64, span_end: u64) -> bool {
        let normalized_end = span_end.max(span_start);
        span_start <= self.end_tick && normalized_end >= self.start_tick
    }

    #[must_use]
    pub fn is_y_range_visible(&self, top_y: f32, bottom_y: f32) -> bool {
        if !top_y.is_finite() || !bottom_y.is_finite() {
            return false;
        }
        let low = top_y.min(bottom_y);
        let high = top_y.max(bottom_y);
        low <= self.end_y && high >= self.start_y
    }

    #[must_use]
    pub fn is_pitch_visible(&self, pitch: u8) -> bool {
        match self.pitch_range {
            Some((low, high)) => pitch >= low && pitch <= high,
            None => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpatialSpan<T> {
    pub start_tick: u64,
    pub end_tick: u64,
    max_end_prefix: u64,
    pub payload: T,
}

impl<T> SpatialSpan<T> {
    #[must_use]
    pub fn new(start_tick: u64, end_tick: u64, payload: T) -> Self {
        let normalized_end = end_tick.max(start_tick);
        Self {
            start_tick,
            end_tick: normalized_end,
            max_end_prefix: normalized_end,
            payload,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpatialTickIndex<T> {
    spans: Vec<SpatialSpan<T>>,
}

impl<T> Default for SpatialTickIndex<T> {
    fn default() -> Self {
        Self { spans: Vec::new() }
    }
}

impl<T> SpatialTickIndex<T> {
    #[must_use]
    pub fn from_spans(mut spans: Vec<SpatialSpan<T>>) -> Self {
        spans.sort_by(|lhs, rhs| {
            lhs.start_tick
                .cmp(&rhs.start_tick)
                .then_with(|| lhs.end_tick.cmp(&rhs.end_tick))
        });
        let mut running_max = 0_u64;
        for span in &mut spans {
            if span.end_tick > running_max {
                running_max = span.end_tick;
            }
            span.max_end_prefix = running_max;
        }
        Self { spans }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    #[must_use]
    pub fn as_slice(&self) -> &[SpatialSpan<T>] {
        &self.spans
    }

    pub fn query_range_into<'a>(
        &'a self,
        start_tick: u64,
        end_tick: u64,
        out: &mut Vec<&'a SpatialSpan<T>>,
    ) {
        out.clear();
        if self.spans.is_empty() {
            return;
        }
        let query_end = end_tick.max(start_tick);
        let upper = self.spans.partition_point(|s| s.start_tick <= query_end);
        if upper == 0 {
            return;
        }
        let lower = self.spans[..upper].partition_point(|s| s.max_end_prefix < start_tick);
        for span in &self.spans[lower..upper] {
            if span.end_tick >= start_tick {
                out.push(span);
            }
        }
    }

    #[must_use]
    pub fn query_range(&self, start_tick: u64, end_tick: u64) -> Vec<&SpatialSpan<T>> {
        let mut out = Vec::new();
        self.query_range_into(start_tick, end_tick, &mut out);
        out
    }

    #[must_use]
    pub fn query_viewport(&self, viewport: &ViewportBounds) -> Vec<&SpatialSpan<T>> {
        self.query_range(viewport.start_tick, viewport.end_tick)
    }

    #[must_use]
    pub fn count_range(&self, start_tick: u64, end_tick: u64) -> usize {
        if self.spans.is_empty() {
            return 0;
        }
        let query_end = end_tick.max(start_tick);
        let upper = self.spans.partition_point(|s| s.start_tick <= query_end);
        if upper == 0 {
            return 0;
        }
        let lower = self.spans[..upper].partition_point(|s| s.max_end_prefix < start_tick);
        let mut count = 0_usize;
        for span in &self.spans[lower..upper] {
            if span.end_tick >= start_tick {
                count += 1;
            }
        }
        count
    }

    #[must_use]
    pub fn first_index_at_or_after(&self, tick: u64) -> usize {
        self.spans
            .binary_search_by(|span| match span.start_tick.cmp(&tick) {
                Ordering::Less => Ordering::Less,
                Ordering::Equal | Ordering::Greater => Ordering::Greater,
            })
            .unwrap_or_else(|idx| idx)
    }
}

impl<T> FromIterator<(u64, u64, T)> for SpatialTickIndex<T> {
    fn from_iter<I: IntoIterator<Item = (u64, u64, T)>>(iter: I) -> Self {
        let spans = iter
            .into_iter()
            .map(|(start_tick, end_tick, payload)| SpatialSpan::new(start_tick, end_tick, payload))
            .collect();
        Self::from_spans(spans)
    }
}
