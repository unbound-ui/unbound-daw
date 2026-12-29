use std::collections::{BTreeMap, BTreeSet};

use crate::audio_clip::AudioClip;
use crate::model::{GainDb, Project};
use crate::patch::NonEmptyString;
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{PPQ, Tick, TickDuration};

use super::recorder::ticks_to_frames_rounded;
use super::types::{
    CompRegion, CompingCommand, CompingError, CompingUndoRecord, FlattenCompResult,
    FlattenedCompClip, MAX_MICRO_CROSSFADE_MS, MAX_TAKE_RATING, MIN_MICRO_CROSSFADE_MS,
    MULTI_TAKE_COMPING_EXTENSION_KEY, MicroCrossfadeSeam, ProjectCompingState, TakeLaneGroup,
    TakeLaneId, TakeMediaRef, TrackAudioClipSnapshot,
};

pub fn ms_to_ticks_rounded(duration_ms: f64, bpm_milli: u32) -> u64 {
    if !duration_ms.is_finite() || duration_ms <= 0.0 || bpm_milli == 0 {
        return 0;
    }
    let ticks_per_ms = (f64::from(bpm_milli) * (PPQ as f64)) / 60_000_000.0;
    (duration_ms * ticks_per_ms).round().max(0.0) as u64
}

pub fn ticks_to_ms(ticks: u64, bpm_milli: u32) -> f64 {
    if ticks == 0 || bpm_milli == 0 {
        return 0.0;
    }
    (ticks as f64 * 60_000_000.0) / (f64::from(bpm_milli) * (PPQ as f64))
}

pub fn validate_take_lane_group(group: &TakeLaneGroup) -> Result<(), CompingError> {
    if group.start_tick >= group.end_tick {
        return Err(CompingError::InvalidCycleRange {
            start_tick: group.start_tick,
            end_tick: group.end_tick,
        });
    }
    if !group.micro_crossfade_ms.is_finite()
        || !(MIN_MICRO_CROSSFADE_MS..=MAX_MICRO_CROSSFADE_MS).contains(&group.micro_crossfade_ms)
    {
        return Err(CompingError::InvalidMicroCrossfadeMs {
            duration_ms: group.micro_crossfade_ms,
        });
    }

    let mut seen_ids = BTreeSet::new();
    for lane in &group.lanes {
        if !seen_ids.insert(lane.id) {
            return Err(CompingError::DuplicateTakeId {
                group_id: group.id,
                take_id: lane.id,
            });
        }
        if lane.rating > MAX_TAKE_RATING {
            return Err(CompingError::InvalidTakeRating {
                rating: lane.rating,
            });
        }
    }

    if let Some(audition_id) = group.audition_take_id
        && !seen_ids.contains(&audition_id)
    {
        return Err(CompingError::TakeNotFound {
            group_id: group.id,
            take_id: audition_id,
        });
    }

    let mut prev_end = group.start_tick;
    for region in &group.comp_regions {
        if !seen_ids.contains(&region.take_id) {
            return Err(CompingError::TakeNotFound {
                group_id: group.id,
                take_id: region.take_id,
            });
        }
        if region.start_tick >= region.end_tick
            || region.start_tick < group.start_tick
            || region.end_tick > group.end_tick
        {
            return Err(CompingError::InvalidSwipeRange {
                start_tick: region.start_tick,
                end_tick: region.end_tick,
                group_start: group.start_tick,
                group_end: group.end_tick,
            });
        }
        if region.start_tick < prev_end {
            return Err(CompingError::OverlappingCompRegions { group_id: group.id });
        }
        prev_end = region.end_tick;
    }

    Ok(())
}

pub fn validate_project_comping(
    project: &Project,
    state: &ProjectCompingState,
) -> Result<(), CompingError> {
    for group in state.groups.values() {
        if !project.tracks.contains_key(&group.track_id) {
            return Err(CompingError::TrackNotFound(group.track_id));
        }
        validate_take_lane_group(group)?;
    }
    Ok(())
}

