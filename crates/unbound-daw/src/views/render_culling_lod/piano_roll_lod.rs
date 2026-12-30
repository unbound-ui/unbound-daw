use std::collections::BTreeMap;

use unbound_daw_core::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::spatial::{SpatialTickIndex, ViewportBounds};

pub const PIANO_ROLL_DEFAULT_PRIMITIVE_BUDGET: usize = 760;
pub const PIANO_ROLL_VELOCITY_LANE_RATIO: f32 = 0.22;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PianoRollNoteInput {
    pub note_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub selected: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PianoRollProtectedOverlays {
    pub playhead_tick: Option<u64>,
    pub selection_rect: Option<Rect>,
    pub drag_ghost_rects: Vec<Rect>,
}

impl PianoRollProtectedOverlays {
    #[must_use]
    pub fn required_primitive_slots(&self) -> usize {
        let mut slots = 0_usize;
        if self.playhead_tick.is_some() {
            slots += 2;
        }
        if self.selection_rect.is_some() {
            slots += 1;
        }
        slots += self.drag_ghost_rects.len();
        slots
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PianoRollLodColumn {
    pub column_index: u32,
    pub x_px: f32,
    pub width_px: f32,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub note_count: u32,
    pub has_selected: bool,
    pub max_end_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PianoRollLodMetrics {
    pub visible_note_count: usize,
    pub cluster_column_count: usize,
    pub clustered_mode: bool,
    pub protected_commands: usize,
    pub total_commands: usize,
}

#[derive(Debug, Clone)]
pub struct PianoRollLodOutput {
    pub commands: Vec<Draw2dCommand>,
    pub columns: Vec<PianoRollLodColumn>,
    pub metrics: PianoRollLodMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PianoRollLodCluster {
    pub primitive_budget: usize,
    pub direct_note_threshold: usize,
    pub min_column_width_px: f32,
}

impl Default for PianoRollLodCluster {
    fn default() -> Self {
        Self {
            primitive_budget: PIANO_ROLL_DEFAULT_PRIMITIVE_BUDGET,
            direct_note_threshold: 180,
            min_column_width_px: 3.0,
        }
    }
}

impl PianoRollLodCluster {
    #[must_use]
    pub fn new(primitive_budget: usize) -> Self {
        Self {
            primitive_budget: primitive_budget.max(16),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn aggregate_columns(
        &self,
        viewport: &ViewportBounds,
        visible_notes: &[&PianoRollNoteInput],
        max_columns: usize,
    ) -> Vec<PianoRollLodColumn> {
        if visible_notes.is_empty() || max_columns == 0 {
            return Vec::new();
        }
        let col_count = max_columns
            .min(
                (viewport.width_px / self.min_column_width_px.max(1.0))
                    .floor()
                    .max(1.0) as usize,
            )
            .max(1);
        let col_width_px = (viewport.width_px / col_count as f32).max(1.0);
        let mut buckets: BTreeMap<u32, PianoRollLodColumn> = BTreeMap::new();

        for note in visible_notes {
            let x0 = viewport
                .tick_to_x(note.start_tick)
                .clamp(0.0, viewport.width_px);
            let col_idx = ((x0 / col_width_px).floor().max(0.0) as u32).min((col_count - 1) as u32);
            let entry = buckets
                .entry(col_idx)
                .or_insert_with(|| PianoRollLodColumn {
                    column_index: col_idx,
                    x_px: col_idx as f32 * col_width_px,
                    width_px: (col_width_px - 0.5).max(1.0),
                    min_pitch: note.pitch,
                    max_pitch: note.pitch,
                    min_velocity: note.velocity,
                    max_velocity: note.velocity,
                    note_count: 0,
                    has_selected: false,
                    max_end_tick: note.end_tick,
                });
            entry.min_pitch = entry.min_pitch.min(note.pitch);
            entry.max_pitch = entry.max_pitch.max(note.pitch);
            entry.min_velocity = entry.min_velocity.min(note.velocity);
            entry.max_velocity = entry.max_velocity.max(note.velocity);
            entry.note_count = entry.note_count.saturating_add(1);
            entry.has_selected = entry.has_selected || note.selected;
            entry.max_end_tick = entry.max_end_tick.max(note.end_tick);
        }

        buckets.into_values().collect()
    }

    #[must_use]
    pub fn build_draw_commands(
        &self,
        viewport: &ViewportBounds,
        note_index: &SpatialTickIndex<PianoRollNoteInput>,
        overlays: &PianoRollProtectedOverlays,
    ) -> PianoRollLodOutput {
        let protected_slots = overlays.required_primitive_slots();
        let effective_budget = self.primitive_budget.max(protected_slots);
        let content_budget = effective_budget.saturating_sub(protected_slots);
        let mut cmds = Vec::with_capacity(effective_budget.min(1_024));

        let note_area_h = (viewport.height_px * (1.0 - PIANO_ROLL_VELOCITY_LANE_RATIO)).max(16.0);
        let velocity_y = note_area_h;
        let velocity_h = (viewport.height_px - note_area_h).max(8.0);

        if cmds.len() < content_budget {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(0.0, 0.0, viewport.width_px, viewport.height_px),
                radii: [4.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE),
                stroke: Draw2dColor::Token(Token::OUTLINE),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
        if cmds.len() < content_budget {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(0.0, velocity_y),
                end: Vec2::new(viewport.width_px, velocity_y),
                color: Draw2dColor::Token(Token::DIVIDER),
                width: 1.0,
                opacity: 0.85,
            });
        }

        push_piano_roll_adaptive_grid(&mut cmds, viewport, note_area_h, content_budget);

        let visible_spans = note_index.query_viewport(viewport);
        let visible_notes: Vec<&PianoRollNoteInput> = visible_spans
            .iter()
            .map(|s| &s.payload)
            .filter(|n| viewport.is_pitch_visible(n.pitch))
            .collect();

        let (min_pitch, max_pitch) = viewport.pitch_range.unwrap_or((0, 127));
        let pitch_span = f32::from(max_pitch.saturating_sub(min_pitch).max(1));

        let remaining_budget = content_budget.saturating_sub(cmds.len());
        let clustered_mode = visible_notes.len() > self.direct_note_threshold
            || visible_notes.len().saturating_mul(2) > remaining_budget;

        let columns = if clustered_mode {
            let max_cols = remaining_budget.saturating_sub(2).max(1);
            let cols = self.aggregate_columns(viewport, &visible_notes, max_cols);
            let mut vel_envelope: Vec<Vec2> = Vec::with_capacity(cols.len());

            for col in &cols {
                if cmds.len() + 1 >= content_budget {
                    break;
                }
                let top_norm =
                    1.0 - f32::from(col.max_pitch.saturating_sub(min_pitch)) / pitch_span;
                let bot_norm =
                    1.0 - f32::from(col.min_pitch.saturating_sub(min_pitch)) / pitch_span;
                let y0 = (top_norm * note_area_h).clamp(0.0, note_area_h);
                let y1 = (bot_norm * note_area_h).clamp(0.0, note_area_h);
                let rect_h = (y1 - y0).max(2.0);

                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(col.x_px, y0, col.width_px, rect_h),
                    fill: Draw2dColor::Token(if col.has_selected {
                        Token::SELECTION
                    } else {
                        Token::PRIMARY
                    }),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.85,
                });

                let vel_norm = f32::from(col.max_velocity) / 127.0;
                let vx = col.x_px + col.width_px * 0.5;
                let vy = velocity_y + velocity_h * (1.0 - vel_norm);
                vel_envelope.push(Vec2::new(vx, vy));
            }

            if vel_envelope.len() >= 2 && cmds.len() < content_budget {
                cmds.push(Draw2dCommand::Polyline {
                    points: vel_envelope,
                    color: Draw2dColor::Token(Token::ACCENT),
                    width: 1.5,
                    closed: false,
                    opacity: 0.9,
                });
            }
            cols
        } else {
            let row_h = (note_area_h / (pitch_span + 1.0)).max(2.0);
            for note in &visible_notes {
                if cmds.len() + 2 > content_budget {
                    break;
                }
                let x0 = viewport
                    .tick_to_x(note.start_tick)
                    .clamp(0.0, viewport.width_px);
                let x1 = viewport
                    .tick_to_x(note.end_tick)
                    .clamp(0.0, viewport.width_px);
                let w = (x1 - x0).max(2.0);
                let top_norm = 1.0 - f32::from(note.pitch.saturating_sub(min_pitch)) / pitch_span;
                let y = (top_norm * (note_area_h - row_h)).clamp(0.0, note_area_h - row_h);

                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(x0, y, w, row_h),
                    radii: [2.0; 4],
                    fill: Draw2dColor::Token(if note.selected {
                        Token::SELECTION
                    } else {
                        Token::PRIMARY
                    }),
                    stroke: Draw2dColor::Token(Token::OUTLINE),
                    stroke_width: 0.75,
                    opacity: 0.92,
                });

                let vel_h = (f32::from(note.velocity) / 127.0) * (velocity_h - 4.0);
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x0, velocity_y + velocity_h - vel_h, 2.5, vel_h.max(1.0)),
                    fill: Draw2dColor::Token(if note.selected {
                        Token::SELECTION
                    } else {
                        Token::ACCENT
                    }),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.85,
                });
            }
            Vec::new()
        };

        let protected_start = cmds.len();
        push_protected_piano_roll_overlays(&mut cmds, viewport, overlays);
        let protected_commands = cmds.len().saturating_sub(protected_start);

        let metrics = PianoRollLodMetrics {
            visible_note_count: visible_notes.len(),
            cluster_column_count: columns.len(),
            clustered_mode,
            protected_commands,
            total_commands: cmds.len(),
        };

        PianoRollLodOutput {
            commands: cmds,
            columns,
            metrics,
        }
    }
}

