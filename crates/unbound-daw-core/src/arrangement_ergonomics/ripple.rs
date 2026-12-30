use std::collections::BTreeSet;

use crate::arranger_track::{load_arranger_track, store_arranger_track};
use crate::automation::AutomationTarget;
use crate::autosave::fnv1a_64;
use crate::id::{AudioClipId, ClipId, TrackId};
use crate::model::Project;
use crate::timebase::Tick;

use super::types::{
    ArrangementErgonomicsError, ArrangementHistory, ArrangementProjectSnapshot,
    ArrangementUndoRecord, RippleEditConfig, RippleEditMode, RippleImpactPreview, RippleOperation,
};

pub fn snapshot_project(
    project: &Project,
) -> Result<ArrangementProjectSnapshot, ArrangementErgonomicsError> {
    let bytes = serde_json::to_vec(project)
        .map_err(|err| ArrangementErgonomicsError::Serialization(err.to_string()))?;
    let content_hash = fnv1a_64(&bytes);
    Ok(ArrangementProjectSnapshot {
        project_json: bytes,
        content_hash,
    })
}

pub fn restore_project_snapshot(
    project: &mut Project,
    snapshot: &ArrangementProjectSnapshot,
) -> Result<(), ArrangementErgonomicsError> {
    let restored: Project = serde_json::from_slice(&snapshot.project_json)
        .map_err(|err| ArrangementErgonomicsError::Serialization(err.to_string()))?;
    *project = restored;
    Ok(())
}

pub fn undo_arrangement(
    project: &mut Project,
    history: &mut ArrangementHistory,
) -> Result<bool, ArrangementErgonomicsError> {
    let Some(record) = history.pop_undo() else {
        return Ok(false);
    };
    restore_project_snapshot(project, &record.before)?;
    history.push_redo(record);
    Ok(true)
}

pub fn redo_arrangement(
    project: &mut Project,
    history: &mut ArrangementHistory,
) -> Result<bool, ArrangementErgonomicsError> {
    let Some(record) = history.pop_redo() else {
        return Ok(false);
    };
    restore_project_snapshot(project, &record.after)?;
    history.push_undo_preserving_redo(record);
    Ok(true)
}

fn checked_shift_tick(tick: u64, delta: i64) -> Result<Tick, ArrangementErgonomicsError> {
    let shifted = i128::from(tick) + i128::from(delta);
    if shifted < 0 {
        return Err(ArrangementErgonomicsError::NegativeTickUnderflow {
            entity_tick: tick,
            delta_ticks: delta,
        });
    }
    let as_u64 = u64::try_from(shifted).map_err(|_| ArrangementErgonomicsError::TickOverflow)?;
    Ok(Tick::new(as_u64))
}

fn lane_track_id(target: &AutomationTarget) -> Option<TrackId> {
    match target {
        AutomationTarget::TrackGainDb { track_id }
        | AutomationTarget::TrackPan { track_id }
        | AutomationTarget::TrackSendGainDb { track_id, .. }
        | AutomationTarget::TrackNodeParam { track_id, .. } => Some(*track_id),
        AutomationTarget::BusGainDb { .. }
        | AutomationTarget::BusPan { .. }
        | AutomationTarget::BusNodeParam { .. }
        | AutomationTarget::MasterNodeParam { .. } => None,
    }
}

struct ResolvedRipplePlan {
    target_track: TrackId,
    anchor_tick: Tick,
    delta_ticks: i64,
    excluded_midi_clip: Option<ClipId>,
    excluded_audio_clip: Option<AudioClipId>,
    delete_window: Option<(u64, u64)>,
}

