use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u64 = 960;
const MIN_BPM_MILLI: u64 = 20_000;
const MAX_BPM_MILLI: u64 = 400_000;
const DEFAULT_BPM_MILLI: u64 = 120_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const DEFAULT_SWING_PERMILLE: u16 = 500;
const MIN_GATE_PERMILLE: u16 = 50;
const MAX_GATE_PERMILLE: u16 = 1_000;
const DEFAULT_GATE_PERMILLE: u16 = 750;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_SLEW_PERMILLE: u16 = 1_000;
const MAX_TRACKED_PADS: usize = 64;
const MAX_REPEAT_EVENTS_PER_BLOCK: usize = 1_024;
const MAX_HISTORY_ENTRIES: usize = 128;
const MAX_HUMANIZE_TIMING_TICKS: u32 = 120;
const MAX_HUMANIZE_VELOCITY_DELTA: u8 = 40;
const MAX_HUMANIZE_GATE_PERMILLE: u16 = 250;
const MAX_CURVE_EXPONENT_MILLI: i32 = 4_000;
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn min_bpm_milli() -> u64 {
    MIN_BPM_MILLI
}

pub fn max_bpm_milli() -> u64 {
    MAX_BPM_MILLI
}

pub fn min_swing_permille() -> u16 {
    MIN_SWING_PERMILLE
}

pub fn max_swing_permille() -> u16 {
    MAX_SWING_PERMILLE
}

pub fn min_gate_permille() -> u16 {
    MIN_GATE_PERMILLE
}

pub fn max_gate_permille() -> u16 {
    MAX_GATE_PERMILLE
}

pub fn max_tracked_pads() -> usize {
    MAX_TRACKED_PADS
}

pub fn max_repeat_events_per_block() -> usize {
    MAX_REPEAT_EVENTS_PER_BLOCK
}

pub fn snapshot_schema_version() -> u32 {
    SNAPSHOT_SCHEMA_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteRepeatSpecError {
    InvalidPpq {
        actual: u64,
    },
    InvalidBpmMilli {
        actual: u64,
        min: u64,
        max: u64,
    },
    InvalidSampleRate {
        actual: u32,
        min: u32,
        max: u32,
    },
    InvalidSwingPercent {
        actual_permille: u16,
        min: u16,
        max: u16,
    },
    InvalidGateRatio {
        actual_permille: u16,
        min: u16,
        max: u16,
    },
    InvalidWeightPermille {
        field: String,
        actual: u16,
    },
    InvalidVelocityRange {
        min: u8,
        max: u8,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiVelocity {
        velocity: u8,
    },
    InvalidAftertouchValue {
        value: u8,
    },
    InvalidDeadzone {
        low: u8,
        high: u8,
    },
    InvalidSlewFactor {
        actual_permille: u16,
    },
    InvalidCurveExponent {
        exponent_milli: i32,
    },
    InvalidTickWindow {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidHumanizeTiming {
        actual: u32,
        limit: u32,
    },
    InvalidHumanizeVelocity {
        actual: u8,
        limit: u8,
    },
    InvalidHumanizeGate {
        actual_permille: u16,
        limit: u16,
    },
    InvalidMaxRepeats {
        max_repeats: u16,
    },
    InvalidDurationBounds {
        min_ticks: u64,
        max_ticks: u64,
    },
    PadCapacityExceeded {
        limit: usize,
    },
    PadNotFound {
        note: u8,
        channel: u8,
    },
    EventBufferOverflow {
        limit: usize,
    },
    RateSwitchRejected {
        reason: String,
    },
    InvalidPresetName {
        name: String,
    },
    InvalidSnapshotVersion {
        actual: u32,
        expected: u32,
    },
    ArithmeticOverflow,
    InvalidSwingDetectionInput,
}

impl fmt::Display for NoteRepeatSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(f, "无效的 PPQ 时间分辨率: {actual}，有效范围为 24..=9600")
            }
            Self::InvalidBpmMilli { actual, min, max } => {
                write!(
                    f,
                    "无效的速度值(毫 BPM): {actual}，允许范围为 {min}..={max}"
                )
            }
            Self::InvalidSampleRate { actual, min, max } => {
                write!(f, "无效的采样率: {actual} Hz，允许范围为 {min}..={max} Hz")
            }
            Self::InvalidSwingPercent {
                actual_permille,
                min,
                max,
            } => {
                write!(
                    f,
                    "无效的摇摆比例千分比: {actual_permille}，MPC 摇摆允许范围为 {min}..={max}"
                )
            }
            Self::InvalidGateRatio {
                actual_permille,
                min,
                max,
            } => {
                write!(
                    f,
                    "无效的门限比例千分比: {actual_permille}，允许范围为 {min}..={max}"
                )
            }
            Self::InvalidWeightPermille { field, actual } => {
                write!(
                    f,
                    "参数 {field} 的千分比权重无效: {actual}，允许范围为 0..=1000"
                )
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(f, "无效的力度范围: {min}..={max}，需满足 min <= max <= 127")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音符编号: {note}，允许范围为 0..=127")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "无效的 MIDI 通道编号: {channel}，允许范围为 0..=15")
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(f, "无效的 MIDI 力度值: {velocity}，允许范围为 0..=127")
            }
            Self::InvalidAftertouchValue { value } => {
                write!(f, "无效的触后压力值: {value}，允许范围为 0..=127")
            }
            Self::InvalidDeadzone { low, high } => {
                write!(
                    f,
                    "无效的触后死区区间: {low}..={high}，需满足 low < high 且均不超过 127"
                )
            }
            Self::InvalidSlewFactor { actual_permille } => {
                write!(
                    f,
                    "无效的压力平滑系数千分比: {actual_permille}，允许范围为 0..=1000"
                )
            }
            Self::InvalidCurveExponent { exponent_milli } => {
                write!(
                    f,
                    "无效的压力曲线曲率千分比: {exponent_milli}，允许范围为 -4000..=4000"
                )
            }
            Self::InvalidTickWindow {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "无效的处理时间窗口: [{start_tick}, {end_tick})，需满足 start_tick <= end_tick"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效的拍号: {numerator}/{denominator}")
            }
            Self::InvalidHumanizeTiming { actual, limit } => {
                write!(
                    f,
                    "人性化时序抖动超出上限: {actual} ticks，最大允许 {limit} ticks"
                )
            }
            Self::InvalidHumanizeVelocity { actual, limit } => {
                write!(f, "人性化力度抖动超出上限: {actual}，最大允许 {limit}")
            }
            Self::InvalidHumanizeGate {
                actual_permille,
                limit,
            } => {
                write!(
                    f,
                    "人性化门限抖动超出上限: {actual_permille}‰，最大允许 {limit}‰"
                )
            }
            Self::InvalidMaxRepeats { max_repeats } => {
                write!(f, "定时突发模式最大重复次数无效: {max_repeats}，必须大于 0")
            }
            Self::InvalidDurationBounds {
                min_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "无效的音符时值边界: {min_ticks}..={max_ticks}，需满足 1 <= min_ticks <= max_ticks"
                )
            }
            Self::PadCapacityExceeded { limit } => {
                write!(f, "并发按压打击垫数量超出上限: {limit}")
            }
            Self::PadNotFound { note, channel } => {
                write!(f, "未找到对应打击垫状态: 通道 {channel} 音符 {note}")
            }
            Self::EventBufferOverflow { limit } => {
                write!(f, "单块重复音符事件缓冲超出上限: {limit}")
            }
            Self::RateSwitchRejected { reason } => {
                write!(f, "速率切换请求被拒绝: {reason}")
            }
            Self::InvalidPresetName { name } => {
                write!(f, "未找到指定音符重复预置: {name}")
            }
            Self::InvalidSnapshotVersion { actual, expected } => {
                write!(
                    f,
                    "快照架构版本不匹配: 实际版本 {actual}，期望版本 {expected}"
                )
            }
            Self::ArithmeticOverflow => write!(f, "时间或力度换算发生整数溢出"),
            Self::InvalidSwingDetectionInput => {
                write!(f, "摇摆比例反推输入无效，奇数拍位置必须位于有效配对区间内")
            }
        }
    }
}

impl std::error::Error for NoteRepeatSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PadKey {
    pub channel: u8,
    pub note: u8,
}

impl PadKey {
    pub fn new(channel: u8, note: u8) -> Result<Self, NoteRepeatSpecError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(NoteRepeatSpecError::InvalidMidiChannel { channel });
        }
        if note > MAX_MIDI_NOTE {
            return Err(NoteRepeatSpecError::InvalidMidiNote { note });
        }
        Ok(Self { channel, note })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RepeatRate {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthDotted,
    EighthTriplet,
    Sixteenth,
    SixteenthDotted,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
    SixtyFourthTriplet,
}

