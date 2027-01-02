use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CHORD_VOICES: usize = 16;
const MIN_INTERVAL_SEMITONES: i8 = -48;
const MAX_INTERVAL_SEMITONES: i8 = 48;
const SEMITONES_PER_OCTAVE: i16 = 12;
const FULL_SCALE_MASK_BITS: u16 = 0x0FFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordTriggerError {
    InvalidTriggerKey { key: u8 },
    InvalidNoteNumber { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidChannel { channel: u8 },
    EmptyChordIntervals,
    TooManyChordNotes { count: usize, max: usize },
    InvalidInversion { inversion: u8, note_count: usize },
    IntervalOutOfRange { semitones: i8 },
    TriggerMappingNotFound { key: u8, channel: u8 },
    RangeBoundsInvalid { low: u8, high: u8 },
    PitchOutOfMidiRange { raw_note: i16 },
    InvalidMaxPolyphony { value: usize },
    DuplicateMappingKey { key: u8, channel: u8 },
    EmptyScaleMask,
    DuplicateChordNote { note: u8 },
    InvalidVelocityScale { pct: u16 },
    InvalidOctaveShift { octaves: i8 },
}

impl fmt::Display for ChordTriggerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTriggerKey { key } => {
                write!(f, "触发键位超出有效范围：{key}（允许 0..=127）")
            }
            Self::InvalidNoteNumber { note } => {
                write!(f, "音符号超出有效范围：{note}（允许 0..=127）")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值超出有效范围：{velocity}（允许 1..=127）")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "通道号超出有效范围：{channel}（允许 0..=15）")
            }
            Self::EmptyChordIntervals => write!(f, "和弦音程列表不能为空"),
            Self::TooManyChordNotes { count, max } => {
                write!(f, "和弦音符数量超过上限：{count}（最大允许 {max}）")
            }
            Self::InvalidInversion {
                inversion,
                note_count,
            } => write!(
                f,
                "转位索引无效：{inversion}（当前和弦仅含 {note_count} 个音）"
            ),
            Self::IntervalOutOfRange { semitones } => {
                write!(f, "音程偏移超出允许范围：{semitones} 半音（允许 -48..=48）")
            }
            Self::TriggerMappingNotFound { key, channel } => {
                write!(f, "未找到触发键位映射：通道 {channel}，键位 {key}")
            }
            Self::RangeBoundsInvalid { low, high } => {
                write!(
                    f,
                    "音域上下界无效：下界 {low}，上界 {high}（需满足 0 <= 下界 <= 上界 <= 127）"
                )
            }
            Self::PitchOutOfMidiRange { raw_note } => {
                write!(f, "计算音高超出 MIDI 合法范围：{raw_note}（允许 0..=127）")
            }
            Self::InvalidMaxPolyphony { value } => {
                write!(f, "最大复音数无效：{value}（必须大于 0）")
            }
            Self::DuplicateMappingKey { key, channel } => {
                write!(f, "触发键位映射重复：通道 {channel}，键位 {key}")
            }
            Self::EmptyScaleMask => write!(f, "音阶掩码不能为空（至少需启用一个音级）"),
            Self::DuplicateChordNote { note } => {
                write!(f, "防重音策略拒绝重复音符：{note}")
            }
            Self::InvalidVelocityScale { pct } => {
                write!(f, "力度缩放百分比无效：{pct}%（允许 1..=400）")
            }
            Self::InvalidOctaveShift { octaves } => {
                write!(f, "八度偏移超出允许范围：{octaves}（允许 -4..=4）")
            }
        }
    }
}

impl Error for ChordTriggerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Power5,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Diminished7,
    Major9,
    Minor9,
    Custom,
}

