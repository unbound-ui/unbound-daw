use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u32 = 960;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VALUE: u8 = 127;
const DEFAULT_MAX_ACTIVE_VOICES: usize = 512;

pub fn canonical_ppq() -> u32 {
    CANONICAL_PPQ
}

pub fn default_max_active_voices() -> usize {
    DEFAULT_MAX_ACTIVE_VOICES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteFilterError {
    InvalidChannel {
        channel: u8,
    },
    InvalidPitch {
        pitch: u8,
    },
    InvalidPitchRange {
        min_pitch: u8,
        max_pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidMaxActiveVoices {
        max_active_voices: usize,
    },
    NonMonotonicTick {
        previous_tick: u64,
        current_tick: u64,
    },
    VoiceLimitExceeded {
        max_voices: usize,
    },
    TickOverflow {
        raw_tick: u64,
        source_ppq: u32,
    },
}

impl fmt::Display for NoteFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道索引 {channel} 超出有效范围 0..=15")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "MIDI 音高 {pitch} 超出有效范围 0..=127")
            }
            Self::InvalidPitchRange {
                min_pitch,
                max_pitch,
            } => {
                write!(f, "音高键区下限 {min_pitch} 不能高于上限 {max_pitch}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度 {velocity} 超出有效范围 0..=127")
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(f, "力度门限下限 {min_velocity} 不能高于上限 {max_velocity}")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "时间基准 PPQ={ppq} 无效，必须大于 0")
            }
            Self::InvalidMaxActiveVoices { max_active_voices } => {
                write!(f, "活动发声追踪上限 {max_active_voices} 无效，必须大于 0")
            }
            Self::NonMonotonicTick {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "事件时刻 {current_tick} 早于上一事件时刻 {previous_tick}"
                )
            }
            Self::VoiceLimitExceeded { max_voices } => {
                write!(f, "活动发声追踪容量已达上限 {max_voices}")
            }
            Self::TickOverflow {
                raw_tick,
                source_ppq,
            } => {
                write!(
                    f,
                    "将时刻 {raw_tick}（源 PPQ={source_ppq}）换算至 PPQ=960 时发生整数溢出"
                )
            }
        }
    }
}

