use unbound_daw_core::audio_clip::{AudioClip, AudioFadeCurve};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline::TIMELINE_RULER_HEIGHT_PX;
use crate::views::timeline::automation::{clamp_capsule_rect, compute_capsule_width_px};
use crate::views::timeline_clip_ops::copy::{
    COPY_STATUS_FADE_CLAMPED, COPY_STATUS_GAIN_RESET, COPY_STATUS_IDLE, COPY_STATUS_LOOP_PREVIEW,
    format_fade_capsule, format_gain_db_capsule, format_loop_capsule,
};
use crate::views::timeline_clip_ops::marquee::clip_screen_rect;
use crate::views::timeline_clip_ops::state::{
    ActiveHandleDrag, ClipBatchCommit, ClipHandleHit, ClipHandleKind, ClipRef, TimelineClipOpsState,
};
use crate::views::viewmodel::TimelineViewState;

pub const MIN_CLIP_GAIN_DB: f64 = -24.0;
pub const MAX_CLIP_GAIN_DB: f64 = 12.0;
pub const GAIN_DB_STEP: f64 = 0.1;
pub const GAIN_DRAG_DB_PER_PX: f64 = 0.2;

pub const HANDLE_TOP_OFFSET_PX: f32 = 6.0;
pub const FADE_HANDLE_RADIUS_PX: f32 = 5.5;
pub const FADE_HANDLE_HIT_RADIUS_PX: f32 = 9.0;
pub const GAIN_LINE_HIT_TOLERANCE_PX: f32 = 5.5;
pub const GAIN_LINE_SIDE_MARGIN_PX: f32 = 12.0;
pub const LOOP_HANDLE_WIDTH_PX: f32 = 12.0;
pub const LOOP_HANDLE_HEIGHT_PX: f32 = 14.0;
pub const MIN_CLIP_WIDTH_FOR_HANDLES_PX: f32 = 28.0;
pub const FADE_CURVE_SEGMENTS: usize = 12;
pub const MAX_LOOP_REPEATS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipHandleGeometry {
    pub clip_rect: Rect,
    pub fade_in_center: Option<Vec2>,
    pub fade_out_center: Option<Vec2>,
    pub gain_line_y: Option<f32>,
    pub gain_line_x0: f32,
    pub gain_line_x1: f32,
    pub loop_handle_rect: Rect,
}

pub fn quantize_gain_db(raw_db: f64) -> f64 {
    let clamped = if raw_db.is_finite() {
        raw_db.clamp(MIN_CLIP_GAIN_DB, MAX_CLIP_GAIN_DB)
    } else {
        0.0
    };
    let steps = (clamped / GAIN_DB_STEP).round();
    let quantized = (steps * GAIN_DB_STEP).clamp(MIN_CLIP_GAIN_DB, MAX_CLIP_GAIN_DB);
    if quantized.abs() < 1e-6 {
        0.0
    } else {
        quantized
    }
}

pub fn gain_db_to_y(gain_db: f64, clip_rect: Rect) -> f32 {
    let norm = ((gain_db.clamp(MIN_CLIP_GAIN_DB, MAX_CLIP_GAIN_DB) - MIN_CLIP_GAIN_DB)
        / (MAX_CLIP_GAIN_DB - MIN_CLIP_GAIN_DB)) as f32;
    let top = clip_rect.origin.y + 12.0;
    let bottom = (clip_rect.origin.y + clip_rect.size.y - 10.0).max(top + 4.0);
    bottom - norm * (bottom - top)
}

pub fn evaluate_fade_gain(curve: AudioFadeCurve, t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    match curve {
        AudioFadeCurve::Linear => x,
        AudioFadeCurve::EqualPower => (x * std::f32::consts::FRAC_PI_2).sin(),
        AudioFadeCurve::Exponential => x * x,
    }
}

pub fn clamp_fade_in(
    candidate_ticks: u64,
    fade_out_ticks: u64,
    duration_ticks: u64,
) -> (u64, bool) {
    let max_in = duration_ticks.saturating_sub(fade_out_ticks);
    if candidate_ticks > max_in {
        (max_in, true)
    } else {
        (candidate_ticks, false)
    }
}

