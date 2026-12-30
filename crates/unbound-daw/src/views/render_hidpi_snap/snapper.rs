use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::render_hidpi_snap::baseline::{BaselineAligner, TextAnchorKind};
use crate::views::render_hidpi_snap::scale::HiDpiScaleContext;

pub const MIN_PHYSICAL_STROKE_PX: u32 = 1;
pub const MAX_PHYSICAL_STROKE_PX: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnappedStroke {
    pub logical_width: f32,
    pub physical_pixels: u32,
    pub is_odd_physical: bool,
    pub center_offset_physical: f32,
}

impl SnappedStroke {
    #[must_use]
    pub fn from_physical_pixels(context: HiDpiScaleContext, physical_pixels: u32) -> Self {
        let clamped_px = physical_pixels.clamp(MIN_PHYSICAL_STROKE_PX, MAX_PHYSICAL_STROKE_PX);
        let is_odd_physical = clamped_px % 2 == 1;
        let center_offset_physical = if is_odd_physical { 0.5 } else { 0.0 };
        let logical_width = context.logical_from_physical_f64(f64::from(clamped_px));
        Self {
            logical_width,
            physical_pixels: clamped_px,
            is_odd_physical,
            center_offset_physical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnappedRect {
    pub rect: Rect,
    pub physical_left: i32,
    pub physical_top: i32,
    pub physical_right: i32,
    pub physical_bottom: i32,
}

impl SnappedRect {
    #[must_use]
    pub const fn logical_rect(self) -> Rect {
        self.rect
    }

    #[must_use]
    pub const fn width_physical(self) -> u32 {
        let diff = self.physical_right.saturating_sub(self.physical_left);
        if diff > 0 { diff as u32 } else { 0 }
    }

    #[must_use]
    pub const fn height_physical(self) -> u32 {
        let diff = self.physical_bottom.saturating_sub(self.physical_top);
        if diff > 0 { diff as u32 } else { 0 }
    }

    #[must_use]
    pub fn inset_physical(self, context: HiDpiScaleContext, inset_px: u32) -> Self {
        let inset = inset_px.min(i32::MAX as u32) as i32;
        let left = self.physical_left.saturating_add(inset);
        let top = self.physical_top.saturating_add(inset);
        let right = self.physical_right.saturating_sub(inset).max(left);
        let bottom = self.physical_bottom.saturating_sub(inset).max(top);
        Self::from_physical_edges(context, left, top, right, bottom)
    }

    #[must_use]
    pub fn from_physical_edges(
        context: HiDpiScaleContext,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    ) -> Self {
        let clamped_right = right.max(left);
        let clamped_bottom = bottom.max(top);
        let x = context.logical_from_physical_f64(f64::from(left));
        let y = context.logical_from_physical_f64(f64::from(top));
        let right_logical = context.logical_from_physical_f64(f64::from(clamped_right));
        let bottom_logical = context.logical_from_physical_f64(f64::from(clamped_bottom));
        let w = (right_logical - x).max(0.0);
        let h = (bottom_logical - y).max(0.0);
        Self {
            rect: Rect::new(x, y, w, h),
            physical_left: left,
            physical_top: top,
            physical_right: clamped_right,
            physical_bottom: clamped_bottom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnappedLine {
    pub start: Vec2,
    pub end: Vec2,
    pub stroke: SnappedStroke,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelSnapper {
    context: HiDpiScaleContext,
}

impl PixelSnapper {
    #[must_use]
    pub const fn new(context: HiDpiScaleContext) -> Self {
        Self { context }
    }

    #[must_use]
    pub const fn context(self) -> HiDpiScaleContext {
        self.context
    }

    #[must_use]
    pub fn snap_stroke(self, requested_logical_width: f32) -> SnappedStroke {
        if !requested_logical_width.is_finite() || requested_logical_width <= 0.0 {
            return SnappedStroke::from_physical_pixels(self.context, MIN_PHYSICAL_STROKE_PX);
        }
        let physical_f64 =
            f64::from(requested_logical_width) * f64::from(self.context.scale_factor());
        let rounded = physical_f64.round();
        let physical_px = if rounded < f64::from(MIN_PHYSICAL_STROKE_PX) {
            MIN_PHYSICAL_STROKE_PX
        } else if rounded > f64::from(MAX_PHYSICAL_STROKE_PX) {
            MAX_PHYSICAL_STROKE_PX
        } else {
            rounded as u32
        };
        SnappedStroke::from_physical_pixels(self.context, physical_px)
    }

    #[must_use]
    pub fn snap_hairline_stroke(self) -> SnappedStroke {
        SnappedStroke::from_physical_pixels(self.context, MIN_PHYSICAL_STROKE_PX)
    }

    #[must_use]
    pub fn snap_edge(self, logical_coord: f32) -> f32 {
        let physical = self.context.to_physical_f64(logical_coord).round();
        self.context.logical_from_physical_f64(physical)
    }

    #[must_use]
    pub fn snap_edge_physical(self, logical_coord: f32) -> i32 {
        let physical = self.context.to_physical_f64(logical_coord).round();
        physical.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
    }

    #[must_use]
    pub fn snap_center_for_odd(self, logical_coord: f32) -> f32 {
        let physical_index = (self.context.to_physical_f64(logical_coord) - 0.5).round();
        self.context.logical_from_physical_f64(physical_index + 0.5)
    }

    #[must_use]
    pub fn snap_axis_for_stroke(self, logical_coord: f32, stroke: SnappedStroke) -> f32 {
        if stroke.is_odd_physical {
            self.snap_center_for_odd(logical_coord)
        } else {
            self.snap_edge(logical_coord)
        }
    }

    #[must_use]
    pub fn snap_point_for_stroke(self, point: Vec2, stroke: SnappedStroke) -> Vec2 {
        Vec2::new(
            self.snap_axis_for_stroke(point.x, stroke),
            self.snap_axis_for_stroke(point.y, stroke),
        )
    }

    #[must_use]
    pub fn snap_vertical_line(
        self,
        x: f32,
        y_start: f32,
        y_end: f32,
        requested_width: f32,
    ) -> SnappedLine {
        let stroke = self.snap_stroke(requested_width);
        let snapped_x = self.snap_axis_for_stroke(x, stroke);
        let snapped_y0 = self.snap_edge(y_start);
        let snapped_y1 = self.snap_edge(y_end);
        SnappedLine {
            start: Vec2::new(snapped_x, snapped_y0),
            end: Vec2::new(snapped_x, snapped_y1),
            stroke,
        }
    }

    #[must_use]
    pub fn snap_horizontal_line(
        self,
        x_start: f32,
        x_end: f32,
        y: f32,
        requested_width: f32,
    ) -> SnappedLine {
        let stroke = self.snap_stroke(requested_width);
        let snapped_x0 = self.snap_edge(x_start);
        let snapped_x1 = self.snap_edge(x_end);
        let snapped_y = self.snap_axis_for_stroke(y, stroke);
        SnappedLine {
            start: Vec2::new(snapped_x0, snapped_y),
            end: Vec2::new(snapped_x1, snapped_y),
            stroke,
        }
    }

    #[must_use]
    pub fn snap_line(self, start: Vec2, end: Vec2, requested_width: f32) -> SnappedLine {
        let dx = (end.x - start.x).abs();
        let dy = (end.y - start.y).abs();
        if dx <= 1e-4 && dy > 1e-4 {
            return self.snap_vertical_line(start.x, start.y, end.y, requested_width);
        }
        if dy <= 1e-4 && dx > 1e-4 {
            return self.snap_horizontal_line(start.x, end.x, start.y, requested_width);
        }
        let stroke = self.snap_stroke(requested_width);
        SnappedLine {
            start: self.snap_point_for_stroke(start, stroke),
            end: self.snap_point_for_stroke(end, stroke),
            stroke,
        }
    }

    #[must_use]
    pub fn snap_rect(self, rect: Rect) -> SnappedRect {
        let x0 = if rect.origin.x.is_finite() {
            rect.origin.x
        } else {
            0.0
        };
        let y0 = if rect.origin.y.is_finite() {
            rect.origin.y
        } else {
            0.0
        };
        let raw_w = if rect.size.x.is_finite() {
            rect.size.x.max(0.0)
        } else {
            0.0
        };
        let raw_h = if rect.size.y.is_finite() {
            rect.size.y.max(0.0)
        } else {
            0.0
        };

        let left_px = self.snap_edge_physical(x0);
        let top_px = self.snap_edge_physical(y0);
        let mut right_px = self.snap_edge_physical(x0 + raw_w);
        let mut bottom_px = self.snap_edge_physical(y0 + raw_h);

        if raw_w > 0.0 && right_px <= left_px {
            right_px = left_px.saturating_add(1);
        }
        if raw_h > 0.0 && bottom_px <= top_px {
            bottom_px = top_px.saturating_add(1);
        }

        SnappedRect::from_physical_edges(self.context, left_px, top_px, right_px, bottom_px)
    }

    #[must_use]
    pub fn snap_grid_positions(
        self,
        origin: f32,
        step: f32,
        count: usize,
        requested_width: f32,
    ) -> Vec<(f32, SnappedStroke)> {
        if count == 0 || !origin.is_finite() || !step.is_finite() {
            return Vec::new();
        }
        let stroke = self.snap_stroke(requested_width);
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let raw = origin + step * i as f32;
            let snapped = self.snap_axis_for_stroke(raw, stroke);
            out.push((snapped, stroke));
        }
        out
    }

    #[must_use]
    pub fn snap_draw_command(self, cmd: &Draw2dCommand) -> Draw2dCommand {
        match cmd {
            Draw2dCommand::Rect {
                rect,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                let snapped_rect = self.snap_rect(*rect).rect;
                let snapped_width = if *stroke_width > 0.0 {
                    self.snap_stroke(*stroke_width).logical_width
                } else {
                    0.0
                };
                Draw2dCommand::Rect {
                    rect: snapped_rect,
                    fill: *fill,
                    stroke: *stroke,
                    stroke_width: snapped_width,
                    opacity: *opacity,
                }
            }
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                let snapped_rect = self.snap_rect(*rect).rect;
                let snapped_width = if *stroke_width > 0.0 {
                    self.snap_stroke(*stroke_width).logical_width
                } else {
                    0.0
                };
                Draw2dCommand::RoundedRect {
                    rect: snapped_rect,
                    radii: *radii,
                    fill: *fill,
                    stroke: *stroke,
                    stroke_width: snapped_width,
                    opacity: *opacity,
                }
            }
            Draw2dCommand::Line {
                start,
                end,
                color,
                width,
                opacity,
            } => {
                let snapped = self.snap_line(*start, *end, *width);
                Draw2dCommand::Line {
                    start: snapped.start,
                    end: snapped.end,
                    color: *color,
                    width: snapped.stroke.logical_width,
                    opacity: *opacity,
                }
            }
            Draw2dCommand::Polyline {
                points,
                color,
                width,
                closed,
                opacity,
            } => {
                let stroke = self.snap_stroke(*width);
                let snapped_points = points
                    .iter()
                    .map(|p| self.snap_point_for_stroke(*p, stroke))
                    .collect();
                Draw2dCommand::Polyline {
                    points: snapped_points,
                    color: *color,
                    width: stroke.logical_width,
                    closed: *closed,
                    opacity: *opacity,
                }
            }
            Draw2dCommand::Circle {
                center,
                radius,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                let snapped_width = if *stroke_width > 0.0 {
                    self.snap_stroke(*stroke_width).logical_width
                } else {
                    0.0
                };
                let snapped_center = Vec2::new(self.snap_edge(center.x), self.snap_edge(center.y));
                let snapped_radius = self.snap_edge(radius.max(0.0));
                Draw2dCommand::Circle {
                    center: snapped_center,
                    radius: snapped_radius,
                    fill: *fill,
                    stroke: *stroke,
                    stroke_width: snapped_width,
                    opacity: *opacity,
                }
            }
            Draw2dCommand::Text {
                bounds,
                text,
                font_size,
                color,
                weight,
                align_x,
                align_y,
                elide,
                family,
                opacity,
            } => {
                let aligner = BaselineAligner::new(self.context);
                let aligned = aligner.align_text_box(
                    bounds.origin,
                    bounds.size.x,
                    bounds.size.y,
                    *font_size,
                    TextAnchorKind::RulerTick,
                );
                Draw2dCommand::Text {
                    bounds: aligned.bounds,
                    text: text.clone(),
                    font_size: aligned.font_size,
                    color: *color,
                    weight: *weight,
                    align_x: *align_x,
                    align_y: *align_y,
                    elide: *elide,
                    family: family.clone(),
                    opacity: *opacity,
                }
            }
            Draw2dCommand::Glyph {
                bounds,
                glyph,
                font_size,
                color,
                weight,
                align_x,
                align_y,
                family,
                opacity,
            } => {
                let aligner = BaselineAligner::new(self.context);
                let aligned = aligner.align_text_box(
                    bounds.origin,
                    bounds.size.x,
                    bounds.size.y,
                    *font_size,
                    TextAnchorKind::InlineBadge,
                );
                Draw2dCommand::Glyph {
                    bounds: aligned.bounds,
                    glyph: glyph.clone(),
                    font_size: aligned.font_size,
                    color: *color,
                    weight: *weight,
                    align_x: *align_x,
                    align_y: *align_y,
                    family: family.clone(),
                    opacity: *opacity,
                }
            }
            other => other.clone(),
        }
    }

    #[must_use]
    pub fn snap_draw_commands(self, cmds: &[Draw2dCommand]) -> Vec<Draw2dCommand> {
        cmds.iter().map(|cmd| self.snap_draw_command(cmd)).collect()
    }
}
