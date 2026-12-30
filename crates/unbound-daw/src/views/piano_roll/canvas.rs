use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::model::MidiClip;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll::ghost::push_note_ghost_overlays;
use crate::views::piano_roll::{KEY_PIANO_ROLL_CANVAS, is_black_key};
use crate::views::render_culling_lod::{
    PianoRollLodCluster, PianoRollNoteInput, PianoRollProtectedOverlays, SpatialSpan,
    SpatialTickIndex, ViewportBounds, compute_adaptive_grid_step,
};
use crate::views::render_hidpi_snap::{HiDpiScaleContext, PixelSnapper};
use crate::views::render_layer_cache::{
    CacheFingerprint, CacheFingerprintInput, CachedCanvasLayers, LayeredDrawCache,
};
use crate::views::viewmodel::{
    DEFAULT_PIANO_KEY_WIDTH_PX, MAX_FRAME_PRIMITIVES_BUDGET, NoteDragMode, PianoRollViewState,
};

pub const KEY_PIANO_ROLL_LAYER_CACHE_ID: u64 = KEY_PIANO_ROLL_CANVAS;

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
    build_piano_roll_draw_commands_scaled(
        clip,
        view_state,
        playhead_tick,
        time_sig_numerator,
        canvas_width,
        canvas_height,
        diff_overlay,
        1.0,
        MAX_FRAME_PRIMITIVES_BUDGET,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_piano_roll_draw_commands_scaled(
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    let budget = primitive_budget.clamp(64, MAX_FRAME_PRIMITIVES_BUDGET);
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);

    let mut raw = Vec::with_capacity(320);
    push_piano_roll_static_background(
        &mut raw,
        view_state,
        time_sig_numerator,
        canvas_width,
        canvas_height,
        budget,
    );
    let note_budget = budget.saturating_sub(raw.len()).max(32);
    push_piano_roll_static_notes(
        &mut raw,
        clip,
        view_state,
        canvas_width,
        canvas_height,
        note_budget,
    );
    push_piano_roll_dynamic_overlay(
        &mut raw,
        clip,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
    );
    snapper.snap_draw_commands(&raw)
}

#[allow(clippy::too_many_arguments)]
pub fn build_piano_roll_draw_commands_layered(
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    scale_factor: f32,
    primitive_budget: usize,
    project_revision: u64,
    theme_id: u16,
    lod_tier: u8,
    cache: &mut LayeredDrawCache,
) -> Vec<Draw2dCommand> {
    let w = canvas_width.max(120.0);
    let h = canvas_height.max(120.0);
    let budget = primitive_budget.clamp(64, MAX_FRAME_PRIMITIVES_BUDGET);
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);

    let fingerprint = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision,
        scroll_x: view_state.scroll_x_ticks as f32,
        scroll_y: f32::from(view_state.scroll_top_pitch),
        zoom: view_state.pixels_per_tick,
        width_px: w,
        height_px: h,
        scale_factor: scale_ctx.scale_factor(),
        theme_id,
        lod_tier,
    });
    let bounds = Rect::new(0.0, 0.0, w, h);

    let _ = cache.resolve_frame(
        KEY_PIANO_ROLL_LAYER_CACHE_ID,
        fingerprint,
        bounds,
        |bg_out| {
            let mut raw = Vec::with_capacity(160);
            push_piano_roll_static_background(
                &mut raw,
                view_state,
                time_sig_numerator,
                w,
                h,
                budget,
            );
            bg_out.extend(snapper.snap_draw_commands(&raw));
        },
        |geo_out| {
            let mut raw = Vec::with_capacity(256);
            push_piano_roll_static_notes(
                &mut raw,
                clip,
                view_state,
                w,
                h,
                budget.saturating_sub(160).max(32),
            );
            geo_out.extend(snapper.snap_draw_commands(&raw));
        },
        |dyn_out| {
            let mut raw = Vec::with_capacity(24);
            push_piano_roll_dynamic_overlay(
                &mut raw,
                clip,
                view_state,
                playhead_tick,
                w,
                h,
                diff_overlay,
            );
            dyn_out.extend(snapper.snap_draw_commands(&raw));
        },
    );

    cache
        .get(KEY_PIANO_ROLL_LAYER_CACHE_ID)
        .map(CachedCanvasLayers::compose)
        .unwrap_or_default()
}

fn push_piano_roll_static_background(
    cmds: &mut Vec<Draw2dCommand>,
    view_state: &PianoRollViewState,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
    primitive_budget: usize,
) {
    let w = canvas_width.max(120.0);
    let h = canvas_height.max(120.0);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let vel_h = view_state.velocity_lane_height_px.clamp(36.0, h * 0.35);
    let grid_x = key_w;
    let grid_w = (w - key_w).max(40.0);
    let grid_h = (h - vel_h - 2.0).max(48.0);
    let vel_y = grid_h + 2.0;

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
    let bg_limit = primitive_budget.saturating_sub(128).max(48);

    for pitch in (low_pitch..=high_pitch).rev() {
        if cmds.len() >= bg_limit {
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
            stroke_width: 1.0,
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
    let bar_width_px = bar_ticks as f32 * view_state.pixels_per_tick;
    let grid_plan = compute_adaptive_grid_step(bar_ticks, bar_width_px, grid_w);
    let effective_step = if (q_step as f32) * view_state.pixels_per_tick >= 8.0 {
        q_step
    } else if grid_plan.show_minor_grid {
        grid_plan.minor_step_ticks.max(q_step)
    } else {
        grid_plan.major_step_ticks.max(bar_ticks)
    };
    let first_tick = (vis_start / effective_step) * effective_step;
    let grid_limit = cmds
        .len()
        .saturating_add(grid_plan.max_grid_lines.max(48))
        .min(primitive_budget.saturating_sub(96).max(64));

    let mut tick = first_tick;
    while tick <= vis_end && cmds.len() < grid_limit {
        let x = grid_x + view_state.tick_to_x(tick);
        if x >= grid_x && x <= w {
            let is_bar = tick.is_multiple_of(bar_ticks);
            let is_beat = tick.is_multiple_of(PPQ);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, 1.0),
                end: Vec2::new(x, h - 1.0),
                color: Draw2dColor::Token(Token::GRID),
                width: 1.0,
                opacity: if is_bar {
                    0.85
                } else if is_beat {
                    0.48
                } else {
                    0.22
                },
            });
        }
        tick = tick.saturating_add(effective_step);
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
}

