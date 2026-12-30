use unbound_ui::math::{Rect, Vec2};

use crate::views::render_hidpi_snap::scale::HiDpiScaleContext;
use crate::views::render_hidpi_snap::snapper::{PixelSnapper, SnappedRect};

pub const MIN_FONT_PHYSICAL_PX: u32 = 8;
pub const MAX_FONT_PHYSICAL_PX: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextAnchorKind {
    RulerTick,
    MeterScale,
    SpectrumAxis,
    InlineBadge,
}

impl TextAnchorKind {
    #[must_use]
    pub const fn ascent_ratio(self) -> f32 {
        match self {
            Self::RulerTick => 0.80,
            Self::MeterScale => 0.78,
            Self::SpectrumAxis => 0.80,
            Self::InlineBadge => 0.82,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignedTextLayout {
    pub bounds: Rect,
    pub baseline_y: f32,
    pub font_size: f32,
    pub physical_left: i32,
    pub physical_top: i32,
    pub physical_right: i32,
    pub physical_bottom: i32,
    pub physical_baseline_y: i32,
    pub physical_font_px: u32,
    pub anchor: TextAnchorKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaselineAligner {
    context: HiDpiScaleContext,
}

impl BaselineAligner {
    #[must_use]
    pub const fn new(context: HiDpiScaleContext) -> Self {
        Self { context }
    }

    #[must_use]
    pub const fn context(self) -> HiDpiScaleContext {
        self.context
    }

    #[must_use]
    pub fn snap_font_size(self, requested_logical_size: f32) -> (f32, u32) {
        let base_size = if requested_logical_size.is_finite() && requested_logical_size > 0.0 {
            requested_logical_size
        } else {
            10.0
        };
        let physical_f64 = f64::from(base_size) * f64::from(self.context.scale_factor());
        let rounded = physical_f64.round();
        let physical_px = if rounded < f64::from(MIN_FONT_PHYSICAL_PX) {
            MIN_FONT_PHYSICAL_PX
        } else if rounded > f64::from(MAX_FONT_PHYSICAL_PX) {
            MAX_FONT_PHYSICAL_PX
        } else {
            rounded as u32
        };
        let logical = self
            .context
            .logical_from_physical_f64(f64::from(physical_px));
        (logical, physical_px)
    }

    #[must_use]
    pub fn snap_baseline_y(self, requested_baseline_y: f32) -> (f32, i32) {
        let snapper = PixelSnapper::new(self.context);
        let physical_y = snapper.snap_edge_physical(requested_baseline_y);
        let logical_y = self
            .context
            .logical_from_physical_f64(f64::from(physical_y));
        (logical_y, physical_y)
    }

    #[must_use]
    pub fn align_text_box(
        self,
        origin: Vec2,
        width: f32,
        height: f32,
        requested_font_size: f32,
        anchor: TextAnchorKind,
    ) -> AlignedTextLayout {
        let snapper = PixelSnapper::new(self.context);
        let (font_size, physical_font_px) = self.snap_font_size(requested_font_size);

        let safe_x = if origin.x.is_finite() { origin.x } else { 0.0 };
        let safe_y = if origin.y.is_finite() { origin.y } else { 0.0 };
        let safe_w = if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        };
        let safe_h = if height.is_finite() {
            height.max(font_size)
        } else {
            font_size
        };

        let left_px = snapper.snap_edge_physical(safe_x);
        let mut right_px = snapper.snap_edge_physical(safe_x + safe_w);
        if safe_w > 0.0 && right_px <= left_px {
            right_px = left_px.saturating_add(1);
        }

        let ascent_px =
            (f64::from(physical_font_px) * f64::from(anchor.ascent_ratio())).round() as i32;
        let requested_baseline = safe_y + safe_h * anchor.ascent_ratio();
        let (baseline_y, physical_baseline_y) = self.snap_baseline_y(requested_baseline);

        let box_height_px = (self.context.to_physical_f64(safe_h).round() as i32)
            .max(physical_font_px as i32)
            .max(1);
        let top_px = physical_baseline_y.saturating_sub(ascent_px);
        let bottom_px = top_px.saturating_add(box_height_px);
        let snapped_rect =
            SnappedRect::from_physical_edges(self.context, left_px, top_px, right_px, bottom_px);

        AlignedTextLayout {
            bounds: snapped_rect.rect,
            baseline_y,
            font_size,
            physical_left: snapped_rect.physical_left,
            physical_top: snapped_rect.physical_top,
            physical_right: snapped_rect.physical_right,
            physical_bottom: snapped_rect.physical_bottom,
            physical_baseline_y,
            physical_font_px,
            anchor,
        }
    }

    #[must_use]
    pub fn align_from_baseline(
        self,
        origin_x: f32,
        baseline_y: f32,
        width: f32,
        height: f32,
        requested_font_size: f32,
        anchor: TextAnchorKind,
    ) -> AlignedTextLayout {
        let snapper = PixelSnapper::new(self.context);
        let (font_size, physical_font_px) = self.snap_font_size(requested_font_size);
        let (snapped_baseline_y, physical_baseline_y) = self.snap_baseline_y(baseline_y);

        let safe_x = if origin_x.is_finite() { origin_x } else { 0.0 };
        let safe_w = if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        };
        let safe_h = if height.is_finite() {
            height.max(font_size)
        } else {
            font_size
        };

        let left_px = snapper.snap_edge_physical(safe_x);
        let mut right_px = snapper.snap_edge_physical(safe_x + safe_w);
        if safe_w > 0.0 && right_px <= left_px {
            right_px = left_px.saturating_add(1);
        }

        let ascent_px =
            (f64::from(physical_font_px) * f64::from(anchor.ascent_ratio())).round() as i32;
        let box_height_px = (self.context.to_physical_f64(safe_h).round() as i32)
            .max(physical_font_px as i32)
            .max(1);
        let top_px = physical_baseline_y.saturating_sub(ascent_px);
        let bottom_px = top_px.saturating_add(box_height_px);
        let snapped_rect =
            SnappedRect::from_physical_edges(self.context, left_px, top_px, right_px, bottom_px);

        AlignedTextLayout {
            bounds: snapped_rect.rect,
            baseline_y: snapped_baseline_y,
            font_size,
            physical_left: snapped_rect.physical_left,
            physical_top: snapped_rect.physical_top,
            physical_right: snapped_rect.physical_right,
            physical_bottom: snapped_rect.physical_bottom,
            physical_baseline_y,
            physical_font_px,
            anchor,
        }
    }

    #[must_use]
    pub fn align_ruler_labels(
        self,
        tick_xs: &[f32],
        baseline_y: f32,
        label_width: f32,
        label_height: f32,
        requested_font_size: f32,
    ) -> Vec<AlignedTextLayout> {
        let mut out = Vec::with_capacity(tick_xs.len());
        for &tick_x in tick_xs {
            out.push(self.align_from_baseline(
                tick_x,
                baseline_y,
                label_width,
                label_height,
                requested_font_size,
                TextAnchorKind::RulerTick,
            ));
        }
        out
    }

    #[must_use]
    pub fn align_vertical_scale_labels(
        self,
        tick_ys: &[f32],
        origin_x: f32,
        label_width: f32,
        label_height: f32,
        requested_font_size: f32,
        anchor: TextAnchorKind,
    ) -> Vec<AlignedTextLayout> {
        let mut out = Vec::with_capacity(tick_ys.len());
        for &tick_y in tick_ys {
            out.push(self.align_from_baseline(
                origin_x,
                tick_y,
                label_width,
                label_height,
                requested_font_size,
                anchor,
            ));
        }
        out
    }
}
