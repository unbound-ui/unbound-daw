use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::step_sequencer::state::StepSequencerViewState;
use crate::views::step_sequencer::types::{
    MAX_MICRO_TIMING_TICKS, MAX_PITCH_OFFSET, MAX_RATCHET_COUNT, MAX_STEP_COUNT,
    MAX_STEP_PROBABILITY, MAX_STEP_VELOCITY, MIN_MICRO_TIMING_TICKS, MIN_PITCH_OFFSET,
    MIN_RATCHET_COUNT, MIN_STEP_PROBABILITY, MIN_STEP_VELOCITY, STEP_PAGE_SIZE, StepCellView,
    StepSublaneKind,
};
use crate::views::tracks::is_dark_theme;

pub const SUBLANE_PADDING_PX: f32 = 8.0;
pub const SUBLANE_BAR_GAP_PX: f32 = 4.0;
const TRANSPARENT: Draw2dColor = Draw2dColor::Rgba([0, 0, 0, 0]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SublaneMetrics {
    pub origin: Vec2,
    pub plot_width: f32,
    pub plot_height: f32,
    pub visible_steps: usize,
    pub bar_width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SublaneHitTarget {
    pub step_index: usize,
    pub normalized_value: f32,
}

impl SublaneMetrics {
    pub fn compute(canvas_size: Vec2, visible_steps: usize) -> Self {
        let w = canvas_size.x.max(160.0);
        let h = canvas_size.y.max(56.0);
        let cols = visible_steps.clamp(1, STEP_PAGE_SIZE);
        let plot_width = (w - SUBLANE_PADDING_PX * 2.0).max(32.0);
        let plot_height = (h - SUBLANE_PADDING_PX * 2.0).max(24.0);
        let total_gaps = SUBLANE_BAR_GAP_PX * cols.saturating_sub(1) as f32;
        let bar_width = ((plot_width - total_gaps) / cols as f32).max(6.0);
        Self {
            origin: Vec2::new(SUBLANE_PADDING_PX, SUBLANE_PADDING_PX),
            plot_width,
            plot_height,
            visible_steps: cols,
            bar_width,
        }
    }

    pub fn column_rect(&self, visible_col: usize) -> Rect {
        let x = self.origin.x + visible_col as f32 * (self.bar_width + SUBLANE_BAR_GAP_PX);
        Rect::new(x, self.origin.y, self.bar_width, self.plot_height)
    }

    pub fn hit_test(&self, pos: Vec2, page_offset: usize) -> Option<SublaneHitTarget> {
        let local_x = pos.x - self.origin.x;
        let local_y = pos.y - self.origin.y;
        if local_x < 0.0 || local_x > self.plot_width {
            return None;
        }
        if local_y < -4.0 || local_y > self.plot_height + 4.0 {
            return None;
        }
        let stride = self.bar_width + SUBLANE_BAR_GAP_PX;
        let col = (local_x / stride).floor() as usize;
        if col >= self.visible_steps {
            return None;
        }
        let step_index = page_offset.saturating_add(col);
        if step_index >= MAX_STEP_COUNT {
            return None;
        }
        let clamped_y = local_y.clamp(0.0, self.plot_height);
        let normalized = 1.0 - (clamped_y / self.plot_height);
        Some(SublaneHitTarget {
            step_index,
            normalized_value: normalized.clamp(0.0, 1.0),
        })
    }
}

pub fn cell_param_to_normalized(cell: StepCellView, kind: StepSublaneKind) -> f32 {
    match kind {
        StepSublaneKind::Velocity => {
            f32::from(cell.velocity.clamp(MIN_STEP_VELOCITY, MAX_STEP_VELOCITY))
                / f32::from(MAX_STEP_VELOCITY)
        }
        StepSublaneKind::Probability => cell
            .probability
            .clamp(MIN_STEP_PROBABILITY, MAX_STEP_PROBABILITY),
        StepSublaneKind::MicroTiming => {
            let clamped = cell
                .micro_timing_ticks
                .clamp(MIN_MICRO_TIMING_TICKS, MAX_MICRO_TIMING_TICKS);
            let span = f32::from(MAX_MICRO_TIMING_TICKS - MIN_MICRO_TIMING_TICKS);
            (f32::from(clamped - MIN_MICRO_TIMING_TICKS) / span).clamp(0.0, 1.0)
        }
        StepSublaneKind::Ratchet => {
            let clamped = cell
                .ratchet_count
                .clamp(MIN_RATCHET_COUNT, MAX_RATCHET_COUNT);
            f32::from(clamped) / f32::from(MAX_RATCHET_COUNT)
        }
        StepSublaneKind::PitchOffset => {
            let clamped = cell.pitch_offset.clamp(MIN_PITCH_OFFSET, MAX_PITCH_OFFSET);
            let span = f32::from(MAX_PITCH_OFFSET - MIN_PITCH_OFFSET);
            (f32::from(clamped - MIN_PITCH_OFFSET) / span).clamp(0.0, 1.0)
        }
    }
}

pub fn set_cell_param_from_normalized(
    cell: &mut StepCellView,
    kind: StepSublaneKind,
    normalized: f32,
) {
    let t = if normalized.is_finite() {
        normalized.clamp(0.0, 1.0)
    } else {
        0.5
    };
    match kind {
        StepSublaneKind::Velocity => {
            let raw = (t * f32::from(MAX_STEP_VELOCITY)).round() as i32;
            cell.velocity =
                raw.clamp(i32::from(MIN_STEP_VELOCITY), i32::from(MAX_STEP_VELOCITY)) as u8;
        }
        StepSublaneKind::Probability => {
            cell.probability = t.clamp(MIN_STEP_PROBABILITY, MAX_STEP_PROBABILITY);
        }
        StepSublaneKind::MicroTiming => {
            let span = f32::from(MAX_MICRO_TIMING_TICKS - MIN_MICRO_TIMING_TICKS);
            let raw = (f32::from(MIN_MICRO_TIMING_TICKS) + t * span).round() as i32;
            cell.micro_timing_ticks = raw.clamp(
                i32::from(MIN_MICRO_TIMING_TICKS),
                i32::from(MAX_MICRO_TIMING_TICKS),
            ) as i16;
        }
        StepSublaneKind::Ratchet => {
            let span = f32::from(MAX_RATCHET_COUNT - MIN_RATCHET_COUNT);
            let raw = (f32::from(MIN_RATCHET_COUNT) + t * span).round() as i32;
            cell.ratchet_count =
                raw.clamp(i32::from(MIN_RATCHET_COUNT), i32::from(MAX_RATCHET_COUNT)) as u8;
        }
        StepSublaneKind::PitchOffset => {
            let span = f32::from(MAX_PITCH_OFFSET - MIN_PITCH_OFFSET);
            let raw = (f32::from(MIN_PITCH_OFFSET) + t * span).round() as i32;
            cell.pitch_offset =
                raw.clamp(i32::from(MIN_PITCH_OFFSET), i32::from(MAX_PITCH_OFFSET)) as i8;
        }
    }
}

pub fn sublane_background_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 255])
    } else {
        Draw2dColor::Rgba([248, 250, 252, 255])
    }
}

