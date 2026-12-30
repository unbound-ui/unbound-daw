use unbound_daw_core::arrangement_ergonomics::{
    AudioCrossfadeZone, RippleEditMode, sample_crossfade_curve,
};
use unbound_daw_core::arranger_track::{ArrangerSectionKind, load_arranger_track};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;

use super::state::{ArrangementErgonomicsViewState, DEMO_BAR_TICKS};

pub const MAX_ARRANGEMENT_CANVAS_PRIMITIVES: usize = 1024;

fn section_color(kind: ArrangerSectionKind, dark: bool) -> Draw2dColor {
    match (kind, dark) {
        (ArrangerSectionKind::Intro, true) => Draw2dColor::Rgba([62, 146, 224, 255]),
        (ArrangerSectionKind::Intro, false) => Draw2dColor::Rgba([42, 122, 206, 255]),
        (ArrangerSectionKind::Verse, true) => Draw2dColor::Rgba([54, 184, 138, 255]),
        (ArrangerSectionKind::Verse, false) => Draw2dColor::Rgba([34, 148, 108, 255]),
        (ArrangerSectionKind::PreChorus, true) => Draw2dColor::Rgba([164, 128, 232, 255]),
        (ArrangerSectionKind::PreChorus, false) => Draw2dColor::Rgba([126, 86, 202, 255]),
        (ArrangerSectionKind::Chorus, true) => Draw2dColor::Rgba([238, 152, 54, 255]),
        (ArrangerSectionKind::Chorus, false) => Draw2dColor::Rgba([210, 120, 24, 255]),
        (ArrangerSectionKind::Bridge, true) => Draw2dColor::Rgba([218, 92, 142, 255]),
        (ArrangerSectionKind::Bridge, false) => Draw2dColor::Rgba([186, 62, 112, 255]),
        (ArrangerSectionKind::Outro, true) => Draw2dColor::Rgba([118, 140, 168, 255]),
        (ArrangerSectionKind::Outro, false) => Draw2dColor::Rgba([92, 114, 144, 255]),
        (ArrangerSectionKind::Custom, true) => Draw2dColor::Rgba([92, 184, 206, 255]),
        (ArrangerSectionKind::Custom, false) => Draw2dColor::Rgba([56, 148, 170, 255]),
    }
}

