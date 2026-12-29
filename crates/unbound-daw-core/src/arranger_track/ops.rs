use std::collections::{BTreeMap, BTreeSet};

use crate::audio_clip::AudioClip;
use crate::automation::AutomationPoint;
use crate::id::{AudioClipId, AutomationLaneId, ClipId, TrackId};
use crate::model::{MidiClip, MidiNote, Project};
use crate::patch::NonEmptyString;
use crate::timebase::{PPQ, Tick, TickDuration};

use super::types::{
    ARRANGER_TRACK_EXTENSION_KEY, ArrangerCommand, ArrangerHistory, ArrangerProjectSnapshot,
    ArrangerSection, ArrangerSectionId, ArrangerTrackDocument, ArrangerTrackError,
    ArrangerUndoRecord,
};
use super::validate::{validate_arranger_document, validate_color_index};

const DEFAULT_FALLBACK_SAMPLE_RATE_HZ: u64 = 48_000;
const MILLIS_PER_MINUTE: u128 = 60_000;
const STRETCH_MILLI_BASE: u128 = 1_000;

pub fn load_arranger_track(project: &Project) -> Result<ArrangerTrackDocument, ArrangerTrackError> {
    let Some(raw) = project.extra_fields.get(ARRANGER_TRACK_EXTENSION_KEY) else {
        return Ok(ArrangerTrackDocument::new());
    };
    let document: ArrangerTrackDocument = serde_json::from_value(raw.clone()).map_err(|err| {
        ArrangerTrackError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_arranger_document(&document)?;
    Ok(document)
}

pub fn store_arranger_track(
    project: &mut Project,
    document: &ArrangerTrackDocument,
) -> Result<(), ArrangerTrackError> {
    validate_arranger_document(document)?;
    if document.is_empty() && document.extra_fields.is_empty() {
        project.extra_fields.remove(ARRANGER_TRACK_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(document).map_err(|err| {
            ArrangerTrackError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(ARRANGER_TRACK_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

fn capture_snapshot(
    project: &Project,
    document: &ArrangerTrackDocument,
) -> ArrangerProjectSnapshot {
    ArrangerProjectSnapshot {
        document: document.clone(),
        tracks: project.tracks.clone(),
        automation_lanes: project.automation_lanes.clone(),
        loop_enabled: project.loop_enabled,
        loop_region: project.loop_region,
        id_allocator: project.id_allocator.clone(),
    }
}

fn restore_snapshot(
    project: &mut Project,
    snapshot: &ArrangerProjectSnapshot,
) -> Result<(), ArrangerTrackError> {
    project.tracks = snapshot.tracks.clone();
    project.automation_lanes = snapshot.automation_lanes.clone();
    project.loop_enabled = snapshot.loop_enabled;
    project.loop_region = snapshot.loop_region;
    project.id_allocator = snapshot.id_allocator.clone();
    store_arranger_track(project, &snapshot.document)
}

fn checked_add_ticks(base: Tick, offset: u64) -> Result<Tick, ArrangerTrackError> {
    base.get()
        .checked_add(offset)
        .map(Tick::new)
        .ok_or(ArrangerTrackError::TickOverflow)
}

fn checked_shift_tick(base: Tick, delta: i128) -> Result<Tick, ArrangerTrackError> {
    let shifted = i128::from(base.get())
        .checked_add(delta)
        .ok_or(ArrangerTrackError::TickOverflow)?;
    let clamped = u64::try_from(shifted).map_err(|_| ArrangerTrackError::TickOverflow)?;
    Ok(Tick::new(clamped))
}

fn ticks_to_source_frames(project: &Project, clip: &AudioClip, delta_ticks: u64) -> u64 {
    let sample_rate = project
        .audio_assets
        .get(&clip.asset_id)
        .map_or(DEFAULT_FALLBACK_SAMPLE_RATE_HZ, |asset| {
            u64::from(asset.sample_rate_hz)
        });
    let bpm_milli = u128::from(project.timebase.bpm_milli().get().max(1));
    let stretch_milli = u128::from(clip.stretch_ratio_milli.get().max(1));
    let num = u128::from(delta_ticks)
        .saturating_mul(MILLIS_PER_MINUTE)
        .saturating_mul(u128::from(sample_rate))
        .saturating_mul(STRETCH_MILLI_BASE);
    let den = u128::from(PPQ)
        .saturating_mul(bpm_milli)
        .saturating_mul(stretch_milli);
    let frames = num.checked_div(den).unwrap_or(0);
    u64::try_from(frames).unwrap_or(u64::MAX)
}

fn split_midi_clip_at_tick(
    clip: &MidiClip,
    split_tick: Tick,
    project_id_alloc: &mut crate::id::IdAllocator,
) -> Result<Option<(MidiClip, MidiClip)>, ArrangerTrackError> {
    let clip_start = clip.start.get();
    let clip_end = clip_start
        .checked_add(clip.duration.get())
        .ok_or(ArrangerTrackError::TickOverflow)?;
    if split_tick.get() <= clip_start || split_tick.get() >= clip_end {
        return Ok(None);
    }

    let left_ticks = split_tick.get() - clip_start;
    let right_ticks = clip_end - split_tick.get();
    let left_duration =
        TickDuration::new(left_ticks).map_err(|_| ArrangerTrackError::TickOverflow)?;
    let right_duration =
        TickDuration::new(right_ticks).map_err(|_| ArrangerTrackError::TickOverflow)?;

    let mut left_notes = BTreeMap::new();
    let mut right_notes = BTreeMap::new();

    for note in clip.notes.values() {
        let note_start = note.start_offset.get();
        let note_end = note_start
            .checked_add(note.duration.get())
            .ok_or(ArrangerTrackError::TickOverflow)?;

        if note_end <= left_ticks {
            left_notes.insert(note.id, note.clone());
        } else if note_start >= left_ticks {
            let new_note_id = project_id_alloc
                .allocate_note()
                .map_err(|_| ArrangerTrackError::IdOverflow)?;
            let mut moved = note.clone();
            moved.id = new_note_id;
            moved.start_offset = Tick::new(note_start - left_ticks);
            right_notes.insert(new_note_id, moved);
        } else {
            let left_note_dur = TickDuration::new(left_ticks - note_start)
                .map_err(|_| ArrangerTrackError::TickOverflow)?;
            let mut left_part = note.clone();
            left_part.duration = left_note_dur;
            left_notes.insert(left_part.id, left_part);

            let right_note_dur = TickDuration::new(note_end - left_ticks)
                .map_err(|_| ArrangerTrackError::TickOverflow)?;
            let new_note_id = project_id_alloc
                .allocate_note()
                .map_err(|_| ArrangerTrackError::IdOverflow)?;
            let mut right_part = note.clone();
            right_part.id = new_note_id;
            right_part.start_offset = Tick::ZERO;
            right_part.duration = right_note_dur;
            right_notes.insert(new_note_id, right_part);
        }
    }

    let left_clip = MidiClip {
        id: clip.id,
        name: clip.name.clone(),
        start: clip.start,
        duration: left_duration,
        notes: left_notes,
        extra_fields: clip.extra_fields.clone(),
    };

    let right_clip_id = project_id_alloc
        .allocate_clip()
        .map_err(|_| ArrangerTrackError::IdOverflow)?;
    let right_clip = MidiClip {
        id: right_clip_id,
        name: clip.name.clone(),
        start: split_tick,
        duration: right_duration,
        notes: right_notes,
        extra_fields: clip.extra_fields.clone(),
    };

    Ok(Some((left_clip, right_clip)))
}

fn split_audio_clip_at_tick(
    project: &Project,
    clip: &AudioClip,
    split_tick: Tick,
    id_alloc: &mut crate::id::IdAllocator,
) -> Result<Option<(AudioClip, AudioClip)>, ArrangerTrackError> {
    let clip_start = clip.start.get();
    let clip_end = clip_start
        .checked_add(clip.duration.get())
        .ok_or(ArrangerTrackError::TickOverflow)?;
    if split_tick.get() <= clip_start || split_tick.get() >= clip_end {
        return Ok(None);
    }

    let left_ticks = split_tick.get() - clip_start;
    let right_ticks = clip_end - split_tick.get();
    let left_duration =
        TickDuration::new(left_ticks).map_err(|_| ArrangerTrackError::TickOverflow)?;
    let right_duration =
        TickDuration::new(right_ticks).map_err(|_| ArrangerTrackError::TickOverflow)?;

    let mut left_clip = clip.clone();
    left_clip.duration = left_duration;
    left_clip.fade_in_ticks = left_clip.fade_in_ticks.min(left_ticks);
    left_clip.fade_out_ticks = 0;

    let right_clip_id = id_alloc
        .allocate_audio_clip()
        .map_err(|_| ArrangerTrackError::IdOverflow)?;
    let delta_frames = ticks_to_source_frames(project, clip, left_ticks);
    let raw_offset = clip.source_offset_frames.saturating_add(delta_frames);
    let clamped_offset = project
        .audio_assets
        .get(&clip.asset_id)
        .map_or(raw_offset, |asset| {
            raw_offset.min(asset.frame_count.saturating_sub(1))
        });

    let mut right_clip = clip.clone();
    right_clip.id = right_clip_id;
    right_clip.start = split_tick;
    right_clip.duration = right_duration;
    right_clip.source_offset_frames = clamped_offset;
    right_clip.fade_in_ticks = 0;
    right_clip.fade_out_ticks = clip.fade_out_ticks.min(right_ticks);

    Ok(Some((left_clip, right_clip)))
}

fn split_project_at_ticks(
    project: &mut Project,
    split_ticks: &BTreeSet<Tick>,
) -> Result<(), ArrangerTrackError> {
    let track_ids: Vec<TrackId> = project.tracks.keys().copied().collect();
    for &split_tick in split_ticks {
        for &track_id in &track_ids {
            let midi_ids: Vec<ClipId> = project
                .tracks
                .get(&track_id)
                .map(|track| track.clips.keys().copied().collect())
                .unwrap_or_default();
            for clip_id in midi_ids {
                let Some(clip) = project
                    .tracks
                    .get(&track_id)
                    .and_then(|track| track.clips.get(&clip_id))
                    .cloned()
                else {
                    continue;
                };
                if let Some((left, right)) =
                    split_midi_clip_at_tick(&clip, split_tick, &mut project.id_allocator)?
                    && let Some(track) = project.tracks.get_mut(&track_id)
                {
                    track.clips.insert(left.id, left);
                    track.clips.insert(right.id, right);
                }
            }

            let audio_ids: Vec<AudioClipId> = project
                .tracks
                .get(&track_id)
                .map(|track| track.audio_clips.keys().copied().collect())
                .unwrap_or_default();
            for clip_id in audio_ids {
                let Some(clip) = project
                    .tracks
                    .get(&track_id)
                    .and_then(|track| track.audio_clips.get(&clip_id))
                    .cloned()
                else {
                    continue;
                };
                let mut alloc = project.id_allocator.clone();
                let split = split_audio_clip_at_tick(project, &clip, split_tick, &mut alloc)?;
                if let Some((left, right)) = split {
                    project.id_allocator = alloc;
                    if let Some(track) = project.tracks.get_mut(&track_id) {
                        track.audio_clips.insert(left.id, left);
                        track.audio_clips.insert(right.id, right);
                    }
                }
            }
        }
    }
    Ok(())
}

struct RelocatedMidiClip {
    track_id: TrackId,
    clip: MidiClip,
    relative_tick: u64,
}

struct RelocatedAudioClip {
    track_id: TrackId,
    clip: AudioClip,
    relative_tick: u64,
}

struct RelocatedAutomationPoint {
    lane_id: AutomationLaneId,
    point: AutomationPoint,
    relative_tick: u64,
}

#[derive(Default)]
struct SectionContentBucket {
    midi_clips: Vec<RelocatedMidiClip>,
    audio_clips: Vec<RelocatedAudioClip>,
    automation_points: Vec<RelocatedAutomationPoint>,
}

fn reorder_section_in_project(
    project: &mut Project,
    document: &mut ArrangerTrackDocument,
    section_id: ArrangerSectionId,
    target_index: usize,
) -> Result<(), ArrangerTrackError> {
    let section_count = document.sections.len();
    if target_index >= section_count {
        return Err(ArrangerTrackError::InvalidTargetIndex {
            target_index,
            section_count,
        });
    }
    let src_idx = document
        .section_index(section_id)
        .ok_or(ArrangerTrackError::SectionNotFound(section_id))?;
    if src_idx == target_index {
        return Ok(());
    }

    let lo = src_idx.min(target_index);
    let hi = src_idx.max(target_index);
    let old_span_sections: Vec<ArrangerSection> = document.sections[lo..=hi].to_vec();
    let span_start = old_span_sections[0].start_tick;
    let span_end = old_span_sections[old_span_sections.len() - 1].end_tick()?;

    let mut split_ticks = BTreeSet::new();
    for sec in &old_span_sections {
        split_ticks.insert(sec.start_tick);
        split_ticks.insert(sec.end_tick()?);
    }
    split_project_at_ticks(project, &split_ticks)?;

    let mut buckets: BTreeMap<ArrangerSectionId, SectionContentBucket> = BTreeMap::new();
    for sec in &old_span_sections {
        buckets.insert(sec.id, SectionContentBucket::default());
    }
    let mut gap_bucket = SectionContentBucket::default();

    let find_owner = |tick: Tick| -> Option<(ArrangerSectionId, u64)> {
        for sec in &old_span_sections {
            let s = sec.start_tick.get();
            let e = s.saturating_add(sec.duration_ticks.get());
            if tick.get() >= s && tick.get() < e {
                return Some((sec.id, tick.get() - s));
            }
        }
        None
    };

    for (&track_id, track) in &mut project.tracks {
        let midi_to_extract: Vec<ClipId> = track
            .clips
            .iter()
            .filter(|(_, clip)| clip.start >= span_start && clip.start < span_end)
            .map(|(&id, _)| id)
            .collect();
        for clip_id in midi_to_extract {
            if let Some(clip) = track.clips.remove(&clip_id) {
                if let Some((owner_id, rel)) = find_owner(clip.start) {
                    if let Some(bucket) = buckets.get_mut(&owner_id) {
                        bucket.midi_clips.push(RelocatedMidiClip {
                            track_id,
                            clip,
                            relative_tick: rel,
                        });
                    }
                } else {
                    gap_bucket.midi_clips.push(RelocatedMidiClip {
                        track_id,
                        relative_tick: clip.start.get() - span_start.get(),
                        clip,
                    });
                }
            }
        }

        let audio_to_extract: Vec<AudioClipId> = track
            .audio_clips
            .iter()
            .filter(|(_, clip)| clip.start >= span_start && clip.start < span_end)
            .map(|(&id, _)| id)
            .collect();
        for clip_id in audio_to_extract {
            if let Some(clip) = track.audio_clips.remove(&clip_id) {
                if let Some((owner_id, rel)) = find_owner(clip.start) {
                    if let Some(bucket) = buckets.get_mut(&owner_id) {
                        bucket.audio_clips.push(RelocatedAudioClip {
                            track_id,
                            clip,
                            relative_tick: rel,
                        });
                    }
                } else {
                    gap_bucket.audio_clips.push(RelocatedAudioClip {
                        track_id,
                        relative_tick: clip.start.get() - span_start.get(),
                        clip,
                    });
                }
            }
        }
    }

    for (&lane_id, lane) in &mut project.automation_lanes {
        let pts_to_extract: Vec<_> = lane
            .points
            .iter()
            .filter(|(_, pt)| pt.tick >= span_start && pt.tick < span_end)
            .map(|(&id, _)| id)
            .collect();
        for pt_id in pts_to_extract {
            if let Some(point) = lane.points.remove(&pt_id) {
                if let Some((owner_id, rel)) = find_owner(point.tick) {
                    if let Some(bucket) = buckets.get_mut(&owner_id) {
                        bucket.automation_points.push(RelocatedAutomationPoint {
                            lane_id,
                            point,
                            relative_tick: rel,
                        });
                    }
                } else {
                    gap_bucket.automation_points.push(RelocatedAutomationPoint {
                        lane_id,
                        relative_tick: point.tick.get() - span_start.get(),
                        point,
                    });
                }
            }
        }
    }

    let moved = document.sections.remove(src_idx);
    document.sections.insert(target_index, moved);

    let mut cursor = span_start;
    let mut new_starts: BTreeMap<ArrangerSectionId, Tick> = BTreeMap::new();
    for sec in &mut document.sections[lo..=hi] {
        sec.start_tick = cursor;
        new_starts.insert(sec.id, cursor);
        cursor = cursor
            .checked_add(sec.duration_ticks)
            .ok_or(ArrangerTrackError::TickOverflow)?;
    }
    let new_span_end = cursor;

    let trailing_delta = i128::from(new_span_end.get()) - i128::from(span_end.get());
    if trailing_delta != 0 {
        for sec in &mut document.sections[(hi + 1)..] {
            sec.start_tick = checked_shift_tick(sec.start_tick, trailing_delta)?;
        }
        for track in project.tracks.values_mut() {
            for clip in track.clips.values_mut() {
                if clip.start >= span_end {
                    clip.start = checked_shift_tick(clip.start, trailing_delta)?;
                }
            }
            for clip in track.audio_clips.values_mut() {
                if clip.start >= span_end {
                    clip.start = checked_shift_tick(clip.start, trailing_delta)?;
                }
            }
        }
        for lane in project.automation_lanes.values_mut() {
            for point in lane.points.values_mut() {
                if point.tick >= span_end {
                    point.tick = checked_shift_tick(point.tick, trailing_delta)?;
                }
            }
        }
    }

    for (sec_id, bucket) in buckets {
        let Some(&new_start) = new_starts.get(&sec_id) else {
            continue;
        };
        for mut item in bucket.midi_clips {
            item.clip.start = checked_add_ticks(new_start, item.relative_tick)?;
            if let Some(track) = project.tracks.get_mut(&item.track_id) {
                track.clips.insert(item.clip.id, item.clip);
            }
        }
        for mut item in bucket.audio_clips {
            item.clip.start = checked_add_ticks(new_start, item.relative_tick)?;
            if let Some(track) = project.tracks.get_mut(&item.track_id) {
                track.audio_clips.insert(item.clip.id, item.clip);
            }
        }
        for mut item in bucket.automation_points {
            item.point.tick = checked_add_ticks(new_start, item.relative_tick)?;
            if let Some(lane) = project.automation_lanes.get_mut(&item.lane_id) {
                lane.points.insert(item.point.id, item.point);
            }
        }
    }

    for mut item in gap_bucket.midi_clips {
        item.clip.start = checked_add_ticks(new_span_end, item.relative_tick)?;
        if let Some(track) = project.tracks.get_mut(&item.track_id) {
            track.clips.insert(item.clip.id, item.clip);
        }
    }
    for mut item in gap_bucket.audio_clips {
        item.clip.start = checked_add_ticks(new_span_end, item.relative_tick)?;
        if let Some(track) = project.tracks.get_mut(&item.track_id) {
            track.audio_clips.insert(item.clip.id, item.clip);
        }
    }
    for mut item in gap_bucket.automation_points {
        item.point.tick = checked_add_ticks(new_span_end, item.relative_tick)?;
        if let Some(lane) = project.automation_lanes.get_mut(&item.lane_id) {
            lane.points.insert(item.point.id, item.point);
        }
    }

    Ok(())
}

fn duplicate_section_in_project(
    project: &mut Project,
    document: &mut ArrangerTrackDocument,
    section_id: ArrangerSectionId,
    target_index: Option<usize>,
) -> Result<ArrangerSectionId, ArrangerTrackError> {
    let src_idx = document
        .section_index(section_id)
        .ok_or(ArrangerTrackError::SectionNotFound(section_id))?;
    let section_count = document.sections.len();
    let insert_idx = target_index.unwrap_or(src_idx + 1);
    if insert_idx > section_count {
        return Err(ArrangerTrackError::InvalidTargetIndex {
            target_index: insert_idx,
            section_count,
        });
    }

    let source = document.sections[src_idx].clone();
    let src_start = source.start_tick;
    let src_dur = source.duration_ticks;
    let src_end = source.end_tick()?;

    let insert_tick = if insert_idx == section_count {
        document
            .sections
            .last()
            .ok_or(ArrangerTrackError::SectionNotFound(section_id))?
            .end_tick()?
    } else if insert_idx == src_idx + 1 {
        src_end
    } else {
        document.sections[insert_idx].start_tick
    };

    let mut split_ticks = BTreeSet::new();
    split_ticks.insert(src_start);
    split_ticks.insert(src_end);
    split_ticks.insert(insert_tick);
    split_project_at_ticks(project, &split_ticks)?;

    let mut cloned_midi = Vec::new();
    let mut cloned_audio = Vec::new();
    let mut cloned_points = Vec::new();

    let track_ids: Vec<TrackId> = project.tracks.keys().copied().collect();
    for track_id in track_ids {
        let (midi_sources, audio_sources): (Vec<MidiClip>, Vec<AudioClip>) =
            match project.tracks.get(&track_id) {
                Some(track) => (
                    track
                        .clips
                        .values()
                        .filter(|c| c.start >= src_start && c.start < src_end)
                        .cloned()
                        .collect(),
                    track
                        .audio_clips
                        .values()
                        .filter(|c| c.start >= src_start && c.start < src_end)
                        .cloned()
                        .collect(),
                ),
                None => continue,
            };

        for src_clip in midi_sources {
            let new_clip_id = project
                .id_allocator
                .allocate_clip()
                .map_err(|_| ArrangerTrackError::IdOverflow)?;
            let mut new_notes = BTreeMap::new();
            for note in src_clip.notes.values() {
                let new_note_id = project
                    .id_allocator
                    .allocate_note()
                    .map_err(|_| ArrangerTrackError::IdOverflow)?;
                let mut cloned_note = MidiNote {
                    id: new_note_id,
                    start_offset: note.start_offset,
                    duration: note.duration,
                    pitch: note.pitch,
                    velocity: note.velocity,
                    extra_fields: note.extra_fields.clone(),
                };
                cloned_note.id = new_note_id;
                new_notes.insert(new_note_id, cloned_note);
            }
            let relative_tick = src_clip.start.get() - src_start.get();
            let cloned_clip = MidiClip {
                id: new_clip_id,
                name: src_clip.name,
                start: src_clip.start,
                duration: src_clip.duration,
                notes: new_notes,
                extra_fields: src_clip.extra_fields,
            };
            cloned_midi.push(RelocatedMidiClip {
                track_id,
                clip: cloned_clip,
                relative_tick,
            });
        }

        for src_clip in audio_sources {
            let new_clip_id = project
                .id_allocator
                .allocate_audio_clip()
                .map_err(|_| ArrangerTrackError::IdOverflow)?;
            let relative_tick = src_clip.start.get() - src_start.get();
            let mut cloned_clip = src_clip;
            cloned_clip.id = new_clip_id;
            cloned_audio.push(RelocatedAudioClip {
                track_id,
                clip: cloned_clip,
                relative_tick,
            });
        }
    }

    let lane_ids: Vec<AutomationLaneId> = project.automation_lanes.keys().copied().collect();
    for lane_id in lane_ids {
        let src_points: Vec<AutomationPoint> = match project.automation_lanes.get(&lane_id) {
            Some(lane) => lane
                .points
                .values()
                .filter(|pt| pt.tick >= src_start && pt.tick < src_end)
                .cloned()
                .collect(),
            None => continue,
        };
        for src_pt in src_points {
            let new_pt_id = project
                .id_allocator
                .allocate_automation_point()
                .map_err(|_| ArrangerTrackError::IdOverflow)?;
            let relative_tick = src_pt.tick.get() - src_start.get();
            let mut cloned_pt = src_pt;
            cloned_pt.id = new_pt_id;
            cloned_points.push(RelocatedAutomationPoint {
                lane_id,
                point: cloned_pt,
                relative_tick,
            });
        }
    }

    let shift = src_dur.get();
    for sec in &mut document.sections[insert_idx..] {
        sec.start_tick = checked_add_ticks(sec.start_tick, shift)?;
    }
    for track in project.tracks.values_mut() {
        for clip in track.clips.values_mut() {
            if clip.start >= insert_tick {
                clip.start = checked_add_ticks(clip.start, shift)?;
            }
        }
        for clip in track.audio_clips.values_mut() {
            if clip.start >= insert_tick {
                clip.start = checked_add_ticks(clip.start, shift)?;
            }
        }
    }
    for lane in project.automation_lanes.values_mut() {
        for point in lane.points.values_mut() {
            if point.tick >= insert_tick {
                point.tick = checked_add_ticks(point.tick, shift)?;
            }
        }
    }

    for mut item in cloned_midi {
        item.clip.start = checked_add_ticks(insert_tick, item.relative_tick)?;
        if let Some(track) = project.tracks.get_mut(&item.track_id) {
            track.clips.insert(item.clip.id, item.clip);
        }
    }
    for mut item in cloned_audio {
        item.clip.start = checked_add_ticks(insert_tick, item.relative_tick)?;
        if let Some(track) = project.tracks.get_mut(&item.track_id) {
            track.audio_clips.insert(item.clip.id, item.clip);
        }
    }
    for mut item in cloned_points {
        item.point.tick = checked_add_ticks(insert_tick, item.relative_tick)?;
        if let Some(lane) = project.automation_lanes.get_mut(&item.lane_id) {
            lane.points.insert(item.point.id, item.point);
        }
    }

    let new_section_id = document.allocate_section_id()?;
    let duplicate_name = NonEmptyString::new(format!("{} (副本)", source.name.as_str()))
        .map_err(|_| ArrangerTrackError::InvalidSectionName)?;
    let duplicated = ArrangerSection {
        id: new_section_id,
        name: duplicate_name,
        kind: source.kind,
        start_tick: insert_tick,
        duration_ticks: src_dur,
        color_index: source.color_index,
        extra_fields: source.extra_fields,
    };
    document.sections.insert(insert_idx, duplicated);

    Ok(new_section_id)
}

pub fn apply_arranger_command(
    project: &mut Project,
    command: &ArrangerCommand,
) -> Result<ArrangerUndoRecord, ArrangerTrackError> {
    let before_doc = load_arranger_track(project)?;
    let before = capture_snapshot(project, &before_doc);
    let mut doc = before_doc;
    let mut affected_section_id = None;

    let result: Result<(), ArrangerTrackError> = (|| {
        match command {
            ArrangerCommand::AddSection {
                name,
                kind,
                start_tick,
                duration_ticks,
                color_index,
            } => {
                let resolved_color = color_index.unwrap_or_else(|| kind.default_color_index());
                validate_color_index(resolved_color)?;
                let section_id = doc.allocate_section_id()?;
                let section = ArrangerSection {
                    id: section_id,
                    name: name.clone(),
                    kind: *kind,
                    start_tick: *start_tick,
                    duration_ticks: *duration_ticks,
                    color_index: resolved_color,
                    extra_fields: BTreeMap::new(),
                };
                let insert_pos = doc
                    .sections
                    .partition_point(|existing| existing.start_tick <= section.start_tick);
                doc.sections.insert(insert_pos, section);
                validate_arranger_document(&doc)?;
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(section_id);
            }
            ArrangerCommand::RemoveSection { section_id } => {
                let idx = doc
                    .section_index(*section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(*section_id))?;
                doc.sections.remove(idx);
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(*section_id);
            }
            ArrangerCommand::RenameSection { section_id, name } => {
                let idx = doc
                    .section_index(*section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(*section_id))?;
                doc.sections[idx].name = name.clone();
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(*section_id);
            }
            ArrangerCommand::SetSectionKind {
                section_id,
                kind,
                sync_color,
            } => {
                let idx = doc
                    .section_index(*section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(*section_id))?;
                doc.sections[idx].kind = *kind;
                if *sync_color {
                    doc.sections[idx].color_index = kind.default_color_index();
                }
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(*section_id);
            }
            ArrangerCommand::SetSectionColor {
                section_id,
                color_index,
            } => {
                validate_color_index(*color_index)?;
                let idx = doc
                    .section_index(*section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(*section_id))?;
                doc.sections[idx].color_index = *color_index;
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(*section_id);
            }
            ArrangerCommand::ResizeSection {
                section_id,
                start_tick,
                duration_ticks,
            } => {
                let idx = doc
                    .section_index(*section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(*section_id))?;
                let mut updated = doc.sections.remove(idx);
                updated.start_tick = *start_tick;
                updated.duration_ticks = *duration_ticks;
                let insert_pos = doc
                    .sections
                    .partition_point(|existing| existing.start_tick <= updated.start_tick);
                doc.sections.insert(insert_pos, updated);
                validate_arranger_document(&doc)?;
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(*section_id);
            }
            ArrangerCommand::ReorderSection {
                section_id,
                target_index,
            } => {
                reorder_section_in_project(project, &mut doc, *section_id, *target_index)?;
                validate_arranger_document(&doc)?;
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(*section_id);
            }
            ArrangerCommand::DuplicateSection {
                section_id,
                target_index,
            } => {
                let created_id =
                    duplicate_section_in_project(project, &mut doc, *section_id, *target_index)?;
                validate_arranger_document(&doc)?;
                store_arranger_track(project, &doc)?;
                affected_section_id = Some(created_id);
            }
            ArrangerCommand::LoopSection { section_id } => {
                let sec = doc
                    .section(*section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(*section_id))?;
                let range = sec.tick_range()?;
                project.loop_region = Some(range);
                project.loop_enabled = true;
                affected_section_id = Some(*section_id);
            }
        }
        Ok(())
    })();

    if let Err(err) = result {
        let _ = restore_snapshot(project, &before);
        return Err(err);
    }

    let after = capture_snapshot(project, &doc);
    Ok(ArrangerUndoRecord {
        command: command.clone(),
        before,
        after,
        affected_section_id,
    })
}

pub fn undo_arranger_record(
    project: &mut Project,
    record: &ArrangerUndoRecord,
) -> Result<(), ArrangerTrackError> {
    restore_snapshot(project, &record.before)
}

pub fn redo_arranger_record(
    project: &mut Project,
    record: &ArrangerUndoRecord,
) -> Result<(), ArrangerTrackError> {
    restore_snapshot(project, &record.after)
}

impl ArrangerHistory {
    pub fn apply(
        &mut self,
        project: &mut Project,
        command: ArrangerCommand,
    ) -> Result<ArrangerUndoRecord, ArrangerTrackError> {
        let record = apply_arranger_command(project, &command)?;
        self.push_record(record.clone());
        Ok(record)
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<bool, ArrangerTrackError> {
        let Some(record) = self.pop_undo() else {
            return Ok(false);
        };
        undo_arranger_record(project, &record)?;
        self.push_redo(record);
        Ok(true)
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<bool, ArrangerTrackError> {
        let Some(record) = self.pop_redo() else {
            return Ok(false);
        };
        redo_arranger_record(project, &record)?;
        self.push_undo_without_clearing_redo(record);
        Ok(true)
    }
}
