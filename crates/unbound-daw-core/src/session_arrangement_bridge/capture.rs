use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::timebase::{BpmMilli, SampleFrame, SampleRate, Tick, TimeSignature};

use super::dto::{BRIDGE_SCHEMA_VERSION_V1, SlotCatalog, SlotCoordinate};
use super::error::SessionBridgeError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CapturedEventKind {
    SlotLaunch {
        track_id: TrackId,
        scene_index: u16,
        legato: bool,
        source_offset_ticks: u64,
        source_offset_frames: u64,
    },
    SlotStop {
        track_id: TrackId,
    },
    LegatoTransition {
        track_id: TrackId,
        from_scene_index: u16,
        to_scene_index: u16,
        phase_offset_ticks: u64,
        phase_offset_frames: u64,
    },
    SceneLaunch {
        scene_index: u16,
        track_slots: BTreeMap<TrackId, Option<u16>>,
    },
    TempoChange {
        bpm_milli: BpmMilli,
    },
    TimeSignatureChange {
        time_signature: TimeSignature,
    },
    StopAll,
}

impl CapturedEventKind {
    const fn sort_priority(&self) -> u8 {
        match self {
            Self::TempoChange { .. } => 0,
            Self::TimeSignatureChange { .. } => 1,
            Self::StopAll => 2,
            Self::SlotStop { .. } => 3,
            Self::SceneLaunch { .. } => 4,
            Self::SlotLaunch { .. } => 5,
            Self::LegatoTransition { .. } => 6,
        }
    }

