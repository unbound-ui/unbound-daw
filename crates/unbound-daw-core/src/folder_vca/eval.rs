use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{AutomationCurve, AutomationLane, AutomationTarget};
use crate::id::TrackId;
use crate::model::{MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB, Project};
use crate::timebase::Tick;

use super::types::{
    EffectiveTrackVcaState, FolderMember, FolderSummaryClipKind, FolderSummaryOverview,
    FolderSummarySegment, FolderVcaError, ProjectFolderVcaState, TrackFolderId, VcaAutomationLane,
    VcaGroupId,
};

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_TRACK_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        MIN_TRACK_GAIN_DB
    } else {
        (20.0 * linear.log10()).clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB)
    }
}

pub fn collect_folder_descendant_tracks(
    state: &ProjectFolderVcaState,
    folder_id: TrackFolderId,
) -> Result<Vec<TrackId>, FolderVcaError> {
    if !state.folders.contains_key(&folder_id) {
        return Err(FolderVcaError::FolderNotFound(folder_id));
    }
    let mut visited_folders: BTreeSet<TrackFolderId> = BTreeSet::new();
    let mut seen_tracks: BTreeSet<TrackId> = BTreeSet::new();
    let mut ordered_tracks: Vec<TrackId> = Vec::new();
    collect_descendants_recursive(
        state,
        folder_id,
        &mut visited_folders,
        &mut seen_tracks,
        &mut ordered_tracks,
    )?;
    Ok(ordered_tracks)
}