impl RepeatRate {
    pub fn all() -> [Self; 12] {
        [
            Self::Quarter,
            Self::QuarterTriplet,
            Self::Eighth,
            Self::EighthDotted,
            Self::EighthTriplet,
            Self::Sixteenth,
            Self::SixteenthDotted,
            Self::SixteenthTriplet,
            Self::ThirtySecond,
            Self::ThirtySecondTriplet,
            Self::SixtyFourth,
            Self::SixtyFourthTriplet,
        ]
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::QuarterTriplet => "1/4T",
            Self::Eighth => "1/8",
            Self::EighthDotted => "1/8D",
            Self::EighthTriplet => "1/8T",
            Self::Sixteenth => "1/16",
            Self::SixteenthDotted => "1/16D",
            Self::SixteenthTriplet => "1/16T",
            Self::ThirtySecond => "1/32",
            Self::ThirtySecondTriplet => "1/32T",
            Self::SixtyFourth => "1/64",
            Self::SixtyFourthTriplet => "1/64T",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符 (1/4)",
            Self::QuarterTriplet => "四分三连音 (1/4T)",
            Self::Eighth => "八分音符 (1/8)",
            Self::EighthDotted => "附点八分音符 (1/8D)",
            Self::EighthTriplet => "八分三连音 (1/8T)",
            Self::Sixteenth => "十六分音符 (1/16)",
            Self::SixteenthDotted => "附点十六分音符 (1/16D)",
            Self::SixteenthTriplet => "十六分三连音 (1/16T)",
            Self::ThirtySecond => "三十二分音符 (1/32)",
            Self::ThirtySecondTriplet => "三十二分三连音 (1/32T)",
            Self::SixtyFourth => "六十四分音符 (1/64)",
            Self::SixtyFourthTriplet => "六十四分三连音 (1/64T)",
        }
    }

    pub fn from_short_code(code: &str) -> Result<Self, NoteRepeatSpecError> {
        let normalized = code.trim().to_ascii_uppercase();
        let rate = match normalized.as_str() {
            "1/4" => Self::Quarter,
            "1/4T" => Self::QuarterTriplet,
            "1/8" => Self::Eighth,
            "1/8D" => Self::EighthDotted,
            "1/8T" => Self::EighthTriplet,
            "1/16" => Self::Sixteenth,
            "1/16D" => Self::SixteenthDotted,
            "1/16T" => Self::SixteenthTriplet,
            "1/32" => Self::ThirtySecond,
            "1/32T" => Self::ThirtySecondTriplet,
            "1/64" => Self::SixtyFourth,
            "1/64T" => Self::SixtyFourthTriplet,
            _ => {
                return Err(NoteRepeatSpecError::RateSwitchRejected {
                    reason: format!("不支持的速率标记: {code}"),
                });
            }
        };
        Ok(rate)
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }

    pub fn is_dotted(self) -> bool {
        matches!(self, Self::EighthDotted | Self::SixteenthDotted)
    }

    pub fn supports_mpc_swing(self) -> bool {
        matches!(
            self,
            Self::Eighth | Self::Sixteenth | Self::ThirtySecond | Self::SixtyFourth
        )
    }

    pub fn numerator_multiplier(self) -> u64 {
        match self {
            Self::Quarter => 1,
            Self::QuarterTriplet => 2,
            Self::Eighth => 1,
            Self::EighthDotted => 3,
            Self::EighthTriplet => 1,
            Self::Sixteenth => 1,
            Self::SixteenthDotted => 3,
            Self::SixteenthTriplet => 1,
            Self::ThirtySecond => 1,
            Self::ThirtySecondTriplet => 1,
            Self::SixtyFourth => 1,
            Self::SixtyFourthTriplet => 1,
        }
    }

    pub fn denominator_divisor(self) -> u64 {
        match self {
            Self::Quarter => 1,
            Self::QuarterTriplet => 3,
            Self::Eighth => 2,
            Self::EighthDotted => 4,
            Self::EighthTriplet => 3,
            Self::Sixteenth => 4,
            Self::SixteenthDotted => 8,
            Self::SixteenthTriplet => 6,
            Self::ThirtySecond => 8,
            Self::ThirtySecondTriplet => 12,
            Self::SixtyFourth => 16,
            Self::SixtyFourthTriplet => 24,
        }
    }

    pub fn step_ticks(self, ppq: u64) -> Result<u64, NoteRepeatSpecError> {
        validate_ppq(ppq)?;
        let num = u128::from(ppq)
            .checked_mul(u128::from(self.numerator_multiplier()))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.denominator_divisor());
        let rounded = (num + den / 2) / den;
        let ticks = u64::try_from(rounded).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)?;
        Ok(ticks.max(1))
    }

    pub fn swing_pair_ticks(self, ppq: u64) -> Result<u64, NoteRepeatSpecError> {
        let step = self.step_ticks(ppq)?;
        step.checked_mul(2)
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)
    }

    pub fn next_faster(self) -> Self {
        match self {
            Self::Quarter => Self::EighthDotted,
            Self::EighthDotted => Self::QuarterTriplet,
            Self::QuarterTriplet => Self::Eighth,
            Self::Eighth => Self::SixteenthDotted,
            Self::SixteenthDotted => Self::EighthTriplet,
            Self::EighthTriplet => Self::Sixteenth,
            Self::Sixteenth => Self::SixteenthTriplet,
            Self::SixteenthTriplet => Self::ThirtySecond,
            Self::ThirtySecond => Self::ThirtySecondTriplet,
            Self::ThirtySecondTriplet => Self::SixtyFourth,
            Self::SixtyFourth => Self::SixtyFourthTriplet,
            Self::SixtyFourthTriplet => Self::SixtyFourthTriplet,
        }
    }

    pub fn next_slower(self) -> Self {
        match self {
            Self::SixtyFourthTriplet => Self::SixtyFourth,
            Self::SixtyFourth => Self::ThirtySecondTriplet,
            Self::ThirtySecondTriplet => Self::ThirtySecond,
            Self::ThirtySecond => Self::SixteenthTriplet,
            Self::SixteenthTriplet => Self::Sixteenth,
            Self::Sixteenth => Self::EighthTriplet,
            Self::EighthTriplet => Self::SixteenthDotted,
            Self::SixteenthDotted => Self::Eighth,
            Self::Eighth => Self::QuarterTriplet,
            Self::QuarterTriplet => Self::EighthDotted,
            Self::EighthDotted => Self::Quarter,
            Self::Quarter => Self::Quarter,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignatureSpec {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignatureSpec {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, NoteRepeatSpecError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(NoteRepeatSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self, ppq: u64) -> Result<u64, NoteRepeatSpecError> {
        validate_ppq(ppq)?;
        let num = u128::from(ppq)
            .checked_mul(4)
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.denominator);
        let beat = (num + den / 2) / den;
        u64::try_from(beat).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
    }

    pub fn ticks_per_bar(self, ppq: u64) -> Result<u64, NoteRepeatSpecError> {
        let beat = self.ticks_per_beat(ppq)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickSampleConverter {
    pub ppq: u64,
    pub bpm_milli: u64,
    pub sample_rate_hz: u32,
}

impl TickSampleConverter {
    pub fn new(ppq: u64, bpm_milli: u64, sample_rate_hz: u32) -> Result<Self, NoteRepeatSpecError> {
        validate_ppq(ppq)?;
        validate_bpm_milli(bpm_milli)?;
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            ppq,
            bpm_milli,
            sample_rate_hz,
        })
    }

    pub fn ticks_to_samples(self, ticks: u64) -> Result<u64, NoteRepeatSpecError> {
        let num = u128::from(ticks)
            .checked_mul(u128::from(self.sample_rate_hz))
            .and_then(|v| v.checked_mul(60_000))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.ppq)
            .checked_mul(u128::from(self.bpm_milli))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let rounded = (num + den / 2) / den;
        u64::try_from(rounded).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
    }

    pub fn samples_to_ticks(self, samples: u64) -> Result<u64, NoteRepeatSpecError> {
        let num = u128::from(samples)
            .checked_mul(u128::from(self.ppq))
            .and_then(|v| v.checked_mul(u128::from(self.bpm_milli)))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.sample_rate_hz)
            .checked_mul(60_000)
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let rounded = (num + den / 2) / den;
        u64::try_from(rounded).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
    }

    pub fn step_duration_micros(self, rate: RepeatRate) -> Result<u64, NoteRepeatSpecError> {
        let step_ticks = rate.step_ticks(self.ppq)?;
        let num = u128::from(step_ticks)
            .checked_mul(60_000_000_000)
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.ppq)
            .checked_mul(u128::from(self.bpm_milli))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let rounded = (num + den / 2) / den;
        u64::try_from(rounded).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
    }

    pub fn repeats_per_minute_milli(self, rate: RepeatRate) -> Result<u64, NoteRepeatSpecError> {
        let step_ticks = rate.step_ticks(self.ppq)?;
        let num = u128::from(self.bpm_milli)
            .checked_mul(u128::from(self.ppq))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let den = u128::from(step_ticks);
        let rounded = (num + den / 2) / den;
        u64::try_from(rounded).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingGridPreset {
    Straight50,
    Mpc54,
    Mpc57,
    Mpc60,
    Mpc62,
    TripletFeel66,
    HardShuffle71,
    MaxSwing75,
}

impl SwingGridPreset {
    pub fn all() -> [Self; 8] {
        [
            Self::Straight50,
            Self::Mpc54,
            Self::Mpc57,
            Self::Mpc60,
            Self::Mpc62,
            Self::TripletFeel66,
            Self::HardShuffle71,
            Self::MaxSwing75,
        ]
    }

    pub fn swing_permille(self) -> u16 {
        match self {
            Self::Straight50 => 500,
            Self::Mpc54 => 540,
            Self::Mpc57 => 570,
            Self::Mpc60 => 600,
            Self::Mpc62 => 620,
            Self::TripletFeel66 => 667,
            Self::HardShuffle71 => 710,
            Self::MaxSwing75 => 750,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight50 => "直拍无摇摆 (50.0%)",
            Self::Mpc54 => "MPC 轻度律动 (54.0%)",
            Self::Mpc57 => "MPC 经典松弛 (57.0%)",
            Self::Mpc60 => "MPC 黄金摇摆 (60.0%)",
            Self::Mpc62 => "MPC 强化摇摆 (62.0%)",
            Self::TripletFeel66 => "经典三连音感 (66.7%)",
            Self::HardShuffle71 => "重度拖拍洗牌 (71.0%)",
            Self::MaxSwing75 => "极限附点摇摆 (75.0%)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpcSwingGridSpec {
    pub ppq: u64,
    pub rate: RepeatRate,
    pub swing_permille: u16,
    pub strength_permille: u16,
    pub accent_even_delta: i8,
    pub accent_odd_delta: i8,
    pub triplet_exempt: bool,
}

impl Default for MpcSwingGridSpec {
    fn default() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            rate: RepeatRate::Sixteenth,
            swing_permille: DEFAULT_SWING_PERMILLE,
            strength_permille: 1_000,
            accent_even_delta: 0,
            accent_odd_delta: 0,
            triplet_exempt: true,
        }
    }
}

impl MpcSwingGridSpec {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        validate_ppq(self.ppq)?;
        validate_swing_permille(self.swing_permille)?;
        validate_weight("摇摆强度", self.strength_permille)?;
        Ok(())
    }

    pub fn from_preset(
        rate: RepeatRate,
        preset: SwingGridPreset,
    ) -> Result<Self, NoteRepeatSpecError> {
        let spec = Self {
            ppq: CANONICAL_PPQ,
            rate,
            swing_permille: preset.swing_permille(),
            strength_permille: 1_000,
            accent_even_delta: 0,
            accent_odd_delta: 0,
            triplet_exempt: true,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn is_swung_step(&self, step_index: u64) -> bool {
        if self.triplet_exempt && !self.rate.supports_mpc_swing() {
            return false;
        }
        (step_index % 2) == 1
    }

    pub fn swing_offset_ticks(&self, step_index: u64) -> Result<i64, NoteRepeatSpecError> {
        self.validate()?;
        if !self.is_swung_step(step_index) {
            return Ok(0);
        }
        let delta_permille = u128::from(self.swing_permille - MIN_SWING_PERMILLE);
        if delta_permille == 0 || self.strength_permille == 0 {
            return Ok(0);
        }
        let pair_ticks = u128::from(self.rate.swing_pair_ticks(self.ppq)?);
        let raw_num = pair_ticks
            .checked_mul(delta_permille)
            .and_then(|v| v.checked_mul(u128::from(self.strength_permille)))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let denom = 1_000_000_u128;
        let offset = (raw_num + denom / 2) / denom;
        i64::try_from(offset).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
    }

    pub fn resolve_step_tick(&self, step_index: u64) -> Result<u64, NoteRepeatSpecError> {
        self.validate()?;
        let step_ticks = self.rate.step_ticks(self.ppq)?;
        let base_tick = step_index
            .checked_mul(step_ticks)
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let offset = self.swing_offset_ticks(step_index)?;
        if offset >= 0 {
            base_tick
                .checked_add(offset as u64)
                .ok_or(NoteRepeatSpecError::ArithmeticOverflow)
        } else {
            Ok(base_tick.saturating_sub(offset.unsigned_abs()))
        }
    }

    pub fn step_accent_delta(&self, step_index: u64) -> i8 {
        if (step_index % 2) == 0 {
            self.accent_even_delta
        } else {
            self.accent_odd_delta
        }
    }

    pub fn find_step_index_at_or_after(&self, start_tick: u64) -> Result<u64, NoteRepeatSpecError> {
        self.validate()?;
        let step_ticks = self.rate.step_ticks(self.ppq)?;
        let mut idx = start_tick / step_ticks;
        if idx > 0 {
            idx = idx.saturating_sub(1);
        }
        while self.resolve_step_tick(idx)? < start_tick {
            idx = idx
                .checked_add(1)
                .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        }
        Ok(idx)
    }

    pub fn quantize_tick_to_grid(
        &self,
        raw_tick: u64,
        quantize_strength_permille: u16,
    ) -> Result<u64, NoteRepeatSpecError> {
        self.validate()?;
        validate_weight("量化吸附强度", quantize_strength_permille)?;
        let upper_idx = self.find_step_index_at_or_after(raw_tick)?;
        let upper_tick = self.resolve_step_tick(upper_idx)?;
        let target_tick = if upper_idx == 0 {
            upper_tick
        } else {
            let lower_tick = self.resolve_step_tick(upper_idx - 1)?;
            let dist_lower = raw_tick.saturating_sub(lower_tick);
            let dist_upper = upper_tick.saturating_sub(raw_tick);
            if dist_lower <= dist_upper {
                lower_tick
            } else {
                upper_tick
            }
        };
        let diff = i128::from(target_tick) - i128::from(raw_tick);
        let scaled = (diff * i128::from(quantize_strength_permille)) / 1_000_i128;
        let adjusted = i128::from(raw_tick) + scaled;
        if adjusted <= 0 {
            Ok(0)
        } else {
            u64::try_from(adjusted).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)
        }
    }

    pub fn generate_bar_grid(
        &self,
        bar_index: u32,
        time_sig: TimeSignatureSpec,
    ) -> Result<Vec<SwingPhasePoint>, NoteRepeatSpecError> {
        self.validate()?;
        let bar_ticks = time_sig.ticks_per_bar(self.ppq)?;
        let bar_start = bar_ticks
            .checked_mul(u64::from(bar_index))
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let bar_end = bar_start
            .checked_add(bar_ticks)
            .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        let step_ticks = self.rate.step_ticks(self.ppq)?;
        let mut idx = self.find_step_index_at_or_after(bar_start)?;
        let mut points = Vec::new();
        loop {
            let base_tick = idx
                .checked_mul(step_ticks)
                .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
            let swung_tick = self.resolve_step_tick(idx)?;
            if swung_tick >= bar_end {
                break;
            }
            let offset_ticks = self.swing_offset_ticks(idx)?;
            points.push(SwingPhasePoint {
                step_index: idx,
                base_tick,
                swung_tick,
                offset_ticks,
                is_odd_step: (idx % 2) == 1,
                accent_delta: self.step_accent_delta(idx),
            });
            idx = idx
                .checked_add(1)
                .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        }
        Ok(points)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingPhasePoint {
    pub step_index: u64,
    pub base_tick: u64,
    pub swung_tick: u64,
    pub offset_ticks: i64,
    pub is_odd_step: bool,
    pub accent_delta: i8,
}

pub fn detect_effective_swing_permille(
    even_tick: u64,
    odd_tick: u64,
    pair_ticks: u64,
) -> Result<u16, NoteRepeatSpecError> {
    if pair_ticks == 0 || odd_tick <= even_tick {
        return Err(NoteRepeatSpecError::InvalidSwingDetectionInput);
    }
    let delta = odd_tick - even_tick;
    if delta >= pair_ticks {
        return Err(NoteRepeatSpecError::InvalidSwingDetectionInput);
    }
    let ratio =
        (u128::from(delta) * 1_000_u128 + u128::from(pair_ticks) / 2) / u128::from(pair_ticks);
    let permille = u16::try_from(ratio).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)?;
    Ok(permille.clamp(MIN_SWING_PERMILLE, MAX_SWING_PERMILLE))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AftertouchSourceMode {
    Disabled,
    ChannelOnly,
    PolyphonicOnly,
    HybridMax,
    HybridBlend { poly_weight_permille: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureCurve {
    Linear,
    Exponential { curvature_milli: i32 },
    Logarithmic,
    SCurve,
    HardStep { threshold: u8 },
    InvertedLinear,
}

impl PressureCurve {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        match *self {
            Self::Exponential { curvature_milli } => {
                if !(-MAX_CURVE_EXPONENT_MILLI..=MAX_CURVE_EXPONENT_MILLI)
                    .contains(&curvature_milli)
                {
                    return Err(NoteRepeatSpecError::InvalidCurveExponent {
                        exponent_milli: curvature_milli,
                    });
                }
                Ok(())
            }
            Self::HardStep { threshold } => {
                if threshold > MAX_MIDI_VELOCITY {
                    return Err(NoteRepeatSpecError::InvalidAftertouchValue { value: threshold });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn apply_permille(&self, input_permille: u16) -> u16 {
        let clamped = input_permille.min(1_000);
        let x = f64::from(clamped) / 1_000.0;
        let y = match *self {
            Self::Linear => x,
            Self::Exponential { curvature_milli } => {
                if curvature_milli == 0 {
                    x
                } else {
                    let k = f64::from(curvature_milli) / 1_000.0;
                    let exp_k = k.exp();
                    let denom = exp_k - 1.0;
                    if denom.abs() < 1e-9 {
                        x
                    } else {
                        ((k * x).exp() - 1.0) / denom
                    }
                }
            }
            Self::Logarithmic => (1.0 + 9.0 * x).ln() / 10.0_f64.ln(),
            Self::SCurve => x * x * (3.0 - 2.0 * x),
            Self::HardStep { threshold } => {
                let thresh_norm = f64::from(threshold) / f64::from(MAX_MIDI_VELOCITY);
                if x >= thresh_norm { 1.0 } else { 0.0 }
            }
            Self::InvertedLinear => 1.0 - x,
        };
        let scaled = (y.clamp(0.0, 1.0) * 1_000.0).round();
        (scaled as u16).min(1_000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressureMappingSpec {
    pub source_mode: AftertouchSourceMode,
    pub curve: PressureCurve,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub base_velocity_weight_permille: u16,
    pub pressure_weight_permille: u16,
    pub slew_attack_permille: u16,
    pub slew_release_permille: u16,
    pub deadzone_low: u8,
    pub deadzone_high: u8,
    pub allow_zero_velocity: bool,
    pub peak_hold_steps: u8,
}

impl Default for PressureMappingSpec {
    fn default() -> Self {
        Self {
            source_mode: AftertouchSourceMode::HybridMax,
            curve: PressureCurve::Linear,
            min_velocity: 20,
            max_velocity: MAX_MIDI_VELOCITY,
            base_velocity_weight_permille: 250,
            pressure_weight_permille: 750,
            slew_attack_permille: 1_000,
            slew_release_permille: 650,
            deadzone_low: 0,
            deadzone_high: MAX_MIDI_VELOCITY,
            allow_zero_velocity: false,
            peak_hold_steps: 0,
        }
    }
}

impl PressureMappingSpec {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        self.curve.validate()?;
        if let AftertouchSourceMode::HybridBlend {
            poly_weight_permille,
        } = self.source_mode
        {
            validate_weight("复音触后混合权重", poly_weight_permille)?;
        }
        if self.min_velocity > self.max_velocity || self.max_velocity > MAX_MIDI_VELOCITY {
            return Err(NoteRepeatSpecError::InvalidVelocityRange {
                min: self.min_velocity,
                max: self.max_velocity,
            });
        }
        validate_weight("初始力度权重", self.base_velocity_weight_permille)?;
        validate_weight("触后压力权重", self.pressure_weight_permille)?;
        if self.slew_attack_permille > MAX_SLEW_PERMILLE {
            return Err(NoteRepeatSpecError::InvalidSlewFactor {
                actual_permille: self.slew_attack_permille,
            });
        }
        if self.slew_release_permille > MAX_SLEW_PERMILLE {
            return Err(NoteRepeatSpecError::InvalidSlewFactor {
                actual_permille: self.slew_release_permille,
            });
        }
        if self.deadzone_low >= self.deadzone_high || self.deadzone_high > MAX_MIDI_VELOCITY {
            return Err(NoteRepeatSpecError::InvalidDeadzone {
                low: self.deadzone_low,
                high: self.deadzone_high,
            });
        }
        Ok(())
    }

    pub fn normalize_raw_pressure(&self, raw: u8) -> u16 {
        let clamped = raw.min(MAX_MIDI_VELOCITY);
        if clamped <= self.deadzone_low {
            return 0;
        }
        if clamped >= self.deadzone_high {
            return 1_000;
        }
        let span = u32::from(self.deadzone_high - self.deadzone_low);
        let rel = u32::from(clamped - self.deadzone_low);
        let norm = (rel * 1_000 + span / 2) / span;
        (norm as u16).min(1_000)
    }

    pub fn combine_sources(&self, channel_raw: u8, poly_raw: u8) -> u8 {
        let ch = channel_raw.min(MAX_MIDI_VELOCITY);
        let po = poly_raw.min(MAX_MIDI_VELOCITY);
        match self.source_mode {
            AftertouchSourceMode::Disabled => 0,
            AftertouchSourceMode::ChannelOnly => ch,
            AftertouchSourceMode::PolyphonicOnly => po,
            AftertouchSourceMode::HybridMax => ch.max(po),
            AftertouchSourceMode::HybridBlend {
                poly_weight_permille,
            } => {
                let pw = u32::from(poly_weight_permille.min(1_000));
                let cw = 1_000 - pw;
                let blended = (u32::from(po) * pw + u32::from(ch) * cw + 500) / 1_000;
                (blended as u8).min(MAX_MIDI_VELOCITY)
            }
        }
    }

    pub fn map_to_velocity(
        &self,
        initial_velocity: u8,
        smoothed_pressure_permille: u16,
        accent_delta: i8,
        decay_factor_permille: u16,
    ) -> u8 {
        let curved_permille = self.curve.apply_permille(smoothed_pressure_permille);
        let range = u32::from(self.max_velocity.saturating_sub(self.min_velocity));
        let pressure_vel =
            u32::from(self.min_velocity) + (range * u32::from(curved_permille) + 500) / 1_000;

        let effective_vel = if matches!(self.source_mode, AftertouchSourceMode::Disabled) {
            u32::from(initial_velocity.min(MAX_MIDI_VELOCITY))
        } else {
            let bw = u32::from(self.base_velocity_weight_permille);
            let pw = u32::from(self.pressure_weight_permille);
            let sum = bw + pw;
            if sum == 0 {
                u32::from(initial_velocity.min(MAX_MIDI_VELOCITY))
            } else {
                (u32::from(initial_velocity.min(MAX_MIDI_VELOCITY)) * bw
                    + pressure_vel * pw
                    + sum / 2)
                    / sum
            }
        };

        let decayed = (effective_vel * u32::from(decay_factor_permille.min(1_000)) + 500) / 1_000;
        let with_accent = i32::from(decayed as u16) + i32::from(accent_delta);
        let lower = if self.allow_zero_velocity { 0 } else { 1 };
        with_accent.clamp(lower, i32::from(MAX_MIDI_VELOCITY)) as u8
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PressureTrackerState {
    pub channel_pressure: BTreeMap<u8, u8>,
    pub poly_pressure: BTreeMap<PadKey, u8>,
    pub smoothed_permille: BTreeMap<PadKey, u16>,
    pub peak_hold_counters: BTreeMap<PadKey, u8>,
}

impl PressureTrackerState {
    pub fn set_channel_pressure(
        &mut self,
        channel: u8,
        value: u8,
    ) -> Result<(), NoteRepeatSpecError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(NoteRepeatSpecError::InvalidMidiChannel { channel });
        }
        if value > MAX_MIDI_VELOCITY {
            return Err(NoteRepeatSpecError::InvalidAftertouchValue { value });
        }
        self.channel_pressure.insert(channel, value);
        Ok(())
    }

    pub fn set_poly_pressure(&mut self, key: PadKey, value: u8) -> Result<(), NoteRepeatSpecError> {
        if value > MAX_MIDI_VELOCITY {
            return Err(NoteRepeatSpecError::InvalidAftertouchValue { value });
        }
        self.poly_pressure.insert(key, value);
        Ok(())
    }

    pub fn raw_for_pad(&self, key: PadKey, spec: &PressureMappingSpec) -> u8 {
        let ch = self
            .channel_pressure
            .get(&key.channel)
            .copied()
            .unwrap_or(0);
        let po = self.poly_pressure.get(&key).copied().unwrap_or(0);
        spec.combine_sources(ch, po)
    }

    pub fn step_smoothed_permille(&mut self, key: PadKey, spec: &PressureMappingSpec) -> (u8, u16) {
        let raw = self.raw_for_pad(key, spec);
        let target = spec.normalize_raw_pressure(raw);
        let prev = self.smoothed_permille.get(&key).copied().unwrap_or(target);
        let hold = self.peak_hold_counters.get(&key).copied().unwrap_or(0);

        let next = if target >= prev {
            if spec.peak_hold_steps > 0 {
                self.peak_hold_counters.insert(key, spec.peak_hold_steps);
            }
            let alpha = u32::from(spec.slew_attack_permille);
            let blended =
                (u32::from(prev) * (1_000 - alpha) + u32::from(target) * alpha + 500) / 1_000;
            blended as u16
        } else if hold > 0 {
            self.peak_hold_counters.insert(key, hold - 1);
            prev
        } else {
            let alpha = u32::from(spec.slew_release_permille);
            let blended =
                (u32::from(prev) * (1_000 - alpha) + u32::from(target) * alpha + 500) / 1_000;
            blended as u16
        };

        let clamped = next.min(1_000);
        self.smoothed_permille.insert(key, clamped);
        (raw, clamped)
    }

    pub fn clear_pad(&mut self, key: PadKey) {
        self.poly_pressure.remove(&key);
        self.smoothed_permille.remove(&key);
        self.peak_hold_counters.remove(&key);
    }

    pub fn reset(&mut self) {
        self.channel_pressure.clear();
        self.poly_pressure.clear();
        self.smoothed_permille.clear();
        self.peak_hold_counters.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatTriggerMode {
    Momentary,
    Latch,
    ToggleHold,
    TimedBurst { max_repeats: u16 },
}

impl RepeatTriggerMode {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        if let Self::TimedBurst { max_repeats } = *self
            && max_repeats == 0
        {
            return Err(NoteRepeatSpecError::InvalidMaxRepeats { max_repeats });
        }
        Ok(())
    }

    pub fn keeps_playing_after_release(self) -> bool {
        matches!(
            self,
            Self::Latch | Self::ToggleHold | Self::TimedBurst { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateModeSpec {
    pub gate_permille: u16,
    pub min_duration_ticks: u64,
    pub max_duration_ticks: u64,
    pub retrigger_cut_previous: bool,
    pub velocity_decay_per_step_permille: u16,
}

impl Default for GateModeSpec {
    fn default() -> Self {
        Self {
            gate_permille: DEFAULT_GATE_PERMILLE,
            min_duration_ticks: 8,
            max_duration_ticks: CANONICAL_PPQ * 4,
            retrigger_cut_previous: true,
            velocity_decay_per_step_permille: 0,
        }
    }
}

impl GateModeSpec {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        validate_gate_permille(self.gate_permille)?;
        if self.min_duration_ticks == 0 || self.min_duration_ticks > self.max_duration_ticks {
            return Err(NoteRepeatSpecError::InvalidDurationBounds {
                min_ticks: self.min_duration_ticks,
                max_ticks: self.max_duration_ticks,
            });
        }
        validate_weight("步进力度衰减", self.velocity_decay_per_step_permille)?;
        Ok(())
    }

    pub fn compute_duration_ticks(
        &self,
        step_ticks: u64,
        gate_jitter_permille: i16,
    ) -> Result<u64, NoteRepeatSpecError> {
        self.validate()?;
        let adjusted_gate = (i32::from(self.gate_permille) + i32::from(gate_jitter_permille))
            .clamp(i32::from(MIN_GATE_PERMILLE), i32::from(MAX_GATE_PERMILLE))
            as u64;
        let scaled = (u128::from(step_ticks) * u128::from(adjusted_gate) + 500) / 1_000;
        let duration =
            u64::try_from(scaled).map_err(|_| NoteRepeatSpecError::ArithmeticOverflow)?;
        Ok(duration.clamp(self.min_duration_ticks, self.max_duration_ticks))
    }

    pub fn decay_factor_permille(&self, repeat_index: u64) -> u16 {
        if self.velocity_decay_per_step_permille == 0 || repeat_index == 0 {
            return 1_000;
        }
        let step_keep =
            (1_000_u64).saturating_sub(u64::from(self.velocity_decay_per_step_permille));
        let mut factor = 1_000_u128;
        let capped_steps = repeat_index.min(64);
        for _ in 0..capped_steps {
            factor = (factor * u128::from(step_keep) + 500) / 1_000;
            if factor == 0 {
                break;
            }
        }
        (factor as u16).min(1_000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeSpec {
    pub enabled: bool,
    pub seed: u64,
    pub timing_jitter_ticks: u32,
    pub velocity_jitter: u8,
    pub gate_jitter_permille: u16,
}

impl Default for HumanizeSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            seed: 0x5EED_CAFE_1701_2027,
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
            gate_jitter_permille: 0,
        }
    }
}

impl HumanizeSpec {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        if self.timing_jitter_ticks > MAX_HUMANIZE_TIMING_TICKS {
            return Err(NoteRepeatSpecError::InvalidHumanizeTiming {
                actual: self.timing_jitter_ticks,
                limit: MAX_HUMANIZE_TIMING_TICKS,
            });
        }
        if self.velocity_jitter > MAX_HUMANIZE_VELOCITY_DELTA {
            return Err(NoteRepeatSpecError::InvalidHumanizeVelocity {
                actual: self.velocity_jitter,
                limit: MAX_HUMANIZE_VELOCITY_DELTA,
            });
        }
        if self.gate_jitter_permille > MAX_HUMANIZE_GATE_PERMILLE {
            return Err(NoteRepeatSpecError::InvalidHumanizeGate {
                actual_permille: self.gate_jitter_permille,
                limit: MAX_HUMANIZE_GATE_PERMILLE,
            });
        }
        Ok(())
    }

    pub fn sample_offsets(&self, key: PadKey, step_index: u64) -> (i64, i8, i16) {
        if !self.enabled {
            return (0, 0, 0);
        }
        let base = self
            .seed
            .wrapping_add(u64::from(key.channel).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            .wrapping_add(u64::from(key.note).wrapping_mul(0xBF58_476D_1CE4_E5B9))
            .wrapping_add(step_index.wrapping_mul(0x94D0_49BB_1331_11EB));

        let timing_offset = if self.timing_jitter_ticks == 0 {
            0
        } else {
            let h = splitmix64(base ^ 0x1111_2222_3333_4444);
            let span = i64::from(self.timing_jitter_ticks) * 2 + 1;
            ((h % (span as u64)) as i64) - i64::from(self.timing_jitter_ticks)
        };

        let velocity_offset = if self.velocity_jitter == 0 {
            0
        } else {
            let h = splitmix64(base ^ 0x5555_6666_7777_8888);
            let span = i32::from(self.velocity_jitter) * 2 + 1;
            (((h % (span as u64)) as i32) - i32::from(self.velocity_jitter)) as i8
        };

        let gate_offset = if self.gate_jitter_permille == 0 {
            0
        } else {
            let h = splitmix64(base ^ 0x9999_AAAA_BBBB_CCCC);
            let span = i32::from(self.gate_jitter_permille) * 2 + 1;
            (((h % (span as u64)) as i32) - i32::from(self.gate_jitter_permille)) as i16
        };

        (timing_offset, velocity_offset, gate_offset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateSwitchTimingMode {
    Immediate,
    NextStepBoundary,
    NextBeatBoundary,
    NextBarBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingRateSwitch {
    pub request_tick: u64,
    pub effective_tick: u64,
    pub target_rate: RepeatRate,
    pub timing_mode: RateSwitchTimingMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateSwitchRecord {
    pub request_tick: u64,
    pub effective_tick: u64,
    pub previous_rate: RepeatRate,
    pub new_rate: RepeatRate,
    pub timing_mode: RateSwitchTimingMode,
    pub preserved_phase_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRepeatPadState {
    pub key: PadKey,
    pub initial_velocity: u8,
    pub pressed: bool,
    pub latched: bool,
    pub active: bool,
    pub trigger_tick: u64,
    pub last_fired_step: Option<u64>,
    pub last_fired_tick: Option<u64>,
    pub active_note_off_tick: Option<u64>,
    pub repeat_count: u64,
    pub last_velocity: u8,
    pub last_pressure_raw: u8,
    pub smoothed_pressure_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatNoteEventKind {
    NoteOn,
    NoteOff,
    NoteOffRetriggerCut,
    NoteOffChoked,
    RateSwitched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatNoteEvent {
    pub tick: u64,
    pub sample_frame: u64,
    pub key: PadKey,
    pub kind: RepeatNoteEventKind,
    pub velocity: u8,
    pub step_index: u64,
    pub rate: RepeatRate,
    pub swing_offset_ticks: i64,
    pub pressure_raw: u8,
    pub pressure_permille: u16,
    pub gate_duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRepeatBlockResult {
    pub start_tick: u64,
    pub end_tick: u64,
    pub active_rate_at_end: RepeatRate,
    pub events: Vec<RepeatNoteEvent>,
    pub rate_switches_applied: u32,
    pub choked_count: u32,
    pub retrigger_cuts: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRepeatEngineConfig {
    pub ppq: u64,
    pub bpm_milli: u64,
    pub sample_rate_hz: u32,
    pub time_sig: TimeSignatureSpec,
    pub active_rate: RepeatRate,
    pub swing_spec: MpcSwingGridSpec,
    pub pressure_spec: PressureMappingSpec,
    pub gate_spec: GateModeSpec,
    pub trigger_mode: RepeatTriggerMode,
    pub humanize_spec: HumanizeSpec,
}

impl Default for NoteRepeatEngineConfig {
    fn default() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            bpm_milli: DEFAULT_BPM_MILLI,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            time_sig: TimeSignatureSpec::default(),
            active_rate: RepeatRate::Sixteenth,
            swing_spec: MpcSwingGridSpec::default(),
            pressure_spec: PressureMappingSpec::default(),
            gate_spec: GateModeSpec::default(),
            trigger_mode: RepeatTriggerMode::Momentary,
            humanize_spec: HumanizeSpec::default(),
        }
    }
}

impl NoteRepeatEngineConfig {
    pub fn validate(&self) -> Result<(), NoteRepeatSpecError> {
        validate_ppq(self.ppq)?;
        validate_bpm_milli(self.bpm_milli)?;
        validate_sample_rate(self.sample_rate_hz)?;
        TimeSignatureSpec::new(self.time_sig.numerator, self.time_sig.denominator)?;
        self.swing_spec.validate()?;
        if self.swing_spec.ppq != self.ppq {
            return Err(NoteRepeatSpecError::InvalidPpq {
                actual: self.swing_spec.ppq,
            });
        }
        if self.swing_spec.rate != self.active_rate {
            return Err(NoteRepeatSpecError::RateSwitchRejected {
                reason: "摇摆网格速率与当前激活速率不一致".to_string(),
            });
        }
        self.pressure_spec.validate()?;
        self.gate_spec.validate()?;
        self.trigger_mode.validate()?;
        self.humanize_spec.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRepeatSnapshot {
    pub schema_version: u32,
    pub config: NoteRepeatEngineConfig,
    pub pending_rate_switch: Option<PendingRateSwitch>,
    pub pads: BTreeMap<PadKey, NoteRepeatPadState>,
    pub choke_groups: BTreeMap<PadKey, u8>,
    pub pressure_tracker: PressureTrackerState,
    pub last_processed_tick: u64,
    pub total_events_emitted: u64,
    pub total_rate_switches: u64,
    pub total_choked_notes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRepeatDiagnostics {
    pub active_rate: RepeatRate,
    pub pending_target_rate: Option<RepeatRate>,
    pub swing_permille: u16,
    pub gate_permille: u16,
    pub trigger_mode: RepeatTriggerMode,
    pub active_pad_count: usize,
    pub latched_pad_count: usize,
    pub pressed_pad_count: usize,
    pub choke_group_count: usize,
    pub total_events_emitted: u64,
    pub total_rate_switches: u64,
    pub total_choked_notes: u64,
    pub rate_usage_counts: BTreeMap<String, u64>,
    pub last_processed_tick: u64,
}

#[derive(Debug, Clone)]
pub struct NoteRepeatEngine {
    config: NoteRepeatEngineConfig,
    pending_rate_switch: Option<PendingRateSwitch>,
    pads: BTreeMap<PadKey, NoteRepeatPadState>,
    choke_groups: BTreeMap<PadKey, u8>,
    pressure_tracker: PressureTrackerState,
    rate_history: Vec<RateSwitchRecord>,
    rate_usage_counts: BTreeMap<String, u64>,
    last_processed_tick: u64,
    total_events_emitted: u64,
    total_rate_switches: u64,
    total_choked_notes: u64,
}

impl NoteRepeatEngine {
    pub fn new(config: NoteRepeatEngineConfig) -> Result<Self, NoteRepeatSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            pending_rate_switch: None,
            pads: BTreeMap::new(),
            choke_groups: BTreeMap::new(),
            pressure_tracker: PressureTrackerState::default(),
            rate_history: Vec::new(),
            rate_usage_counts: BTreeMap::new(),
            last_processed_tick: 0,
            total_events_emitted: 0,
            total_rate_switches: 0,
            total_choked_notes: 0,
        })
    }

    pub fn config(&self) -> &NoteRepeatEngineConfig {
        &self.config
    }

    pub fn active_rate(&self) -> RepeatRate {
        self.config.active_rate
    }

    pub fn pending_rate_switch(&self) -> Option<PendingRateSwitch> {
        self.pending_rate_switch
    }

    pub fn rate_history(&self) -> &[RateSwitchRecord] {
        &self.rate_history
    }

    pub fn pad_state(&self, key: PadKey) -> Option<&NoteRepeatPadState> {
        self.pads.get(&key)
    }

    pub fn active_pad_keys(&self) -> BTreeSet<PadKey> {
        self.pads
            .iter()
            .filter(|(_, state)| state.active)
            .map(|(key, _)| *key)
            .collect()
    }

    pub fn set_bpm_milli(&mut self, bpm_milli: u64) -> Result<(), NoteRepeatSpecError> {
        validate_bpm_milli(bpm_milli)?;
        self.config.bpm_milli = bpm_milli;
        Ok(())
    }

    pub fn set_swing_permille(&mut self, swing_permille: u16) -> Result<(), NoteRepeatSpecError> {
        validate_swing_permille(swing_permille)?;
        self.config.swing_spec.swing_permille = swing_permille;
        Ok(())
    }

    pub fn set_swing_strength_permille(
        &mut self,
        strength_permille: u16,
    ) -> Result<(), NoteRepeatSpecError> {
        validate_weight("摇摆强度", strength_permille)?;
        self.config.swing_spec.strength_permille = strength_permille;
        Ok(())
    }

    pub fn set_gate_permille(&mut self, gate_permille: u16) -> Result<(), NoteRepeatSpecError> {
        validate_gate_permille(gate_permille)?;
        self.config.gate_spec.gate_permille = gate_permille;
        Ok(())
    }

    pub fn set_pressure_spec(
        &mut self,
        pressure_spec: PressureMappingSpec,
    ) -> Result<(), NoteRepeatSpecError> {
        pressure_spec.validate()?;
        self.config.pressure_spec = pressure_spec;
        Ok(())
    }

    pub fn set_humanize_spec(
        &mut self,
        humanize_spec: HumanizeSpec,
    ) -> Result<(), NoteRepeatSpecError> {
        humanize_spec.validate()?;
        self.config.humanize_spec = humanize_spec;
        Ok(())
    }

    pub fn set_trigger_mode(
        &mut self,
        trigger_mode: RepeatTriggerMode,
    ) -> Result<(), NoteRepeatSpecError> {
        trigger_mode.validate()?;
        self.config.trigger_mode = trigger_mode;
        if matches!(trigger_mode, RepeatTriggerMode::Momentary) {
            for state in self.pads.values_mut() {
                state.latched = false;
                if !state.pressed {
                    state.active = false;
                }
            }
        }
        Ok(())
    }

    pub fn set_choke_group(
        &mut self,
        key: PadKey,
        group_id: u8,
    ) -> Result<(), NoteRepeatSpecError> {
        let _ = PadKey::new(key.channel, key.note)?;
        self.choke_groups.insert(key, group_id);
        Ok(())
    }

    pub fn clear_choke_group(&mut self, key: PadKey) {
        self.choke_groups.remove(&key);
    }

    pub fn set_channel_pressure(
        &mut self,
        channel: u8,
        value: u8,
    ) -> Result<(), NoteRepeatSpecError> {
        self.pressure_tracker.set_channel_pressure(channel, value)
    }

    pub fn set_poly_pressure(&mut self, key: PadKey, value: u8) -> Result<(), NoteRepeatSpecError> {
        self.pressure_tracker.set_poly_pressure(key, value)
    }

    pub fn pad_on(
        &mut self,
        key: PadKey,
        velocity: u8,
        tick: u64,
    ) -> Result<Vec<RepeatNoteEvent>, NoteRepeatSpecError> {
        let _ = PadKey::new(key.channel, key.note)?;
        if velocity > MAX_MIDI_VELOCITY {
            return Err(NoteRepeatSpecError::InvalidMidiVelocity { velocity });
        }
        let converter = self.converter();

        if let Some(existing) = self.pads.get_mut(&key)
            && matches!(self.config.trigger_mode, RepeatTriggerMode::ToggleHold)
            && existing.latched
            && !existing.pressed
        {
            existing.latched = false;
            existing.active = false;
            let mut events = Vec::new();
            if let Some(note_off_tick) = existing.active_note_off_tick.take() {
                let sample_frame = converter.ticks_to_samples(tick.min(note_off_tick))?;
                events.push(RepeatNoteEvent {
                    tick,
                    sample_frame,
                    key,
                    kind: RepeatNoteEventKind::NoteOff,
                    velocity: 0,
                    step_index: 0,
                    rate: self.config.active_rate,
                    swing_offset_ticks: 0,
                    pressure_raw: existing.last_pressure_raw,
                    pressure_permille: existing.smoothed_pressure_permille,
                    gate_duration_ticks: 0,
                });
                self.total_events_emitted = self.total_events_emitted.saturating_add(1);
            }
            return Ok(events);
        }

        if !self.pads.contains_key(&key) && self.pads.len() >= MAX_TRACKED_PADS {
            return Err(NoteRepeatSpecError::PadCapacityExceeded {
                limit: MAX_TRACKED_PADS,
            });
        }

        let mut choke_events = Vec::new();
        if let Some(&group_id) = self.choke_groups.get(&key) {
            let victims: Vec<PadKey> = self
                .choke_groups
                .iter()
                .filter(|(other_key, other_group)| **other_key != key && **other_group == group_id)
                .map(|(other_key, _)| *other_key)
                .collect();
            for victim in victims {
                if let Some(vstate) = self.pads.get_mut(&victim)
                    && (vstate.active || vstate.active_note_off_tick.is_some())
                {
                    vstate.active = false;
                    vstate.latched = false;
                    vstate.pressed = false;
                    if vstate.active_note_off_tick.take().is_some() {
                        let sample_frame = converter.ticks_to_samples(tick)?;
                        choke_events.push(RepeatNoteEvent {
                            tick,
                            sample_frame,
                            key: victim,
                            kind: RepeatNoteEventKind::NoteOffChoked,
                            velocity: 0,
                            step_index: 0,
                            rate: self.config.active_rate,
                            swing_offset_ticks: 0,
                            pressure_raw: vstate.last_pressure_raw,
                            pressure_permille: vstate.smoothed_pressure_permille,
                            gate_duration_ticks: 0,
                        });
                        self.total_events_emitted = self.total_events_emitted.saturating_add(1);
                        self.total_choked_notes = self.total_choked_notes.saturating_add(1);
                    }
                }
            }
        }

        let latched = matches!(
            self.config.trigger_mode,
            RepeatTriggerMode::Latch | RepeatTriggerMode::ToggleHold
        );
        self.pads.insert(
            key,
            NoteRepeatPadState {
                key,
                initial_velocity: velocity,
                pressed: true,
                latched,
                active: true,
                trigger_tick: tick,
                last_fired_step: None,
                last_fired_tick: None,
                active_note_off_tick: None,
                repeat_count: 0,
                last_velocity: velocity,
                last_pressure_raw: 0,
                smoothed_pressure_permille: 0,
            },
        );
        Ok(choke_events)
    }

    pub fn pad_off(
        &mut self,
        key: PadKey,
        tick: u64,
    ) -> Result<Option<RepeatNoteEvent>, NoteRepeatSpecError> {
        let converter = self.converter();
        let state = self
            .pads
            .get_mut(&key)
            .ok_or(NoteRepeatSpecError::PadNotFound {
                note: key.note,
                channel: key.channel,
            })?;
        state.pressed = false;
        if self.config.trigger_mode.keeps_playing_after_release() {
            return Ok(None);
        }
        state.active = false;
        state.latched = false;
        if state.active_note_off_tick.take().is_some() {
            let sample_frame = converter.ticks_to_samples(tick)?;
            self.total_events_emitted = self.total_events_emitted.saturating_add(1);
            return Ok(Some(RepeatNoteEvent {
                tick,
                sample_frame,
                key,
                kind: RepeatNoteEventKind::NoteOff,
                velocity: 0,
                step_index: 0,
                rate: self.config.active_rate,
                swing_offset_ticks: 0,
                pressure_raw: state.last_pressure_raw,
                pressure_permille: state.smoothed_pressure_permille,
                gate_duration_ticks: 0,
            }));
        }
        Ok(None)
    }

    pub fn release_all_latched(
        &mut self,
        tick: u64,
    ) -> Result<Vec<RepeatNoteEvent>, NoteRepeatSpecError> {
        let converter = self.converter();
        let mut events = Vec::new();
        for (key, state) in &mut self.pads {
            if state.latched || state.active {
                state.latched = false;
                state.pressed = false;
                state.active = false;
                if state.active_note_off_tick.take().is_some() {
                    let sample_frame = converter.ticks_to_samples(tick)?;
                    events.push(RepeatNoteEvent {
                        tick,
                        sample_frame,
                        key: *key,
                        kind: RepeatNoteEventKind::NoteOff,
                        velocity: 0,
                        step_index: 0,
                        rate: self.config.active_rate,
                        swing_offset_ticks: 0,
                        pressure_raw: state.last_pressure_raw,
                        pressure_permille: state.smoothed_pressure_permille,
                        gate_duration_ticks: 0,
                    });
                    self.total_events_emitted = self.total_events_emitted.saturating_add(1);
                }
            }
        }
        Ok(events)
    }

    pub fn request_rate_switch(
        &mut self,
        target_rate: RepeatRate,
        timing_mode: RateSwitchTimingMode,
        current_tick: u64,
    ) -> Result<PendingRateSwitch, NoteRepeatSpecError> {
        let effective_tick = match timing_mode {
            RateSwitchTimingMode::Immediate => current_tick,
            RateSwitchTimingMode::NextStepBoundary => {
                let idx = self
                    .config
                    .swing_spec
                    .find_step_index_at_or_after(current_tick)?;
                self.config.swing_spec.resolve_step_tick(idx)?
            }
            RateSwitchTimingMode::NextBeatBoundary => {
                let beat_ticks = self.config.time_sig.ticks_per_beat(self.config.ppq)?;
                let rem = current_tick % beat_ticks;
                if rem == 0 {
                    current_tick
                } else {
                    current_tick
                        .checked_add(beat_ticks - rem)
                        .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?
                }
            }
            RateSwitchTimingMode::NextBarBoundary => {
                let bar_ticks = self.config.time_sig.ticks_per_bar(self.config.ppq)?;
                let rem = current_tick % bar_ticks;
                if rem == 0 {
                    current_tick
                } else {
                    current_tick
                        .checked_add(bar_ticks - rem)
                        .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?
                }
            }
        };

        let pending = PendingRateSwitch {
            request_tick: current_tick,
            effective_tick,
            target_rate,
            timing_mode,
        };
        if timing_mode == RateSwitchTimingMode::Immediate {
            let _ = self.apply_pending_rate_switch(pending, current_tick)?;
        } else {
            self.pending_rate_switch = Some(pending);
        }
        Ok(pending)
    }

    pub fn step_rate_faster(
        &mut self,
        timing_mode: RateSwitchTimingMode,
        current_tick: u64,
    ) -> Result<PendingRateSwitch, NoteRepeatSpecError> {
        let next = self.config.active_rate.next_faster();
        self.request_rate_switch(next, timing_mode, current_tick)
    }

    pub fn step_rate_slower(
        &mut self,
        timing_mode: RateSwitchTimingMode,
        current_tick: u64,
    ) -> Result<PendingRateSwitch, NoteRepeatSpecError> {
        let next = self.config.active_rate.next_slower();
        self.request_rate_switch(next, timing_mode, current_tick)
    }

    pub fn process_tick_window(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<NoteRepeatBlockResult, NoteRepeatSpecError> {
        if start_tick > end_tick {
            return Err(NoteRepeatSpecError::InvalidTickWindow {
                start_tick,
                end_tick,
            });
        }
        let converter = self.converter();
        let mut events = Vec::new();
        let mut rate_switches_applied = 0_u32;
        let choked_count = 0_u32;
        let mut retrigger_cuts = 0_u32;

        if let Some(pending) = self.pending_rate_switch
            && pending.effective_tick >= start_tick
            && pending.effective_tick < end_tick
        {
            if pending.effective_tick > start_tick {
                let before = self.emit_window_events(
                    start_tick,
                    pending.effective_tick,
                    converter,
                    &mut events,
                    &mut retrigger_cuts,
                )?;
                let _ = before;
            }
            let record = self.apply_pending_rate_switch(pending, pending.effective_tick)?;
            rate_switches_applied = rate_switches_applied.saturating_add(1);
            if events.len() >= MAX_REPEAT_EVENTS_PER_BLOCK {
                return Err(NoteRepeatSpecError::EventBufferOverflow {
                    limit: MAX_REPEAT_EVENTS_PER_BLOCK,
                });
            }
            let sample_frame = converter.ticks_to_samples(record.effective_tick)?;
            events.push(RepeatNoteEvent {
                tick: record.effective_tick,
                sample_frame,
                key: PadKey {
                    channel: 0,
                    note: 0,
                },
                kind: RepeatNoteEventKind::RateSwitched,
                velocity: 0,
                step_index: 0,
                rate: record.new_rate,
                swing_offset_ticks: 0,
                pressure_raw: 0,
                pressure_permille: record.preserved_phase_permille,
                gate_duration_ticks: 0,
            });
            self.total_events_emitted = self.total_events_emitted.saturating_add(1);
            self.emit_window_events(
                pending.effective_tick,
                end_tick,
                converter,
                &mut events,
                &mut retrigger_cuts,
            )?;
        } else {
            self.emit_window_events(
                start_tick,
                end_tick,
                converter,
                &mut events,
                &mut retrigger_cuts,
            )?;
        }

        events.sort_by_key(|ev| {
            let kind_rank = match ev.kind {
                RepeatNoteEventKind::RateSwitched => 0_u8,
                RepeatNoteEventKind::NoteOffChoked => 1_u8,
                RepeatNoteEventKind::NoteOffRetriggerCut => 2_u8,
                RepeatNoteEventKind::NoteOff => 3_u8,
                RepeatNoteEventKind::NoteOn => 4_u8,
            };
            (ev.tick, kind_rank, ev.key.channel, ev.key.note)
        });

        self.last_processed_tick = end_tick;
        Ok(NoteRepeatBlockResult {
            start_tick,
            end_tick,
            active_rate_at_end: self.config.active_rate,
            events,
            rate_switches_applied,
            choked_count,
            retrigger_cuts,
        })
    }

    pub fn capture_snapshot(&self) -> NoteRepeatSnapshot {
        NoteRepeatSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            config: self.config.clone(),
            pending_rate_switch: self.pending_rate_switch,
            pads: self.pads.clone(),
            choke_groups: self.choke_groups.clone(),
            pressure_tracker: self.pressure_tracker.clone(),
            last_processed_tick: self.last_processed_tick,
            total_events_emitted: self.total_events_emitted,
            total_rate_switches: self.total_rate_switches,
            total_choked_notes: self.total_choked_notes,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: NoteRepeatSnapshot,
    ) -> Result<(), NoteRepeatSpecError> {
        if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(NoteRepeatSpecError::InvalidSnapshotVersion {
                actual: snapshot.schema_version,
                expected: SNAPSHOT_SCHEMA_VERSION,
            });
        }
        snapshot.config.validate()?;
        if snapshot.pads.len() > MAX_TRACKED_PADS {
            return Err(NoteRepeatSpecError::PadCapacityExceeded {
                limit: MAX_TRACKED_PADS,
            });
        }
        self.config = snapshot.config;
        self.pending_rate_switch = snapshot.pending_rate_switch;
        self.pads = snapshot.pads;
        self.choke_groups = snapshot.choke_groups;
        self.pressure_tracker = snapshot.pressure_tracker;
        self.last_processed_tick = snapshot.last_processed_tick;
        self.total_events_emitted = snapshot.total_events_emitted;
        self.total_rate_switches = snapshot.total_rate_switches;
        self.total_choked_notes = snapshot.total_choked_notes;
        Ok(())
    }

    pub fn diagnostics(&self) -> NoteRepeatDiagnostics {
        let active_pad_count = self.pads.values().filter(|s| s.active).count();
        let latched_pad_count = self.pads.values().filter(|s| s.latched).count();
        let pressed_pad_count = self.pads.values().filter(|s| s.pressed).count();
        NoteRepeatDiagnostics {
            active_rate: self.config.active_rate,
            pending_target_rate: self.pending_rate_switch.map(|p| p.target_rate),
            swing_permille: self.config.swing_spec.swing_permille,
            gate_permille: self.config.gate_spec.gate_permille,
            trigger_mode: self.config.trigger_mode,
            active_pad_count,
            latched_pad_count,
            pressed_pad_count,
            choke_group_count: self.choke_groups.len(),
            total_events_emitted: self.total_events_emitted,
            total_rate_switches: self.total_rate_switches,
            total_choked_notes: self.total_choked_notes,
            rate_usage_counts: self.rate_usage_counts.clone(),
            last_processed_tick: self.last_processed_tick,
        }
    }

    pub fn reset_runtime_state(&mut self) {
        self.pending_rate_switch = None;
        self.pads.clear();
        self.pressure_tracker.reset();
        self.last_processed_tick = 0;
    }

    fn converter(&self) -> TickSampleConverter {
        TickSampleConverter {
            ppq: self.config.ppq,
            bpm_milli: self.config.bpm_milli,
            sample_rate_hz: self.config.sample_rate_hz,
        }
    }

    fn apply_pending_rate_switch(
        &mut self,
        pending: PendingRateSwitch,
        at_tick: u64,
    ) -> Result<RateSwitchRecord, NoteRepeatSpecError> {
        let prev_rate = self.config.active_rate;
        let prev_step_ticks = prev_rate.step_ticks(self.config.ppq)?;
        let phase_permille = ((at_tick % prev_step_ticks) * 1_000 / prev_step_ticks) as u16;
        self.config.active_rate = pending.target_rate;
        self.config.swing_spec.rate = pending.target_rate;
        self.pending_rate_switch = None;
        for state in self.pads.values_mut() {
            state.last_fired_step = None;
        }
        let record = RateSwitchRecord {
            request_tick: pending.request_tick,
            effective_tick: at_tick,
            previous_rate: prev_rate,
            new_rate: pending.target_rate,
            timing_mode: pending.timing_mode,
            preserved_phase_permille: phase_permille,
        };
        if self.rate_history.len() >= MAX_HISTORY_ENTRIES {
            self.rate_history.remove(0);
        }
        self.rate_history.push(record);
        self.total_rate_switches = self.total_rate_switches.saturating_add(1);
        Ok(record)
    }

    fn emit_window_events(
        &mut self,
        window_start: u64,
        window_end: u64,
        converter: TickSampleConverter,
        events: &mut Vec<RepeatNoteEvent>,
        retrigger_cuts: &mut u32,
    ) -> Result<(), NoteRepeatSpecError> {
        if window_start >= window_end {
            return Ok(());
        }

        for state in self.pads.values_mut() {
            if let Some(off_tick) = state.active_note_off_tick
                && off_tick >= window_start
                && off_tick < window_end
            {
                if events.len() >= MAX_REPEAT_EVENTS_PER_BLOCK {
                    return Err(NoteRepeatSpecError::EventBufferOverflow {
                        limit: MAX_REPEAT_EVENTS_PER_BLOCK,
                    });
                }
                let sample_frame = converter.ticks_to_samples(off_tick)?;
                events.push(RepeatNoteEvent {
                    tick: off_tick,
                    sample_frame,
                    key: state.key,
                    kind: RepeatNoteEventKind::NoteOff,
                    velocity: 0,
                    step_index: state.last_fired_step.unwrap_or(0),
                    rate: self.config.active_rate,
                    swing_offset_ticks: 0,
                    pressure_raw: state.last_pressure_raw,
                    pressure_permille: state.smoothed_pressure_permille,
                    gate_duration_ticks: 0,
                });
                state.active_note_off_tick = None;
                self.total_events_emitted = self.total_events_emitted.saturating_add(1);
            }
        }

        let step_ticks = self.config.active_rate.step_ticks(self.config.ppq)?;
        let mut step_index = self
            .config
            .swing_spec
            .find_step_index_at_or_after(window_start)?;

        let active_keys: Vec<PadKey> = self
            .pads
            .iter()
            .filter(|(_, state)| state.active)
            .map(|(k, _)| *k)
            .collect();

        loop {
            let nominal_tick = self.config.swing_spec.resolve_step_tick(step_index)?;
            if nominal_tick >= window_end {
                break;
            }
            if nominal_tick >= window_start {
                let swing_offset = self.config.swing_spec.swing_offset_ticks(step_index)?;
                let accent_delta = self.config.swing_spec.step_accent_delta(step_index);

                for &key in &active_keys {
                    let Some(state) = self.pads.get_mut(&key) else {
                        continue;
                    };
                    if !state.active || nominal_tick < state.trigger_tick {
                        continue;
                    }
                    if state.last_fired_step == Some(step_index) {
                        continue;
                    }
                    if let RepeatTriggerMode::TimedBurst { max_repeats } = self.config.trigger_mode
                        && state.repeat_count >= u64::from(max_repeats)
                    {
                        state.active = false;
                        state.latched = false;
                        continue;
                    }

                    let (timing_jitter, vel_jitter, gate_jitter) =
                        self.config.humanize_spec.sample_offsets(key, step_index);
                    let fire_tick = apply_signed_offset(nominal_tick, timing_jitter)
                        .clamp(window_start, window_end.saturating_sub(1));

                    if let Some(prev_off) = state.active_note_off_tick.take()
                        && self.config.gate_spec.retrigger_cut_previous
                        && prev_off > fire_tick
                    {
                        if events.len() >= MAX_REPEAT_EVENTS_PER_BLOCK {
                            return Err(NoteRepeatSpecError::EventBufferOverflow {
                                limit: MAX_REPEAT_EVENTS_PER_BLOCK,
                            });
                        }
                        let cut_sample = converter.ticks_to_samples(fire_tick)?;
                        events.push(RepeatNoteEvent {
                            tick: fire_tick,
                            sample_frame: cut_sample,
                            key,
                            kind: RepeatNoteEventKind::NoteOffRetriggerCut,
                            velocity: 0,
                            step_index,
                            rate: self.config.active_rate,
                            swing_offset_ticks: swing_offset,
                            pressure_raw: state.last_pressure_raw,
                            pressure_permille: state.smoothed_pressure_permille,
                            gate_duration_ticks: 0,
                        });
                        *retrigger_cuts = retrigger_cuts.saturating_add(1);
                        self.total_events_emitted = self.total_events_emitted.saturating_add(1);
                    }

                    let (raw_pressure, smoothed_pressure) = self
                        .pressure_tracker
                        .step_smoothed_permille(key, &self.config.pressure_spec);
                    let decay_factor = self
                        .config
                        .gate_spec
                        .decay_factor_permille(state.repeat_count);
                    let base_vel = self.config.pressure_spec.map_to_velocity(
                        state.initial_velocity,
                        smoothed_pressure,
                        accent_delta,
                        decay_factor,
                    );
                    let lower_vel = if self.config.pressure_spec.allow_zero_velocity {
                        0
                    } else {
                        1
                    };
                    let velocity = (i32::from(base_vel) + i32::from(vel_jitter))
                        .clamp(lower_vel, i32::from(MAX_MIDI_VELOCITY))
                        as u8;

                    let duration = self
                        .config
                        .gate_spec
                        .compute_duration_ticks(step_ticks, gate_jitter)?;
                    let off_tick = fire_tick
                        .checked_add(duration)
                        .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;

                    if events.len() >= MAX_REPEAT_EVENTS_PER_BLOCK {
                        return Err(NoteRepeatSpecError::EventBufferOverflow {
                            limit: MAX_REPEAT_EVENTS_PER_BLOCK,
                        });
                    }
                    let sample_frame = converter.ticks_to_samples(fire_tick)?;
                    events.push(RepeatNoteEvent {
                        tick: fire_tick,
                        sample_frame,
                        key,
                        kind: RepeatNoteEventKind::NoteOn,
                        velocity,
                        step_index,
                        rate: self.config.active_rate,
                        swing_offset_ticks: swing_offset,
                        pressure_raw: raw_pressure,
                        pressure_permille: smoothed_pressure,
                        gate_duration_ticks: duration,
                    });

                    let rate_code = self.config.active_rate.short_code().to_string();
                    let counter = self.rate_usage_counts.entry(rate_code).or_insert(0);
                    *counter = counter.saturating_add(1);

                    state.last_fired_step = Some(step_index);
                    state.last_fired_tick = Some(fire_tick);
                    state.repeat_count = state.repeat_count.saturating_add(1);
                    state.last_velocity = velocity;
                    state.last_pressure_raw = raw_pressure;
                    state.smoothed_pressure_permille = smoothed_pressure;
                    state.active_note_off_tick = Some(off_tick);
                    self.total_events_emitted = self.total_events_emitted.saturating_add(1);

                    if off_tick < window_end {
                        if events.len() >= MAX_REPEAT_EVENTS_PER_BLOCK {
                            return Err(NoteRepeatSpecError::EventBufferOverflow {
                                limit: MAX_REPEAT_EVENTS_PER_BLOCK,
                            });
                        }
                        let off_sample = converter.ticks_to_samples(off_tick)?;
                        events.push(RepeatNoteEvent {
                            tick: off_tick,
                            sample_frame: off_sample,
                            key,
                            kind: RepeatNoteEventKind::NoteOff,
                            velocity: 0,
                            step_index,
                            rate: self.config.active_rate,
                            swing_offset_ticks: swing_offset,
                            pressure_raw: raw_pressure,
                            pressure_permille: smoothed_pressure,
                            gate_duration_ticks: 0,
                        });
                        state.active_note_off_tick = None;
                        self.total_events_emitted = self.total_events_emitted.saturating_add(1);
                    }
                }
            }
            step_index = step_index
                .checked_add(1)
                .ok_or(NoteRepeatSpecError::ArithmeticOverflow)?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteRepeatPresetId {
    ClassicBoomBap,
    TrapHiHatRoll,
    HouseSwingShuffle,
    TripletFillExpressive,
    HardSixtyFourthDrill,
    LiveLatchPercussion,
}

impl NoteRepeatPresetId {
    pub fn all() -> [Self; 6] {
        [
            Self::ClassicBoomBap,
            Self::TrapHiHatRoll,
            Self::HouseSwingShuffle,
            Self::TripletFillExpressive,
            Self::HardSixtyFourthDrill,
            Self::LiveLatchPercussion,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::ClassicBoomBap => "classic_boom_bap",
            Self::TrapHiHatRoll => "trap_hihat_roll",
            Self::HouseSwingShuffle => "house_swing_shuffle",
            Self::TripletFillExpressive => "triplet_fill_expressive",
            Self::HardSixtyFourthDrill => "hard_64th_drill",
            Self::LiveLatchPercussion => "live_latch_percussion",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicBoomBap => "经典 Boom Bap 摇摆重复",
            Self::TrapHiHatRoll => "Trap 踩镲滚奏 (1/32)",
            Self::HouseSwingShuffle => "House 律动洗牌 (57%)",
            Self::TripletFillExpressive => "表情三连音过门 (1/16T)",
            Self::HardSixtyFourthDrill => "极速六十四分滚奏 (1/64)",
            Self::LiveLatchPercussion => "现场锁存打击乐 (Latch)",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, NoteRepeatSpecError> {
        match code.trim() {
            "classic_boom_bap" => Ok(Self::ClassicBoomBap),
            "trap_hihat_roll" => Ok(Self::TrapHiHatRoll),
            "house_swing_shuffle" => Ok(Self::HouseSwingShuffle),
            "triplet_fill_expressive" => Ok(Self::TripletFillExpressive),
            "hard_64th_drill" => Ok(Self::HardSixtyFourthDrill),
            "live_latch_percussion" => Ok(Self::LiveLatchPercussion),
            _ => Err(NoteRepeatSpecError::InvalidPresetName {
                name: code.to_string(),
            }),
        }
    }

    pub fn build_config(self) -> Result<NoteRepeatEngineConfig, NoteRepeatSpecError> {
        let config = match self {
            Self::ClassicBoomBap => NoteRepeatEngineConfig {
                active_rate: RepeatRate::Sixteenth,
                swing_spec: MpcSwingGridSpec {
                    rate: RepeatRate::Sixteenth,
                    swing_permille: 600,
                    strength_permille: 1_000,
                    accent_even_delta: 8,
                    accent_odd_delta: -6,
                    ..MpcSwingGridSpec::default()
                },
                pressure_spec: PressureMappingSpec {
                    source_mode: AftertouchSourceMode::HybridMax,
                    curve: PressureCurve::SCurve,
                    min_velocity: 28,
                    max_velocity: 124,
                    ..PressureMappingSpec::default()
                },
                gate_spec: GateModeSpec {
                    gate_permille: 720,
                    ..GateModeSpec::default()
                },
                trigger_mode: RepeatTriggerMode::Momentary,
                ..NoteRepeatEngineConfig::default()
            },
            Self::TrapHiHatRoll => NoteRepeatEngineConfig {
                active_rate: RepeatRate::ThirtySecond,
                swing_spec: MpcSwingGridSpec {
                    rate: RepeatRate::ThirtySecond,
                    swing_permille: 500,
                    ..MpcSwingGridSpec::default()
                },
                pressure_spec: PressureMappingSpec {
                    source_mode: AftertouchSourceMode::PolyphonicOnly,
                    curve: PressureCurve::Exponential {
                        curvature_milli: 1_200,
                    },
                    min_velocity: 36,
                    max_velocity: 127,
                    slew_attack_permille: 1_000,
                    slew_release_permille: 800,
                    ..PressureMappingSpec::default()
                },
                gate_spec: GateModeSpec {
                    gate_permille: 580,
                    ..GateModeSpec::default()
                },
                trigger_mode: RepeatTriggerMode::Momentary,
                ..NoteRepeatEngineConfig::default()
            },
            Self::HouseSwingShuffle => NoteRepeatEngineConfig {
                active_rate: RepeatRate::Sixteenth,
                swing_spec: MpcSwingGridSpec {
                    rate: RepeatRate::Sixteenth,
                    swing_permille: 570,
                    accent_even_delta: 4,
                    accent_odd_delta: -4,
                    ..MpcSwingGridSpec::default()
                },
                pressure_spec: PressureMappingSpec {
                    source_mode: AftertouchSourceMode::ChannelOnly,
                    curve: PressureCurve::Linear,
                    ..PressureMappingSpec::default()
                },
                gate_spec: GateModeSpec {
                    gate_permille: 650,
                    ..GateModeSpec::default()
                },
                trigger_mode: RepeatTriggerMode::Momentary,
                ..NoteRepeatEngineConfig::default()
            },
            Self::TripletFillExpressive => NoteRepeatEngineConfig {
                active_rate: RepeatRate::SixteenthTriplet,
                swing_spec: MpcSwingGridSpec {
                    rate: RepeatRate::SixteenthTriplet,
                    swing_permille: 500,
                    triplet_exempt: true,
                    ..MpcSwingGridSpec::default()
                },
                pressure_spec: PressureMappingSpec {
                    source_mode: AftertouchSourceMode::HybridBlend {
                        poly_weight_permille: 700,
                    },
                    curve: PressureCurve::Logarithmic,
                    peak_hold_steps: 2,
                    ..PressureMappingSpec::default()
                },
                gate_spec: GateModeSpec {
                    gate_permille: 600,
                    ..GateModeSpec::default()
                },
                trigger_mode: RepeatTriggerMode::Momentary,
                ..NoteRepeatEngineConfig::default()
            },
            Self::HardSixtyFourthDrill => NoteRepeatEngineConfig {
                active_rate: RepeatRate::SixtyFourth,
                swing_spec: MpcSwingGridSpec {
                    rate: RepeatRate::SixtyFourth,
                    swing_permille: 500,
                    ..MpcSwingGridSpec::default()
                },
                pressure_spec: PressureMappingSpec {
                    source_mode: AftertouchSourceMode::PolyphonicOnly,
                    curve: PressureCurve::HardStep { threshold: 64 },
                    min_velocity: 45,
                    max_velocity: 127,
                    ..PressureMappingSpec::default()
                },
                gate_spec: GateModeSpec {
                    gate_permille: 450,
                    min_duration_ticks: 4,
                    ..GateModeSpec::default()
                },
                trigger_mode: RepeatTriggerMode::TimedBurst { max_repeats: 16 },
                ..NoteRepeatEngineConfig::default()
            },
            Self::LiveLatchPercussion => NoteRepeatEngineConfig {
                active_rate: RepeatRate::Eighth,
                swing_spec: MpcSwingGridSpec {
                    rate: RepeatRate::Eighth,
                    swing_permille: 550,
                    ..MpcSwingGridSpec::default()
                },
                pressure_spec: PressureMappingSpec {
                    source_mode: AftertouchSourceMode::HybridMax,
                    curve: PressureCurve::Linear,
                    ..PressureMappingSpec::default()
                },
                gate_spec: GateModeSpec {
                    gate_permille: 800,
                    ..GateModeSpec::default()
                },
                trigger_mode: RepeatTriggerMode::Latch,
                ..NoteRepeatEngineConfig::default()
            },
        };
        config.validate()?;
        Ok(config)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateComparisonEntry {
    pub rate: RepeatRate,
    pub short_code: String,
    pub step_ticks: u64,
    pub duration_micros: u64,
    pub repeats_per_minute_milli: u64,
    pub supports_swing: bool,
}

pub fn build_rate_comparison_table(
    ppq: u64,
    bpm_milli: u64,
    sample_rate_hz: u32,
) -> Result<Vec<RateComparisonEntry>, NoteRepeatSpecError> {
    let converter = TickSampleConverter::new(ppq, bpm_milli, sample_rate_hz)?;
    let mut rows = Vec::with_capacity(12);
    for rate in RepeatRate::all() {
        rows.push(RateComparisonEntry {
            rate,
            short_code: rate.short_code().to_string(),
            step_ticks: rate.step_ticks(ppq)?,
            duration_micros: converter.step_duration_micros(rate)?,
            repeats_per_minute_milli: converter.repeats_per_minute_milli(rate)?,
            supports_swing: rate.supports_mpc_swing(),
        });
    }
    Ok(rows)
}

pub fn audit_block_monotonicity(events: &[RepeatNoteEvent]) -> bool {
    events.windows(2).all(|pair| pair[0].tick <= pair[1].tick)
}

pub fn export_diagnostics_summary_zh(diag: &NoteRepeatDiagnostics) -> String {
    let pending_label = match diag.pending_target_rate {
        Some(rate) => rate.short_code(),
        None => "无",
    };
    let mode_label = match diag.trigger_mode {
        RepeatTriggerMode::Momentary => "瞬时",
        RepeatTriggerMode::Latch => "锁存",
        RepeatTriggerMode::ToggleHold => "切换保持",
        RepeatTriggerMode::TimedBurst { .. } => "定时突发",
    };
    format!(
        "速率: {} | 待切换: {} | 摇摆: {}.{}% | 门限: {}.{}% | 模式: {} | 活跃垫: {} | 锁存垫: {} | 总事件: {} | 速率切换: {} | 止音次数: {}",
        diag.active_rate.short_code(),
        pending_label,
        diag.swing_permille / 10,
        diag.swing_permille % 10,
        diag.gate_permille / 10,
        diag.gate_permille % 10,
        mode_label,
        diag.active_pad_count,
        diag.latched_pad_count,
        diag.total_events_emitted,
        diag.total_rate_switches,
        diag.total_choked_notes
    )
}

fn validate_ppq(ppq: u64) -> Result<(), NoteRepeatSpecError> {
    if !(24..=9_600).contains(&ppq) {
        return Err(NoteRepeatSpecError::InvalidPpq { actual: ppq });
    }
    Ok(())
}

fn validate_bpm_milli(bpm_milli: u64) -> Result<(), NoteRepeatSpecError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(NoteRepeatSpecError::InvalidBpmMilli {
            actual: bpm_milli,
            min: MIN_BPM_MILLI,
            max: MAX_BPM_MILLI,
        });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), NoteRepeatSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(NoteRepeatSpecError::InvalidSampleRate {
            actual: sample_rate_hz,
            min: MIN_SAMPLE_RATE_HZ,
            max: MAX_SAMPLE_RATE_HZ,
        });
    }
    Ok(())
}

fn validate_swing_permille(swing_permille: u16) -> Result<(), NoteRepeatSpecError> {
    if !(MIN_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&swing_permille) {
        return Err(NoteRepeatSpecError::InvalidSwingPercent {
            actual_permille: swing_permille,
            min: MIN_SWING_PERMILLE,
            max: MAX_SWING_PERMILLE,
        });
    }
    Ok(())
}

fn validate_gate_permille(gate_permille: u16) -> Result<(), NoteRepeatSpecError> {
    if !(MIN_GATE_PERMILLE..=MAX_GATE_PERMILLE).contains(&gate_permille) {
        return Err(NoteRepeatSpecError::InvalidGateRatio {
            actual_permille: gate_permille,
            min: MIN_GATE_PERMILLE,
            max: MAX_GATE_PERMILLE,
        });
    }
    Ok(())
}

fn validate_weight(field: &str, actual: u16) -> Result<(), NoteRepeatSpecError> {
    if actual > 1_000 {
        return Err(NoteRepeatSpecError::InvalidWeightPermille {
            field: field.to_string(),
            actual,
        });
    }
    Ok(())
}

fn apply_signed_offset(base: u64, offset: i64) -> u64 {
    if offset >= 0 {
        base.saturating_add(offset as u64)
    } else {
        base.saturating_sub(offset.unsigned_abs())
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests;