impl ChordQuality {
    pub fn default_intervals(self) -> Vec<i8> {
        match self {
            Self::Major => vec![0, 4, 7],
            Self::Minor => vec![0, 3, 7],
            Self::Diminished => vec![0, 3, 6],
            Self::Augmented => vec![0, 4, 8],
            Self::Sus2 => vec![0, 2, 7],
            Self::Sus4 => vec![0, 5, 7],
            Self::Power5 => vec![0, 7],
            Self::Major7 => vec![0, 4, 7, 11],
            Self::Minor7 => vec![0, 3, 7, 10],
            Self::Dominant7 => vec![0, 4, 7, 10],
            Self::HalfDiminished7 => vec![0, 3, 6, 10],
            Self::Diminished7 => vec![0, 3, 6, 9],
            Self::Major9 => vec![0, 4, 7, 11, 14],
            Self::Minor9 => vec![0, 3, 7, 10, 14],
            Self::Custom => vec![0],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Diminished => "减三和弦",
            Self::Augmented => "增三和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Power5 => "强力五和弦",
            Self::Major7 => "大七和弦",
            Self::Minor7 => "小七和弦",
            Self::Dominant7 => "属七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Diminished7 => "减七和弦",
            Self::Major9 => "大九和弦",
            Self::Minor9 => "小九和弦",
            Self::Custom => "自定义和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfRangePolicy {
    ClampToRange,
    FoldByOctave,
    DropNote,
    RejectError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InversionMode {
    Closed,
    Drop2,
    Drop3,
    OpenSpread,
    FixedBass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicatePolicy {
    KeepFirst,
    KeepHighestVelocity,
    KeepLowestVelocity,
    MergeMaxVelocity,
    RejectDuplicate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetriggerMode {
    MonoLegatoRefCount,
    StealOldest,
    BlockDuplicate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleSnapMode {
    Disabled,
    Nearest,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRole {
    Bass,
    Root,
    ChordTone,
    UpperExtension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordRangeSpec {
    pub low_note: u8,
    pub high_note: u8,
    pub policy: OutOfRangePolicy,
}

impl ChordRangeSpec {
    pub fn full_midi() -> Self {
        Self {
            low_note: 0,
            high_note: MAX_MIDI_NOTE,
            policy: OutOfRangePolicy::FoldByOctave,
        }
    }

    pub fn validate(self) -> Result<(), ChordTriggerError> {
        if self.low_note > self.high_note || self.high_note > MAX_MIDI_NOTE {
            return Err(ChordTriggerError::RangeBoundsInvalid {
                low: self.low_note,
                high: self.high_note,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordMappingRule {
    pub rule_id: u64,
    pub trigger_key: u8,
    pub channel: u8,
    pub root_offset: i8,
    pub quality: ChordQuality,
    pub intervals: Vec<i8>,
    pub inversion: u8,
    pub inversion_mode: InversionMode,
    pub octave_shift: i8,
    pub velocity_scale_pct: u16,
    pub bass_doubling: bool,
    pub range: ChordRangeSpec,
    pub scale_mask: Option<u16>,
    pub scale_snap: ScaleSnapMode,
    pub enabled: bool,
    pub label: String,
}

impl ChordMappingRule {
    pub fn from_quality(
        rule_id: u64,
        channel: u8,
        trigger_key: u8,
        quality: ChordQuality,
        label: String,
    ) -> Self {
        Self {
            rule_id,
            trigger_key,
            channel,
            root_offset: 0,
            quality,
            intervals: quality.default_intervals(),
            inversion: 0,
            inversion_mode: InversionMode::Closed,
            octave_shift: 0,
            velocity_scale_pct: 100,
            bass_doubling: false,
            range: ChordRangeSpec::full_midi(),
            scale_mask: None,
            scale_snap: ScaleSnapMode::Disabled,
            enabled: true,
            label,
        }
    }

    pub fn validate(&self) -> Result<(), ChordTriggerError> {
        validate_trigger_key(self.trigger_key)?;
        validate_channel(self.channel)?;
        if self.intervals.is_empty() {
            return Err(ChordTriggerError::EmptyChordIntervals);
        }
        let max_base = if self.bass_doubling {
            MAX_CHORD_VOICES - 1
        } else {
            MAX_CHORD_VOICES
        };
        if self.intervals.len() > max_base {
            return Err(ChordTriggerError::TooManyChordNotes {
                count: self.intervals.len() + usize::from(self.bass_doubling),
                max: MAX_CHORD_VOICES,
            });
        }
        for &semi in &self.intervals {
            if !(MIN_INTERVAL_SEMITONES..=MAX_INTERVAL_SEMITONES).contains(&semi) {
                return Err(ChordTriggerError::IntervalOutOfRange { semitones: semi });
            }
        }
        if !(MIN_INTERVAL_SEMITONES..=MAX_INTERVAL_SEMITONES).contains(&self.root_offset) {
            return Err(ChordTriggerError::IntervalOutOfRange {
                semitones: self.root_offset,
            });
        }
        if !(-4..=4).contains(&self.octave_shift) {
            return Err(ChordTriggerError::InvalidOctaveShift {
                octaves: self.octave_shift,
            });
        }
        if self.velocity_scale_pct == 0 || self.velocity_scale_pct > 400 {
            return Err(ChordTriggerError::InvalidVelocityScale {
                pct: self.velocity_scale_pct,
            });
        }
        if usize::from(self.inversion) >= self.intervals.len() {
            return Err(ChordTriggerError::InvalidInversion {
                inversion: self.inversion,
                note_count: self.intervals.len(),
            });
        }
        self.range.validate()?;
        if let Some(mask) = self.scale_mask {
            if (mask & FULL_SCALE_MASK_BITS) == 0 {
                return Err(ChordTriggerError::EmptyScaleMask);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggeredNote {
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub source_trigger_key: u8,
    pub voice_role: VoiceRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTriggerConfig {
    pub max_polyphony: usize,
    pub duplicate_policy: DuplicatePolicy,
    pub retrigger_mode: RetriggerMode,
    pub allow_passthrough_unmapped: bool,
    pub global_transpose: i8,
}

impl ChordTriggerConfig {
    pub fn default_polyphonic() -> Self {
        Self {
            max_polyphony: 32,
            duplicate_policy: DuplicatePolicy::KeepHighestVelocity,
            retrigger_mode: RetriggerMode::MonoLegatoRefCount,
            allow_passthrough_unmapped: false,
            global_transpose: 0,
        }
    }

    pub fn validate(&self) -> Result<(), ChordTriggerError> {
        if self.max_polyphony == 0 {
            return Err(ChordTriggerError::InvalidMaxPolyphony {
                value: self.max_polyphony,
            });
        }
        if !(MIN_INTERVAL_SEMITONES..=MAX_INTERVAL_SEMITONES).contains(&self.global_transpose) {
            return Err(ChordTriggerError::IntervalOutOfRange {
                semitones: self.global_transpose,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChordPlan {
    pub trigger_key: u8,
    pub root_note: u8,
    pub channel: u8,
    pub notes: Vec<TriggeredNote>,
    pub folded_count: usize,
    pub dropped_count: usize,
    pub deduped_count: usize,
    pub snapped_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmittedMidiEvent {
    NoteOn { channel: u8, note: u8, velocity: u8 },
    NoteOff { channel: u8, note: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceReleasePlan {
    pub events: Vec<EmittedMidiEvent>,
    pub suppressed_duplicates: usize,
    pub stolen_notes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveVoiceEntry {
    ref_count: usize,
    velocity: u8,
    sources: BTreeSet<u8>,
    order_seq: u64,
}

#[derive(Debug, Clone)]
pub struct ChordTriggerEngine {
    config: ChordTriggerConfig,
    rules: BTreeMap<(u8, u8), ChordMappingRule>,
    active_voices: BTreeMap<(u8, u8), ActiveVoiceEntry>,
    active_triggers: BTreeMap<(u8, u8), Vec<u8>>,
    next_seq: u64,
}

fn validate_trigger_key(key: u8) -> Result<(), ChordTriggerError> {
    if key > MAX_MIDI_NOTE {
        return Err(ChordTriggerError::InvalidTriggerKey { key });
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), ChordTriggerError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(ChordTriggerError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), ChordTriggerError> {
    if velocity == 0 || velocity > MAX_MIDI_VELOCITY {
        return Err(ChordTriggerError::InvalidVelocity { velocity });
    }
    Ok(())
}

fn scale_velocity(velocity: u8, pct: u16) -> u8 {
    let scaled = (u32::from(velocity) * u32::from(pct) + 50) / 100;
    scaled.clamp(1, u32::from(MAX_MIDI_VELOCITY)) as u8
}

pub fn apply_inversion(
    base_notes: &[i16],
    inversion: u8,
    mode: InversionMode,
) -> Result<Vec<i16>, ChordTriggerError> {
    if base_notes.is_empty() {
        return Err(ChordTriggerError::EmptyChordIntervals);
    }
    let count = base_notes.len();
    let inv = usize::from(inversion);
    if inv >= count {
        return Err(ChordTriggerError::InvalidInversion {
            inversion,
            note_count: count,
        });
    }
    let mut notes = base_notes.to_vec();
    notes.sort_unstable();
    match mode {
        InversionMode::Closed => {
            for idx in 0..inv {
                if let Some(slot) = notes.get_mut(idx) {
                    *slot += SEMITONES_PER_OCTAVE;
                }
            }
        }
        InversionMode::FixedBass => {
            if count > 1 {
                let upper_len = count - 1;
                let upper_inv = inv % upper_len;
                for idx in 0..upper_inv {
                    if let Some(slot) = notes.get_mut(1 + idx) {
                        *slot += SEMITONES_PER_OCTAVE;
                    }
                }
            }
        }
        InversionMode::Drop2 => {
            for idx in 0..inv {
                if let Some(slot) = notes.get_mut(idx) {
                    *slot += SEMITONES_PER_OCTAVE;
                }
            }
            notes.sort_unstable();
            if count >= 2 {
                let target = count - 2;
                if let Some(slot) = notes.get_mut(target) {
                    *slot -= SEMITONES_PER_OCTAVE;
                }
            }
        }
        InversionMode::Drop3 => {
            for idx in 0..inv {
                if let Some(slot) = notes.get_mut(idx) {
                    *slot += SEMITONES_PER_OCTAVE;
                }
            }
            notes.sort_unstable();
            if count >= 3 {
                let target = count - 3;
                if let Some(slot) = notes.get_mut(target) {
                    *slot -= SEMITONES_PER_OCTAVE;
                }
            }
        }
        InversionMode::OpenSpread => {
            for idx in 0..inv {
                if let Some(slot) = notes.get_mut(idx) {
                    *slot += SEMITONES_PER_OCTAVE;
                }
            }
            notes.sort_unstable();
            for (idx, slot) in notes.iter_mut().enumerate() {
                if idx % 2 == 1 {
                    *slot += SEMITONES_PER_OCTAVE;
                }
            }
        }
    }
    notes.sort_unstable();
    Ok(notes)
}

pub fn snap_note_to_scale(
    note: i16,
    scale_mask: u16,
    mode: ScaleSnapMode,
) -> Result<(i16, bool), ChordTriggerError> {
    if mode == ScaleSnapMode::Disabled {
        return Ok((note, false));
    }
    let masked = scale_mask & FULL_SCALE_MASK_BITS;
    if masked == 0 {
        return Err(ChordTriggerError::EmptyScaleMask);
    }
    let pc = note.rem_euclid(SEMITONES_PER_OCTAVE) as u8;
    if (masked & (1_u16 << pc)) != 0 {
        return Ok((note, false));
    }
    match mode {
        ScaleSnapMode::Up => {
            for offset in 1..=12_i16 {
                let cand = note + offset;
                let cpc = cand.rem_euclid(SEMITONES_PER_OCTAVE) as u8;
                if (masked & (1_u16 << cpc)) != 0 {
                    return Ok((cand, true));
                }
            }
        }
        ScaleSnapMode::Down => {
            for offset in 1..=12_i16 {
                let cand = note - offset;
                let cpc = cand.rem_euclid(SEMITONES_PER_OCTAVE) as u8;
                if (masked & (1_u16 << cpc)) != 0 {
                    return Ok((cand, true));
                }
            }
        }
        ScaleSnapMode::Nearest => {
            for offset in 1..=12_i16 {
                let down = note - offset;
                let dpc = down.rem_euclid(SEMITONES_PER_OCTAVE) as u8;
                if (masked & (1_u16 << dpc)) != 0 {
                    return Ok((down, true));
                }
                let up = note + offset;
                let upc = up.rem_euclid(SEMITONES_PER_OCTAVE) as u8;
                if (masked & (1_u16 << upc)) != 0 {
                    return Ok((up, true));
                }
            }
        }
        ScaleSnapMode::Disabled => {}
    }
    Ok((note, false))
}

pub fn apply_range_policy(
    raw_note: i16,
    range: ChordRangeSpec,
) -> Result<Option<(u8, bool)>, ChordTriggerError> {
    range.validate()?;
    let low = i16::from(range.low_note);
    let high = i16::from(range.high_note);
    if raw_note >= low && raw_note <= high {
        return Ok(Some((raw_note as u8, false)));
    }
    match range.policy {
        OutOfRangePolicy::ClampToRange => {
            let clamped = raw_note.clamp(low, high) as u8;
            Ok(Some((clamped, true)))
        }
        OutOfRangePolicy::FoldByOctave => {
            let mut val = raw_note;
            while val < low {
                val += SEMITONES_PER_OCTAVE;
            }
            while val > high {
                val -= SEMITONES_PER_OCTAVE;
            }
            if val < low || val > high {
                let clamped = raw_note.clamp(low, high) as u8;
                Ok(Some((clamped, true)))
            } else {
                Ok(Some((val as u8, true)))
            }
        }
        OutOfRangePolicy::DropNote => Ok(None),
        OutOfRangePolicy::RejectError => Err(ChordTriggerError::PitchOutOfMidiRange { raw_note }),
    }
}

pub fn deduplicate_triggered_notes(
    raw_notes: Vec<TriggeredNote>,
    policy: DuplicatePolicy,
) -> Result<(Vec<TriggeredNote>, usize), ChordTriggerError> {
    let mut map: BTreeMap<(u8, u8), TriggeredNote> = BTreeMap::new();
    let mut deduped_count: usize = 0;
    for entry in raw_notes {
        let key = (entry.channel, entry.note);
        if let Some(existing) = map.get_mut(&key) {
            match policy {
                DuplicatePolicy::RejectDuplicate => {
                    return Err(ChordTriggerError::DuplicateChordNote { note: entry.note });
                }
                DuplicatePolicy::KeepFirst => {
                    deduped_count += 1;
                }
                DuplicatePolicy::KeepHighestVelocity => {
                    if entry.velocity > existing.velocity {
                        *existing = entry;
                    }
                    deduped_count += 1;
                }
                DuplicatePolicy::KeepLowestVelocity => {
                    if entry.velocity < existing.velocity {
                        *existing = entry;
                    }
                    deduped_count += 1;
                }
                DuplicatePolicy::MergeMaxVelocity => {
                    existing.velocity = existing.velocity.max(entry.velocity);
                    deduped_count += 1;
                }
            }
        } else {
            map.insert(key, entry);
        }
    }
    let result: Vec<TriggeredNote> = map.into_values().collect();
    Ok((result, deduped_count))
}

impl ChordTriggerEngine {
    pub fn new(config: ChordTriggerConfig) -> Result<Self, ChordTriggerError> {
        config.validate()?;
        Ok(Self {
            config,
            rules: BTreeMap::new(),
            active_voices: BTreeMap::new(),
            active_triggers: BTreeMap::new(),
            next_seq: 1,
        })
    }

    pub fn config(&self) -> &ChordTriggerConfig {
        &self.config
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn is_note_sounding(&self, channel: u8, note: u8) -> bool {
        self.active_voices.contains_key(&(channel, note))
    }

    pub fn note_ref_count(&self, channel: u8, note: u8) -> usize {
        self.active_voices
            .get(&(channel, note))
            .map_or(0, |entry| entry.ref_count)
    }

    pub fn register_rule(&mut self, rule: ChordMappingRule) -> Result<(), ChordTriggerError> {
        rule.validate()?;
        let key = (rule.channel, rule.trigger_key);
        if self.rules.contains_key(&key) {
            return Err(ChordTriggerError::DuplicateMappingKey {
                key: rule.trigger_key,
                channel: rule.channel,
            });
        }
        self.rules.insert(key, rule);
        Ok(())
    }

    pub fn upsert_rule(&mut self, rule: ChordMappingRule) -> Result<(), ChordTriggerError> {
        rule.validate()?;
        self.rules.insert((rule.channel, rule.trigger_key), rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, channel: u8, trigger_key: u8) -> Option<ChordMappingRule> {
        self.rules.remove(&(channel, trigger_key))
    }

    pub fn resolve_chord(
        &self,
        channel: u8,
        trigger_key: u8,
        velocity: u8,
    ) -> Result<ResolvedChordPlan, ChordTriggerError> {
        validate_channel(channel)?;
        validate_trigger_key(trigger_key)?;
        validate_velocity(velocity)?;

        let Some(rule) = self.rules.get(&(channel, trigger_key)) else {
            if self.config.allow_passthrough_unmapped {
                let transposed = i16::from(trigger_key) + i16::from(self.config.global_transpose);
                if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&transposed) {
                    return Err(ChordTriggerError::PitchOutOfMidiRange {
                        raw_note: transposed,
                    });
                }
                let out_note = transposed as u8;
                return Ok(ResolvedChordPlan {
                    trigger_key,
                    root_note: out_note,
                    channel,
                    notes: vec![TriggeredNote {
                        note: out_note,
                        velocity,
                        channel,
                        source_trigger_key: trigger_key,
                        voice_role: VoiceRole::Root,
                    }],
                    folded_count: 0,
                    dropped_count: 0,
                    deduped_count: 0,
                    snapped_count: 0,
                });
            }
            return Err(ChordTriggerError::TriggerMappingNotFound {
                key: trigger_key,
                channel,
            });
        };

        if !rule.enabled {
            return Ok(ResolvedChordPlan {
                trigger_key,
                root_note: trigger_key,
                channel,
                notes: vec![TriggeredNote {
                    note: trigger_key,
                    velocity,
                    channel,
                    source_trigger_key: trigger_key,
                    voice_role: VoiceRole::Root,
                }],
                folded_count: 0,
                dropped_count: 0,
                deduped_count: 0,
                snapped_count: 0,
            });
        }

        let root_raw = i16::from(trigger_key)
            + i16::from(rule.root_offset)
            + i16::from(rule.octave_shift) * SEMITONES_PER_OCTAVE
            + i16::from(self.config.global_transpose);

        let base_notes: Vec<i16> = rule
            .intervals
            .iter()
            .map(|&semi| root_raw + i16::from(semi))
            .collect();

        let inverted = apply_inversion(&base_notes, rule.inversion, rule.inversion_mode)?;

        let mut candidate_notes: Vec<(i16, VoiceRole)> = Vec::with_capacity(inverted.len() + 1);
        if rule.bass_doubling {
            candidate_notes.push((root_raw - SEMITONES_PER_OCTAVE, VoiceRole::Bass));
        }
        for (idx, pitch) in inverted.into_iter().enumerate() {
            let role = if idx == 0 {
                VoiceRole::Root
            } else if pitch - root_raw >= SEMITONES_PER_OCTAVE {
                VoiceRole::UpperExtension
            } else {
                VoiceRole::ChordTone
            };
            candidate_notes.push((pitch, role));
        }

        let scaled_vel = scale_velocity(velocity, rule.velocity_scale_pct);
        let mut raw_triggered: Vec<TriggeredNote> = Vec::with_capacity(candidate_notes.len());
        let mut folded_count: usize = 0;
        let mut dropped_count: usize = 0;
        let mut snapped_count: usize = 0;

        for (pitch, role) in candidate_notes {
            let (snapped_pitch, was_snapped) = if let Some(mask) = rule.scale_mask {
                snap_note_to_scale(pitch, mask, rule.scale_snap)?
            } else {
                (pitch, false)
            };
            if was_snapped {
                snapped_count += 1;
            }
            match apply_range_policy(snapped_pitch, rule.range)? {
                Some((final_note, was_adjusted)) => {
                    if was_adjusted {
                        folded_count += 1;
                    }
                    raw_triggered.push(TriggeredNote {
                        note: final_note,
                        velocity: scaled_vel,
                        channel,
                        source_trigger_key: trigger_key,
                        voice_role: role,
                    });
                }
                None => {
                    dropped_count += 1;
                }
            }
        }

        let (deduped_notes, deduped_count) =
            deduplicate_triggered_notes(raw_triggered, self.config.duplicate_policy)?;

        let root_note = match apply_range_policy(root_raw, ChordRangeSpec::full_midi())? {
            Some((n, _)) => n,
            None => trigger_key,
        };

        Ok(ResolvedChordPlan {
            trigger_key,
            root_note,
            channel,
            notes: deduped_notes,
            folded_count,
            dropped_count,
            deduped_count,
            snapped_count,
        })
    }

    pub fn note_on(
        &mut self,
        channel: u8,
        trigger_key: u8,
        velocity: u8,
    ) -> Result<VoiceReleasePlan, ChordTriggerError> {
        let plan = self.resolve_chord(channel, trigger_key, velocity)?;
        let mut events: Vec<EmittedMidiEvent> = Vec::new();
        let mut suppressed_duplicates: usize = 0;
        let mut stolen_notes: usize = 0;

        if self.active_triggers.contains_key(&(channel, trigger_key)) {
            let old_events = self.note_off(channel, trigger_key)?;
            events.extend(old_events);
        }

        let mut sounding_for_trigger: Vec<u8> = Vec::with_capacity(plan.notes.len());

        for item in plan.notes {
            let voice_key = (item.channel, item.note);
            if let Some(entry) = self.active_voices.get_mut(&voice_key) {
                match self.config.retrigger_mode {
                    RetriggerMode::MonoLegatoRefCount => {
                        entry.ref_count += 1;
                        entry.velocity = entry.velocity.max(item.velocity);
                        entry.sources.insert(trigger_key);
                        suppressed_duplicates += 1;
                        sounding_for_trigger.push(item.note);
                    }
                    RetriggerMode::BlockDuplicate => {
                        entry.sources.insert(trigger_key);
                        suppressed_duplicates += 1;
                    }
                    RetriggerMode::StealOldest => {
                        events.push(EmittedMidiEvent::NoteOff {
                            channel: item.channel,
                            note: item.note,
                        });
                        entry.ref_count += 1;
                        entry.velocity = item.velocity;
                        entry.sources.insert(trigger_key);
                        entry.order_seq = self.next_seq;
                        self.next_seq += 1;
                        events.push(EmittedMidiEvent::NoteOn {
                            channel: item.channel,
                            note: item.note,
                            velocity: item.velocity,
                        });
                        stolen_notes += 1;
                        sounding_for_trigger.push(item.note);
                    }
                }
            } else {
                while self.active_voices.len() >= self.config.max_polyphony {
                    if let Some((oldest_key, _)) = self
                        .active_voices
                        .iter()
                        .min_by_key(|(_, val)| val.order_seq)
                        .map(|(&k, v)| (k, v.order_seq))
                    {
                        self.active_voices.remove(&oldest_key);
                        events.push(EmittedMidiEvent::NoteOff {
                            channel: oldest_key.0,
                            note: oldest_key.1,
                        });
                        stolen_notes += 1;
                    } else {
                        break;
                    }
                }
                let mut sources = BTreeSet::new();
                sources.insert(trigger_key);
                let seq = self.next_seq;
                self.next_seq += 1;
                self.active_voices.insert(
                    voice_key,
                    ActiveVoiceEntry {
                        ref_count: 1,
                        velocity: item.velocity,
                        sources,
                        order_seq: seq,
                    },
                );
                events.push(EmittedMidiEvent::NoteOn {
                    channel: item.channel,
                    note: item.note,
                    velocity: item.velocity,
                });
                sounding_for_trigger.push(item.note);
            }
        }

        if !sounding_for_trigger.is_empty() {
            self.active_triggers
                .insert((channel, trigger_key), sounding_for_trigger);
        }

        Ok(VoiceReleasePlan {
            events,
            suppressed_duplicates,
            stolen_notes,
        })
    }

    pub fn note_off(
        &mut self,
        channel: u8,
        trigger_key: u8,
    ) -> Result<Vec<EmittedMidiEvent>, ChordTriggerError> {
        validate_channel(channel)?;
        validate_trigger_key(trigger_key)?;
        let Some(notes) = self.active_triggers.remove(&(channel, trigger_key)) else {
            return Ok(Vec::new());
        };
        let mut events: Vec<EmittedMidiEvent> = Vec::new();
        for note in notes {
            let voice_key = (channel, note);
            let mut should_remove = false;
            if let Some(entry) = self.active_voices.get_mut(&voice_key) {
                entry.sources.remove(&trigger_key);
                if entry.ref_count > 1 {
                    entry.ref_count -= 1;
                } else {
                    should_remove = true;
                }
            }
            if should_remove {
                self.active_voices.remove(&voice_key);
                events.push(EmittedMidiEvent::NoteOff { channel, note });
            }
        }
        Ok(events)
    }

    pub fn all_notes_off(&mut self, channel_filter: Option<u8>) -> Vec<EmittedMidiEvent> {
        let mut events: Vec<EmittedMidiEvent> = Vec::new();
        let keys_to_remove: Vec<(u8, u8)> = self
            .active_voices
            .keys()
            .copied()
            .filter(|&(ch, _)| channel_filter.is_none_or(|target| target == ch))
            .collect();
        for key in keys_to_remove {
            self.active_voices.remove(&key);
            events.push(EmittedMidiEvent::NoteOff {
                channel: key.0,
                note: key.1,
            });
        }
        self.active_triggers
            .retain(|&(ch, _), _| channel_filter.is_some_and(|target| target != ch));
        events
    }

    pub fn format_summary_zh(&self) -> String {
        format!(
            "单键和弦触发器：已注册规则 {} 条，当前发声 {} 个，复音上限 {}，防重音策略 {:?}",
            self.rules.len(),
            self.active_voices.len(),
            self.config.max_polyphony,
            self.config.duplicate_policy
        )
    }
}

#[cfg(test)]
mod tests;