pub fn clamp_fade_out(
    candidate_ticks: u64,
    fade_in_ticks: u64,
    duration_ticks: u64,
) -> (u64, bool) {
    let max_out = duration_ticks.saturating_sub(fade_in_ticks);
    if candidate_ticks > max_out {
        (max_out, true)
    } else {
        (candidate_ticks, false)
    }
}

pub fn compute_audio_handle_geometry(
    audio_clip: &AudioClip,
    clip_rect: Rect,
    view_state: &TimelineViewState,
    active_override: Option<&ActiveHandleDrag>,
) -> ClipHandleGeometry {
    let (fade_in_ticks, fade_out_ticks, gain_db) = match active_override {
        Some(drag) => (
            drag.preview_fade_in_ticks,
            drag.preview_fade_out_ticks,
            drag.preview_gain_db,
        ),
        None => (
            audio_clip.fade_in_ticks,
            audio_clip.fade_out_ticks,
            audio_clip.gain_db.get(),
        ),
    };
    let px_per_tick = view_state.pixels_per_tick.max(1e-4);
    let max_w = clip_rect.size.x.max(0.0);
    let fade_in_px = ((fade_in_ticks as f32) * px_per_tick).clamp(0.0, max_w);
    let fade_out_px =
        ((fade_out_ticks as f32) * px_per_tick).clamp(0.0, (max_w - fade_in_px).max(0.0));

    let top_y = clip_rect.origin.y + HANDLE_TOP_OFFSET_PX;
    let fade_in_center = Some(Vec2::new(clip_rect.origin.x + fade_in_px, top_y));
    let fade_out_center = Some(Vec2::new(
        clip_rect.origin.x + clip_rect.size.x - fade_out_px,
        top_y,
    ));
    let gain_line_y = Some(gain_db_to_y(gain_db, clip_rect));
    let gain_line_x0 =
        (clip_rect.origin.x + GAIN_LINE_SIDE_MARGIN_PX).min(clip_rect.origin.x + max_w);
    let gain_line_x1 = (clip_rect.origin.x + max_w - GAIN_LINE_SIDE_MARGIN_PX).max(gain_line_x0);

    let loop_w = LOOP_HANDLE_WIDTH_PX.min(max_w * 0.4).max(6.0);
    let loop_h = LOOP_HANDLE_HEIGHT_PX.min(clip_rect.size.y * 0.5).max(8.0);
    let loop_handle_rect = Rect::new(
        clip_rect.origin.x + clip_rect.size.x - loop_w,
        clip_rect.origin.y + clip_rect.size.y - loop_h,
        loop_w,
        loop_h,
    );

    ClipHandleGeometry {
        clip_rect,
        fade_in_center,
        fade_out_center,
        gain_line_y,
        gain_line_x0,
        gain_line_x1,
        loop_handle_rect,
    }
}

pub fn compute_midi_handle_geometry(clip_rect: Rect) -> ClipHandleGeometry {
    let max_w = clip_rect.size.x.max(0.0);
    let loop_w = LOOP_HANDLE_WIDTH_PX.min(max_w * 0.4).max(6.0);
    let loop_h = LOOP_HANDLE_HEIGHT_PX.min(clip_rect.size.y * 0.5).max(8.0);
    let loop_handle_rect = Rect::new(
        clip_rect.origin.x + clip_rect.size.x - loop_w,
        clip_rect.origin.y + clip_rect.size.y - loop_h,
        loop_w,
        loop_h,
    );
    ClipHandleGeometry {
        clip_rect,
        fade_in_center: None,
        fade_out_center: None,
        gain_line_y: None,
        gain_line_x0: clip_rect.origin.x,
        gain_line_x1: clip_rect.origin.x,
        loop_handle_rect,
    }
}

fn point_in_rect(pt: Vec2, rect: Rect) -> bool {
    pt.x >= rect.origin.x
        && pt.x <= rect.origin.x + rect.size.x
        && pt.y >= rect.origin.y
        && pt.y <= rect.origin.y + rect.size.y
}

fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

pub fn hit_test_clip_handles(
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
) -> Option<ClipHandleHit> {
    if pointer.y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let fade_r_sq = FADE_HANDLE_HIT_RADIUS_PX * FADE_HANDLE_HIT_RADIUS_PX;

    for (track_idx, track) in project.tracks.values().enumerate() {
        for audio_clip in track.audio_clips.values() {
            let clip_rect = clip_screen_rect(
                track_idx,
                audio_clip.start.get(),
                audio_clip.duration.get(),
                view_state,
            );
            if clip_rect.size.x < MIN_CLIP_WIDTH_FOR_HANDLES_PX {
                continue;
            }
            let geom = compute_audio_handle_geometry(audio_clip, clip_rect, view_state, None);
            let clip_ref = ClipRef::Audio {
                track_id: track.id,
                audio_clip_id: audio_clip.id,
            };

            let mut best_fade: Option<(f32, ClipHandleKind, Vec2)> = None;
            if let Some(c) = geom.fade_in_center {
                let d = dist_sq(pointer, c);
                if d <= fade_r_sq {
                    best_fade = Some((d, ClipHandleKind::FadeIn, c));
                }
            }
            if let Some(c) = geom.fade_out_center {
                let d = dist_sq(pointer, c);
                if d <= fade_r_sq && best_fade.is_none_or(|(bd, _, _)| d < bd) {
                    best_fade = Some((d, ClipHandleKind::FadeOut, c));
                }
            }
            if let Some((_, kind, anchor)) = best_fade {
                return Some(ClipHandleHit {
                    clip: clip_ref,
                    kind,
                    anchor,
                });
            }

            if point_in_rect(pointer, geom.loop_handle_rect) {
                return Some(ClipHandleHit {
                    clip: clip_ref,
                    kind: ClipHandleKind::LoopExtend,
                    anchor: Vec2::new(
                        geom.loop_handle_rect.origin.x + geom.loop_handle_rect.size.x * 0.5,
                        geom.loop_handle_rect.origin.y + geom.loop_handle_rect.size.y * 0.5,
                    ),
                });
            }

            if let Some(gy) = geom.gain_line_y
                && pointer.x >= geom.gain_line_x0
                && pointer.x <= geom.gain_line_x1
                && (pointer.y - gy).abs() <= GAIN_LINE_HIT_TOLERANCE_PX
            {
                return Some(ClipHandleHit {
                    clip: clip_ref,
                    kind: ClipHandleKind::GainLine,
                    anchor: Vec2::new(pointer.x, gy),
                });
            }
        }

        for midi_clip in track.clips.values() {
            let clip_rect = clip_screen_rect(
                track_idx,
                midi_clip.start.get(),
                midi_clip.duration.get(),
                view_state,
            );
            if clip_rect.size.x < MIN_CLIP_WIDTH_FOR_HANDLES_PX {
                continue;
            }
            let geom = compute_midi_handle_geometry(clip_rect);
            if point_in_rect(pointer, geom.loop_handle_rect) {
                return Some(ClipHandleHit {
                    clip: ClipRef::Midi {
                        track_id: track.id,
                        clip_id: midi_clip.id,
                    },
                    kind: ClipHandleKind::LoopExtend,
                    anchor: Vec2::new(
                        geom.loop_handle_rect.origin.x + geom.loop_handle_rect.size.x * 0.5,
                        geom.loop_handle_rect.origin.y + geom.loop_handle_rect.size.y * 0.5,
                    ),
                });
            }
        }
    }

    None
}