pub fn sublane_center_line_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([100, 116, 139, 170])
    } else {
        Draw2dColor::Rgba([148, 163, 184, 195])
    }
}

pub fn sublane_accent_color(kind: StepSublaneKind, is_dark: bool) -> Draw2dColor {
    match kind {
        StepSublaneKind::Velocity => {
            if is_dark {
                Draw2dColor::Rgba([251, 146, 60, 230])
            } else {
                Draw2dColor::Rgba([234, 88, 12, 215])
            }
        }
        StepSublaneKind::Probability => {
            if is_dark {
                Draw2dColor::Rgba([56, 189, 248, 230])
            } else {
                Draw2dColor::Rgba([2, 132, 199, 215])
            }
        }
        StepSublaneKind::MicroTiming => {
            if is_dark {
                Draw2dColor::Rgba([52, 211, 153, 230])
            } else {
                Draw2dColor::Rgba([5, 150, 105, 215])
            }
        }
        StepSublaneKind::Ratchet => {
            if is_dark {
                Draw2dColor::Rgba([244, 114, 182, 230])
            } else {
                Draw2dColor::Rgba([219, 39, 119, 215])
            }
        }
        StepSublaneKind::PitchOffset => {
            if is_dark {
                Draw2dColor::Rgba([167, 139, 250, 230])
            } else {
                Draw2dColor::Rgba([124, 58, 237, 215])
            }
        }
    }
}

