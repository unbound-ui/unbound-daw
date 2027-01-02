use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MIN_PPQ: u64 = 96;
const MAX_PPQ: u64 = 9600;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_GATE_PERMILLE: u16 = 2000;
const MIN_GATE_PERMILLE: u16 = 50;
const MAX_VELOCITY_SCALE_PERMILLE: u16 = 4000;
const MAX_CHORD_POLYPHONY: usize = 64;
const MAX_TIE_CHAIN_SEGMENTS: u32 = 64;
const MAX_HISTORY_DEPTH: usize = 256;
const MAX_WINDOW_MS: u64 = 5000;
const MAX_WINDOW_TICKS: u64 = 9600;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepInputError {
    InvalidPpq { actual: u64 },
    InvalidMidiChannel { channel: u8 },
    InvalidMidiPitch { pitch: u8 },
    InvalidMidiVelocity { velocity: u8 },
    InvalidDivisionTicks { ticks: u64 },
    InvalidTupletRatio { numerator: u16, denominator: u16 },
    InvalidGatePermille { permille: u16 },
    InvalidVelocityScale { permille: u16 },
    InvalidWindowMs { window_ms: u64 },
    InvalidWindowTicks { window_ticks: u64 },
    InvalidMaxPolyphony { limit: usize },
    InvalidMaxTieSegments { limit: u32 },
    InvalidMaxHistory { limit: usize },
    InvalidStepEndTick,
    MonotonicClockViolation { previous: u64, current: u64 },
    PolyphonyExceeded { limit: usize, pitch: u8 },
    TieChainLimitExceeded { pitch: u8, channel: u8, limit: u32 },
    NoPreviousChordForTie,
    NoMatchingPitchForTie { pitch: u8, channel: u8 },
    DurationOverflow,
    CursorUnderflow,
    NothingToUndo,
    NothingToRedo,
    EmptyEncodedText,
    InvalidEncodedHeader { line: String },
    InvalidEncodedRecord { line_number: usize, reason: String },
    NoteNotFound { note_id: u64 },
}

impl fmt::Display for StepInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "PPQ 基准值无效：{actual}，合法范围为 {MIN_PPQ}..={MAX_PPQ}"
                )
            }
            Self::InvalidMidiChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道号无效：{channel}，合法范围为 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(
                    f,
                    "MIDI 音高编号无效：{pitch}，合法范围为 0..={MAX_MIDI_PITCH}"
                )
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(
                    f,
                    "MIDI 力度值无效：{velocity}，合法范围为 0..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::InvalidDivisionTicks { ticks } => {
                write!(f, "自定义步进时值无效：{ticks} tick，必须大于 0")
            }
            Self::InvalidTupletRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "连音比例无效：{numerator}:{denominator}，分子与分母均必须大于 0"
                )
            }
            Self::InvalidGatePermille { permille } => {
                write!(
                    f,
                    "门限比例无效：{permille}‰，合法范围为 {MIN_GATE_PERMILLE}..={MAX_GATE_PERMILLE}"
                )
            }
            Self::InvalidVelocityScale { permille } => {
                write!(
                    f,
                    "力度缩放比例无效：{permille}‰，合法范围为 1..={MAX_VELOCITY_SCALE_PERMILLE}"
                )
            }
            Self::InvalidWindowMs { window_ms } => {
                write!(
                    f,
                    "和弦聚合时间窗无效：{window_ms} ms，合法范围为 0..={MAX_WINDOW_MS}"
                )
            }
            Self::InvalidWindowTicks { window_ticks } => {
                write!(
                    f,
                    "和弦聚合刻度窗无效：{window_ticks} tick，合法范围为 0..={MAX_WINDOW_TICKS}"
                )
            }
            Self::InvalidMaxPolyphony { limit } => {
                write!(
                    f,
                    "和弦最大复音数无效：{limit}，合法范围为 1..={MAX_CHORD_POLYPHONY}"
                )
            }
            Self::InvalidMaxTieSegments { limit } => {
                write!(
                    f,
                    "最大延音连线段数无效：{limit}，合法范围为 1..={MAX_TIE_CHAIN_SEGMENTS}"
                )
            }
            Self::InvalidMaxHistory { limit } => {
                write!(
                    f,
                    "最大撤销历史深度无效：{limit}，合法范围为 1..={MAX_HISTORY_DEPTH}"
                )
            }
            Self::InvalidStepEndTick => {
                write!(f, "步进结束刻度计算失败：超出工程时间范围")
            }
            Self::MonotonicClockViolation { previous, current } => {
                write!(f, "输入时间戳倒退：上一事件 {previous}，当前事件 {current}")
            }
            Self::PolyphonyExceeded { limit, pitch } => {
                write!(f, "和弦聚合窗复音数超出上限 {limit}，已拒绝音高 {pitch}")
            }
            Self::TieChainLimitExceeded {
                pitch,
                channel,
                limit,
            } => {
                write!(
                    f,
                    "通道 {channel} 音高 {pitch} 的延音连线超出上限 {limit} 段"
                )
            }
            Self::NoPreviousChordForTie => {
                write!(f, "当前没有可供延音连线的上一个和弦或音符")
            }
            Self::NoMatchingPitchForTie { pitch, channel } => {
                write!(
                    f,
                    "延音连线未找到匹配的持续音符：通道 {channel} 音高 {pitch}"
                )
            }
            Self::DurationOverflow => {
                write!(f, "音符时值或光标位置发生整数溢出")
            }
            Self::CursorUnderflow => {
                write!(f, "光标无法继续向零刻度以前回退")
            }
            Self::NothingToUndo => {
                write!(f, "当前没有可撤销的步进录入操作")
            }
            Self::NothingToRedo => {
                write!(f, "当前没有可重做的步进录入操作")
            }
            Self::EmptyEncodedText => {
                write!(f, "编解码文本为空，无法解析步进录入会话")
            }
            Self::InvalidEncodedHeader { line } => {
                write!(f, "编解码文本头行无效：{line}")
            }
            Self::InvalidEncodedRecord {
                line_number,
                reason,
            } => {
                write!(f, "编解码文本第 {line_number} 行无效：{reason}")
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到编号为 {note_id} 的已提交音符")
            }
        }
    }
}

