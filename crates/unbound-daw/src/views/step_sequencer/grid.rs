use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::step_sequencer::state::StepSequencerViewState;
use crate::views::step_sequencer::types::{BEAT_GROUP_SIZE, MAX_STEP_COUNT, STEP_PAGE_SIZE};
use crate::views::tracks::is_dark_theme;

pub const GRID_PADDING_PX: f32 = 8.0;
pub const GRID_CELL_GAP_PX: f32 = 4.0;
const TRANSPARENT: Draw2dColor = Draw2dColor::Rgba([0, 0, 0, 0]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepGridMetrics {
    pub origin: Vec2,
    pub plot_width: f32,
    pub plot_height: f32,
    pub visible_steps: usize,
    pub lane_count: usize,
    pub cell_width: f32,
    pub row_height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridHitTarget {
    pub lane_index: usize,
    pub step_index: usize,
    pub within_lane_length: bool,
}

impl StepGridMetrics {
    pub fn compute(canvas_size: Vec2, visible_steps: usize, lane_count: usize) -> Self {
        let w = canvas_size.x.max(160.0);
        let h = canvas_size.y.max(80.0);
        let cols = visible_steps.clamp(1, STEP_PAGE_SIZE);
        let rows = lane_count.max(1);
        let plot_width = (w - GRID_PADDING_PX * 2.0).max(32.0);
        let plot_height = (h - GRID_PADDING_PX * 2.0).max(32.0);
        let total_col_gaps = GRID_CELL_GAP_PX * cols.saturating_sub(1) as f32;
        let total_row_gaps = GRID_CELL_GAP_PX * rows.saturating_sub(1) as f32;
        let cell_width = ((plot_width - total_col_gaps) / cols as f32).max(6.0);
        let row_height = ((plot_height - total_row_gaps) / rows as f32).max(12.0);
        Self {
            origin: Vec2::new(GRID_PADDING_PX, GRID_PADDING_PX),
            plot_width,
            plot_height,
            visible_steps: cols,
            lane_count: rows,
            cell_width,
            row_height,
        }
    }

    pub fn step_cell_rect(&self, lane_index: usize, visible_col: usize) -> Rect {
        let x = self.origin.x + visible_col as f32 * (self.cell_width + GRID_CELL_GAP_PX);
        let y = self.origin.y + lane_index as f32 * (self.row_height + GRID_CELL_GAP_PX);
        Rect::new(x, y, self.cell_width, self.row_height)
    }

    pub fn hit_test(
        &self,
        pos: Vec2,
        page_offset: usize,
        lane_step_counts: &[u8],
    ) -> Option<GridHitTarget> {
        if lane_step_counts.is_empty() {
            return None;
        }
        let local_x = pos.x - self.origin.x;
        let local_y = pos.y - self.origin.y;
        if local_x < 0.0 || local_y < 0.0 {
            return None;
        }

        let col_stride = self.cell_width + GRID_CELL_GAP_PX;
        let row_stride = self.row_height + GRID_CELL_GAP_PX;
        let col = (local_x / col_stride).floor() as usize;
        let row = (local_y / row_stride).floor() as usize;
        if col >= self.visible_steps || row >= lane_step_counts.len() {
            return None;
        }

        let cell_offset_x = local_x - col as f32 * col_stride;
        let cell_offset_y = local_y - row as f32 * row_stride;
        if cell_offset_x > self.cell_width || cell_offset_y > self.row_height {
            return None;
        }

        let step_index = page_offset.saturating_add(col);
        if step_index >= MAX_STEP_COUNT {
            return None;
        }
        let lane_len = usize::from(lane_step_counts[row]);
        Some(GridHitTarget {
            lane_index: row,
            step_index,
            within_lane_length: step_index < lane_len,
        })
    }
}

pub fn step_grid_background_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 255])
    } else {
        Draw2dColor::Rgba([241, 245, 249, 255])
    }
}

pub fn step_beat_group_fill_color(beat_group: usize, is_dark: bool) -> Draw2dColor {
    let even_group = beat_group.is_multiple_of(2);
    if is_dark {
        if even_group {
            Draw2dColor::Rgba([30, 41, 59, 255])
        } else {
            Draw2dColor::Rgba([38, 52, 74, 255])
        }
    } else if even_group {
        Draw2dColor::Rgba([226, 232, 240, 255])
    } else {
        Draw2dColor::Rgba([203, 213, 225, 255])
    }
}

pub fn step_disabled_tail_fill_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([18, 24, 38, 175])
    } else {
        Draw2dColor::Rgba([226, 232, 240, 125])
    }
}

pub fn step_active_fill_color(lane_index: usize, velocity: u8, is_dark: bool) -> Draw2dColor {
    let intensity = 0.55 + 0.45 * (f32::from(velocity.clamp(1, 127)) / 127.0);
    let alpha = (intensity * 255.0).round().clamp(140.0, 255.0) as u8;
    match lane_index % 4 {
        0 => {
            if is_dark {
                Draw2dColor::Rgba([249, 115, 22, alpha])
            } else {
                Draw2dColor::Rgba([234, 88, 12, alpha])
            }
        }
        1 => {
            if is_dark {
                Draw2dColor::Rgba([56, 189, 248, alpha])
            } else {
                Draw2dColor::Rgba([2, 132, 199, alpha])
            }
        }
        2 => {
            if is_dark {
                Draw2dColor::Rgba([52, 211, 153, alpha])
            } else {
                Draw2dColor::Rgba([5, 150, 105, alpha])
            }
        }
        _ => {
            if is_dark {
                Draw2dColor::Rgba([167, 139, 250, alpha])
            } else {
                Draw2dColor::Rgba([124, 58, 237, alpha])
            }
        }
    }
}

