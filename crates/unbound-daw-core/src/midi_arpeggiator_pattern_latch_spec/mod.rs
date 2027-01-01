use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ: u64 = 960;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MIN_FREE_INTERVAL_MS: u32 = 10;
const MAX_FREE_INTERVAL_MS: u32 = 10_000;
const MIN_OCTAVE_OFFSET: i8 = -4;
const MAX_OCTAVE_OFFSET: i8 = 4;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 5;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_GATE_BPS: u16 = 100;
const MAX_GATE_BPS: u16 = 20_000;
const BASE_BPS: u16 = 10_000;
const MIN_GATE_TICKS: u64 = 1;
const MIN_GATE_US: u64 = 1_000;
const MAX_STEP_TICKS: u64 = 30_720;
const MAX_GATE_TICKS: u64 = 61_440;
const MAX_HELD_NOTES: usize = 32;
const MAX_ACCENT_STEPS: usize = 32;
const MIN_SWING_BPS: i16 = -2_500;
const MAX_SWING_BPS: i16 = 2_500;
const MIN_ACCENT_GATE_SCALE_BPS: u16 = 1_000;
const MAX_ACCENT_GATE_SCALE_BPS: u16 = 20_000;
const MAX_SEQUENCE_STEPS: usize = 256;
const MIN_TIME_SIG_NUMERATOR: u8 = 1;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MICROSECONDS_PER_MINUTE: u128 = 60_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpSpecLimits;

impl ArpSpecLimits {
    pub fn ppq() -> u64 {
        PPQ
    }

    pub fn min_bpm_milli() -> u32 {
        MIN_BPM_MILLI
    }

    pub fn max_bpm_milli() -> u32 {
        MAX_BPM_MILLI
    }

    pub fn max_held_notes() -> usize {
        MAX_HELD_NOTES
    }

    pub fn max_accent_steps() -> usize {
        MAX_ACCENT_STEPS
    }

    pub fn max_sequence_steps() -> usize {
        MAX_SEQUENCE_STEPS
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpSpecError {
    MidiNoteOutOfRange {
        note: u8,
        max: u8,
    },
    VelocityOutOfRange {
        velocity: u8,
        max: u8,
    },
    FixedVelocityZero,
    NoteRangeInverted {
        min_note: u8,
        max_note: u8,
    },
    OctaveOffsetOutOfRange {
        offset: i8,
        min: i8,
        max: i8,
    },
    OctaveSpanOutOfRange {
        span: u8,
        min: u8,
        max: u8,
    },
    GateRatioOutOfRange {
        gate_bps: u16,
        min: u16,
        max: u16,
    },
    BpmMilliOutOfRange {
        bpm_milli: u32,
        min: u32,
        max: u32,
    },
    FreeIntervalOutOfRange {
        interval_ms: u32,
        min: u32,
        max: u32,
    },
    SwingOutOfRange {
        swing_bps: i16,
        min: i16,
        max: i16,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    AccentTemplateEmpty,
    AccentTemplateTooLong {
        len: usize,
        max: usize,
    },
    AccentDeltaOutOfRange {
        step_index: usize,
        delta: i16,
    },
    AccentGateScaleOutOfRange {
        step_index: usize,
        scale_bps: u16,
        min: u16,
        max: u16,
    },
    HeldNotesCapacityExceeded {
        current: usize,
        max: usize,
    },
    SequenceStepsOutOfRange {
        steps: usize,
        max: usize,
    },
    StepDurationInvalid {
        ticks: u64,
        max: u64,
    },
    EmptyPatternPool,
}

impl fmt::Display for ArpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MidiNoteOutOfRange { note, max } => {
                write!(f, "音高编号超出合法范围：当前为 {note}，上限为 {max}")
            }
            Self::VelocityOutOfRange { velocity, max } => {
                write!(f, "力度数值超出合法范围：当前为 {velocity}，上限为 {max}")
            }
            Self::FixedVelocityZero => write!(f, "固定力度模式不允许设置为零，合法范围为 1 至 127"),
            Self::NoteRangeInverted { min_note, max_note } => {
                write!(
                    f,
                    "音域边界无效：下限音高 {min_note} 高于上限音高 {max_note}"
                )
            }
            Self::OctaveOffsetOutOfRange { offset, min, max } => {
                write!(
                    f,
                    "八度偏移超出合法范围：当前为 {offset}，允许 {min} 至 {max}"
                )
            }
            Self::OctaveSpanOutOfRange { span, min, max } => {
                write!(
                    f,
                    "八度扩展跨度超出合法范围：当前为 {span}，允许 {min} 至 {max}"
                )
            }
            Self::GateRatioOutOfRange { gate_bps, min, max } => {
                write!(
                    f,
                    "门限占比超出合法范围：当前为 {gate_bps} 万分比，允许 {min} 至 {max}"
                )
            }
            Self::BpmMilliOutOfRange {
                bpm_milli,
                min,
                max,
            } => {
                write!(
                    f,
                    "速度千分值超出合法范围：当前为 {bpm_milli}，允许 {min} 至 {max}"
                )
            }
            Self::FreeIntervalOutOfRange {
                interval_ms,
                min,
                max,
            } => {
                write!(
                    f,
                    "自由步进毫秒间隔超出合法范围：当前为 {interval_ms} 毫秒，允许 {min} 至 {max} 毫秒"
                )
            }
            Self::SwingOutOfRange {
                swing_bps,
                min,
                max,
            } => {
                write!(
                    f,
                    "摇摆偏移超出合法范围：当前为 {swing_bps} 万分比，允许 {min} 至 {max}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子须在 1 至 32 之间且分母须为 1、2、4、8、16 或 32"
                )
            }
            Self::AccentTemplateEmpty => write!(f, "重音模板不能为空，至少需要 1 步"),
            Self::AccentTemplateTooLong { len, max } => {
                write!(f, "重音模板步数超出上限：当前为 {len} 步，上限为 {max} 步")
            }
            Self::AccentDeltaOutOfRange { step_index, delta } => {
                write!(
                    f,
                    "重音模板第 {step_index} 步力度偏移超出范围：当前为 {delta}，允许 -127 至 127"
                )
            }
            Self::AccentGateScaleOutOfRange {
                step_index,
                scale_bps,
                min,
                max,
            } => {
                write!(
                    f,
                    "重音模板第 {step_index} 步门限缩放超出范围：当前为 {scale_bps} 万分比，允许 {min} 至 {max}"
                )
            }
            Self::HeldNotesCapacityExceeded { current, max } => {
                write!(f, "保持音符数量已达上限：当前为 {current}，上限为 {max}")
            }
            Self::SequenceStepsOutOfRange { steps, max } => {
                write!(f, "规划步数超出合法范围：当前为 {steps}，允许 1 至 {max}")
            }
            Self::StepDurationInvalid { ticks, max } => {
                write!(f, "步进拍长无效：当前为 {ticks} 刻度，允许 1 至 {max}")
            }
            Self::EmptyPatternPool => write!(f, "琶音音符池为空，无法生成有效步进序列"),
        }
    }
}

