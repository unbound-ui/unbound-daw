use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const DEFAULT_PPQ: u64 = 960;
const SUSTAIN_THRESHOLD_DEFAULT: u8 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteKey {
    pub channel: u8,
    pub pitch: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub velocity: u8,
}

impl RawNoteEvent {
    pub fn key(&self) -> NoteKey {
        NoteKey {
            channel: self.channel,
            pitch: self.pitch,
        }
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SustainPedalEvent {
    pub event_id: u64,
    pub channel: u8,
    pub tick: u64,
    pub value: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimMode {
    TrimEarlier,
    RejectLaterOverlap,
    KeepLongest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SustainBoundaryMode {
    Ignore,
    ClampToPedalRelease,
    StrictReleaseBeforeRetrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlapTrimPolicy {
    pub ppq: u64,
    pub trim_mode: TrimMode,
    pub sustain_mode: SustainBoundaryMode,
    pub sustain_threshold: u8,
    pub min_duration_ticks: u64,
    pub filter_zero_duration: bool,
    pub timeline_end_tick: Option<u64>,
    pub allow_same_tick_retrigger: bool,
}

impl Default for OverlapTrimPolicy {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            trim_mode: TrimMode::TrimEarlier,
            sustain_mode: SustainBoundaryMode::ClampToPedalRelease,
            sustain_threshold: SUSTAIN_THRESHOLD_DEFAULT,
            min_duration_ticks: 1,
            filter_zero_duration: true,
            timeline_end_tick: None,
            allow_same_tick_retrigger: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrimmedNote {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub effective_end_tick: u64,
    pub velocity: u8,
    pub was_trimmed: bool,
    pub sustain_extended: bool,
    pub trimmed_ticks: u64,
}

impl TrimmedNote {
    pub fn key(&self) -> NoteKey {
        NoteKey {
            channel: self.channel,
            pitch: self.pitch,
        }
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn effective_duration_ticks(&self) -> u64 {
        self.effective_end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SustainSpan {
    pub channel: u8,
    pub down_tick: u64,
    pub up_tick: u64,
    pub open_ended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    ZeroDuration,
    BelowMinDuration,
    TrimmedToZero,
    OverlapRejected,
    OutOfTimelineBounds,
    SameTickRetrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DroppedNoteRecord {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub reason: DropReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrimDiagnostics {
    pub input_note_count: usize,
    pub output_note_count: usize,
    pub trimmed_note_count: usize,
    pub zero_duration_dropped: usize,
    pub below_min_duration_dropped: usize,
    pub overlap_dropped: usize,
    pub out_of_bounds_dropped: usize,
    pub sustain_extended_count: usize,
    pub total_trimmed_ticks: u64,
    pub per_channel_counts: BTreeMap<u8, usize>,
    pub touched_keys: BTreeSet<NoteKey>,
    pub sustain_spans_by_channel: BTreeMap<u8, Vec<SustainSpan>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlapTrimReport {
    pub notes: Vec<TrimmedNote>,
    pub dropped: Vec<DroppedNoteRecord>,
    pub diagnostics: TrimDiagnostics,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverlapTrimError {
    InvalidPpq {
        ppq: u64,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidPitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidSustainThreshold {
        threshold: u8,
    },
    InvalidSustainValue {
        value: u8,
    },
    InvertedNoteRange {
        note_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    DuplicateSustainEventId {
        event_id: u64,
    },
    NoteExceedsTimeline {
        note_id: u64,
        end_tick: u64,
        timeline_end_tick: u64,
    },
    SustainExceedsTimeline {
        event_id: u64,
        tick: u64,
        timeline_end_tick: u64,
    },
    OverlapInvariantViolated {
        channel: u8,
        pitch: u8,
        first_note_id: u64,
        second_note_id: u64,
        first_end_tick: u64,
        second_start_tick: u64,
    },
    ZeroDurationInvariantViolated {
        note_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    SustainBoundaryViolated {
        channel: u8,
        pitch: u8,
        note_id: u64,
        effective_end_tick: u64,
        next_start_tick: u64,
    },
}

impl fmt::Display for OverlapTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的时间分辨率 PPQ：{ppq}，必须大于 0 且不超过 9600")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道号：{channel}，允许范围为 0..=15")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "无效的 MIDI 音高值：{pitch}，允许范围为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的 MIDI 力度值：{velocity}，允许范围为 0..=127")
            }
            Self::InvalidSustainThreshold { threshold } => {
                write!(f, "无效的延音踏板阈值：{threshold}，允许范围为 1..=127")
            }
            Self::InvalidSustainValue { value } => {
                write!(f, "无效的延音踏板数值：{value}，允许范围为 0..=127")
            }
            Self::InvertedNoteRange {
                note_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "音符 {note_id} 起止时间倒置：起始 {start_tick} 大于结束 {end_tick}"
            ),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::DuplicateSustainEventId { event_id } => {
                write!(f, "检测到重复的延音踏板事件标识：{event_id}")
            }
            Self::NoteExceedsTimeline {
                note_id,
                end_tick,
                timeline_end_tick,
            } => write!(
                f,
                "音符 {note_id} 结束位置 {end_tick} 超出时间轴上限 {timeline_end_tick}"
            ),
            Self::SustainExceedsTimeline {
                event_id,
                tick,
                timeline_end_tick,
            } => write!(
                f,
                "延音踏板事件 {event_id} 位置 {tick} 超出时间轴上限 {timeline_end_tick}"
            ),
            Self::OverlapInvariantViolated {
                channel,
                pitch,
                first_note_id,
                second_note_id,
                first_end_tick,
                second_start_tick,
            } => write!(
                f,
                "通道 {channel} 音高 {pitch} 违反无重叠约束：音符 {first_note_id} 结束于 {first_end_tick}，晚于音符 {second_note_id} 起始 {second_start_tick}"
            ),
            Self::ZeroDurationInvariantViolated {
                note_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "音符 {note_id} 违反非零时值约束：起始 {start_tick} 与结束 {end_tick} 无有效时值"
            ),
            Self::SustainBoundaryViolated {
                channel,
                pitch,
                note_id,
                effective_end_tick,
                next_start_tick,
            } => write!(
                f,
                "通道 {channel} 音高 {pitch} 违反延音边界约束：音符 {note_id} 延音结束 {effective_end_tick} 越过下一同音高起点 {next_start_tick}"
            ),
        }
    }
}

impl Error for OverlapTrimError {}

pub fn validate_policy(policy: &OverlapTrimPolicy) -> Result<(), OverlapTrimError> {
    if policy.ppq == 0 || policy.ppq > 9600 {
        return Err(OverlapTrimError::InvalidPpq { ppq: policy.ppq });
    }
    if policy.sustain_threshold == 0 || policy.sustain_threshold > MAX_MIDI_PITCH {
        return Err(OverlapTrimError::InvalidSustainThreshold {
            threshold: policy.sustain_threshold,
        });
    }
    Ok(())
}

pub fn validate_notes(
    notes: &[RawNoteEvent],
    policy: &OverlapTrimPolicy,
) -> Result<(), OverlapTrimError> {
    validate_policy(policy)?;
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if note.channel > MAX_MIDI_CHANNEL {
            return Err(OverlapTrimError::InvalidChannel {
                channel: note.channel,
            });
        }
        if note.pitch > MAX_MIDI_PITCH {
            return Err(OverlapTrimError::InvalidPitch { pitch: note.pitch });
        }
        if note.velocity > MAX_MIDI_VELOCITY {
            return Err(OverlapTrimError::InvalidVelocity {
                velocity: note.velocity,
            });
        }
        if note.end_tick < note.start_tick {
            return Err(OverlapTrimError::InvertedNoteRange {
                note_id: note.note_id,
                start_tick: note.start_tick,
                end_tick: note.end_tick,
            });
        }
        if !seen_ids.insert(note.note_id) {
            return Err(OverlapTrimError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if let Some(limit) = policy.timeline_end_tick
            && note.end_tick > limit
        {
            return Err(OverlapTrimError::NoteExceedsTimeline {
                note_id: note.note_id,
                end_tick: note.end_tick,
                timeline_end_tick: limit,
            });
        }
    }
    Ok(())
}

pub fn validate_sustain_events(
    events: &[SustainPedalEvent],
    policy: &OverlapTrimPolicy,
) -> Result<(), OverlapTrimError> {
    validate_policy(policy)?;
    let mut seen_ids = BTreeSet::new();
    for event in events {
        if event.channel > MAX_MIDI_CHANNEL {
            return Err(OverlapTrimError::InvalidChannel {
                channel: event.channel,
            });
        }
        if event.value > MAX_MIDI_PITCH {
            return Err(OverlapTrimError::InvalidSustainValue { value: event.value });
        }
        if !seen_ids.insert(event.event_id) {
            return Err(OverlapTrimError::DuplicateSustainEventId {
                event_id: event.event_id,
            });
        }
        if let Some(limit) = policy.timeline_end_tick
            && event.tick > limit
        {
            return Err(OverlapTrimError::SustainExceedsTimeline {
                event_id: event.event_id,
                tick: event.tick,
                timeline_end_tick: limit,
            });
        }
    }
    Ok(())
}

pub fn build_sustain_spans(
    events: &[SustainPedalEvent],
    policy: &OverlapTrimPolicy,
) -> Result<BTreeMap<u8, Vec<SustainSpan>>, OverlapTrimError> {
    validate_sustain_events(events, policy)?;
    let mut by_channel: BTreeMap<u8, Vec<SustainPedalEvent>> = BTreeMap::new();
    for event in events {
        by_channel.entry(event.channel).or_default().push(*event);
    }

    let mut result: BTreeMap<u8, Vec<SustainSpan>> = BTreeMap::new();
    for (channel, mut channel_events) in by_channel {
        channel_events.sort_by_key(|ev| (ev.tick, ev.event_id));
        let mut spans = Vec::new();
        let mut active_down: Option<u64> = None;

        for ev in channel_events {
            let is_down = ev.value >= policy.sustain_threshold;
            match (active_down, is_down) {
                (None, true) => {
                    active_down = Some(ev.tick);
                }
                (Some(down_tick), false) => {
                    if ev.tick > down_tick {
                        spans.push(SustainSpan {
                            channel,
                            down_tick,
                            up_tick: ev.tick,
                            open_ended: false,
                        });
                    }
                    active_down = None;
                }
                _ => {}
            }
        }

        if let Some(down_tick) = active_down {
            let up_tick = policy.timeline_end_tick.unwrap_or(down_tick);
            spans.push(SustainSpan {
                channel,
                down_tick,
                up_tick,
                open_ended: policy.timeline_end_tick.is_none(),
            });
        }

        if !spans.is_empty() {
            result.insert(channel, spans);
        }
    }

    Ok(result)
}

pub fn find_effective_sustain_end(
    channel: u8,
    start_tick: u64,
    end_tick: u64,
    spans_by_channel: &BTreeMap<u8, Vec<SustainSpan>>,
    policy: &OverlapTrimPolicy,
) -> (u64, bool) {
    if policy.sustain_mode == SustainBoundaryMode::Ignore {
        return (end_tick, false);
    }
    let Some(spans) = spans_by_channel.get(&channel) else {
        return (end_tick, false);
    };
    let mut effective_end = end_tick;
    let mut extended = false;
    for span in spans {
        if span.down_tick <= end_tick && (span.open_ended || span.up_tick > end_tick) {
            if span.open_ended {
                if let Some(limit) = policy.timeline_end_tick
                    && limit > effective_end
                {
                    effective_end = limit;
                    extended = true;
                }
            } else if span.up_tick > effective_end && span.up_tick >= start_tick {
                effective_end = span.up_tick;
                extended = true;
            }
        }
    }
    (effective_end, extended)
}

fn record_drop(
    dropped: &mut Vec<DroppedNoteRecord>,
    diagnostics: &mut TrimDiagnostics,
    note: &RawNoteEvent,
    reason: DropReason,
) {
    match reason {
        DropReason::ZeroDuration => diagnostics.zero_duration_dropped += 1,
        DropReason::BelowMinDuration => diagnostics.below_min_duration_dropped += 1,
        DropReason::TrimmedToZero | DropReason::OverlapRejected | DropReason::SameTickRetrigger => {
            diagnostics.overlap_dropped += 1
        }
        DropReason::OutOfTimelineBounds => diagnostics.out_of_bounds_dropped += 1,
    }
    dropped.push(DroppedNoteRecord {
        note_id: note.note_id,
        channel: note.channel,
        pitch: note.pitch,
        start_tick: note.start_tick,
        end_tick: note.end_tick,
        reason,
    });
}

fn to_trimmed(note: RawNoteEvent) -> TrimmedNote {
    TrimmedNote {
        note_id: note.note_id,
        channel: note.channel,
        pitch: note.pitch,
        start_tick: note.start_tick,
        end_tick: note.end_tick,
        effective_end_tick: note.end_tick,
        velocity: note.velocity,
        was_trimmed: false,
        sustain_extended: false,
        trimmed_ticks: 0,
    }
}

pub fn normalize_and_trim_notes(
    notes: &[RawNoteEvent],
    sustain_events: &[SustainPedalEvent],
    policy: &OverlapTrimPolicy,
) -> Result<OverlapTrimReport, OverlapTrimError> {
    validate_notes(notes, policy)?;
    let sustain_spans = build_sustain_spans(sustain_events, policy)?;

    let mut diagnostics = TrimDiagnostics {
        input_note_count: notes.len(),
        output_note_count: 0,
        trimmed_note_count: 0,
        zero_duration_dropped: 0,
        below_min_duration_dropped: 0,
        overlap_dropped: 0,
        out_of_bounds_dropped: 0,
        sustain_extended_count: 0,
        total_trimmed_ticks: 0,
        per_channel_counts: BTreeMap::new(),
        touched_keys: BTreeSet::new(),
        sustain_spans_by_channel: sustain_spans.clone(),
    };

    let mut dropped = Vec::new();
    let mut grouped: BTreeMap<NoteKey, Vec<RawNoteEvent>> = BTreeMap::new();

    for note in notes {
        if let Some(limit) = policy.timeline_end_tick
            && note.start_tick >= limit
        {
            record_drop(
                &mut dropped,
                &mut diagnostics,
                note,
                DropReason::OutOfTimelineBounds,
            );
            continue;
        }
        let dur = note.duration_ticks();
        if policy.filter_zero_duration && dur == 0 {
            record_drop(
                &mut dropped,
                &mut diagnostics,
                note,
                DropReason::ZeroDuration,
            );
            continue;
        }
        if dur < policy.min_duration_ticks {
            record_drop(
                &mut dropped,
                &mut diagnostics,
                note,
                DropReason::BelowMinDuration,
            );
            continue;
        }
        grouped.entry(note.key()).or_default().push(*note);
    }

    let mut output_notes: Vec<TrimmedNote> = Vec::new();

    for (key, mut lane) in grouped {
        diagnostics.touched_keys.insert(key);
        lane.sort_by_key(|n| (n.start_tick, n.end_tick, n.note_id));

        let mut kept: Vec<TrimmedNote> = Vec::new();
        for incoming in lane {
            let mut keep_incoming = true;
            if let Some(prev) = kept.last_mut() {
                if incoming.start_tick == prev.start_tick && !policy.allow_same_tick_retrigger {
                    match policy.trim_mode {
                        TrimMode::KeepLongest => {
                            let prev_dur = prev.duration_ticks();
                            let inc_dur = incoming.duration_ticks();
                            if inc_dur > prev_dur {
                                let dropped_prev = RawNoteEvent {
                                    note_id: prev.note_id,
                                    channel: prev.channel,
                                    pitch: prev.pitch,
                                    start_tick: prev.start_tick,
                                    end_tick: prev.end_tick,
                                    velocity: prev.velocity,
                                };
                                record_drop(
                                    &mut dropped,
                                    &mut diagnostics,
                                    &dropped_prev,
                                    DropReason::OverlapRejected,
                                );
                                *prev = to_trimmed(incoming);
                            } else {
                                record_drop(
                                    &mut dropped,
                                    &mut diagnostics,
                                    &incoming,
                                    DropReason::SameTickRetrigger,
                                );
                            }
                        }
                        TrimMode::TrimEarlier | TrimMode::RejectLaterOverlap => {
                            record_drop(
                                &mut dropped,
                                &mut diagnostics,
                                &incoming,
                                DropReason::SameTickRetrigger,
                            );
                        }
                    }
                    keep_incoming = false;
                } else if prev.end_tick > incoming.start_tick {
                    match policy.trim_mode {
                        TrimMode::TrimEarlier => {
                            let cut = prev.end_tick - incoming.start_tick;
                            let new_dur = incoming.start_tick.saturating_sub(prev.start_tick);
                            if new_dur == 0 || new_dur < policy.min_duration_ticks {
                                let dropped_prev = RawNoteEvent {
                                    note_id: prev.note_id,
                                    channel: prev.channel,
                                    pitch: prev.pitch,
                                    start_tick: prev.start_tick,
                                    end_tick: prev.end_tick,
                                    velocity: prev.velocity,
                                };
                                let reason = if new_dur == 0 {
                                    DropReason::TrimmedToZero
                                } else {
                                    DropReason::BelowMinDuration
                                };
                                record_drop(&mut dropped, &mut diagnostics, &dropped_prev, reason);
                                kept.pop();
                            } else {
                                prev.end_tick = incoming.start_tick;
                                prev.effective_end_tick = incoming.start_tick;
                                prev.was_trimmed = true;
                                prev.trimmed_ticks = prev.trimmed_ticks.saturating_add(cut);
                                diagnostics.trimmed_note_count += 1;
                                diagnostics.total_trimmed_ticks =
                                    diagnostics.total_trimmed_ticks.saturating_add(cut);
                            }
                        }
                        TrimMode::RejectLaterOverlap => {
                            record_drop(
                                &mut dropped,
                                &mut diagnostics,
                                &incoming,
                                DropReason::OverlapRejected,
                            );
                            keep_incoming = false;
                        }
                        TrimMode::KeepLongest => {
                            let prev_dur = prev.duration_ticks();
                            let inc_dur = incoming.duration_ticks();
                            if inc_dur > prev_dur {
                                let dropped_prev = RawNoteEvent {
                                    note_id: prev.note_id,
                                    channel: prev.channel,
                                    pitch: prev.pitch,
                                    start_tick: prev.start_tick,
                                    end_tick: prev.end_tick,
                                    velocity: prev.velocity,
                                };
                                record_drop(
                                    &mut dropped,
                                    &mut diagnostics,
                                    &dropped_prev,
                                    DropReason::OverlapRejected,
                                );
                                kept.pop();
                            } else {
                                record_drop(
                                    &mut dropped,
                                    &mut diagnostics,
                                    &incoming,
                                    DropReason::OverlapRejected,
                                );
                                keep_incoming = false;
                            }
                        }
                    }
                }
            }
            if keep_incoming {
                kept.push(to_trimmed(incoming));
            }
        }

        let len = kept.len();
        for idx in 0..len {
            let next_start = if idx + 1 < len {
                Some(kept[idx + 1].start_tick)
            } else {
                None
            };
            let note = &mut kept[idx];
            let (raw_sustain_end, extended) = find_effective_sustain_end(
                note.channel,
                note.start_tick,
                note.end_tick,
                &sustain_spans,
                policy,
            );
            let clamped_end = match (policy.sustain_mode, next_start) {
                (SustainBoundaryMode::Ignore, _) => note.end_tick,
                (SustainBoundaryMode::ClampToPedalRelease, Some(next_tick)) => {
                    raw_sustain_end.min(next_tick)
                }
                (SustainBoundaryMode::StrictReleaseBeforeRetrigger, Some(next_tick)) => {
                    if raw_sustain_end >= next_tick {
                        next_tick.saturating_sub(1).max(note.end_tick)
                    } else {
                        raw_sustain_end
                    }
                }
                (_, None) => raw_sustain_end,
            };
            let bounded_end = match policy.timeline_end_tick {
                Some(limit) => clamped_end.min(limit),
                None => clamped_end,
            };
            note.effective_end_tick = bounded_end;
            if extended && bounded_end > note.end_tick {
                note.sustain_extended = true;
                diagnostics.sustain_extended_count += 1;
            }
        }

        let ch_count = diagnostics
            .per_channel_counts
            .entry(key.channel)
            .or_insert(0);
        *ch_count += kept.len();
        output_notes.extend(kept);
    }

    output_notes.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.note_id));
    diagnostics.output_note_count = output_notes.len();

    let report = OverlapTrimReport {
        notes: output_notes,
        dropped,
        diagnostics,
    };
    validate_trimmed_invariants(&report, policy)?;
    Ok(report)
}

pub fn validate_trimmed_invariants(
    report: &OverlapTrimReport,
    policy: &OverlapTrimPolicy,
) -> Result<(), OverlapTrimError> {
    let mut last_by_key: BTreeMap<NoteKey, TrimmedNote> = BTreeMap::new();
    for note in &report.notes {
        if policy.filter_zero_duration && note.end_tick <= note.start_tick {
            return Err(OverlapTrimError::ZeroDurationInvariantViolated {
                note_id: note.note_id,
                start_tick: note.start_tick,
                end_tick: note.end_tick,
            });
        }
        let key = note.key();
        if let Some(prev) = last_by_key.get(&key) {
            if prev.end_tick > note.start_tick {
                return Err(OverlapTrimError::OverlapInvariantViolated {
                    channel: key.channel,
                    pitch: key.pitch,
                    first_note_id: prev.note_id,
                    second_note_id: note.note_id,
                    first_end_tick: prev.end_tick,
                    second_start_tick: note.start_tick,
                });
            }
            if policy.sustain_mode != SustainBoundaryMode::Ignore
                && prev.effective_end_tick > note.start_tick
            {
                return Err(OverlapTrimError::SustainBoundaryViolated {
                    channel: key.channel,
                    pitch: key.pitch,
                    note_id: prev.note_id,
                    effective_end_tick: prev.effective_end_tick,
                    next_start_tick: note.start_tick,
                });
            }
        }
        last_by_key.insert(key, *note);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
