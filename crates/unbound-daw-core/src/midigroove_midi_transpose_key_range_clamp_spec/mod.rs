use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_KEY_MIN: u8 = 0;
const MIDI_KEY_MAX: u8 = 127;
const SEMITONES_PER_OCTAVE: i32 = 12;
const MIDI_CHANNEL_MIN: u8 = 0;
const MIDI_CHANNEL_MAX: u8 = 15;
const GM_DRUM_CHANNEL: u8 = 9;
const MIN_TRANSPOSE_SEMITONES: i32 = -127;
const MAX_TRANSPOSE_SEMITONES: i32 = 127;
const MAX_EVENTS_PER_BATCH: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyRangeError {
    InvalidKeyRange { low: u8, high: u8 },
    KeyOutOfRange { key: u8 },
    ChannelOutOfRange { channel: u8 },
    TransposeOutOfRange { semitones: i32, min: i32, max: i32 },
    BatchTooLarge { count: usize, max: usize },
}

impl fmt::Display for KeyRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeyRange { low, high } => {
                write!(f, "键位范围无效：下界 {low} 大于上界 {high} 或超出 0..=127")
            }
            Self::KeyOutOfRange { key } => {
                write!(f, "MIDI 键号超出合法范围 0..=127：{key}")
            }
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道超出合法范围 0..=15：{channel}")
            }
            Self::TransposeOutOfRange {
                semitones,
                min,
                max,
            } => {
                write!(f, "移调半音数超出允许范围 {min}..={max}：{semitones}")
            }
            Self::BatchTooLarge { count, max } => {
                write!(f, "单批音符事件数量超出上限 {max}：{count}")
            }
        }
    }
}

impl std::error::Error for KeyRangeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyClampMode {
    OctaveFold,
    HardClamp,
    DropOutOfRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumChannelPolicy {
    BypassAllChannels,
    StrictGmDrumOnly,
    PreserveWhitelist { channels: BTreeSet<u8> },
}

impl DrumChannelPolicy {
    pub fn default_gm_whitelist() -> Self {
        let mut channels = BTreeSet::new();
        channels.insert(GM_DRUM_CHANNEL);
        Self::PreserveWhitelist { channels }
    }

    pub fn from_channels(channels: &[u8]) -> Result<Self, KeyRangeError> {
        let mut set = BTreeSet::new();
        for &channel in channels {
            validate_channel(channel)?;
            set.insert(channel);
        }
        Ok(Self::PreserveWhitelist { channels: set })
    }

    pub fn validate(&self) -> Result<(), KeyRangeError> {
        if let Self::PreserveWhitelist { channels } = self {
            for &channel in channels {
                validate_channel(channel)?;
            }
        }
        Ok(())
    }

    pub fn add_channel(&mut self, channel: u8) -> Result<(), KeyRangeError> {
        validate_channel(channel)?;
        match self {
            Self::PreserveWhitelist { channels } => {
                channels.insert(channel);
            }
            Self::StrictGmDrumOnly => {
                let mut channels = BTreeSet::new();
                channels.insert(GM_DRUM_CHANNEL);
                channels.insert(channel);
                *self = Self::PreserveWhitelist { channels };
            }
            Self::BypassAllChannels => {
                let mut channels = BTreeSet::new();
                channels.insert(channel);
                *self = Self::PreserveWhitelist { channels };
            }
        }
        Ok(())
    }