fn push_piano_roll_static_notes(
    cmds: &mut Vec<Draw2dCommand>,
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    canvas_width: f32,
    canvas_height: f32,
    note_budget: usize,
) {
    let Some(active_clip) = clip else {
        return;
    };
    let w = canvas_width.max(120.0);
    let h = canvas_height.max(120.0);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let vel_h = view_state.velocity_lane_height_px.clamp(36.0, h * 0.35);
    let grid_x = key_w;
    let grid_w = (w - key_w).max(40.0);
    let grid_h = (h - vel_h - 2.0).max(48.0);
    let vel_y = grid_h + 2.0;
    let (low_pitch, high_pitch) = view_state.visible_pitch_range(grid_h);
    let row_h = view_state.row_height_px.max(6.0);
    let (vis_start, vis_end) = view_state.visible_tick_range(grid_w);
    let q_step = view_state.quantize_grid.ticks().max(1);

    if active_clip.notes.len() > 256 {
        let spans: Vec<SpatialSpan<PianoRollNoteInput>> = active_clip
            .notes
            .iter()
            .map(|(&note_id, note)| {
                let start_t = note.start_offset.get();
                let end_t = start_t.saturating_add(note.duration.get());
                SpatialSpan::new(
                    start_t,
                    end_t,
                    PianoRollNoteInput {
                        note_id: note_id.get(),
                        start_tick: start_t,
                        end_tick: end_t,
                        pitch: note.pitch.get(),
                        velocity: note.velocity.get(),
                        selected: view_state.selected_notes.contains(&note_id),
                    },
                )
            })
            .collect();
        let note_index = SpatialTickIndex::from_spans(spans);
        let viewport = ViewportBounds::new(vis_start, grid_w, h, 0.0, view_state.pixels_per_tick)
            .with_pitch_range(low_pitch, high_pitch);
        let cluster = PianoRollLodCluster::new(note_budget.max(32));
        let overlays = PianoRollProtectedOverlays {
            playhead_tick: None,
            selection_rect: None,
            drag_ghost_rects: Vec::new(),
        };
        let out = cluster.build_draw_commands(&viewport, &note_index, &overlays);
        for cmd in out.commands {
            let shifted = shift_command_x(cmd, grid_x);
            cmds.push(shifted);
        }
        return;
    }

    let note_limit = cmds.len().saturating_add(note_budget.saturating_sub(16));
    for (&note_id, note) in &active_clip.notes {
        if cmds.len() >= note_limit {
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
                    let p = (i16::from(note.pitch.get()) + drag.delta_pitch).clamp(0, 127) as u8;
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
                    stroke_width: if is_selected { 1.5 } else { 1.0 },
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
}

fn push_piano_roll_dynamic_overlay(
    cmds: &mut Vec<Draw2dCommand>,
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
) {
    let w = canvas_width.max(120.0);
    let h = canvas_height.max(120.0);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let vel_h = view_state.velocity_lane_height_px.clamp(36.0, h * 0.35);
    let grid_x = key_w;
    let grid_w = (w - key_w).max(40.0);
    let grid_h = (h - vel_h - 2.0).max(48.0);
    let (low_pitch, high_pitch) = view_state.visible_pitch_range(grid_h);
    let row_h = view_state.row_height_px.max(6.0);
    let (vis_start, vis_end) = view_state.visible_tick_range(grid_w);

    if let (Some(active_clip), Some(overlay)) = (clip, diff_overlay) {
        push_note_ghost_overlays(
            cmds,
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
    if local_playhead >= vis_start && local_playhead <= vis_end {
        let px = (grid_x + view_state.tick_to_x(local_playhead)).clamp(grid_x, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 1.0),
            end: Vec2::new(px, h - 1.0),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
    }
}

fn shift_command_x(cmd: Draw2dCommand, dx: f32) -> Draw2dCommand {
    match cmd {
        Draw2dCommand::Rect {
            rect,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => Draw2dCommand::Rect {
            rect: Rect::new(rect.origin.x + dx, rect.origin.y, rect.size.x, rect.size.y),
            fill,
            stroke,
            stroke_width,
            opacity,
        },
        Draw2dCommand::RoundedRect {
            rect,
            radii,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + dx, rect.origin.y, rect.size.x, rect.size.y),
            radii,
            fill,
            stroke,
            stroke_width,
            opacity,
        },
        Draw2dCommand::Line {
            start,
            end,
            color,
            width,
            opacity,
        } => Draw2dCommand::Line {
            start: Vec2::new(start.x + dx, start.y),
            end: Vec2::new(end.x + dx, end.y),
            color,
            width,
            opacity,
        },
        other => other,
    }
}
