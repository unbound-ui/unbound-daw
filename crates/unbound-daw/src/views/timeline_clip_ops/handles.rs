use thiserror::Error;
use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{AudioClipId, TrackId, TransactionId};
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::TickDuration;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline::evaluate_fade_envelope;
use crate::views::timeline_clip_ops::copy::{
    COPY_STATUS_GAIN_RESET, COPY_TX_LOOP_EXTEND, COPY_TX_RESET_GAIN, COPY_TX_UPDATE_FADE,
    COPY_TX_UPDATE_GAIN, format_fade_capsule, format_gain_capsule, format_loop_capsule,
};
use crate::views::timeline_clip_ops::state::{
    ActiveHandleDrag, ClipBoundsEntry, ClipHandleKind, ClipSelectionKey, EXTRA_FIELD_LOOP_ENABLED,
    EXTRA_FIELD_LOOP_SOURCE_TICKS, TimelineClipOpsState,
};
use crate::views::viewmodel::TimelineViewState;

pub const HANDLE_HIT_RADIUS_PX: f32 = 8.0;
pub const GAIN_LINE_HIT_HALF_HEIGHT_PX: f32 = 6.0;
pub const LOOP_HANDLE_SIZE_PX: f32 = 12.0;
pub const FADE_HANDLE_RADIUS_PX: f32 = 5.0;
pub const FADE_CURVE_SEGMENTS: usize = 12;

pub const MIN_CLIP_GAIN_DB: f64 = -24.0;
pub const MAX_CLIP_GAIN_DB: f64 = 12.0;
pub const GAIN_STEP_DB: f64 = 0.1;
pub const GAIN_DOUBLE_CLICK_WINDOW_MS: u64 = 400;