impl std::error::Error for NoteFilterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterPolarity {
    PassInside,
    BlockInside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityGateMode {
    Drop,
    Clamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteFilterSpec {
    pub channel_mask: u16,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub pitch_polarity: FilterPolarity,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub velocity_mode: VelocityGateMode,
    pub treat_zero_velocity_as_note_off: bool,
    pub suppress_orphan_note_off: bool,
    pub retrigger_closes_previous: bool,
    pub max_active_voices: usize,
}

impl NoteFilterSpec {
    pub fn pass_all() -> Self {
        Self {
            channel_mask: u16::MAX,
            min_pitch: 0,
            max_pitch: MAX_MIDI_VALUE,
            pitch_polarity: FilterPolarity::PassInside,
            min_velocity: 1,
            max_velocity: MAX_MIDI_VALUE,
            velocity_mode: VelocityGateMode::Drop,
            treat_zero_velocity_as_note_off: true,
            suppress_orphan_note_off: true,
            retrigger_closes_previous: true,
            max_active_voices: DEFAULT_MAX_ACTIVE_VOICES,
        }
    }

    pub fn validate(&self) -> Result<(), NoteFilterError> {
        if self.min_pitch > MAX_MIDI_VALUE {
            return Err(NoteFilterError::InvalidPitch {
                pitch: self.min_pitch,
            });
        }
        if self.max_pitch > MAX_MIDI_VALUE {
            return Err(NoteFilterError::InvalidPitch {
                pitch: self.max_pitch,
            });
        }
        if self.min_pitch > self.max_pitch {
            return Err(NoteFilterError::InvalidPitchRange {
                min_pitch: self.min_pitch,
                max_pitch: self.max_pitch,
            });
        }
        if self.min_velocity > MAX_MIDI_VALUE {
            return Err(NoteFilterError::InvalidVelocity {
                velocity: self.min_velocity,
            });
        }
        if self.max_velocity > MAX_MIDI_VALUE {
            return Err(NoteFilterError::InvalidVelocity {
                velocity: self.max_velocity,
            });
        }
        if self.min_velocity > self.max_velocity {
            return Err(NoteFilterError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        if self.max_active_voices == 0 {
            return Err(NoteFilterError::InvalidMaxActiveVoices {
                max_active_voices: self.max_active_voices,
            });
        }
        Ok(())
    }

    pub fn allows_channel(&self, channel: u8) -> bool {
        if channel > MAX_MIDI_CHANNEL {
            return false;
        }
        (self.channel_mask & (1_u16 << u32::from(channel))) != 0
    }

    pub fn allows_pitch(&self, pitch: u8) -> bool {
        let inside = pitch >= self.min_pitch && pitch <= self.max_pitch;
        match self.pitch_polarity {
            FilterPolarity::PassInside => inside,
            FilterPolarity::BlockInside => !inside,
        }
    }

    pub fn evaluate_velocity(&self, velocity: u8) -> Option<u8> {
        if velocity >= self.min_velocity && velocity <= self.max_velocity {
            return Some(velocity);
        }
        match self.velocity_mode {
            VelocityGateMode::Drop => None,
            VelocityGateMode::Clamp => Some(velocity.clamp(self.min_velocity, self.max_velocity)),
        }
    }
}

pub fn normalize_tick_to_ppq960(raw_tick: u64, source_ppq: u32) -> Result<u64, NoteFilterError> {
    if source_ppq == 0 {
        return Err(NoteFilterError::InvalidPpq { ppq: source_ppq });
    }
    if source_ppq == CANONICAL_PPQ {
        return Ok(raw_tick);
    }
    let numerator = u128::from(raw_tick)
        .checked_mul(u128::from(CANONICAL_PPQ))
        .ok_or(NoteFilterError::TickOverflow {
            raw_tick,
            source_ppq,
        })?;
    let denom = u128::from(source_ppq);
    let rounded = numerator
        .checked_add(denom / 2)
        .ok_or(NoteFilterError::TickOverflow {
            raw_tick,
            source_ppq,
        })?
        / denom;
    u64::try_from(rounded).map_err(|_| NoteFilterError::TickOverflow {
        raw_tick,
        source_ppq,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteKey {
    pub channel: u8,
    pub pitch: u8,
}

impl NoteKey {
    pub fn new(channel: u8, pitch: u8) -> Result<Self, NoteFilterError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(NoteFilterError::InvalidChannel { channel });
        }
        if pitch > MAX_MIDI_VALUE {
            return Err(NoteFilterError::InvalidPitch { pitch });
        }
        Ok(Self { channel, pitch })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiNoteEventKind {
    NoteOn { velocity: u8 },
    NoteOff { release_velocity: u8 },
    AllNotesOff,
    AllSoundOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub tick: u64,
    pub channel: u8,
    pub pitch: u8,
    pub kind: MidiNoteEventKind,
}

impl MidiNoteEvent {
    pub fn note_on(tick: u64, channel: u8, pitch: u8, velocity: u8) -> Self {
        Self {
            tick,
            channel,
            pitch,
            kind: MidiNoteEventKind::NoteOn { velocity },
        }
    }

    pub fn note_off(tick: u64, channel: u8, pitch: u8, release_velocity: u8) -> Self {
        Self {
            tick,
            channel,
            pitch,
            kind: MidiNoteEventKind::NoteOff { release_velocity },
        }
    }

    pub fn all_notes_off(tick: u64, channel: u8) -> Self {
        Self {
            tick,
            channel,
            pitch: 0,
            kind: MidiNoteEventKind::AllNotesOff,
        }
    }

    pub fn all_sound_off(tick: u64, channel: u8) -> Self {
        Self {
            tick,
            channel,
            pitch: 0,
            kind: MidiNoteEventKind::AllSoundOff,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteState {
    pub note_on_tick: u64,
    pub original_velocity: u8,
    pub effective_velocity: u8,
    pub active_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterDisposition {
    Passed,
    PassedVelocityClamped {
        original_velocity: u8,
        effective_velocity: u8,
    },
    FilteredChannel,
    FilteredPitchRange,
    FilteredVelocityGate,
    SuppressedOrphanNoteOff,
    PassedNoteOffForActiveVoice,
    PanicFlushed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredEventOutput {
    pub emitted: Vec<MidiNoteEvent>,
    pub disposition: FilterDisposition,
    pub recovered_stuck_count: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FilterTelemetry {
    pub total_events: u64,
    pub passed_note_on: u64,
    pub passed_note_off: u64,
    pub clamped_note_on: u64,
    pub dropped_channel: u64,
    pub dropped_pitch: u64,
    pub dropped_velocity: u64,
    pub suppressed_orphan_note_off: u64,
    pub auto_closed_retrigger: u64,
    pub panic_flushed_note_off: u64,
    pub zero_velocity_converted_off: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub unclosed_keys: BTreeSet<NoteKey>,
    pub orphan_note_off_count: u64,
    pub passed_event_count: usize,
}

#[derive(Debug, Clone)]
pub struct NoteFilterTracker {
    spec: NoteFilterSpec,
    active_voices: BTreeMap<NoteKey, ActiveNoteState>,
    filtered_keys_seen: BTreeSet<NoteKey>,
    last_tick: Option<u64>,
    telemetry: FilterTelemetry,
}

impl NoteFilterTracker {
    pub fn new(spec: NoteFilterSpec) -> Result<Self, NoteFilterError> {
        spec.validate()?;
        Ok(Self {
            spec,
            active_voices: BTreeMap::new(),
            filtered_keys_seen: BTreeSet::new(),
            last_tick: None,
            telemetry: FilterTelemetry::default(),
        })
    }

    pub fn spec(&self) -> &NoteFilterSpec {
        &self.spec
    }

    pub fn telemetry(&self) -> &FilterTelemetry {
        &self.telemetry
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn active_keys(&self) -> BTreeSet<NoteKey> {
        self.active_voices.keys().copied().collect()
    }

    pub fn filtered_keys_seen(&self) -> &BTreeSet<NoteKey> {
        &self.filtered_keys_seen
    }

    pub fn is_note_active(&self, channel: u8, pitch: u8) -> bool {
        matches!(
            NoteKey::new(channel, pitch),
            Ok(key) if self.active_voices.contains_key(&key)
        )
    }

    pub fn reset(&mut self) {
        self.active_voices.clear();
        self.filtered_keys_seen.clear();
        self.last_tick = None;
        self.telemetry = FilterTelemetry::default();
    }

    pub fn update_spec(
        &mut self,
        next_spec: NoteFilterSpec,
        tick: u64,
    ) -> Result<(), NoteFilterError> {
        next_spec.validate()?;
        self.advance_tick(tick)?;
        self.spec = next_spec;
        Ok(())
    }

    pub fn process_event(
        &mut self,
        event: MidiNoteEvent,
    ) -> Result<FilteredEventOutput, NoteFilterError> {
        if event.channel > MAX_MIDI_CHANNEL {
            return Err(NoteFilterError::InvalidChannel {
                channel: event.channel,
            });
        }
        self.advance_tick(event.tick)?;
        self.telemetry.total_events = self.telemetry.total_events.saturating_add(1);

        match event.kind {
            MidiNoteEventKind::AllNotesOff | MidiNoteEventKind::AllSoundOff => {
                let emitted = self.flush_channel_internal(event.channel, event.tick);
                let recovered_stuck_count = emitted.len();
                Ok(FilteredEventOutput {
                    emitted,
                    disposition: FilterDisposition::PanicFlushed,
                    recovered_stuck_count,
                })
            }
            MidiNoteEventKind::NoteOn { velocity } => {
                if event.pitch > MAX_MIDI_VALUE {
                    return Err(NoteFilterError::InvalidPitch { pitch: event.pitch });
                }
                if velocity > MAX_MIDI_VALUE {
                    return Err(NoteFilterError::InvalidVelocity { velocity });
                }
                if velocity == 0 && self.spec.treat_zero_velocity_as_note_off {
                    self.telemetry.zero_velocity_converted_off =
                        self.telemetry.zero_velocity_converted_off.saturating_add(1);
                    return Ok(self.handle_note_off(event.tick, event.channel, event.pitch, 0));
                }
                self.handle_note_on(event.tick, event.channel, event.pitch, velocity)
            }
            MidiNoteEventKind::NoteOff { release_velocity } => {
                if event.pitch > MAX_MIDI_VALUE {
                    return Err(NoteFilterError::InvalidPitch { pitch: event.pitch });
                }
                if release_velocity > MAX_MIDI_VALUE {
                    return Err(NoteFilterError::InvalidVelocity {
                        velocity: release_velocity,
                    });
                }
                Ok(self.handle_note_off(event.tick, event.channel, event.pitch, release_velocity))
            }
        }
    }

    pub fn process_batch(
        &mut self,
        events: &[MidiNoteEvent],
    ) -> Result<Vec<MidiNoteEvent>, NoteFilterError> {
        let mut out = Vec::new();
        for event in events {
            let result = self.process_event(*event)?;
            out.extend(result.emitted);
        }
        Ok(out)
    }

    pub fn flush_channel(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<Vec<MidiNoteEvent>, NoteFilterError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(NoteFilterError::InvalidChannel { channel });
        }
        self.advance_tick(tick)?;
        Ok(self.flush_channel_internal(channel, tick))
    }

    pub fn flush_all_notes_off(
        &mut self,
        tick: u64,
    ) -> Result<Vec<MidiNoteEvent>, NoteFilterError> {
        self.advance_tick(tick)?;
        let keys: Vec<NoteKey> = self.active_voices.keys().copied().collect();
        self.active_voices.clear();
        let mut emitted = Vec::with_capacity(keys.len());
        for key in keys {
            emitted.push(MidiNoteEvent::note_off(tick, key.channel, key.pitch, 0));
            self.telemetry.panic_flushed_note_off =
                self.telemetry.panic_flushed_note_off.saturating_add(1);
        }
        Ok(emitted)
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), NoteFilterError> {
        if let Some(previous_tick) = self.last_tick
            && tick < previous_tick
        {
            return Err(NoteFilterError::NonMonotonicTick {
                previous_tick,
                current_tick: tick,
            });
        }
        self.last_tick = Some(tick);
        Ok(())
    }

    fn flush_channel_internal(&mut self, channel: u8, tick: u64) -> Vec<MidiNoteEvent> {
        let keys: Vec<NoteKey> = self
            .active_voices
            .keys()
            .copied()
            .filter(|k| k.channel == channel)
            .collect();
        let mut emitted = Vec::with_capacity(keys.len());
        for key in keys {
            self.active_voices.remove(&key);
            emitted.push(MidiNoteEvent::note_off(tick, key.channel, key.pitch, 0));
            self.telemetry.panic_flushed_note_off =
                self.telemetry.panic_flushed_note_off.saturating_add(1);
        }
        emitted
    }

    fn handle_note_on(
        &mut self,
        tick: u64,
        channel: u8,
        pitch: u8,
        velocity: u8,
    ) -> Result<FilteredEventOutput, NoteFilterError> {
        let key = NoteKey { channel, pitch };

        if !self.spec.allows_channel(channel) {
            self.telemetry.dropped_channel = self.telemetry.dropped_channel.saturating_add(1);
            self.filtered_keys_seen.insert(key);
            return Ok(FilteredEventOutput {
                emitted: Vec::new(),
                disposition: FilterDisposition::FilteredChannel,
                recovered_stuck_count: 0,
            });
        }

        if !self.spec.allows_pitch(pitch) {
            self.telemetry.dropped_pitch = self.telemetry.dropped_pitch.saturating_add(1);
            self.filtered_keys_seen.insert(key);
            return Ok(FilteredEventOutput {
                emitted: Vec::new(),
                disposition: FilterDisposition::FilteredPitchRange,
                recovered_stuck_count: 0,
            });
        }

        let effective_velocity = match self.spec.evaluate_velocity(velocity) {
            Some(v) => v,
            None => {
                self.telemetry.dropped_velocity = self.telemetry.dropped_velocity.saturating_add(1);
                self.filtered_keys_seen.insert(key);
                return Ok(FilteredEventOutput {
                    emitted: Vec::new(),
                    disposition: FilterDisposition::FilteredVelocityGate,
                    recovered_stuck_count: 0,
                });
            }
        };

        let mut emitted = Vec::with_capacity(2);
        let mut recovered_stuck_count = 0_usize;

        if let Some(existing) = self.active_voices.get_mut(&key) {
            if self.spec.retrigger_closes_previous {
                emitted.push(MidiNoteEvent::note_off(tick, channel, pitch, 0));
                self.telemetry.auto_closed_retrigger =
                    self.telemetry.auto_closed_retrigger.saturating_add(1);
                recovered_stuck_count = 1;
                existing.note_on_tick = tick;
                existing.original_velocity = velocity;
                existing.effective_velocity = effective_velocity;
                existing.active_count = 1;
            } else {
                existing.note_on_tick = tick;
                existing.original_velocity = velocity;
                existing.effective_velocity = effective_velocity;
                existing.active_count = existing.active_count.saturating_add(1);
            }
        } else {
            if self.active_voices.len() >= self.spec.max_active_voices {
                return Err(NoteFilterError::VoiceLimitExceeded {
                    max_voices: self.spec.max_active_voices,
                });
            }
            self.active_voices.insert(
                key,
                ActiveNoteState {
                    note_on_tick: tick,
                    original_velocity: velocity,
                    effective_velocity,
                    active_count: 1,
                },
            );
        }

        emitted.push(MidiNoteEvent::note_on(
            tick,
            channel,
            pitch,
            effective_velocity,
        ));
        self.telemetry.passed_note_on = self.telemetry.passed_note_on.saturating_add(1);

        let disposition = if effective_velocity != velocity {
            self.telemetry.clamped_note_on = self.telemetry.clamped_note_on.saturating_add(1);
            FilterDisposition::PassedVelocityClamped {
                original_velocity: velocity,
                effective_velocity,
            }
        } else {
            FilterDisposition::Passed
        };

        Ok(FilteredEventOutput {
            emitted,
            disposition,
            recovered_stuck_count,
        })
    }

    fn handle_note_off(
        &mut self,
        tick: u64,
        channel: u8,
        pitch: u8,
        release_velocity: u8,
    ) -> FilteredEventOutput {
        let key = NoteKey { channel, pitch };

        if let Some(state) = self.active_voices.get_mut(&key) {
            if state.active_count > 1 {
                state.active_count -= 1;
                self.telemetry.passed_note_off = self.telemetry.passed_note_off.saturating_add(1);
                return FilteredEventOutput {
                    emitted: vec![MidiNoteEvent::note_off(
                        tick,
                        channel,
                        pitch,
                        release_velocity,
                    )],
                    disposition: FilterDisposition::PassedNoteOffForActiveVoice,
                    recovered_stuck_count: 0,
                };
            }
            self.active_voices.remove(&key);
            self.telemetry.passed_note_off = self.telemetry.passed_note_off.saturating_add(1);
            return FilteredEventOutput {
                emitted: vec![MidiNoteEvent::note_off(
                    tick,
                    channel,
                    pitch,
                    release_velocity,
                )],
                disposition: FilterDisposition::PassedNoteOffForActiveVoice,
                recovered_stuck_count: 0,
            };
        }

        if self.spec.suppress_orphan_note_off {
            self.telemetry.suppressed_orphan_note_off =
                self.telemetry.suppressed_orphan_note_off.saturating_add(1);
            return FilteredEventOutput {
                emitted: Vec::new(),
                disposition: FilterDisposition::SuppressedOrphanNoteOff,
                recovered_stuck_count: 0,
            };
        }

        self.telemetry.passed_note_off = self.telemetry.passed_note_off.saturating_add(1);
        FilteredEventOutput {
            emitted: vec![MidiNoteEvent::note_off(
                tick,
                channel,
                pitch,
                release_velocity,
            )],
            disposition: FilterDisposition::Passed,
            recovered_stuck_count: 0,
        }
    }
}

pub fn audit_stream(
    spec: &NoteFilterSpec,
    events: &[MidiNoteEvent],
) -> Result<AuditReport, NoteFilterError> {
    let mut tracker = NoteFilterTracker::new(*spec)?;
    let passed = tracker.process_batch(events)?;
    Ok(AuditReport {
        unclosed_keys: tracker.active_keys(),
        orphan_note_off_count: tracker.telemetry().suppressed_orphan_note_off,
        passed_event_count: passed.len(),
    })
}

#[cfg(test)]
mod tests;
