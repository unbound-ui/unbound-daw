use unbound_daw_core::mpe_expression::{ExpressionLane, ExpressionLaneKind};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mpe_expression::state::MpeWorkbenchState;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::viewmodel::MAX_FRAME_PRIMITIVES_BUDGET;

const CURVE_SAMPLES_PER_NOTE: usize = 12;

struct CanvasPalette {
    bg: Draw2dColor,
    lane_bg_alt: Draw2dColor,
    grid_bar: Draw2dColor,
    grid_beat: Draw2dColor,
    divider: Draw2dColor,
    zero_line: Draw2dColor,
    note_fill: Draw2dColor,
    note_selected_fill: Draw2dColor,
    note_border: Draw2dColor,
    pitch_color: Draw2dColor,
    slide_color: Draw2dColor,
    pressure_color: Draw2dColor,
    velocity_bar: Draw2dColor,
    velocity_bar_selected: Draw2dColor,
    brush_overlay: Draw2dColor,
    clamp_guide: Draw2dColor,
    handle_fill: Draw2dColor,
}

impl CanvasPalette {
    fn for_theme(theme: ThemeKind) -> Self {
        let theme_id = DawThemeId::from_theme_kind(theme);
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let dark = theme_id.is_dark();
        Self {
            bg: tokens.surface.panel.to_draw2d(),
            lane_bg_alt: tokens.surface.canvas.to_draw2d(),
            grid_bar: tokens
                .timeline
                .grid_bar
                .with_alpha(if dark { 175 } else { 210 })
                .to_draw2d(),
            grid_beat: tokens
                .timeline
                .grid_beat
                .with_alpha(if dark { 145 } else { 185 })
                .to_draw2d(),
            divider: tokens
                .border
                .divider
                .with_alpha(if dark { 220 } else { 235 })
                .to_draw2d(),
            zero_line: tokens
                .text
                .disabled
                .with_alpha(if dark { 120 } else { 150 })
                .to_draw2d(),
            note_fill: tokens
                .waveform
                .midi_note_fill
                .with_alpha(if dark { 215 } else { 220 })
                .to_draw2d(),
            note_selected_fill: tokens
                .waveform
                .midi_note_selected
                .with_alpha(if dark { 245 } else { 250 })
                .to_draw2d(),
            note_border: tokens
                .waveform
                .midi_note_border
                .with_alpha(if dark { 200 } else { 220 })
                .to_draw2d(),
            pitch_color: tokens.status.warning.to_draw2d(),
            slide_color: tokens.accent.primary.to_draw2d(),
            pressure_color: tokens.status.collab_diff.to_draw2d(),
            velocity_bar: tokens.status.success.with_alpha(225).to_draw2d(),
            velocity_bar_selected: tokens.acoustic_meter.yellow.to_draw2d(),
            brush_overlay: tokens.status.error.with_alpha(235).to_draw2d(),
            clamp_guide: tokens
                .text
                .secondary
                .with_alpha(if dark { 125 } else { 145 })
                .to_draw2d(),
            handle_fill: tokens.text.primary.with_alpha(240).to_draw2d(),
        }
    }

    fn lane_color(&self, kind: ExpressionLaneKind) -> Draw2dColor {
        match kind {
            ExpressionLaneKind::PitchBend => self.pitch_color,
            ExpressionLaneKind::Slide => self.slide_color,
            ExpressionLaneKind::Pressure => self.pressure_color,
        }
    }
}

fn tick_to_x(tick: u64, total_ticks: u64, canvas_w: f32) -> f32 {
    let span = total_ticks.max(1) as f64;
    let rel = (tick as f64 / span).clamp(0.0, 1.0);
    12.0 + rel as f32 * (canvas_w - 24.0).max(16.0)
}

struct LaneCurveDrawCtx {
    x0: f32,
    x1: f32,
    top: f32,
    height: f32,
    color: Draw2dColor,
    handle_color: Draw2dColor,
    is_selected: bool,
    samples: usize,
}