#[derive(Debug, Error)]
pub enum HandleCommitError {
    #[error("未找到对应的片段")]
    ClipNotFound,
    #[error("增益值超出允许范围")]
    InvalidGain,
    #[error("片段时长必须大于零")]
    InvalidDuration,
    #[error(transparent)]
    Bus(#[from] BusError),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipHandleGeometry {
    pub fade_in_center: Vec2,
    pub fade_out_center: Vec2,
    pub fade_in_width_px: f32,
    pub fade_out_width_px: f32,
    pub gain_line_y: f32,
    pub gain_line_x0: f32,
    pub gain_line_x1: f32,
    pub loop_extend_rect: Rect,
}

pub fn clamp_fade_in_ticks(
    candidate_ticks: u64,
    fade_out_ticks: u64,
    clip_duration_ticks: u64,
) -> u64 {
    let max_allowed = clip_duration_ticks.saturating_sub(fade_out_ticks);
    candidate_ticks.min(max_allowed)
}

pub fn clamp_fade_out_ticks(
    candidate_ticks: u64,
    fade_in_ticks: u64,
    clip_duration_ticks: u64,
) -> u64 {
    let max_allowed = clip_duration_ticks.saturating_sub(fade_in_ticks);
    candidate_ticks.min(max_allowed)
}

pub fn quantize_gain_db(raw_db: f64) -> f64 {
    if !raw_db.is_finite() {
        return 0.0;
    }
    let clamped = raw_db.clamp(MIN_CLIP_GAIN_DB, MAX_CLIP_GAIN_DB);
    let stepped = (clamped / GAIN_STEP_DB).round() * GAIN_STEP_DB;
    let bounded = stepped.clamp(MIN_CLIP_GAIN_DB, MAX_CLIP_GAIN_DB);
    if bounded.abs() < 1e-6 { 0.0 } else { bounded }
}

pub fn gain_db_from_vertical_drag(
    origin_gain_db: f64,
    delta_y_px: f32,
    clip_height_px: f32,
) -> f64 {
    let span_px = (clip_height_px - 16.0).max(20.0);
    let db_span = MAX_CLIP_GAIN_DB - MIN_CLIP_GAIN_DB;
    let delta_db = -(f64::from(delta_y_px) / f64::from(span_px)) * db_span;
    quantize_gain_db(origin_gain_db + delta_db)
}

pub fn gain_db_to_y(gain_db: f64, clip_rect: Rect) -> f32 {
    let top_y = clip_rect.origin.y + 8.0;
    let bottom_y = (clip_rect.origin.y + clip_rect.size.y - 8.0).max(top_y + 4.0);
    let normalized = ((quantize_gain_db(gain_db) - MIN_CLIP_GAIN_DB)
        / (MAX_CLIP_GAIN_DB - MIN_CLIP_GAIN_DB))
        .clamp(0.0, 1.0) as f32;
    bottom_y - normalized * (bottom_y - top_y)
}

pub fn compute_loop_extend_preview(
    source_phrase_ticks: u64,
    target_duration_ticks: u64,
) -> (u64, u32) {
    let unit = source_phrase_ticks.max(1);
    let clamped_duration = target_duration_ticks.max(unit);
    let reps = clamped_duration
        .div_ceil(unit)
        .clamp(1, u64::from(u32::MAX)) as u32;
    (clamped_duration, reps)
}

pub fn compute_clip_handle_geometry(
    clip: &ClipBoundsEntry,
    view_state: &TimelineViewState,
) -> ClipHandleGeometry {
    let px_per_tick = view_state.pixels_per_tick.max(1e-4);
    let max_w = clip.rect.size.x.max(0.0);
    let fade_in_width_px = ((clip.fade_in_ticks as f32) * px_per_tick).clamp(0.0, max_w);
    let fade_out_width_px = ((clip.fade_out_ticks as f32) * px_per_tick)
        .clamp(0.0, (max_w - fade_in_width_px).max(0.0));

    let top_y = clip.rect.origin.y + 6.0;
    let fade_in_center = Vec2::new(clip.rect.origin.x + fade_in_width_px, top_y);
    let fade_out_center = Vec2::new(
        clip.rect.origin.x + clip.rect.size.x - fade_out_width_px,
        top_y,
    );

    let gain_line_y = gain_db_to_y(clip.gain_db, clip.rect);
    let gain_line_x0 = clip.rect.origin.x + 6.0;
    let gain_line_x1 = (clip.rect.origin.x + clip.rect.size.x - 6.0).max(gain_line_x0);

    let loop_size = LOOP_HANDLE_SIZE_PX
        .min(clip.rect.size.x * 0.4)
        .min(clip.rect.size.y * 0.45)
        .max(6.0);
    let loop_extend_rect = Rect::new(
        clip.rect.origin.x + clip.rect.size.x - loop_size - 2.0,
        clip.rect.origin.y + clip.rect.size.y - loop_size - 2.0,
        loop_size,
        loop_size,
    );

    ClipHandleGeometry {
        fade_in_center,
        fade_out_center,
        fade_in_width_px,
        fade_out_width_px,
        gain_line_y,
        gain_line_x0,
        gain_line_x1,
        loop_extend_rect,
    }
}

fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

fn point_in_rect(pt: Vec2, rect: Rect, pad: f32) -> bool {
    pt.x >= rect.origin.x - pad
        && pt.x <= rect.origin.x + rect.size.x + pad
        && pt.y >= rect.origin.y - pad
        && pt.y <= rect.origin.y + rect.size.y + pad
}

pub fn hit_test_clip_handles(
    clips: &[ClipBoundsEntry],
    view_state: &TimelineViewState,
    pointer: Vec2,
    hit_radius_px: f32,
) -> Option<(ClipSelectionKey, ClipHandleKind)> {
    let radius = hit_radius_px.max(2.0);
    let max_dist_sq = radius * radius;

    let mut best_fade: Option<(f32, ClipSelectionKey, ClipHandleKind)> = None;
    for clip in clips {
        if !clip.key.is_audio() {
            continue;
        }
        let geom = compute_clip_handle_geometry(clip, view_state);
        let d_in = dist_sq(pointer, geom.fade_in_center);
        if d_in <= max_dist_sq && best_fade.is_none_or(|(best, _, _)| d_in < best) {
            best_fade = Some((d_in, clip.key, ClipHandleKind::FadeIn));
        }
        let d_out = dist_sq(pointer, geom.fade_out_center);
        if d_out <= max_dist_sq && best_fade.is_none_or(|(best, _, _)| d_out < best) {
            best_fade = Some((d_out, clip.key, ClipHandleKind::FadeOut));
        }
    }
    if let Some((_, key, kind)) = best_fade {
        return Some((key, kind));
    }

    for clip in clips {
        let geom = compute_clip_handle_geometry(clip, view_state);
        if point_in_rect(pointer, geom.loop_extend_rect, 2.0) {
            return Some((clip.key, ClipHandleKind::LoopExtend));
        }
    }

    for clip in clips {
        if !clip.key.is_audio() {
            continue;
        }
        let geom = compute_clip_handle_geometry(clip, view_state);
        if pointer.x >= geom.gain_line_x0
            && pointer.x <= geom.gain_line_x1
            && (pointer.y - geom.gain_line_y).abs() <= GAIN_LINE_HIT_HALF_HEIGHT_PX
        {
            return Some((clip.key, ClipHandleKind::GainLine));
        }
    }

    None
}

pub fn begin_handle_drag(
    state: &mut TimelineClipOpsState,
    clip: &ClipBoundsEntry,
    kind: ClipHandleKind,
    pointer: Vec2,
) -> bool {
    if !clip.key.is_audio()
        && matches!(
            kind,
            ClipHandleKind::FadeIn | ClipHandleKind::FadeOut | ClipHandleKind::GainLine
        )
    {
        return false;
    }

    state.context_menu = None;
    state.marquee = None;
    state.selection.replace_single(clip.key);

    let drag = match kind {
        ClipHandleKind::FadeIn => ActiveHandleDrag::FadeIn {
            target: clip.key,
            origin_ticks: clip.fade_in_ticks,
            preview_ticks: clip.fade_in_ticks,
            other_fade_ticks: clip.fade_out_ticks,
            clip_duration_ticks: clip.duration_ticks,
            curve: clip.fade_curve,
        },
        ClipHandleKind::FadeOut => ActiveHandleDrag::FadeOut {
            target: clip.key,
            origin_ticks: clip.fade_out_ticks,
            preview_ticks: clip.fade_out_ticks,
            other_fade_ticks: clip.fade_in_ticks,
            clip_duration_ticks: clip.duration_ticks,
            curve: clip.fade_curve,
        },
        ClipHandleKind::GainLine => ActiveHandleDrag::GainLine {
            target: clip.key,
            anchor_y: pointer.y,
            origin_gain_db: quantize_gain_db(clip.gain_db),
            preview_gain_db: quantize_gain_db(clip.gain_db),
        },
        ClipHandleKind::LoopExtend => {
            let (dur, reps) =
                compute_loop_extend_preview(clip.source_phrase_ticks, clip.duration_ticks);
            ActiveHandleDrag::LoopExtend {
                target: clip.key,
                origin_duration_ticks: clip.duration_ticks,
                source_phrase_ticks: clip.source_phrase_ticks.max(1),
                preview_duration_ticks: dur,
                repetitions: reps,
            }
        }
    };

    state.active_handle = Some(drag);
    true
}

pub fn update_handle_drag(
    state: &mut TimelineClipOpsState,
    clip: &ClipBoundsEntry,
    pointer: Vec2,
    view_state: &TimelineViewState,
    bpm_milli: u32,
) -> bool {
    let Some(drag) = state.active_handle.as_mut() else {
        return false;
    };
    if drag.target() != clip.key {
        return false;
    }

    let px_per_tick = view_state.pixels_per_tick.max(1e-4);
    match drag {
        ActiveHandleDrag::FadeIn {
            preview_ticks,
            other_fade_ticks,
            clip_duration_ticks,
            ..
        } => {
            let dx = (pointer.x - clip.rect.origin.x).max(0.0);
            let raw_ticks = (f64::from(dx) / f64::from(px_per_tick)).round() as u64;
            *preview_ticks =
                clamp_fade_in_ticks(raw_ticks, *other_fade_ticks, *clip_duration_ticks);
            state.status_capsule = Some(format_fade_capsule(true, *preview_ticks, bpm_milli));
        }
        ActiveHandleDrag::FadeOut {
            preview_ticks,
            other_fade_ticks,
            clip_duration_ticks,
            ..
        } => {
            let clip_right = clip.rect.origin.x + clip.rect.size.x;
            let dx = (clip_right - pointer.x).max(0.0);
            let raw_ticks = (f64::from(dx) / f64::from(px_per_tick)).round() as u64;
            *preview_ticks =
                clamp_fade_out_ticks(raw_ticks, *other_fade_ticks, *clip_duration_ticks);
            state.status_capsule = Some(format_fade_capsule(false, *preview_ticks, bpm_milli));
        }
        ActiveHandleDrag::GainLine {
            anchor_y,
            origin_gain_db,
            preview_gain_db,
            ..
        } => {
            let delta_y = pointer.y - *anchor_y;
            *preview_gain_db =
                gain_db_from_vertical_drag(*origin_gain_db, delta_y, clip.rect.size.y);
            state.status_capsule = Some(format_gain_capsule(*preview_gain_db));
        }
        ActiveHandleDrag::LoopExtend {
            source_phrase_ticks,
            preview_duration_ticks,
            repetitions,
            ..
        } => {
            let raw_end_tick = view_state.x_to_tick(pointer.x);
            let snapped_end = view_state.snap_tick(raw_end_tick);
            let candidate_dur = snapped_end.saturating_sub(clip.start_tick);
            let (dur, reps) = compute_loop_extend_preview(*source_phrase_ticks, candidate_dur);
            *preview_duration_ticks = dur;
            *repetitions = reps;
            state.status_capsule = Some(format_loop_capsule(reps, dur));
        }
    }
    true
}

pub fn handle_gain_line_click(
    state: &mut TimelineClipOpsState,
    key: ClipSelectionKey,
    now_ms: u64,
) -> bool {
    if !key.is_audio() {
        return false;
    }
    let is_double_click = state.last_gain_click_ms.is_some_and(|(prev_key, prev_ms)| {
        prev_key == key && now_ms.saturating_sub(prev_ms) <= GAIN_DOUBLE_CLICK_WINDOW_MS
    });
    if is_double_click {
        state.last_gain_click_ms = None;
        state.status_capsule = Some(COPY_STATUS_GAIN_RESET.to_string());
        true
    } else {
        state.last_gain_click_ms = Some((key, now_ms));
        false
    }
}

pub fn cancel_handle_drag(state: &mut TimelineClipOpsState) {
    state.active_handle = None;
}

pub fn commit_reset_clip_gain(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: AudioClipId,
) -> Result<CommitOutcome, HandleCommitError> {
    let snapshot = bus.snapshot();
    let mut clip = snapshot
        .tracks
        .get(&track_id)
        .and_then(|t| t.audio_clips.get(&clip_id))
        .cloned()
        .ok_or(HandleCommitError::ClipNotFound)?;
    clip.gain_db = GainDb::new(0.0).map_err(|_| HandleCommitError::InvalidGain)?;
    let tx_id = TransactionId::new(snapshot.id_allocator.peek_next().saturating_add(1));
    let label =
        NonEmptyString::new(COPY_TX_RESET_GAIN).map_err(|_| HandleCommitError::ClipNotFound)?;
    let outcome = bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label,
            commands: vec![Command::UpdateAudioClip { track_id, clip }],
        },
        registry,
    )?;
    Ok(outcome)
}

