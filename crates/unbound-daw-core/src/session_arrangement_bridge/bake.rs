use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::audio_clip::{AudioClip, AudioFadeCurve};
use crate::autosave::fnv1a_64;
use crate::id::{AudioAssetId, AudioClipId, ClipId, IdAllocator, ProjectRevision, TrackId};
use crate::model::{GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Project};
use crate::patch::NonEmptyString;
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{BpmMilli, Tick, TickDuration, TickRange, TimeSignature};

use super::capture::{
    CapturedClipSegment, CapturedEventKind, LiveCaptureStream, clamp_crossfade_pair,
};
use super::dto::{
    BRIDGE_SCHEMA_VERSION_V1, DEFAULT_CROSSFADE_TICKS, DEFAULT_UNCLOSED_TAIL_TICKS,
    MAX_CROSSFADE_TICKS, MidiNoteTemplate, SlotCatalog, SlotCoordinate, SlotMediaSource,
};
use super::error::SessionBridgeError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangementBakeOptions {
    pub crossfade_ticks: u64,
    pub fallback_unclosed_tail_ticks: u64,
    pub expand_loops_into_slices: bool,
    pub clear_existing_overlapping_clips: bool,
}

impl Default for ArrangementBakeOptions {
    fn default() -> Self {
        Self {
            crossfade_ticks: DEFAULT_CROSSFADE_TICKS,
            fallback_unclosed_tail_ticks: DEFAULT_UNCLOSED_TAIL_TICKS,
            expand_loops_into_slices: false,
            clear_existing_overlapping_clips: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BakedClipPayload {
    Midi {
        clip_name: String,
        notes: Vec<MidiNoteTemplate>,
    },
    Audio {
        asset_id: AudioAssetId,
        clip_name: String,
        source_offset_frames: u64,
        gain_db: GainDb,
        fade_curve: AudioFadeCurve,
        stretch_mode: AudioStretchMode,
        stretch_ratio_milli: StretchRatioMilli,
        source_bpm_milli: Option<BpmMilli>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BakedArrangementClip {
    pub track_id: TrackId,
    pub scene_index: u16,
    pub slice_index: u32,
    pub start: Tick,
    pub duration: TickDuration,
    pub source_offset_ticks: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub payload: BakedClipPayload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangementBakePlan {
    pub schema_version: u32,
    pub plan_fnv1a_64: u64,
    pub clear_existing_overlapping_clips: bool,
    pub segments: Vec<CapturedClipSegment>,
    pub clips: Vec<BakedArrangementClip>,
    pub tempo_changes: Vec<(Tick, BpmMilli)>,
    pub time_signature_changes: Vec<(Tick, TimeSignature)>,
    pub affected_tracks: BTreeSet<TrackId>,
    pub total_span_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackBakeRollbackDelta {
    pub track_id: TrackId,
    pub added_midi_clip_ids: Vec<ClipId>,
    pub added_audio_clip_ids: Vec<AudioClipId>,
    pub removed_midi_clips: BTreeMap<ClipId, MidiClip>,
    pub removed_audio_clips: BTreeMap<AudioClipId, AudioClip>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangementBakeReceipt {
    pub schema_version: u32,
    pub plan_fnv1a_64: u64,
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub before_id_allocator: IdAllocator,
    pub track_deltas: BTreeMap<TrackId, TrackBakeRollbackDelta>,
    pub receipt_fnv1a_64: u64,
}

impl ArrangementBakePlan {
    pub fn compute_checksum(&self) -> Result<u64, SessionBridgeError> {
        let mut clone = self.clone();
        clone.plan_fnv1a_64 = 0;
        let json = serde_json::to_string(&clone)
            .map_err(|err| SessionBridgeError::Json(err.to_string()))?;
        Ok(fnv1a_64(json.as_bytes()))
    }
}

impl ArrangementBakeReceipt {
    pub fn compute_checksum(&self) -> Result<u64, SessionBridgeError> {
        let mut clone = self.clone();
        clone.receipt_fnv1a_64 = 0;
        let json = serde_json::to_string(&clone)
            .map_err(|err| SessionBridgeError::Json(err.to_string()))?;
        Ok(fnv1a_64(json.as_bytes()))
    }

    pub fn verify_checksum(&self) -> Result<bool, SessionBridgeError> {
        Ok(self.compute_checksum()? == self.receipt_fnv1a_64)
    }
}

pub fn build_arrangement_bake_plan(
    stream: &LiveCaptureStream,
    catalog: &SlotCatalog,
    options: &ArrangementBakeOptions,
) -> Result<ArrangementBakePlan, SessionBridgeError> {
    let crossfade_ticks = options.crossfade_ticks.min(MAX_CROSSFADE_TICKS);
    let (normalized, _) = stream.normalize();
    let segments = normalized.extract_segments(
        catalog,
        crossfade_ticks,
        options.fallback_unclosed_tail_ticks,
    )?;

    let mut tempo_changes = Vec::new();
    let mut time_signature_changes = Vec::new();
    for event in &normalized.events {
        match event.kind {
            CapturedEventKind::TempoChange { bpm_milli } => {
                tempo_changes.push((event.tick, bpm_milli));
            }
            CapturedEventKind::TimeSignatureChange { time_signature } => {
                time_signature_changes.push((event.tick, time_signature));
            }
            _ => {}
        }
    }

    let mut clips: Vec<BakedArrangementClip> = Vec::new();
    let mut affected_tracks: BTreeSet<TrackId> = BTreeSet::new();
    let mut min_start = u64::MAX;
    let mut max_end = 0u64;

    for seg in &segments {
        let duration_ticks = seg.end_tick.checked_sub(seg.start_tick).ok_or(
            SessionBridgeError::InvalidTickRange {
                start: seg.start_tick,
                end: seg.end_tick,
            },
        )?;
        if duration_ticks == 0 {
            continue;
        }

        affected_tracks.insert(seg.track_id);
        min_start = min_start.min(seg.start_tick.get());
        max_end = max_end.max(seg.end_tick.get());

        let coord = SlotCoordinate::new(seg.track_id, seg.scene_index);
        let source = catalog.get(coord);

        match source {
            Some(SlotMediaSource::Midi {
                clip_name,
                loop_enabled,
                loop_start_ticks,
                loop_length_ticks,
                notes,
                ..
            }) => {
                if *loop_enabled && *loop_length_ticks == 0 {
                    return Err(SessionBridgeError::InvalidLoopLength {
                        track_id: seg.track_id,
                        scene_index: seg.scene_index,
                    });
                }
                if options.expand_loops_into_slices && *loop_enabled && *loop_length_ticks > 0 {
                    bake_midi_loop_slices(
                        &mut clips,
                        seg,
                        clip_name,
                        *loop_start_ticks,
                        *loop_length_ticks,
                        notes,
                    )?;
                } else {
                    let duration = TickDuration::new(duration_ticks)?;
                    let unfolded = unfold_midi_notes(
                        notes,
                        seg.source_offset_ticks,
                        duration_ticks,
                        *loop_enabled,
                        *loop_start_ticks,
                        *loop_length_ticks,
                    );
                    clips.push(BakedArrangementClip {
                        track_id: seg.track_id,
                        scene_index: seg.scene_index,
                        slice_index: 0,
                        start: seg.start_tick,
                        duration,
                        source_offset_ticks: seg.source_offset_ticks,
                        fade_in_ticks: seg.fade_in_ticks,
                        fade_out_ticks: seg.fade_out_ticks,
                        payload: BakedClipPayload::Midi {
                            clip_name: clip_name.clone(),
                            notes: unfolded,
                        },
                    });
                }
            }
            Some(SlotMediaSource::Audio {
                asset_id,
                clip_name,
                loop_enabled,
                loop_start_frames,
                loop_length_frames,
                loop_length_ticks,
                gain_db,
                fade_curve,
                stretch_mode,
                stretch_ratio_milli,
                source_bpm_milli,
            }) => {
                if *loop_enabled && (*loop_length_ticks == 0 || *loop_length_frames == 0) {
                    return Err(SessionBridgeError::InvalidLoopLength {
                        track_id: seg.track_id,
                        scene_index: seg.scene_index,
                    });
                }
                if options.expand_loops_into_slices && *loop_enabled && *loop_length_ticks > 0 {
                    let mut remaining = duration_ticks;
                    let mut cursor_tick = seg.start_tick.get();
                    let mut slice_idx = 0u32;
                    let mut current_offset_frames = seg.source_offset_frames;
                    let mut current_offset_ticks = seg.source_offset_ticks;

                    while remaining > 0 {
                        let first_cycle_rem = if slice_idx == 0 {
                            let phase = current_offset_ticks % *loop_length_ticks;
                            loop_length_ticks.saturating_sub(phase).max(1)
                        } else {
                            *loop_length_ticks
                        };
                        let slice_len = remaining.min(first_cycle_rem);
                        let slice_dur = TickDuration::new(slice_len)?;
                        let is_first = slice_idx == 0;
                        let is_last = slice_len == remaining;
                        let raw_fi = if is_first {
                            seg.fade_in_ticks
                        } else {
                            crossfade_ticks / 2
                        };
                        let raw_fo = if is_last {
                            seg.fade_out_ticks
                        } else {
                            crossfade_ticks / 2
                        };
                        let (fi, fo) = clamp_crossfade_pair(raw_fi, raw_fo, slice_len);

                        clips.push(BakedArrangementClip {
                            track_id: seg.track_id,
                            scene_index: seg.scene_index,
                            slice_index: slice_idx,
                            start: Tick::new(cursor_tick),
                            duration: slice_dur,
                            source_offset_ticks: current_offset_ticks,
                            fade_in_ticks: fi,
                            fade_out_ticks: fo,
                            payload: BakedClipPayload::Audio {
                                asset_id: *asset_id,
                                clip_name: clip_name.clone(),
                                source_offset_frames: current_offset_frames,
                                gain_db: *gain_db,
                                fade_curve: *fade_curve,
                                stretch_mode: *stretch_mode,
                                stretch_ratio_milli: *stretch_ratio_milli,
                                source_bpm_milli: *source_bpm_milli,
                            },
                        });

                        cursor_tick = cursor_tick
                            .checked_add(slice_len)
                            .ok_or(SessionBridgeError::ArithmeticOverflow)?;
                        remaining = remaining.saturating_sub(slice_len);
                        current_offset_frames = *loop_start_frames;
                        current_offset_ticks = 0;
                        slice_idx = slice_idx.saturating_add(1);
                    }
                } else {
                    let duration = TickDuration::new(duration_ticks)?;
                    let (fi, fo) =
                        clamp_crossfade_pair(seg.fade_in_ticks, seg.fade_out_ticks, duration_ticks);
                    clips.push(BakedArrangementClip {
                        track_id: seg.track_id,
                        scene_index: seg.scene_index,
                        slice_index: 0,
                        start: seg.start_tick,
                        duration,
                        source_offset_ticks: seg.source_offset_ticks,
                        fade_in_ticks: fi,
                        fade_out_ticks: fo,
                        payload: BakedClipPayload::Audio {
                            asset_id: *asset_id,
                            clip_name: clip_name.clone(),
                            source_offset_frames: seg.source_offset_frames,
                            gain_db: *gain_db,
                            fade_curve: *fade_curve,
                            stretch_mode: *stretch_mode,
                            stretch_ratio_milli: *stretch_ratio_milli,
                            source_bpm_milli: *source_bpm_milli,
                        },
                    });
                }
            }
            None => {
                let duration = TickDuration::new(duration_ticks)?;
                clips.push(BakedArrangementClip {
                    track_id: seg.track_id,
                    scene_index: seg.scene_index,
                    slice_index: 0,
                    start: seg.start_tick,
                    duration,
                    source_offset_ticks: seg.source_offset_ticks,
                    fade_in_ticks: seg.fade_in_ticks,
                    fade_out_ticks: seg.fade_out_ticks,
                    payload: BakedClipPayload::Midi {
                        clip_name: format!("Scene {}", seg.scene_index.saturating_add(1)),
                        notes: Vec::new(),
                    },
                });
            }
        }
    }

    clips.sort_by(|a, b| {
        a.track_id
            .cmp(&b.track_id)
            .then_with(|| a.start.cmp(&b.start))
            .then_with(|| a.slice_index.cmp(&b.slice_index))
            .then_with(|| a.scene_index.cmp(&b.scene_index))
    });

    let total_span_ticks = if max_end > min_start {
        max_end.saturating_sub(min_start)
    } else {
        0
    };

    let mut plan = ArrangementBakePlan {
        schema_version: BRIDGE_SCHEMA_VERSION_V1,
        plan_fnv1a_64: 0,
        clear_existing_overlapping_clips: options.clear_existing_overlapping_clips,
        segments,
        clips,
        tempo_changes,
        time_signature_changes,
        affected_tracks,
        total_span_ticks,
    };
    plan.plan_fnv1a_64 = plan.compute_checksum()?;
    Ok(plan)
}

fn bake_midi_loop_slices(
    clips: &mut Vec<BakedArrangementClip>,
    seg: &CapturedClipSegment,
    clip_name: &str,
    loop_start_ticks: u64,
    loop_length_ticks: u64,
    notes: &[MidiNoteTemplate],
) -> Result<(), SessionBridgeError> {
    let total_dur =
        seg.end_tick
            .checked_sub(seg.start_tick)
            .ok_or(SessionBridgeError::InvalidTickRange {
                start: seg.start_tick,
                end: seg.end_tick,
            })?;
    let mut remaining = total_dur;
    let mut cursor_tick = seg.start_tick.get();
    let mut slice_idx = 0u32;
    let mut offset_in_source = seg.source_offset_ticks;

    while remaining > 0 {
        let phase = offset_in_source.saturating_sub(loop_start_ticks) % loop_length_ticks;
        let first_span = loop_length_ticks.saturating_sub(phase).max(1);
        let slice_len = remaining.min(first_span);
        let slice_dur = TickDuration::new(slice_len)?;
        let slice_notes = unfold_midi_notes(
            notes,
            offset_in_source,
            slice_len,
            true,
            loop_start_ticks,
            loop_length_ticks,
        );
        let fi = if slice_idx == 0 {
            seg.fade_in_ticks.min(slice_len)
        } else {
            0
        };
        let fo = if slice_len == remaining {
            seg.fade_out_ticks.min(slice_len.saturating_sub(fi))
        } else {
            0
        };

        clips.push(BakedArrangementClip {
            track_id: seg.track_id,
            scene_index: seg.scene_index,
            slice_index: slice_idx,
            start: Tick::new(cursor_tick),
            duration: slice_dur,
            source_offset_ticks: offset_in_source,
            fade_in_ticks: fi,
            fade_out_ticks: fo,
            payload: BakedClipPayload::Midi {
                clip_name: clip_name.to_owned(),
                notes: slice_notes,
            },
        });

        cursor_tick = cursor_tick
            .checked_add(slice_len)
            .ok_or(SessionBridgeError::ArithmeticOverflow)?;
        remaining = remaining.saturating_sub(slice_len);
        offset_in_source = loop_start_ticks;
        slice_idx = slice_idx.saturating_add(1);
    }

    Ok(())
}

fn unfold_midi_notes(
    source_notes: &[MidiNoteTemplate],
    source_offset_ticks: u64,
    target_duration_ticks: u64,
    loop_enabled: bool,
    loop_start_ticks: u64,
    loop_length_ticks: u64,
) -> Vec<MidiNoteTemplate> {
    let mut out = Vec::new();
    if source_notes.is_empty() || target_duration_ticks == 0 {
        return out;
    }

    if !loop_enabled || loop_length_ticks == 0 {
        for note in source_notes {
            let note_start = note.start_offset.get();
            let note_end = note_start.saturating_add(note.duration.get());
            if note_end <= source_offset_ticks {
                continue;
            }
            let clipped_start = note_start.saturating_sub(source_offset_ticks);
            if clipped_start >= target_duration_ticks {
                continue;
            }
            let trimmed_head = source_offset_ticks.saturating_sub(note_start);
            let remaining_note = note.duration.get().saturating_sub(trimmed_head);
            let max_len = target_duration_ticks.saturating_sub(clipped_start);
            let final_len = remaining_note.min(max_len);
            if let Ok(dur) = TickDuration::new(final_len) {
                out.push(MidiNoteTemplate {
                    start_offset: Tick::new(clipped_start),
                    duration: dur,
                    pitch_raw: note.pitch_raw,
                    velocity_raw: note.velocity_raw,
                });
            }
        }
    } else {
        let phase_start = source_offset_ticks.saturating_sub(loop_start_ticks) % loop_length_ticks;
        let loop_end = loop_start_ticks.saturating_add(loop_length_ticks);
        let mut produced = 0u64;
        let mut cycle_phase = phase_start;

        while produced < target_duration_ticks {
            let cycle_span = loop_length_ticks
                .saturating_sub(cycle_phase)
                .min(target_duration_ticks.saturating_sub(produced));
            let window_start = loop_start_ticks.saturating_add(cycle_phase);
            let window_end = window_start.saturating_add(cycle_span).min(loop_end);

            for note in source_notes {
                let ns = note.start_offset.get();
                if ns < window_start || ns >= window_end {
                    continue;
                }
                let local_start = produced.saturating_add(ns.saturating_sub(window_start));
                if local_start >= target_duration_ticks {
                    continue;
                }
                let max_len = target_duration_ticks
                    .saturating_sub(local_start)
                    .min(window_end.saturating_sub(ns));
                let final_len = note.duration.get().min(max_len);
                if let Ok(dur) = TickDuration::new(final_len) {
                    out.push(MidiNoteTemplate {
                        start_offset: Tick::new(local_start),
                        duration: dur,
                        pitch_raw: note.pitch_raw,
                        velocity_raw: note.velocity_raw,
                    });
                }
            }

            produced = produced.saturating_add(cycle_span);
            cycle_phase = 0;
        }
    }

    out.sort_by(|a, b| {
        a.start_offset
            .cmp(&b.start_offset)
            .then_with(|| a.pitch_raw.cmp(&b.pitch_raw))
            .then_with(|| a.duration.cmp(&b.duration))
            .then_with(|| a.velocity_raw.cmp(&b.velocity_raw))
    });
    out
}

pub fn apply_arrangement_bake_plan(
    project: &mut Project,
    plan: &ArrangementBakePlan,
) -> Result<ArrangementBakeReceipt, SessionBridgeError> {
    for track_id in &plan.affected_tracks {
        if !project.tracks.contains_key(track_id) {
            return Err(SessionBridgeError::TrackNotFound(*track_id));
        }
    }
    for clip in &plan.clips {
        if !project.tracks.contains_key(&clip.track_id) {
            return Err(SessionBridgeError::TrackNotFound(clip.track_id));
        }
        let _ = TickRange::from_start_and_duration(clip.start, clip.duration)?;
        if clip.fade_in_ticks.saturating_add(clip.fade_out_ticks) > clip.duration.get() {
            return Err(SessionBridgeError::InvalidCrossfadeTicks {
                fade_in_ticks: clip.fade_in_ticks,
                fade_out_ticks: clip.fade_out_ticks,
                duration_ticks: clip.duration.get(),
            });
        }
        match &clip.payload {
            BakedClipPayload::Midi { clip_name, notes } => {
                let _ = NonEmptyString::new(clip_name.clone())?;
                for note in notes {
                    let _ = MidiPitch::new(note.pitch_raw)?;
                    let _ = MidiVelocity::new(note.velocity_raw)?;
                }
            }
            BakedClipPayload::Audio {
                asset_id,
                clip_name,
                source_offset_frames,
                ..
            } => {
                let _ = NonEmptyString::new(clip_name.clone())?;
                let asset = project
                    .audio_assets
                    .get(asset_id)
                    .ok_or(SessionBridgeError::AudioAssetNotFound(*asset_id))?;
                if *source_offset_frames >= asset.frame_count {
                    return Err(SessionBridgeError::AudioSourceOffsetOutOfBounds {
                        asset_id: *asset_id,
                        source_offset_frames: *source_offset_frames,
                        frame_count: asset.frame_count,
                    });
                }
            }
        }
    }

    let before_revision = project.revision;
    let after_revision = before_revision.next()?;
    let before_id_allocator = project.id_allocator.clone();

    let mut staged_allocator = project.id_allocator.clone();
    let mut staged_midi: Vec<(TrackId, MidiClip)> = Vec::new();
    let mut staged_audio: Vec<(TrackId, AudioClip)> = Vec::new();

    for clip in &plan.clips {
        match &clip.payload {
            BakedClipPayload::Midi { clip_name, notes } => {
                let clip_id = staged_allocator.allocate_clip()?;
                let name = NonEmptyString::new(clip_name.clone())?;
                let mut note_map = BTreeMap::new();
                for n in notes {
                    let note_id = staged_allocator.allocate_note()?;
                    let pitch = MidiPitch::new(n.pitch_raw)?;
                    let velocity = MidiVelocity::new(n.velocity_raw)?;
                    note_map.insert(
                        note_id,
                        MidiNote {
                            id: note_id,
                            start_offset: n.start_offset,
                            duration: n.duration,
                            pitch,
                            velocity,
                            extra_fields: BTreeMap::new(),
                        },
                    );
                }
                staged_midi.push((
                    clip.track_id,
                    MidiClip {
                        id: clip_id,
                        name,
                        start: clip.start,
                        duration: clip.duration,
                        notes: note_map,
                        extra_fields: BTreeMap::new(),
                    },
                ));
            }
            BakedClipPayload::Audio {
                asset_id,
                clip_name,
                source_offset_frames,
                gain_db,
                fade_curve,
                stretch_mode,
                stretch_ratio_milli,
                source_bpm_milli,
            } => {
                let audio_clip_id = staged_allocator.allocate_audio_clip()?;
                let name = NonEmptyString::new(clip_name.clone())?;
                staged_audio.push((
                    clip.track_id,
                    AudioClip {
                        id: audio_clip_id,
                        asset_id: *asset_id,
                        name,
                        start: clip.start,
                        duration: clip.duration,
                        source_offset_frames: *source_offset_frames,
                        gain_db: *gain_db,
                        fade_in_ticks: clip.fade_in_ticks,
                        fade_out_ticks: clip.fade_out_ticks,
                        fade_curve: *fade_curve,
                        muted: false,
                        stretch_mode: *stretch_mode,
                        stretch_ratio_milli: *stretch_ratio_milli,
                        source_bpm_milli: *source_bpm_milli,
                        extra_fields: BTreeMap::new(),
                    },
                ));
            }
        }
    }

    let mut track_deltas: BTreeMap<TrackId, TrackBakeRollbackDelta> = BTreeMap::new();
    for track_id in &plan.affected_tracks {
        track_deltas.insert(
            *track_id,
            TrackBakeRollbackDelta {
                track_id: *track_id,
                added_midi_clip_ids: Vec::new(),
                added_audio_clip_ids: Vec::new(),
                removed_midi_clips: BTreeMap::new(),
                removed_audio_clips: BTreeMap::new(),
            },
        );
    }

    if plan.clear_existing_overlapping_clips {
        let mut ranges_by_track: BTreeMap<TrackId, Vec<TickRange>> = BTreeMap::new();
        for clip in &plan.clips {
            if let Ok(range) = TickRange::from_start_and_duration(clip.start, clip.duration) {
                ranges_by_track
                    .entry(clip.track_id)
                    .or_default()
                    .push(range);
            }
        }
        for (track_id, ranges) in ranges_by_track {
            if let Some(track) = project.tracks.get_mut(&track_id) {
                let delta =
                    track_deltas
                        .entry(track_id)
                        .or_insert_with(|| TrackBakeRollbackDelta {
                            track_id,
                            added_midi_clip_ids: Vec::new(),
                            added_audio_clip_ids: Vec::new(),
                            removed_midi_clips: BTreeMap::new(),
                            removed_audio_clips: BTreeMap::new(),
                        });

                let midi_to_remove: Vec<ClipId> = track
                    .clips
                    .iter()
                    .filter_map(|(cid, c)| {
                        let c_range = c.tick_range().ok()?;
                        ranges.iter().any(|r| r.overlaps(c_range)).then_some(*cid)
                    })
                    .collect();
                for cid in midi_to_remove {
                    if let Some(removed) = track.clips.remove(&cid) {
                        delta.removed_midi_clips.insert(cid, removed);
                    }
                }

                let audio_to_remove: Vec<AudioClipId> = track
                    .audio_clips
                    .iter()
                    .filter_map(|(aid, c)| {
                        let c_range = c.tick_range().ok()?;
                        ranges.iter().any(|r| r.overlaps(c_range)).then_some(*aid)
                    })
                    .collect();
                for aid in audio_to_remove {
                    if let Some(removed) = track.audio_clips.remove(&aid) {
                        delta.removed_audio_clips.insert(aid, removed);
                    }
                }
            }
        }
    }

    for (track_id, midi_clip) in staged_midi {
        let cid = midi_clip.id;
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.clips.insert(cid, midi_clip);
        }
        if let Some(delta) = track_deltas.get_mut(&track_id) {
            delta.added_midi_clip_ids.push(cid);
        }
    }

    for (track_id, audio_clip) in staged_audio {
        let aid = audio_clip.id;
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.audio_clips.insert(aid, audio_clip);
        }
        if let Some(delta) = track_deltas.get_mut(&track_id) {
            delta.added_audio_clip_ids.push(aid);
        }
    }

    project.id_allocator = staged_allocator;
    project.revision = after_revision;

    let mut receipt = ArrangementBakeReceipt {
        schema_version: BRIDGE_SCHEMA_VERSION_V1,
        plan_fnv1a_64: plan.plan_fnv1a_64,
        before_revision,
        after_revision,
        before_id_allocator,
        track_deltas,
        receipt_fnv1a_64: 0,
    };
    receipt.receipt_fnv1a_64 = receipt.compute_checksum()?;
    Ok(receipt)
}

pub fn rollback_arrangement_bake(
    project: &mut Project,
    receipt: &ArrangementBakeReceipt,
) -> Result<(), SessionBridgeError> {
    let actual_checksum = receipt.compute_checksum()?;
    if actual_checksum != receipt.receipt_fnv1a_64 {
        return Err(SessionBridgeError::ReceiptChecksumMismatch {
            expected: receipt.receipt_fnv1a_64,
            actual: actual_checksum,
        });
    }
    if project.revision != receipt.after_revision {
        return Err(SessionBridgeError::ReceiptProjectRevisionMismatch {
            expected: receipt.after_revision,
            actual: project.revision,
        });
    }

    for (track_id, delta) in &receipt.track_deltas {
        let track = project
            .tracks
            .get(track_id)
            .ok_or(SessionBridgeError::ReceiptTrackMissing(*track_id))?;
        for cid in &delta.added_midi_clip_ids {
            if !track.clips.contains_key(cid) {
                return Err(SessionBridgeError::ReceiptClipMissing {
                    track_id: *track_id,
                    clip_id: cid.get(),
                });
            }
        }
        for aid in &delta.added_audio_clip_ids {
            if !track.audio_clips.contains_key(aid) {
                return Err(SessionBridgeError::ReceiptClipMissing {
                    track_id: *track_id,
                    clip_id: aid.get(),
                });
            }
        }
    }

    for (track_id, delta) in &receipt.track_deltas {
        if let Some(track) = project.tracks.get_mut(track_id) {
            for cid in &delta.added_midi_clip_ids {
                let _ = track.clips.remove(cid);
            }
            for aid in &delta.added_audio_clip_ids {
                let _ = track.audio_clips.remove(aid);
            }
            for (cid, restored) in &delta.removed_midi_clips {
                track.clips.insert(*cid, restored.clone());
            }
            for (aid, restored) in &delta.removed_audio_clips {
                track.audio_clips.insert(*aid, restored.clone());
            }
        }
    }

    project.id_allocator = receipt.before_id_allocator.clone();
    project.revision = receipt.before_revision;
    Ok(())
}