fn push_piano_roll_adaptive_grid(
    cmds: &mut Vec<Draw2dCommand>,
    viewport: &ViewportBounds,
    note_area_h: f32,
    budget: usize,
) {
    let min_grid_px = 36.0_f32;
    let candidates = [PPQ / 8, PPQ / 4, PPQ / 2, PPQ, PPQ * 4, PPQ * 16, PPQ * 64];
    let mut step = PPQ * 64;
    for candidate in candidates {
        if candidate > 0 && candidate as f32 * viewport.pixels_per_tick >= min_grid_px {
            step = candidate;
            break;
        }
    }
    let first = (viewport.start_tick / step).saturating_mul(step);
    let mut tick = first;
    let mut count = 0_usize;
    let max_lines = ((viewport.width_px / min_grid_px).ceil() as usize).clamp(4, 48);

    while tick <= viewport.end_tick && count < max_lines && cmds.len() < budget {
        let x = viewport.tick_to_x(tick);
        if x >= 0.0 && x <= viewport.width_px {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, 0.0),
                end: Vec2::new(x, note_area_h),
                color: Draw2dColor::Token(Token::GRID),
                width: 0.75,
                opacity: 0.45,
            });
            count += 1;
        }
        tick = tick.saturating_add(step);
    }
}

fn push_protected_piano_roll_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    viewport: &ViewportBounds,
    overlays: &PianoRollProtectedOverlays,
) {
    if let Some(sel_rect) = overlays.selection_rect {
        cmds.push(Draw2dCommand::Rect {
            rect: sel_rect,
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: Draw2dColor::Token(Token::PRIMARY),
            stroke_width: 1.25,
            opacity: 0.28,
        });
    }

    for ghost in &overlays.drag_ghost_rects {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *ghost,
            radii: [2.0; 4],
            fill: Draw2dColor::Token(Token::ACCENT_SOFT),
            stroke: Draw2dColor::Token(Token::ACCENT),
            stroke_width: 1.25,
            opacity: 0.75,
        });
    }

    if let Some(playhead_tick) = overlays.playhead_tick {
        let x = viewport
            .tick_to_x(playhead_tick)
            .clamp(0.0, viewport.width_px);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, viewport.height_px),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new((x - 4.0).max(0.0), 0.0, 8.0, 8.0),
            fill: Draw2dColor::Token(Token::WARNING),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}