pub fn load_project_comping(project: &Project) -> Result<ProjectCompingState, CompingError> {
    let Some(raw) = project.extra_fields.get(MULTI_TAKE_COMPING_EXTENSION_KEY) else {
        return Ok(ProjectCompingState::default());
    };
    let state: ProjectCompingState = serde_json::from_value(raw.clone()).map_err(|err| {
        CompingError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_comping(project, &state)?;
    Ok(state)
}

pub fn store_project_comping(
    project: &mut Project,
    state: &ProjectCompingState,
) -> Result<(), CompingError> {
    validate_project_comping(project, state)?;
    if state.is_empty() {
        project
            .extra_fields
            .remove(MULTI_TAKE_COMPING_EXTENSION_KEY);
    } else {
        let value =
            serde_json::to_value(state).map_err(|err| CompingError::InvalidExtensionPayload {
                reason: err.to_string(),
            })?;
        project
            .extra_fields
            .insert(MULTI_TAKE_COMPING_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn compute_seams(
    group: &mut TakeLaneGroup,
    bpm_milli: u32,
) -> Result<Vec<MicroCrossfadeSeam>, CompingError> {
    if bpm_milli == 0 {
        return Err(CompingError::InvalidBpmMilli(bpm_milli));
    }
    for region in &mut group.comp_regions {
        region.fade_in_ms = 0.0;
        region.fade_out_ms = 0.0;
        region.fade_curve = group.crossfade_curve;
    }

    let desired_ticks = ms_to_ticks_rounded(group.micro_crossfade_ms, bpm_milli);
    let mut seams = Vec::new();
    if group.comp_regions.len() < 2 || group.micro_crossfade_ms <= 0.0 {
        return Ok(seams);
    }

    for idx in 0..group.comp_regions.len() - 1 {
        let left_take = group.comp_regions[idx].take_id;
        let left_start = group.comp_regions[idx].start_tick;
        let left_end = group.comp_regions[idx].end_tick;
        let right_take = group.comp_regions[idx + 1].take_id;
        let right_start = group.comp_regions[idx + 1].start_tick;
        let right_end = group.comp_regions[idx + 1].end_tick;

        if left_take == right_take || left_end != right_start {
            continue;
        }

        let left_max_half = left_end.saturating_sub(left_start) / 2;
        let right_max_half = right_end.saturating_sub(right_start) / 2;
        let desired_half = desired_ticks / 2;
        let half = desired_half.min(left_max_half).min(right_max_half);

        let seam_start = left_end.saturating_sub(half).max(group.start_tick);
        let seam_end = left_end.saturating_add(half).min(group.end_tick);
        let actual_ticks = seam_end.saturating_sub(seam_start);
        let actual_ms = if desired_ticks == 0 {
            group.micro_crossfade_ms
        } else {
            ticks_to_ms(actual_ticks, bpm_milli).min(group.micro_crossfade_ms)
        };

        group.comp_regions[idx].fade_out_ms = actual_ms;
        group.comp_regions[idx + 1].fade_in_ms = actual_ms;

        seams.push(MicroCrossfadeSeam {
            seam_tick: left_end,
            from_take_id: left_take,
            to_take_id: right_take,
            start_tick: seam_start,
            end_tick: seam_end,
            duration_ms: actual_ms,
            curve: group.crossfade_curve,
        });
    }

    Ok(seams)
}

pub fn swipe_select_on_group(
    group: &mut TakeLaneGroup,
    take_id: TakeLaneId,
    start_tick: u64,
    end_tick: u64,
    bpm_milli: u32,
) -> Result<(), CompingError> {
    if group.lane(take_id).is_none() {
        return Err(CompingError::TakeNotFound {
            group_id: group.id,
            take_id,
        });
    }
    if start_tick >= end_tick || start_tick < group.start_tick || end_tick > group.end_tick {
        return Err(CompingError::InvalidSwipeRange {
            start_tick,
            end_tick,
            group_start: group.start_tick,
            group_end: group.end_tick,
        });
    }
    if bpm_milli == 0 {
        return Err(CompingError::InvalidBpmMilli(bpm_milli));
    }

    let mut updated = Vec::with_capacity(group.comp_regions.len() + 2);
    for existing in &group.comp_regions {
        if existing.end_tick <= start_tick || existing.start_tick >= end_tick {
            updated.push(existing.clone());
            continue;
        }
        if existing.start_tick < start_tick {
            updated.push(CompRegion {
                take_id: existing.take_id,
                start_tick: existing.start_tick,
                end_tick: start_tick,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                fade_curve: group.crossfade_curve,
            });
        }
        if existing.end_tick > end_tick {
            updated.push(CompRegion {
                take_id: existing.take_id,
                start_tick: end_tick,
                end_tick: existing.end_tick,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                fade_curve: group.crossfade_curve,
            });
        }
    }

    updated.push(CompRegion {
        take_id,
        start_tick,
        end_tick,
        fade_in_ms: 0.0,
        fade_out_ms: 0.0,
        fade_curve: group.crossfade_curve,
    });

    updated.sort_by_key(|region| (region.start_tick, region.end_tick));

    let mut coalesced: Vec<CompRegion> = Vec::with_capacity(updated.len());
    for region in updated {
        if let Some(last) = coalesced.last_mut()
            && last.take_id == region.take_id
            && last.end_tick == region.start_tick
        {
            last.end_tick = region.end_tick;
            continue;
        }
        coalesced.push(region);
    }

    group.comp_regions = coalesced;
    group.audition_take_id = None;
    group.flattened = false;
    group.seams = compute_seams(group, bpm_milli)?;
    Ok(())
}

pub fn apply_comping_command(
    project: &mut Project,
    command: &CompingCommand,
) -> Result<CompingUndoRecord, CompingError> {
    let before_state = load_project_comping(project)?;
    let mut after_state = before_state.clone();
    let mut before_track_clips = None;
    let mut after_track_clips = None;
    let mut flatten_result = None;
    let label: String;

    match command {
        CompingCommand::UpsertGroup { group } => {
            if !project.tracks.contains_key(&group.track_id) {
                return Err(CompingError::TrackNotFound(group.track_id));
            }
            validate_take_lane_group(group)?;
            after_state.groups.insert(group.id, group.clone());
            label = "更新录音选轨组".to_string();
        }
        CompingCommand::RemoveGroup { group_id } => {
            if after_state.groups.remove(group_id).is_none() {
                return Err(CompingError::GroupNotFound(*group_id));
            }
            label = "移除录音选轨组".to_string();
        }
        CompingCommand::SwipeSelect {
            group_id,
            take_id,
            start_tick,
            end_tick,
            bpm_milli,
        } => {
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            swipe_select_on_group(group, *take_id, *start_tick, *end_tick, *bpm_milli)?;
            label = "划选拼轨".to_string();
        }
        CompingCommand::SelectWholeTake {
            group_id,
            take_id,
            bpm_milli,
        } => {
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            let start = group.start_tick;
            let end = group.end_tick;
            swipe_select_on_group(group, *take_id, start, end, *bpm_milli)?;
            label = "整轨选用录音".to_string();
        }
        CompingCommand::SetExpanded { group_id, expanded } => {
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            group.expanded = *expanded;
            label = if *expanded {
                "展开选轨列表".to_string()
            } else {
                "收起选轨列表".to_string()
            };
        }
        CompingCommand::SetAuditionTake { group_id, take_id } => {
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            if let Some(tid) = take_id
                && group.lane(*tid).is_none()
            {
                return Err(CompingError::TakeNotFound {
                    group_id: *group_id,
                    take_id: *tid,
                });
            }
            group.audition_take_id = *take_id;
            label = "切换整轨试听".to_string();
        }
        CompingCommand::SetTakeRating {
            group_id,
            take_id,
            rating,
        } => {
            if *rating > MAX_TAKE_RATING {
                return Err(CompingError::InvalidTakeRating { rating: *rating });
            }
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            let lane = group.lane_mut(*take_id).ok_or(CompingError::TakeNotFound {
                group_id: *group_id,
                take_id: *take_id,
            })?;
            lane.rating = *rating;
            label = "更新录音评级".to_string();
        }
        CompingCommand::SetTakeFavorite {
            group_id,
            take_id,
            favorite,
        } => {
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            let lane = group.lane_mut(*take_id).ok_or(CompingError::TakeNotFound {
                group_id: *group_id,
                take_id: *take_id,
            })?;
            lane.favorite = *favorite;
            label = "更新录音收藏标记".to_string();
        }
        CompingCommand::SetMicroCrossfadeMs {
            group_id,
            duration_ms,
            bpm_milli,
        } => {
            if !duration_ms.is_finite()
                || !(MIN_MICRO_CROSSFADE_MS..=MAX_MICRO_CROSSFADE_MS).contains(duration_ms)
            {
                return Err(CompingError::InvalidMicroCrossfadeMs {
                    duration_ms: *duration_ms,
                });
            }
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            group.micro_crossfade_ms = *duration_ms;
            group.seams = compute_seams(group, *bpm_milli)?;
            label = "调整接缝微交叉淡化".to_string();
        }
        CompingCommand::CleanupUnusedTakes { group_id } => {
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            let used: BTreeSet<TakeLaneId> = group
                .comp_regions
                .iter()
                .map(|region| region.take_id)
                .collect();
            group.lanes.retain(|lane| used.contains(&lane.id));
            if let Some(audition_id) = group.audition_take_id
                && !used.contains(&audition_id)
            {
                group.audition_take_id = None;
            }
            label = "清理未用录音".to_string();
        }
        CompingCommand::FlattenComp {
            group_id,
            cleanup_unused_takes,
            bpm_milli,
        } => {
            if *bpm_milli == 0 {
                return Err(CompingError::InvalidBpmMilli(*bpm_milli));
            }
            let group = after_state
                .groups
                .get_mut(group_id)
                .ok_or(CompingError::GroupNotFound(*group_id))?;
            if group.comp_regions.is_empty() {
                return Err(CompingError::EmptyCompRegions(*group_id));
            }
            group.seams = compute_seams(group, *bpm_milli)?;
            let track_id = group.track_id;

            let track = project
                .tracks
                .get(&track_id)
                .ok_or(CompingError::TrackNotFound(track_id))?;
            before_track_clips = Some(TrackAudioClipSnapshot {
                track_id,
                audio_clips: track.audio_clips.clone(),
            });

            let mut flattened_clips = Vec::with_capacity(group.comp_regions.len());
            let mut created_audio_clip_ids = Vec::new();
            let mut new_audio_clips = Vec::new();

            for region in &group.comp_regions {
                let lane = group
                    .lane(region.take_id)
                    .ok_or(CompingError::TakeNotFound {
                        group_id: *group_id,
                        take_id: region.take_id,
                    })?;
                let duration_ticks = region.end_tick.saturating_sub(region.start_tick);
                let fade_in_ticks =
                    ms_to_ticks_rounded(region.fade_in_ms, *bpm_milli).min(duration_ticks / 2);
                let fade_out_ticks =
                    ms_to_ticks_rounded(region.fade_out_ms, *bpm_milli).min(duration_ticks / 2);

                flattened_clips.push(FlattenedCompClip {
                    take_id: lane.id,
                    take_number: lane.take_number,
                    media: lane.media.clone(),
                    start_tick: region.start_tick,
                    end_tick: region.end_tick,
                    fade_in_ticks,
                    fade_out_ticks,
                    fade_in_ms: region.fade_in_ms,
                    fade_out_ms: region.fade_out_ms,
                    fade_curve: region.fade_curve,
                });

                if let TakeMediaRef::Audio {
                    asset_id,
                    source_offset_frames,
                    sample_rate_hz,
                    ..
                } = lane.media
                {
                    let rel_ticks = region.start_tick.saturating_sub(group.start_tick);
                    let rel_frames = ticks_to_frames_rounded(rel_ticks, *bpm_milli, sample_rate_hz);
                    let Ok(clip_id) = project.id_allocator.allocate_audio_clip() else {
                        continue;
                    };
                    let Ok(duration) = TickDuration::new(duration_ticks) else {
                        continue;
                    };
                    let Ok(gain_db) = GainDb::new(0.0) else {
                        continue;
                    };
                    let name = NonEmptyString::new(format!(
                        "{} 压平片段 {}",
                        group.name.as_str(),
                        lane.take_number
                    ))
                    .unwrap_or_else(|_| group.name.clone());
                    let clip = AudioClip {
                        id: clip_id,
                        asset_id,
                        name,
                        start: Tick::new(region.start_tick),
                        duration,
                        source_offset_frames: source_offset_frames.saturating_add(rel_frames),
                        gain_db,
                        fade_in_ticks,
                        fade_out_ticks,
                        fade_curve: region.fade_curve,
                        muted: false,
                        stretch_mode: AudioStretchMode::default(),
                        stretch_ratio_milli: StretchRatioMilli::UNITY,
                        source_bpm_milli: None,
                        extra_fields: BTreeMap::new(),
                    };
                    created_audio_clip_ids.push(clip_id);
                    new_audio_clips.push(clip);
                }
            }

            if let Some(track_mut) = project.tracks.get_mut(&track_id) {
                for clip in new_audio_clips {
                    track_mut.audio_clips.insert(clip.id, clip);
                }
                after_track_clips = Some(TrackAudioClipSnapshot {
                    track_id,
                    audio_clips: track_mut.audio_clips.clone(),
                });
            }

            let mut removed_unused_take_ids = Vec::new();
            if *cleanup_unused_takes {
                removed_unused_take_ids = group.unused_take_ids();
                let used: BTreeSet<TakeLaneId> = group
                    .comp_regions
                    .iter()
                    .map(|region| region.take_id)
                    .collect();
                group.lanes.retain(|lane| used.contains(&lane.id));
                if let Some(audition_id) = group.audition_take_id
                    && !used.contains(&audition_id)
                {
                    group.audition_take_id = None;
                }
            }

            group.flattened = true;
            flatten_result = Some(FlattenCompResult {
                group_id: *group_id,
                track_id,
                clips: flattened_clips,
                removed_unused_take_ids,
                created_audio_clip_ids,
            });
            label = "压平选轨".to_string();
        }
    }

    store_project_comping(project, &after_state)?;
    Ok(CompingUndoRecord {
        label,
        before_state,
        after_state,
        before_track_clips,
        after_track_clips,
        flatten_result,
    })
}

pub fn undo_comping_record(
    project: &mut Project,
    record: &CompingUndoRecord,
) -> Result<(), CompingError> {
    if let Some(snapshot) = &record.before_track_clips {
        let track = project
            .tracks
            .get_mut(&snapshot.track_id)
            .ok_or(CompingError::TrackNotFound(snapshot.track_id))?;
        track.audio_clips = snapshot.audio_clips.clone();
    }
    store_project_comping(project, &record.before_state)
}

pub fn redo_comping_record(
    project: &mut Project,
    record: &CompingUndoRecord,
) -> Result<(), CompingError> {
    if let Some(snapshot) = &record.after_track_clips {
        let track = project
            .tracks
            .get_mut(&snapshot.track_id)
            .ok_or(CompingError::TrackNotFound(snapshot.track_id))?;
        track.audio_clips = snapshot.audio_clips.clone();
    }
    store_project_comping(project, &record.after_state)
}
