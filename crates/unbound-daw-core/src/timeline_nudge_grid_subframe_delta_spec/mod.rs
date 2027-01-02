use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_BPM_MILLIS: u32 = 120_000;
const DEFAULT_TIME_SIG_NUMERATOR: u16 = 4;
const DEFAULT_TIME_SIG_DENOMINATOR: u16 = 4;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SUBFRAMES_PER_FRAME: u16 = 80;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BPM_MILLIS: u32 = 10_000;
const MAX_BPM_MILLIS: u32 = 999_000;
const MAX_PPQ: u32 = 96_000;
const MAX_SUBFRAMES_PER_FRAME: u16 = 1_000;
const MICROSECONDS_PER_SECOND: u128 = 1_000_000;
const SECONDS_PER_MINUTE: u128 = 60;
const MILLIS_PER_BPM: u128 = 1_000;
const DROP_FRAME_SKIPPED_FRAMES_PER_MIN: u64 = 2;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum NudgeUnitKind {
    BarsBeats,
    Samples,
    Milliseconds,
    SmpteSubframe,
}

impl NudgeUnitKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::BarsBeats => "小节与拍",
            Self::Samples => "采样点",
            Self::Milliseconds => "毫秒",
            Self::SmpteSubframe => "SMPTE 子帧",
        }
    }

    pub fn all_kinds() -> [NudgeUnitKind; 4] {
        [
            Self::BarsBeats,
            Self::Samples,
            Self::Milliseconds,
            Self::SmpteSubframe,
        ]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NudgeDirection {
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundaryPolicy {
    Reject,
    Clamp,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps48,
    Fps50,
    Fps60,
}

impl SmpteFrameRate {
    pub fn numerator_denominator(self) -> (u128, u128) {
        match self {
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps",
            Self::Fps25 => "25 fps",
            Self::Fps2997NonDrop => "29.97 NDF",
            Self::Fps2997Drop => "29.97 DF",
            Self::Fps30 => "30 fps",
            Self::Fps48 => "48 fps",
            Self::Fps50 => "50 fps",
            Self::Fps60 => "60 fps",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MusicalDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    TripletEighth,
    TripletSixteenth,
}

impl MusicalDivision {
    pub fn ticks_per_division(
        self,
        ppq: u32,
        time_sig_denominator: u16,
    ) -> Result<u64, NudgeSpecError> {
        if ppq == 0 || ppq > MAX_PPQ {
            return Err(NudgeSpecError::InvalidPpq { ppq });
        }
        if !is_valid_time_sig_denominator(time_sig_denominator) {
            return Err(NudgeSpecError::InvalidTimeSignature {
                numerator: DEFAULT_TIME_SIG_NUMERATOR,
                denominator: time_sig_denominator,
            });
        }
        let quarter_ticks = u128::from(ppq);
        let (num, den): (u128, u128) = match self {
            Self::Whole => (4, 1),
            Self::Half => (2, 1),
            Self::Quarter => (1, 1),
            Self::Eighth => (1, 2),
            Self::Sixteenth => (1, 4),
            Self::ThirtySecond => (1, 8),
            Self::SixtyFourth => (1, 16),
            Self::TripletEighth => (1, 3),
            Self::TripletSixteenth => (1, 6),
        };
        let scaled = quarter_ticks
            .checked_mul(num)
            .ok_or(NudgeSpecError::ArithmeticOverflow {
                operation: "计算音符分度滴答数",
            })?;
        let ticks = scaled / den;
        if ticks == 0 {
            return Err(NudgeSpecError::InvalidPpq { ppq });
        }
        u64::try_from(ticks).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            operation: "音符分度滴答数转换为 64 位整数",
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NudgeUnitStep {
    BarsBeats {
        bars: u32,
        beats: u32,
        ticks: u32,
        division: Option<MusicalDivision>,
        division_count: u32,
    },
    Samples {
        samples: u64,
    },
    Milliseconds {
        microseconds: u64,
    },
    SmpteSubframe {
        frames: u32,
        subframes: u32,
    },
}

impl NudgeUnitStep {
    pub fn unit_kind(self) -> NudgeUnitKind {
        match self {
            Self::BarsBeats { .. } => NudgeUnitKind::BarsBeats,
            Self::Samples { .. } => NudgeUnitKind::Samples,
            Self::Milliseconds { .. } => NudgeUnitKind::Milliseconds,
            Self::SmpteSubframe { .. } => NudgeUnitKind::SmpteSubframe,
        }
    }

    pub fn default_for_unit(unit: NudgeUnitKind) -> Self {
        match unit {
            NudgeUnitKind::BarsBeats => Self::BarsBeats {
                bars: 0,
                beats: 0,
                ticks: 0,
                division: Some(MusicalDivision::Sixteenth),
                division_count: 1,
            },
            NudgeUnitKind::Samples => Self::Samples { samples: 128 },
            NudgeUnitKind::Milliseconds => Self::Milliseconds {
                microseconds: 10_000,
            },
            NudgeUnitKind::SmpteSubframe => Self::SmpteSubframe {
                frames: 0,
                subframes: 10,
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NudgeSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        bpm_millis: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSmpteSubframes {
        subframes_per_frame: u16,
    },
    InvalidStepMagnitude {
        unit: NudgeUnitKind,
        raw_value: u64,
    },
    InvalidSubframeRange {
        subframes: u32,
        subframes_per_frame: u16,
    },
    InvalidBoundaryRange {
        min_samples: i128,
        max_samples: i128,
    },
    ArithmeticOverflow {
        operation: &'static str,
    },
    TimelineBoundaryExceeded {
        position_samples: i128,
        min_samples: i128,
        max_samples: i128,
    },
    PresetNotFound {
        id: u64,
    },
    DuplicatePresetId {
        id: u64,
    },
    EmptyPresetLabel,
    UnitMismatch {
        expected: NudgeUnitKind,
        actual: NudgeUnitKind,
    },
    HistoryEmpty,
}

impl fmt::Display for NudgeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 1 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidTempo { bpm_millis } => {
                write!(
                    f,
                    "速度值无效：{bpm_millis}（千分拍/分），允许范围为 {MIN_BPM_MILLIS} 至 {MAX_BPM_MILLIS}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子须大于 0 且分母须为 1 至 64 的 2 的幂"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符滴答数无效：{ppq}，允许范围为 1 至 {MAX_PPQ}")
            }
            Self::InvalidSmpteSubframes {
                subframes_per_frame,
            } => {
                write!(
                    f,
                    "每帧子帧数无效：{subframes_per_frame}，允许范围为 1 至 {MAX_SUBFRAMES_PER_FRAME}"
                )
            }
            Self::InvalidStepMagnitude { unit, raw_value } => {
                write!(
                    f,
                    "微调步长数值无效（{}）：{raw_value}，步长必须大于 0",
                    unit.display_name()
                )
            }
            Self::InvalidSubframeRange {
                subframes,
                subframes_per_frame,
            } => {
                write!(
                    f,
                    "子帧偏移超出单帧上限：{subframes}，当前每帧仅 {subframes_per_frame} 子帧"
                )
            }
            Self::InvalidBoundaryRange {
                min_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "时间线边界范围无效：最小位置 {min_samples} 大于最大位置 {max_samples}"
                )
            }
            Self::ArithmeticOverflow { operation } => {
                write!(f, "数值计算发生溢出：{operation}")
            }
            Self::TimelineBoundaryExceeded {
                position_samples,
                min_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "目标位置 {position_samples} 超出时间线安全边界 [{min_samples}, {max_samples}]"
                )
            }
            Self::PresetNotFound { id } => {
                write!(f, "未找到编号为 {id} 的微调预设")
            }
            Self::DuplicatePresetId { id } => {
                write!(f, "微调预设编号重复：{id}")
            }
            Self::EmptyPresetLabel => {
                write!(f, "微调预设名称不能为空")
            }
            Self::UnitMismatch { expected, actual } => {
                write!(
                    f,
                    "微调单位不匹配：期望{}，实际为{}",
                    expected.display_name(),
                    actual.display_name()
                )
            }
            Self::HistoryEmpty => {
                write!(f, "微调历史记录为空，无法执行回退")
            }
        }
    }
}

impl std::error::Error for NudgeSpecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NudgeContext {
    pub sample_rate_hz: u32,
    pub bpm_millis: u32,
    pub time_sig_numerator: u16,
    pub time_sig_denominator: u16,
    pub ppq: u32,
    pub frame_rate: SmpteFrameRate,
    pub subframes_per_frame: u16,
    pub min_position_samples: i128,
    pub max_position_samples: i128,
}

impl NudgeContext {
    pub fn standard_default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            bpm_millis: DEFAULT_BPM_MILLIS,
            time_sig_numerator: DEFAULT_TIME_SIG_NUMERATOR,
            time_sig_denominator: DEFAULT_TIME_SIG_DENOMINATOR,
            ppq: DEFAULT_PPQ,
            frame_rate: SmpteFrameRate::Fps30,
            subframes_per_frame: DEFAULT_SUBFRAMES_PER_FRAME,
            min_position_samples: 0,
            max_position_samples: 48_000 * 60 * 60 * 24,
        }
    }

    pub fn validate(&self) -> Result<(), NudgeSpecError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(NudgeSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.bpm_millis < MIN_BPM_MILLIS || self.bpm_millis > MAX_BPM_MILLIS {
            return Err(NudgeSpecError::InvalidTempo {
                bpm_millis: self.bpm_millis,
            });
        }
        if self.time_sig_numerator == 0 || !is_valid_time_sig_denominator(self.time_sig_denominator)
        {
            return Err(NudgeSpecError::InvalidTimeSignature {
                numerator: self.time_sig_numerator,
                denominator: self.time_sig_denominator,
            });
        }
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(NudgeSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.subframes_per_frame == 0 || self.subframes_per_frame > MAX_SUBFRAMES_PER_FRAME {
            return Err(NudgeSpecError::InvalidSmpteSubframes {
                subframes_per_frame: self.subframes_per_frame,
            });
        }
        if self.min_position_samples > self.max_position_samples {
            return Err(NudgeSpecError::InvalidBoundaryRange {
                min_samples: self.min_position_samples,
                max_samples: self.max_position_samples,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NudgePreset {
    pub id: u64,
    pub label: String,
    pub step: NudgeUnitStep,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SampleRatio {
    pub whole_samples: u64,
    pub remainder_num: u128,
    pub denominator: u128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NudgeDeltaResult {
    pub unit: NudgeUnitKind,
    pub signed_delta_samples: i128,
    pub new_position_samples: i128,
    pub clamped: bool,
    pub remainder_sub_sample_num: u128,
    pub remainder_sub_sample_den: u128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NudgeSwitchReport {
    pub previous_unit: NudgeUnitKind,
    pub current_unit: NudgeUnitKind,
    pub previous_delta_samples: u64,
    pub equivalent_target_step: NudgeUnitStep,
    pub equivalent_target_samples: u64,
    pub rounding_error_samples: i128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NudgeTransitionRecord {
    pub sequence: u64,
    pub direction: NudgeDirection,
    pub unit: NudgeUnitKind,
    pub before_samples: i128,
    pub after_samples: i128,
    pub signed_delta_samples: i128,
    pub clamped: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub subframes: u32,
    pub drop_frame: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnitCoverageReport {
    pub configured_units: BTreeSet<NudgeUnitKind>,
    pub missing_units: BTreeSet<NudgeUnitKind>,
    pub preset_count: usize,
    pub complete: bool,
}

#[derive(Clone, Debug)]
pub struct NudgeSpecEngine {
    context: NudgeContext,
    active_unit: NudgeUnitKind,
    active_steps: BTreeMap<NudgeUnitKind, NudgeUnitStep>,
    presets: BTreeMap<u64, NudgePreset>,
    history: Vec<NudgeTransitionRecord>,
    next_sequence: u64,
}

impl NudgeSpecEngine {
    pub fn new(context: NudgeContext) -> Result<Self, NudgeSpecError> {
        context.validate()?;
        let mut active_steps = BTreeMap::new();
        for unit in NudgeUnitKind::all_kinds() {
            active_steps.insert(unit, NudgeUnitStep::default_for_unit(unit));
        }
        Ok(Self {
            context,
            active_unit: NudgeUnitKind::Samples,
            active_steps,
            presets: BTreeMap::new(),
            history: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn context(&self) -> NudgeContext {
        self.context
    }

    pub fn active_unit(&self) -> NudgeUnitKind {
        self.active_unit
    }

    pub fn update_context(&mut self, context: NudgeContext) -> Result<(), NudgeSpecError> {
        context.validate()?;
        self.context = context;
        Ok(())
    }

    pub fn set_step_for_unit(&mut self, step: NudgeUnitStep) -> Result<(), NudgeSpecError> {
        self.validate_step(step)?;
        self.active_steps.insert(step.unit_kind(), step);
        Ok(())
    }

    pub fn step_for_unit(&self, unit: NudgeUnitKind) -> Option<NudgeUnitStep> {
        self.active_steps.get(&unit).copied()
    }

    pub fn active_step(&self) -> Result<NudgeUnitStep, NudgeSpecError> {
        self.active_steps.get(&self.active_unit).copied().ok_or(
            NudgeSpecError::InvalidStepMagnitude {
                unit: self.active_unit,
                raw_value: 0,
            },
        )
    }

    pub fn validate_step(&self, step: NudgeUnitStep) -> Result<(), NudgeSpecError> {
        self.context.validate()?;
        match step {
            NudgeUnitStep::BarsBeats {
                bars,
                beats,
                ticks,
                division,
                division_count,
            } => {
                let total_ticks =
                    self.bars_beats_to_ticks(bars, beats, ticks, division, division_count)?;
                if total_ticks == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude {
                        unit: NudgeUnitKind::BarsBeats,
                        raw_value: 0,
                    });
                }
                Ok(())
            }
            NudgeUnitStep::Samples { samples } => {
                if samples == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude {
                        unit: NudgeUnitKind::Samples,
                        raw_value: 0,
                    });
                }
                Ok(())
            }
            NudgeUnitStep::Milliseconds { microseconds } => {
                if microseconds == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude {
                        unit: NudgeUnitKind::Milliseconds,
                        raw_value: 0,
                    });
                }
                Ok(())
            }
            NudgeUnitStep::SmpteSubframe { frames, subframes } => {
                if subframes >= u32::from(self.context.subframes_per_frame) {
                    return Err(NudgeSpecError::InvalidSubframeRange {
                        subframes,
                        subframes_per_frame: self.context.subframes_per_frame,
                    });
                }
                if frames == 0 && subframes == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude {
                        unit: NudgeUnitKind::SmpteSubframe,
                        raw_value: 0,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn step_to_samples_ratio(
        &self,
        step: NudgeUnitStep,
    ) -> Result<SampleRatio, NudgeSpecError> {
        self.validate_step(step)?;
        match step {
            NudgeUnitStep::Samples { samples } => Ok(SampleRatio {
                whole_samples: samples,
                remainder_num: 0,
                denominator: 1,
            }),
            NudgeUnitStep::Milliseconds { microseconds } => {
                let num = u128::from(microseconds)
                    .checked_mul(u128::from(self.context.sample_rate_hz))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "毫秒微调步长换算采样点",
                    })?;
                ratio_from_fraction(num, MICROSECONDS_PER_SECOND)
            }
            NudgeUnitStep::BarsBeats {
                bars,
                beats,
                ticks,
                division,
                division_count,
            } => {
                let total_ticks =
                    self.bars_beats_to_ticks(bars, beats, ticks, division, division_count)?;
                let numerator = u128::from(total_ticks)
                    .checked_mul(u128::from(self.context.sample_rate_hz))
                    .and_then(|v| v.checked_mul(SECONDS_PER_MINUTE))
                    .and_then(|v| v.checked_mul(MILLIS_PER_BPM))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "小节拍微调步长分子计算",
                    })?;
                let denominator = u128::from(self.context.ppq)
                    .checked_mul(u128::from(self.context.bpm_millis))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "小节拍微调步长分母计算",
                    })?;
                ratio_from_fraction(numerator, denominator)
            }
            NudgeUnitStep::SmpteSubframe { frames, subframes } => {
                let spf = u128::from(self.context.subframes_per_frame);
                let total_subframes = u128::from(frames)
                    .checked_mul(spf)
                    .and_then(|v| v.checked_add(u128::from(subframes)))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "SMPTE 子帧总量计算",
                    })?;
                let (fps_num, fps_den) = self.context.frame_rate.numerator_denominator();
                let numerator = total_subframes
                    .checked_mul(u128::from(self.context.sample_rate_hz))
                    .and_then(|v| v.checked_mul(fps_den))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "SMPTE 子帧换算采样点分子计算",
                    })?;
                let denominator =
                    fps_num
                        .checked_mul(spf)
                        .ok_or(NudgeSpecError::ArithmeticOverflow {
                            operation: "SMPTE 子帧换算采样点分母计算",
                        })?;
                ratio_from_fraction(numerator, denominator)
            }
        }
    }

    pub fn rounded_samples_for_step(&self, step: NudgeUnitStep) -> Result<u64, NudgeSpecError> {
        let ratio = self.step_to_samples_ratio(step)?;
        let round_up =
            ratio
                .remainder_num
                .checked_mul(2)
                .ok_or(NudgeSpecError::ArithmeticOverflow {
                    operation: "四舍五入余数倍增",
                })?
                >= ratio.denominator;
        if round_up {
            ratio
                .whole_samples
                .checked_add(1)
                .ok_or(NudgeSpecError::ArithmeticOverflow {
                    operation: "四舍五入进位溢出",
                })
        } else {
            Ok(ratio.whole_samples)
        }
    }

    pub fn switch_unit(
        &mut self,
        target_unit: NudgeUnitKind,
        preserve_equivalent_step: bool,
    ) -> Result<NudgeSwitchReport, NudgeSpecError> {
        let previous_unit = self.active_unit;
        let previous_step = self.active_step()?;
        let previous_delta_samples = self.rounded_samples_for_step(previous_step)?;
        let equivalent_target_step = if preserve_equivalent_step && previous_unit != target_unit {
            let converted =
                self.convert_samples_to_target_step(previous_delta_samples.max(1), target_unit)?;
            self.active_steps.insert(target_unit, converted);
            converted
        } else {
            self.active_steps
                .get(&target_unit)
                .copied()
                .unwrap_or_else(|| NudgeUnitStep::default_for_unit(target_unit))
        };
        let equivalent_target_samples = self.rounded_samples_for_step(equivalent_target_step)?;
        let rounding_error_samples =
            i128::from(equivalent_target_samples) - i128::from(previous_delta_samples);
        self.active_unit = target_unit;
        Ok(NudgeSwitchReport {
            previous_unit,
            current_unit: target_unit,
            previous_delta_samples,
            equivalent_target_step,
            equivalent_target_samples,
            rounding_error_samples,
        })
    }

    pub fn convert_samples_to_target_step(
        &self,
        samples: u64,
        target_unit: NudgeUnitKind,
    ) -> Result<NudgeUnitStep, NudgeSpecError> {
        self.context.validate()?;
        if samples == 0 {
            return Err(NudgeSpecError::InvalidStepMagnitude {
                unit: NudgeUnitKind::Samples,
                raw_value: 0,
            });
        }
        match target_unit {
            NudgeUnitKind::Samples => Ok(NudgeUnitStep::Samples { samples }),
            NudgeUnitKind::Milliseconds => {
                let num = u128::from(samples)
                    .checked_mul(MICROSECONDS_PER_SECOND)
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "采样点换算微秒分子计算",
                    })?;
                let sr = u128::from(self.context.sample_rate_hz);
                let micros = rounded_div_u128(num, sr)?.max(1);
                let microseconds =
                    u64::try_from(micros).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                        operation: "微秒步长转换为 64 位整数",
                    })?;
                Ok(NudgeUnitStep::Milliseconds { microseconds })
            }
            NudgeUnitKind::BarsBeats => {
                let num = u128::from(samples)
                    .checked_mul(u128::from(self.context.ppq))
                    .and_then(|v| v.checked_mul(u128::from(self.context.bpm_millis)))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "采样点换算小节滴答分子计算",
                    })?;
                let den = u128::from(self.context.sample_rate_hz)
                    .checked_mul(SECONDS_PER_MINUTE)
                    .and_then(|v| v.checked_mul(MILLIS_PER_BPM))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "采样点换算小节滴答分母计算",
                    })?;
                let total_ticks = rounded_div_u128(num, den)?.max(1);
                let ticks_per_beat = self.ticks_per_beat()?;
                let ticks_per_bar = u128::from(ticks_per_beat)
                    .checked_mul(u128::from(self.context.time_sig_numerator))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "每小节滴答数计算",
                    })?;
                let bars_u128 = total_ticks / ticks_per_bar;
                let rem_after_bars = total_ticks % ticks_per_bar;
                let beats_u128 = rem_after_bars / u128::from(ticks_per_beat);
                let ticks_u128 = rem_after_bars % u128::from(ticks_per_beat);
                let bars =
                    u32::try_from(bars_u128).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                        operation: "小节数超出 32 位上限",
                    })?;
                let beats =
                    u32::try_from(beats_u128).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                        operation: "拍数超出 32 位上限",
                    })?;
                let ticks =
                    u32::try_from(ticks_u128).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                        operation: "滴答数超出 32 位上限",
                    })?;
                Ok(NudgeUnitStep::BarsBeats {
                    bars,
                    beats,
                    ticks,
                    division: None,
                    division_count: 0,
                })
            }
            NudgeUnitKind::SmpteSubframe => {
                let (fps_num, fps_den) = self.context.frame_rate.numerator_denominator();
                let spf = u128::from(self.context.subframes_per_frame);
                let num = u128::from(samples)
                    .checked_mul(fps_num)
                    .and_then(|v| v.checked_mul(spf))
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "采样点换算 SMPTE 子帧分子计算",
                    })?;
                let den = u128::from(self.context.sample_rate_hz)
                    .checked_mul(fps_den)
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "采样点换算 SMPTE 子帧分母计算",
                    })?;
                let total_subframes = rounded_div_u128(num, den)?.max(1);
                let frames_u128 = total_subframes / spf;
                let subframes_u128 = total_subframes % spf;
                let frames =
                    u32::try_from(frames_u128).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                        operation: "SMPTE 帧数超出 32 位上限",
                    })?;
                let subframes = u32::try_from(subframes_u128).map_err(|_| {
                    NudgeSpecError::ArithmeticOverflow {
                        operation: "SMPTE 子帧数超出 32 位上限",
                    }
                })?;
                Ok(NudgeUnitStep::SmpteSubframe { frames, subframes })
            }
        }
    }

    pub fn register_preset(&mut self, preset: NudgePreset) -> Result<(), NudgeSpecError> {
        if preset.label.trim().is_empty() {
            return Err(NudgeSpecError::EmptyPresetLabel);
        }
        if self.presets.contains_key(&preset.id) {
            return Err(NudgeSpecError::DuplicatePresetId { id: preset.id });
        }
        self.validate_step(preset.step)?;
        self.presets.insert(preset.id, preset);
        Ok(())
    }

    pub fn remove_preset(&mut self, id: u64) -> Result<NudgePreset, NudgeSpecError> {
        self.presets
            .remove(&id)
            .ok_or(NudgeSpecError::PresetNotFound { id })
    }

    pub fn apply_preset(&mut self, id: u64) -> Result<NudgeUnitStep, NudgeSpecError> {
        let preset = self
            .presets
            .get(&id)
            .ok_or(NudgeSpecError::PresetNotFound { id })?;
        let step = preset.step;
        self.validate_step(step)?;
        self.active_unit = step.unit_kind();
        self.active_steps.insert(self.active_unit, step);
        Ok(step)
    }

    pub fn presets_for_unit(&self, unit: NudgeUnitKind) -> Vec<&NudgePreset> {
        self.presets
            .values()
            .filter(|preset| preset.step.unit_kind() == unit)
            .collect()
    }

    pub fn apply_nudge(
        &mut self,
        current_samples: i128,
        direction: NudgeDirection,
        policy: BoundaryPolicy,
    ) -> Result<NudgeDeltaResult, NudgeSpecError> {
        let step = self.active_step()?;
        let ratio = self.step_to_samples_ratio(step)?;
        let abs_delta = i128::from(ratio.whole_samples);
        let signed_delta = match direction {
            NudgeDirection::Forward => abs_delta,
            NudgeDirection::Backward => {
                abs_delta
                    .checked_neg()
                    .ok_or(NudgeSpecError::ArithmeticOverflow {
                        operation: "反向微调位移取负",
                    })?
            }
        };
        let raw_target = current_samples.checked_add(signed_delta).ok_or(
            NudgeSpecError::ArithmeticOverflow {
                operation: "时间线目标采样位置累加",
            },
        )?;
        let (new_position_samples, clamped) = if raw_target < self.context.min_position_samples {
            match policy {
                BoundaryPolicy::Reject => {
                    return Err(NudgeSpecError::TimelineBoundaryExceeded {
                        position_samples: raw_target,
                        min_samples: self.context.min_position_samples,
                        max_samples: self.context.max_position_samples,
                    });
                }
                BoundaryPolicy::Clamp => (self.context.min_position_samples, true),
            }
        } else if raw_target > self.context.max_position_samples {
            match policy {
                BoundaryPolicy::Reject => {
                    return Err(NudgeSpecError::TimelineBoundaryExceeded {
                        position_samples: raw_target,
                        min_samples: self.context.min_position_samples,
                        max_samples: self.context.max_position_samples,
                    });
                }
                BoundaryPolicy::Clamp => (self.context.max_position_samples, true),
            }
        } else {
            (raw_target, false)
        };
        let effective_delta = new_position_samples.checked_sub(current_samples).ok_or(
            NudgeSpecError::ArithmeticOverflow {
                operation: "计算实际微调位移差值",
            },
        )?;
        let sequence = self.next_sequence;
        self.next_sequence =
            self.next_sequence
                .checked_add(1)
                .ok_or(NudgeSpecError::ArithmeticOverflow {
                    operation: "微调历史序号递增",
                })?;
        self.history.push(NudgeTransitionRecord {
            sequence,
            direction,
            unit: self.active_unit,
            before_samples: current_samples,
            after_samples: new_position_samples,
            signed_delta_samples: effective_delta,
            clamped,
        });
        Ok(NudgeDeltaResult {
            unit: self.active_unit,
            signed_delta_samples: effective_delta,
            new_position_samples,
            clamped,
            remainder_sub_sample_num: ratio.remainder_num,
            remainder_sub_sample_den: ratio.denominator,
        })
    }

    pub fn apply_nudge_sequence(
        &mut self,
        start_samples: i128,
        directions: &[NudgeDirection],
        policy: BoundaryPolicy,
    ) -> Result<i128, NudgeSpecError> {
        let mut cursor = start_samples;
        for direction in directions {
            let result = self.apply_nudge(cursor, *direction, policy)?;
            cursor = result.new_position_samples;
        }
        Ok(cursor)
    }

    pub fn undo_last_nudge(&mut self) -> Result<NudgeTransitionRecord, NudgeSpecError> {
        self.history.pop().ok_or(NudgeSpecError::HistoryEmpty)
    }

    pub fn history(&self) -> &[NudgeTransitionRecord] {
        &self.history
    }

    pub fn preview_smpte_timecode(
        &self,
        position_samples: i128,
    ) -> Result<SmpteTimecode, NudgeSpecError> {
        self.context.validate()?;
        if position_samples < 0 {
            return Err(NudgeSpecError::TimelineBoundaryExceeded {
                position_samples,
                min_samples: 0,
                max_samples: self.context.max_position_samples,
            });
        }
        let pos =
            u128::try_from(position_samples).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                operation: "时间码采样位置转换",
            })?;
        let (fps_num, fps_den) = self.context.frame_rate.numerator_denominator();
        let spf = u128::from(self.context.subframes_per_frame);
        let num = pos
            .checked_mul(fps_num)
            .and_then(|v| v.checked_mul(spf))
            .ok_or(NudgeSpecError::ArithmeticOverflow {
                operation: "时间码子帧分子计算",
            })?;
        let den = u128::from(self.context.sample_rate_hz)
            .checked_mul(fps_den)
            .ok_or(NudgeSpecError::ArithmeticOverflow {
                operation: "时间码子帧分母计算",
            })?;
        let total_subframes = num / den;
        let raw_frames = total_subframes / spf;
        let subframes = u32::try_from(total_subframes % spf).map_err(|_| {
            NudgeSpecError::ArithmeticOverflow {
                operation: "时间码子帧转换",
            }
        })?;
        let nominal = u64::from(self.context.frame_rate.nominal_fps());
        let mut frame_index =
            u64::try_from(raw_frames).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                operation: "时间码帧索引超出 64 位上限",
            })?;
        let drop_frame = self.context.frame_rate.is_drop_frame();
        if drop_frame {
            let frames_per_ten_min = nominal * 60 * 10 - DROP_FRAME_SKIPPED_FRAMES_PER_MIN * 9;
            let frames_per_min = nominal * 60 - DROP_FRAME_SKIPPED_FRAMES_PER_MIN;
            let ten_min_blocks = frame_index / frames_per_ten_min;
            let rem = frame_index % frames_per_ten_min;
            let extra_drop = if rem < DROP_FRAME_SKIPPED_FRAMES_PER_MIN {
                0
            } else {
                DROP_FRAME_SKIPPED_FRAMES_PER_MIN
                    * ((rem - DROP_FRAME_SKIPPED_FRAMES_PER_MIN) / frames_per_min)
            };
            frame_index = frame_index
                .checked_add(ten_min_blocks * DROP_FRAME_SKIPPED_FRAMES_PER_MIN * 9)
                .and_then(|v| v.checked_add(extra_drop))
                .ok_or(NudgeSpecError::ArithmeticOverflow {
                    operation: "丢帧时间码补偿累加",
                })?;
        }
        let frames = u32::try_from(frame_index % nominal).map_err(|_| {
            NudgeSpecError::ArithmeticOverflow {
                operation: "时间码帧位转换",
            }
        })?;
        let total_seconds = frame_index / nominal;
        let seconds =
            u32::try_from(total_seconds % 60).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                operation: "时间码秒位转换",
            })?;
        let total_minutes = total_seconds / 60;
        let minutes =
            u32::try_from(total_minutes % 60).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                operation: "时间码分位转换",
            })?;
        let hours =
            u32::try_from(total_minutes / 60).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                operation: "时间码时位转换",
            })?;
        Ok(SmpteTimecode {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            drop_frame,
        })
    }

    pub fn audit_unit_coverage(&self) -> UnitCoverageReport {
        let mut configured_units = BTreeSet::new();
        let mut missing_units = BTreeSet::new();
        for unit in NudgeUnitKind::all_kinds() {
            let valid = self
                .active_steps
                .get(&unit)
                .copied()
                .is_some_and(|step| self.validate_step(step).is_ok());
            if valid {
                configured_units.insert(unit);
            } else {
                missing_units.insert(unit);
            }
        }
        UnitCoverageReport {
            complete: missing_units.is_empty(),
            configured_units,
            missing_units,
            preset_count: self.presets.len(),
        }
    }

    pub fn assert_step_matches_unit(
        &self,
        expected: NudgeUnitKind,
        step: NudgeUnitStep,
    ) -> Result<(), NudgeSpecError> {
        let actual = step.unit_kind();
        if actual != expected {
            return Err(NudgeSpecError::UnitMismatch { expected, actual });
        }
        Ok(())
    }

    fn ticks_per_beat(&self) -> Result<u64, NudgeSpecError> {
        let scaled = u128::from(self.context.ppq).checked_mul(4).ok_or(
            NudgeSpecError::ArithmeticOverflow {
                operation: "每拍滴答数放大计算",
            },
        )?;
        let val = scaled / u128::from(self.context.time_sig_denominator);
        if val == 0 {
            return Err(NudgeSpecError::InvalidPpq {
                ppq: self.context.ppq,
            });
        }
        u64::try_from(val).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            operation: "每拍滴答数转换溢出",
        })
    }

    fn bars_beats_to_ticks(
        &self,
        bars: u32,
        beats: u32,
        ticks: u32,
        division: Option<MusicalDivision>,
        division_count: u32,
    ) -> Result<u64, NudgeSpecError> {
        let ticks_per_beat = u128::from(self.ticks_per_beat()?);
        let ticks_per_bar = ticks_per_beat
            .checked_mul(u128::from(self.context.time_sig_numerator))
            .ok_or(NudgeSpecError::ArithmeticOverflow {
                operation: "小节滴答总数计算",
            })?;
        let bar_ticks = u128::from(bars).checked_mul(ticks_per_bar).ok_or(
            NudgeSpecError::ArithmeticOverflow {
                operation: "小节部分滴答累加溢出",
            },
        )?;
        let beat_ticks = u128::from(beats).checked_mul(ticks_per_beat).ok_or(
            NudgeSpecError::ArithmeticOverflow {
                operation: "拍部分滴答累加溢出",
            },
        )?;
        let div_ticks = match division {
            Some(div) => {
                let per_div = u128::from(
                    div.ticks_per_division(self.context.ppq, self.context.time_sig_denominator)?,
                );
                per_div.checked_mul(u128::from(division_count)).ok_or(
                    NudgeSpecError::ArithmeticOverflow {
                        operation: "音符分度滴答累加溢出",
                    },
                )?
            }
            None => 0,
        };
        let sum = bar_ticks
            .checked_add(beat_ticks)
            .and_then(|v| v.checked_add(u128::from(ticks)))
            .and_then(|v| v.checked_add(div_ticks))
            .ok_or(NudgeSpecError::ArithmeticOverflow {
                operation: "总滴答数求和溢出",
            })?;
        u64::try_from(sum).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            operation: "总滴答数超出 64 位整数上限",
        })
    }
}