pub fn commit_handle_drag(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    state: &mut TimelineClipOpsState,
) -> Result<Option<CommitOutcome>, HandleCommitError> {
    let Some(drag) = state.active_handle.take() else {
        return Ok(None);
    };
    let snapshot = bus.snapshot();
    let tx_id = TransactionId::new(snapshot.id_allocator.peek_next().saturating_add(1));

    match drag {
        ActiveHandleDrag::FadeIn {
            target: ClipSelectionKey::Audio { track_id, clip_id },
            origin_ticks,
            preview_ticks,
            ..
        } => {
            if preview_ticks == origin_ticks {
                return Ok(None);
            }
            let mut clip = snapshot
                .tracks
                .get(&track_id)
                .and_then(|t| t.audio_clips.get(&clip_id))
                .cloned()
                .ok_or(HandleCommitError::ClipNotFound)?;
            clip.fade_in_ticks =
                clamp_fade_in_ticks(preview_ticks, clip.fade_out_ticks, clip.duration.get());
            let label = NonEmptyString::new(COPY_TX_UPDATE_FADE)
                .map_err(|_| HandleCommitError::ClipNotFound)?;
            let outcome = bus.dispatch(
                Transaction {
                    id: tx_id,
                    actor: Actor::Human,
                    label,
                    commands: vec![Command::UpdateAudioClip { track_id, clip }],
                },
                registry,
            )?;
            Ok(Some(outcome))
        }
        ActiveHandleDrag::FadeOut {
            target: ClipSelectionKey::Audio { track_id, clip_id },
            origin_ticks,
            preview_ticks,
            ..
        } => {
            if preview_ticks == origin_ticks {
                return Ok(None);
            }
            let mut clip = snapshot
                .tracks
                .get(&track_id)
                .and_then(|t| t.audio_clips.get(&clip_id))
                .cloned()
                .ok_or(HandleCommitError::ClipNotFound)?;
            clip.fade_out_ticks =
                clamp_fade_out_ticks(preview_ticks, clip.fade_in_ticks, clip.duration.get());
            let label = NonEmptyString::new(COPY_TX_UPDATE_FADE)
                .map_err(|_| HandleCommitError::ClipNotFound)?;
            let outcome = bus.dispatch(
                Transaction {
                    id: tx_id,
                    actor: Actor::Human,
                    label,
                    commands: vec![Command::UpdateAudioClip { track_id, clip }],
                },
                registry,
            )?;
            Ok(Some(outcome))
        }
        ActiveHandleDrag::GainLine {
            target: ClipSelectionKey::Audio { track_id, clip_id },
            origin_gain_db,
            preview_gain_db,
            ..
        } => {
            if (preview_gain_db - origin_gain_db).abs() < 1e-6 {
                return Ok(None);
            }
            let mut clip = snapshot
                .tracks
                .get(&track_id)
                .and_then(|t| t.audio_clips.get(&clip_id))
                .cloned()
                .ok_or(HandleCommitError::ClipNotFound)?;
            clip.gain_db = GainDb::new(quantize_gain_db(preview_gain_db))
                .map_err(|_| HandleCommitError::InvalidGain)?;
            let label = NonEmptyString::new(COPY_TX_UPDATE_GAIN)
                .map_err(|_| HandleCommitError::ClipNotFound)?;
            let outcome = bus.dispatch(
                Transaction {
                    id: tx_id,
                    actor: Actor::Human,
                    label,
                    commands: vec![Command::UpdateAudioClip { track_id, clip }],
                },
                registry,
            )?;
            Ok(Some(outcome))
        }
        ActiveHandleDrag::LoopExtend {
            target,
            origin_duration_ticks,
            source_phrase_ticks,
            preview_duration_ticks,
            ..
        } => {
            if preview_duration_ticks == origin_duration_ticks {
                return Ok(None);
            }
            let new_duration = TickDuration::new(preview_duration_ticks)
                .map_err(|_| HandleCommitError::InvalidDuration)?;
            let label = NonEmptyString::new(COPY_TX_LOOP_EXTEND)
                .map_err(|_| HandleCommitError::ClipNotFound)?;
            let command = match target {
                ClipSelectionKey::Midi { track_id, clip_id } => {
                    let clip = snapshot
                        .tracks
                        .get(&track_id)
                        .and_then(|t| t.clips.get(&clip_id))
                        .ok_or(HandleCommitError::ClipNotFound)?;
                    Command::MoveMidiClip {
                        track_id,
                        clip_id,
                        start: clip.start,
                        duration: new_duration,
                    }
                }
                ClipSelectionKey::Audio { track_id, clip_id } => {
                    let mut clip = snapshot
                        .tracks
                        .get(&track_id)
                        .and_then(|t| t.audio_clips.get(&clip_id))
                        .cloned()
                        .ok_or(HandleCommitError::ClipNotFound)?;
                    clip.duration = new_duration;
                    clip.extra_fields.insert(
                        EXTRA_FIELD_LOOP_ENABLED.to_string(),
                        serde_json::json!(true),
                    );
                    clip.extra_fields.insert(
                        EXTRA_FIELD_LOOP_SOURCE_TICKS.to_string(),
                        serde_json::json!(source_phrase_ticks),
                    );
                    Command::UpdateAudioClip { track_id, clip }
                }
            };
            let outcome = bus.dispatch(
                Transaction {
                    id: tx_id,
                    actor: Actor::Human,
                    label,
                    commands: vec![command],
                },
                registry,
            )?;
            Ok(Some(outcome))
        }
        ActiveHandleDrag::FadeIn { .. }
        | ActiveHandleDrag::FadeOut { .. }
        | ActiveHandleDrag::GainLine { .. } => Ok(None),
    }
}