pub fn begin_handle_drag(
    state: &mut TimelineClipOpsState,
    project: &Project,
    hit: ClipHandleHit,
    pointer: Vec2,
) -> bool {
    state.context_menu.close();
    state.marquee = None;

    let drag = match hit.clip {
        ClipRef::Audio {
            track_id,
            audio_clip_id,
        } => {
            let Some(audio_clip) = project
                .tracks
                .get(&track_id)
                .and_then(|t| t.audio_clips.get(&audio_clip_id))
            else {
                return false;
            };
            ActiveHandleDrag {
                clip: hit.clip,
                kind: hit.kind,
                origin_pointer: pointer,
                current_pointer: pointer,
                clip_start_tick: audio_clip.start.get(),
                clip_duration_ticks: audio_clip.duration.get(),
                origin_fade_in_ticks: audio_clip.fade_in_ticks,
                origin_fade_out_ticks: audio_clip.fade_out_ticks,
                preview_fade_in_ticks: audio_clip.fade_in_ticks,
                preview_fade_out_ticks: audio_clip.fade_out_ticks,
                fade_curve: audio_clip.fade_curve,
                origin_gain_db: quantize_gain_db(audio_clip.gain_db.get()),
                preview_gain_db: quantize_gain_db(audio_clip.gain_db.get()),
                loop_source_ticks: audio_clip.duration.get().max(1),
                preview_loop_total_ticks: audio_clip.duration.get().max(1),
                preview_loop_repeats: 1,
                clamped: false,
            }
        }
        ClipRef::Midi { track_id, clip_id } => {
            if hit.kind != ClipHandleKind::LoopExtend {
                return false;
            }
            let Some(midi_clip) = project
                .tracks
                .get(&track_id)
                .and_then(|t| t.clips.get(&clip_id))
            else {
                return false;
            };
            ActiveHandleDrag {
                clip: hit.clip,
                kind: hit.kind,
                origin_pointer: pointer,
                current_pointer: pointer,
                clip_start_tick: midi_clip.start.get(),
                clip_duration_ticks: midi_clip.duration.get(),
                origin_fade_in_ticks: 0,
                origin_fade_out_ticks: 0,
                preview_fade_in_ticks: 0,
                preview_fade_out_ticks: 0,
                fade_curve: AudioFadeCurve::Linear,
                origin_gain_db: 0.0,
                preview_gain_db: 0.0,
                loop_source_ticks: midi_clip.duration.get().max(1),
                preview_loop_total_ticks: midi_clip.duration.get().max(1),
                preview_loop_repeats: 1,
                clamped: false,
            }
        }
    };

    if !state.selection.contains(hit.clip) {
        state.selection.select_single(hit.clip);
    }
    state.active_handle = Some(drag);
    true
}