fn collect_descendants_recursive(
    state: &ProjectFolderVcaState,
    folder_id: TrackFolderId,
    visited_folders: &mut BTreeSet<TrackFolderId>,
    seen_tracks: &mut BTreeSet<TrackId>,
    ordered_tracks: &mut Vec<TrackId>,
) -> Result<(), FolderVcaError> {
    if !visited_folders.insert(folder_id) {
        return Err(FolderVcaError::FolderCycleDetected {
            cycle_path: vec![folder_id, folder_id],
        });
    }
    let folder = state
        .folders
        .get(&folder_id)
        .ok_or(FolderVcaError::FolderNotFound(folder_id))?;
    for &member in &folder.members {
        match member {
            FolderMember::Track(track_id) => {
                if seen_tracks.insert(track_id) {
                    ordered_tracks.push(track_id);
                }
            }
            FolderMember::Folder(child_id) => {
                collect_descendants_recursive(
                    state,
                    child_id,
                    visited_folders,
                    seen_tracks,
                    ordered_tracks,
                )?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct RawClipSpan {
    start_tick: u64,
    end_tick: u64,
    track_id: TrackId,
    color_index: u8,
    is_audio: bool,
}

pub fn compute_folder_summary_overview(
    project: &Project,
    state: &ProjectFolderVcaState,
    folder_id: TrackFolderId,
) -> Result<FolderSummaryOverview, FolderVcaError> {
    let descendant_track_ids = collect_folder_descendant_tracks(state, folder_id)?;
    let mut spans: Vec<RawClipSpan> = Vec::new();

    for &track_id in &descendant_track_ids {
        let track = project
            .tracks
            .get(&track_id)
            .ok_or(FolderVcaError::TrackNotFound(track_id))?;
        for clip in track.clips.values() {
            let start_tick = clip.start.get();
            let end_tick = start_tick.saturating_add(clip.duration.get());
            if end_tick > start_tick {
                spans.push(RawClipSpan {
                    start_tick,
                    end_tick,
                    track_id,
                    color_index: track.color_index,
                    is_audio: false,
                });
            }
        }
        for audio_clip in track.audio_clips.values() {
            let start_tick = audio_clip.start.get();
            let end_tick = start_tick.saturating_add(audio_clip.duration.get());
            if end_tick > start_tick {
                spans.push(RawClipSpan {
                    start_tick,
                    end_tick,
                    track_id,
                    color_index: track.color_index,
                    is_audio: true,
                });
            }
        }
    }

    spans.sort_by_key(|s| (s.start_tick, s.end_tick, s.track_id.get()));
    let total_clip_count = spans.len();

    let mut segments: Vec<FolderSummarySegment> = Vec::new();
    for span in spans {
        if let Some(last) = segments.last_mut()
            && span.start_tick <= last.end_tick.get()
        {
            if span.end_tick > last.end_tick.get() {
                last.end_tick = Tick::new(span.end_tick);
            }
            if !last.color_indices.contains(&span.color_index) {
                last.color_indices.push(span.color_index);
                last.color_indices.sort_unstable();
            }
            if !last.track_ids.contains(&span.track_id) {
                last.track_ids.push(span.track_id);
                last.track_ids.sort_unstable();
            }
            last.clip_count += 1;
            last.kind = match (last.kind, span.is_audio) {
                (FolderSummaryClipKind::Midi, false) => FolderSummaryClipKind::Midi,
                (FolderSummaryClipKind::Audio, true) => FolderSummaryClipKind::Audio,
                _ => FolderSummaryClipKind::Mixed,
            };
        } else {
            segments.push(FolderSummarySegment {
                start_tick: Tick::new(span.start_tick),
                end_tick: Tick::new(span.end_tick),
                color_indices: vec![span.color_index],
                track_ids: vec![span.track_id],
                clip_count: 1,
                kind: if span.is_audio {
                    FolderSummaryClipKind::Audio
                } else {
                    FolderSummaryClipKind::Midi
                },
            });
        }
    }

    Ok(FolderSummaryOverview {
        folder_id,
        descendant_track_ids,
        total_clip_count,
        segments,
    })
}

pub fn evaluate_curve_value(start: f64, end: f64, t: f64, curve: AutomationCurve) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    match curve {
        AutomationCurve::Step => start,
        AutomationCurve::Linear => start + (end - start) * clamped_t,
        AutomationCurve::Exponential { tension } => {
            let k = tension.get().clamp(-1.0, 1.0);
            let shaped = if k.abs() < 1e-9 {
                clamped_t
            } else {
                let exponent = 2.0_f64.powf(k * 3.0);
                clamped_t.powf(exponent)
            };
            start + (end - start) * shaped
        }
    }
}

pub fn evaluate_vca_automation_lane(lane: &VcaAutomationLane, fallback_db: f64, tick: Tick) -> f64 {
    if !lane.enabled || lane.points.is_empty() {
        return fallback_db;
    }
    let query = tick.get();
    if query <= lane.points[0].tick.get() {
        return lane.points[0].gain_db.get();
    }
    let last_idx = lane.points.len() - 1;
    if query >= lane.points[last_idx].tick.get() {
        return lane.points[last_idx].gain_db.get();
    }
    let right_idx = lane
        .points
        .partition_point(|pt| pt.tick.get() <= query)
        .min(last_idx);
    let left_idx = right_idx.saturating_sub(1);
    let left = &lane.points[left_idx];
    let right = &lane.points[right_idx];
    if left.tick.get() == right.tick.get() {
        return right.gain_db.get();
    }
    let span = (right.tick.get() - left.tick.get()) as f64;
    let t = (query - left.tick.get()) as f64 / span;
    evaluate_curve_value(left.gain_db.get(), right.gain_db.get(), t, left.curve)
}

pub fn evaluate_core_automation_lane(lane: &AutomationLane, tick: Tick) -> Option<f64> {
    if !lane.enabled || lane.points.is_empty() {
        return None;
    }
    let mut ordered: Vec<(u64, f64, AutomationCurve)> = lane
        .points
        .values()
        .map(|pt| (pt.tick.get(), pt.value.get(), pt.curve))
        .collect();
    ordered.sort_by_key(|item| item.0);
    let query = tick.get();
    if query <= ordered[0].0 {
        return Some(ordered[0].1);
    }
    let last_idx = ordered.len() - 1;
    if query >= ordered[last_idx].0 {
        return Some(ordered[last_idx].1);
    }
    let right_idx = ordered
        .partition_point(|item| item.0 <= query)
        .min(last_idx);
    let left_idx = right_idx.saturating_sub(1);
    let left = ordered[left_idx];
    let right = ordered[right_idx];
    if left.0 == right.0 {
        return Some(right.1);
    }
    let t = (query - left.0) as f64 / (right.0 - left.0) as f64;
    Some(evaluate_curve_value(left.1, right.1, t, left.2))
}

pub fn evaluate_track_base_gain_db(
    project: &Project,
    track_id: TrackId,
    tick: Tick,
) -> Result<f64, FolderVcaError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(FolderVcaError::TrackNotFound(track_id))?;
    let target = AutomationTarget::TrackGainDb { track_id };
    for lane in project.automation_lanes.values() {
        if lane.target == target
            && let Some(val) = evaluate_core_automation_lane(lane, tick)
        {
            return Ok(val.clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB));
        }
    }
    Ok(track.gain_db.get())
}

pub fn evaluate_vca_group_gain_db(
    state: &ProjectFolderVcaState,
    vca_id: VcaGroupId,
    tick: Tick,
) -> Result<f64, FolderVcaError> {
    let vca = state
        .vca_groups
        .get(&vca_id)
        .ok_or(FolderVcaError::VcaGroupNotFound(vca_id))?;
    let db = match &vca.automation_lane {
        Some(lane) => evaluate_vca_automation_lane(lane, vca.master_gain_db.get(), tick),
        None => vca.master_gain_db.get(),
    };
    Ok(db.clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
}

pub fn evaluate_effective_track_vca(
    project: &Project,
    state: &ProjectFolderVcaState,
    track_id: TrackId,
    tick: Tick,
) -> Result<EffectiveTrackVcaState, FolderVcaError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(FolderVcaError::TrackNotFound(track_id))?;
    let track_base_gain_db = evaluate_track_base_gain_db(project, track_id, tick)?;

    let any_solo_in_project =
        project.tracks.values().any(|t| t.solo) || state.vca_groups.values().any(|v| v.soloed);

    let mut vca_offset_db = 0.0_f64;
    let mut muted_by_vca = false;
    let mut soloed_by_vca = false;
    let mut contributing_vca_ids = Vec::new();

    for (&vca_id, vca) in &state.vca_groups {
        if vca.member_track_ids.contains(&track_id) {
            contributing_vca_ids.push(vca_id);
            let group_db = match &vca.automation_lane {
                Some(lane) => evaluate_vca_automation_lane(lane, vca.master_gain_db.get(), tick),
                None => vca.master_gain_db.get(),
            };
            vca_offset_db += group_db;
            if vca.muted {
                muted_by_vca = true;
            }
            if vca.soloed {
                soloed_by_vca = true;
            }
        }
    }

    let effective_gain_db =
        (track_base_gain_db + vca_offset_db).clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
    let muted_by_self = track.mute;
    let soloed_by_self = track.solo;
    let audible = !muted_by_self
        && !muted_by_vca
        && (!any_solo_in_project || soloed_by_self || soloed_by_vca);
    let effective_linear_gain = if audible {
        db_to_linear(effective_gain_db)
    } else {
        0.0
    };

    Ok(EffectiveTrackVcaState {
        track_id,
        tick,
        track_base_gain_db,
        vca_offset_db,
        effective_gain_db,
        effective_linear_gain,
        muted_by_self,
        muted_by_vca,
        soloed_by_self,
        soloed_by_vca,
        audible,
        contributing_vca_ids,
    })
}

pub fn evaluate_all_tracks_vca_at_tick(
    project: &Project,
    state: &ProjectFolderVcaState,
    tick: Tick,
) -> Result<BTreeMap<TrackId, EffectiveTrackVcaState>, FolderVcaError> {
    let mut results = BTreeMap::new();
    for &track_id in project.tracks.keys() {
        let evaluated = evaluate_effective_track_vca(project, state, track_id, tick)?;
        results.insert(track_id, evaluated);
    }
    Ok(results)
}