pub fn fade_accent_color(is_dark: bool, active: bool) -> Draw2dColor {
    match (is_dark, active) {
        (true, true) => Draw2dColor::Rgba([56, 189, 248, 255]),
        (true, false) => Draw2dColor::Rgba([148, 210, 255, 220]),
        (false, true) => Draw2dColor::Rgba([2, 132, 199, 255]),
        (false, false) => Draw2dColor::Rgba([3, 105, 161, 210]),
    }
}

pub fn gain_line_color(is_dark: bool, active: bool) -> Draw2dColor {
    match (is_dark, active) {
        (true, true) => Draw2dColor::Rgba([251, 191, 36, 255]),
        (true, false) => Draw2dColor::Rgba([245, 158, 11, 200]),
        (false, true) => Draw2dColor::Rgba([217, 119, 6, 255]),
        (false, false) => Draw2dColor::Rgba([180, 83, 9, 195]),
    }
}

pub fn loop_notch_color(is_dark: bool, active: bool) -> Draw2dColor {
    match (is_dark, active) {
        (true, true) => Draw2dColor::Rgba([52, 211, 153, 255]),
        (true, false) => Draw2dColor::Rgba([16, 185, 129, 220]),
        (false, true) => Draw2dColor::Rgba([5, 150, 105, 255]),
        (false, false) => Draw2dColor::Rgba([4, 120, 87, 210]),
    }
}