pub fn build_ripple_timeline_commands(
    project: &Project,
    state: &ArrangementErgonomicsViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 33, 255])
    } else {
        Draw2dColor::Rgba([238, 242, 249, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 69, 90, 255])
    } else {
        Draw2dColor::Rgba([186, 196, 214, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([42, 50, 66, 255])
    } else {
        Draw2dColor::Rgba([210, 218, 232, 255])
    };
    let impact_fill = if dark {
        Draw2dColor::Rgba([244, 176, 56, 64])
    } else {
        Draw2dColor::Rgba([230, 142, 22, 58])
    };
    let impact_stroke = if dark {
        Draw2dColor::Rgba([250, 192, 74, 235])
    } else {
        Draw2dColor::Rgba([198, 114, 12, 235])
    };
    let locked_fill = if dark {
        Draw2dColor::Rgba([146, 68, 76, 92])
    } else {
        Draw2dColor::Rgba([202, 102, 112, 72])
    };

    let mut cmds = Vec::with_capacity(96);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let total_ticks = (DEMO_BAR_TICKS * 20) as f32;
    let left_pad = 12.0;
    let inner_w = (canvas_w - 24.0).max(60.0);
    let top_pad = 10.0;
    let inner_h = (canvas_h - 20.0).max(40.0);

    for bar in 0..=20 {
        let x = left_pad + (bar as f32 / 20.0) * inner_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, top_pad),
            end: Vec2::new(x, top_pad + inner_h),
            color: grid,
            width: if bar % 4 == 0 { 1.4 } else { 0.8 },
            opacity: if bar % 4 == 0 { 0.9 } else { 0.5 },
        });
    }

    let track_count = project.tracks.len().max(1);
    let row_gap = 6.0;
    let row_h = ((inner_h - row_gap * (track_count.saturating_sub(1) as f32)) / track_count as f32)
        .max(14.0);

    let anchor_tick = state
        .last_preview
        .as_ref()
        .map_or(DEMO_BAR_TICKS * 4, |p| p.anchor_tick.get());
    let anchor_x = left_pad + ((anchor_tick as f32) / total_ticks).clamp(0.0, 1.0) * inner_w;

    for (row_idx, (&tid, track)) in project.tracks.iter().enumerate() {
        let y = top_pad + (row_idx as f32) * (row_h + row_gap);
        let is_locked = state.ripple_config.locked_tracks.contains(&tid);
        let lane_bg = if is_locked {
            locked_fill
        } else if dark {
            Draw2dColor::Rgba([28, 34, 46, 255])
        } else {
            Draw2dColor::Rgba([226, 232, 244, 255])
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(left_pad, y, inner_w, row_h),
            fill: lane_bg,
            stroke: border,
            stroke_width: 0.8,
            opacity: 0.92,
        });

        let clip_color = match row_idx % 4 {
            0 => {
                if dark {
                    Draw2dColor::Rgba([72, 166, 244, 230])
                } else {
                    Draw2dColor::Rgba([38, 128, 212, 224])
                }
            }
            1 => {
                if dark {
                    Draw2dColor::Rgba([64, 196, 148, 230])
                } else {
                    Draw2dColor::Rgba([34, 154, 110, 224])
                }
            }
            2 => {
                if dark {
                    Draw2dColor::Rgba([162, 122, 238, 230])
                } else {
                    Draw2dColor::Rgba([120, 82, 202, 224])
                }
            }
            _ => {
                if dark {
                    Draw2dColor::Rgba([224, 134, 78, 230])
                } else {
                    Draw2dColor::Rgba([196, 102, 46, 224])
                }
            }
        };

        for clip in track.clips.values() {
            let x0 = left_pad + ((clip.start.get() as f32) / total_ticks).clamp(0.0, 1.0) * inner_w;
            let w = (((clip.duration.get() as f32) / total_ticks) * inner_w)
                .clamp(6.0, left_pad + inner_w - x0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x0, y + 3.0, w, (row_h - 6.0).max(6.0)),
                fill: clip_color,
                stroke: border,
                stroke_width: 0.8,
                opacity: if is_locked { 0.55 } else { 0.92 },
            });
        }

        let in_ripple_scope = match state.ripple_config.mode {
            RippleEditMode::Off => false,
            RippleEditMode::SingleTrack => tid == state.selected_track_id && !is_locked,
            RippleEditMode::AllTracks => !is_locked,
        };
        if in_ripple_scope {
            let band_w = (left_pad + inner_w - anchor_x).max(4.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(anchor_x, y + 1.0, band_w, (row_h - 2.0).max(4.0)),
                fill: impact_fill,
                stroke: impact_stroke,
                stroke_width: 1.2,
                opacity: 0.85,
            });
        }
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(anchor_x, top_pad - 2.0),
        end: Vec2::new(anchor_x, top_pad + inner_h + 2.0),
        color: impact_stroke,
        width: 2.4,
        opacity: 1.0,
    });

    cmds.truncate(MAX_ARRANGEMENT_CANVAS_PRIMITIVES);
    cmds
}