impl Error for ArpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpPatternMode {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    AsPlayed,
    Converge,
    Diverge,
    Chord,
    DeterministicShuffle,
}

impl ArpPatternMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::UpDownInclusive => "上下往返（含端点）",
            Self::UpDownExclusive => "上下往返（不含端点）",
            Self::AsPlayed => "按演奏顺序",
            Self::Converge => "向内收敛",
            Self::Diverge => "向外发散",
            Self::Chord => "和弦齐奏",
            Self::DeterministicShuffle => "确定性洗牌",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctaveExpansionDirection {
    Up,
    Down,
    UpDown,
    Alternate,
}

impl OctaveExpansionDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "向上扩展",
            Self::Down => "向下扩展",
            Self::UpDown => "先上后下往返",
            Self::Alternate => "正负交替扩展",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctaveFoldPolicy {
    Clamp,
    FoldOctave,
    Drop,
}

impl OctaveFoldPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clamp => "边界钳位",
            Self::FoldOctave => "八度折叠",
            Self::Drop => "越界丢弃",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OctaveExpansionSpec {
    pub octave_offset: i8,
    pub octave_span: u8,
    pub direction: OctaveExpansionDirection,
    pub fold_policy: OctaveFoldPolicy,
    pub min_note: u8,
    pub max_note: u8,
}

impl Default for OctaveExpansionSpec {
    fn default() -> Self {
        Self {
            octave_offset: 0,
            octave_span: 1,
            direction: OctaveExpansionDirection::Up,
            fold_policy: OctaveFoldPolicy::FoldOctave,
            min_note: 0,
            max_note: MAX_MIDI_NOTE,
        }
    }
}