fn resolved_clip_for_draw(
    clip: &ClipBoundsEntry,
    active_handle: Option<&ActiveHandleDrag>,
    view_state: &TimelineViewState,
) -> ClipBoundsEntry {
    let mut resolved = clip.clone();
    if let Some(drag) = active_handle
        && drag.target() == clip.key
    {
        match *drag {
            ActiveHandleDrag::FadeIn { preview_ticks, .. } => {
                resolved.fade_in_ticks = preview_ticks;
            }
            ActiveHandleDrag::FadeOut { preview_ticks, .. } => {
                resolved.fade_out_ticks = preview_ticks;
            }
            ActiveHandleDrag::GainLine {
                preview_gain_db, ..
            } => {
                resolved.gain_db = preview_gain_db;
            }
            ActiveHandleDrag::LoopExtend {
                preview_duration_ticks,
                source_phrase_ticks,
                ..
            } => {
                resolved.duration_ticks = preview_duration_ticks;
                resolved.source_phrase_ticks = source_phrase_ticks;
                resolved.loop_enabled = preview_duration_ticks > source_phrase_ticks;
                let x0 = view_state.tick_to_x(resolved.start_tick);
                let x1 = view_state
                    .tick_to_x(resolved.start_tick.saturating_add(preview_duration_ticks));
                resolved.rect.size.x = (x1 - x0).max(6.0);
            }
        }
    }
    resolved
}

