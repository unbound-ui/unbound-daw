use unbound_daw_core::diff::{DiffOverlaySnapshot, GhostChangeKind};
use unbound_daw_core::model::MidiClip;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_note_ghost_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    active_clip: &MidiClip,
    view_state: &PianoRollViewState,
    overlay: &DiffOverlaySnapshot,
    grid_x: f32,
    canvas_w: f32,
    grid_h: f32,
    row_h: f32,
    low_pitch: u8,
    high_pitch: u8,
    vis_start: u64,
    vis_end: u64,
) {
    for ghost in &overlay.note_overlays {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 8 {
            break;
        }
        if ghost.clip_id != active_clip.id {
            continue;
        }
        match ghost.change {
            GhostChangeKind::Added => {
                if let Some(after) = &ghost.after {
                    let s = after.start_offset.get();
                    let e = s.saturating_add(after.duration.get());
                    let p = after.pitch.get();
                    if e > vis_start && s < vis_end && p >= low_pitch && p <= high_pitch {
                        let nx0 = (grid_x + view_state.tick_to_x(s)).max(grid_x + 1.0);
                        let nx1 = (grid_x + view_state.tick_to_x(e)).min(canvas_w - 1.0);
                        let nw = (nx1 - nx0).max(6.0);
                        let ny = view_state.pitch_to_y(p) + 1.0;
                        if ny + row_h >= 0.0 && ny <= grid_h {
                            cmds.push(Draw2dCommand::RoundedRect {
                                rect: Rect::new(nx0, ny, nw, (row_h - 2.0).max(4.0)),
                                radii: [2.0; 4],
                                fill: Draw2dColor::Token(Token::SUCCESS),
                                stroke: Draw2dColor::Token(Token::SUCCESS),
                                stroke_width: 1.5,
                                opacity: 0.35,
                            });
                            cmds.push(Draw2dCommand::text(
                                Rect::new(nx0 + 2.0, ny, 10.0, (row_h - 2.0).max(8.0)),
                                "+",
                                9.5,
                                Draw2dColor::Token(Token::ON_PRIMARY),
                            ));
                        }
                    }
                }
            }
            GhostChangeKind::Removed => {
                if let Some(before) = &ghost.before {
                    let s = before.start_offset.get();
                    let e = s.saturating_add(before.duration.get());
                    let p = before.pitch.get();
                    if e > vis_start && s < vis_end && p >= low_pitch && p <= high_pitch {
                        let nx0 = (grid_x + view_state.tick_to_x(s)).max(grid_x + 1.0);
                        let nx1 = (grid_x + view_state.tick_to_x(e)).min(canvas_w - 1.0);
                        let nw = (nx1 - nx0).max(6.0);
                        let ny = view_state.pitch_to_y(p) + 1.0;
                        let nh = (row_h - 2.0).max(4.0);
                        if ny + row_h >= 0.0 && ny <= grid_h {
                            cmds.push(Draw2dCommand::RoundedRect {
                                rect: Rect::new(nx0, ny, nw, nh),
                                radii: [2.0; 4],
                                fill: Draw2dColor::Token(Token::ERROR),
                                stroke: Draw2dColor::Token(Token::ERROR),
                                stroke_width: 1.25,
                                opacity: 0.28,
                            });
                            cmds.push(Draw2dCommand::Line {
                                start: Vec2::new(nx0 + 1.0, ny + nh * 0.5),
                                end: Vec2::new(nx0 + nw - 1.0, ny + nh * 0.5),
                                color: Draw2dColor::Token(Token::ERROR),
                                width: 1.25,
                                opacity: 0.9,
                            });
                        }
                    }
                }
            }
            GhostChangeKind::Modified => {
                if let Some(before) = &ghost.before {
                    let s = before.start_offset.get();
                    let e = s.saturating_add(before.duration.get());
                    let p = before.pitch.get();
                    if e > vis_start && s < vis_end && p >= low_pitch && p <= high_pitch {
                        let bx0 = (grid_x + view_state.tick_to_x(s)).max(grid_x + 1.0);
                        let bx1 = (grid_x + view_state.tick_to_x(e)).min(canvas_w - 1.0);
                        let bw = (bx1 - bx0).max(6.0);
                        let by = view_state.pitch_to_y(p) + 1.0;
                        let bh = (row_h - 2.0).max(4.0);
                        if by + row_h >= 0.0 && by <= grid_h {
                            cmds.push(Draw2dCommand::RoundedRect {
                                rect: Rect::new(bx0, by, bw, bh),
                                radii: [2.0; 4],
                                fill: Draw2dColor::Token(Token::WARNING),
                                stroke: Draw2dColor::Token(Token::WARNING),
                                stroke_width: 1.0,
                                opacity: 0.25,
                            });
                            if let Some(after) = &ghost.after {
                                let ax0 = (grid_x + view_state.tick_to_x(after.start_offset.get()))
                                    .clamp(grid_x + 1.0, canvas_w - 1.0);
                                let ay =
                                    (view_state.pitch_to_y(after.pitch.get()) + 1.0 + bh * 0.5)
                                        .clamp(1.0, grid_h - 1.0);
                                cmds.push(Draw2dCommand::Line {
                                    start: Vec2::new(bx0 + bw * 0.5, by + bh * 0.5),
                                    end: Vec2::new(ax0, ay),
                                    color: Draw2dColor::Token(Token::WARNING),
                                    width: 1.25,
                                    opacity: 0.85,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}