impl OctaveExpansionSpec {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if self.octave_offset < MIN_OCTAVE_OFFSET || self.octave_offset > MAX_OCTAVE_OFFSET {
            return Err(ArpSpecError::OctaveOffsetOutOfRange {
                offset: self.octave_offset,
                min: MIN_OCTAVE_OFFSET,
                max: MAX_OCTAVE_OFFSET,
            });
        }
        if self.octave_span < MIN_OCTAVE_SPAN || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpSpecError::OctaveSpanOutOfRange {
                span: self.octave_span,
                min: MIN_OCTAVE_SPAN,
                max: MAX_OCTAVE_SPAN,
            });
        }
        if self.min_note > MAX_MIDI_NOTE {
            return Err(ArpSpecError::MidiNoteOutOfRange {
                note: self.min_note,
                max: MAX_MIDI_NOTE,
            });
        }
        if self.max_note > MAX_MIDI_NOTE {
            return Err(ArpSpecError::MidiNoteOutOfRange {
                note: self.max_note,
                max: MAX_MIDI_NOTE,
            });
        }
        if self.min_note > self.max_note {
            return Err(ArpSpecError::NoteRangeInverted {
                min_note: self.min_note,
                max_note: self.max_note,
            });
        }
        Ok(())
    }

    pub fn octave_layers(&self) -> Vec<i8> {
        let span = self.octave_span.max(1);
        let mut layers = Vec::new();
        match self.direction {
            OctaveExpansionDirection::Up => {
                for step in 0..span {
                    layers.push(self.octave_offset.saturating_add(step as i8));
                }
            }
            OctaveExpansionDirection::Down => {
                for step in 0..span {
                    layers.push(self.octave_offset.saturating_sub(step as i8));
                }
            }
            OctaveExpansionDirection::UpDown => {
                for step in 0..span {
                    layers.push(self.octave_offset.saturating_add(step as i8));
                }
                if span > 1 {
                    for step in (0..(span - 1)).rev() {
                        layers.push(self.octave_offset.saturating_add(step as i8));
                    }
                }
            }
            OctaveExpansionDirection::Alternate => {
                layers.push(self.octave_offset);
                let mut dist: i8 = 1;
                while layers.len() < usize::from(span) {
                    layers.push(self.octave_offset.saturating_add(dist));
                    if layers.len() < usize::from(span) {
                        layers.push(self.octave_offset.saturating_sub(dist));
                    }
                    dist = dist.saturating_add(1);
                }
            }
        }
        layers
    }

    pub fn apply_octave_shift(&self, base_note: u8, octave_shift: i8) -> Option<u8> {
        let raw = i16::from(base_note) + i16::from(octave_shift) * 12;
        let min_i = i16::from(self.min_note);
        let max_i = i16::from(self.max_note);
        if raw >= min_i && raw <= max_i {
            return u8::try_from(raw).ok();
        }
        match self.fold_policy {
            OctaveFoldPolicy::Clamp => {
                let clamped = raw.clamp(min_i, max_i);
                u8::try_from(clamped).ok()
            }
            OctaveFoldPolicy::FoldOctave => {
                let mut folded = raw;
                while folded > max_i && folded - 12 >= min_i {
                    folded -= 12;
                }
                while folded < min_i && folded + 12 <= max_i {
                    folded += 12;
                }
                let clamped = folded.clamp(min_i, max_i);
                u8::try_from(clamped).ok()
            }
            OctaveFoldPolicy::Drop => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSpec {
    pub gate_bps: u16,
    pub min_gate_ticks: u64,
    pub min_gate_us: u64,
}

impl Default for GateSpec {
    fn default() -> Self {
        Self {
            gate_bps: 8_000,
            min_gate_ticks: MIN_GATE_TICKS,
            min_gate_us: MIN_GATE_US,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputedGateDuration {
    pub gate_ticks: u64,
    pub gate_us: u64,
    pub effective_gate_bps: u32,
    pub is_legato_overlap: bool,
}

impl GateSpec {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if self.gate_bps < MIN_GATE_BPS || self.gate_bps > MAX_GATE_BPS {
            return Err(ArpSpecError::GateRatioOutOfRange {
                gate_bps: self.gate_bps,
                min: MIN_GATE_BPS,
                max: MAX_GATE_BPS,
            });
        }
        if self.min_gate_ticks == 0 || self.min_gate_ticks > MAX_GATE_TICKS {
            return Err(ArpSpecError::StepDurationInvalid {
                ticks: self.min_gate_ticks,
                max: MAX_GATE_TICKS,
            });
        }
        Ok(())
    }

    pub fn compute_duration(
        &self,
        step_ticks: u64,
        step_us: u64,
        accent_gate_scale_bps: u16,
    ) -> Result<ComputedGateDuration, ArpSpecError> {
        self.validate()?;
        if step_ticks == 0 || step_ticks > MAX_STEP_TICKS {
            return Err(ArpSpecError::StepDurationInvalid {
                ticks: step_ticks,
                max: MAX_STEP_TICKS,
            });
        }
        let combined_bps = (u128::from(self.gate_bps) * u128::from(accent_gate_scale_bps)
            + u128::from(BASE_BPS) / 2)
            / u128::from(BASE_BPS);
        let clamped_bps = combined_bps.clamp(u128::from(MIN_GATE_BPS), u128::from(MAX_GATE_BPS));
        let raw_ticks =
            div_rounded_u128(u128::from(step_ticks) * clamped_bps, u128::from(BASE_BPS));
        let gate_ticks = u64::try_from(raw_ticks)
            .unwrap_or(MAX_GATE_TICKS)
            .clamp(self.min_gate_ticks.max(MIN_GATE_TICKS), MAX_GATE_TICKS);
        let raw_us = div_rounded_u128(u128::from(step_us) * clamped_bps, u128::from(BASE_BPS));
        let min_us_floor = self
            .min_gate_us
            .max(MIN_GATE_US)
            .min(step_us.max(MIN_GATE_US));
        let gate_us = u64::try_from(raw_us).unwrap_or(u64::MAX).max(min_us_floor);
        let effective_gate_bps = u32::try_from(clamped_bps).unwrap_or(u32::from(MAX_GATE_BPS));
        Ok(ComputedGateDuration {
            gate_ticks,
            gate_us,
            effective_gate_bps,
            is_legato_overlap: gate_ticks > step_ticks,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDivision {
    Whole,
    HalfDotted,
    Half,
    HalfTriplet,
    QuarterDotted,
    Quarter,
    QuarterTriplet,
    EighthDotted,
    Eighth,
    EighthTriplet,
    SixteenthDotted,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
}

impl SyncDivision {
    pub fn ticks_at_ppq960(self) -> u64 {
        match self {
            Self::Whole => 3_840,
            Self::HalfDotted => 2_880,
            Self::Half => 1_920,
            Self::HalfTriplet => 1_280,
            Self::QuarterDotted => 1_440,
            Self::Quarter => 960,
            Self::QuarterTriplet => 640,
            Self::EighthDotted => 720,
            Self::Eighth => 480,
            Self::EighthTriplet => 320,
            Self::SixteenthDotted => 360,
            Self::Sixteenth => 240,
            Self::SixteenthTriplet => 160,
            Self::ThirtySecond => 120,
            Self::ThirtySecondTriplet => 80,
            Self::SixtyFourth => 60,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::HalfDotted => "附点二分音符",
            Self::Half => "二分音符",
            Self::HalfTriplet => "二分三连音",
            Self::QuarterDotted => "附点四分音符",
            Self::Quarter => "四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthDotted => "附点八分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthDotted => "附点十六分音符",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::ThirtySecondTriplet => "三十二分三连音",
            Self::SixtyFourth => "六十四分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpRateSpec {
    TempoSync {
        division: SyncDivision,
        bpm_milli: u32,
    },
    FreeMs {
        interval_ms: u32,
        reference_bpm_milli: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedStepRate {
    pub step_ticks: u64,
    pub step_us: u64,
    pub is_tempo_synced: bool,
}

impl ArpRateSpec {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        match *self {
            Self::TempoSync { bpm_milli, .. } => validate_bpm_milli(bpm_milli),
            Self::FreeMs {
                interval_ms,
                reference_bpm_milli,
            } => {
                if !(MIN_FREE_INTERVAL_MS..=MAX_FREE_INTERVAL_MS).contains(&interval_ms) {
                    return Err(ArpSpecError::FreeIntervalOutOfRange {
                        interval_ms,
                        min: MIN_FREE_INTERVAL_MS,
                        max: MAX_FREE_INTERVAL_MS,
                    });
                }
                validate_bpm_milli(reference_bpm_milli)
            }
        }
    }

    pub fn resolve(&self) -> Result<ResolvedStepRate, ArpSpecError> {
        self.validate()?;
        match *self {
            Self::TempoSync {
                division,
                bpm_milli,
            } => {
                let step_ticks = division.ticks_at_ppq960();
                let numerator = u128::from(step_ticks) * MICROSECONDS_PER_MINUTE * 1_000;
                let denom = u128::from(PPQ) * u128::from(bpm_milli);
                let step_us = u64::try_from(div_rounded_u128(numerator, denom)).unwrap_or(u64::MAX);
                Ok(ResolvedStepRate {
                    step_ticks,
                    step_us: step_us.max(MIN_GATE_US),
                    is_tempo_synced: true,
                })
            }
            Self::FreeMs {
                interval_ms,
                reference_bpm_milli,
            } => {
                let step_us = u64::from(interval_ms) * 1_000;
                let numerator =
                    u128::from(step_us) * u128::from(PPQ) * u128::from(reference_bpm_milli);
                let denom = MICROSECONDS_PER_MINUTE * 1_000;
                let raw_ticks = div_rounded_u128(numerator, denom);
                let step_ticks = u64::try_from(raw_ticks)
                    .unwrap_or(MAX_STEP_TICKS)
                    .clamp(1, MAX_STEP_TICKS);
                Ok(ResolvedStepRate {
                    step_ticks,
                    step_us,
                    is_tempo_synced: false,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for ArpTimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl ArpTimeSignature {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        let valid_num = (MIN_TIME_SIG_NUMERATOR..=MAX_TIME_SIG_NUMERATOR).contains(&self.numerator);
        if !valid_num || !valid_denom {
            return Err(ArpSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beat_ticks(&self) -> Result<u64, ArpSpecError> {
        self.validate()?;
        Ok((PPQ * 4) / u64::from(self.denominator))
    }

    pub fn bar_ticks(&self) -> Result<u64, ArpSpecError> {
        let beat = self.beat_ticks()?;
        Ok(beat * u64::from(self.numerator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetriggerMode {
    Off,
    Note,
    Beat,
    Bar,
}

impl RetriggerMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭重触发",
            Self::Note => "新音符重触发",
            Self::Beat => "按拍重触发",
            Self::Bar => "按小节重触发",
        }
    }
}

pub fn should_retrigger(
    mode: RetriggerMode,
    previous_tick: Option<u64>,
    current_tick: u64,
    time_sig: ArpTimeSignature,
    has_new_note_trigger: bool,
) -> Result<bool, ArpSpecError> {
    time_sig.validate()?;
    match mode {
        RetriggerMode::Off => Ok(false),
        RetriggerMode::Note => Ok(has_new_note_trigger),
        RetriggerMode::Beat => {
            let beat_ticks = time_sig.beat_ticks()?;
            match previous_tick {
                None => Ok(true),
                Some(prev) => Ok((current_tick / beat_ticks) != (prev / beat_ticks)),
            }
        }
        RetriggerMode::Bar => {
            let bar_ticks = time_sig.bar_ticks()?;
            match previous_tick {
                None => Ok(true),
                Some(prev) => Ok((current_tick / bar_ticks) != (prev / bar_ticks)),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatchMode {
    Off,
    Hold,
    Add,
    SustainPedalOnly,
}

impl LatchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭保持",
            Self::Hold => "和弦锁存保持",
            Self::Add => "累加锁存保持",
            Self::SustainPedalOnly => "仅延音踏板保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldNoteEntry {
    pub note: u8,
    pub velocity: u8,
    pub order_seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatchInputEvent {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8 },
    SustainPedal { pressed: bool },
    SetMode { mode: LatchMode },
    ClearLatch,
    AllNotesOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatchTransition {
    NoChange,
    AddedNote { note: u8 },
    ReplacedLatchWithNote { note: u8 },
    ToggledOffLatchedNote { note: u8 },
    ReleasedNote { note: u8 },
    RetainedByLatch { note: u8 },
    RetainedByPedal { note: u8 },
    PedalPressed,
    PedalReleased { released_count: usize },
    ModeChanged { mode: LatchMode },
    LatchCleared { cleared_count: usize },
    AllCleared { cleared_count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatchStateMachine {
    mode: LatchMode,
    sustain_pedal_down: bool,
    awaiting_chord_replacement: bool,
    next_order_seq: u64,
    physical_notes: BTreeSet<u8>,
    active_notes: BTreeMap<u8, HeldNoteEntry>,
}

impl LatchStateMachine {
    pub fn new(mode: LatchMode) -> Self {
        Self {
            mode,
            sustain_pedal_down: false,
            awaiting_chord_replacement: false,
            next_order_seq: 1,
            physical_notes: BTreeSet::new(),
            active_notes: BTreeMap::new(),
        }
    }

    pub fn mode(&self) -> LatchMode {
        self.mode
    }

    pub fn sustain_pedal_down(&self) -> bool {
        self.sustain_pedal_down
    }

    pub fn physical_note_count(&self) -> usize {
        self.physical_notes.len()
    }

    pub fn active_note_count(&self) -> usize {
        self.active_notes.len()
    }

    pub fn active_notes_by_pitch(&self) -> Vec<HeldNoteEntry> {
        self.active_notes.values().copied().collect()
    }

    pub fn active_notes_as_played(&self) -> Vec<HeldNoteEntry> {
        let mut entries: Vec<HeldNoteEntry> = self.active_notes.values().copied().collect();
        entries.sort_by_key(|entry| (entry.order_seq, entry.note));
        entries
    }

    pub fn handle_event(
        &mut self,
        event: LatchInputEvent,
    ) -> Result<LatchTransition, ArpSpecError> {
        match event {
            LatchInputEvent::NoteOn { note, velocity } => {
                validate_midi_note(note)?;
                validate_midi_velocity(velocity)?;
                if velocity == 0 {
                    return self.handle_note_off(note);
                }
                self.handle_note_on(note, velocity)
            }
            LatchInputEvent::NoteOff { note } => {
                validate_midi_note(note)?;
                self.handle_note_off(note)
            }
            LatchInputEvent::SustainPedal { pressed } => Ok(self.handle_sustain_pedal(pressed)),
            LatchInputEvent::SetMode { mode } => Ok(self.handle_set_mode(mode)),
            LatchInputEvent::ClearLatch => Ok(self.handle_clear_latch()),
            LatchInputEvent::AllNotesOff => Ok(self.handle_all_notes_off()),
        }
    }

    fn allocate_seq(&mut self) -> u64 {
        let seq = self.next_order_seq;
        self.next_order_seq = self.next_order_seq.saturating_add(1);
        seq
    }

    fn handle_note_on(&mut self, note: u8, velocity: u8) -> Result<LatchTransition, ArpSpecError> {
        if self.mode == LatchMode::Add
            && self.physical_notes.is_empty()
            && self.active_notes.contains_key(&note)
        {
            self.active_notes.remove(&note);
            return Ok(LatchTransition::ToggledOffLatchedNote { note });
        }

        let replacing = self.mode == LatchMode::Hold
            && self.awaiting_chord_replacement
            && self.physical_notes.is_empty()
            && !self.sustain_pedal_down;

        if replacing {
            self.active_notes.clear();
            self.awaiting_chord_replacement = false;
        }

        if !self.active_notes.contains_key(&note) && self.active_notes.len() >= MAX_HELD_NOTES {
            return Err(ArpSpecError::HeldNotesCapacityExceeded {
                current: self.active_notes.len(),
                max: MAX_HELD_NOTES,
            });
        }

        let seq = self.allocate_seq();
        self.physical_notes.insert(note);
        self.active_notes.insert(
            note,
            HeldNoteEntry {
                note,
                velocity,
                order_seq: seq,
            },
        );

        if replacing {
            Ok(LatchTransition::ReplacedLatchWithNote { note })
        } else {
            Ok(LatchTransition::AddedNote { note })
        }
    }

    fn handle_note_off(&mut self, note: u8) -> Result<LatchTransition, ArpSpecError> {
        self.physical_notes.remove(&note);
        if !self.active_notes.contains_key(&note) {
            return Ok(LatchTransition::NoChange);
        }
        if self.sustain_pedal_down {
            if self.mode == LatchMode::Hold && self.physical_notes.is_empty() {
                self.awaiting_chord_replacement = true;
            }
            return Ok(LatchTransition::RetainedByPedal { note });
        }
        match self.mode {
            LatchMode::Off | LatchMode::SustainPedalOnly => {
                self.active_notes.remove(&note);
                Ok(LatchTransition::ReleasedNote { note })
            }
            LatchMode::Hold => {
                if self.physical_notes.is_empty() {
                    self.awaiting_chord_replacement = true;
                }
                Ok(LatchTransition::RetainedByLatch { note })
            }
            LatchMode::Add => Ok(LatchTransition::RetainedByLatch { note }),
        }
    }

    fn handle_sustain_pedal(&mut self, pressed: bool) -> LatchTransition {
        if self.sustain_pedal_down == pressed {
            return LatchTransition::NoChange;
        }
        self.sustain_pedal_down = pressed;
        if pressed {
            return LatchTransition::PedalPressed;
        }
        match self.mode {
            LatchMode::Off | LatchMode::SustainPedalOnly => {
                let before = self.active_notes.len();
                self.active_notes
                    .retain(|note, _| self.physical_notes.contains(note));
                let released_count = before.saturating_sub(self.active_notes.len());
                LatchTransition::PedalReleased { released_count }
            }
            LatchMode::Hold => {
                if self.physical_notes.is_empty() && !self.active_notes.is_empty() {
                    self.awaiting_chord_replacement = true;
                }
                LatchTransition::PedalReleased { released_count: 0 }
            }
            LatchMode::Add => LatchTransition::PedalReleased { released_count: 0 },
        }
    }

    fn handle_set_mode(&mut self, mode: LatchMode) -> LatchTransition {
        if self.mode == mode {
            return LatchTransition::NoChange;
        }
        self.mode = mode;
        if matches!(mode, LatchMode::Off | LatchMode::SustainPedalOnly) {
            self.awaiting_chord_replacement = false;
            if !self.sustain_pedal_down {
                self.active_notes
                    .retain(|note, _| self.physical_notes.contains(note));
            }
        } else if mode == LatchMode::Hold
            && self.physical_notes.is_empty()
            && !self.active_notes.is_empty()
        {
            self.awaiting_chord_replacement = true;
        }
        LatchTransition::ModeChanged { mode }
    }

    fn handle_clear_latch(&mut self) -> LatchTransition {
        let before = self.active_notes.len();
        self.active_notes
            .retain(|note, _| self.physical_notes.contains(note));
        self.awaiting_chord_replacement = false;
        let cleared_count = before.saturating_sub(self.active_notes.len());
        LatchTransition::LatchCleared { cleared_count }
    }

    fn handle_all_notes_off(&mut self) -> LatchTransition {
        let cleared_count = self.active_notes.len();
        self.physical_notes.clear();
        self.active_notes.clear();
        self.sustain_pedal_down = false;
        self.awaiting_chord_replacement = false;
        LatchTransition::AllCleared { cleared_count }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityCurveMode {
    AsPlayed,
    Fixed(u8),
    RampUp { start: u8, end: u8 },
    RampDown { start: u8, end: u8 },
    Bell { edge: u8, peak: u8 },
}

impl VelocityCurveMode {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        match *self {
            Self::AsPlayed => Ok(()),
            Self::Fixed(vel) => {
                if vel == 0 {
                    return Err(ArpSpecError::FixedVelocityZero);
                }
                validate_midi_velocity(vel)
            }
            Self::RampUp { start, end } | Self::RampDown { start, end } => {
                validate_nonzero_velocity(start)?;
                validate_nonzero_velocity(end)
            }
            Self::Bell { edge, peak } => {
                validate_nonzero_velocity(edge)?;
                validate_nonzero_velocity(peak)
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AsPlayed => "沿用原力度",
            Self::Fixed(_) => "固定力度",
            Self::RampUp { .. } => "渐强曲线",
            Self::RampDown { .. } => "渐弱曲线",
            Self::Bell { .. } => "钟形起伏曲线",
        }
    }

    pub fn evaluate(&self, source_velocity: u8, step_in_cycle: usize, cycle_len: usize) -> u8 {
        let safe_len = cycle_len.max(1);
        let pos = step_in_cycle % safe_len;
        let denom = safe_len.saturating_sub(1);
        match *self {
            Self::AsPlayed => source_velocity.clamp(1, MAX_MIDI_VELOCITY),
            Self::Fixed(vel) => vel.clamp(1, MAX_MIDI_VELOCITY),
            Self::RampUp { start, end } => {
                let low = start.min(end);
                let high = start.max(end);
                interpolate_u8(low, high, pos, denom)
            }
            Self::RampDown { start, end } => {
                let high = start.max(end);
                let low = start.min(end);
                interpolate_u8(high, low, pos, denom)
            }
            Self::Bell { edge, peak } => {
                if denom == 0 {
                    return peak.clamp(1, MAX_MIDI_VELOCITY);
                }
                let doubled_pos = pos * 2;
                if doubled_pos <= denom {
                    interpolate_u8(edge, peak, doubled_pos, denom)
                } else {
                    interpolate_u8(peak, edge, doubled_pos - denom, denom)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentKind {
    Ghost,
    Normal,
    Accent,
    Rest,
}

impl AccentKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ghost => "幽灵弱音",
            Self::Normal => "常规拍点",
            Self::Accent => "强音重拍",
            Self::Rest => "休止静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentStepSpec {
    pub kind: AccentKind,
    pub velocity_delta: i16,
    pub gate_scale_bps: u16,
}

impl AccentStepSpec {
    pub fn normal() -> Self {
        Self {
            kind: AccentKind::Normal,
            velocity_delta: 0,
            gate_scale_bps: BASE_BPS,
        }
    }

    pub fn accent(velocity_delta: i16, gate_scale_bps: u16) -> Self {
        Self {
            kind: AccentKind::Accent,
            velocity_delta,
            gate_scale_bps,
        }
    }

    pub fn ghost(velocity_delta: i16, gate_scale_bps: u16) -> Self {
        Self {
            kind: AccentKind::Ghost,
            velocity_delta,
            gate_scale_bps,
        }
    }

    pub fn rest() -> Self {
        Self {
            kind: AccentKind::Rest,
            velocity_delta: 0,
            gate_scale_bps: BASE_BPS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentTemplate {
    pub name_zh: String,
    pub steps: Vec<AccentStepSpec>,
}

impl AccentTemplate {
    pub fn straight_even() -> Self {
        Self {
            name_zh: String::from("均等直拍"),
            steps: vec![AccentStepSpec::normal()],
        }
    }

    pub fn four_beat_classic() -> Self {
        Self {
            name_zh: String::from("四拍强弱次强弱"),
            steps: vec![
                AccentStepSpec::accent(24, 11_000),
                AccentStepSpec::ghost(-18, 7_500),
                AccentStepSpec::accent(10, 10_000),
                AccentStepSpec::ghost(-14, 8_000),
            ],
        }
    }

    pub fn syncopated_groove() -> Self {
        Self {
            name_zh: String::from("切分律动重音"),
            steps: vec![
                AccentStepSpec::accent(20, 10_500),
                AccentStepSpec::ghost(-20, 7_000),
                AccentStepSpec::rest(),
                AccentStepSpec::accent(16, 12_000),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if self.steps.is_empty() {
            return Err(ArpSpecError::AccentTemplateEmpty);
        }
        if self.steps.len() > MAX_ACCENT_STEPS {
            return Err(ArpSpecError::AccentTemplateTooLong {
                len: self.steps.len(),
                max: MAX_ACCENT_STEPS,
            });
        }
        for (idx, step) in self.steps.iter().enumerate() {
            if step.velocity_delta < -127 || step.velocity_delta > 127 {
                return Err(ArpSpecError::AccentDeltaOutOfRange {
                    step_index: idx,
                    delta: step.velocity_delta,
                });
            }
            if step.gate_scale_bps < MIN_ACCENT_GATE_SCALE_BPS
                || step.gate_scale_bps > MAX_ACCENT_GATE_SCALE_BPS
            {
                return Err(ArpSpecError::AccentGateScaleOutOfRange {
                    step_index: idx,
                    scale_bps: step.gate_scale_bps,
                    min: MIN_ACCENT_GATE_SCALE_BPS,
                    max: MAX_ACCENT_GATE_SCALE_BPS,
                });
            }
        }
        Ok(())
    }

    pub fn step_at(&self, step_index: usize) -> AccentStepSpec {
        if self.steps.is_empty() {
            return AccentStepSpec::normal();
        }
        self.steps[step_index % self.steps.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedArpNote {
    pub midi_note: u8,
    pub source_note: u8,
    pub source_velocity: u8,
    pub octave_shift: i8,
    pub order_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpPatternPool {
    pub steps: Vec<Vec<ExpandedArpNote>>,
}

pub fn build_pattern_pool(
    held_notes: &[HeldNoteEntry],
    mode: ArpPatternMode,
    octave: OctaveExpansionSpec,
    shuffle_seed: u64,
    cycle_index: u64,
) -> Result<ArpPatternPool, ArpSpecError> {
    octave.validate()?;
    for entry in held_notes {
        validate_midi_note(entry.note)?;
        validate_nonzero_velocity(entry.velocity)?;
    }
    if held_notes.is_empty() {
        return Err(ArpSpecError::EmptyPatternPool);
    }

    let mut base_sorted = held_notes.to_vec();
    if mode == ArpPatternMode::AsPlayed {
        base_sorted.sort_by_key(|entry| (entry.order_seq, entry.note));
    } else {
        base_sorted.sort_by_key(|entry| (entry.note, entry.order_seq));
    }

    let layers = octave.octave_layers();
    let mut expanded: Vec<ExpandedArpNote> = Vec::new();
    for layer_shift in layers {
        for entry in &base_sorted {
            if let Some(mapped_note) = octave.apply_octave_shift(entry.note, layer_shift) {
                expanded.push(ExpandedArpNote {
                    midi_note: mapped_note,
                    source_note: entry.note,
                    source_velocity: entry.velocity,
                    octave_shift: layer_shift,
                    order_seq: entry.order_seq,
                });
            }
        }
    }

    if expanded.is_empty() {
        return Err(ArpSpecError::EmptyPatternPool);
    }

    if mode != ArpPatternMode::AsPlayed {
        expanded.sort_by_key(|item| (item.midi_note, item.octave_shift, item.order_seq));
    }

    let steps = match mode {
        ArpPatternMode::Up | ArpPatternMode::AsPlayed => {
            expanded.into_iter().map(|n| vec![n]).collect()
        }
        ArpPatternMode::Down => {
            expanded.reverse();
            expanded.into_iter().map(|n| vec![n]).collect()
        }
        ArpPatternMode::UpDownInclusive => {
            let mut seq = expanded.clone();
            let mut rev = expanded;
            rev.reverse();
            seq.extend(rev);
            seq.into_iter().map(|n| vec![n]).collect()
        }
        ArpPatternMode::UpDownExclusive => {
            let mut seq = expanded.clone();
            if expanded.len() > 2 {
                for item in expanded[1..(expanded.len() - 1)].iter().rev() {
                    seq.push(*item);
                }
            }
            seq.into_iter().map(|n| vec![n]).collect()
        }
        ArpPatternMode::Converge => {
            let mut seq = Vec::with_capacity(expanded.len());
            let mut left = 0usize;
            let mut right = expanded.len().saturating_sub(1);
            while left <= right {
                seq.push(expanded[left]);
                if left < right {
                    seq.push(expanded[right]);
                }
                if right == 0 {
                    break;
                }
                left += 1;
                right -= 1;
            }
            seq.into_iter().map(|n| vec![n]).collect()
        }
        ArpPatternMode::Diverge => {
            let len = expanded.len();
            let mut seq = Vec::with_capacity(len);
            if len % 2 == 1 {
                let mid = len / 2;
                seq.push(expanded[mid]);
                for offset in 1..=mid {
                    if let Some(lo) = mid.checked_sub(offset) {
                        seq.push(expanded[lo]);
                    }
                    if mid + offset < len {
                        seq.push(expanded[mid + offset]);
                    }
                }
            } else {
                let left_mid = (len / 2).saturating_sub(1);
                let right_mid = len / 2;
                for offset in 0..=left_mid {
                    if let Some(lo) = left_mid.checked_sub(offset) {
                        seq.push(expanded[lo]);
                    }
                    if right_mid + offset < len {
                        seq.push(expanded[right_mid + offset]);
                    }
                }
            }
            seq.into_iter().map(|n| vec![n]).collect()
        }
        ArpPatternMode::Chord => vec![expanded],
        ArpPatternMode::DeterministicShuffle => {
            let mut shuffled = expanded;
            deterministic_shuffle_slice(&mut shuffled, shuffle_seed, cycle_index);
            shuffled.into_iter().map(|n| vec![n]).collect()
        }
    };

    Ok(ArpPatternPool { steps })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpeggiatorConfig {
    pub pattern_mode: ArpPatternMode,
    pub octave: OctaveExpansionSpec,
    pub gate: GateSpec,
    pub rate: ArpRateSpec,
    pub swing_bps: i16,
    pub time_signature: ArpTimeSignature,
    pub retrigger_mode: RetriggerMode,
    pub velocity_curve: VelocityCurveMode,
    pub accent_template: AccentTemplate,
    pub shuffle_seed: u64,
}

impl Default for ArpeggiatorConfig {
    fn default() -> Self {
        Self {
            pattern_mode: ArpPatternMode::Up,
            octave: OctaveExpansionSpec::default(),
            gate: GateSpec::default(),
            rate: ArpRateSpec::TempoSync {
                division: SyncDivision::Sixteenth,
                bpm_milli: 120_000,
            },
            swing_bps: 0,
            time_signature: ArpTimeSignature::default(),
            retrigger_mode: RetriggerMode::Off,
            velocity_curve: VelocityCurveMode::AsPlayed,
            accent_template: AccentTemplate::straight_even(),
            shuffle_seed: 0x5A17_9600_C0DE_0067,
        }
    }
}

impl ArpeggiatorConfig {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        self.octave.validate()?;
        self.gate.validate()?;
        self.rate.validate()?;
        if self.swing_bps < MIN_SWING_BPS || self.swing_bps > MAX_SWING_BPS {
            return Err(ArpSpecError::SwingOutOfRange {
                swing_bps: self.swing_bps,
                min: MIN_SWING_BPS,
                max: MAX_SWING_BPS,
            });
        }
        self.time_signature.validate()?;
        self.velocity_curve.validate()?;
        self.accent_template.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpTriggeredNote {
    pub midi_note: u8,
    pub velocity: u8,
    pub source_note: u8,
    pub octave_shift: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpScheduledStep {
    pub step_index: usize,
    pub pattern_position: usize,
    pub cycle_index: u64,
    pub start_tick: u64,
    pub start_us: u64,
    pub gate_ticks: u64,
    pub gate_us: u64,
    pub is_legato_overlap: bool,
    pub retriggered: bool,
    pub accent_kind: AccentKind,
    pub notes: Vec<ArpTriggeredNote>,
}

pub fn plan_arpeggio_sequence(
    config: &ArpeggiatorConfig,
    held_notes: &[HeldNoteEntry],
    origin_tick: u64,
    step_count: usize,
    note_retrigger_steps: &BTreeSet<usize>,
) -> Result<Vec<ArpScheduledStep>, ArpSpecError> {
    config.validate()?;
    if step_count == 0 || step_count > MAX_SEQUENCE_STEPS {
        return Err(ArpSpecError::SequenceStepsOutOfRange {
            steps: step_count,
            max: MAX_SEQUENCE_STEPS,
        });
    }
    let resolved_rate = config.rate.resolve()?;
    let mut cached_cycle: u64 = 0;
    let mut pool = build_pattern_pool(
        held_notes,
        config.pattern_mode,
        config.octave,
        config.shuffle_seed,
        cached_cycle,
    )?;
    let cycle_len = pool.steps.len().max(1);

    let mut pattern_cursor: usize = 0;
    let mut prev_tick: Option<u64> = None;
    let mut scheduled = Vec::with_capacity(step_count);

    for step_idx in 0..step_count {
        let base_tick =
            origin_tick.saturating_add((step_idx as u64).saturating_mul(resolved_rate.step_ticks));
        let base_us = (step_idx as u64).saturating_mul(resolved_rate.step_us);
        let (swing_tick_delta, swing_us_delta) = if step_idx % 2 == 1 {
            (
                apply_signed_bps(resolved_rate.step_ticks, config.swing_bps),
                apply_signed_bps(resolved_rate.step_us, config.swing_bps),
            )
        } else {
            (0, 0)
        };
        let start_tick = add_signed_u64(base_tick, swing_tick_delta);
        let start_us = add_signed_u64(base_us, swing_us_delta);

        let has_note_trigger = note_retrigger_steps.contains(&step_idx);
        let retriggered = should_retrigger(
            config.retrigger_mode,
            prev_tick,
            start_tick,
            config.time_signature,
            has_note_trigger,
        )?;
        if retriggered {
            pattern_cursor = 0;
        }
        prev_tick = Some(start_tick);

        let cycle_index = (pattern_cursor / cycle_len) as u64;
        if config.pattern_mode == ArpPatternMode::DeterministicShuffle
            && cycle_index != cached_cycle
        {
            pool = build_pattern_pool(
                held_notes,
                config.pattern_mode,
                config.octave,
                config.shuffle_seed,
                cycle_index,
            )?;
            cached_cycle = cycle_index;
        }

        let pattern_position = pattern_cursor % cycle_len;
        let accent_step = config.accent_template.step_at(step_idx);
        let computed_gate = config.gate.compute_duration(
            resolved_rate.step_ticks,
            resolved_rate.step_us,
            accent_step.gate_scale_bps,
        )?;

        let notes = if accent_step.kind == AccentKind::Rest {
            Vec::new()
        } else {
            pool.steps[pattern_position]
                .iter()
                .map(|expanded| {
                    let base_vel = config.velocity_curve.evaluate(
                        expanded.source_velocity,
                        pattern_position,
                        cycle_len,
                    );
                    let final_vel = (i16::from(base_vel) + accent_step.velocity_delta)
                        .clamp(1, i16::from(MAX_MIDI_VELOCITY))
                        as u8;
                    ArpTriggeredNote {
                        midi_note: expanded.midi_note,
                        velocity: final_vel,
                        source_note: expanded.source_note,
                        octave_shift: expanded.octave_shift,
                    }
                })
                .collect()
        };

        scheduled.push(ArpScheduledStep {
            step_index: step_idx,
            pattern_position,
            cycle_index,
            start_tick,
            start_us,
            gate_ticks: computed_gate.gate_ticks,
            gate_us: computed_gate.gate_us,
            is_legato_overlap: computed_gate.is_legato_overlap,
            retriggered,
            accent_kind: accent_step.kind,
            notes,
        });

        pattern_cursor = pattern_cursor.saturating_add(1);
    }

    Ok(scheduled)
}

fn validate_midi_note(note: u8) -> Result<(), ArpSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(ArpSpecError::MidiNoteOutOfRange {
            note,
            max: MAX_MIDI_NOTE,
        });
    }
    Ok(())
}

fn validate_midi_velocity(velocity: u8) -> Result<(), ArpSpecError> {
    if velocity > MAX_MIDI_VELOCITY {
        return Err(ArpSpecError::VelocityOutOfRange {
            velocity,
            max: MAX_MIDI_VELOCITY,
        });
    }
    Ok(())
}

fn validate_nonzero_velocity(velocity: u8) -> Result<(), ArpSpecError> {
    if velocity == 0 {
        return Err(ArpSpecError::FixedVelocityZero);
    }
    validate_midi_velocity(velocity)
}

fn validate_bpm_milli(bpm_milli: u32) -> Result<(), ArpSpecError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(ArpSpecError::BpmMilliOutOfRange {
            bpm_milli,
            min: MIN_BPM_MILLI,
            max: MAX_BPM_MILLI,
        });
    }
    Ok(())
}

fn div_rounded_u128(numerator: u128, denominator: u128) -> u128 {
    if denominator == 0 {
        return 0;
    }
    (numerator + denominator / 2) / denominator
}

fn apply_signed_bps(base: u64, bps: i16) -> i64 {
    if bps == 0 {
        return 0;
    }
    let abs_bps = u128::from(bps.unsigned_abs());
    let magnitude = div_rounded_u128(u128::from(base) * abs_bps, u128::from(BASE_BPS));
    let clamped = i64::try_from(magnitude).unwrap_or(i64::MAX);
    if bps < 0 { -clamped } else { clamped }
}

fn add_signed_u64(base: u64, delta: i64) -> u64 {
    if delta >= 0 {
        base.saturating_add(delta as u64)
    } else {
        base.saturating_sub(delta.unsigned_abs())
    }
}

fn interpolate_u8(start: u8, end: u8, step: usize, denom: usize) -> u8 {
    if denom == 0 {
        return start.clamp(1, MAX_MIDI_VELOCITY);
    }
    let s = i64::from(start);
    let e = i64::from(end);
    let diff = e - s;
    let num = diff * (step as i64);
    let d = denom as i64;
    let rounded = if num >= 0 {
        (num + d / 2) / d
    } else {
        (num - d / 2) / d
    };
    (s + rounded).clamp(1, i64::from(MAX_MIDI_VELOCITY)) as u8
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn deterministic_shuffle_slice<T>(slice: &mut [T], seed: u64, cycle_index: u64) {
    if slice.len() <= 1 {
        return;
    }
    let mut state = seed ^ cycle_index.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    for idx in (1..slice.len()).rev() {
        let pick = (splitmix64_next(&mut state) as usize) % (idx + 1);
        slice.swap(idx, pick);
    }
}

#[cfg(test)]
mod tests;