pub fn push_clip_handles_overlay_commands(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TimelineClipOpsState,
    clips: &[ClipBoundsEntry],
    view_state: &TimelineViewState,
    is_dark: bool,
) {
    for raw_clip in clips {
        let clip = resolved_clip_for_draw(raw_clip, state.active_handle.as_ref(), view_state);
        if clip.rect.size.x < 10.0 || clip.rect.size.y < 14.0 {
            continue;
        }
        let geom = compute_clip_handle_geometry(&clip, view_state);
        let is_selected = state.selection.contains(&clip.key);
        let active_kind = state
            .active_handle
            .as_ref()
            .filter(|d| d.target() == clip.key)
            .map(ActiveHandleDrag::kind);
        let hovered_kind = state
            .hovered_handle
            .filter(|(k, _)| *k == clip.key)
            .map(|(_, kind)| kind);

        if clip.key.is_audio() {
            let fade_in_active = active_kind == Some(ClipHandleKind::FadeIn)
                || hovered_kind == Some(ClipHandleKind::FadeIn);
            let fade_out_active = active_kind == Some(ClipHandleKind::FadeOut)
                || hovered_kind == Some(ClipHandleKind::FadeOut);
            let gain_active = active_kind == Some(ClipHandleKind::GainLine)
                || hovered_kind == Some(ClipHandleKind::GainLine);

            if geom.fade_in_width_px > 1.0 {
                push_fade_curve(
                    cmds,
                    clip.rect.origin.x,
                    geom.fade_in_width_px,
                    clip.rect.origin.y,
                    clip.rect.size.y,
                    clip.fade_curve,
                    true,
                    fade_accent_color(is_dark, fade_in_active),
                );
            }
            if geom.fade_out_width_px > 1.0 {
                push_fade_curve(
                    cmds,
                    clip.rect.origin.x + clip.rect.size.x - geom.fade_out_width_px,
                    geom.fade_out_width_px,
                    clip.rect.origin.y,
                    clip.rect.size.y,
                    clip.fade_curve,
                    false,
                    fade_accent_color(is_dark, fade_out_active),
                );
            }

            if is_selected || fade_in_active || fade_out_active {
                push_knob(
                    cmds,
                    geom.fade_in_center,
                    FADE_HANDLE_RADIUS_PX,
                    fade_accent_color(is_dark, fade_in_active),
                    is_dark,
                );
                push_knob(
                    cmds,
                    geom.fade_out_center,
                    FADE_HANDLE_RADIUS_PX,
                    fade_accent_color(is_dark, fade_out_active),
                    is_dark,
                );
            }

            let gain_col = gain_line_color(is_dark, gain_active);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(geom.gain_line_x0, geom.gain_line_y),
                end: Vec2::new(geom.gain_line_x1, geom.gain_line_y),
                color: gain_col,
                width: if gain_active { 2.2 } else { 1.4 },
                opacity: if is_selected || gain_active {
                    1.0
                } else {
                    0.72
                },
            });
            if is_selected || gain_active {
                let mid_x = (geom.gain_line_x0 + geom.gain_line_x1) * 0.5;
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(mid_x - 8.0, geom.gain_line_y - 3.0, 16.0, 6.0),
                    radii: [3.0; 4],
                    fill: gain_col,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }

        let loop_active = active_kind == Some(ClipHandleKind::LoopExtend)
            || hovered_kind == Some(ClipHandleKind::LoopExtend);
        let loop_col = loop_notch_color(is_dark, loop_active);

        if clip.loop_enabled && clip.source_phrase_ticks > 0 {
            let mut offset = clip.source_phrase_ticks;
            while offset < clip.duration_ticks {
                let notch_x = view_state.tick_to_x(clip.start_tick.saturating_add(offset));
                if notch_x > clip.rect.origin.x + 2.0
                    && notch_x < clip.rect.origin.x + clip.rect.size.x - 2.0
                {
                    push_loop_notch(cmds, notch_x, clip.rect, loop_col);
                }
                offset = offset.saturating_add(clip.source_phrase_ticks);
            }
        }

        if is_selected || loop_active {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: geom.loop_extend_rect,
                radii: [3.0; 4],
                fill: loop_col,
                stroke: if is_dark {
                    Draw2dColor::Rgba([15, 23, 42, 255])
                } else {
                    Draw2dColor::Rgba([255, 255, 255, 255])
                },
                stroke_width: 1.2,
                opacity: 0.95,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_fade_curve(
    cmds: &mut Vec<Draw2dCommand>,
    x_start: f32,
    width_px: f32,
    top_y: f32,
    height_px: f32,
    curve: AudioFadeCurve,
    is_fade_in: bool,
    stroke: Draw2dColor,
) {
    let mut prev = Vec2::ZERO;
    for i in 0..=FADE_CURVE_SEGMENTS {
        let frac = i as f32 / FADE_CURVE_SEGMENTS as f32;
        let x = x_start + frac * width_px;
        let t = if is_fade_in { frac } else { 1.0 - frac };
        let env = evaluate_fade_envelope(curve, t);
        let y = top_y + (1.0 - env) * height_px;
        let cur = Vec2::new(x, y);
        if i > 0 {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: cur,
                color: stroke,
                width: 1.8,
                opacity: 1.0,
            });
        }
        prev = cur;
    }
}

