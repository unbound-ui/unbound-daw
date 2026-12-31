use std::collections::BTreeMap;

use unbound_daw_core::automix::{AutoMixSessionSnapshot, AutoMixStage};
use unbound_daw_core::diff::{DiffOverlaySnapshot, GhostChangeKind};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_record::{
    MidiRecordMode, MidiRecordSessionState, MidiRecordingSnapshot,
};
use unbound_daw_core::model::Track;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use crate::views::timeline::TIMELINE_RULER_HEIGHT_PX;
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState};

#[allow(clippy::too_many_arguments)]
pub fn push_clip_ghost_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    overlay: &DiffOverlaySnapshot,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
) {
    for ghost in &overlay.clip_overlays {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 8 {
            break;
        }
        let Some(track_idx) = tracks.iter().position(|t| t.id == ghost.track_id) else {
            continue;
        };
        if !visible_tracks.contains(&track_idx) {
            continue;
        }
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = view_state.track_height_px;
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > canvas_h {
            continue;
        }
        let cy = lane_y + 3.0;
        let ch = (lane_h - 6.0).max(12.0);

        match ghost.change {
            GhostChangeKind::Added => {
                if let (Some(start), Some(dur)) = (ghost.after_start, ghost.after_duration) {
                    let s = start.get();
                    let e = s.saturating_add(dur.get());
                    if e > vis_start && s < vis_end {
                        let x0 = view_state.tick_to_x(s).max(5.0);
                        let x1 = view_state.tick_to_x(e).min(canvas_w - 1.0);
                        let cw = (x1 - x0).max(6.0);
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(x0, cy, cw, ch),
                            radii: [4.0; 4],
                            fill: Draw2dColor::Token(Token::SUCCESS),
                            stroke: Draw2dColor::Token(Token::SUCCESS),
                            stroke_width: 1.75,
                            opacity: 0.30,
                        });
                        cmds.push(Draw2dCommand::text(
                            Rect::new(x0 + 4.0, cy + 2.0, 14.0, 14.0),
                            "+",
                            11.0,
                            Draw2dColor::Token(Token::ON_PRIMARY),
                        ));
                    }
                }
            }
            GhostChangeKind::Removed => {
                if let (Some(start), Some(dur)) = (ghost.before_start, ghost.before_duration) {
                    let s = start.get();
                    let e = s.saturating_add(dur.get());
                    if e > vis_start && s < vis_end {
                        let x0 = view_state.tick_to_x(s).max(5.0);
                        let x1 = view_state.tick_to_x(e).min(canvas_w - 1.0);
                        let cw = (x1 - x0).max(6.0);
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(x0, cy, cw, ch),
                            radii: [4.0; 4],
                            fill: Draw2dColor::Token(Token::ERROR),
                            stroke: Draw2dColor::Token(Token::ERROR),
                            stroke_width: 1.5,
                            opacity: 0.25,
                        });
                        cmds.push(Draw2dCommand::Line {
                            start: Vec2::new(x0 + 2.0, cy + ch * 0.5),
                            end: Vec2::new(x0 + cw - 2.0, cy + ch * 0.5),
                            color: Draw2dColor::Token(Token::ERROR),
                            width: 1.5,
                            opacity: 0.85,
                        });
                    }
                }
            }
            GhostChangeKind::Modified => {
                if let (Some(bs), Some(bd)) = (ghost.before_start, ghost.before_duration) {
                    let s0 = bs.get();
                    let e0 = s0.saturating_add(bd.get());
                    if e0 > vis_start && s0 < vis_end {
                        let bx0 = view_state.tick_to_x(s0).max(5.0);
                        let bx1 = view_state.tick_to_x(e0).min(canvas_w - 1.0);
                        let bw = (bx1 - bx0).max(6.0);
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(bx0, cy, bw, ch),
                            radii: [4.0; 4],
                            fill: Draw2dColor::Token(Token::WARNING),
                            stroke: Draw2dColor::Token(Token::WARNING),
                            stroke_width: 1.25,
                            opacity: 0.22,
                        });
                        if let Some(after_s) = ghost.after_start {
                            let ax0 = view_state
                                .tick_to_x(after_s.get())
                                .clamp(5.0, canvas_w - 1.0);
                            if (ax0 - bx0).abs() > 2.0 {
                                let mid_y = cy + ch * 0.5;
                                cmds.push(Draw2dCommand::Line {
                                    start: Vec2::new(bx0 + bw * 0.5, mid_y),
                                    end: Vec2::new(ax0, mid_y),
                                    color: Draw2dColor::Token(Token::WARNING),
                                    width: 1.5,
                                    opacity: 0.9,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}

fn tokens_for_dark_flag(is_dark: bool) -> &'static StudioThemeTokens {
    StudioThemeTokens::for_theme(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    })
}

#[allow(clippy::too_many_arguments)]
pub fn push_midi_record_overdub_ghost(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    midi_recording: &MidiRecordingSnapshot,
    playhead_tick: u64,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    push_midi_record_overdub_ghost_for_tokens(
        cmds,
        tracks,
        visible_tracks,
        view_state,
        midi_recording,
        playhead_tick,
        vis_start,
        vis_end,
        canvas_w,
        canvas_h,
        tokens_for_dark_flag(is_dark),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_midi_record_overdub_ghost_for_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    midi_recording: &MidiRecordingSnapshot,
    playhead_tick: u64,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    tokens: &StudioThemeTokens,
) {
    let rec_fill = tokens.status.error.with_alpha(64).to_draw2d();
    let rec_stroke = tokens.status.error.with_alpha(235).to_draw2d();
    let mode_tag = match midi_recording.mode {
        MidiRecordMode::Overdub => "过录",
        MidiRecordMode::Replace => "覆盖",
    };

    for track_idx in visible_tracks {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 12 {
            break;
        }
        let track = tracks[track_idx];
        if !track.record_arm.armed {
            continue;
        }
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = view_state.track_height_px;
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > canvas_h {
            continue;
        }

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(5.0, lane_y.max(TIMELINE_RULER_HEIGHT_PX), 3.0, lane_h - 1.0),
            fill: rec_stroke,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });

        if let MidiRecordSessionState::Recording {
            start_tick,
            recorded_note_count,
            ..
        } = midi_recording.state
        {
            let s = start_tick.get();
            let e = playhead_tick.max(s.saturating_add(240));
            if e > vis_start && s < vis_end {
                let x0 = view_state.tick_to_x(s).max(8.0);
                let x1 = view_state.tick_to_x(e).min(canvas_w - 1.0);
                let cw = (x1 - x0).max(16.0);
                let cy = lane_y + 4.0;
                let ch = (lane_h - 8.0).max(12.0);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(x0, cy, cw, ch),
                    radii: [4.0; 4],
                    fill: rec_fill,
                    stroke: rec_stroke,
                    stroke_width: 1.5,
                    opacity: 0.95,
                });
                if cw >= 54.0 {
                    let label = format!("{mode_tag} · {recorded_note_count} 音符");
                    cmds.push(Draw2dCommand::text(
                        Rect::new(x0 + 5.0, cy + 3.0, (cw - 8.0).min(110.0), 14.0),
                        label,
                        10.0,
                        rec_stroke,
                    ));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_automix_track_ghost_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    automix: &AutoMixSessionSnapshot,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    push_automix_track_ghost_overlays_for_tokens(
        cmds,
        tracks,
        visible_tracks,
        view_state,
        automix,
        canvas_w,
        canvas_h,
        tokens_for_dark_flag(is_dark),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_automix_track_ghost_overlays_for_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    automix: &AutoMixSessionSnapshot,
    canvas_w: f32,
    canvas_h: f32,
    tokens: &StudioThemeTokens,
) {
    if !matches!(
        automix.stage,
        AutoMixStage::ReadyForReview | AutoMixStage::PreviewingCandidate
    ) {
        return;
    }
    let Some(best) = &automix.best_candidate else {
        return;
    };

    let mut per_track_count: BTreeMap<TrackId, usize> = BTreeMap::new();
    for adj in &best.adjustments {
        if let Some(tid) = adj.track_id {
            *per_track_count.entry(tid).or_insert(0) += 1;
        }
    }
    if per_track_count.is_empty() {
        return;
    }

    let badge_fill = tokens.surface.overlay.with_alpha(228).to_draw2d();
    let badge_stroke = tokens.status.collab_diff.with_alpha(230).to_draw2d();
    let text_color = tokens.text.primary.to_draw2d();

    for track_idx in visible_tracks {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 8 {
            break;
        }
        let track = tracks[track_idx];
        let Some(&count) = per_track_count.get(&track.id) else {
            continue;
        };
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = view_state.track_height_px;
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > canvas_h {
            continue;
        }
        let bw = 82.0_f32.min((canvas_w - 16.0).max(40.0));
        let bx = (canvas_w - bw - 8.0).max(8.0);
        let by = lane_y + 4.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bw, 16.0),
            radii: [3.0; 4],
            fill: badge_fill,
            stroke: badge_stroke,
            stroke_width: 1.0,
            opacity: 0.94,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 4.0, by + 1.0, bw - 8.0, 14.0),
            format!("混音待审 · {count}"),
            10.0,
            text_color,
        ));
    }
}