fn push_lane_curve(cmds: &mut Vec<Draw2dCommand>, lane: &ExpressionLane, ctx: &LaneCurveDrawCtx) {
    if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 48 {
        return;
    }
    let pad = 6.0_f32.min(ctx.height * 0.15);
    let inner_h = (ctx.height - pad * 2.0).max(6.0);
    let span_x = (ctx.x1 - ctx.x0).max(2.0);
    let steps = ctx.samples.max(2);

    let mut prev: Option<Vec2> = None;
    for step in 0..=steps {
        let t = step as f64 / steps as f64;
        let val = lane.evaluate(t);
        let norm = lane.kind.normalize(val) as f32;
        let pt = Vec2::new(
            ctx.x0 + span_x * t as f32,
            ctx.top + pad + (1.0 - norm) * inner_h,
        );
        if let Some(p0) = prev {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 32 {
                break;
            }
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: ctx.color,
                width: if ctx.is_selected { 2.4 } else { 1.5 },
                opacity: if ctx.is_selected { 1.0 } else { 0.72 },
            });
        }
        prev = Some(pt);
    }

    if ctx.is_selected {
        for kf in &lane.keyframes {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 24 {
                break;
            }
            let norm = lane.kind.normalize(kf.value) as f32;
            let cx = ctx.x0 + span_x * kf.time_norm as f32;
            let cy = ctx.top + pad + (1.0 - norm) * inner_h;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(cx - 3.5, cy - 3.5, 7.0, 7.0),
                fill: ctx.handle_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

pub fn build_mpe_expression_canvas_commands(
    state: &MpeWorkbenchState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(240.0);
    let h = canvas_h.max(240.0);
    let palette = CanvasPalette::for_theme(state.theme);
    let mut cmds = Vec::with_capacity(512);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: palette.bg,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let roll_h = h * 0.34;
    let swimlane_total_h = h * 0.44;
    let single_lane_h = swimlane_total_h / 3.0;
    let vel_top = roll_h + swimlane_total_h;
    let vel_h = (h - vel_top).max(40.0);

    for idx in 0..3 {
        let lane_top = roll_h + idx as f32 * single_lane_h;
        if idx % 2 == 1 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(0.0, lane_top, w, single_lane_h),
                fill: palette.lane_bg_alt,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(0.0, lane_top),
            end: Vec2::new(w, lane_top),
            color: palette.divider,
            width: 1.0,
            opacity: 1.0,
        });
        let mid_y = lane_top + single_lane_h * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(12.0, mid_y),
            end: Vec2::new(w - 12.0, mid_y),
            color: palette.zero_line,
            width: 1.0,
            opacity: 0.65,
        });
    }

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, vel_top, w, vel_h),
        fill: palette.lane_bg_alt,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, vel_top),
        end: Vec2::new(w, vel_top),
        color: palette.divider,
        width: 1.5,
        opacity: 1.0,
    });

    let total_ticks = state.clip.duration.get().max(PPQ * 4);
    let beat_step = PPQ.max(1);
    let mut grid_tick = 0_u64;
    while grid_tick <= total_ticks && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 256 {
        let x = tick_to_x(grid_tick, total_ticks, w);
        let is_bar = grid_tick.is_multiple_of(PPQ * 4);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, h),
            color: if is_bar {
                palette.grid_bar
            } else {
                palette.grid_beat
            },
            width: if is_bar { 1.2 } else { 0.8 },
            opacity: 0.8,
        });
        grid_tick = grid_tick.saturating_add(beat_step);
    }

    let (min_pitch, max_pitch) = state
        .clip
        .notes
        .values()
        .fold((127_u8, 0_u8), |(lo, hi), n| {
            (lo.min(n.pitch.get()), hi.max(n.pitch.get()))
        });
    let pitch_lo = min_pitch.saturating_sub(2);
    let pitch_hi = max_pitch.saturating_add(2).max(pitch_lo + 12);
    let pitch_span = f32::from(pitch_hi - pitch_lo).max(1.0);

    let note_count = state.clip.notes.len().max(1);
    let samples_per_note = if note_count > 120 {
        3
    } else if note_count > 40 {
        6
    } else {
        CURVE_SAMPLES_PER_NOTE
    };

    let note_stride = if note_count > 240 {
        (note_count / 200).max(1)
    } else {
        1
    };

    for (idx, (&note_id, note)) in state.clip.notes.iter().enumerate() {
        let is_selected =
            state.selected_note_id == Some(note_id) || state.selected_notes.contains(&note_id);
        if !is_selected && idx % note_stride != 0 {
            continue;
        }
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 64 {
            break;
        }

        let x0 = tick_to_x(note.start_offset.get(), total_ticks, w);
        let x1 = tick_to_x(
            note.start_offset.get().saturating_add(note.duration.get()),
            total_ticks,
            w,
        );
        let note_w = (x1 - x0).max(4.0);
        let pitch_rel = f32::from(note.pitch.get().saturating_sub(pitch_lo)) / pitch_span;
        let note_h = ((roll_h - 16.0) / pitch_span).clamp(8.0, 20.0);
        let note_y = 8.0 + (1.0 - pitch_rel) * (roll_h - 16.0 - note_h).max(1.0);

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0, note_y, note_w, note_h),
            fill: if is_selected {
                palette.note_selected_fill
            } else {
                palette.note_fill
            },
            stroke: if is_selected {
                palette.note_border
            } else {
                Draw2dColor::Token(Token::NONE)
            },
            stroke_width: if is_selected { 1.5 } else { 0.0 },
            opacity: 0.95,
        });

        if is_selected {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, note_y),
                end: Vec2::new(x0 + note_w, note_y),
                color: palette.note_border,
                width: 1.5,
                opacity: 1.0,
            });
        }

        if let Some(expr) = state.store.get(note_id) {
            if state.show_inline_pitch_overlay && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 96 {
                let mut prev: Option<Vec2> = None;
                let center_y = note_y + note_h * 0.5;
                let semitone_px = (roll_h - 16.0) / pitch_span;
                for step in 0..=samples_per_note {
                    let t = step as f64 / samples_per_note as f64;
                    let bend = expr.pitch_bend.evaluate(t) as f32;
                    let py = (center_y - bend * semitone_px * 0.35).clamp(4.0, roll_h - 4.0);
                    let pt = Vec2::new(x0 + note_w * t as f32, py);
                    if let Some(p0) = prev {
                        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 64 {
                            break;
                        }
                        cmds.push(Draw2dCommand::Line {
                            start: p0,
                            end: pt,
                            color: palette.pitch_color,
                            width: if is_selected { 2.2 } else { 1.3 },
                            opacity: if is_selected { 1.0 } else { 0.8 },
                        });
                    }
                    prev = Some(pt);
                }
            }

            if note_count <= 96 || is_selected {
                for (lane_idx, lane_kind) in ExpressionLaneKind::ALL.into_iter().enumerate() {
                    let lane_top = roll_h + lane_idx as f32 * single_lane_h;
                    let lane_ctx = LaneCurveDrawCtx {
                        x0,
                        x1,
                        top: lane_top,
                        height: single_lane_h,
                        color: palette.lane_color(lane_kind),
                        handle_color: palette.handle_fill,
                        is_selected: is_selected || state.active_lane == lane_kind,
                        samples: samples_per_note,
                    };
                    push_lane_curve(&mut cmds, expr.lane(lane_kind), &lane_ctx);
                }
            }
        }

        if cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 32 {
            let vel_norm = (f32::from(note.velocity.get()) / 127.0).clamp(0.01, 1.0);
            let bar_h = vel_norm * (vel_h - 14.0).max(8.0);
            let bar_y = vel_top + vel_h - 6.0 - bar_h;
            let bar_w = (note_w * 0.45).clamp(4.0, 12.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x0, bar_y, bar_w, bar_h),
                fill: if is_selected {
                    palette.velocity_bar_selected
                } else {
                    palette.velocity_bar
                },
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.92,
            });
        }
    }

    let clamp_min_y = vel_top + vel_h
        - 6.0
        - (f32::from(state.dynamics_spec.min_clamp) / 127.0) * (vel_h - 14.0).max(8.0);
    let clamp_max_y = vel_top + vel_h
        - 6.0
        - (f32::from(state.dynamics_spec.max_clamp) / 127.0) * (vel_h - 14.0).max(8.0);
    if cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 16 {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(12.0, clamp_min_y),
            end: Vec2::new(w - 12.0, clamp_min_y),
            color: palette.clamp_guide,
            width: 1.0,
            opacity: 0.7,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(12.0, clamp_max_y),
            end: Vec2::new(w - 12.0, clamp_max_y),
            color: palette.clamp_guide,
            width: 1.0,
            opacity: 0.7,
        });
    }

    let mut prev_brush: Option<Vec2> = None;
    for pt in &state.brush_preview_points {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 8 {
            break;
        }
        let x = tick_to_x(pt.tick.get(), total_ticks, w);
        let y = vel_top + vel_h
            - 6.0
            - (pt.velocity_norm as f32).clamp(0.0, 1.0) * (vel_h - 14.0).max(8.0);
        let cur = Vec2::new(x, y);
        if let Some(p0) = prev_brush {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: cur,
                color: palette.brush_overlay,
                width: 2.2,
                opacity: 0.92,
            });
        }
        prev_brush = Some(cur);
    }

    cmds
}
