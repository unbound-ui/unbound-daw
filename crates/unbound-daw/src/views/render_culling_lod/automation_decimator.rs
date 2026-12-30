use unbound_ui::math::Vec2;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::spatial::ViewportBounds;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPointInput {
    pub tick: u64,
    pub value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationDecimationConfig {
    pub tolerance_px: f32,
    pub lane_top_y: f32,
    pub lane_height_px: f32,
    pub dashed: bool,
    pub dash_length_px: f32,
    pub gap_length_px: f32,
    pub merge_dashes_below_px: f32,
    pub max_dash_segments: usize,
    pub stroke_token: Token,
    pub stroke_width: f32,
}

impl Default for AutomationDecimationConfig {
    fn default() -> Self {
        Self {
            tolerance_px: 0.75,
            lane_top_y: 0.0,
            lane_height_px: 80.0,
            dashed: false,
            dash_length_px: 6.0,
            gap_length_px: 4.0,
            merge_dashes_below_px: 12.0,
            max_dash_segments: 64,
            stroke_token: Token::ACCENT,
            stroke_width: 1.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AutomationDecimationResult {
    pub decimated_points: Vec<Vec2>,
    pub visible_input_count: usize,
    pub output_point_count: usize,
    pub max_deviation_px: f32,
    pub commands: Vec<Draw2dCommand>,
}

impl AutomationDecimationResult {
    #[must_use]
    pub fn primitive_reduction_ratio(&self) -> f32 {
        let baseline_primitives = self.visible_input_count.saturating_sub(1).max(1);
        let emitted = self.commands.len();
        if emitted >= baseline_primitives {
            return 0.0;
        }
        1.0 - (emitted as f32 / baseline_primitives as f32)
    }

    #[must_use]
    pub fn point_reduction_ratio(&self) -> f32 {
        if self.visible_input_count == 0 {
            return 0.0;
        }
        if self.output_point_count >= self.visible_input_count {
            return 0.0;
        }
        1.0 - (self.output_point_count as f32 / self.visible_input_count as f32)
    }
}

pub struct AutomationDecimator;

impl AutomationDecimator {
    #[must_use]
    pub fn clip_sorted_to_viewport<'a>(
        sorted_points: &'a [AutomationPointInput],
        viewport: &ViewportBounds,
    ) -> &'a [AutomationPointInput] {
        if sorted_points.is_empty() {
            return &[];
        }
        let first_in = sorted_points.partition_point(|p| p.tick < viewport.start_tick);
        let first_after = sorted_points.partition_point(|p| p.tick <= viewport.end_tick);
        let start_idx = first_in.saturating_sub(1);
        let end_idx = (first_after + 1).min(sorted_points.len());
        if start_idx >= end_idx {
            return &[];
        }
        &sorted_points[start_idx..end_idx]
    }

    #[must_use]
    pub fn decimate_sorted(
        sorted_points: &[AutomationPointInput],
        viewport: &ViewportBounds,
        config: &AutomationDecimationConfig,
    ) -> AutomationDecimationResult {
        let clipped = Self::clip_sorted_to_viewport(sorted_points, viewport);
        let visible_input_count = clipped.len();
        if visible_input_count == 0 {
            return AutomationDecimationResult {
                decimated_points: Vec::new(),
                visible_input_count: 0,
                output_point_count: 0,
                max_deviation_px: 0.0,
                commands: Vec::new(),
            };
        }

        let safe_height = if config.lane_height_px.is_finite() {
            config.lane_height_px.max(1.0)
        } else {
            1.0
        };
        let safe_top = if config.lane_top_y.is_finite() {
            config.lane_top_y
        } else {
            0.0
        };
        let tolerance = if config.tolerance_px.is_finite() {
            config.tolerance_px.clamp(0.05, 1.0)
        } else {
            0.75
        };

        let mut projected: Vec<Vec2> = Vec::with_capacity(visible_input_count);
        for pt in clipped {
            let x = viewport.tick_to_x(pt.tick);
            let clamped_val = if pt.value.is_finite() {
                pt.value.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let y = safe_top + (1.0 - clamped_val) * safe_height;
            projected.push(Vec2::new(x, y));
        }

        let simplified = douglas_peucker_iterative(&projected, tolerance);
        let max_deviation_px = compute_max_polyline_deviation(&projected, &simplified);
        let commands = emit_merged_curve_commands(&simplified, config);
        let output_point_count = simplified.len();

        AutomationDecimationResult {
            decimated_points: simplified,
            visible_input_count,
            output_point_count,
            max_deviation_px,
            commands,
        }
    }

    #[must_use]
    pub fn decimate_unsorted(
        points: &[AutomationPointInput],
        viewport: &ViewportBounds,
        config: &AutomationDecimationConfig,
    ) -> AutomationDecimationResult {
        let mut sorted = points.to_vec();
        sorted.sort_by_key(|p| p.tick);
        Self::decimate_sorted(&sorted, viewport, config)
    }
}

fn douglas_peucker_iterative(points: &[Vec2], tolerance_px: f32) -> Vec<Vec2> {
    let n = points.len();
    if n <= 2 {
        return points.to_vec();
    }

    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;

    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(64);
    stack.push((0, n - 1));

    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let a = points[start];
        let b = points[end];
        let mut max_dist = -1.0_f32;
        let mut split_idx = start;

        for (idx, &p) in points.iter().enumerate().take(end).skip(start + 1) {
            let dist = perpendicular_distance(p, a, b);
            if dist > max_dist {
                max_dist = dist;
                split_idx = idx;
            }
        }

        if max_dist > tolerance_px && split_idx > start && split_idx < end {
            keep[split_idx] = true;
            stack.push((start, split_idx));
            stack.push((split_idx, end));
        }
    }

    let mut out = Vec::with_capacity(n / 4 + 2);
    for (idx, &pt) in points.iter().enumerate() {
        if keep[idx] {
            out.push(pt);
        }
    }
    out
}

fn perpendicular_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return ((p.x - a.x).powi(2) + (p.y - a.y).powi(2)).sqrt();
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x + t * dx;
    let proj_y = a.y + t * dy;
    ((p.x - proj_x).powi(2) + (p.y - proj_y).powi(2)).sqrt()
}

fn compute_max_polyline_deviation(original: &[Vec2], simplified: &[Vec2]) -> f32 {
    if original.len() <= 2 || simplified.len() < 2 {
        return 0.0;
    }
    let mut max_err = 0.0_f32;
    let mut seg_idx = 0_usize;

    for &pt in original {
        while seg_idx + 2 < simplified.len() && pt.x > simplified[seg_idx + 1].x {
            seg_idx += 1;
        }
        let dist = perpendicular_distance(pt, simplified[seg_idx], simplified[seg_idx + 1]);
        if dist > max_err {
            max_err = dist;
        }
    }
    max_err
}

fn emit_merged_curve_commands(
    points: &[Vec2],
    config: &AutomationDecimationConfig,
) -> Vec<Draw2dCommand> {
    if points.len() < 2 {
        return Vec::new();
    }
    if !config.dashed {
        return vec![Draw2dCommand::Polyline {
            points: points.to_vec(),
            color: Draw2dColor::Token(config.stroke_token),
            width: config.stroke_width.max(0.75),
            closed: false,
            opacity: 0.92,
        }];
    }

    let dash_len = config.dash_length_px.max(2.0);
    let gap_len = config.gap_length_px.max(2.0);
    let total_len: f32 = points
        .windows(2)
        .map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt())
        .sum();
    let estimated_dashes = (total_len / (dash_len + gap_len)).ceil() as usize;

    if estimated_dashes > config.max_dash_segments || total_len < config.merge_dashes_below_px * 2.0
    {
        return vec![Draw2dCommand::Polyline {
            points: points.to_vec(),
            color: Draw2dColor::Token(config.stroke_token),
            width: config.stroke_width.max(0.75),
            closed: false,
            opacity: 0.68,
        }];
    }

    let mut cmds = Vec::with_capacity(estimated_dashes.min(config.max_dash_segments));
    let mut draw_phase = true;
    let mut phase_rem = dash_len;

    for pair in points.windows(2) {
        let mut cursor = pair[0];
        let target = pair[1];
        let dx = target.x - cursor.x;
        let dy = target.y - cursor.y;
        let mut seg_rem = (dx * dx + dy * dy).sqrt();
        if seg_rem <= 1e-4 {
            continue;
        }
        let ux = dx / seg_rem;
        let uy = dy / seg_rem;

        while seg_rem > 1e-4 && cmds.len() < config.max_dash_segments {
            let step = seg_rem.min(phase_rem);
            let next = Vec2::new(cursor.x + ux * step, cursor.y + uy * step);
            if draw_phase {
                cmds.push(Draw2dCommand::Line {
                    start: cursor,
                    end: next,
                    color: Draw2dColor::Token(config.stroke_token),
                    width: config.stroke_width.max(0.75),
                    opacity: 0.78,
                });
            }
            cursor = next;
            seg_rem -= step;
            phase_rem -= step;
            if phase_rem <= 1e-4 {
                draw_phase = !draw_phase;
                phase_rem = if draw_phase { dash_len } else { gap_len };
            }
        }
    }

    cmds
}