    pub fn whitelist_snapshot(&self) -> BTreeSet<u8> {
        match self {
            Self::BypassAllChannels => BTreeSet::new(),
            Self::StrictGmDrumOnly => {
                let mut set = BTreeSet::new();
                set.insert(GM_DRUM_CHANNEL);
                set
            }
            Self::PreserveWhitelist { channels } => channels.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRangeSpec {
    low: u8,
    high: u8,
}

impl KeyRangeSpec {
    pub fn new(low: u8, high: u8) -> Result<Self, KeyRangeError> {
        if low > high || high > MIDI_KEY_MAX {
            return Err(KeyRangeError::InvalidKeyRange { low, high });
        }
        Ok(Self { low, high })
    }

    pub fn full_midi() -> Self {
        Self {
            low: MIDI_KEY_MIN,
            high: MIDI_KEY_MAX,
        }
    }

    pub fn piano_88() -> Self {
        Self { low: 21, high: 108 }
    }

    pub fn low(&self) -> u8 {
        self.low
    }

    pub fn high(&self) -> u8 {
        self.high
    }

    pub fn contains(&self, key: u8) -> bool {
        key >= self.low && key <= self.high
    }

    pub fn span(&self) -> u8 {
        self.high.saturating_sub(self.low)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransposeSpec {
    semitones: i32,
    key_range: KeyRangeSpec,
    clamp_mode: KeyClampMode,
    drum_policy: DrumChannelPolicy,
}

impl TransposeSpec {
    pub fn new(
        semitones: i32,
        key_range: KeyRangeSpec,
        clamp_mode: KeyClampMode,
        drum_policy: DrumChannelPolicy,
    ) -> Result<Self, KeyRangeError> {
        let spec = Self {
            semitones,
            key_range,
            clamp_mode,
            drum_policy,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), KeyRangeError> {
        if self.semitones < MIN_TRANSPOSE_SEMITONES || self.semitones > MAX_TRANSPOSE_SEMITONES {
            return Err(KeyRangeError::TransposeOutOfRange {
                semitones: self.semitones,
                min: MIN_TRANSPOSE_SEMITONES,
                max: MAX_TRANSPOSE_SEMITONES,
            });
        }
        self.drum_policy.validate()
    }

    pub fn semitones(&self) -> i32 {
        self.semitones
    }

    pub fn key_range(&self) -> KeyRangeSpec {
        self.key_range
    }

    pub fn clamp_mode(&self) -> KeyClampMode {
        self.clamp_mode
    }

    pub fn drum_policy(&self) -> &DrumChannelPolicy {
        &self.drum_policy
    }

    pub fn with_drum_channel(mut self, channel: u8) -> Result<Self, KeyRangeError> {
        self.drum_policy.add_channel(channel)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub channel: u8,
    pub key: u8,
    pub velocity: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransposeOutcomeKind {
    Transposed,
    OctaveFolded,
    HardClamped,
    Dropped,
    BypassedDrumChannel,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeOutcome {
    pub kind: TransposeOutcomeKind,
    pub original_key: u8,
    pub result_key: Option<u8>,
    pub octave_shifts: i32,
    pub effective_delta: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransposeBatchStats {
    pub total: usize,
    pub transposed: usize,
    pub octave_folded: usize,
    pub hard_clamped: usize,
    pub dropped: usize,
    pub bypassed_drum: usize,
    pub unchanged: usize,
    pub by_channel: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransposeBatchResult {
    pub events: Vec<MidiNoteEvent>,
    pub outcomes: Vec<TransposeOutcome>,
    pub stats: TransposeBatchStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelAuditEntry {
    pub channel: u8,
    pub is_protected: bool,
    pub note_count: usize,
    pub min_result_key: Option<u8>,
    pub max_result_key: Option<u8>,
}

pub fn validate_channel(channel: u8) -> Result<(), KeyRangeError> {
    if channel > MIDI_CHANNEL_MAX || channel < MIDI_CHANNEL_MIN {
        return Err(KeyRangeError::ChannelOutOfRange { channel });
    }
    Ok(())
}

pub fn validate_key(key: u8) -> Result<(), KeyRangeError> {
    if key > MIDI_KEY_MAX {
        return Err(KeyRangeError::KeyOutOfRange { key });
    }
    Ok(())
}

pub fn is_channel_protected(
    channel: u8,
    policy: &DrumChannelPolicy,
) -> Result<bool, KeyRangeError> {
    validate_channel(channel)?;
    policy.validate()?;
    let protected = match policy {
        DrumChannelPolicy::BypassAllChannels => false,
        DrumChannelPolicy::StrictGmDrumOnly => channel == GM_DRUM_CHANNEL,
        DrumChannelPolicy::PreserveWhitelist { channels } => channels.contains(&channel),
    };
    Ok(protected)
}

pub fn fold_key_into_range(raw_key: i32, range: KeyRangeSpec) -> (u8, i32, bool) {
    let low = i32::from(range.low());
    let high = i32::from(range.high());
    if raw_key >= low && raw_key <= high {
        return (raw_key as u8, 0, false);
    }
    if raw_key < low {
        let deficit = low.saturating_sub(raw_key);
        let octaves = deficit.saturating_add(SEMITONES_PER_OCTAVE - 1) / SEMITONES_PER_OCTAVE;
        let folded = raw_key.saturating_add(octaves.saturating_mul(SEMITONES_PER_OCTAVE));
        if folded > high {
            return (range.high(), octaves, true);
        }
        return (folded as u8, octaves, false);
    }
    let excess = raw_key.saturating_sub(high);
    let octaves = excess.saturating_add(SEMITONES_PER_OCTAVE - 1) / SEMITONES_PER_OCTAVE;
    let folded = raw_key.saturating_sub(octaves.saturating_mul(SEMITONES_PER_OCTAVE));
    if folded < low {
        return (range.low(), -octaves, true);
    }
    (folded as u8, -octaves, false)
}

pub fn apply_transpose_to_event(
    event: &MidiNoteEvent,
    spec: &TransposeSpec,
) -> Result<TransposeOutcome, KeyRangeError> {
    spec.validate()?;
    validate_channel(event.channel)?;
    validate_key(event.key)?;

    if is_channel_protected(event.channel, spec.drum_policy())? {
        return Ok(TransposeOutcome {
            kind: TransposeOutcomeKind::BypassedDrumChannel,
            original_key: event.key,
            result_key: Some(event.key),
            octave_shifts: 0,
            effective_delta: Some(0),
        });
    }

    let raw_key = i32::from(event.key).saturating_add(spec.semitones());
    let range = spec.key_range();
    let low = i32::from(range.low());
    let high = i32::from(range.high());

    if raw_key >= low && raw_key <= high {
        let target = raw_key as u8;
        let kind = if target == event.key {
            TransposeOutcomeKind::Unchanged
        } else {
            TransposeOutcomeKind::Transposed
        };
        return Ok(TransposeOutcome {
            kind,
            original_key: event.key,
            result_key: Some(target),
            octave_shifts: 0,
            effective_delta: Some(i32::from(target) - i32::from(event.key)),
        });
    }

    match spec.clamp_mode() {
        KeyClampMode::OctaveFold => {
            let (target, shifts, hard_clamped) = fold_key_into_range(raw_key, range);
            let kind = if hard_clamped {
                TransposeOutcomeKind::HardClamped
            } else {
                TransposeOutcomeKind::OctaveFolded
            };
            Ok(TransposeOutcome {
                kind,
                original_key: event.key,
                result_key: Some(target),
                octave_shifts: shifts,
                effective_delta: Some(i32::from(target) - i32::from(event.key)),
            })
        }
        KeyClampMode::HardClamp => {
            let target = raw_key.clamp(low, high) as u8;
            Ok(TransposeOutcome {
                kind: TransposeOutcomeKind::HardClamped,
                original_key: event.key,
                result_key: Some(target),
                octave_shifts: 0,
                effective_delta: Some(i32::from(target) - i32::from(event.key)),
            })
        }
        KeyClampMode::DropOutOfRange => Ok(TransposeOutcome {
            kind: TransposeOutcomeKind::Dropped,
            original_key: event.key,
            result_key: None,
            octave_shifts: 0,
            effective_delta: None,
        }),
    }
}

pub fn apply_transpose_batch(
    events: &[MidiNoteEvent],
    spec: &TransposeSpec,
) -> Result<TransposeBatchResult, KeyRangeError> {
    spec.validate()?;
    if events.len() > MAX_EVENTS_PER_BATCH {
        return Err(KeyRangeError::BatchTooLarge {
            count: events.len(),
            max: MAX_EVENTS_PER_BATCH,
        });
    }

    let mut out_events = Vec::with_capacity(events.len());
    let mut outcomes = Vec::with_capacity(events.len());
    let mut stats = TransposeBatchStats {
        total: events.len(),
        ..TransposeBatchStats::default()
    };

    for event in events {
        let outcome = apply_transpose_to_event(event, spec)?;
        *stats.by_channel.entry(event.channel).or_insert(0) += 1;
        match outcome.kind {
            TransposeOutcomeKind::Transposed => stats.transposed += 1,
            TransposeOutcomeKind::OctaveFolded => stats.octave_folded += 1,
            TransposeOutcomeKind::HardClamped => stats.hard_clamped += 1,
            TransposeOutcomeKind::Dropped => stats.dropped += 1,
            TransposeOutcomeKind::BypassedDrumChannel => stats.bypassed_drum += 1,
            TransposeOutcomeKind::Unchanged => stats.unchanged += 1,
        }
        if let Some(result_key) = outcome.result_key {
            out_events.push(MidiNoteEvent {
                channel: event.channel,
                key: result_key,
                velocity: event.velocity,
                tick: event.tick,
            });
        }
        outcomes.push(outcome);
    }

    Ok(TransposeBatchResult {
        events: out_events,
        outcomes,
        stats,
    })
}

pub fn audit_channels(
    result: &TransposeBatchResult,
    policy: &DrumChannelPolicy,
) -> Result<BTreeMap<u8, ChannelAuditEntry>, KeyRangeError> {
    policy.validate()?;
    let mut entries = BTreeMap::new();
    for event in &result.events {
        let protected = is_channel_protected(event.channel, policy)?;
        let entry = entries.entry(event.channel).or_insert(ChannelAuditEntry {
            channel: event.channel,
            is_protected: protected,
            note_count: 0,
            min_result_key: None,
            max_result_key: None,
        });
        entry.note_count += 1;
        entry.min_result_key = Some(
            entry
                .min_result_key
                .map_or(event.key, |prev| prev.min(event.key)),
        );
        entry.max_result_key = Some(
            entry
                .max_result_key
                .map_or(event.key, |prev| prev.max(event.key)),
        );
    }
    Ok(entries)
}

#[cfg(test)]
mod tests;
