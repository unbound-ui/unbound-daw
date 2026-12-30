use std::collections::BTreeSet;

use unbound_daw_core::midi_compose_pro::{ClipEditRole, ScaleFoldProjection};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll::is_black_key;
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, track_accent_bar_draw, track_color_draw,
};

use super::copy::format_pitch_label;
use super::state::MidiComposeProViewState;

const KEYBOARD_WIDTH_PX: f32 = 54.0;
const RULER_HEIGHT_PX: f32 = 24.0;
const DASH_LEN_PX: f32 = 5.0;
const DASH_GAP_PX: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
pub struct MidiComposeProCanvasProps {
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

fn is_dark(theme: ThemeKind) -> bool {
    matches!(theme, ThemeKind::Dark)
}

fn in_scale_row_color(theme: ThemeKind, is_root: bool) -> Draw2dColor {
    if is_root {
        if is_dark(theme) {
            Draw2dColor::Rgba([72, 134, 212, 54])
        } else {
            Draw2dColor::Rgba([48, 118, 206, 38])
        }
    } else if is_dark(theme) {
        Draw2dColor::Rgba([58, 108, 168, 28])
    } else {
        Draw2dColor::Rgba([48, 112, 194, 18])
    }
}

fn out_of_scale_row_color(theme: ThemeKind) -> Draw2dColor {
    if is_dark(theme) {
        Draw2dColor::Rgba([16, 18, 24, 90])
    } else {
        Draw2dColor::Rgba([210, 216, 226, 70])
    }
}

fn preview_fill_color(theme: ThemeKind) -> Draw2dColor {
    if is_dark(theme) {
        Draw2dColor::Rgba([245, 176, 65, 118])
    } else {
        Draw2dColor::Rgba([216, 124, 24, 110])
    }
}

fn preview_stroke_color(theme: ThemeKind) -> Draw2dColor {
    if is_dark(theme) {
        Draw2dColor::Rgba([255, 208, 112, 235])
    } else {
        Draw2dColor::Rgba([176, 92, 10, 235])
    }
}

fn selection_stroke_color(theme: ThemeKind) -> Draw2dColor {
    if is_dark(theme) {
        Draw2dColor::Rgba([255, 255, 255, 230])
    } else {
        Draw2dColor::Rgba([20, 42, 78, 230])
    }
}

fn push_dashed_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    color: Draw2dColor,
    opacity: f32,
    budget: usize,
) {
    let x0 = rect.origin.x;
    let y0 = rect.origin.y;
    let x1 = x0 + rect.width();
    let y1 = y0 + rect.height();
    let step = DASH_LEN_PX + DASH_GAP_PX;
    let mut x = x0;
    let mut count = 0usize;
    while x < x1 && count < 8 && cmds.len().saturating_add(2) <= budget {
        let seg_end = (x + DASH_LEN_PX).min(x1);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, y0),
            end: Vec2::new(seg_end, y0),
            color,
            width: 1.0,
            opacity,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, y1),
            end: Vec2::new(seg_end, y1),
            color,
            width: 1.0,
            opacity,
        });
        x += step;
        count += 1;
    }
}