fn resolve_operation_plan(
    project: &Project,
    op: &RippleOperation,
) -> Result<ResolvedRipplePlan, ArrangementErgonomicsError> {
    match *op {
        RippleOperation::DeleteRange {
            track_id,
            start_tick,
            duration_ticks,
        } => {
            if !project.tracks.contains_key(&track_id) {
                return Err(ArrangementErgonomicsError::TrackNotFound(track_id));
            }
            let end_tick = start_tick
                .get()
                .checked_add(duration_ticks.get())
                .ok_or(ArrangementErgonomicsError::TickOverflow)?;
            let delta = -i64::try_from(duration_ticks.get())
                .map_err(|_| ArrangementErgonomicsError::TickOverflow)?;
            Ok(ResolvedRipplePlan {
                target_track: track_id,
                anchor_tick: Tick::new(end_tick),
                delta_ticks: delta,
                excluded_midi_clip: None,
                excluded_audio_clip: None,
                delete_window: Some((start_tick.get(), end_tick)),
            })
        }
        RippleOperation::InsertGap {
            track_id,
            at_tick,
            duration_ticks,
        } => {
            if !project.tracks.contains_key(&track_id) {
                return Err(ArrangementErgonomicsError::TrackNotFound(track_id));
            }
            let delta = i64::try_from(duration_ticks.get())
                .map_err(|_| ArrangementErgonomicsError::TickOverflow)?;
            Ok(ResolvedRipplePlan {
                target_track: track_id,
                anchor_tick: at_tick,
                delta_ticks: delta,
                excluded_midi_clip: None,
                excluded_audio_clip: None,
                delete_window: None,
            })
        }
        RippleOperation::ShiftClip {
            track_id,
            clip_id,
            delta_ticks,
        } => {
            let track = project
                .tracks
                .get(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            let clip_end = clip
                .start
                .get()
                .checked_add(clip.duration.get())
                .ok_or(ArrangementErgonomicsError::TickOverflow)?;
            Ok(ResolvedRipplePlan {
                target_track: track_id,
                anchor_tick: Tick::new(clip_end),
                delta_ticks,
                excluded_midi_clip: Some(clip_id),
                excluded_audio_clip: None,
                delete_window: None,
            })
        }
        RippleOperation::ShiftAudioClip {
            track_id,
            clip_id,
            delta_ticks,
        } => {
            let track = project
                .tracks
                .get(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .audio_clips
                .get(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            let clip_end = clip
                .start
                .get()
                .checked_add(clip.duration.get())
                .ok_or(ArrangementErgonomicsError::TickOverflow)?;
            Ok(ResolvedRipplePlan {
                target_track: track_id,
                anchor_tick: Tick::new(clip_end),
                delta_ticks,
                excluded_midi_clip: None,
                excluded_audio_clip: Some(clip_id),
                delete_window: None,
            })
        }
        RippleOperation::ResizeClipDuration {
            track_id,
            clip_id,
            new_duration,
        } => {
            let track = project
                .tracks
                .get(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            let old_end = clip
                .start
                .get()
                .checked_add(clip.duration.get())
                .ok_or(ArrangementErgonomicsError::TickOverflow)?;
            let delta = i64::try_from(new_duration.get())
                .map_err(|_| ArrangementErgonomicsError::TickOverflow)?
                - i64::try_from(clip.duration.get())
                    .map_err(|_| ArrangementErgonomicsError::TickOverflow)?;
            Ok(ResolvedRipplePlan {
                target_track: track_id,
                anchor_tick: Tick::new(old_end),
                delta_ticks: delta,
                excluded_midi_clip: Some(clip_id),
                excluded_audio_clip: None,
                delete_window: None,
            })
        }
        RippleOperation::ResizeAudioClipDuration {
            track_id,
            clip_id,
            new_duration,
        } => {
            let track = project
                .tracks
                .get(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .audio_clips
                .get(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            let old_end = clip
                .start
                .get()
                .checked_add(clip.duration.get())
                .ok_or(ArrangementErgonomicsError::TickOverflow)?;
            let delta = i64::try_from(new_duration.get())
                .map_err(|_| ArrangementErgonomicsError::TickOverflow)?
                - i64::try_from(clip.duration.get())
                    .map_err(|_| ArrangementErgonomicsError::TickOverflow)?;
            Ok(ResolvedRipplePlan {
                target_track: track_id,
                anchor_tick: Tick::new(old_end),
                delta_ticks: delta,
                excluded_midi_clip: None,
                excluded_audio_clip: Some(clip_id),
                delete_window: None,
            })
        }
    }
}

fn collect_ripple_tracks(
    project: &Project,
    config: &RippleEditConfig,
    target_track: TrackId,
) -> (BTreeSet<TrackId>, Vec<TrackId>) {
    let mut affected = BTreeSet::new();
    let mut skipped_locked = Vec::new();
    match config.mode {
        RippleEditMode::Off => {}
        RippleEditMode::SingleTrack => {
            if !config.locked_tracks.contains(&target_track) {
                affected.insert(target_track);
            } else {
                skipped_locked.push(target_track);
            }
        }
        RippleEditMode::AllTracks => {
            for &track_id in project.tracks.keys() {
                if config.locked_tracks.contains(&track_id) {
                    skipped_locked.push(track_id);
                } else {
                    affected.insert(track_id);
                }
            }
        }
    }
    (affected, skipped_locked)
}

pub fn preview_ripple_operation(
    project: &Project,
    config: &RippleEditConfig,
    op: &RippleOperation,
) -> Result<RippleImpactPreview, ArrangementErgonomicsError> {
    let plan = resolve_operation_plan(project, op)?;
    if config.locked_tracks.contains(&plan.target_track) {
        return Err(ArrangementErgonomicsError::TrackLocked(plan.target_track));
    }

    let (affected_tracks, skipped_locked_tracks) =
        collect_ripple_tracks(project, config, plan.target_track);
    let mut would_underflow = false;
    let mut affected_midi_clips = 0usize;
    let mut affected_audio_clips = 0usize;
    let mut affected_automation_points = 0usize;
    let mut affected_tempo_points = 0usize;
    let mut affected_arranger_sections = 0usize;

    match *op {
        RippleOperation::ShiftClip {
            track_id,
            clip_id,
            delta_ticks,
        } => {
            if let Some(clip) = project
                .tracks
                .get(&track_id)
                .and_then(|t| t.clips.get(&clip_id))
                && checked_shift_tick(clip.start.get(), delta_ticks).is_err()
            {
                would_underflow = true;
            }
        }
        RippleOperation::ShiftAudioClip {
            track_id,
            clip_id,
            delta_ticks,
        } => {
            if let Some(clip) = project
                .tracks
                .get(&track_id)
                .and_then(|t| t.audio_clips.get(&clip_id))
                && checked_shift_tick(clip.start.get(), delta_ticks).is_err()
            {
                would_underflow = true;
            }
        }
        _ => {}
    }

    let ripple_active = config.mode != RippleEditMode::Off && plan.delta_ticks != 0;
    if ripple_active {
        for &track_id in &affected_tracks {
            let Some(track) = project.tracks.get(&track_id) else {
                continue;
            };
            for clip in track.clips.values() {
                if Some(clip.id) == plan.excluded_midi_clip {
                    continue;
                }
                if clip.start.get() >= plan.anchor_tick.get() {
                    affected_midi_clips += 1;
                    if checked_shift_tick(clip.start.get(), plan.delta_ticks).is_err() {
                        would_underflow = true;
                    }
                }
            }
            for clip in track.audio_clips.values() {
                if Some(clip.id) == plan.excluded_audio_clip {
                    continue;
                }
                if clip.start.get() >= plan.anchor_tick.get() {
                    affected_audio_clips += 1;
                    if checked_shift_tick(clip.start.get(), plan.delta_ticks).is_err() {
                        would_underflow = true;
                    }
                }
            }
        }

        if config.sync_automation {
            for lane in project.automation_lanes.values() {
                let lane_affected = match lane_track_id(&lane.target) {
                    Some(tid) => affected_tracks.contains(&tid),
                    None => config.mode == RippleEditMode::AllTracks,
                };
                if !lane_affected {
                    continue;
                }
                for point in lane.points.values() {
                    if point.tick.get() >= plan.anchor_tick.get() {
                        affected_automation_points += 1;
                        if checked_shift_tick(point.tick.get(), plan.delta_ticks).is_err() {
                            would_underflow = true;
                        }
                    }
                }
            }
        }

        if config.mode == RippleEditMode::AllTracks && config.sync_tempo_map {
            let tempo_map = project.effective_tempo_map();
            for pt in &tempo_map.tempo_points {
                if pt.tick.get() > 0 && pt.tick.get() >= plan.anchor_tick.get() {
                    affected_tempo_points += 1;
                    if checked_shift_tick(pt.tick.get(), plan.delta_ticks).is_err() {
                        would_underflow = true;
                    }
                }
            }
            for pt in &tempo_map.time_signature_points {
                if pt.tick.get() > 0 && pt.tick.get() >= plan.anchor_tick.get() {
                    affected_tempo_points += 1;
                    if checked_shift_tick(pt.tick.get(), plan.delta_ticks).is_err() {
                        would_underflow = true;
                    }
                }
            }
        }

        if config.mode == RippleEditMode::AllTracks
            && config.sync_arranger_sections
            && let Ok(doc) = load_arranger_track(project)
        {
            for section in &doc.sections {
                if section.start_tick.get() >= plan.anchor_tick.get() {
                    affected_arranger_sections += 1;
                    if checked_shift_tick(section.start_tick.get(), plan.delta_ticks).is_err() {
                        would_underflow = true;
                    }
                }
            }
        }
    }

    Ok(RippleImpactPreview {
        mode: config.mode,
        anchor_tick: plan.anchor_tick,
        delta_ticks: plan.delta_ticks,
        affected_track_ids: affected_tracks.into_iter().collect(),
        skipped_locked_tracks,
        affected_midi_clips,
        affected_audio_clips,
        affected_automation_points,
        affected_tempo_points,
        affected_arranger_sections,
        would_underflow,
    })
}

pub fn apply_ripple_operation(
    project: &mut Project,
    config: &RippleEditConfig,
    op: &RippleOperation,
    history: Option<&mut ArrangementHistory>,
) -> Result<RippleImpactPreview, ArrangementErgonomicsError> {
    let preview = preview_ripple_operation(project, config, op)?;
    if preview.would_underflow {
        return Err(ArrangementErgonomicsError::NegativeTickUnderflow {
            entity_tick: preview.anchor_tick.get(),
            delta_ticks: preview.delta_ticks,
        });
    }

    let before = snapshot_project(project)?;
    let plan = resolve_operation_plan(project, op)?;
    let (affected_tracks, _) = collect_ripple_tracks(project, config, plan.target_track);

    let mut working = project.clone();

    match *op {
        RippleOperation::DeleteRange {
            track_id,
            start_tick,
            duration_ticks,
        } => {
            let del_start = start_tick.get();
            let del_end = del_start
                .checked_add(duration_ticks.get())
                .ok_or(ArrangementErgonomicsError::TickOverflow)?;
            let tracks_to_delete_in: Vec<TrackId> = match config.mode {
                RippleEditMode::Off | RippleEditMode::SingleTrack => vec![track_id],
                RippleEditMode::AllTracks => affected_tracks.iter().copied().collect(),
            };
            for tid in tracks_to_delete_in {
                if let Some(track) = working.tracks.get_mut(&tid) {
                    track.clips.retain(|_, clip| {
                        let c_end = clip.start.get().saturating_add(clip.duration.get());
                        c_end <= del_start || clip.start.get() >= del_end
                    });
                    track.audio_clips.retain(|_, clip| {
                        let c_end = clip.start.get().saturating_add(clip.duration.get());
                        c_end <= del_start || clip.start.get() >= del_end
                    });
                }
            }
            if config.sync_automation {
                for lane in working.automation_lanes.values_mut() {
                    let in_scope = match lane_track_id(&lane.target) {
                        Some(tid) => {
                            if config.mode == RippleEditMode::AllTracks {
                                affected_tracks.contains(&tid)
                            } else {
                                tid == track_id
                            }
                        }
                        None => config.mode == RippleEditMode::AllTracks,
                    };
                    if in_scope {
                        lane.points
                            .retain(|_, pt| pt.tick.get() < del_start || pt.tick.get() >= del_end);
                    }
                }
            }
        }
        RippleOperation::InsertGap { .. } => {}
        RippleOperation::ShiftClip {
            track_id,
            clip_id,
            delta_ticks,
        } => {
            let track = working
                .tracks
                .get_mut(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get_mut(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            clip.start = checked_shift_tick(clip.start.get(), delta_ticks)?;
        }
        RippleOperation::ShiftAudioClip {
            track_id,
            clip_id,
            delta_ticks,
        } => {
            let track = working
                .tracks
                .get_mut(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .audio_clips
                .get_mut(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            clip.start = checked_shift_tick(clip.start.get(), delta_ticks)?;
        }
        RippleOperation::ResizeClipDuration {
            track_id,
            clip_id,
            new_duration,
        } => {
            let track = working
                .tracks
                .get_mut(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get_mut(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            clip.duration = new_duration;
            clip.notes.retain(|_, note| {
                note.start_offset.get().saturating_add(note.duration.get()) <= new_duration.get()
            });
        }
        RippleOperation::ResizeAudioClipDuration {
            track_id,
            clip_id,
            new_duration,
        } => {
            let track = working
                .tracks
                .get_mut(&track_id)
                .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
            let clip = track
                .audio_clips
                .get_mut(&clip_id)
                .ok_or(ArrangementErgonomicsError::ClipNotFound(clip_id.get()))?;
            clip.duration = new_duration;
            let max_fade = new_duration.get() / 2;
            if clip.fade_in_ticks.saturating_add(clip.fade_out_ticks) > new_duration.get() {
                clip.fade_in_ticks = clip.fade_in_ticks.min(max_fade);
                clip.fade_out_ticks = clip.fade_out_ticks.min(max_fade);
            }
        }
    }

    if config.mode != RippleEditMode::Off && plan.delta_ticks != 0 {
        for &tid in &affected_tracks {
            if let Some(track) = working.tracks.get_mut(&tid) {
                for clip in track.clips.values_mut() {
                    if Some(clip.id) == plan.excluded_midi_clip {
                        continue;
                    }
                    if clip.start.get() >= plan.anchor_tick.get() {
                        clip.start = checked_shift_tick(clip.start.get(), plan.delta_ticks)?;
                    }
                }
                for clip in track.audio_clips.values_mut() {
                    if Some(clip.id) == plan.excluded_audio_clip {
                        continue;
                    }
                    if clip.start.get() >= plan.anchor_tick.get() {
                        clip.start = checked_shift_tick(clip.start.get(), plan.delta_ticks)?;
                    }
                }
            }
        }

        if config.sync_automation {
            for lane in working.automation_lanes.values_mut() {
                let lane_affected = match lane_track_id(&lane.target) {
                    Some(tid) => affected_tracks.contains(&tid),
                    None => config.mode == RippleEditMode::AllTracks,
                };
                if !lane_affected {
                    continue;
                }
                for point in lane.points.values_mut() {
                    if point.tick.get() >= plan.anchor_tick.get() {
                        point.tick = checked_shift_tick(point.tick.get(), plan.delta_ticks)?;
                    }
                }
            }
        }

        if config.mode == RippleEditMode::AllTracks
            && config.sync_tempo_map
            && let Some(tempo_map) = working.tempo_map.as_mut()
        {
            if let Some((del_start, del_end)) = plan.delete_window {
                tempo_map.tempo_points.retain(|pt| {
                    pt.tick.get() == 0 || pt.tick.get() < del_start || pt.tick.get() >= del_end
                });
                tempo_map.time_signature_points.retain(|pt| {
                    pt.tick.get() == 0 || pt.tick.get() < del_start || pt.tick.get() >= del_end
                });
            }
            for pt in &mut tempo_map.tempo_points {
                if pt.tick.get() > 0 && pt.tick.get() >= plan.anchor_tick.get() {
                    pt.tick = checked_shift_tick(pt.tick.get(), plan.delta_ticks)?;
                }
            }
            for pt in &mut tempo_map.time_signature_points {
                if pt.tick.get() > 0 && pt.tick.get() >= plan.anchor_tick.get() {
                    pt.tick = checked_shift_tick(pt.tick.get(), plan.delta_ticks)?;
                }
            }
            tempo_map.tempo_points.sort_by_key(|pt| pt.tick);
            tempo_map.tempo_points.dedup_by_key(|pt| pt.tick);
            tempo_map.time_signature_points.sort_by_key(|pt| pt.tick);
            tempo_map.time_signature_points.dedup_by_key(|pt| pt.tick);
        }

        if config.mode == RippleEditMode::AllTracks
            && config.sync_arranger_sections
            && let Ok(mut doc) = load_arranger_track(&working)
        {
            if let Some((del_start, del_end)) = plan.delete_window {
                let mut updated_sections = Vec::with_capacity(doc.sections.len());
                for mut sec in doc.sections {
                    let s_start = sec.start_tick.get();
                    let s_end = s_start.saturating_add(sec.duration_ticks.get());
                    if s_start >= del_start && s_end <= del_end {
                        continue;
                    }
                    if s_start < del_end && s_end > del_start {
                        let ov_start = s_start.max(del_start);
                        let ov_end = s_end.min(del_end);
                        let remaining = sec.duration_ticks.get().saturating_sub(ov_end - ov_start);
                        if remaining == 0 {
                            continue;
                        }
                        if s_start >= del_start {
                            sec.start_tick = Tick::new(del_start);
                        }
                        sec.duration_ticks = crate::timebase::TickDuration::new(remaining)?;
                    } else if s_start >= del_end {
                        sec.start_tick = checked_shift_tick(s_start, plan.delta_ticks)?;
                    }
                    updated_sections.push(sec);
                }
                doc.sections = updated_sections;
            } else {
                for section in &mut doc.sections {
                    if section.start_tick.get() >= plan.anchor_tick.get() {
                        section.start_tick =
                            checked_shift_tick(section.start_tick.get(), plan.delta_ticks)?;
                    }
                }
            }
            store_arranger_track(&mut working, &doc)?;
        }
    }

    let after = snapshot_project(&working)?;
    *project = working;

    if let Some(hist) = history {
        hist.push_record(ArrangementUndoRecord {
            label: "波纹编辑".to_string(),
            before,
            after,
        });
    }

    Ok(preview)
}
