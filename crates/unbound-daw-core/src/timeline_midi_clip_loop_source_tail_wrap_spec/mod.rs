use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const SUSTAIN_ON_THRESHOLD: u8 = 64;
const RANK_NOTE_OFF_PRE: u8 = 1;
const RANK_PEDAL_RELEASE: u8 = 2;
const RANK_NOTE_OFF_BOUNDARY: u8 = 3;
const RANK_NOTE_ON: u8 = 4;
const RANK_PEDAL_ASSERT: u8 = 5;
const RANK_NOTE_OFF_FINAL: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNoteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiPitch(pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiVelocity(pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopTailWrapPolicy {
    TruncateAtBoundary,
    PreBoundaryGuard,
    PreserveCrossLoopTail,
    #[default]
    SmartSamePitchChoke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SustainPedalWrapPolicy {
    #[default]
    ReleaseBeforeWrap,
    CarryAcrossWrap,
    ReassertAfterWrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteOffInjectionReason {
    BoundaryTruncate,
    PreWrapGuard,
    SamePitchRetriggerChoke,
    SustainPedalRelease,
    VoiceLimitReclaim,
    TimelineEndFlush,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiClipLoopWindow {
    pub clip_id: LoopClipId,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub loop_start_tick: u64,
    pub loop_end_tick: u64,
    pub timeline_start_tick: u64,
    pub timeline_end_tick: u64,
    pub guard_lead_ticks: u64,
    pub max_tail_spill_ticks: u64,
    pub max_active_voices: u32,
    pub tail_policy: LoopTailWrapPolicy,
    pub pedal_policy: SustainPedalWrapPolicy,
}

impl MidiClipLoopWindow {
    pub fn loop_length_ticks(&self) -> Result<u64, LoopTailWrapError> {
        self.loop_end_tick
            .checked_sub(self.loop_start_tick)
            .filter(|len| *len > 0)
            .ok_or(LoopTailWrapError::InvalidLoopRange)
    }

    pub fn timeline_length_ticks(&self) -> Result<u64, LoopTailWrapError> {
        self.timeline_end_tick
            .checked_sub(self.timeline_start_tick)
            .filter(|len| *len > 0)
            .ok_or(LoopTailWrapError::InvalidTimelineRange)
    }

    pub fn validate(&self) -> Result<(), LoopTailWrapError> {
        if self.source_end_tick <= self.source_start_tick {
            return Err(LoopTailWrapError::InvalidSourceRange);
        }
        if self.loop_end_tick <= self.loop_start_tick
            || self.loop_start_tick < self.source_start_tick
            || self.loop_end_tick > self.source_end_tick
        {
            return Err(LoopTailWrapError::InvalidLoopRange);
        }
        let loop_len = self.loop_length_ticks()?;
        if self.timeline_end_tick <= self.timeline_start_tick {
            return Err(LoopTailWrapError::InvalidTimelineRange);
        }
        if self.guard_lead_ticks >= loop_len {
            return Err(LoopTailWrapError::GuardLeadExceedsLoopLength);
        }
        if self.max_active_voices == 0 {
            return Err(LoopTailWrapError::ZeroVoiceLimit);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiSourceNote {
    pub note_id: MidiNoteId,
    pub channel: MidiChannel,
    pub pitch: MidiPitch,
    pub velocity: MidiVelocity,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl MidiSourceNote {
    pub fn validate(&self) -> Result<(), LoopTailWrapError> {
        if self.channel.0 > MAX_MIDI_CHANNEL {
            return Err(LoopTailWrapError::ChannelOutOfRange(self.channel.0));
        }
        if self.pitch.0 > MAX_MIDI_DATA {
            return Err(LoopTailWrapError::PitchOutOfRange(self.pitch.0));
        }
        if self.velocity.0 > MAX_MIDI_DATA {
            return Err(LoopTailWrapError::VelocityOutOfRange(self.velocity.0));
        }
        if self.end_tick <= self.start_tick {
            return Err(LoopTailWrapError::InvalidNoteRange(self.note_id.0));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SustainPedalEvent {
    pub event_id: u64,
    pub channel: MidiChannel,
    pub tick: u64,
    pub value: u8,
}

impl SustainPedalEvent {
    pub fn validate(&self) -> Result<(), LoopTailWrapError> {
        if self.channel.0 > MAX_MIDI_CHANNEL {
            return Err(LoopTailWrapError::ChannelOutOfRange(self.channel.0));
        }
        if self.value > MAX_MIDI_DATA {
            return Err(LoopTailWrapError::PedalValueOutOfRange(self.value));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduledMidiEventKind {
    NoteOn {
        note_id: MidiNoteId,
        channel: MidiChannel,
        pitch: MidiPitch,
        velocity: MidiVelocity,
        loop_iteration: u64,
    },
    NoteOff {
        note_id: MidiNoteId,
        channel: MidiChannel,
        pitch: MidiPitch,
        loop_iteration: u64,
        injected: bool,
        reason: Option<NoteOffInjectionReason>,
    },
    SustainPedal {
        channel: MidiChannel,
        value: u8,
        loop_iteration: u64,
        synthetic: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledMidiEvent {
    pub tick: u64,
    pub order_rank: u8,
    pub kind: ScheduledMidiEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossLoopTailSpan {
    pub note_id: MidiNoteId,
    pub channel: MidiChannel,
    pub pitch: MidiPitch,
    pub loop_iteration: u64,
    pub wrap_tick: u64,
    pub effective_end_tick: u64,
    pub truncated_ticks: u64,
    pub preserved: bool,
    pub choked_by_note_id: Option<MidiNoteId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopTailWrapPlan {
    pub clip_id: LoopClipId,
    pub tail_policy: LoopTailWrapPolicy,
    pub pedal_policy: SustainPedalWrapPolicy,
    pub iteration_count: u64,
    pub events: Vec<ScheduledMidiEvent>,
    pub injected_note_offs: usize,
    pub preserved_tails: Vec<CrossLoopTailSpan>,
    pub truncated_tails: Vec<CrossLoopTailSpan>,
    pub pedal_releases_injected: usize,
    pub peak_active_voices: usize,
    pub active_voices_at_end: usize,
    pub hanging_note_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopTailWrapError {
    InvalidSourceRange,
    InvalidLoopRange,
    InvalidTimelineRange,
    GuardLeadExceedsLoopLength,
    ZeroVoiceLimit,
    ChannelOutOfRange(u8),
    PitchOutOfRange(u8),
    VelocityOutOfRange(u8),
    InvalidNoteRange(u64),
    DuplicateNoteId(u64),
    PedalValueOutOfRange(u8),
    TickOverflow,
    ActiveNoteLeakDetected(usize),
}

impl fmt::Display for LoopTailWrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceRange => {
                write!(f, "素材起止时刻无效：结束时刻必须大于起始时刻")
            }
            Self::InvalidLoopRange => {
                write!(f, "循环区间无效：必须位于素材有效范围内且长度大于零")
            }
            Self::InvalidTimelineRange => {
                write!(f, "时间线区间无效：结束时刻必须大于起始时刻")
            }
            Self::GuardLeadExceedsLoopLength => {
                write!(f, "提前截断保护窗口必须严格小于单次循环长度")
            }
            Self::ZeroVoiceLimit => {
                write!(f, "最大活跃复音数必须大于零")
            }
            Self::ChannelOutOfRange(ch) => {
                write!(f, "MIDI 通道编号超出允许范围（0 至 15）：{ch}")
            }
            Self::PitchOutOfRange(pitch) => {
                write!(f, "MIDI 音高超出允许范围（0 至 127）：{pitch}")
            }
            Self::VelocityOutOfRange(vel) => {
                write!(f, "MIDI 力度超出允许范围（0 至 127）：{vel}")
            }
            Self::InvalidNoteRange(id) => {
                write!(f, "MIDI 音符时值无效，结束时刻必须大于起始时刻：{id}")
            }
            Self::DuplicateNoteId(id) => {
                write!(f, "检测到重复的 MIDI 音符编号：{id}")
            }
            Self::PedalValueOutOfRange(val) => {
                write!(f, "延音踏板控制值超出允许范围（0 至 127）：{val}")
            }
            Self::TickOverflow => {
                write!(f, "时间轴 Tick 运算发生溢出")
            }
            Self::ActiveNoteLeakDetected(count) => {
                write!(f, "检测到循环结束时仍未闭合的悬空音符数量：{count}")
            }
        }
    }
}

impl std::error::Error for LoopTailWrapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveVoiceRecord {
    note_id: MidiNoteId,
    channel: MidiChannel,
    pitch: MidiPitch,
    loop_iteration: u64,
    start_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct VoiceKey {
    channel: MidiChannel,
    pitch: MidiPitch,
    loop_iteration: u64,
    note_id: MidiNoteId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProjectedNote {
    note_id: MidiNoteId,
    channel: MidiChannel,
    pitch: MidiPitch,
    velocity: MidiVelocity,
    loop_iteration: u64,
    start_tick: u64,
    raw_end_tick: u64,
    wrap_tick: u64,
    crosses_wrap: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LoopTailWrapEngine;

impl LoopTailWrapEngine {
    pub fn compute_iteration_count(window: &MidiClipLoopWindow) -> Result<u64, LoopTailWrapError> {
        window.validate()?;
        let loop_len = window.loop_length_ticks()?;
        let timeline_len = window.timeline_length_ticks()?;
        let full = timeline_len / loop_len;
        let rem = timeline_len % loop_len;
        if rem == 0 {
            Ok(full)
        } else {
            full.checked_add(1).ok_or(LoopTailWrapError::TickOverflow)
        }
    }

    pub fn verify_no_hanging_notes(plan: &LoopTailWrapPlan) -> Result<(), LoopTailWrapError> {
        if plan.hanging_note_count > 0 {
            return Err(LoopTailWrapError::ActiveNoteLeakDetected(
                plan.hanging_note_count,
            ));
        }
        Ok(())
    }

    pub fn plan(
        window: &MidiClipLoopWindow,
        notes: &[MidiSourceNote],
        pedal_events: &[SustainPedalEvent],
    ) -> Result<LoopTailWrapPlan, LoopTailWrapError> {
        window.validate()?;
        let mut seen_note_ids = BTreeSet::new();
        for note in notes {
            note.validate()?;
            if !seen_note_ids.insert(note.note_id) {
                return Err(LoopTailWrapError::DuplicateNoteId(note.note_id.0));
            }
        }
        for pedal in pedal_events {
            pedal.validate()?;
        }

        let loop_len = window.loop_length_ticks()?;
        let iteration_count = Self::compute_iteration_count(window)?;
        let projected = Self::project_notes(window, notes, loop_len, iteration_count)?;
        let next_same_pitch = Self::build_next_same_pitch_map(&projected);

        let mut events: Vec<ScheduledMidiEvent> = Vec::new();
        let mut preserved_tails: Vec<CrossLoopTailSpan> = Vec::new();
        let mut truncated_tails: Vec<CrossLoopTailSpan> = Vec::new();
        let mut injected_note_offs: usize = 0;

        for (idx, item) in projected.iter().enumerate() {
            events.push(ScheduledMidiEvent {
                tick: item.start_tick,
                order_rank: RANK_NOTE_ON,
                kind: ScheduledMidiEventKind::NoteOn {
                    note_id: item.note_id,
                    channel: item.channel,
                    pitch: item.pitch,
                    velocity: item.velocity,
                    loop_iteration: item.loop_iteration,
                },
            });

            if !item.crosses_wrap {
                let capped_end = item.raw_end_tick.min(window.timeline_end_tick);
                let injected = capped_end < item.raw_end_tick;
                let reason = if injected {
                    injected_note_offs += 1;
                    Some(NoteOffInjectionReason::TimelineEndFlush)
                } else {
                    None
                };
                events.push(ScheduledMidiEvent {
                    tick: capped_end,
                    order_rank: if injected {
                        RANK_NOTE_OFF_FINAL
                    } else {
                        RANK_NOTE_OFF_BOUNDARY
                    },
                    kind: ScheduledMidiEventKind::NoteOff {
                        note_id: item.note_id,
                        channel: item.channel,
                        pitch: item.pitch,
                        loop_iteration: item.loop_iteration,
                        injected,
                        reason,
                    },
                });
                continue;
            }

            let raw_spill_cap = item
                .wrap_tick
                .checked_add(window.max_tail_spill_ticks)
                .ok_or(LoopTailWrapError::TickOverflow)?;
            let clip_capped_end = item.raw_end_tick.min(window.timeline_end_tick);

            let (effective_end, rank, injected, reason, preserved, choked_by) =
                match window.tail_policy {
                    LoopTailWrapPolicy::TruncateAtBoundary => (
                        item.wrap_tick.min(window.timeline_end_tick),
                        RANK_NOTE_OFF_BOUNDARY,
                        true,
                        Some(NoteOffInjectionReason::BoundaryTruncate),
                        false,
                        None,
                    ),
                    LoopTailWrapPolicy::PreBoundaryGuard => {
                        let guard_tick = item
                            .wrap_tick
                            .saturating_sub(window.guard_lead_ticks)
                            .max(item.start_tick);
                        (
                            guard_tick.min(window.timeline_end_tick),
                            RANK_NOTE_OFF_PRE,
                            true,
                            Some(NoteOffInjectionReason::PreWrapGuard),
                            false,
                            None,
                        )
                    }
                    LoopTailWrapPolicy::PreserveCrossLoopTail => {
                        let allowed_end = clip_capped_end.min(raw_spill_cap);
                        let was_truncated = allowed_end < item.raw_end_tick;
                        let trig_reason = if was_truncated {
                            if allowed_end == window.timeline_end_tick
                                && window.timeline_end_tick < raw_spill_cap
                            {
                                Some(NoteOffInjectionReason::TimelineEndFlush)
                            } else {
                                Some(NoteOffInjectionReason::BoundaryTruncate)
                            }
                        } else {
                            None
                        };
                        (
                            allowed_end,
                            if was_truncated {
                                RANK_NOTE_OFF_BOUNDARY
                            } else {
                                RANK_NOTE_OFF_PRE
                            },
                            was_truncated,
                            trig_reason,
                            true,
                            None,
                        )
                    }
                    LoopTailWrapPolicy::SmartSamePitchChoke => {
                        let allowed_end = clip_capped_end.min(raw_spill_cap);
                        if let Some(&(next_start, next_id)) = next_same_pitch.get(&idx) {
                            if next_start <= allowed_end {
                                let choke_tick = next_start
                                    .saturating_sub(window.guard_lead_ticks)
                                    .max(item.start_tick);
                                (
                                    choke_tick,
                                    RANK_NOTE_OFF_PRE,
                                    true,
                                    Some(NoteOffInjectionReason::SamePitchRetriggerChoke),
                                    false,
                                    Some(next_id),
                                )
                            } else {
                                let was_truncated = allowed_end < item.raw_end_tick;
                                let trig_reason = if was_truncated {
                                    Some(NoteOffInjectionReason::TimelineEndFlush)
                                } else {
                                    None
                                };
                                (
                                    allowed_end,
                                    RANK_NOTE_OFF_BOUNDARY,
                                    was_truncated,
                                    trig_reason,
                                    true,
                                    None,
                                )
                            }
                        } else {
                            let was_truncated = allowed_end < item.raw_end_tick;
                            let trig_reason = if was_truncated {
                                Some(NoteOffInjectionReason::TimelineEndFlush)
                            } else {
                                None
                            };
                            (
                                allowed_end,
                                RANK_NOTE_OFF_BOUNDARY,
                                was_truncated,
                                trig_reason,
                                true,
                                None,
                            )
                        }
                    }
                };

            if injected {
                injected_note_offs += 1;
            }

            let span = CrossLoopTailSpan {
                note_id: item.note_id,
                channel: item.channel,
                pitch: item.pitch,
                loop_iteration: item.loop_iteration,
                wrap_tick: item.wrap_tick,
                effective_end_tick: effective_end,
                truncated_ticks: item.raw_end_tick.saturating_sub(effective_end),
                preserved,
                choked_by_note_id: choked_by,
            };
            if preserved {
                preserved_tails.push(span);
            } else {
                truncated_tails.push(span);
            }

            events.push(ScheduledMidiEvent {
                tick: effective_end,
                order_rank: rank,
                kind: ScheduledMidiEventKind::NoteOff {
                    note_id: item.note_id,
                    channel: item.channel,
                    pitch: item.pitch,
                    loop_iteration: item.loop_iteration,
                    injected,
                    reason,
                },
            });
        }

        let pedal_releases_injected = Self::schedule_pedal_events(
            window,
            pedal_events,
            loop_len,
            iteration_count,
            &mut events,
        )?;

        events.sort_by_key(|ev| {
            let tie = match &ev.kind {
                ScheduledMidiEventKind::NoteOn {
                    channel,
                    pitch,
                    note_id,
                    ..
                } => (0u8, channel.0, pitch.0, note_id.0),
                ScheduledMidiEventKind::NoteOff {
                    channel,
                    pitch,
                    note_id,
                    ..
                } => (1u8, channel.0, pitch.0, note_id.0),
                ScheduledMidiEventKind::SustainPedal { channel, value, .. } => {
                    (2u8, channel.0, *value, 0u64)
                }
            };
            (ev.tick, ev.order_rank, tie)
        });

        let (events, reclaim_count, peak_active_voices, active_voices_at_end) =
            Self::enforce_voice_limit(events, window.max_active_voices);
        injected_note_offs += reclaim_count;

        let plan = LoopTailWrapPlan {
            clip_id: window.clip_id,
            tail_policy: window.tail_policy,
            pedal_policy: window.pedal_policy,
            iteration_count,
            events,
            injected_note_offs,
            preserved_tails,
            truncated_tails,
            pedal_releases_injected,
            peak_active_voices,
            active_voices_at_end,
            hanging_note_count: active_voices_at_end,
        };
        Self::verify_no_hanging_notes(&plan)?;
        Ok(plan)
    }

    fn project_notes(
        window: &MidiClipLoopWindow,
        notes: &[MidiSourceNote],
        loop_len: u64,
        iteration_count: u64,
    ) -> Result<Vec<ProjectedNote>, LoopTailWrapError> {
        let mut projected = Vec::new();
        for iter in 0..iteration_count {
            let iter_offset = iter
                .checked_mul(loop_len)
                .ok_or(LoopTailWrapError::TickOverflow)?;
            let iter_start = window
                .timeline_start_tick
                .checked_add(iter_offset)
                .ok_or(LoopTailWrapError::TickOverflow)?;
            let wrap_tick = iter_start
                .checked_add(loop_len)
                .ok_or(LoopTailWrapError::TickOverflow)?
                .min(window.timeline_end_tick);

            for note in notes {
                if note.start_tick < window.loop_start_tick
                    || note.start_tick >= window.loop_end_tick
                {
                    continue;
                }
                let rel_start = note.start_tick - window.loop_start_tick;
                let duration = note.end_tick - note.start_tick;
                let start_tick = iter_start
                    .checked_add(rel_start)
                    .ok_or(LoopTailWrapError::TickOverflow)?;
                if start_tick >= window.timeline_end_tick {
                    continue;
                }
                let raw_end_tick = start_tick
                    .checked_add(duration)
                    .ok_or(LoopTailWrapError::TickOverflow)?;
                let crosses_wrap = raw_end_tick > wrap_tick;
                projected.push(ProjectedNote {
                    note_id: note.note_id,
                    channel: note.channel,
                    pitch: note.pitch,
                    velocity: note.velocity,
                    loop_iteration: iter,
                    start_tick,
                    raw_end_tick,
                    wrap_tick,
                    crosses_wrap,
                });
            }
        }
        projected.sort_by_key(|n| (n.start_tick, n.channel.0, n.pitch.0, n.note_id.0));
        Ok(projected)
    }

    fn build_next_same_pitch_map(
        projected: &[ProjectedNote],
    ) -> BTreeMap<usize, (u64, MidiNoteId)> {
        let mut by_key: BTreeMap<(MidiChannel, MidiPitch), Vec<(usize, u64, MidiNoteId)>> =
            BTreeMap::new();
        for (idx, item) in projected.iter().enumerate() {
            by_key.entry((item.channel, item.pitch)).or_default().push((
                idx,
                item.start_tick,
                item.note_id,
            ));
        }

        let mut next_map = BTreeMap::new();
        for entries in by_key.values() {
            for pair in entries.windows(2) {
                let (cur_idx, _, _) = pair[0];
                let (_, next_start, next_id) = pair[1];
                next_map.insert(cur_idx, (next_start, next_id));
            }
        }
        next_map
    }

    fn schedule_pedal_events(
        window: &MidiClipLoopWindow,
        pedal_events: &[SustainPedalEvent],
        loop_len: u64,
        iteration_count: u64,
        out: &mut Vec<ScheduledMidiEvent>,
    ) -> Result<usize, LoopTailWrapError> {
        let mut injected_releases = 0usize;
        let mut pedal_state: BTreeMap<MidiChannel, u8> = BTreeMap::new();

        for iter in 0..iteration_count {
            let iter_offset = iter
                .checked_mul(loop_len)
                .ok_or(LoopTailWrapError::TickOverflow)?;
            let iter_start = window
                .timeline_start_tick
                .checked_add(iter_offset)
                .ok_or(LoopTailWrapError::TickOverflow)?;
            let wrap_tick = iter_start
                .checked_add(loop_len)
                .ok_or(LoopTailWrapError::TickOverflow)?
                .min(window.timeline_end_tick);

            let mut iter_pedals: Vec<&SustainPedalEvent> = pedal_events
                .iter()
                .filter(|ev| ev.tick >= window.loop_start_tick && ev.tick < window.loop_end_tick)
                .collect();
            iter_pedals.sort_by_key(|ev| (ev.tick, ev.event_id));

            for ev in iter_pedals {
                let abs_tick = iter_start
                    .checked_add(ev.tick - window.loop_start_tick)
                    .ok_or(LoopTailWrapError::TickOverflow)?;
                if abs_tick >= window.timeline_end_tick {
                    continue;
                }
                pedal_state.insert(ev.channel, ev.value);
                out.push(ScheduledMidiEvent {
                    tick: abs_tick,
                    order_rank: RANK_PEDAL_ASSERT,
                    kind: ScheduledMidiEventKind::SustainPedal {
                        channel: ev.channel,
                        value: ev.value,
                        loop_iteration: iter,
                        synthetic: false,
                    },
                });
            }

            let is_last = iter + 1 == iteration_count;
            let active_channels: Vec<(MidiChannel, u8)> = pedal_state
                .iter()
                .filter(|(_, val)| **val >= SUSTAIN_ON_THRESHOLD)
                .map(|(ch, val)| (*ch, *val))
                .collect();

            for (ch, held_value) in active_channels {
                match window.pedal_policy {
                    SustainPedalWrapPolicy::ReleaseBeforeWrap => {
                        let rel_tick = wrap_tick
                            .saturating_sub(window.guard_lead_ticks)
                            .max(iter_start);
                        out.push(ScheduledMidiEvent {
                            tick: rel_tick,
                            order_rank: RANK_PEDAL_RELEASE,
                            kind: ScheduledMidiEventKind::SustainPedal {
                                channel: ch,
                                value: 0,
                                loop_iteration: iter,
                                synthetic: true,
                            },
                        });
                        pedal_state.insert(ch, 0);
                        injected_releases += 1;
                    }
                    SustainPedalWrapPolicy::CarryAcrossWrap => {
                        if is_last {
                            out.push(ScheduledMidiEvent {
                                tick: window.timeline_end_tick,
                                order_rank: RANK_PEDAL_RELEASE,
                                kind: ScheduledMidiEventKind::SustainPedal {
                                    channel: ch,
                                    value: 0,
                                    loop_iteration: iter,
                                    synthetic: true,
                                },
                            });
                            pedal_state.insert(ch, 0);
                            injected_releases += 1;
                        }
                    }
                    SustainPedalWrapPolicy::ReassertAfterWrap => {
                        let rel_tick = wrap_tick
                            .saturating_sub(window.guard_lead_ticks)
                            .max(iter_start);
                        out.push(ScheduledMidiEvent {
                            tick: rel_tick,
                            order_rank: RANK_PEDAL_RELEASE,
                            kind: ScheduledMidiEventKind::SustainPedal {
                                channel: ch,
                                value: 0,
                                loop_iteration: iter,
                                synthetic: true,
                            },
                        });
                        injected_releases += 1;
                        if !is_last && wrap_tick < window.timeline_end_tick {
                            out.push(ScheduledMidiEvent {
                                tick: wrap_tick,
                                order_rank: RANK_PEDAL_ASSERT,
                                kind: ScheduledMidiEventKind::SustainPedal {
                                    channel: ch,
                                    value: held_value,
                                    loop_iteration: iter + 1,
                                    synthetic: true,
                                },
                            });
                        } else {
                            pedal_state.insert(ch, 0);
                        }
                    }
                }
            }
        }

        Ok(injected_releases)
    }

    fn enforce_voice_limit(
        events: Vec<ScheduledMidiEvent>,
        max_active_voices: u32,
    ) -> (Vec<ScheduledMidiEvent>, usize, usize, usize) {
        let mut active: BTreeMap<VoiceKey, ActiveVoiceRecord> = BTreeMap::new();
        let mut final_events = Vec::with_capacity(events.len());
        let mut reclaim_count = 0usize;
        let mut peak_voices = 0usize;
        let cap = max_active_voices as usize;

        for ev in events {
            match &ev.kind {
                ScheduledMidiEventKind::NoteOn {
                    note_id,
                    channel,
                    pitch,
                    loop_iteration,
                    ..
                } => {
                    while active.len() >= cap {
                        let Some(oldest_key) = active
                            .iter()
                            .min_by_key(|(_, rec)| {
                                (rec.start_tick, rec.loop_iteration, rec.note_id.0)
                            })
                            .map(|(k, _)| *k)
                        else {
                            break;
                        };
                        if let Some(stolen) = active.remove(&oldest_key) {
                            final_events.push(ScheduledMidiEvent {
                                tick: ev.tick,
                                order_rank: RANK_NOTE_OFF_PRE,
                                kind: ScheduledMidiEventKind::NoteOff {
                                    note_id: stolen.note_id,
                                    channel: stolen.channel,
                                    pitch: stolen.pitch,
                                    loop_iteration: stolen.loop_iteration,
                                    injected: true,
                                    reason: Some(NoteOffInjectionReason::VoiceLimitReclaim),
                                },
                            });
                            reclaim_count += 1;
                        }
                    }
                    let key = VoiceKey {
                        channel: *channel,
                        pitch: *pitch,
                        loop_iteration: *loop_iteration,
                        note_id: *note_id,
                    };
                    active.insert(
                        key,
                        ActiveVoiceRecord {
                            note_id: *note_id,
                            channel: *channel,
                            pitch: *pitch,
                            loop_iteration: *loop_iteration,
                            start_tick: ev.tick,
                        },
                    );
                    if active.len() > peak_voices {
                        peak_voices = active.len();
                    }
                    final_events.push(ev);
                }
                ScheduledMidiEventKind::NoteOff {
                    note_id,
                    channel,
                    pitch,
                    loop_iteration,
                    ..
                } => {
                    let key = VoiceKey {
                        channel: *channel,
                        pitch: *pitch,
                        loop_iteration: *loop_iteration,
                        note_id: *note_id,
                    };
                    if active.remove(&key).is_some() {
                        final_events.push(ev);
                    }
                }
                ScheduledMidiEventKind::SustainPedal { .. } => {
                    final_events.push(ev);
                }
            }
        }

        let remaining = active.len();
        (final_events, reclaim_count, peak_voices, remaining)
    }
}

#[cfg(test)]
mod tests;