pub fn update_handle_drag(
    state: &mut TimelineClipOpsState,
    view_state: &TimelineViewState,
    pointer: Vec2,
) -> Option<ActiveHandleDrag> {
    let bpm_milli = state.bpm_milli;
    let drag = state.active_handle.as_mut()?;
    drag.current_pointer = pointer;
    let px_per_tick = view_state.pixels_per_tick.max(1e-4);

    match drag.kind {
        ClipHandleKind::FadeIn => {
            let clip_x0 = view_state.tick_to_x(drag.clip_start_tick);
            let raw_ticks = ((pointer.x - clip_x0).max(0.0) / px_per_tick).round() as u64;
            let (clamped_in, clamped) = clamp_fade_in(
                raw_ticks,
                drag.origin_fade_out_ticks,
                drag.clip_duration_ticks,
            );
            drag.preview_fade_in_ticks = clamped_in;
            drag.preview_fade_out_ticks = drag.origin_fade_out_ticks;
            drag.clamped = clamped;
            state.status_message = if clamped {
                COPY_STATUS_FADE_CLAMPED.to_string()
            } else {
                format_fade_capsule(true, clamped_in, bpm_milli)
            };
        }
        ClipHandleKind::FadeOut => {
            let clip_x1 = view_state.tick_to_x(
                drag.clip_start_tick
                    .saturating_add(drag.clip_duration_ticks),
            );
            let raw_ticks = ((clip_x1 - pointer.x).max(0.0) / px_per_tick).round() as u64;
            let (clamped_out, clamped) = clamp_fade_out(
                raw_ticks,
                drag.origin_fade_in_ticks,
                drag.clip_duration_ticks,
            );
            drag.preview_fade_in_ticks = drag.origin_fade_in_ticks;
            drag.preview_fade_out_ticks = clamped_out;
            drag.clamped = clamped;
            state.status_message = if clamped {
                COPY_STATUS_FADE_CLAMPED.to_string()
            } else {
                format_fade_capsule(false, clamped_out, bpm_milli)
            };
        }
        ClipHandleKind::GainLine => {
            let delta_y = drag.origin_pointer.y - pointer.y;
            let raw_db = drag.origin_gain_db + f64::from(delta_y) * GAIN_DRAG_DB_PER_PX;
            let quantized = quantize_gain_db(raw_db);
            drag.clamped = raw_db < MIN_CLIP_GAIN_DB - 1e-6 || raw_db > MAX_CLIP_GAIN_DB + 1e-6;
            drag.preview_gain_db = quantized;
            state.status_message = format_gain_db_capsule(quantized);
        }
        ClipHandleKind::LoopExtend => {
            let clip_x0 = view_state.tick_to_x(drag.clip_start_tick);
            let source_ticks = drag.loop_source_ticks.max(1);
            let desired_ticks = ((pointer.x - clip_x0).max(0.0) / px_per_tick).round() as u64;
            let raw_repeats =
                ((desired_ticks.saturating_add(source_ticks / 2)) / source_ticks).max(1) as usize;
            let repeats = raw_repeats.clamp(1, MAX_LOOP_REPEATS);
            drag.clamped = raw_repeats > MAX_LOOP_REPEATS;
            drag.preview_loop_repeats = repeats;
            drag.preview_loop_total_ticks = source_ticks.saturating_mul(repeats as u64);
            state.status_message = if repeats > 1 {
                format_loop_capsule(repeats, drag.preview_loop_total_ticks)
            } else {
                COPY_STATUS_LOOP_PREVIEW.to_string()
            };
        }
    }

    Some(*drag)
}

pub fn commit_handle_drag(state: &mut TimelineClipOpsState) -> Option<ClipBatchCommit> {
    let drag = state.active_handle.take()?;
    let commit = match drag.kind {
        ClipHandleKind::FadeIn | ClipHandleKind::FadeOut => match drag.clip {
            ClipRef::Audio {
                track_id,
                audio_clip_id,
            } => Some(ClipBatchCommit::SetAudioClipFades {
                track_id,
                audio_clip_id,
                fade_in_ticks: drag.preview_fade_in_ticks,
                fade_out_ticks: drag.preview_fade_out_ticks,
            }),
            ClipRef::Midi { .. } => None,
        },
        ClipHandleKind::GainLine => Some(ClipBatchCommit::SetAudioClipGainDb {
            clips: vec![drag.clip],
            gain_db: drag.preview_gain_db,
        }),
        ClipHandleKind::LoopExtend => Some(ClipBatchCommit::SetClipLoopDuration {
            clip: drag.clip,
            source_duration_ticks: drag.loop_source_ticks,
            total_duration_ticks: drag.preview_loop_total_ticks,
            repeats: drag.preview_loop_repeats,
        }),
    };
    state.last_commit = commit.clone();
    state.status_message = COPY_STATUS_IDLE.to_string();
    commit
}

pub fn handle_gain_double_click(
    state: &mut TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
) -> Option<ClipBatchCommit> {
    let hit = hit_test_clip_handles(project, view_state, pointer)?;
    if hit.kind != ClipHandleKind::GainLine || !hit.clip.is_audio() {
        return None;
    }
    state.active_handle = None;
    let commit = ClipBatchCommit::SetAudioClipGainDb {
        clips: vec![hit.clip],
        gain_db: 0.0,
    };
    state.last_commit = Some(commit.clone());
    state.status_message = COPY_STATUS_GAIN_RESET.to_string();
    Some(commit)
}

