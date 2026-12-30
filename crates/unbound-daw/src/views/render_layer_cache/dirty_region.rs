use unbound_ui::math::{Rect, Vec2};

use super::copy::{DIRTY_STATUS_CLEAN, DIRTY_STATUS_FULL, DIRTY_STATUS_PARTIAL};

pub const MAX_DIRTY_RECTS: usize = 8;

const FULL_COVERAGE_PROMOTE_RATIO: f32 = 0.95;
const MERGE_TOUCH_MARGIN_PX: f32 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DirtyRegionSet {
    canvas_bounds: Rect,
    rects: Vec<Rect>,
    full_dirty: bool,
    overflow_count: u64,
}

impl DirtyRegionSet {
    #[must_use]
    pub fn new(canvas_bounds: Rect) -> Self {
        Self {
            canvas_bounds: sanitize_bounds(canvas_bounds),
            rects: Vec::with_capacity(MAX_DIRTY_RECTS),
            full_dirty: false,
            overflow_count: 0,
        }
    }

    #[must_use]
    pub const fn canvas_bounds(&self) -> Rect {
        self.canvas_bounds
    }

    pub fn resize_bounds(&mut self, canvas_bounds: Rect) {
        let sanitized = sanitize_bounds(canvas_bounds);
        if self.canvas_bounds != sanitized {
            self.canvas_bounds = sanitized;
            self.mark_full_dirty();
        }
    }

    pub fn mark_full_dirty(&mut self) {
        self.full_dirty = true;
        self.rects.clear();
    }

    pub fn clear(&mut self) {
        self.full_dirty = false;
        self.rects.clear();
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.full_dirty && self.rects.is_empty()
    }

    #[must_use]
    pub const fn is_full_dirty(&self) -> bool {
        self.full_dirty
    }

    #[must_use]
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }

    #[must_use]
    pub fn rect_count(&self) -> usize {
        self.rects.len()
    }

    #[must_use]
    pub const fn overflow_count(&self) -> u64 {
        self.overflow_count
    }

    #[must_use]
    pub fn status_label(&self) -> &'static str {
        if self.full_dirty {
            DIRTY_STATUS_FULL
        } else if self.rects.is_empty() {
            DIRTY_STATUS_CLEAN
        } else {
            DIRTY_STATUS_PARTIAL
        }
    }

    pub fn mark_rect(&mut self, raw_rect: Rect) {
        if self.full_dirty {
            return;
        }
        let Some(mut candidate) = clip_rect(raw_rect, self.canvas_bounds) else {
            return;
        };

        let bounds_area = self.canvas_bounds.area();
        if bounds_area > 0.0 && candidate.area() >= bounds_area * FULL_COVERAGE_PROMOTE_RATIO {
            self.mark_full_dirty();
            return;
        }

        let mut merged_any = true;
        while merged_any {
            merged_any = false;
            let mut idx = 0;
            while idx < self.rects.len() {
                if rects_overlap_or_touch(candidate, self.rects[idx], MERGE_TOUCH_MARGIN_PX) {
                    let existing = self.rects.swap_remove(idx);
                    candidate = union_rect(candidate, existing);
                    merged_any = true;
                } else {
                    idx += 1;
                }
            }
        }

        if bounds_area > 0.0 && candidate.area() >= bounds_area * FULL_COVERAGE_PROMOTE_RATIO {
            self.mark_full_dirty();
            return;
        }

        if self.rects.len() >= MAX_DIRTY_RECTS {
            self.full_dirty = true;
            self.rects.clear();
            self.overflow_count = self.overflow_count.saturating_add(1);
            return;
        }

        self.rects.push(candidate);

        if bounds_area > 0.0 {
            let total_area: f32 = self.rects.iter().map(Rect::area).sum();
            if total_area >= bounds_area * FULL_COVERAGE_PROMOTE_RATIO {
                self.mark_full_dirty();
            }
        }
    }

    #[must_use]
    pub fn intersects(&self, rect: Rect) -> bool {
        if !rect.is_finite() || rect.is_empty() {
            return false;
        }
        if self.full_dirty {
            return clip_rect(rect, self.canvas_bounds).is_some();
        }
        self.rects
            .iter()
            .any(|dirty| rects_overlap_or_touch(*dirty, rect, 0.0))
    }

    #[must_use]
    pub fn bounding_rect(&self) -> Option<Rect> {
        if self.full_dirty {
            return (!self.canvas_bounds.is_empty()).then_some(self.canvas_bounds);
        }
        let mut iter = self.rects.iter().copied();
        let first = iter.next()?;
        Some(iter.fold(first, union_rect))
    }
}

fn sanitize_bounds(rect: Rect) -> Rect {
    if !rect.is_finite() || rect.is_empty() {
        Rect::ZERO
    } else {
        rect
    }
}

fn clip_rect(rect: Rect, bounds: Rect) -> Option<Rect> {
    if !rect.is_finite() || rect.is_empty() || !bounds.is_finite() || bounds.is_empty() {
        return None;
    }
    let min_x = rect.origin.x.max(bounds.origin.x);
    let min_y = rect.origin.y.max(bounds.origin.y);
    let max_x = (rect.origin.x + rect.size.x).min(bounds.origin.x + bounds.size.x);
    let max_y = (rect.origin.y + rect.size.y).min(bounds.origin.y + bounds.size.y);
    if max_x <= min_x || max_y <= min_y {
        return None;
    }
    Some(Rect::from_min_max(
        Vec2::new(min_x, min_y),
        Vec2::new(max_x, max_y),
    ))
}

fn rects_overlap_or_touch(a: Rect, b: Rect, margin: f32) -> bool {
    let a_max_x = a.origin.x + a.size.x;
    let a_max_y = a.origin.y + a.size.y;
    let b_max_x = b.origin.x + b.size.x;
    let b_max_y = b.origin.y + b.size.y;

    a.origin.x <= b_max_x + margin
        && a_max_x + margin >= b.origin.x
        && a.origin.y <= b_max_y + margin
        && a_max_y + margin >= b.origin.y
}

fn union_rect(a: Rect, b: Rect) -> Rect {
    let min_x = a.origin.x.min(b.origin.x);
    let min_y = a.origin.y.min(b.origin.y);
    let max_x = (a.origin.x + a.size.x).max(b.origin.x + b.size.x);
    let max_y = (a.origin.y + a.size.y).max(b.origin.y + b.size.y);
    Rect::from_min_max(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y))
}
