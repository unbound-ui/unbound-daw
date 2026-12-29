use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audio_clip::{AudioClip, AudioFadeCurve};
use crate::id::{AudioAssetId, AudioClipId, ClipId, TrackId};
use crate::model::{GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Project};
use crate::patch::NonEmptyString;
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{BpmMilli, RoundingMode, SampleRate, Tick, TickDuration};

use super::engine::SessionEvent;
use super::error::SessionLauncherError;
use super::types::{SceneId, SessionDocument, SlotClipRef, SlotClipSource};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedPerformanceSegment {
    pub track_id: TrackId,
    pub scene_id: SceneId,
    pub clip: SlotClipRef,
    pub start_tick: Tick,
    pub end_tick: Tick,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedMidiNote {
    pub start_offset: Tick,
    pub duration: TickDuration,
    pub pitch: MidiPitch,
    pub velocity: MidiVelocity,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedMidiClip {
    pub track_id: TrackId,
    pub name: NonEmptyString,
    pub start: Tick,
    pub duration: TickDuration,
    pub source_offset_ticks: u64,
    pub loop_iteration: u32,
    pub notes: Vec<PlannedMidiNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedAudioClip {
    pub track_id: TrackId,
    pub asset_id: AudioAssetId,
    pub name: NonEmptyString,
    pub start: Tick,
    pub duration: TickDuration,
    pub source_offset_frames: u64,
    pub source_offset_ticks: u64,
    pub loop_iteration: u32,
    pub gain_db: GainDb,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub fade_curve: AudioFadeCurve,
    pub muted: bool,
    pub stretch_mode: AudioStretchMode,
    pub stretch_ratio_milli: StretchRatioMilli,
    pub source_bpm_milli: Option<BpmMilli>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ArrangementWritePlan {
    pub midi_clips: Vec<PlannedMidiClip>,
    pub audio_clips: Vec<PlannedAudioClip>,
}

impl ArrangementWritePlan {
    pub fn is_empty(&self) -> bool {
        self.midi_clips.is_empty() && self.audio_clips.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ArrangementCommitReceipt {
    pub created_midi_clips: Vec<(TrackId, ClipId)>,
    pub created_audio_clips: Vec<(TrackId, AudioClipId)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveTake {
    scene_id: SceneId,
    clip: SlotClipRef,
    start_tick: Tick,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionToArrangementRecorder {
    recording: bool,
    start_tick: Option<Tick>,
    active_takes: BTreeMap<TrackId, ActiveTake>,
    segments: Vec<RecordedPerformanceSegment>,
}

impl SessionToArrangementRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn is_recording(&self) -> bool {
        self.recording
    }

    pub const fn start_tick(&self) -> Option<Tick> {
        self.start_tick
    }

    pub fn segments(&self) -> &[RecordedPerformanceSegment] {
        &self.segments
    }

    pub fn start_recording(
        &mut self,
        start_tick: Tick,
        doc: &SessionDocument,
    ) -> Result<SessionEvent, SessionLauncherError> {
        if self.recording {
            return Err(SessionLauncherError::RecorderAlreadyActive);
        }
        self.recording = true;
        self.start_tick = Some(start_tick);
        self.active_takes.clear();
        self.segments.clear();

        for (&track_id, state) in &doc.track_states {
            if let Some(scene_id) = state.active_scene_id
                && let Some(clip) = doc
                    .slot(track_id, scene_id)
                    .and_then(|slot| slot.clip.clone())
            {
                self.active_takes.insert(
                    track_id,
                    ActiveTake {
                        scene_id,
                        clip,
                        start_tick,
                    },
                );
            }
        }

        Ok(SessionEvent::RecordingStarted { start_tick })
    }

    pub fn record_events(&mut self, events: &[SessionEvent], doc: &SessionDocument) {
        if !self.recording {
            return;
        }
        for event in events {
            match event {
                SessionEvent::SlotStopped { track_id, tick, .. } => {
                    self.close_active_take(*track_id, *tick);
                }
                SessionEvent::SlotLaunched {
                    track_id,
                    scene_id,
                    tick,
                    ..
                } => {
                    self.close_active_take(*track_id, *tick);
                    if let Some(clip) = doc
                        .slot(*track_id, *scene_id)
                        .and_then(|slot| slot.clip.clone())
                    {
                        self.active_takes.insert(
                            *track_id,
                            ActiveTake {
                                scene_id: *scene_id,
                                clip,
                                start_tick: *tick,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
    }

    pub fn stop_recording(&mut self, end_tick: Tick) -> Result<SessionEvent, SessionLauncherError> {
        if !self.recording {
            return Err(SessionLauncherError::RecorderNotActive);
        }
        if let Some(start) = self.start_tick
            && end_tick < start
        {
            return Err(SessionLauncherError::InvalidRecordingRange {
                start_tick: start.get(),
                end_tick: end_tick.get(),
            });
        }

        let tracks: Vec<TrackId> = self.active_takes.keys().copied().collect();
        for track_id in tracks {
            self.close_active_take(track_id, end_tick);
        }
        self.recording = false;

        Ok(SessionEvent::RecordingStopped {
            end_tick,
            captured_segments: self.segments.len(),
        })
    }

    pub fn build_materialization_plan(
        &self,
        project: &Project,
    ) -> Result<ArrangementWritePlan, SessionLauncherError> {
        let tempo_map = project.effective_tempo_map();
        let mut plan = ArrangementWritePlan::default();

        for segment in &self.segments {
            let track = project
                .tracks
                .get(&segment.track_id)
                .ok_or(SessionLauncherError::TrackNotFound(segment.track_id))?;
            segment.clip.validate()?;
            let windows = expand_segment_windows(segment)?;

            match segment.clip.source {
                SlotClipSource::Midi { clip_id } => {
                    let source_clip = track.clips.get(&clip_id).ok_or(
                        SessionLauncherError::MidiClipNotFound {
                            track_id: segment.track_id,
                            clip_id,
                        },
                    )?;
                    for window in windows {
                        let notes = slice_midi_notes(
                            source_clip,
                            window.source_offset_ticks,
                            window.duration.get(),
                        )?;
                        plan.midi_clips.push(PlannedMidiClip {
                            track_id: segment.track_id,
                            name: segment.clip.name.clone(),
                            start: window.arrangement_start,
                            duration: window.duration,
                            source_offset_ticks: window.source_offset_ticks,
                            loop_iteration: window.loop_iteration,
                            notes,
                        });
                    }
                }
                SlotClipSource::Audio { clip_id, asset_id } => {
                    let source_clip = track.audio_clips.get(&clip_id).ok_or(
                        SessionLauncherError::AudioClipNotFound {
                            track_id: segment.track_id,
                            clip_id,
                        },
                    )?;
                    let asset = project
                        .audio_assets
                        .get(&asset_id)
                        .ok_or(SessionLauncherError::AudioAssetNotFound(asset_id))?;
                    let sample_rate = SampleRate::new(asset.sample_rate_hz)?;

                    for window in windows {
                        let offset_frames = tempo_map
                            .tick_to_sample(
                                Tick::new(window.source_offset_ticks),
                                sample_rate,
                                RoundingMode::Nearest,
                            )?
                            .get();
                        let combined_offset_frames = source_clip
                            .source_offset_frames
                            .checked_add(offset_frames)
                            .ok_or(SessionLauncherError::TickOverflow)?;
                        plan.audio_clips.push(PlannedAudioClip {
                            track_id: segment.track_id,
                            asset_id,
                            name: segment.clip.name.clone(),
                            start: window.arrangement_start,
                            duration: window.duration,
                            source_offset_frames: combined_offset_frames,
                            source_offset_ticks: window.source_offset_ticks,
                            loop_iteration: window.loop_iteration,
                            gain_db: source_clip.gain_db,
                            fade_in_ticks: source_clip.fade_in_ticks,
                            fade_out_ticks: source_clip.fade_out_ticks,
                            fade_curve: source_clip.fade_curve,
                            muted: source_clip.muted,
                            stretch_mode: source_clip.stretch_mode,
                            stretch_ratio_milli: source_clip.stretch_ratio_milli,
                            source_bpm_milli: source_clip.source_bpm_milli,
                        });
                    }
                }
            }
        }

        Ok(plan)
    }

    fn close_active_take(&mut self, track_id: TrackId, end_tick: Tick) {
        if let Some(take) = self.active_takes.remove(&track_id)
            && end_tick > take.start_tick
        {
            self.segments.push(RecordedPerformanceSegment {
                track_id,
                scene_id: take.scene_id,
                clip: take.clip,
                start_tick: take.start_tick,
                end_tick,
            });
        }
    }
}

pub fn apply_write_plan(
    project: &mut Project,
    plan: &ArrangementWritePlan,
) -> Result<ArrangementCommitReceipt, SessionLauncherError> {
    for planned in &plan.midi_clips {
        if !project.tracks.contains_key(&planned.track_id) {
            return Err(SessionLauncherError::TrackNotFound(planned.track_id));
        }
    }
    for planned in &plan.audio_clips {
        if !project.tracks.contains_key(&planned.track_id) {
            return Err(SessionLauncherError::TrackNotFound(planned.track_id));
        }
        if !project.audio_assets.contains_key(&planned.asset_id) {
            return Err(SessionLauncherError::AudioAssetNotFound(planned.asset_id));
        }
    }

    let mut receipt = ArrangementCommitReceipt::default();

    for planned in &plan.midi_clips {
        let clip_id = project.id_allocator.allocate_clip()?;
        let mut notes = BTreeMap::new();
        for planned_note in &planned.notes {
            let note_id = project.id_allocator.allocate_note()?;
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: planned_note.start_offset,
                    duration: planned_note.duration,
                    pitch: planned_note.pitch,
                    velocity: planned_note.velocity,
                    extra_fields: planned_note.extra_fields.clone(),
                },
            );
        }
        let clip = MidiClip {
            id: clip_id,
            name: planned.name.clone(),
            start: planned.start,
            duration: planned.duration,
            notes,
            extra_fields: BTreeMap::new(),
        };
        if let Some(track) = project.tracks.get_mut(&planned.track_id) {
            track.clips.insert(clip_id, clip);
            receipt.created_midi_clips.push((planned.track_id, clip_id));
        }
    }

    for planned in &plan.audio_clips {
        let audio_clip_id = project.id_allocator.allocate_audio_clip()?;
        let clip = AudioClip {
            id: audio_clip_id,
            asset_id: planned.asset_id,
            name: planned.name.clone(),
            start: planned.start,
            duration: planned.duration,
            source_offset_frames: planned.source_offset_frames,
            gain_db: planned.gain_db,
            fade_in_ticks: planned.fade_in_ticks,
            fade_out_ticks: planned.fade_out_ticks,
            fade_curve: planned.fade_curve,
            muted: planned.muted,
            stretch_mode: planned.stretch_mode,
            stretch_ratio_milli: planned.stretch_ratio_milli,
            source_bpm_milli: planned.source_bpm_milli,
            extra_fields: BTreeMap::new(),
        };
        if let Some(track) = project.tracks.get_mut(&planned.track_id) {
            track.audio_clips.insert(audio_clip_id, clip);
            receipt
                .created_audio_clips
                .push((planned.track_id, audio_clip_id));
        }
    }

    Ok(receipt)
}

pub fn revert_write_plan(
    project: &mut Project,
    receipt: &ArrangementCommitReceipt,
) -> Result<(), SessionLauncherError> {
    for &(track_id, clip_id) in &receipt.created_midi_clips {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.clips.remove(&clip_id);
        }
    }
    for &(track_id, audio_clip_id) in &receipt.created_audio_clips {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.audio_clips.remove(&audio_clip_id);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct ExpandedClipWindow {
    arrangement_start: Tick,
    duration: TickDuration,
    source_offset_ticks: u64,
    loop_iteration: u32,
}

fn expand_segment_windows(
    segment: &RecordedPerformanceSegment,
) -> Result<Vec<ExpandedClipWindow>, SessionLauncherError> {
    let total_ticks = segment
        .end_tick
        .get()
        .saturating_sub(segment.start_tick.get());
    if total_ticks == 0 {
        return Ok(Vec::new());
    }

    let clip = &segment.clip;
    if !clip.loop_enabled {
        let available = clip
            .length_ticks
            .get()
            .saturating_sub(clip.start_offset_ticks);
        let written = total_ticks.min(available);
        if written == 0 {
            return Ok(Vec::new());
        }
        return Ok(vec![ExpandedClipWindow {
            arrangement_start: segment.start_tick,
            duration: TickDuration::new(written)?,
            source_offset_ticks: clip.start_offset_ticks,
            loop_iteration: 0,
        }]);
    }

    let loop_start = clip.loop_start_ticks;
    let loop_len = clip.loop_length_ticks.get();
    let loop_end = loop_start
        .checked_add(loop_len)
        .ok_or(SessionLauncherError::TickOverflow)?;

    let mut windows = Vec::new();
    let mut cursor = segment.start_tick.get();
    let end_limit = segment.end_tick.get();
    let mut iteration: u32 = 0;

    while cursor < end_limit {
        let remaining = end_limit - cursor;
        let (src_offset, max_chunk) = if iteration == 0 {
            let first_end = if clip.start_offset_ticks < loop_end {
                loop_end
            } else {
                clip.length_ticks.get()
            };
            let first_len = first_end.saturating_sub(clip.start_offset_ticks);
            (clip.start_offset_ticks, first_len.max(1))
        } else {
            (loop_start, loop_len)
        };

        let chunk = remaining.min(max_chunk);
        windows.push(ExpandedClipWindow {
            arrangement_start: Tick::new(cursor),
            duration: TickDuration::new(chunk)?,
            source_offset_ticks: src_offset,
            loop_iteration: iteration,
        });
        cursor = cursor
            .checked_add(chunk)
            .ok_or(SessionLauncherError::TickOverflow)?;
        iteration = iteration.saturating_add(1);
    }

    Ok(windows)
}

fn slice_midi_notes(
    source_clip: &MidiClip,
    window_start: u64,
    window_len: u64,
) -> Result<Vec<PlannedMidiNote>, SessionLauncherError> {
    let window_end = window_start
        .checked_add(window_len)
        .ok_or(SessionLauncherError::TickOverflow)?;
    let mut sliced = Vec::new();

    for note in source_clip.notes.values() {
        let note_start = note.start_offset.get();
        if note_start < window_start || note_start >= window_end {
            continue;
        }
        let note_end = note_start
            .checked_add(note.duration.get())
            .ok_or(SessionLauncherError::TickOverflow)?;
        let clipped_end = note_end.min(window_end);
        let clipped_duration = clipped_end.saturating_sub(note_start);
        if clipped_duration == 0 {
            continue;
        }
        sliced.push(PlannedMidiNote {
            start_offset: Tick::new(note_start - window_start),
            duration: TickDuration::new(clipped_duration)?,
            pitch: note.pitch,
            velocity: note.velocity,
            extra_fields: note.extra_fields.clone(),
        });
    }

    Ok(sliced)
}