pub fn push_frozen_track_waveform_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    push_frozen_track_waveform_overlays_for_tokens(
        cmds,
        tracks,
        visible_tracks,
        view_state,
        canvas_w,
        canvas_h,
        tokens_for_dark_flag(is_dark),
    );
}

pub fn push_frozen_track_waveform_overlays_for_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    canvas_w: f32,
    canvas_h: f32,
    tokens: &StudioThemeTokens,
) {
    let is_dark = tokens.id.is_dark();
    for track_idx in visible_tracks {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 24 {
            break;
        }
        let track = tracks[track_idx];
        if !matches!(
            track.freeze_state,
            unbound_daw_core::freeze::TrackFreezeState::Frozen(_)
        ) {
            continue;
        }
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = (view_state.track_height_px - 4.0).max(20.0);
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > canvas_h {
            continue;
        }
        let oy = lane_y + 2.0;
        let overlay = crate::views::freeze_panel::build_frozen_waveform_overlay_commands(
            (canvas_w - 4.0).max(32.0),
            lane_h,
            is_dark,
        );
        for cmd in overlay {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 4 {
                break;
            }
            let shifted = match cmd {
                Draw2dCommand::RoundedRect {
                    rect,
                    radii,
                    fill,
                    stroke,
                    stroke_width,
                    opacity,
                } => Draw2dCommand::RoundedRect {
                    rect: Rect::new(
                        rect.origin.x + 2.0,
                        rect.origin.y + oy,
                        rect.size.x,
                        rect.size.y,
                    ),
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
                    start: unbound_ui::math::Vec2::new(start.x + 2.0, start.y + oy),
                    end: unbound_ui::math::Vec2::new(end.x + 2.0, end.y + oy),
                    color,
                    width,
                    opacity,
                },
                other => other,
            };
            cmds.push(shifted);
        }
    }
}