pub fn build_midi_compose_pro_canvas_commands(
    state: &MidiComposeProViewState,
    project: &Project,
    props: MidiComposeProCanvasProps,
) -> Vec<Draw2dCommand> {
    let width = props.canvas_size.x.max(320.0);
    let height = props.canvas_size.y.max(200.0);
    let budget = MAX_FRAME_PRIMITIVES_BUDGET;
    let mut cmds = Vec::with_capacity(512);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, RULER_HEIGHT_PX),
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let notes = state.collect_visible_notes(project);
    let mut extra_pitches = BTreeSet::new();
    for note in &notes {
        extra_pitches.insert(note.pitch);
    }

    let projection = ScaleFoldProjection::build(state.scale_lock, &extra_pitches);
    let visible_rows: Vec<_> = projection
        .rows()
        .iter()
        .copied()
        .filter(|row| row.pitch >= state.focus_min_pitch && row.pitch <= state.focus_max_pitch)
        .collect();
    let rows_slice: Vec<_> = if visible_rows.is_empty() {
        projection.rows().iter().copied().take(24).collect()
    } else {
        visible_rows
    };

    let grid_x = KEYBOARD_WIDTH_PX;
    let grid_y = RULER_HEIGHT_PX;
    let grid_w = (width - grid_x).max(160.0);
    let grid_h = (height - grid_y).max(120.0);
    let row_count = rows_slice.len().max(1);
    let row_h = (grid_h / (row_count as f32)).clamp(10.0, 26.0);

    let mut pitch_to_y = [None::<f32>; 128];
    for (idx, row) in rows_slice.iter().enumerate() {
        let y = grid_y + (idx as f32) * row_h;
        if y + row_h > height + 1.0 || cmds.len().saturating_add(8) >= budget {
            break;
        }
        pitch_to_y[usize::from(row.pitch)] = Some(y);

        let key_fill = if row.is_root {
            Draw2dColor::Token(Token::ACCENT_SOFT)
        } else if is_black_key(row.pitch) {
            Draw2dColor::Token(Token::SURFACE_SUNKEN)
        } else {
            Draw2dColor::Token(Token::SURFACE_RAISED)
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(0.0, y, KEYBOARD_WIDTH_PX, row_h),
            fill: key_fill,
            stroke: Draw2dColor::Token(Token::DIVIDER),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        if row.is_root || row.pitch % 12 == 0 || row_h >= 15.0 {
            let label = format_pitch_label(row.pitch);
            cmds.push(Draw2dCommand::text(
                Rect::new(4.0, y, KEYBOARD_WIDTH_PX - 6.0, row_h),
                label,
                if row.is_root { 10.5 } else { 9.5 },
                if row.is_root {
                    Draw2dColor::Token(Token::TEXT_PRIMARY)
                } else {
                    Draw2dColor::Token(Token::TEXT_SECONDARY)
                },
            ));
        }

        let row_fill = if state.scale_lock.mode.highlights_in_scale_rows() {
            if row.in_scale {
                in_scale_row_color(props.theme, row.is_root)
            } else {
                out_of_scale_row_color(props.theme)
            }
        } else if is_black_key(row.pitch) {
            out_of_scale_row_color(props.theme)
        } else {
            Draw2dColor::Token(Token::NONE)
        };

        if row_fill != Draw2dColor::Token(Token::NONE) {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(grid_x, y, grid_w, row_h),
                fill: row_fill,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(grid_x, y + row_h),
            end: Vec2::new(width, y + row_h),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: if row.is_root { 1.0 } else { 0.5 },
            opacity: if row.is_root { 0.75 } else { 0.35 },
        });
    }

    let px_per_beat = state.pixels_per_beat.clamp(48.0, 260.0);
    let px_per_tick = px_per_beat / (PPQ as f32);
    let total_beats = ((grid_w / px_per_beat).ceil() as u64).max(4);
    for beat in 0..=total_beats {
        let bx = grid_x + (beat as f32) * px_per_beat;
        if bx > width || cmds.len().saturating_add(4) >= budget {
            break;
        }
        let is_bar = beat % 4 == 0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bx, grid_y),
            end: Vec2::new(bx, height),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: if is_bar { 1.25 } else { 0.6 },
            opacity: if is_bar { 0.85 } else { 0.35 },
        });
        if is_bar {
            let bar_num = (beat / 4) + 1;
            cmds.push(Draw2dCommand::text(
                Rect::new(bx + 4.0, 2.0, 72.0, RULER_HEIGHT_PX - 4.0),
                format!("第{bar_num}小节"),
                10.5,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            ));
        }
    }

    let ghost_opacity = state.effective_ghost_opacity();
    for note in &notes {
        if cmds.len().saturating_add(16) >= budget {
            break;
        }
        let Some(ny) = pitch_to_y[usize::from(note.pitch)] else {
            continue;
        };
        let x0 = grid_x + (note.global_start_tick as f32) * px_per_tick;
        let x1 = x0 + (note.duration_ticks as f32) * px_per_tick;
        if x1 <= grid_x || x0 >= width {
            continue;
        }
        let clamped_x0 = x0.max(grid_x + 1.0);
        let clamped_x1 = x1.min(width - 1.0);
        let note_w = (clamped_x1 - clamped_x0).max(5.0);
        let note_h = (row_h - 3.0).max(4.0);
        let rect = Rect::new(clamped_x0, ny + 1.5, note_w, note_h);

        let dark = is_dark(props.theme);
        let body_color = track_color_draw(note.track_color_index, dark);
        let accent_color = track_accent_bar_draw(note.track_color_index, dark);

        match note.role {
            ClipEditRole::GhostReference => {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect,
                    radii: [3.0; 4],
                    fill: body_color,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: ghost_opacity,
                });
                push_dashed_rect(
                    &mut cmds,
                    rect,
                    accent_color,
                    (ghost_opacity + 0.25).min(0.85),
                    budget,
                );
            }
            ClipEditRole::Editable => {
                let fill_opacity = if note.is_primary { 0.94 } else { 0.76 };
                let stroke = if note.is_selected {
                    selection_stroke_color(props.theme)
                } else {
                    accent_color
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect,
                    radii: [3.5; 4],
                    fill: body_color,
                    stroke,
                    stroke_width: if note.is_selected { 1.6 } else { 1.0 },
                    opacity: fill_opacity,
                });
                let vel_ratio = f32::from(note.velocity) / 127.0;
                let vel_w = (note_w - 4.0).max(2.0) * vel_ratio;
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(clamped_x0 + 2.0, ny + note_h - 1.5, vel_w, 2.2),
                    fill: accent_color,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.95,
                });
            }
            ClipEditRole::Hidden => {}
        }
    }

    let previews = state.collect_preview_ghosts(project);
    let p_fill = preview_fill_color(props.theme);
    let p_stroke = preview_stroke_color(props.theme);
    for ghost in previews {
        if cmds.len().saturating_add(8) >= budget {
            break;
        }
        let Some(ny) = pitch_to_y[usize::from(ghost.pitch)] else {
            continue;
        };
        let orig_x = grid_x + (ghost.original_start_tick as f32) * px_per_tick;
        let x0 = grid_x + (ghost.preview_start_tick as f32) * px_per_tick;
        let x1 = x0 + (ghost.preview_duration_ticks as f32) * px_per_tick;
        if x1 <= grid_x || x0 >= width {
            continue;
        }
        let clamped_x0 = x0.max(grid_x + 1.0);
        let clamped_x1 = x1.min(width - 1.0);
        let note_w = (clamped_x1 - clamped_x0).max(5.0);
        let note_h = (row_h - 3.0).max(4.0);
        let rect = Rect::new(clamped_x0, ny + 1.5, note_w, note_h);

        if (orig_x - clamped_x0).abs() > 1.0 && orig_x >= grid_x && orig_x <= width {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(orig_x, ny + row_h * 0.5),
                end: Vec2::new(clamped_x0, ny + row_h * 0.5),
                color: p_stroke,
                width: 1.2,
                opacity: 0.85,
            });
        }
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [3.5; 4],
            fill: p_fill,
            stroke: p_stroke,
            stroke_width: 1.3,
            opacity: 0.82,
        });
    }

    cmds
}