fn push_readout_capsule(
    cmds: &mut Vec<Draw2dCommand>,
    anchor: Vec2,
    label: &str,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    let cap_w = compute_capsule_width_px(label);
    let rect = clamp_capsule_rect(
        anchor,
        Vec2::new(cap_w, 18.0),
        canvas_w,
        canvas_h,
        TIMELINE_RULER_HEIGHT_PX,
    );
    let (fill, stroke, text_col) = if is_dark {
        (
            Draw2dColor::Token(Token::SURFACE_RAISED),
            Draw2dColor::Rgba([56, 189, 248, 235]),
            Draw2dColor::Token(Token::ON_SURFACE),
        )
    } else {
        (
            Draw2dColor::Rgba([255, 255, 255, 248]),
            Draw2dColor::Rgba([2, 132, 199, 235]),
            Draw2dColor::Rgba([15, 23, 42, 255]),
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 0.98,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 5.0,
            rect.origin.y + 2.0,
            (rect.width() - 10.0).max(16.0),
            14.0,
        ),
        label.to_string(),
        10.0,
        text_col,
    ));
}

fn push_fade_curve_preview(
    cmds: &mut Vec<Draw2dCommand>,
    clip_rect: Rect,
    width_px: f32,
    is_fade_in: bool,
    curve: AudioFadeCurve,
    is_dark: bool,
    active: bool,
) {
    if width_px < 1.5 {
        return;
    }
    let stroke = match (is_dark, active) {
        (true, true) => Draw2dColor::Rgba([56, 189, 248, 255]),
        (true, false) => Draw2dColor::Rgba([148, 210, 255, 215]),
        (false, true) => Draw2dColor::Rgba([2, 132, 199, 255]),
        (false, false) => Draw2dColor::Rgba([3, 105, 161, 200]),
    };
    let shade = if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 128])
    } else {
        Draw2dColor::Rgba([226, 232, 240, 148])
    };
    let x_start = if is_fade_in {
        clip_rect.origin.x
    } else {
        clip_rect.origin.x + clip_rect.size.x - width_px
    };
    let mut prev = Vec2::ZERO;
    for step in 0..=FADE_CURVE_SEGMENTS {
        let frac = step as f32 / FADE_CURVE_SEGMENTS as f32;
        let t = if is_fade_in { frac } else { 1.0 - frac };
        let env = evaluate_fade_gain(curve, t);
        let cur = Vec2::new(
            x_start + frac * width_px,
            clip_rect.origin.y + (1.0 - env) * clip_rect.size.y,
        );
        if step > 0 {
            let seg_w = (cur.x - prev.x).max(1.0);
            let shade_h = (((prev.y + cur.y) * 0.5) - clip_rect.origin.y).max(0.0);
            if shade_h > 0.5 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(prev.x, clip_rect.origin.y, seg_w, shade_h),
                    fill: shade,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.7,
                });
            }
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: cur,
                color: stroke,
                width: if active { 2.0 } else { 1.4 },
                opacity: 1.0,
            });
        }
        prev = cur;
    }
}