    const fn dedup_track_key(&self) -> Option<TrackId> {
        match self {
            Self::SlotLaunch { track_id, .. }
            | Self::SlotStop { track_id }
            | Self::LegatoTransition { track_id, .. } => Some(*track_id),
            Self::SceneLaunch { .. }
            | Self::TempoChange { .. }
            | Self::TimeSignatureChange { .. }
            | Self::StopAll => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedPerformanceEvent {
    pub sequence: u64,
    pub tick: Tick,
    pub sample_frame: SampleFrame,
    pub kind: CapturedEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CaptureNormalizationReport {
    pub reordered_events: usize,
    pub deduplicated_same_tick_events: usize,
    pub clamped_sample_frames: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveCaptureStream {
    pub schema_version: u32,
    pub sample_rate: SampleRate,
    pub initial_bpm_milli: BpmMilli,
    pub initial_time_signature: TimeSignature,
    pub capture_end_tick: Option<Tick>,
    pub events: Vec<CapturedPerformanceEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedClipSegment {
    pub track_id: TrackId,
    pub scene_index: u16,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub start_sample: SampleFrame,
    pub end_sample: SampleFrame,
    pub source_offset_ticks: u64,
    pub source_offset_frames: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub legato_entry: bool,
    pub legato_exit: bool,
    pub segment_index: u32,
}

#[derive(Debug, Clone, Copy)]
struct ActiveSlotRun {
    scene_index: u16,
    start_tick: Tick,
    start_sample: SampleFrame,
    source_offset_ticks: u64,
    source_offset_frames: u64,
    fade_in_ticks: u64,
    legato_entry: bool,
}

impl LiveCaptureStream {
    pub fn new(
        sample_rate: SampleRate,
        initial_bpm_milli: BpmMilli,
        initial_time_signature: TimeSignature,
    ) -> Self {
        Self {
            schema_version: BRIDGE_SCHEMA_VERSION_V1,
            sample_rate,
            initial_bpm_milli,
            initial_time_signature,
            capture_end_tick: None,
            events: Vec::new(),
        }
    }

    pub fn set_capture_end_tick(&mut self, end_tick: Tick) {
        self.capture_end_tick = Some(end_tick);
    }

    pub fn push_event(
        &mut self,
        tick: Tick,
        sample_frame: SampleFrame,
        kind: CapturedEventKind,
    ) -> Result<u64, SessionBridgeError> {
        if let Some(last) = self.events.last() {
            if tick < last.tick {
                return Err(SessionBridgeError::NonMonotonicTimestamp {
                    index: self.events.len(),
                    previous_tick: last.tick,
                    current_tick: tick,
                });
            }
            if sample_frame < last.sample_frame {
                return Err(SessionBridgeError::NonMonotonicSampleFrame {
                    index: self.events.len(),
                    previous_sample: last.sample_frame,
                    current_sample: sample_frame,
                });
            }
        }
        let sequence = self.events.len() as u64;
        self.events.push(CapturedPerformanceEvent {
            sequence,
            tick,
            sample_frame,
            kind,
        });
        Ok(sequence)
    }

    pub fn push_raw_event(
        &mut self,
        tick: Tick,
        sample_frame: SampleFrame,
        kind: CapturedEventKind,
    ) -> u64 {
        let sequence = self.events.len() as u64;
        self.events.push(CapturedPerformanceEvent {
            sequence,
            tick,
            sample_frame,
            kind,
        });
        sequence
    }

    pub fn validate_monotonic(&self) -> Result<(), SessionBridgeError> {
        let mut prev_tick: Option<Tick> = None;
        let mut prev_sample: Option<SampleFrame> = None;
        for (index, event) in self.events.iter().enumerate() {
            if let Some(pt) = prev_tick
                && event.tick < pt
            {
                return Err(SessionBridgeError::NonMonotonicTimestamp {
                    index,
                    previous_tick: pt,
                    current_tick: event.tick,
                });
            }
            if let Some(ps) = prev_sample
                && event.sample_frame < ps
            {
                return Err(SessionBridgeError::NonMonotonicSampleFrame {
                    index,
                    previous_sample: ps,
                    current_sample: event.sample_frame,
                });
            }
            prev_tick = Some(event.tick);
            prev_sample = Some(event.sample_frame);
        }
        Ok(())
    }

    pub fn normalize(&self) -> (Self, CaptureNormalizationReport) {
        let mut indexed: Vec<(usize, CapturedPerformanceEvent)> =
            self.events.iter().cloned().enumerate().collect();
        indexed.sort_by(|a, b| {
            a.1.tick
                .cmp(&b.1.tick)
                .then_with(|| a.1.kind.sort_priority().cmp(&b.1.kind.sort_priority()))
                .then_with(|| a.1.sample_frame.cmp(&b.1.sample_frame))
                .then_with(|| a.1.sequence.cmp(&b.1.sequence))
                .then_with(|| a.0.cmp(&b.0))
        });

        let mut report = CaptureNormalizationReport::default();
        for (new_pos, (orig_pos, _)) in indexed.iter().enumerate() {
            if new_pos != *orig_pos {
                report.reordered_events += 1;
            }
        }

        let mut deduped: Vec<CapturedPerformanceEvent> = Vec::with_capacity(indexed.len());
        let mut i = 0usize;
        while i < indexed.len() {
            let group_tick = indexed[i].1.tick;
            let mut j = i;
            while j < indexed.len() && indexed[j].1.tick == group_tick {
                j += 1;
            }

            let mut last_track_event: BTreeMap<TrackId, usize> = BTreeMap::new();
            let mut last_tempo_event: Option<usize> = None;
            let mut last_sig_event: Option<usize> = None;
            for (offset, (_, ev)) in indexed[i..j].iter().enumerate() {
                if let Some(tid) = ev.kind.dedup_track_key() {
                    last_track_event.insert(tid, offset);
                } else if matches!(ev.kind, CapturedEventKind::TempoChange { .. }) {
                    last_tempo_event = Some(offset);
                } else if matches!(ev.kind, CapturedEventKind::TimeSignatureChange { .. }) {
                    last_sig_event = Some(offset);
                }
            }

            for (offset, (_, ev)) in indexed[i..j].iter().enumerate() {
                let keep = if let Some(tid) = ev.kind.dedup_track_key() {
                    last_track_event.get(&tid).copied() == Some(offset)
                } else if matches!(ev.kind, CapturedEventKind::TempoChange { .. }) {
                    last_tempo_event == Some(offset)
                } else if matches!(ev.kind, CapturedEventKind::TimeSignatureChange { .. }) {
                    last_sig_event == Some(offset)
                } else {
                    true
                };
                if keep {
                    deduped.push(ev.clone());
                } else {
                    report.deduplicated_same_tick_events += 1;
                }
            }

            i = j;
        }

        let mut max_sample = SampleFrame::ZERO;
        for (seq, event) in deduped.iter_mut().enumerate() {
            event.sequence = seq as u64;
            if event.sample_frame < max_sample {
                event.sample_frame = max_sample;
                report.clamped_sample_frames += 1;
            } else {
                max_sample = event.sample_frame;
            }
        }

        let normalized = Self {
            schema_version: self.schema_version,
            sample_rate: self.sample_rate,
            initial_bpm_milli: self.initial_bpm_milli,
            initial_time_signature: self.initial_time_signature,
            capture_end_tick: self.capture_end_tick,
            events: deduped,
        };
        (normalized, report)
    }

    pub fn extract_segments(
        &self,
        catalog: &SlotCatalog,
        default_crossfade_ticks: u64,
        fallback_tail_ticks: u64,
    ) -> Result<Vec<CapturedClipSegment>, SessionBridgeError> {
        let (normalized, _) = self.normalize();
        if normalized.events.is_empty() {
            return Ok(Vec::new());
        }

        let mut active_by_track: BTreeMap<TrackId, ActiveSlotRun> = BTreeMap::new();
        let mut raw_segments: Vec<CapturedClipSegment> = Vec::new();
        let mut last_tick = Tick::ZERO;
        let mut last_sample = SampleFrame::ZERO;

        for event in &normalized.events {
            last_tick = event.tick;
            last_sample = event.sample_frame;

            match &event.kind {
                CapturedEventKind::SlotLaunch {
                    track_id,
                    scene_index,
                    legato,
                    source_offset_ticks,
                    source_offset_frames,
                } => {
                    let prev = active_by_track.remove(track_id);
                    let mut computed_offset_ticks = *source_offset_ticks;
                    let mut computed_offset_frames = *source_offset_frames;
                    let mut fade_in = 0u64;

                    if let Some(prev_run) = prev {
                        let is_legato = *legato;
                        if is_legato {
                            let elapsed_ticks =
                                event.tick.get().saturating_sub(prev_run.start_tick.get());
                            let elapsed_frames = event
                                .sample_frame
                                .get()
                                .saturating_sub(prev_run.start_sample.get());
                            let target_coord = SlotCoordinate::new(*track_id, *scene_index);
                            if let Some(src) = catalog.get(target_coord) {
                                let loop_len_ticks = src.loop_length_ticks();
                                if loop_len_ticks > 0 {
                                    let phase = u128::from(prev_run.source_offset_ticks)
                                        .saturating_add(u128::from(elapsed_ticks))
                                        % u128::from(loop_len_ticks);
                                    computed_offset_ticks =
                                        src.loop_start_ticks().saturating_add(phase as u64);
                                }
                                let loop_len_frames = src.loop_length_frames();
                                if loop_len_frames > 0 {
                                    let phase_f = u128::from(prev_run.source_offset_frames)
                                        .saturating_add(u128::from(elapsed_frames))
                                        % u128::from(loop_len_frames);
                                    computed_offset_frames =
                                        src.loop_start_frames().saturating_add(phase_f as u64);
                                }
                            }
                            fade_in = default_crossfade_ticks;
                        }
                        let fade_out = if is_legato {
                            default_crossfade_ticks
                        } else {
                            0
                        };
                        close_run(
                            &mut raw_segments,
                            *track_id,
                            prev_run,
                            event.tick,
                            event.sample_frame,
                            fade_out,
                            is_legato,
                        );
                    }

                    active_by_track.insert(
                        *track_id,
                        ActiveSlotRun {
                            scene_index: *scene_index,
                            start_tick: event.tick,
                            start_sample: event.sample_frame,
                            source_offset_ticks: computed_offset_ticks,
                            source_offset_frames: computed_offset_frames,
                            fade_in_ticks: fade_in,
                            legato_entry: *legato,
                        },
                    );
                }
                CapturedEventKind::LegatoTransition {
                    track_id,
                    from_scene_index: _,
                    to_scene_index,
                    phase_offset_ticks,
                    phase_offset_frames,
                } => {
                    let prev = active_by_track.remove(track_id);
                    let mut computed_offset_ticks = *phase_offset_ticks;
                    let mut computed_offset_frames = *phase_offset_frames;

                    if let Some(prev_run) = prev {
                        if computed_offset_ticks == 0 && computed_offset_frames == 0 {
                            let elapsed_ticks =
                                event.tick.get().saturating_sub(prev_run.start_tick.get());
                            let elapsed_frames = event
                                .sample_frame
                                .get()
                                .saturating_sub(prev_run.start_sample.get());
                            let target_coord = SlotCoordinate::new(*track_id, *to_scene_index);
                            if let Some(src) = catalog.get(target_coord) {
                                let loop_len_ticks = src.loop_length_ticks();
                                if loop_len_ticks > 0 {
                                    let phase = u128::from(prev_run.source_offset_ticks)
                                        .saturating_add(u128::from(elapsed_ticks))
                                        % u128::from(loop_len_ticks);
                                    computed_offset_ticks =
                                        src.loop_start_ticks().saturating_add(phase as u64);
                                }
                                let loop_len_frames = src.loop_length_frames();
                                if loop_len_frames > 0 {
                                    let phase_f = u128::from(prev_run.source_offset_frames)
                                        .saturating_add(u128::from(elapsed_frames))
                                        % u128::from(loop_len_frames);
                                    computed_offset_frames =
                                        src.loop_start_frames().saturating_add(phase_f as u64);
                                }
                            }
                        }
                        close_run(
                            &mut raw_segments,
                            *track_id,
                            prev_run,
                            event.tick,
                            event.sample_frame,
                            default_crossfade_ticks,
                            true,
                        );
                    }

                    active_by_track.insert(
                        *track_id,
                        ActiveSlotRun {
                            scene_index: *to_scene_index,
                            start_tick: event.tick,
                            start_sample: event.sample_frame,
                            source_offset_ticks: computed_offset_ticks,
                            source_offset_frames: computed_offset_frames,
                            fade_in_ticks: default_crossfade_ticks,
                            legato_entry: true,
                        },
                    );
                }
                CapturedEventKind::SlotStop { track_id } => {
                    if let Some(prev_run) = active_by_track.remove(track_id) {
                        close_run(
                            &mut raw_segments,
                            *track_id,
                            prev_run,
                            event.tick,
                            event.sample_frame,
                            0,
                            false,
                        );
                    }
                }
                CapturedEventKind::SceneLaunch {
                    scene_index: _,
                    track_slots,
                } => {
                    for (track_id, maybe_scene) in track_slots {
                        if let Some(prev_run) = active_by_track.remove(track_id) {
                            close_run(
                                &mut raw_segments,
                                *track_id,
                                prev_run,
                                event.tick,
                                event.sample_frame,
                                0,
                                false,
                            );
                        }
                        if let Some(scene_idx) = maybe_scene {
                            active_by_track.insert(
                                *track_id,
                                ActiveSlotRun {
                                    scene_index: *scene_idx,
                                    start_tick: event.tick,
                                    start_sample: event.sample_frame,
                                    source_offset_ticks: 0,
                                    source_offset_frames: 0,
                                    fade_in_ticks: 0,
                                    legato_entry: false,
                                },
                            );
                        }
                    }
                }
                CapturedEventKind::StopAll => {
                    let remaining: Vec<(TrackId, ActiveSlotRun)> =
                        active_by_track.into_iter().collect();
                    active_by_track = BTreeMap::new();
                    for (track_id, prev_run) in remaining {
                        close_run(
                            &mut raw_segments,
                            track_id,
                            prev_run,
                            event.tick,
                            event.sample_frame,
                            0,
                            false,
                        );
                    }
                }
                CapturedEventKind::TempoChange { .. }
                | CapturedEventKind::TimeSignatureChange { .. } => {}
            }
        }

        let unclosed_tail = fallback_tail_ticks.max(1);
        for (track_id, run) in active_by_track {
            let source_loop_ticks = catalog
                .get(SlotCoordinate::new(track_id, run.scene_index))
                .map_or(0, |s| s.loop_length_ticks());
            let tail = if source_loop_ticks > 0 {
                source_loop_ticks
            } else {
                unclosed_tail
            };
            let end_tick = match normalized.capture_end_tick {
                Some(explicit_end) if explicit_end > run.start_tick => explicit_end,
                _ => {
                    let base = last_tick.max(run.start_tick);
                    let candidate = base.get().saturating_add(tail);
                    if candidate > run.start_tick.get() {
                        Tick::new(candidate)
                    } else {
                        run.start_tick
                    }
                }
            };
            let end_sample = SampleFrame::new(last_sample.get().max(run.start_sample.get()));
            close_run(
                &mut raw_segments,
                track_id,
                run,
                end_tick,
                end_sample,
                0,
                false,
            );
        }

        raw_segments.sort_by(|a, b| {
            a.track_id
                .cmp(&b.track_id)
                .then_with(|| a.start_tick.cmp(&b.start_tick))
                .then_with(|| a.end_tick.cmp(&b.end_tick))
                .then_with(|| a.scene_index.cmp(&b.scene_index))
        });

        let mut per_track_counter: BTreeMap<TrackId, u32> = BTreeMap::new();
        for seg in &mut raw_segments {
            let idx = per_track_counter.entry(seg.track_id).or_insert(0);
            seg.segment_index = *idx;
            *idx = idx.saturating_add(1);
        }

        Ok(raw_segments)
    }
}

fn close_run(
    out: &mut Vec<CapturedClipSegment>,
    track_id: TrackId,
    run: ActiveSlotRun,
    end_tick: Tick,
    end_sample: SampleFrame,
    raw_fade_out: u64,
    legato_exit: bool,
) {
    let Some(duration_ticks) = end_tick.checked_sub(run.start_tick) else {
        return;
    };
    if duration_ticks == 0 {
        return;
    }

    let (fade_in_ticks, fade_out_ticks) =
        clamp_crossfade_pair(run.fade_in_ticks, raw_fade_out, duration_ticks);
    let safe_end_sample = if end_sample < run.start_sample {
        run.start_sample
    } else {
        end_sample
    };

    out.push(CapturedClipSegment {
        track_id,
        scene_index: run.scene_index,
        start_tick: run.start_tick,
        end_tick,
        start_sample: run.start_sample,
        end_sample: safe_end_sample,
        source_offset_ticks: run.source_offset_ticks,
        source_offset_frames: run.source_offset_frames,
        fade_in_ticks,
        fade_out_ticks,
        legato_entry: run.legato_entry,
        legato_exit,
        segment_index: 0,
    });
}

pub fn clamp_crossfade_pair(fade_in: u64, fade_out: u64, duration_ticks: u64) -> (u64, u64) {
    let fi = fade_in.min(duration_ticks);
    let fo = fade_out.min(duration_ticks);
    if fi.saturating_add(fo) <= duration_ticks {
        return (fi, fo);
    }
    let half = duration_ticks / 2;
    let clamped_in = fi.min(half);
    let clamped_out = fo.min(duration_ticks.saturating_sub(clamped_in));
    (clamped_in, clamped_out)
}