fn push_knob(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    fill: Draw2dColor,
    is_dark: bool,
) {
    let border = if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 255])
    } else {
        Draw2dColor::Rgba([255, 255, 255, 255])
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            center.x - radius,
            center.y - radius,
            radius * 2.0,
            radius * 2.0,
        ),
        radii: [radius; 4],
        fill,
        stroke: border,
        stroke_width: 1.3,
        opacity: 1.0,
    });
}

fn push_loop_notch(
    cmds: &mut Vec<Draw2dCommand>,
    notch_x: f32,
    clip_rect: Rect,
    color: Draw2dColor,
) {
    let top_y = clip_rect.origin.y;
    let bottom_y = clip_rect.origin.y + clip_rect.size.y;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(notch_x, top_y + 5.0),
        end: Vec2::new(notch_x, bottom_y - 5.0),
        color,
        width: 1.2,
        opacity: 0.72,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(notch_x - 4.0, top_y),
        end: Vec2::new(notch_x, top_y + 5.0),
        color,
        width: 1.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(notch_x + 4.0, top_y),
        end: Vec2::new(notch_x, top_y + 5.0),
        color,
        width: 1.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(notch_x - 4.0, bottom_y),
        end: Vec2::new(notch_x, bottom_y - 5.0),
        color,
        width: 1.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(notch_x + 4.0, bottom_y),
        end: Vec2::new(notch_x, bottom_y - 5.0),
        color,
        width: 1.6,
        opacity: 1.0,
    });
}