pub fn push_clip_handle_overlay_commands(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    state: &TimelineClipOpsState,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    let accent = if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let gain_col = if is_dark {
        Draw2dColor::Rgba([250, 204, 21, 235])
    } else {
        Draw2dColor::Rgba([202, 138, 4, 235])
    };
    let loop_col = if is_dark {
        Draw2dColor::Rgba([167, 139, 250, 235])
    } else {
        Draw2dColor::Rgba([124, 58, 237, 235])
    };

    for (track_idx, track) in project.tracks.values().enumerate() {
        for audio_clip in track.audio_clips.values() {
            let clip_ref = ClipRef::Audio {
                track_id: track.id,
                audio_clip_id: audio_clip.id,
            };
            let is_active_clip = state
                .active_handle
                .is_some_and(|drag| drag.clip == clip_ref);
            let is_hovered_clip = state.hovered_handle.is_some_and(|h| h.clip == clip_ref);
            let is_selected = state.selection.contains(clip_ref);
            if !is_selected && !is_active_clip && !is_hovered_clip {
                continue;
            }
            let clip_rect = clip_screen_rect(
                track_idx,
                audio_clip.start.get(),
                audio_clip.duration.get(),
                view_state,
            );
            if clip_rect.size.x < MIN_CLIP_WIDTH_FOR_HANDLES_PX {
                continue;
            }
            let active_override = state.active_handle.as_ref().filter(|d| d.clip == clip_ref);
            let geom =
                compute_audio_handle_geometry(audio_clip, clip_rect, view_state, active_override);

            let (fade_in_ticks, fade_out_ticks) = match active_override {
                Some(d) => (d.preview_fade_in_ticks, d.preview_fade_out_ticks),
                None => (audio_clip.fade_in_ticks, audio_clip.fade_out_ticks),
            };
            let px_per_tick = view_state.pixels_per_tick.max(1e-4);
            let fade_in_px = (fade_in_ticks as f32 * px_per_tick).min(clip_rect.size.x);
            let fade_out_px =
                (fade_out_ticks as f32 * px_per_tick).min((clip_rect.size.x - fade_in_px).max(0.0));

            push_fade_curve_preview(
                cmds,
                clip_rect,
                fade_in_px,
                true,
                audio_clip.fade_curve,
                is_dark,
                active_override.is_some_and(|d| d.kind == ClipHandleKind::FadeIn),
            );
            push_fade_curve_preview(
                cmds,
                clip_rect,
                fade_out_px,
                false,
                audio_clip.fade_curve,
                is_dark,
                active_override.is_some_and(|d| d.kind == ClipHandleKind::FadeOut),
            );

            for (center_opt, kind) in [
                (geom.fade_in_center, ClipHandleKind::FadeIn),
                (geom.fade_out_center, ClipHandleKind::FadeOut),
            ] {
                if let Some(center) = center_opt {
                    let active = active_override.is_some_and(|d| d.kind == kind);
                    let radius = if active {
                        FADE_HANDLE_RADIUS_PX + 1.2
                    } else {
                        FADE_HANDLE_RADIUS_PX
                    };
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(
                            center.x - radius,
                            center.y - radius,
                            radius * 2.0,
                            radius * 2.0,
                        ),
                        radii: [radius; 4],
                        fill: if active {
                            accent
                        } else {
                            Draw2dColor::Token(Token::SURFACE_RAISED)
                        },
                        stroke: accent,
                        stroke_width: 1.5,
                        opacity: 0.98,
                    });
                }
            }

            if let Some(gy) = geom.gain_line_y {
                let active_gain =
                    active_override.is_some_and(|d| d.kind == ClipHandleKind::GainLine);
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(geom.gain_line_x0, gy),
                    end: Vec2::new(geom.gain_line_x1, gy),
                    color: gain_col,
                    width: if active_gain { 2.4 } else { 1.4 },
                    opacity: if active_gain { 1.0 } else { 0.85 },
                });
                let mid_x = (geom.gain_line_x0 + geom.gain_line_x1) * 0.5;
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(mid_x, gy),
                    radius: if active_gain { 4.5 } else { 3.2 },
                    fill: gain_col,
                    stroke: Draw2dColor::Token(Token::SURFACE),
                    stroke_width: 1.0,
                    opacity: 0.98,
                });
            }

            cmds.push(Draw2dCommand::RoundedRect {
                rect: geom.loop_handle_rect,
                radii: [2.5; 4],
                fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                stroke: loop_col,
                stroke_width: 1.2,
                opacity: 0.92,
            });
        }

        for midi_clip in track.clips.values() {
            let clip_ref = ClipRef::Midi {
                track_id: track.id,
                clip_id: midi_clip.id,
            };
            let is_active_clip = state
                .active_handle
                .is_some_and(|drag| drag.clip == clip_ref);
            let is_selected = state.selection.contains(clip_ref);
            if !is_selected && !is_active_clip {
                continue;
            }
            let clip_rect = clip_screen_rect(
                track_idx,
                midi_clip.start.get(),
                midi_clip.duration.get(),
                view_state,
            );
            if clip_rect.size.x < MIN_CLIP_WIDTH_FOR_HANDLES_PX {
                continue;
            }
            let geom = compute_midi_handle_geometry(clip_rect);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: geom.loop_handle_rect,
                radii: [2.5; 4],
                fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                stroke: loop_col,
                stroke_width: 1.2,
                opacity: 0.92,
            });
        }
    }

    if let Some(drag) = state.active_handle {
        match drag.kind {
            ClipHandleKind::FadeIn => {
                let label = format_fade_capsule(true, drag.preview_fade_in_ticks, state.bpm_milli);
                push_readout_capsule(
                    cmds,
                    drag.current_pointer,
                    &label,
                    canvas_w,
                    canvas_h,
                    is_dark,
                );
            }
            ClipHandleKind::FadeOut => {
                let label =
                    format_fade_capsule(false, drag.preview_fade_out_ticks, state.bpm_milli);
                push_readout_capsule(
                    cmds,
                    drag.current_pointer,
                    &label,
                    canvas_w,
                    canvas_h,
                    is_dark,
                );
            }
            ClipHandleKind::GainLine => {
                let label = format_gain_db_capsule(drag.preview_gain_db);
                push_readout_capsule(
                    cmds,
                    drag.current_pointer,
                    &label,
                    canvas_w,
                    canvas_h,
                    is_dark,
                );
            }
            ClipHandleKind::LoopExtend => {
                if let Some((track_idx, _)) = project
                    .tracks
                    .values()
                    .enumerate()
                    .find(|(_, t)| t.id == drag.clip.track_id())
                {
                    let total_rect = clip_screen_rect(
                        track_idx,
                        drag.clip_start_tick,
                        drag.preview_loop_total_ticks,
                        view_state,
                    );
                    let origin_x1 = view_state
                        .tick_to_x(drag.clip_start_tick.saturating_add(drag.loop_source_ticks));
                    let ext_w = (total_rect.origin.x + total_rect.size.x - origin_x1).max(0.0);
                    if ext_w > 1.0 {
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(
                                origin_x1,
                                total_rect.origin.y,
                                ext_w,
                                total_rect.size.y,
                            ),
                            radii: [3.0; 4],
                            fill: if is_dark {
                                Draw2dColor::Rgba([167, 139, 250, 42])
                            } else {
                                Draw2dColor::Rgba([124, 58, 237, 30])
                            },
                            stroke: loop_col,
                            stroke_width: 1.4,
                            opacity: 0.94,
                        });
                    }
                    for repeat_idx in 1..drag.preview_loop_repeats {
                        let notch_tick = drag.clip_start_tick.saturating_add(
                            drag.loop_source_ticks.saturating_mul(repeat_idx as u64),
                        );
                        let nx = view_state.tick_to_x(notch_tick);
                        cmds.push(Draw2dCommand::Line {
                            start: Vec2::new(nx, total_rect.origin.y),
                            end: Vec2::new(nx, total_rect.origin.y + total_rect.size.y),
                            color: loop_col,
                            width: 1.4,
                            opacity: 0.9,
                        });
                        cmds.push(Draw2dCommand::Line {
                            start: Vec2::new(nx - 3.5, total_rect.origin.y),
                            end: Vec2::new(nx + 3.5, total_rect.origin.y + 5.0),
                            color: loop_col,
                            width: 1.6,
                            opacity: 0.98,
                        });
                        cmds.push(Draw2dCommand::Line {
                            start: Vec2::new(nx - 3.5, total_rect.origin.y + total_rect.size.y),
                            end: Vec2::new(nx + 3.5, total_rect.origin.y + total_rect.size.y - 5.0),
                            color: loop_col,
                            width: 1.6,
                            opacity: 0.98,
                        });
                    }
                    let label = format_loop_capsule(
                        drag.preview_loop_repeats,
                        drag.preview_loop_total_ticks,
                    );
                    push_readout_capsule(
                        cmds,
                        Vec2::new(total_rect.origin.x + total_rect.size.x, total_rect.origin.y),
                        &label,
                        canvas_w,
                        canvas_h,
                        is_dark,
                    );
                }
            }
        }
    }
}