fn is_valid_time_sig_denominator(denominator: u16) -> bool {
    matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64)
}

fn ratio_from_fraction(numerator: u128, denominator: u128) -> Result<SampleRatio, NudgeSpecError> {
    if denominator == 0 {
        return Err(NudgeSpecError::ArithmeticOverflow {
            operation: "分数分母为零",
        });
    }
    let whole = numerator / denominator;
    let remainder = numerator % denominator;
    let whole_samples = u64::try_from(whole).map_err(|_| NudgeSpecError::ArithmeticOverflow {
        operation: "整数采样点超出 64 位上限",
    })?;
    Ok(SampleRatio {
        whole_samples,
        remainder_num: remainder,
        denominator,
    })
}

fn rounded_div_u128(numerator: u128, denominator: u128) -> Result<u128, NudgeSpecError> {
    if denominator == 0 {
        return Err(NudgeSpecError::ArithmeticOverflow {
            operation: "四舍五入除法分母为零",
        });
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let half = denominator / 2;
    let round_up = if denominator % 2 == 0 {
        remainder >= half
    } else {
        remainder > half
    };
    if round_up {
        quotient
            .checked_add(1)
            .ok_or(NudgeSpecError::ArithmeticOverflow {
                operation: "四舍五入商值溢出",
            })
    } else {
        Ok(quotient)
    }
}

#[cfg(test)]
mod tests;