pub fn build_crossfade_curve_commands(
    state: &ArrangementErgonomicsViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 33, 255])
    } else {
        Draw2dColor::Rgba([238, 242, 249, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 69, 90, 255])
    } else {
        Draw2dColor::Rgba([186, 196, 214, 255])
    };
    let out_color = if dark {
        Draw2dColor::Rgba([76, 178, 250, 255])
    } else {
        Draw2dColor::Rgba([26, 118, 206, 255])
    };
    let in_color = if dark {
        Draw2dColor::Rgba([72, 214, 152, 255])
    } else {
        Draw2dColor::Rgba([24, 152, 98, 255])
    };
    let power_color = if dark {
        Draw2dColor::Rgba([250, 198, 72, 210])
    } else {
        Draw2dColor::Rgba([204, 126, 18, 210])
    };
    let zone_fill = if dark {
        Draw2dColor::Rgba([76, 118, 178, 48])
    } else {
        Draw2dColor::Rgba([52, 118, 202, 36])
    };

    let mut cmds = Vec::with_capacity(128);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = 18.0;
    let pad_y = 14.0;
    let inner_w = (canvas_w - pad_x * 2.0).max(40.0);
    let inner_h = (canvas_h - pad_y * 2.0).max(40.0);

    let fade_x0 = pad_x + inner_w * 0.16;
    let fade_w = inner_w * 0.68;

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(fade_x0, pad_y, fade_w, inner_h),
        fill: zone_fill,
        stroke: border,
        stroke_width: 1.0,
        opacity: 0.9,
    });

    let fallback_zone = AudioCrossfadeZone {
        track_id: state.selected_track_id,
        outgoing_clip_id: unbound_daw_core::id::AudioClipId::new(1),
        incoming_clip_id: unbound_daw_core::id::AudioClipId::new(2),
        start_tick: unbound_daw_core::timebase::Tick::new(0),
        end_tick: unbound_daw_core::timebase::Tick::new(DEMO_BAR_TICKS),
        curve: state.crossfade_config.default_curve,
        tension: state.crossfade_config.default_tension,
        center_bias: state.crossfade_center_bias,
        is_micro_fade: false,
    };
    let zone = state.detected_crossfades.first().unwrap_or(&fallback_zone);
    let samples = sample_crossfade_curve(zone, 36);

    for pair in samples.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let x0 = fade_x0 + (a.position as f32) * fade_w;
        let x1 = fade_x0 + (b.position as f32) * fade_w;

        let out_y0 = pad_y + (1.0 - a.outgoing_gain as f32) * inner_h;
        let out_y1 = pad_y + (1.0 - b.outgoing_gain as f32) * inner_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, out_y0),
            end: Vec2::new(x1, out_y1),
            color: out_color,
            width: 2.4,
            opacity: 0.98,
        });

        let in_y0 = pad_y + (1.0 - a.incoming_gain as f32) * inner_h;
        let in_y1 = pad_y + (1.0 - b.incoming_gain as f32) * inner_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, in_y0),
            end: Vec2::new(x1, in_y1),
            color: in_color,
            width: 2.4,
            opacity: 0.98,
        });

        let p_y0 = pad_y + (1.0 - (a.power_sum as f32).clamp(0.0, 1.2) / 1.2) * inner_h;
        let p_y1 = pad_y + (1.0 - (b.power_sum as f32).clamp(0.0, 1.2) / 1.2) * inner_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, p_y0),
            end: Vec2::new(x1, p_y1),
            color: power_color,
            width: 1.4,
            opacity: 0.85,
        });
    }

    let handle_ratio = (0.5 + state.crossfade_center_bias as f32 * 0.4).clamp(0.12, 0.88);
    let handle_x = fade_x0 + handle_ratio * fade_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(handle_x, pad_y),
        end: Vec2::new(handle_x, pad_y + inner_h),
        color: power_color,
        width: 2.0,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(handle_x - 5.0, pad_y + inner_h * 0.5 - 5.0, 10.0, 10.0),
        fill: power_color,
        stroke: bg,
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.truncate(MAX_ARRANGEMENT_CANVAS_PRIMITIVES);
    cmds
}

pub fn build_arranger_chain_commands(
    project: &Project,
    state: &ArrangementErgonomicsViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 33, 255])
    } else {
        Draw2dColor::Rgba([238, 242, 249, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 69, 90, 255])
    } else {
        Draw2dColor::Rgba([186, 196, 214, 255])
    };

    let mut cmds = Vec::with_capacity(64);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let Ok(doc) = load_arranger_track(project) else {
        return cmds;
    };
    let Ok(steps) = state.chain_plan.build_playback_sequence(&doc) else {
        return cmds;
    };

    let total_ticks: u64 = steps
        .iter()
        .map(|s| s.flattened_duration_ticks.get())
        .sum::<u64>()
        .max(1);

    let pad_x = 10.0;
    let inner_w = (canvas_w - pad_x * 2.0).max(40.0);
    let bar_h = (canvas_h * 0.48).max(20.0);
    let bar_y = 10.0;

    for step in &steps {
        let x0 = pad_x + (step.flattened_start_tick.get() as f32 / total_ticks as f32) * inner_w;
        let w = ((step.flattened_duration_ticks.get() as f32 / total_ticks as f32) * inner_w)
            .max(8.0)
            - 2.0;
        let color = section_color(step.section_kind, dark);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0, bar_y, w.max(6.0), bar_h),
            fill: color,
            stroke: border,
            stroke_width: 1.0,
            opacity: 0.92,
        });
    }

    let ruler_y = bar_y + bar_h + 10.0;
    let ruler_h = (canvas_h - ruler_y - 8.0).max(8.0);
    let ruler_fill = if dark {
        Draw2dColor::Rgba([38, 48, 66, 255])
    } else {
        Draw2dColor::Rgba([214, 224, 240, 255])
    };
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(pad_x, ruler_y, inner_w, ruler_h),
        fill: ruler_fill,
        stroke: border,
        stroke_width: 0.8,
        opacity: 0.9,
    });

    cmds.truncate(MAX_ARRANGEMENT_CANVAS_PRIMITIVES);
    cmds
}
