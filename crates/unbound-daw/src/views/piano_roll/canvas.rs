use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::model::MidiClip;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll::ghost::push_note_ghost_overlays;
use crate::views::piano_roll::is_black_key;
use crate::views::viewmodel::{
    DEFAULT_PIANO_KEY_WIDTH_PX, MAX_FRAME_PRIMITIVES_BUDGET, NoteDragMode, PianoRollViewState,
};

pub fn build_piano_roll_draw_commands(
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Draw2dCommand> {
    build_piano_roll_draw_commands_with_diff(
        clip,
        view_state,
        playhead_tick,
        time_sig_numerator,
        canvas_width,
        canvas_height,
        None,
    )
}

pub fn build_piano_roll_draw_commands_with_diff(
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
) -> Vec<Draw2dCommand> {
    let w = canvas_width.max(120.0);
    let h = canvas_height.max(120.0);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let vel_h = view_state.velocity_lane_height_px.clamp(36.0, h * 0.35);
    let grid_x = key_w;
    let grid_w = (w - key_w).max(40.0);
    let grid_h = (h - vel_h - 2.0).max(48.0);
    let vel_y = grid_h + 2.0;

    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let (low_pitch, high_pitch) = view_state.visible_pitch_range(grid_h);
    let row_h = view_state.row_height_px.max(6.0);

    for pitch in (low_pitch..=high_pitch).rev() {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 128 {
            break;
        }
        let y = view_state.pitch_to_y(pitch);
        if y + row_h < 0.0 || y > grid_h {
            continue;
        }
        let clipped_y = y.max(0.0);
        let clipped_h = (y + row_h).min(grid_h) - clipped_y;
        if clipped_h <= 0.5 {
            continue;
        }

        let black = is_black_key(pitch);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, clipped_y, key_w - 2.0, clipped_h),
            fill: Draw2dColor::Token(if black {
                Token::SURFACE_SUNKEN
            } else {
                Token::SURFACE_RAISED
            }),
            stroke: Draw2dColor::Token(Token::DIVIDER),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        if black {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(grid_x, clipped_y, grid_w - 1.0, clipped_h),
                fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.65,
            });
        }

        if pitch % 12 == 0 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(1.0, y + row_h),
                end: Vec2::new(w - 1.0, y + row_h),
                color: Draw2dColor::Token(Token::OUTLINE),
                width: 1.0,
                opacity: 0.6,
            });
        }
    }

    let (vis_start, vis_end) = view_state.visible_tick_range(grid_w);
    let q_step = view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(time_sig_numerator.max(1)));
    let first_tick = (vis_start / q_step) * q_step;

    let mut tick = first_tick;
    while tick <= vis_end && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 96 {
        let x = grid_x + view_state.tick_to_x(tick);
        if x >= grid_x && x <= w {
            let is_bar = tick.is_multiple_of(bar_ticks);
            let is_beat = tick.is_multiple_of(PPQ);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, 1.0),
                end: Vec2::new(x, h - 1.0),
                color: Draw2dColor::Token(Token::GRID),
                width: if is_bar {
                    1.1
                } else if is_beat {
                    0.8
                } else {
                    0.5
                },
                opacity: if is_bar {
                    0.85
                } else if is_beat {
                    0.48
                } else {
                    0.22
                },
            });
        }
        tick = tick.saturating_add(q_step);
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(grid_x, 1.0),
        end: Vec2::new(grid_x, h - 1.0),
        color: Draw2dColor::Token(Token::OUTLINE_STRONG),
        width: 1.0,
        opacity: 0.9,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(1.0, vel_y, w - 2.0, vel_h - 1.0),
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(active_clip) = clip {
        for (&note_id, note) in &active_clip.notes {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 32 {
                break;
            }
            let is_selected = view_state.selected_notes.contains(&note_id);
            let (start_t, dur_t, pitch) = match view_state.note_drag {
                Some(drag) if is_selected => match drag.mode {
                    NoteDragMode::Move => {
                        let s = if drag.delta_tick < 0 {
                            note.start_offset
                                .get()
                                .saturating_sub(drag.delta_tick.unsigned_abs())
                        } else {
                            note.start_offset
                                .get()
                                .saturating_add(drag.delta_tick as u64)
                        };
                        let p =
                            (i16::from(note.pitch.get()) + drag.delta_pitch).clamp(0, 127) as u8;
                        (s, note.duration.get(), p)
                    }
                    NoteDragMode::ResizeRight => {
                        let d = if drag.duration_delta_tick < 0 {
                            note.duration
                                .get()
                                .saturating_sub(drag.duration_delta_tick.unsigned_abs())
                                .max(q_step)
                        } else {
                            note.duration
                                .get()
                                .saturating_add(drag.duration_delta_tick as u64)
                        };
                        (note.start_offset.get(), d, note.pitch.get())
                    }
                },
                _ => (
                    note.start_offset.get(),
                    note.duration.get(),
                    note.pitch.get(),
                ),
            };

            let end_t = start_t.saturating_add(dur_t);
            if end_t <= vis_start || start_t >= vis_end {
                continue;
            }

            let nx0 = (grid_x + view_state.tick_to_x(start_t)).max(grid_x + 1.0);
            let nx1 = (grid_x + view_state.tick_to_x(end_t)).min(w - 1.0);
            let nw = (nx1 - nx0).max(4.0);

            if pitch >= low_pitch && pitch <= high_pitch {
                let ny = view_state.pitch_to_y(pitch) + 1.0;
                if ny + row_h >= 0.0 && ny <= grid_h {
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(nx0, ny, nw, (row_h - 2.0).max(4.0)),
                        radii: [2.0; 4],
                        fill: Draw2dColor::Token(if is_selected {
                            Token::PRIMARY
                        } else {
                            Token::ACCENT
                        }),
                        stroke: Draw2dColor::Token(if is_selected {
                            Token::ON_PRIMARY
                        } else {
                            Token::OUTLINE
                        }),
                        stroke_width: if is_selected { 1.5 } else { 0.6 },
                        opacity: 0.94,
                    });
                }
            }

            let vel_ratio = f32::from(note.velocity.get()) / 127.0;
            let stem_h = ((vel_h - 10.0) * vel_ratio).max(3.0);
            let stem_y = vel_y + (vel_h - 4.0) - stem_h;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(nx0, stem_y, 5.0_f32.min(nw).max(3.0), stem_h),
                fill: Draw2dColor::Token(if is_selected {
                    Token::PRIMARY
                } else {
                    Token::ACCENT
                }),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.9,
            });
        }

        if let Some(overlay) = diff_overlay {
            push_note_ghost_overlays(
                &mut cmds,
                active_clip,
                view_state,
                overlay,
                grid_x,
                w,
                grid_h,
                row_h,
                low_pitch,
                high_pitch,
                vis_start,
                vis_end,
            );
        }
    }

    if let Some(marquee) = view_state.marquee {
        let mx0 = (grid_x + view_state.tick_to_x(marquee.start_tick.min(marquee.end_tick)))
            .clamp(grid_x, w);
        let mx1 = (grid_x + view_state.tick_to_x(marquee.start_tick.max(marquee.end_tick)))
            .clamp(grid_x, w);
        let my0 = view_state.pitch_to_y(marquee.max_pitch).clamp(0.0, grid_h);
        let my1 = (view_state.pitch_to_y(marquee.min_pitch) + row_h).clamp(0.0, grid_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(mx0, my0, (mx1 - mx0).max(2.0), (my1 - my0).max(2.0)),
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: Draw2dColor::Token(Token::PRIMARY),
            stroke_width: 1.0,
            opacity: 0.3,
        });
    }

    let local_playhead = clip
        .map(|c| playhead_tick.saturating_sub(c.start.get()))
        .unwrap_or(playhead_tick);
    if local_playhead >= vis_start
        && local_playhead <= vis_end
        && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET
    {
        let px = (grid_x + view_state.tick_to_x(local_playhead)).clamp(grid_x, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 1.0),
            end: Vec2::new(px, h - 1.0),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds
}