impl Error for StepInputError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    DottedHalf,
    DottedQuarter,
    DottedEighth,
    DottedSixteenth,
    TripletHalf,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
    TripletThirtySecond,
    CustomTicks(u64),
}

impl StepDivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
            Self::DottedHalf => "附点二分音符",
            Self::DottedQuarter => "附点四分音符",
            Self::DottedEighth => "附点八分音符",
            Self::DottedSixteenth => "附点十六分音符",
            Self::TripletHalf => "二分三连音",
            Self::TripletQuarter => "四分三连音",
            Self::TripletEighth => "八分三连音",
            Self::TripletSixteenth => "十六分三连音",
            Self::TripletThirtySecond => "三十二分三连音",
            Self::CustomTicks(_) => "自定义刻度",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Half => "half",
            Self::Quarter => "quarter",
            Self::Eighth => "eighth",
            Self::Sixteenth => "sixteenth",
            Self::ThirtySecond => "thirty_second",
            Self::SixtyFourth => "sixty_fourth",
            Self::DottedHalf => "dotted_half",
            Self::DottedQuarter => "dotted_quarter",
            Self::DottedEighth => "dotted_eighth",
            Self::DottedSixteenth => "dotted_sixteenth",
            Self::TripletHalf => "triplet_half",
            Self::TripletQuarter => "triplet_quarter",
            Self::TripletEighth => "triplet_eighth",
            Self::TripletSixteenth => "triplet_sixteenth",
            Self::TripletThirtySecond => "triplet_thirty_second",
            Self::CustomTicks(_) => "custom",
        }
    }

    pub fn base_ticks(self, ppq: u64) -> Result<u64, StepInputError> {
        validate_ppq(ppq)?;
        let (num, den): (u128, u128) = match self {
            Self::Whole => (4, 1),
            Self::Half => (2, 1),
            Self::Quarter => (1, 1),
            Self::Eighth => (1, 2),
            Self::Sixteenth => (1, 4),
            Self::ThirtySecond => (1, 8),
            Self::SixtyFourth => (1, 16),
            Self::DottedHalf => (3, 1),
            Self::DottedQuarter => (3, 2),
            Self::DottedEighth => (3, 4),
            Self::DottedSixteenth => (3, 8),
            Self::TripletHalf => (4, 3),
            Self::TripletQuarter => (2, 3),
            Self::TripletEighth => (1, 3),
            Self::TripletSixteenth => (1, 6),
            Self::TripletThirtySecond => (1, 12),
            Self::CustomTicks(ticks) => {
                if ticks == 0 {
                    return Err(StepInputError::InvalidDivisionTicks { ticks });
                }
                return Ok(ticks);
            }
        };
        let scaled = rounded_div_u128(u128::from(ppq) * num, den)?;
        if scaled == 0 {
            return Err(StepInputError::InvalidDivisionTicks { ticks: 0 });
        }
        Ok(scaled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletModifier {
    pub numerator: u16,
    pub denominator: u16,
}

impl TupletModifier {
    pub fn normal() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }

    pub fn triplet() -> Self {
        Self {
            numerator: 2,
            denominator: 3,
        }
    }

    pub fn quintuplet() -> Self {
        Self {
            numerator: 4,
            denominator: 5,
        }
    }

    pub fn validate(self) -> Result<(), StepInputError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(StepInputError::InvalidTupletRatio {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn apply_to_ticks(self, base_ticks: u64) -> Result<u64, StepInputError> {
        self.validate()?;
        if base_ticks == 0 {
            return Err(StepInputError::InvalidDivisionTicks { ticks: 0 });
        }
        let scaled = rounded_div_u128(
            u128::from(base_ticks) * u128::from(self.numerator),
            u128::from(self.denominator),
        )?;
        Ok(scaled.max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateMode {
    Staccato,
    Normal,
    Tenuto,
    Legato,
    CustomPermille(u16),
}

impl GateMode {
    pub fn permille(self) -> Result<u16, StepInputError> {
        let value = match self {
            Self::Staccato => 450,
            Self::Normal => 850,
            Self::Tenuto => 960,
            Self::Legato => 1000,
            Self::CustomPermille(p) => p,
        };
        if !(MIN_GATE_PERMILLE..=MAX_GATE_PERMILLE).contains(&value) {
            return Err(StepInputError::InvalidGatePermille { permille: value });
        }
        Ok(value)
    }

    pub fn effective_duration(self, step_ticks: u64) -> Result<u64, StepInputError> {
        if step_ticks == 0 {
            return Err(StepInputError::InvalidDivisionTicks { ticks: 0 });
        }
        let permille = self.permille()?;
        let scaled = rounded_div_u128(u128::from(step_ticks) * u128::from(permille), 1000)?;
        Ok(scaled.max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityMode {
    LiveInput,
    Fixed(u8),
    Scaled { permille: u16, bias: i16 },
    StepAccent { base: u8, downbeat_boost: i16 },
}

impl VelocityMode {
    pub fn validate(self) -> Result<(), StepInputError> {
        match self {
            Self::LiveInput => Ok(()),
            Self::Fixed(v) => {
                if v == 0 || v > MAX_MIDI_VELOCITY {
                    Err(StepInputError::InvalidMidiVelocity { velocity: v })
                } else {
                    Ok(())
                }
            }
            Self::Scaled { permille, .. } => {
                if permille == 0 || permille > MAX_VELOCITY_SCALE_PERMILLE {
                    Err(StepInputError::InvalidVelocityScale { permille })
                } else {
                    Ok(())
                }
            }
            Self::StepAccent { base, .. } => {
                if base == 0 || base > MAX_MIDI_VELOCITY {
                    Err(StepInputError::InvalidMidiVelocity { velocity: base })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn resolve(self, raw_velocity: u8, is_downbeat: bool) -> Result<u8, StepInputError> {
        self.validate()?;
        if raw_velocity == 0 || raw_velocity > MAX_MIDI_VELOCITY {
            return Err(StepInputError::InvalidMidiVelocity {
                velocity: raw_velocity,
            });
        }
        let computed: i32 = match self {
            Self::LiveInput => i32::from(raw_velocity),
            Self::Fixed(v) => i32::from(v),
            Self::Scaled { permille, bias } => {
                let scaled =
                    rounded_div_u128(u128::from(raw_velocity) * u128::from(permille), 1000)?;
                let clamped =
                    i32::try_from(scaled).map_err(|_| StepInputError::DurationOverflow)?;
                clamped.saturating_add(i32::from(bias))
            }
            Self::StepAccent {
                base,
                downbeat_boost,
            } => {
                if is_downbeat {
                    i32::from(base).saturating_add(i32::from(downbeat_boost))
                } else {
                    i32::from(base)
                }
            }
        };
        Ok(computed.clamp(1, i32::from(MAX_MIDI_VELOCITY)) as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordAdvancePolicy {
    ReleaseAllKeys,
    WindowTimeout,
    HybridReleaseOrTimeout,
    ManualAdvanceOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordDuplicatePolicy {
    KeepHighestVelocity,
    KeepLowestVelocity,
    KeepLatest,
    KeepEarliest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputClockSource {
    MillisecondClock,
    TickClock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieMode {
    TieAllActive,
    TieMatchingPitchOnly,
    TieLastChordForce,
    SplitAndRetrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestAdvancePolicy {
    BreakTieAndAdvance,
    ExtendTieIfLatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepEditMode {
    Append,
    Overwrite,
    InsertShift,
    LayerMerge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInputDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInputConfig {
    pub ppq: u64,
    pub division: StepDivision,
    pub tuplet: TupletModifier,
    pub gate: GateMode,
    pub velocity_mode: VelocityMode,
    pub chord_advance: ChordAdvancePolicy,
    pub chord_duplicate: ChordDuplicatePolicy,
    pub clock_source: InputClockSource,
    pub window_ms: u64,
    pub window_ticks: u64,
    pub max_polyphony: usize,
    pub default_tie_mode: TieMode,
    pub rest_policy: RestAdvancePolicy,
    pub edit_mode: StepEditMode,
    pub max_tie_segments: u32,
    pub max_history: usize,
    pub beats_per_bar: u64,
    pub auto_chord_latch_tie: bool,
}

impl Default for StepInputConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            division: StepDivision::Sixteenth,
            tuplet: TupletModifier::normal(),
            gate: GateMode::Normal,
            velocity_mode: VelocityMode::LiveInput,
            chord_advance: ChordAdvancePolicy::HybridReleaseOrTimeout,
            chord_duplicate: ChordDuplicatePolicy::KeepHighestVelocity,
            clock_source: InputClockSource::MillisecondClock,
            window_ms: 45,
            window_ticks: 60,
            max_polyphony: 16,
            default_tie_mode: TieMode::TieLastChordForce,
            rest_policy: RestAdvancePolicy::BreakTieAndAdvance,
            edit_mode: StepEditMode::Append,
            max_tie_segments: 16,
            max_history: 64,
            beats_per_bar: 4,
            auto_chord_latch_tie: false,
        }
    }
}

impl StepInputConfig {
    pub fn validate(&self) -> Result<(), StepInputError> {
        validate_ppq(self.ppq)?;
        let _ = self.division.base_ticks(self.ppq)?;
        self.tuplet.validate()?;
        let _ = self.gate.permille()?;
        self.velocity_mode.validate()?;
        if self.window_ms > MAX_WINDOW_MS {
            return Err(StepInputError::InvalidWindowMs {
                window_ms: self.window_ms,
            });
        }
        if self.window_ticks > MAX_WINDOW_TICKS {
            return Err(StepInputError::InvalidWindowTicks {
                window_ticks: self.window_ticks,
            });
        }
        if self.max_polyphony == 0 || self.max_polyphony > MAX_CHORD_POLYPHONY {
            return Err(StepInputError::InvalidMaxPolyphony {
                limit: self.max_polyphony,
            });
        }
        if self.max_tie_segments == 0 || self.max_tie_segments > MAX_TIE_CHAIN_SEGMENTS {
            return Err(StepInputError::InvalidMaxTieSegments {
                limit: self.max_tie_segments,
            });
        }
        if self.max_history == 0 || self.max_history > MAX_HISTORY_DEPTH {
            return Err(StepInputError::InvalidMaxHistory {
                limit: self.max_history,
            });
        }
        Ok(())
    }

    pub fn effective_step_ticks(&self) -> Result<u64, StepInputError> {
        let base = self.division.base_ticks(self.ppq)?;
        self.tuplet.apply_to_ticks(base)
    }

    pub fn effective_note_duration(&self) -> Result<u64, StepInputError> {
        let step_ticks = self.effective_step_ticks()?;
        self.gate.effective_duration(step_ticks)
    }

    pub fn bar_ticks(&self) -> Result<u64, StepInputError> {
        validate_ppq(self.ppq)?;
        let beats = self.beats_per_bar.max(1);
        self.ppq
            .checked_mul(beats)
            .ok_or(StepInputError::DurationOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingChordNote {
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub onset_timestamp: u64,
    pub arrival_order: u64,
    pub held: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingChordBuffer {
    pub anchor_timestamp: Option<u64>,
    pub last_timestamp: Option<u64>,
    pub notes: BTreeMap<(u8, u8), PendingChordNote>,
    pub arrival_seq: u64,
    pub dropped_duplicates: u64,
}

impl PendingChordBuffer {
    pub fn new() -> Self {
        Self {
            anchor_timestamp: None,
            last_timestamp: None,
            notes: BTreeMap::new(),
            arrival_seq: 0,
            dropped_duplicates: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn active_held_count(&self) -> usize {
        self.notes.values().filter(|entry| entry.held).count()
    }

    pub fn clear(&mut self) {
        self.anchor_timestamp = None;
        self.last_timestamp = None;
        self.notes.clear();
    }

    pub fn push_note_on(
        &mut self,
        channel: u8,
        pitch: u8,
        velocity: u8,
        timestamp: u64,
        config: &StepInputConfig,
    ) -> Result<bool, StepInputError> {
        validate_channel_pitch(channel, pitch)?;
        if velocity == 0 || velocity > MAX_MIDI_VELOCITY {
            return Err(StepInputError::InvalidMidiVelocity { velocity });
        }
        let key = (channel, pitch);
        if !self.notes.contains_key(&key) && self.notes.len() >= config.max_polyphony {
            return Err(StepInputError::PolyphonyExceeded {
                limit: config.max_polyphony,
                pitch,
            });
        }
        if self.anchor_timestamp.is_none() {
            self.anchor_timestamp = Some(timestamp);
        }
        self.last_timestamp = Some(timestamp);
        self.arrival_seq = self.arrival_seq.saturating_add(1);
        let order = self.arrival_seq;
        let mut replaced = false;
        if let Some(existing) = self.notes.get_mut(&key) {
            self.dropped_duplicates = self.dropped_duplicates.saturating_add(1);
            let should_replace = match config.chord_duplicate {
                ChordDuplicatePolicy::KeepHighestVelocity => velocity >= existing.velocity,
                ChordDuplicatePolicy::KeepLowestVelocity => velocity <= existing.velocity,
                ChordDuplicatePolicy::KeepLatest => true,
                ChordDuplicatePolicy::KeepEarliest => false,
            };
            existing.held = true;
            if should_replace {
                existing.velocity = velocity;
                existing.onset_timestamp = timestamp;
                existing.arrival_order = order;
                replaced = true;
            }
        } else {
            self.notes.insert(
                key,
                PendingChordNote {
                    channel,
                    pitch,
                    velocity,
                    onset_timestamp: timestamp,
                    arrival_order: order,
                    held: true,
                },
            );
            replaced = true;
        }
        Ok(replaced)
    }

    pub fn mark_note_off(
        &mut self,
        channel: u8,
        pitch: u8,
        timestamp: u64,
    ) -> Result<bool, StepInputError> {
        validate_channel_pitch(channel, pitch)?;
        self.last_timestamp = Some(timestamp);
        if let Some(entry) = self.notes.get_mut(&(channel, pitch)) {
            entry.held = false;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn window_expired(&self, now_timestamp: u64, config: &StepInputConfig) -> bool {
        let Some(anchor) = self.anchor_timestamp else {
            return false;
        };
        let threshold = match config.clock_source {
            InputClockSource::MillisecondClock => config.window_ms,
            InputClockSource::TickClock => config.window_ticks,
        };
        if threshold == 0 {
            return now_timestamp > anchor;
        }
        now_timestamp.saturating_sub(anchor) >= threshold
    }

    pub fn take_sorted_notes(&mut self) -> Vec<PendingChordNote> {
        let drained: Vec<PendingChordNote> = self.notes.values().cloned().collect();
        self.clear();
        drained
    }
}

impl Default for PendingChordBuffer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedNote {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub tie_segments: u32,
    pub origin_step: u64,
}

impl CommittedNote {
    pub fn end_tick(&self) -> Result<u64, StepInputError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(StepInputError::DurationOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieChainStatus {
    Active,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TieChainState {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub segment_count: u32,
    pub last_step_index: u64,
    pub status: TieChainStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInputSnapshot {
    pub cursor_tick: u64,
    pub step_index: u64,
    pub next_note_id: u64,
    pub notes: BTreeMap<u64, CommittedNote>,
    pub active_ties: BTreeMap<(u8, u8), TieChainState>,
    pub last_chord_note_ids: BTreeSet<u64>,
    pub last_timestamp: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepInputEvent {
    NoteOn {
        channel: u8,
        pitch: u8,
        velocity: u8,
        timestamp: u64,
    },
    NoteOff {
        channel: u8,
        pitch: u8,
        timestamp: u64,
    },
    TickHeartbeat {
        timestamp: u64,
    },
    FlushChord,
    AdvanceRest,
    ApplyTie {
        mode: TieMode,
    },
    Backspace,
    SetDivision {
        division: StepDivision,
    },
    SetEditMode {
        mode: StepEditMode,
    },
    SetCursorTick {
        tick: u64,
    },
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInputReport {
    pub committed_notes: usize,
    pub tied_extensions: u64,
    pub rest_steps: u64,
    pub chord_commits: u64,
    pub dropped_duplicates: u64,
    pub backspaces: u64,
    pub cursor_tick: u64,
    pub step_index: u64,
    pub pending_note_count: usize,
    pub active_tie_count: usize,
    pub fingerprint_fnv1a64: u64,
    pub diagnostics: Vec<StepInputDiagnostic>,
}

#[derive(Debug, Clone)]
pub struct StepInputEngine {
    config: StepInputConfig,
    cursor_tick: u64,
    step_index: u64,
    next_note_id: u64,
    last_timestamp: Option<u64>,
    pending: PendingChordBuffer,
    notes: BTreeMap<u64, CommittedNote>,
    active_ties: BTreeMap<(u8, u8), TieChainState>,
    last_chord_note_ids: BTreeSet<u64>,
    undo_stack: Vec<StepInputSnapshot>,
    redo_stack: Vec<StepInputSnapshot>,
    diagnostics: Vec<StepInputDiagnostic>,
    tied_extensions: u64,
    rest_steps: u64,
    chord_commits: u64,
    backspaces: u64,
}

impl StepInputEngine {
    pub fn new(config: StepInputConfig) -> Result<Self, StepInputError> {
        config.validate()?;
        Ok(Self {
            config,
            cursor_tick: 0,
            step_index: 0,
            next_note_id: 1,
            last_timestamp: None,
            pending: PendingChordBuffer::new(),
            notes: BTreeMap::new(),
            active_ties: BTreeMap::new(),
            last_chord_note_ids: BTreeSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            diagnostics: Vec::new(),
            tied_extensions: 0,
            rest_steps: 0,
            chord_commits: 0,
            backspaces: 0,
        })
    }

    pub fn config(&self) -> &StepInputConfig {
        &self.config
    }

    pub fn cursor_tick(&self) -> u64 {
        self.cursor_tick
    }

    pub fn step_index(&self) -> u64 {
        self.step_index
    }

    pub fn notes(&self) -> &BTreeMap<u64, CommittedNote> {
        &self.notes
    }

    pub fn active_ties(&self) -> &BTreeMap<(u8, u8), TieChainState> {
        &self.active_ties
    }

    pub fn pending_buffer(&self) -> &PendingChordBuffer {
        &self.pending
    }

    pub fn diagnostics(&self) -> &[StepInputDiagnostic] {
        &self.diagnostics
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn apply_event(&mut self, event: StepInputEvent) -> Result<(), StepInputError> {
        match event {
            StepInputEvent::NoteOn {
                channel,
                pitch,
                velocity,
                timestamp,
            } => {
                self.check_and_update_clock(timestamp)?;
                if velocity == 0 {
                    return self.handle_note_off(channel, pitch, timestamp);
                }
                if !self.pending.is_empty()
                    && matches!(
                        self.config.chord_advance,
                        ChordAdvancePolicy::WindowTimeout
                            | ChordAdvancePolicy::HybridReleaseOrTimeout
                    )
                    && self.pending.window_expired(timestamp, &self.config)
                {
                    let _ = self.commit_pending_chord()?;
                }
                let _ =
                    self.pending
                        .push_note_on(channel, pitch, velocity, timestamp, &self.config)?;
                Ok(())
            }
            StepInputEvent::NoteOff {
                channel,
                pitch,
                timestamp,
            } => {
                self.check_and_update_clock(timestamp)?;
                self.handle_note_off(channel, pitch, timestamp)
            }
            StepInputEvent::TickHeartbeat { timestamp } => {
                self.check_and_update_clock(timestamp)?;
                if !self.pending.is_empty()
                    && matches!(
                        self.config.chord_advance,
                        ChordAdvancePolicy::WindowTimeout
                            | ChordAdvancePolicy::HybridReleaseOrTimeout
                    )
                    && self.pending.window_expired(timestamp, &self.config)
                {
                    let _ = self.commit_pending_chord()?;
                }
                Ok(())
            }
            StepInputEvent::FlushChord => {
                if !self.pending.is_empty() {
                    let _ = self.commit_pending_chord()?;
                }
                Ok(())
            }
            StepInputEvent::AdvanceRest => self.advance_rest(),
            StepInputEvent::ApplyTie { mode } => self.apply_tie(mode),
            StepInputEvent::Backspace => self.backspace_step(),
            StepInputEvent::SetDivision { division } => {
                let _ = division.base_ticks(self.config.ppq)?;
                self.config.division = division;
                self.record_diagnostic(
                    DiagnosticSeverity::Info,
                    "STEP_DIVISION_UPDATED",
                    format!("已切换步进时值为{}", division.label_zh()),
                );
                Ok(())
            }
            StepInputEvent::SetEditMode { mode } => {
                self.config.edit_mode = mode;
                Ok(())
            }
            StepInputEvent::SetCursorTick { tick } => {
                if !self.pending.is_empty() {
                    let _ = self.commit_pending_chord()?;
                }
                self.close_all_ties();
                self.cursor_tick = tick;
                Ok(())
            }
            StepInputEvent::Undo => self.undo(),
            StepInputEvent::Redo => self.redo(),
        }
    }

    pub fn commit_pending_chord(&mut self) -> Result<usize, StepInputError> {
        if self.pending.is_empty() {
            return Ok(0);
        }
        let step_ticks = self.config.effective_step_ticks()?;
        let note_duration = self.config.effective_note_duration()?;
        let bar_ticks = self.config.bar_ticks()?;
        let is_downbeat = bar_ticks > 0 && (self.cursor_tick % bar_ticks) == 0;
        let end_tick = self
            .cursor_tick
            .checked_add(step_ticks)
            .ok_or(StepInputError::InvalidStepEndTick)?;

        self.push_undo_snapshot();
        let pending_notes = self.pending.take_sorted_notes();
        let committed_count = pending_notes.len();

        match self.config.edit_mode {
            StepEditMode::Overwrite => {
                self.clear_or_trim_range(self.cursor_tick, end_tick)?;
            }
            StepEditMode::InsertShift => {
                self.shift_notes_from(self.cursor_tick, step_ticks)?;
            }
            StepEditMode::Append | StepEditMode::LayerMerge => {}
        }

        let mut new_ids = BTreeSet::new();
        let mut next_ties = BTreeMap::new();
        let should_tie_matching = self.config.auto_chord_latch_tie && !self.active_ties.is_empty();

        for item in pending_notes {
            let key = (item.channel, item.pitch);
            let velocity = self
                .config
                .velocity_mode
                .resolve(item.velocity, is_downbeat)?;
            if should_tie_matching
                && let Some(tie_state) = self.active_ties.get(&key)
                && let Some(existing_note) = self.notes.get_mut(&tie_state.note_id)
            {
                let next_seg = tie_state.segment_count.saturating_add(1);
                if next_seg > self.config.max_tie_segments {
                    return Err(StepInputError::TieChainLimitExceeded {
                        pitch: item.pitch,
                        channel: item.channel,
                        limit: self.config.max_tie_segments,
                    });
                }
                existing_note.duration_ticks = existing_note
                    .duration_ticks
                    .checked_add(step_ticks)
                    .ok_or(StepInputError::DurationOverflow)?;
                existing_note.tie_segments = next_seg;
                new_ids.insert(existing_note.id);
                next_ties.insert(
                    key,
                    TieChainState {
                        note_id: existing_note.id,
                        channel: item.channel,
                        pitch: item.pitch,
                        segment_count: next_seg,
                        last_step_index: self.step_index,
                        status: TieChainStatus::Active,
                    },
                );
                self.tied_extensions = self.tied_extensions.saturating_add(1);
                continue;
            }

            let id = self.next_note_id;
            self.next_note_id = self.next_note_id.saturating_add(1);
            let note = CommittedNote {
                id,
                channel: item.channel,
                pitch: item.pitch,
                velocity,
                start_tick: self.cursor_tick,
                duration_ticks: note_duration,
                tie_segments: 1,
                origin_step: self.step_index,
            };
            self.notes.insert(id, note);
            new_ids.insert(id);
            next_ties.insert(
                key,
                TieChainState {
                    note_id: id,
                    channel: item.channel,
                    pitch: item.pitch,
                    segment_count: 1,
                    last_step_index: self.step_index,
                    status: TieChainStatus::Active,
                },
            );
        }

        self.active_ties = next_ties;
        self.last_chord_note_ids = new_ids;
        self.cursor_tick = end_tick;
        self.step_index = self.step_index.saturating_add(1);
        self.chord_commits = self.chord_commits.saturating_add(1);
        Ok(committed_count)
    }

    pub fn advance_rest(&mut self) -> Result<(), StepInputError> {
        if !self.pending.is_empty() {
            let _ = self.commit_pending_chord()?;
        }
        let step_ticks = self.config.effective_step_ticks()?;
        let end_tick = self
            .cursor_tick
            .checked_add(step_ticks)
            .ok_or(StepInputError::InvalidStepEndTick)?;

        if matches!(
            self.config.rest_policy,
            RestAdvancePolicy::ExtendTieIfLatched
        ) && !self.active_ties.is_empty()
        {
            return self.apply_tie(TieMode::TieAllActive);
        }

        self.push_undo_snapshot();
        match self.config.edit_mode {
            StepEditMode::Overwrite => {
                self.clear_or_trim_range(self.cursor_tick, end_tick)?;
            }
            StepEditMode::InsertShift => {
                self.shift_notes_from(self.cursor_tick, step_ticks)?;
            }
            StepEditMode::Append | StepEditMode::LayerMerge => {}
        }
        self.close_all_ties();
        self.cursor_tick = end_tick;
        self.step_index = self.step_index.saturating_add(1);
        self.rest_steps = self.rest_steps.saturating_add(1);
        Ok(())
    }

    pub fn apply_tie(&mut self, mode: TieMode) -> Result<(), StepInputError> {
        if !self.pending.is_empty() && matches!(mode, TieMode::SplitAndRetrigger) {
            let _ = self.commit_pending_chord()?;
            return Ok(());
        }
        if matches!(mode, TieMode::SplitAndRetrigger) {
            self.close_all_ties();
            return Ok(());
        }
        let step_ticks = self.config.effective_step_ticks()?;
        let end_tick = self
            .cursor_tick
            .checked_add(step_ticks)
            .ok_or(StepInputError::InvalidStepEndTick)?;

        let target_ids: Vec<u64> = match mode {
            TieMode::TieAllActive => self
                .active_ties
                .values()
                .filter(|state| state.status == TieChainStatus::Active)
                .map(|state| state.note_id)
                .collect(),
            TieMode::TieLastChordForce => self.last_chord_note_ids.iter().copied().collect(),
            TieMode::TieMatchingPitchOnly => {
                if self.pending.is_empty() {
                    return Err(StepInputError::NoPreviousChordForTie);
                }
                let mut matched = Vec::new();
                for key in self.pending.notes.keys() {
                    if let Some(state) = self.active_ties.get(key) {
                        matched.push(state.note_id);
                    } else {
                        return Err(StepInputError::NoMatchingPitchForTie {
                            channel: key.0,
                            pitch: key.1,
                        });
                    }
                }
                matched
            }
            TieMode::SplitAndRetrigger => Vec::new(),
        };

        if target_ids.is_empty() {
            return Err(StepInputError::NoPreviousChordForTie);
        }

        self.push_undo_snapshot();
        if matches!(self.config.edit_mode, StepEditMode::InsertShift) {
            self.shift_notes_from(self.cursor_tick, step_ticks)?;
        }

        for note_id in target_ids {
            let note = self
                .notes
                .get_mut(&note_id)
                .ok_or(StepInputError::NoteNotFound { note_id })?;
            let next_seg = note.tie_segments.saturating_add(1);
            if next_seg > self.config.max_tie_segments {
                return Err(StepInputError::TieChainLimitExceeded {
                    pitch: note.pitch,
                    channel: note.channel,
                    limit: self.config.max_tie_segments,
                });
            }
            note.duration_ticks = note
                .duration_ticks
                .checked_add(step_ticks)
                .ok_or(StepInputError::DurationOverflow)?;
            note.tie_segments = next_seg;
            self.active_ties.insert(
                (note.channel, note.pitch),
                TieChainState {
                    note_id: note.id,
                    channel: note.channel,
                    pitch: note.pitch,
                    segment_count: next_seg,
                    last_step_index: self.step_index,
                    status: TieChainStatus::Active,
                },
            );
            self.tied_extensions = self.tied_extensions.saturating_add(1);
        }

        if !self.pending.is_empty() && matches!(mode, TieMode::TieMatchingPitchOnly) {
            self.pending.clear();
        }
        self.cursor_tick = end_tick;
        self.step_index = self.step_index.saturating_add(1);
        Ok(())
    }

    pub fn backspace_step(&mut self) -> Result<(), StepInputError> {
        if !self.pending.is_empty() {
            self.pending.clear();
            self.backspaces = self.backspaces.saturating_add(1);
            return Ok(());
        }
        let step_ticks = self.config.effective_step_ticks()?;
        let new_cursor = self
            .cursor_tick
            .checked_sub(step_ticks)
            .ok_or(StepInputError::CursorUnderflow)?;

        self.push_undo_snapshot();
        let ids_to_remove: Vec<u64> = self
            .notes
            .values()
            .filter(|note| note.start_tick >= new_cursor && note.start_tick < self.cursor_tick)
            .map(|note| note.id)
            .collect();
        for id in ids_to_remove {
            self.notes.remove(&id);
            self.last_chord_note_ids.remove(&id);
        }
        for note in self.notes.values_mut() {
            if note.start_tick < new_cursor {
                let end = note.end_tick()?;
                if end > new_cursor {
                    note.duration_ticks = new_cursor.saturating_sub(note.start_tick).max(1);
                    if note.tie_segments > 1 {
                        note.tie_segments = note.tie_segments.saturating_sub(1);
                    }
                }
            }
        }
        self.close_all_ties();
        self.cursor_tick = new_cursor;
        if self.step_index > 0 {
            self.step_index = self.step_index.saturating_sub(1);
        }
        self.backspaces = self.backspaces.saturating_add(1);
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), StepInputError> {
        let previous = self.undo_stack.pop().ok_or(StepInputError::NothingToUndo)?;
        let current = self.capture_snapshot();
        self.redo_stack.push(current);
        self.restore_snapshot(previous);
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), StepInputError> {
        let next = self.redo_stack.pop().ok_or(StepInputError::NothingToRedo)?;
        let current = self.capture_snapshot();
        self.undo_stack.push(current);
        self.restore_snapshot(next);
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.config.ppq);
        hash = fnv1a_u64(hash, self.cursor_tick);
        hash = fnv1a_u64(hash, self.step_index);
        hash = fnv1a_u64(hash, self.notes.len() as u64);
        for note in self.notes.values() {
            hash = fnv1a_u64(hash, note.id);
            hash = fnv1a_u8(hash, note.channel);
            hash = fnv1a_u8(hash, note.pitch);
            hash = fnv1a_u8(hash, note.velocity);
            hash = fnv1a_u64(hash, note.start_tick);
            hash = fnv1a_u64(hash, note.duration_ticks);
            hash = fnv1a_u64(hash, u64::from(note.tie_segments));
        }
        hash = fnv1a_u64(hash, self.active_ties.len() as u64);
        for ((ch, pitch), state) in &self.active_ties {
            hash = fnv1a_u8(hash, *ch);
            hash = fnv1a_u8(hash, *pitch);
            hash = fnv1a_u64(hash, state.note_id);
            hash = fnv1a_u64(hash, u64::from(state.segment_count));
        }
        hash
    }

    pub fn build_report(&self) -> StepInputReport {
        StepInputReport {
            committed_notes: self.notes.len(),
            tied_extensions: self.tied_extensions,
            rest_steps: self.rest_steps,
            chord_commits: self.chord_commits,
            dropped_duplicates: self.pending.dropped_duplicates,
            backspaces: self.backspaces,
            cursor_tick: self.cursor_tick,
            step_index: self.step_index,
            pending_note_count: self.pending.notes.len(),
            active_tie_count: self
                .active_ties
                .values()
                .filter(|state| state.status == TieChainStatus::Active)
                .count(),
            fingerprint_fnv1a64: self.fingerprint_fnv1a64(),
            diagnostics: self.diagnostics.clone(),
        }
    }

    pub fn encode_session_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "STEP_INPUT_SPEC_V1|{}|{}|{}|{}",
            self.config.ppq, self.cursor_tick, self.step_index, self.next_note_id
        ));
        for note in self.notes.values() {
            lines.push(format!(
                "NOTE|{}|{}|{}|{}|{}|{}|{}|{}",
                note.id,
                note.channel,
                note.pitch,
                note.velocity,
                note.start_tick,
                note.duration_ticks,
                note.tie_segments,
                note.origin_step
            ));
        }
        for ((ch, pitch), state) in &self.active_ties {
            let status_code = match state.status {
                TieChainStatus::Active => 1_u8,
                TieChainStatus::Closed => 0_u8,
            };
            lines.push(format!(
                "TIE|{}|{}|{}|{}|{}|{}",
                ch, pitch, state.note_id, state.segment_count, state.last_step_index, status_code
            ));
        }
        lines.join("\n")
    }

    pub fn decode_session_text(text: &str) -> Result<Self, StepInputError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(StepInputError::EmptyEncodedText);
        }
        let mut iter = trimmed.lines().enumerate();
        let Some((_, header)) = iter.next() else {
            return Err(StepInputError::EmptyEncodedText);
        };
        let header_parts: Vec<&str> = header.split('|').collect();
        if header_parts.len() != 5 || header_parts[0] != "STEP_INPUT_SPEC_V1" {
            return Err(StepInputError::InvalidEncodedHeader {
                line: header.to_string(),
            });
        }
        let ppq = parse_u64(header_parts[1], 1, "PPQ 无效")?;
        let cursor_tick = parse_u64(header_parts[2], 1, "光标刻度无效")?;
        let step_index = parse_u64(header_parts[3], 1, "步进索引无效")?;
        let next_note_id = parse_u64(header_parts[4], 1, "音符起始编号无效")?;

        let config = StepInputConfig {
            ppq,
            ..StepInputConfig::default()
        };
        let mut engine = Self::new(config)?;
        engine.cursor_tick = cursor_tick;
        engine.step_index = step_index;
        engine.next_note_id = next_note_id;

        for (idx, line) in iter {
            let line_number = idx.saturating_add(1);
            let parts: Vec<&str> = line.split('|').collect();
            match parts.first().copied() {
                Some("NOTE") if parts.len() == 9 => {
                    let id = parse_u64(parts[1], line_number, "音符编号无效")?;
                    let channel = parse_u8(parts[2], line_number, "通道号无效")?;
                    let pitch = parse_u8(parts[3], line_number, "音高无效")?;
                    let velocity = parse_u8(parts[4], line_number, "力度无效")?;
                    let start_tick = parse_u64(parts[5], line_number, "起始刻度无效")?;
                    let duration_ticks = parse_u64(parts[6], line_number, "时值刻度无效")?;
                    let tie_segments = parse_u32(parts[7], line_number, "延音段数无效")?;
                    let origin_step = parse_u64(parts[8], line_number, "来源步进无效")?;
                    validate_channel_pitch(channel, pitch)?;
                    if velocity == 0 || velocity > MAX_MIDI_VELOCITY {
                        return Err(StepInputError::InvalidMidiVelocity { velocity });
                    }
                    engine.notes.insert(
                        id,
                        CommittedNote {
                            id,
                            channel,
                            pitch,
                            velocity,
                            start_tick,
                            duration_ticks,
                            tie_segments,
                            origin_step,
                        },
                    );
                }
                Some("TIE") if parts.len() == 7 => {
                    let channel = parse_u8(parts[1], line_number, "延音通道号无效")?;
                    let pitch = parse_u8(parts[2], line_number, "延音音高无效")?;
                    let note_id = parse_u64(parts[3], line_number, "延音音符编号无效")?;
                    let segment_count = parse_u32(parts[4], line_number, "延音段数无效")?;
                    let last_step_index = parse_u64(parts[5], line_number, "延音步进索引无效")?;
                    let status_code = parse_u8(parts[6], line_number, "延音状态无效")?;
                    validate_channel_pitch(channel, pitch)?;
                    let status = match status_code {
                        1 => TieChainStatus::Active,
                        0 => TieChainStatus::Closed,
                        _ => {
                            return Err(StepInputError::InvalidEncodedRecord {
                                line_number,
                                reason: "延音状态取值仅支持 0 或 1".to_string(),
                            });
                        }
                    };
                    engine.active_ties.insert(
                        (channel, pitch),
                        TieChainState {
                            note_id,
                            channel,
                            pitch,
                            segment_count,
                            last_step_index,
                            status,
                        },
                    );
                }
                _ => {
                    return Err(StepInputError::InvalidEncodedRecord {
                        line_number,
                        reason: "记录字段数量或标签不匹配".to_string(),
                    });
                }
            }
        }
        Ok(engine)
    }

    fn handle_note_off(
        &mut self,
        channel: u8,
        pitch: u8,
        timestamp: u64,
    ) -> Result<(), StepInputError> {
        let matched = self.pending.mark_note_off(channel, pitch, timestamp)?;
        if !matched {
            return Ok(());
        }
        let all_released = self.pending.active_held_count() == 0;
        if all_released
            && matches!(
                self.config.chord_advance,
                ChordAdvancePolicy::ReleaseAllKeys | ChordAdvancePolicy::HybridReleaseOrTimeout
            )
        {
            let _ = self.commit_pending_chord()?;
        }
        Ok(())
    }

    fn check_and_update_clock(&mut self, timestamp: u64) -> Result<(), StepInputError> {
        if let Some(previous) = self.last_timestamp
            && timestamp < previous
        {
            return Err(StepInputError::MonotonicClockViolation {
                previous,
                current: timestamp,
            });
        }
        self.last_timestamp = Some(timestamp);
        Ok(())
    }

    fn close_all_ties(&mut self) {
        for state in self.active_ties.values_mut() {
            state.status = TieChainStatus::Closed;
        }
    }

    fn clear_or_trim_range(&mut self, start: u64, end: u64) -> Result<(), StepInputError> {
        let mut to_remove = Vec::new();
        for note in self.notes.values_mut() {
            let note_end = note.end_tick()?;
            if note.start_tick >= start && note.start_tick < end {
                to_remove.push(note.id);
            } else if note.start_tick < start && note_end > start {
                note.duration_ticks = start.saturating_sub(note.start_tick).max(1);
            }
        }
        for id in to_remove {
            self.notes.remove(&id);
            self.last_chord_note_ids.remove(&id);
        }
        Ok(())
    }

    fn shift_notes_from(&mut self, from_tick: u64, delta: u64) -> Result<(), StepInputError> {
        for note in self.notes.values_mut() {
            if note.start_tick >= from_tick {
                note.start_tick = note
                    .start_tick
                    .checked_add(delta)
                    .ok_or(StepInputError::DurationOverflow)?;
            }
        }
        Ok(())
    }

    fn capture_snapshot(&self) -> StepInputSnapshot {
        StepInputSnapshot {
            cursor_tick: self.cursor_tick,
            step_index: self.step_index,
            next_note_id: self.next_note_id,
            notes: self.notes.clone(),
            active_ties: self.active_ties.clone(),
            last_chord_note_ids: self.last_chord_note_ids.clone(),
            last_timestamp: self.last_timestamp,
        }
    }

    fn push_undo_snapshot(&mut self) {
        let snapshot = self.capture_snapshot();
        if self.undo_stack.len() >= self.config.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    fn restore_snapshot(&mut self, snapshot: StepInputSnapshot) {
        self.cursor_tick = snapshot.cursor_tick;
        self.step_index = snapshot.step_index;
        self.next_note_id = snapshot.next_note_id;
        self.notes = snapshot.notes;
        self.active_ties = snapshot.active_ties;
        self.last_chord_note_ids = snapshot.last_chord_note_ids;
        self.last_timestamp = snapshot.last_timestamp;
        self.pending.clear();
    }

    fn record_diagnostic(&mut self, severity: DiagnosticSeverity, code: &str, message: String) {
        self.diagnostics.push(StepInputDiagnostic {
            severity,
            code: code.to_string(),
            message,
            tick: self.cursor_tick,
        });
    }
}

pub fn simulate_script(
    config: &StepInputConfig,
    events: &[StepInputEvent],
) -> Result<StepInputReport, StepInputError> {
    let mut engine = StepInputEngine::new(config.clone())?;
    for event in events {
        engine.apply_event(event.clone())?;
    }
    Ok(engine.build_report())
}

fn validate_ppq(ppq: u64) -> Result<(), StepInputError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(StepInputError::InvalidPpq { actual: ppq });
    }
    Ok(())
}

fn validate_channel_pitch(channel: u8, pitch: u8) -> Result<(), StepInputError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(StepInputError::InvalidMidiChannel { channel });
    }
    if pitch > MAX_MIDI_PITCH {
        return Err(StepInputError::InvalidMidiPitch { pitch });
    }
    Ok(())
}

fn rounded_div_u128(numerator: u128, denominator: u128) -> Result<u64, StepInputError> {
    if denominator == 0 {
        return Err(StepInputError::DurationOverflow);
    }
    let rounded = numerator
        .checked_add(denominator / 2)
        .ok_or(StepInputError::DurationOverflow)?
        / denominator;
    u64::try_from(rounded).map_err(|_| StepInputError::DurationOverflow)
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_u8(hash, byte);
    }
    hash
}

fn parse_u64(raw: &str, line_number: usize, reason: &str) -> Result<u64, StepInputError> {
    raw.parse::<u64>()
        .map_err(|_| StepInputError::InvalidEncodedRecord {
            line_number,
            reason: reason.to_string(),
        })
}

fn parse_u32(raw: &str, line_number: usize, reason: &str) -> Result<u32, StepInputError> {
    raw.parse::<u32>()
        .map_err(|_| StepInputError::InvalidEncodedRecord {
            line_number,
            reason: reason.to_string(),
        })
}

fn parse_u8(raw: &str, line_number: usize, reason: &str) -> Result<u8, StepInputError> {
    raw.parse::<u8>()
        .map_err(|_| StepInputError::InvalidEncodedRecord {
            line_number,
            reason: reason.to_string(),
        })
}

#[cfg(test)]
mod tests;