pub fn step_playhead_column_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([250, 204, 21, 90])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 70])
    }
}

pub fn step_euclidean_preview_stroke_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([34, 211, 238, 255])
    } else {
        Draw2dColor::Rgba([8, 145, 178, 255])
    }
}

pub fn build_step_grid_commands(
    state: &StepSequencerViewState,
    canvas_size: Vec2,
    out: &mut Vec<Draw2dCommand>,
) {
    out.clear();
    let is_dark = is_dark_theme(state.theme);
    let w = canvas_size.x.max(160.0);
    let h = canvas_size.y.max(80.0);
    let (page_start, page_end) = state.visible_step_range();
    let visible_steps = page_end.saturating_sub(page_start).max(1);
    let metrics = StepGridMetrics::compute(Vec2::new(w, h), visible_steps, state.lanes.len());

    out.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: step_grid_background_color(is_dark),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (lane_idx, lane) in state.lanes.iter().enumerate() {
        let lane_len = usize::from(lane.step_count);
        let is_selected_lane = lane_idx == state.selected_lane_index;

        for visible_col in 0..visible_steps {
            let step_idx = page_start + visible_col;
            let rect = metrics.step_cell_rect(lane_idx, visible_col);
            let within_len = step_idx < lane_len;
            let cell = lane.steps[step_idx];
            let beat_group = step_idx / BEAT_GROUP_SIZE;

            let fill = if !within_len {
                step_disabled_tail_fill_color(is_dark)
            } else if cell.active {
                step_active_fill_color(lane_idx, cell.velocity, is_dark)
            } else {
                step_beat_group_fill_color(beat_group, is_dark)
            };

            let is_selected_step = state
                .selected_step
                .is_some_and(|sel| sel.lane_index == lane_idx && sel.step_index == step_idx);
            let is_euc_preview = state.euclidean.expanded
                && state.euclidean.preview_active
                && is_selected_lane
                && within_len
                && step_idx < state.euclidean.preview_len
                && state.euclidean.preview_buffer[step_idx];

            let (stroke, stroke_width) = if is_selected_step {
                (
                    if is_dark {
                        Draw2dColor::Rgba([250, 204, 21, 255])
                    } else {
                        Draw2dColor::Rgba([180, 83, 9, 255])
                    },
                    2.0,
                )
            } else if is_euc_preview {
                (step_euclidean_preview_stroke_color(is_dark), 2.0)
            } else if is_selected_lane && within_len {
                (Draw2dColor::Token(Token::OUTLINE), 1.0)
            } else {
                (
                    if is_dark {
                        Draw2dColor::Rgba([51, 65, 85, 110])
                    } else {
                        Draw2dColor::Rgba([148, 163, 184, 130])
                    },
                    0.75,
                )
            };

            let opacity = if !within_len {
                0.45
            } else if lane.mute {
                0.4
            } else {
                1.0
            };

            out.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [3.0; 4],
                fill,
                stroke,
                stroke_width,
                opacity,
            });

            if within_len && cell.active && cell.ratchet_count > 1 {
                let marker_h = 3.0;
                let marker_rect = Rect::new(
                    rect.origin.x + 2.0,
                    rect.origin.y + rect.height() - marker_h - 2.0,
                    (rect.width() - 4.0).max(2.0),
                    marker_h,
                );
                out.push(Draw2dCommand::Rect {
                    rect: marker_rect,
                    fill: if is_dark {
                        Draw2dColor::Rgba([255, 255, 255, 215])
                    } else {
                        Draw2dColor::Rgba([15, 23, 42, 185])
                    },
                    stroke: TRANSPARENT,
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }

        if lane_len > page_start && lane_len < page_end {
            let boundary_col = lane_len - page_start;
            let boundary_rect = metrics.step_cell_rect(lane_idx, boundary_col);
            let boundary_x = boundary_rect.origin.x - GRID_CELL_GAP_PX * 0.5;
            out.push(Draw2dCommand::Line {
                start: Vec2::new(boundary_x, boundary_rect.origin.y),
                end: Vec2::new(boundary_x, boundary_rect.origin.y + boundary_rect.height()),
                color: if is_dark {
                    Draw2dColor::Rgba([248, 113, 113, 220])
                } else {
                    Draw2dColor::Rgba([220, 38, 38, 220])
                },
                width: 2.0,
                opacity: 1.0,
            });
        }
    }

    if let Some(playhead) = state.playhead_step
        && playhead >= page_start
        && playhead < page_end
    {
        let col = playhead - page_start;
        let top_rect = metrics.step_cell_rect(0, col);
        let col_rect = Rect::new(
            top_rect.origin.x - 1.0,
            GRID_PADDING_PX * 0.5,
            top_rect.width() + 2.0,
            h - GRID_PADDING_PX,
        );
        out.push(Draw2dCommand::RoundedRect {
            rect: col_rect,
            radii: [3.0; 4],
            fill: step_playhead_column_color(is_dark),
            stroke: if is_dark {
                Draw2dColor::Rgba([250, 204, 21, 235])
            } else {
                Draw2dColor::Rgba([180, 83, 9, 235])
            },
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }
}

pub fn step_grid_draw_commands(
    state: &StepSequencerViewState,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(state.lanes.len() * STEP_PAGE_SIZE + 16);
    build_step_grid_commands(state, canvas_size, &mut cmds);
    cmds
}
