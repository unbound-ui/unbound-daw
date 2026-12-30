use std::collections::BTreeMap;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::render_hidpi_snap::baseline::AlignedTextLayout;
use crate::views::render_hidpi_snap::scale::{HiDpiPreset, HiDpiScaleContext};
use crate::views::render_hidpi_snap::snapper::{PixelSnapper, SnappedLine};

pub const DEFAULT_PHYSICAL_TOLERANCE_PX: f32 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentViolationKind {
    OddStrokeCenterDrift,
    EvenStrokeEdgeDrift,
    SubPhysicalStrokeWidth,
    RectEdgeDrift,
    TextBaselineDrift,
    TextFontSizeDrift,
    PanStrokeWidthJitter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignmentViolation {
    pub command_index: usize,
    pub kind: AlignmentViolationKind,
    pub error_physical_px: f32,
    pub scale_milli: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HiDpiAuditReport {
    pub scale_milli: u32,
    pub checked_lines: usize,
    pub checked_rects: usize,
    pub checked_texts: usize,
    pub max_line_error_px: f32,
    pub max_rect_error_px: f32,
    pub max_text_baseline_error_px: f32,
    pub violations: Vec<AlignmentViolation>,
    pub violation_counts: BTreeMap<AlignmentViolationKind, usize>,
}

impl HiDpiAuditReport {
    #[must_use]
    pub fn empty(scale_milli: u32) -> Self {
        Self {
            scale_milli,
            checked_lines: 0,
            checked_rects: 0,
            checked_texts: 0,
            max_line_error_px: 0.0,
            max_rect_error_px: 0.0,
            max_text_baseline_error_px: 0.0,
            violations: Vec::new(),
            violation_counts: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }

    pub fn push_violation(&mut self, violation: AlignmentViolation) {
        *self.violation_counts.entry(violation.kind).or_insert(0) += 1;
        self.violations.push(violation);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanShimmerReport {
    pub scale_milli: u32,
    pub frames_checked: usize,
    pub lines_per_frame: usize,
    pub expected_physical_width: u32,
    pub min_observed_physical_width: u32,
    pub max_observed_physical_width: u32,
    pub max_center_error_px: f32,
    pub tolerance_px: f32,
}

impl PanShimmerReport {
    #[must_use]
    pub fn is_shimmer_free(&self) -> bool {
        self.frames_checked > 0
            && self.lines_per_frame > 0
            && self.min_observed_physical_width == self.expected_physical_width
            && self.max_observed_physical_width == self.expected_physical_width
            && self.max_center_error_px <= self.tolerance_px
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HiDpiAlignmentAuditor {
    context: HiDpiScaleContext,
    tolerance_px: f32,
}

impl HiDpiAlignmentAuditor {
    #[must_use]
    pub fn new(context: HiDpiScaleContext, tolerance_px: f32) -> Self {
        let safe_tol = if tolerance_px.is_finite() && tolerance_px > 0.0 {
            tolerance_px
        } else {
            DEFAULT_PHYSICAL_TOLERANCE_PX
        };
        Self {
            context,
            tolerance_px: safe_tol,
        }
    }

    #[must_use]
    pub const fn with_default_tolerance(context: HiDpiScaleContext) -> Self {
        Self {
            context,
            tolerance_px: DEFAULT_PHYSICAL_TOLERANCE_PX,
        }
    }

    #[must_use]
    pub const fn context(self) -> HiDpiScaleContext {
        self.context
    }

    #[must_use]
    pub const fn tolerance_px(self) -> f32 {
        self.tolerance_px
    }

    #[must_use]
    pub fn effective_tolerance_for(self, logical_coord: f32) -> f32 {
        let coord_abs = if logical_coord.is_finite() {
            logical_coord.abs()
        } else {
            0.0
        };
        let ulp_floor = coord_abs * f32::EPSILON * self.context.scale_factor();
        self.tolerance_px.max(ulp_floor)
    }

    #[must_use]
    pub fn integer_pixel_error(self, logical_coord: f32) -> f32 {
        let physical = self.context.to_physical_f64(logical_coord);
        (physical - physical.round()).abs() as f32
    }

    #[must_use]
    pub fn half_pixel_center_error(self, logical_coord: f32) -> f32 {
        let physical = self.context.to_physical_f64(logical_coord);
        let shifted = physical - 0.5;
        (shifted - shifted.round()).abs() as f32
    }

    #[must_use]
    pub fn audit_snapped_line(self, index: usize, line: SnappedLine) -> Option<AlignmentViolation> {
        let physical_width = self.context.to_physical_f64(line.stroke.logical_width);
        if physical_width + f64::from(self.tolerance_px) < 1.0 {
            return Some(AlignmentViolation {
                command_index: index,
                kind: AlignmentViolationKind::SubPhysicalStrokeWidth,
                error_physical_px: (1.0 - physical_width).max(0.0) as f32,
                scale_milli: self.context.scale_milli(),
            });
        }
        let dx = (line.end.x - line.start.x).abs();
        let dy = (line.end.y - line.start.y).abs();
        let axis_coord = if dx <= 1e-4 {
            Some(line.start.x)
        } else if dy <= 1e-4 {
            Some(line.start.y)
        } else {
            None
        };
        if let Some(coord) = axis_coord {
            let tol = self.effective_tolerance_for(coord);
            if line.stroke.is_odd_physical {
                let err = self.half_pixel_center_error(coord);
                if err > tol {
                    return Some(AlignmentViolation {
                        command_index: index,
                        kind: AlignmentViolationKind::OddStrokeCenterDrift,
                        error_physical_px: err,
                        scale_milli: self.context.scale_milli(),
                    });
                }
            } else {
                let err = self.integer_pixel_error(coord);
                if err > tol {
                    return Some(AlignmentViolation {
                        command_index: index,
                        kind: AlignmentViolationKind::EvenStrokeEdgeDrift,
                        error_physical_px: err,
                        scale_milli: self.context.scale_milli(),
                    });
                }
            }
        }
        None
    }

    #[must_use]
    pub fn audit_rect(self, index: usize, rect: Rect) -> (f32, Vec<AlignmentViolation>) {
        let edges = [
            rect.origin.x,
            rect.origin.y,
            rect.origin.x + rect.size.x,
            rect.origin.y + rect.size.y,
        ];
        let mut max_err = 0.0_f32;
        let mut violations = Vec::new();
        for edge in edges {
            let err = self.integer_pixel_error(edge);
            if err > max_err {
                max_err = err;
            }
            if err > self.effective_tolerance_for(edge) {
                violations.push(AlignmentViolation {
                    command_index: index,
                    kind: AlignmentViolationKind::RectEdgeDrift,
                    error_physical_px: err,
                    scale_milli: self.context.scale_milli(),
                });
            }
        }
        (max_err, violations)
    }

    #[must_use]
    pub fn audit_text_layout(
        self,
        index: usize,
        layout: &AlignedTextLayout,
    ) -> (f32, Vec<AlignmentViolation>) {
        let mut violations = Vec::new();
        let baseline_err = self.integer_pixel_error(layout.baseline_y);
        if baseline_err > self.tolerance_px {
            violations.push(AlignmentViolation {
                command_index: index,
                kind: AlignmentViolationKind::TextBaselineDrift,
                error_physical_px: baseline_err,
                scale_milli: self.context.scale_milli(),
            });
        }
        let font_err = self.integer_pixel_error(layout.font_size);
        if font_err > self.tolerance_px {
            violations.push(AlignmentViolation {
                command_index: index,
                kind: AlignmentViolationKind::TextFontSizeDrift,
                error_physical_px: font_err,
                scale_milli: self.context.scale_milli(),
            });
        }
        let (_, rect_violations) = self.audit_rect(index, layout.bounds);
        violations.extend(rect_violations);
        (baseline_err, violations)
    }

    #[must_use]
    pub fn audit_commands(self, commands: &[Draw2dCommand]) -> HiDpiAuditReport {
        let mut report = HiDpiAuditReport::empty(self.context.scale_milli());

        for (index, cmd) in commands.iter().enumerate() {
            match cmd {
                Draw2dCommand::Line {
                    start, end, width, ..
                } => {
                    report.checked_lines += 1;
                    let physical_width = self.context.to_physical_f64(*width);
                    let rounded_w = physical_width.round() as i64;
                    if physical_width + f64::from(self.tolerance_px) < 1.0 {
                        report.push_violation(AlignmentViolation {
                            command_index: index,
                            kind: AlignmentViolationKind::SubPhysicalStrokeWidth,
                            error_physical_px: (1.0 - physical_width).max(0.0) as f32,
                            scale_milli: self.context.scale_milli(),
                        });
                    }
                    let width_int_err = (physical_width - physical_width.round()).abs() as f32;
                    if width_int_err > self.tolerance_px {
                        report.push_violation(AlignmentViolation {
                            command_index: index,
                            kind: AlignmentViolationKind::PanStrokeWidthJitter,
                            error_physical_px: width_int_err,
                            scale_milli: self.context.scale_milli(),
                        });
                    }

                    let dx = (end.x - start.x).abs();
                    let dy = (end.y - start.y).abs();
                    let axis_coord = if dx <= 1e-4 {
                        Some(start.x)
                    } else if dy <= 1e-4 {
                        Some(start.y)
                    } else {
                        None
                    };
                    if let Some(coord) = axis_coord {
                        let is_odd = rounded_w.max(1) % 2 == 1;
                        let err = if is_odd {
                            self.half_pixel_center_error(coord)
                        } else {
                            self.integer_pixel_error(coord)
                        };
                        if err > report.max_line_error_px {
                            report.max_line_error_px = err;
                        }
                        if err > self.effective_tolerance_for(coord) {
                            report.push_violation(AlignmentViolation {
                                command_index: index,
                                kind: if is_odd {
                                    AlignmentViolationKind::OddStrokeCenterDrift
                                } else {
                                    AlignmentViolationKind::EvenStrokeEdgeDrift
                                },
                                error_physical_px: err,
                                scale_milli: self.context.scale_milli(),
                            });
                        }
                    }
                }
                Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                    report.checked_rects += 1;
                    let (err, violations) = self.audit_rect(index, *rect);
                    if err > report.max_rect_error_px {
                        report.max_rect_error_px = err;
                    }
                    for v in violations {
                        report.push_violation(v);
                    }
                }
                Draw2dCommand::Text {
                    bounds, font_size, ..
                }
                | Draw2dCommand::Glyph {
                    bounds, font_size, ..
                } => {
                    report.checked_texts += 1;
                    let (rect_err, rect_violations) = self.audit_rect(index, *bounds);
                    if rect_err > report.max_text_baseline_error_px {
                        report.max_text_baseline_error_px = rect_err;
                    }
                    for v in rect_violations {
                        report.push_violation(v);
                    }
                    let font_err = self.integer_pixel_error(*font_size);
                    if font_err > self.tolerance_px {
                        report.push_violation(AlignmentViolation {
                            command_index: index,
                            kind: AlignmentViolationKind::TextFontSizeDrift,
                            error_physical_px: font_err,
                            scale_milli: self.context.scale_milli(),
                        });
                    }
                }
                _ => {}
            }
        }

        report
    }

    #[must_use]
    pub fn audit_pan_shimmer(
        self,
        frames: usize,
        pan_step_logical: f32,
        line_spacing_logical: f32,
        line_count: usize,
        requested_width: f32,
    ) -> PanShimmerReport {
        let snapper = PixelSnapper::new(self.context);
        let expected_stroke = snapper.snap_stroke(requested_width);
        let mut min_w = u32::MAX;
        let mut max_w = 0_u32;
        let mut max_center_err = 0.0_f32;

        for frame in 0..frames {
            let pan_offset = pan_step_logical * frame as f32;
            let lines = snapper.snap_grid_positions(
                pan_offset,
                line_spacing_logical,
                line_count,
                requested_width,
            );
            for (coord, stroke) in lines {
                let observed_w = self.context.to_physical_f64(stroke.logical_width).round() as u32;
                min_w = min_w.min(observed_w);
                max_w = max_w.max(observed_w);
                let err = if stroke.is_odd_physical {
                    self.half_pixel_center_error(coord)
                } else {
                    self.integer_pixel_error(coord)
                };
                if err > max_center_err {
                    max_center_err = err;
                }
            }
        }

        if min_w == u32::MAX {
            min_w = 0;
        }

        PanShimmerReport {
            scale_milli: self.context.scale_milli(),
            frames_checked: frames,
            lines_per_frame: line_count,
            expected_physical_width: expected_stroke.physical_pixels,
            min_observed_physical_width: min_w,
            max_observed_physical_width: max_w,
            max_center_error_px: max_center_err,
            tolerance_px: self.tolerance_px,
        }
    }

    #[must_use]
    pub fn audit_all_five_presets<F>(build_commands: F) -> BTreeMap<u16, HiDpiAuditReport>
    where
        F: Fn(HiDpiScaleContext) -> Vec<Draw2dCommand>,
    {
        let mut reports = BTreeMap::new();
        for preset in HiDpiPreset::ALL {
            let ctx = HiDpiScaleContext::from_preset(preset);
            let auditor = Self::with_default_tolerance(ctx);
            let cmds = build_commands(ctx);
            reports.insert(preset.scale_percent(), auditor.audit_commands(&cmds));
        }
        reports
    }
}