pub fn build_sublane_commands(
    state: &StepSequencerViewState,
    canvas_size: Vec2,
    out: &mut Vec<Draw2dCommand>,
) {
    out.clear();
    let is_dark = is_dark_theme(state.theme);
    let w = canvas_size.x.max(160.0);
    let h = canvas_size.y.max(56.0);
    let (page_start, page_end) = state.visible_step_range();
    let visible_steps = page_end.saturating_sub(page_start).max(1);
    let metrics = SublaneMetrics::compute(Vec2::new(w, h), visible_steps);

    out.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: sublane_background_color(is_dark),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if state.active_sublane.is_bipolar() {
        let mid_y = metrics.origin.y + metrics.plot_height * 0.5;
        out.push(Draw2dCommand::Line {
            start: Vec2::new(metrics.origin.x, mid_y),
            end: Vec2::new(metrics.origin.x + metrics.plot_width, mid_y),
            color: sublane_center_line_color(is_dark),
            width: 1.0,
            opacity: 1.0,
        });
    }

    let Some(lane) = state.selected_lane() else {
        return;
    };
    let lane_len = usize::from(lane.step_count);
    let accent = sublane_accent_color(state.active_sublane, is_dark);

    for visible_col in 0..visible_steps {
        let step_idx = page_start + visible_col;
        let col_rect = metrics.column_rect(visible_col);
        let within_len = step_idx < lane_len;
        let cell = lane.steps[step_idx];
        let norm = cell_param_to_normalized(cell, state.active_sublane);

        out.push(Draw2dCommand::Rect {
            rect: col_rect,
            fill: if !within_len {
                if is_dark {
                    Draw2dColor::Rgba([20, 27, 45, 110])
                } else {
                    Draw2dColor::Rgba([226, 232, 240, 90])
                }
            } else if is_dark {
                Draw2dColor::Rgba([30, 41, 59, 130])
            } else {
                Draw2dColor::Rgba([226, 232, 240, 150])
            },
            stroke: TRANSPARENT,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        if !within_len {
            continue;
        }

        let bar_rect = if state.active_sublane.is_bipolar() {
            let mid_y = col_rect.origin.y + col_rect.height() * 0.5;
            let delta = (norm - 0.5) * col_rect.height();
            if delta >= 0.0 {
                let bh = delta.max(2.0);
                Rect::new(
                    col_rect.origin.x + 1.0,
                    mid_y - bh,
                    (col_rect.width() - 2.0).max(2.0),
                    bh,
                )
            } else {
                let bh = (-delta).max(2.0);
                Rect::new(
                    col_rect.origin.x + 1.0,
                    mid_y,
                    (col_rect.width() - 2.0).max(2.0),
                    bh,
                )
            }
        } else {
            let bh = (norm * col_rect.height()).max(2.0);
            Rect::new(
                col_rect.origin.x + 1.0,
                col_rect.origin.y + col_rect.height() - bh,
                (col_rect.width() - 2.0).max(2.0),
                bh,
            )
        };

        let is_selected = state.selected_step.is_some_and(|sel| {
            sel.lane_index == state.selected_lane_index && sel.step_index == step_idx
        });

        out.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [2.0; 4],
            fill: accent,
            stroke: if is_selected {
                if is_dark {
                    Draw2dColor::Rgba([250, 204, 21, 255])
                } else {
                    Draw2dColor::Rgba([180, 83, 9, 255])
                }
            } else {
                TRANSPARENT
            },
            stroke_width: if is_selected { 1.5 } else { 0.0 },
            opacity: if cell.active { 0.95 } else { 0.35 },
        });
    }
}

pub fn sublane_draw_commands(
    state: &StepSequencerViewState,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(STEP_PAGE_SIZE * 2 + 8);
    build_sublane_commands(state, canvas_size, &mut cmds);
    cmds
}
