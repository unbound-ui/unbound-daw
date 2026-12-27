use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_daw_core::diff::{DiffOverlaySnapshot, GhostChangeKind};
use unbound_daw_core::id::{NoteId, TrackId};
use unbound_daw_core::model::MidiClip;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::viewmodel::{
    DEFAULT_PIANO_KEY_WIDTH_PX, DEFAULT_PIANO_SCROLL_TOP_PITCH, MAX_FRAME_PRIMITIVES_BUDGET,
    NoteDragMode, PianoRollViewState, QuantizeGrid, WorkspaceAction,
};

pub const NOTE_RESIZE_HANDLE_PX: f32 = 7.0;

pub const KEY_PIANO_ROLL_ROOT: u64 = 0xD2D0_0001;
pub const KEY_PIANO_ROLL_CANVAS: u64 = 0xD2D0_0002;
pub const KEY_PIANO_ROLL_QUANTIZE: u64 = 0xD2D0_0003;
pub const KEY_PIANO_ROLL_APPLY_Q_BTN: u64 = 0xD2D0_0004;
pub const KEY_PIANO_ROLL_DEL_BTN: u64 = 0xD2D0_0005;

pub const fn is_black_key(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

pub fn format_pitch_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(pitch / 12) - 1;
    let name = NAMES[usize::from(pitch % 12)];
    format!("{name}{octave}")
}

pub fn build_piano_roll_view(
    track_id: Option<TrackId>,
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_size: Vec2,
    view: &mut ViewBuilder<'_>,
) {
    build_piano_roll_view_with_diff(
        track_id,
        clip,
        view_state,
        playhead_tick,
        time_sig_numerator,
        canvas_size,
        None,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_piano_roll_view_with_diff(
    track_id: Option<TrackId>,
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_size: Vec2,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let mut effective_state = view_state.clone();
    if let Some(active_clip) = clip
        && !active_clip.notes.is_empty()
        && effective_state.scroll_top_pitch == DEFAULT_PIANO_SCROLL_TOP_PITCH
    {
        let vel_h = effective_state
            .velocity_lane_height_px
            .clamp(36.0, canvas_size.y.max(120.0) * 0.35);
        let grid_h = (canvas_size.y.max(120.0) - vel_h - 2.0).max(48.0);
        let (low, high) = effective_state.visible_pitch_range(grid_h);
        let any_visible = active_clip
            .notes
            .values()
            .any(|n| n.pitch.get() >= low && n.pitch.get() <= high);
        if !any_visible {
            effective_state.center_on_clip_notes(active_clip, canvas_size.y);
        }
    }

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_PIANO_ROLL_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(28.0))
            .gap(8.0);
        root.container(ui_key!("daw_pr_toolbar"), toolbar_desc, |bar| {
            let clip_label = clip
                .map(|c| format!("钢琴卷帘 · {}", c.name.as_str()))
                .unwrap_or_else(|| "钢琴卷帘 · 未选择片段".to_string());
            bar.text(ui_key!("daw_pr_title"), clip_label, TextStyle::sized(13.0));

            let q_seg =
                SegmentedDesc::new(Rect::ZERO, &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"])
                    .with_selected(effective_state.quantize_grid.index());
            bar.segmented_action(KEY_PIANO_ROLL_QUANTIZE, q_seg, |idx| {
                WorkspaceAction::SetPianoRollQuantize(QuantizeGrid::from_index(idx))
            });
            bar.declare_semantic(
                KEY_PIANO_ROLL_QUANTIZE,
                Role::RadioGroup,
                "钢琴卷帘量化网格",
            );

            if let (Some(tid), Some(active_clip)) = (track_id, clip) {
                if let Some(q_action) = effective_state.build_quantize_action(tid, active_clip) {
                    let q_btn = ButtonDesc::new(Rect::ZERO, "一键量化")
                        .with_variant(ButtonVariant::Secondary)
                        .compact()
                        .with_accessible_name("按当前网格量化音符");
                    bar.button_action(KEY_PIANO_ROLL_APPLY_Q_BTN, q_btn, q_action);
                }

                if let Some(del_action) =
                    effective_state.build_delete_selected_action(tid, active_clip.id)
                {
                    let del_btn = ButtonDesc::new(Rect::ZERO, "删除音符")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("删除选中音符");
                    bar.button_action(KEY_PIANO_ROLL_DEL_BTN, del_btn, del_action);
                }

                let count_label = format!(
                    "音符 {} · 已选 {}",
                    active_clip.notes.len(),
                    effective_state.selected_notes.len()
                );
                bar.badge(ui_key!("daw_pr_count_badge"), BadgeDesc::label(count_label));
            }
        });

        let commands = build_piano_roll_draw_commands_with_diff(
            clip,
            &effective_state,
            playhead_tick,
            time_sig_numerator,
            canvas_size.x,
            canvas_size.y,
            diff_overlay,
        );
        root.canvas_draw_list(KEY_PIANO_ROLL_CANVAS, Some(canvas_size), commands);
        root.declare_semantic(
            KEY_PIANO_ROLL_CANVAS,
            Role::Canvas,
            "钢琴卷帘与力度轨编辑器",
        );
    });
}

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

#[allow(clippy::too_many_arguments)]
fn push_note_ghost_overlays(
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

pub fn hit_test_piano_key(
    view_state: &PianoRollViewState,
    pointer_x: f32,
    pointer_y: f32,
    canvas_height: f32,
) -> Option<u8> {
    let vel_h = view_state
        .velocity_lane_height_px
        .clamp(36.0, canvas_height * 0.35);
    let grid_h = (canvas_height - vel_h - 2.0).max(48.0);
    if pointer_x < 0.0
        || pointer_x > DEFAULT_PIANO_KEY_WIDTH_PX
        || pointer_y < 0.0
        || pointer_y > grid_h
    {
        return None;
    }
    Some(view_state.y_to_pitch(pointer_y))
}

pub fn hit_test_piano_note(
    clip: &MidiClip,
    view_state: &PianoRollViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<(NoteId, NoteDragMode)> {
    if pointer_x < DEFAULT_PIANO_KEY_WIDTH_PX {
        return None;
    }
    let grid_x = DEFAULT_PIANO_KEY_WIDTH_PX;
    let row_h = view_state.row_height_px.max(6.0);
    for (&note_id, note) in &clip.notes {
        let nx0 = grid_x + view_state.tick_to_x(note.start_offset.get());
        let nx1 = grid_x
            + view_state.tick_to_x(note.start_offset.get().saturating_add(note.duration.get()));
        let ny0 = view_state.pitch_to_y(note.pitch.get());
        let ny1 = ny0 + row_h;
        if pointer_x >= nx0 && pointer_x <= nx1 && pointer_y >= ny0 && pointer_y <= ny1 {
            let mode = if (nx1 - nx0) >= NOTE_RESIZE_HANDLE_PX * 2.5
                && (nx1 - pointer_x) <= NOTE_RESIZE_HANDLE_PX
            {
                NoteDragMode::ResizeRight
            } else {
                NoteDragMode::Move
            };
            return Some((note_id, mode));
        }
    }
    None
}
