use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MIN_PPQ: u64 = 24;
const MAX_PPQ: u64 = 9600;
const MAX_LANES: usize = 64;
const MAX_STEPS_PER_LANE: u8 = 64;
const MAX_RATCHET_SUBDIVISIONS: u8 = 16;
const MAX_CONDITION_CYCLE: u8 = 64;
const MAX_CLOCK_DIVIDER: u8 = 32;
const MAX_CLOCK_MULTIPLIER: u8 = 16;
const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const MAX_MICRO_OFFSET_TICKS: i64 = 480;
const MAX_PERMILLE: u16 = 1000;
const MAX_GATE_PERMILLE: u16 = 4000;
const MIN_GATE_PERMILLE: u16 = 50;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_SIMULATION_BARS: u32 = 256;
const MAX_PITCH_STEP_ABS: i8 = 24;
const MAX_ACCENT_OFFSET_ABS: i16 = 127;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequencerSpecError {
    InvalidPpq {
        actual: u64,
    },
    TooManyLanes {
        actual: usize,
        limit: usize,
    },
    DuplicateLaneId {
        lane_id: u32,
    },
    LaneNotFound {
        lane_id: u32,
    },
    EmptyLaneName {
        lane_id: u32,
    },
    EmptyPatternName,
    InvalidStepCount {
        lane_id: u32,
        actual: u8,
    },
    StepIndexOutOfRange {
        lane_id: u32,
        step_index: u8,
        length_steps: u8,
    },
    InvalidMidiChannel {
        lane_id: u32,
        actual: u8,
    },
    InvalidMidiNote {
        lane_id: u32,
        actual: u8,
    },
    InvalidMidiVelocity {
        lane_id: u32,
        actual: u8,
    },
    InvalidClockDivider {
        lane_id: u32,
        actual: u8,
    },
    InvalidClockMultiplier {
        lane_id: u32,
        actual: u8,
    },
    InvalidSwingPermille {
        actual: u16,
    },
    InvalidMicroOffset {
        lane_id: u32,
        step_index: u8,
        actual: i64,
    },
    InvalidProbabilityPermille {
        lane_id: u32,
        step_index: u8,
        actual: u16,
    },
    InvalidGatePermille {
        lane_id: u32,
        step_index: u8,
        actual: u16,
    },
    InvalidConditionRatio {
        hit_on: u8,
        cycle_len: u8,
    },
    InvalidRatchetSubdivisions {
        actual: u8,
    },
    InvalidRatchetSkew {
        actual: u16,
    },
    InvalidRatchetPitchStep {
        actual: i8,
    },
    InvalidAccentOffset {
        actual: i16,
    },
    InvalidSimulationBars {
        actual: u32,
    },
    InvalidEuclideanArgs {
        steps: u8,
        pulses: u8,
    },
    MissingNeighborLane {
        lane_id: u32,
        neighbor_lane_id: u32,
    },
    CodecSyntaxError {
        line_number: usize,
        reason: String,
    },
    CodecInvalidValue {
        field: String,
        value: String,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for SequencerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "每四分音符刻度数超出允许范围：{actual}（合法范围 {MIN_PPQ}..={MAX_PPQ}）"
                )
            }
            Self::TooManyLanes { actual, limit } => {
                write!(f, "音序通道数量超出上限：{actual}（最大 {limit}）")
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "存在重复的音序通道编号：{lane_id}")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到指定的音序通道编号：{lane_id}")
            }
            Self::EmptyLaneName { lane_id } => {
                write!(f, "音序通道 {lane_id} 名称不能为空")
            }
            Self::EmptyPatternName => {
                write!(f, "步进音序样式名称不能为空")
            }
            Self::InvalidStepCount { lane_id, actual } => {
                write!(
                    f,
                    "通道 {lane_id} 步长无效：{actual}（合法范围 1..={MAX_STEPS_PER_LANE}）"
                )
            }
            Self::StepIndexOutOfRange {
                lane_id,
                step_index,
                length_steps,
            } => {
                write!(
                    f,
                    "通道 {lane_id} 步进索引 {step_index} 越界（当前长度 {length_steps}）"
                )
            }
            Self::InvalidMidiChannel { lane_id, actual } => {
                write!(
                    f,
                    "通道 {lane_id} 的 MIDI 通道号无效：{actual}（合法范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidMidiNote { lane_id, actual } => {
                write!(
                    f,
                    "通道 {lane_id} 的音高编号无效：{actual}（合法范围 0..={MAX_MIDI_NOTE}）"
                )
            }
            Self::InvalidMidiVelocity { lane_id, actual } => {
                write!(
                    f,
                    "通道 {lane_id} 的力度值无效：{actual}（合法范围 0..={MAX_MIDI_VELOCITY}）"
                )
            }
            Self::InvalidClockDivider { lane_id, actual } => {
                write!(
                    f,
                    "通道 {lane_id} 时钟分频无效：{actual}（合法范围 1..={MAX_CLOCK_DIVIDER}）"
                )
            }
            Self::InvalidClockMultiplier { lane_id, actual } => {
                write!(
                    f,
                    "通道 {lane_id} 时钟倍频无效：{actual}（合法范围 1..={MAX_CLOCK_MULTIPLIER}）"
                )
            }
            Self::InvalidSwingPermille { actual } => {
                write!(
                    f,
                    "摇摆千分比无效：{actual}（合法范围 {MIN_SWING_PERMILLE}..={MAX_SWING_PERMILLE}）"
                )
            }
            Self::InvalidMicroOffset {
                lane_id,
                step_index,
                actual,
            } => {
                write!(
                    f,
                    "通道 {lane_id} 步进 {step_index} 微时偏移越界：{actual}（合法范围 -{MAX_MICRO_OFFSET_TICKS}..={MAX_MICRO_OFFSET_TICKS}）"
                )
            }
            Self::InvalidProbabilityPermille {
                lane_id,
                step_index,
                actual,
            } => {
                write!(
                    f,
                    "通道 {lane_id} 步进 {step_index} 触发概率千分比无效：{actual}（合法范围 0..={MAX_PERMILLE}）"
                )
            }
            Self::InvalidGatePermille {
                lane_id,
                step_index,
                actual,
            } => {
                write!(
                    f,
                    "通道 {lane_id} 步进 {step_index} 门限千分比无效：{actual}（合法范围 {MIN_GATE_PERMILLE}..={MAX_GATE_PERMILLE}）"
                )
            }
            Self::InvalidConditionRatio { hit_on, cycle_len } => {
                write!(
                    f,
                    "条件循环比例无效：{hit_on}:{cycle_len}（要求 1 <= 命中轮次 <= 周期长度 <= {MAX_CONDITION_CYCLE}）"
                )
            }
            Self::InvalidRatchetSubdivisions { actual } => {
                write!(
                    f,
                    "棘轮连击细分次数无效：{actual}（合法范围 1..={MAX_RATCHET_SUBDIVISIONS}）"
                )
            }
            Self::InvalidRatchetSkew { actual } => {
                write!(
                    f,
                    "棘轮时序偏斜千分比无效：{actual}（合法范围 0..={MAX_PERMILLE}）"
                )
            }
            Self::InvalidRatchetPitchStep { actual } => {
                write!(
                    f,
                    "棘轮音高步进半音数越界：{actual}（合法范围 -{MAX_PITCH_STEP_ABS}..={MAX_PITCH_STEP_ABS}）"
                )
            }
            Self::InvalidAccentOffset { actual } => {
                write!(
                    f,
                    "重音力度偏移越界：{actual}（合法范围 -{MAX_ACCENT_OFFSET_ABS}..={MAX_ACCENT_OFFSET_ABS}）"
                )
            }
            Self::InvalidSimulationBars { actual } => {
                write!(
                    f,
                    "模拟小节数无效：{actual}（合法范围 1..={MAX_SIMULATION_BARS}）"
                )
            }
            Self::InvalidEuclideanArgs { steps, pulses } => {
                write!(
                    f,
                    "欧几里得节奏参数无效：步数={steps}，脉冲数={pulses}（要求 1 <= 步数 <= {MAX_STEPS_PER_LANE} 且 脉冲数 <= 步数）"
                )
            }
            Self::MissingNeighborLane {
                lane_id,
                neighbor_lane_id,
            } => {
                write!(f, "通道 {lane_id} 引用的邻轨通道 {neighbor_lane_id} 不存在")
            }
            Self::CodecSyntaxError {
                line_number,
                reason,
            } => {
                write!(f, "配置文本第 {line_number} 行语法错误：{reason}")
            }
            Self::CodecInvalidValue { field, value } => {
                write!(f, "配置字段 {field} 的取值无效：{value}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数运算溢出：{context}")
            }
        }
    }
}

impl Error for SequencerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepResolution {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
}

impl StepResolution {
    pub fn step_ticks(self, ppq: u64) -> Result<u64, SequencerSpecError> {
        validate_ppq(ppq)?;
        let (num, den) = match self {
            Self::Quarter => (1_u128, 1_u128),
            Self::Eighth => (1_u128, 2_u128),
            Self::EighthTriplet => (1_u128, 3_u128),
            Self::Sixteenth => (1_u128, 4_u128),
            Self::SixteenthTriplet => (1_u128, 6_u128),
            Self::ThirtySecond => (1_u128, 8_u128),
            Self::ThirtySecondTriplet => (1_u128, 12_u128),
            Self::SixtyFourth => (1_u128, 16_u128),
        };
        let value = (u128::from(ppq) * num + den / 2) / den;
        u64::try_from(value.max(1)).map_err(|_| SequencerSpecError::ArithmeticOverflow {
            context: "计算步进刻度数".to_string(),
        })
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::EighthTriplet => "1/8T",
            Self::Sixteenth => "1/16",
            Self::SixteenthTriplet => "1/16T",
            Self::ThirtySecond => "1/32",
            Self::ThirtySecondTriplet => "1/32T",
            Self::SixtyFourth => "1/64",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, SequencerSpecError> {
        match raw.trim() {
            "1/4" => Ok(Self::Quarter),
            "1/8" => Ok(Self::Eighth),
            "1/8T" => Ok(Self::EighthTriplet),
            "1/16" => Ok(Self::Sixteenth),
            "1/16T" => Ok(Self::SixteenthTriplet),
            "1/32" => Ok(Self::ThirtySecond),
            "1/32T" => Ok(Self::ThirtySecondTriplet),
            "1/64" => Ok(Self::SixtyFourth),
            other => Err(SequencerSpecError::CodecInvalidValue {
                field: "resolution".to_string(),
                value: other.to_string(),
            }),
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::ThirtySecondTriplet => "三十二分三连音",
            Self::SixtyFourth => "六十四分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayDirection {
    Forward,
    Backward,
    PingPongInclusive,
    PingPongExclusive,
    RandomWalk,
    BrownianDrift,
}

impl PlayDirection {
    pub fn code(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Backward => "backward",
            Self::PingPongInclusive => "ping_pong_inclusive",
            Self::PingPongExclusive => "ping_pong_exclusive",
            Self::RandomWalk => "random_walk",
            Self::BrownianDrift => "brownian_drift",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, SequencerSpecError> {
        match raw.trim() {
            "forward" => Ok(Self::Forward),
            "backward" => Ok(Self::Backward),
            "ping_pong_inclusive" => Ok(Self::PingPongInclusive),
            "ping_pong_exclusive" => Ok(Self::PingPongExclusive),
            "random_walk" => Ok(Self::RandomWalk),
            "brownian_drift" => Ok(Self::BrownianDrift),
            other => Err(SequencerSpecError::CodecInvalidValue {
                field: "direction".to_string(),
                value: other.to_string(),
            }),
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Forward => "正向顺序",
            Self::Backward => "反向倒序",
            Self::PingPongInclusive => "往返（含端点重复）",
            Self::PingPongExclusive => "往返（不含端点重复）",
            Self::RandomWalk => "确定性随机跳转",
            Self::BrownianDrift => "布朗邻步游走",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneClockConfig {
    pub length_steps: u8,
    pub start_offset: u8,
    pub rotation_steps: i16,
    pub direction: PlayDirection,
    pub resolution: StepResolution,
    pub clock_divider: u8,
    pub clock_multiplier: u8,
    pub swing_permille: u16,
}

impl Default for LaneClockConfig {
    fn default() -> Self {
        Self {
            length_steps: 16,
            start_offset: 0,
            rotation_steps: 0,
            direction: PlayDirection::Forward,
            resolution: StepResolution::Sixteenth,
            clock_divider: 1,
            clock_multiplier: 1,
            swing_permille: 500,
        }
    }
}

impl LaneClockConfig {
    pub fn effective_step_ticks(&self, ppq: u64) -> Result<u64, SequencerSpecError> {
        let base = self.resolution.step_ticks(ppq)?;
        let numerator = u128::from(base) * u128::from(self.clock_divider.max(1));
        let denom = u128::from(self.clock_multiplier.max(1));
        let ticks = (numerator + denom / 2) / denom;
        u64::try_from(ticks.max(1)).map_err(|_| SequencerSpecError::ArithmeticOverflow {
            context: "计算通道有效步进刻度".to_string(),
        })
    }

    pub fn validate(&self, lane_id: u32) -> Result<(), SequencerSpecError> {
        if self.length_steps == 0 || self.length_steps > MAX_STEPS_PER_LANE {
            return Err(SequencerSpecError::InvalidStepCount {
                lane_id,
                actual: self.length_steps,
            });
        }
        if self.start_offset >= self.length_steps {
            return Err(SequencerSpecError::StepIndexOutOfRange {
                lane_id,
                step_index: self.start_offset,
                length_steps: self.length_steps,
            });
        }
        if self.clock_divider == 0 || self.clock_divider > MAX_CLOCK_DIVIDER {
            return Err(SequencerSpecError::InvalidClockDivider {
                lane_id,
                actual: self.clock_divider,
            });
        }
        if self.clock_multiplier == 0 || self.clock_multiplier > MAX_CLOCK_MULTIPLIER {
            return Err(SequencerSpecError::InvalidClockMultiplier {
                lane_id,
                actual: self.clock_multiplier,
            });
        }
        if self.swing_permille < MIN_SWING_PERMILLE || self.swing_permille > MAX_SWING_PERMILLE {
            return Err(SequencerSpecError::InvalidSwingPermille {
                actual: self.swing_permille,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64Rng {
    state: u64,
}

impl SplitMix64Rng {
    pub fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn from_context(
        master_seed: u64,
        lane_id: u32,
        cycle_index: u32,
        step_index: u8,
        salt: u64,
    ) -> Self {
        let mut h = master_seed ^ 0x9e3779b97f4a7c15;
        h = splitmix_mix(h ^ u64::from(lane_id).rotate_left(17));
        h = splitmix_mix(h ^ u64::from(cycle_index).rotate_left(31));
        h = splitmix_mix(h ^ u64::from(step_index).rotate_left(7));
        h = splitmix_mix(h ^ salt);
        Self { state: h }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        splitmix_mix(self.state)
    }

    pub fn next_permille(&mut self) -> u16 {
        let raw = self.next_u64() % 1001;
        raw as u16
    }

    pub fn next_signed_range(&mut self, max_abs: i64) -> i64 {
        if max_abs <= 0 {
            return 0;
        }
        let span = (max_abs as u64).saturating_mul(2).saturating_add(1);
        let offset = self.next_u64() % span;
        (offset as i64) - max_abs
    }
}

fn splitmix_mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrigCondition {
    Always,
    Percent { permille: u16 },
    Ratio { hit_on: u8, cycle_len: u8 },
    NotRatio { hit_on: u8, cycle_len: u8 },
    FirstLoopOnly,
    NotFirstLoop,
    PreviousFired,
    NotPreviousFired,
    NeighborFired { neighbor_lane_id: u32 },
    NotNeighborFired { neighbor_lane_id: u32 },
    FillModeOnly,
    NotFillMode,
}

impl TrigCondition {
    pub fn validate(self, lane_id: u32, step_index: u8) -> Result<(), SequencerSpecError> {
        match self {
            Self::Percent { permille } if permille > MAX_PERMILLE => {
                Err(SequencerSpecError::InvalidProbabilityPermille {
                    lane_id,
                    step_index,
                    actual: permille,
                })
            }
            Self::Ratio { hit_on, cycle_len } | Self::NotRatio { hit_on, cycle_len } => {
                if hit_on == 0
                    || cycle_len == 0
                    || hit_on > cycle_len
                    || cycle_len > MAX_CONDITION_CYCLE
                {
                    Err(SequencerSpecError::InvalidConditionRatio { hit_on, cycle_len })
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }

    pub fn code(self) -> String {
        match self {
            Self::Always => "always".to_string(),
            Self::Percent { permille } => format!("pct:{permille}"),
            Self::Ratio { hit_on, cycle_len } => format!("ratio:{hit_on}:{cycle_len}"),
            Self::NotRatio { hit_on, cycle_len } => format!("not_ratio:{hit_on}:{cycle_len}"),
            Self::FirstLoopOnly => "first_loop".to_string(),
            Self::NotFirstLoop => "not_first_loop".to_string(),
            Self::PreviousFired => "prev".to_string(),
            Self::NotPreviousFired => "not_prev".to_string(),
            Self::NeighborFired { neighbor_lane_id } => format!("nei:{neighbor_lane_id}"),
            Self::NotNeighborFired { neighbor_lane_id } => format!("not_nei:{neighbor_lane_id}"),
            Self::FillModeOnly => "fill".to_string(),
            Self::NotFillMode => "not_fill".to_string(),
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, SequencerSpecError> {
        let trimmed = raw.trim();
        if trimmed == "always" {
            return Ok(Self::Always);
        }
        if trimmed == "first_loop" {
            return Ok(Self::FirstLoopOnly);
        }
        if trimmed == "not_first_loop" {
            return Ok(Self::NotFirstLoop);
        }
        if trimmed == "prev" {
            return Ok(Self::PreviousFired);
        }
        if trimmed == "not_prev" {
            return Ok(Self::NotPreviousFired);
        }
        if trimmed == "fill" {
            return Ok(Self::FillModeOnly);
        }
        if trimmed == "not_fill" {
            return Ok(Self::NotFillMode);
        }
        if let Some(rest) = trimmed.strip_prefix("pct:") {
            let permille =
                rest.parse::<u16>()
                    .map_err(|_| SequencerSpecError::CodecInvalidValue {
                        field: "condition".to_string(),
                        value: trimmed.to_string(),
                    })?;
            return Ok(Self::Percent { permille });
        }
        if let Some(rest) = trimmed.strip_prefix("ratio:") {
            let (hit_on, cycle_len) = parse_ratio_pair(rest, trimmed)?;
            return Ok(Self::Ratio { hit_on, cycle_len });
        }
        if let Some(rest) = trimmed.strip_prefix("not_ratio:") {
            let (hit_on, cycle_len) = parse_ratio_pair(rest, trimmed)?;
            return Ok(Self::NotRatio { hit_on, cycle_len });
        }
        if let Some(rest) = trimmed.strip_prefix("nei:") {
            let neighbor_lane_id =
                rest.parse::<u32>()
                    .map_err(|_| SequencerSpecError::CodecInvalidValue {
                        field: "condition".to_string(),
                        value: trimmed.to_string(),
                    })?;
            return Ok(Self::NeighborFired { neighbor_lane_id });
        }
        if let Some(rest) = trimmed.strip_prefix("not_nei:") {
            let neighbor_lane_id =
                rest.parse::<u32>()
                    .map_err(|_| SequencerSpecError::CodecInvalidValue {
                        field: "condition".to_string(),
                        value: trimmed.to_string(),
                    })?;
            return Ok(Self::NotNeighborFired { neighbor_lane_id });
        }
        Err(SequencerSpecError::CodecInvalidValue {
            field: "condition".to_string(),
            value: trimmed.to_string(),
        })
    }

    pub fn display_zh(self) -> String {
        match self {
            Self::Always => "始终触发".to_string(),
            Self::Percent { permille } => format!("触发概率 {:.1}%", f64::from(permille) / 10.0),
            Self::Ratio { hit_on, cycle_len } => format!("条件循环 {hit_on}:{cycle_len}"),
            Self::NotRatio { hit_on, cycle_len } => format!("反条件循环 !{hit_on}:{cycle_len}"),
            Self::FirstLoopOnly => "仅首轮触发".to_string(),
            Self::NotFirstLoop => "非首轮触发".to_string(),
            Self::PreviousFired => "依赖上一步触发".to_string(),
            Self::NotPreviousFired => "依赖上一步未触发".to_string(),
            Self::NeighborFired { neighbor_lane_id } => {
                format!("依赖邻轨 {neighbor_lane_id} 触发")
            }
            Self::NotNeighborFired { neighbor_lane_id } => {
                format!("依赖邻轨 {neighbor_lane_id} 未触发")
            }
            Self::FillModeOnly => "仅填充模式触发".to_string(),
            Self::NotFillMode => "非填充模式触发".to_string(),
        }
    }
}

fn parse_ratio_pair(rest: &str, original: &str) -> Result<(u8, u8), SequencerSpecError> {
    let mut parts = rest.split(':');
    let hit_str = parts
        .next()
        .ok_or_else(|| SequencerSpecError::CodecInvalidValue {
            field: "condition".to_string(),
            value: original.to_string(),
        })?;
    let cycle_str = parts
        .next()
        .ok_or_else(|| SequencerSpecError::CodecInvalidValue {
            field: "condition".to_string(),
            value: original.to_string(),
        })?;
    if parts.next().is_some() {
        return Err(SequencerSpecError::CodecInvalidValue {
            field: "condition".to_string(),
            value: original.to_string(),
        });
    }
    let hit_on = hit_str
        .parse::<u8>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: "condition".to_string(),
            value: original.to_string(),
        })?;
    let cycle_len = cycle_str
        .parse::<u8>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: "condition".to_string(),
            value: original.to_string(),
        })?;
    Ok((hit_on, cycle_len))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConditionGroupMode {
    All,
    Any,
    Xor,
}

impl ConditionGroupMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Any => "any",
            Self::Xor => "xor",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, SequencerSpecError> {
        match raw.trim() {
            "all" => Ok(Self::All),
            "any" => Ok(Self::Any),
            "xor" => Ok(Self::Xor),
            other => Err(SequencerSpecError::CodecInvalidValue {
                field: "condition_group_mode".to_string(),
                value: other.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionEvalContext {
    pub master_seed: u64,
    pub lane_id: u32,
    pub cycle_index: u32,
    pub step_index: u8,
    pub prev_step_fired: bool,
    pub neighbor_fired_map: BTreeMap<u32, bool>,
    pub fill_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionEvalOutcome {
    pub fired: bool,
    pub roll_permille: Option<u16>,
    pub reason_zh: String,
    pub skipped_by_probability: bool,
    pub skipped_by_condition: bool,
}

pub fn evaluate_single_condition(
    condition: TrigCondition,
    ctx: &ConditionEvalContext,
    salt: u64,
) -> ConditionEvalOutcome {
    match condition {
        TrigCondition::Always => ConditionEvalOutcome {
            fired: true,
            roll_permille: None,
            reason_zh: "始终触发条件通过".to_string(),
            skipped_by_probability: false,
            skipped_by_condition: false,
        },
        TrigCondition::Percent { permille } => {
            if permille == 0 {
                return ConditionEvalOutcome {
                    fired: false,
                    roll_permille: Some(MAX_PERMILLE),
                    reason_zh: "概率为 0%，确定性跳过".to_string(),
                    skipped_by_probability: true,
                    skipped_by_condition: false,
                };
            }
            if permille >= MAX_PERMILLE {
                return ConditionEvalOutcome {
                    fired: true,
                    roll_permille: Some(0),
                    reason_zh: "概率为 100%，确定性触发".to_string(),
                    skipped_by_probability: false,
                    skipped_by_condition: false,
                };
            }
            let mut rng = SplitMix64Rng::from_context(
                ctx.master_seed,
                ctx.lane_id,
                ctx.cycle_index,
                ctx.step_index,
                salt,
            );
            let roll = (rng.next_u64() % u64::from(MAX_PERMILLE)) as u16;
            let fired = roll < permille;
            ConditionEvalOutcome {
                fired,
                roll_permille: Some(roll),
                reason_zh: if fired {
                    format!("概率抽样 {roll} < 阈值 {permille}，触发")
                } else {
                    format!("概率抽样 {roll} >= 阈值 {permille}，跳过")
                },
                skipped_by_probability: !fired,
                skipped_by_condition: false,
            }
        }
        TrigCondition::Ratio { hit_on, cycle_len } => {
            let phase = ((ctx.cycle_index.saturating_sub(1)) % u32::from(cycle_len.max(1))) + 1;
            let fired = phase == u32::from(hit_on);
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    format!("条件循环 {hit_on}:{cycle_len} 命中第 {phase} 轮")
                } else {
                    format!("条件循环 {hit_on}:{cycle_len} 当前为第 {phase} 轮，跳过")
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::NotRatio { hit_on, cycle_len } => {
            let phase = ((ctx.cycle_index.saturating_sub(1)) % u32::from(cycle_len.max(1))) + 1;
            let fired = phase != u32::from(hit_on);
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    format!("反条件循环 !{hit_on}:{cycle_len} 当前第 {phase} 轮，触发")
                } else {
                    format!("反条件循环 !{hit_on}:{cycle_len} 避开第 {phase} 轮，跳过")
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::FirstLoopOnly => {
            let fired = ctx.cycle_index == 1;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    "首轮条件命中，触发".to_string()
                } else {
                    format!("仅首轮触发，当前第 {} 轮，跳过", ctx.cycle_index)
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::NotFirstLoop => {
            let fired = ctx.cycle_index > 1;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    format!("非首轮条件命中（第 {} 轮），触发", ctx.cycle_index)
                } else {
                    "首轮跳过（!1ST）".to_string()
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::PreviousFired => {
            let fired = ctx.prev_step_fired;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    "上一步已触发，级联触发".to_string()
                } else {
                    "上一步未触发，跳过".to_string()
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::NotPreviousFired => {
            let fired = !ctx.prev_step_fired;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    "上一步未触发，反级联触发".to_string()
                } else {
                    "上一步已触发，避让跳过".to_string()
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::NeighborFired { neighbor_lane_id } => {
            let nei = ctx
                .neighbor_fired_map
                .get(&neighbor_lane_id)
                .copied()
                .unwrap_or(false);
            ConditionEvalOutcome {
                fired: nei,
                roll_permille: None,
                reason_zh: if nei {
                    format!("邻轨 {neighbor_lane_id} 已触发，跟随触发")
                } else {
                    format!("邻轨 {neighbor_lane_id} 未触发，跳过")
                },
                skipped_by_probability: false,
                skipped_by_condition: !nei,
            }
        }
        TrigCondition::NotNeighborFired { neighbor_lane_id } => {
            let nei = ctx
                .neighbor_fired_map
                .get(&neighbor_lane_id)
                .copied()
                .unwrap_or(false);
            let fired = !nei;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    format!("邻轨 {neighbor_lane_id} 未触发，补位触发")
                } else {
                    format!("邻轨 {neighbor_lane_id} 已触发，避让跳过")
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::FillModeOnly => {
            let fired = ctx.fill_active;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    "填充模式激活，触发".to_string()
                } else {
                    "填充模式未激活，跳过".to_string()
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
        TrigCondition::NotFillMode => {
            let fired = !ctx.fill_active;
            ConditionEvalOutcome {
                fired,
                roll_permille: None,
                reason_zh: if fired {
                    "非填充模式，触发".to_string()
                } else {
                    "填充模式激活，静音避让".to_string()
                },
                skipped_by_probability: false,
                skipped_by_condition: !fired,
            }
        }
    }
}

pub fn evaluate_condition_set(
    primary: TrigCondition,
    extras: &[TrigCondition],
    group_mode: ConditionGroupMode,
    probability_override_permille: Option<u16>,
    ctx: &ConditionEvalContext,
) -> ConditionEvalOutcome {
    let mut outcomes = Vec::with_capacity(1 + extras.len());
    outcomes.push(evaluate_single_condition(primary, ctx, 0x101));
    for (idx, cond) in extras.iter().enumerate() {
        let salt = 0x200_u64.saturating_add(idx as u64);
        outcomes.push(evaluate_single_condition(*cond, ctx, salt));
    }
    let fired_count = outcomes.iter().filter(|o| o.fired).count();
    let base_fired = match group_mode {
        ConditionGroupMode::All => fired_count == outcomes.len(),
        ConditionGroupMode::Any => fired_count > 0,
        ConditionGroupMode::Xor => fired_count % 2 == 1,
    };
    let roll_permille = outcomes.iter().find_map(|o| o.roll_permille);
    let skipped_by_probability = !base_fired && outcomes.iter().any(|o| o.skipped_by_probability);
    let skipped_by_condition = !base_fired && !skipped_by_probability;

    if !base_fired {
        let first_failed_reason = outcomes
            .iter()
            .find(|o| !o.fired)
            .map(|o| o.reason_zh.clone())
            .unwrap_or_else(|| "组合条件未满足，跳过".to_string());
        return ConditionEvalOutcome {
            fired: false,
            roll_permille,
            reason_zh: first_failed_reason,
            skipped_by_probability,
            skipped_by_condition,
        };
    }

    if let Some(override_p) = probability_override_permille {
        let prob_out = evaluate_single_condition(
            TrigCondition::Percent {
                permille: override_p,
            },
            ctx,
            0x777,
        );
        if !prob_out.fired {
            return ConditionEvalOutcome {
                fired: false,
                roll_permille: prob_out.roll_permille,
                reason_zh: format!("附加独立概率拦截：{}", prob_out.reason_zh),
                skipped_by_probability: true,
                skipped_by_condition: false,
            };
        }
        return ConditionEvalOutcome {
            fired: true,
            roll_permille: prob_out.roll_permille,
            reason_zh: format!("组合条件与附加概率通过：{}", prob_out.reason_zh),
            skipped_by_probability: false,
            skipped_by_condition: false,
        };
    }

    ConditionEvalOutcome {
        fired: true,
        roll_permille,
        reason_zh: outcomes
            .first()
            .map(|o| o.reason_zh.clone())
            .unwrap_or_else(|| "触发条件通过".to_string()),
        skipped_by_probability: false,
        skipped_by_condition: false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RatchetSlopeCurve {
    Flat,
    LinearRampUp,
    LinearRampDown,
    ExponentialAccent,
    LogarithmicFade,
    TriangleArch,
    AlternatingAccent,
}

impl RatchetSlopeCurve {
    pub fn code(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::LinearRampUp => "linear_up",
            Self::LinearRampDown => "linear_down",
            Self::ExponentialAccent => "exp_accent",
            Self::LogarithmicFade => "log_fade",
            Self::TriangleArch => "triangle",
            Self::AlternatingAccent => "alternating",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, SequencerSpecError> {
        match raw.trim() {
            "flat" => Ok(Self::Flat),
            "linear_up" => Ok(Self::LinearRampUp),
            "linear_down" => Ok(Self::LinearRampDown),
            "exp_accent" => Ok(Self::ExponentialAccent),
            "log_fade" => Ok(Self::LogarithmicFade),
            "triangle" => Ok(Self::TriangleArch),
            "alternating" => Ok(Self::AlternatingAccent),
            other => Err(SequencerSpecError::CodecInvalidValue {
                field: "ratchet_slope".to_string(),
                value: other.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RatchetTimingCurve {
    Even,
    Accelerando,
    Ritardando,
    SwingPaired,
    BurstFront,
}

impl RatchetTimingCurve {
    pub fn code(self) -> &'static str {
        match self {
            Self::Even => "even",
            Self::Accelerando => "accel",
            Self::Ritardando => "ritard",
            Self::SwingPaired => "swing_paired",
            Self::BurstFront => "burst_front",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, SequencerSpecError> {
        match raw.trim() {
            "even" => Ok(Self::Even),
            "accel" => Ok(Self::Accelerando),
            "ritard" => Ok(Self::Ritardando),
            "swing_paired" => Ok(Self::SwingPaired),
            "burst_front" => Ok(Self::BurstFront),
            other => Err(SequencerSpecError::CodecInvalidValue {
                field: "ratchet_timing".to_string(),
                value: other.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatchetConfig {
    pub subdivisions: u8,
    pub velocity_slope: RatchetSlopeCurve,
    pub end_velocity_ratio_permille: u16,
    pub gate_ratio_permille: u16,
    pub timing_curve: RatchetTimingCurve,
    pub timing_skew_permille: u16,
    pub pitch_step_semitones: i8,
    pub sub_probability_permille: u16,
    pub preserve_first_hit: bool,
}

impl Default for RatchetConfig {
    fn default() -> Self {
        Self {
            subdivisions: 1,
            velocity_slope: RatchetSlopeCurve::Flat,
            end_velocity_ratio_permille: 1000,
            gate_ratio_permille: 800,
            timing_curve: RatchetTimingCurve::Even,
            timing_skew_permille: 500,
            pitch_step_semitones: 0,
            sub_probability_permille: 1000,
            preserve_first_hit: true,
        }
    }
}

impl RatchetConfig {
    pub fn validate(&self, lane_id: u32, step_index: u8) -> Result<(), SequencerSpecError> {
        if self.subdivisions == 0 || self.subdivisions > MAX_RATCHET_SUBDIVISIONS {
            return Err(SequencerSpecError::InvalidRatchetSubdivisions {
                actual: self.subdivisions,
            });
        }
        if self.end_velocity_ratio_permille > 2000 {
            return Err(SequencerSpecError::InvalidProbabilityPermille {
                lane_id,
                step_index,
                actual: self.end_velocity_ratio_permille,
            });
        }
        if self.gate_ratio_permille < MIN_GATE_PERMILLE
            || self.gate_ratio_permille > MAX_GATE_PERMILLE
        {
            return Err(SequencerSpecError::InvalidGatePermille {
                lane_id,
                step_index,
                actual: self.gate_ratio_permille,
            });
        }
        if self.timing_skew_permille > MAX_PERMILLE {
            return Err(SequencerSpecError::InvalidRatchetSkew {
                actual: self.timing_skew_permille,
            });
        }
        if self.pitch_step_semitones < -MAX_PITCH_STEP_ABS
            || self.pitch_step_semitones > MAX_PITCH_STEP_ABS
        {
            return Err(SequencerSpecError::InvalidRatchetPitchStep {
                actual: self.pitch_step_semitones,
            });
        }
        if self.sub_probability_permille > MAX_PERMILLE {
            return Err(SequencerSpecError::InvalidProbabilityPermille {
                lane_id,
                step_index,
                actual: self.sub_probability_permille,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatchetHit {
    pub ratchet_index: u8,
    pub ratchet_total: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub note: u8,
}

fn evaluate_slope_factor_permille(curve: RatchetSlopeCurve, index: u8, total: u8) -> u16 {
    if total <= 1 {
        return 1000;
    }
    let idx = f64::from(index);
    let denom = f64::from(total - 1);
    let t = (idx / denom).clamp(0.0, 1.0);
    let val = match curve {
        RatchetSlopeCurve::Flat => 1.0,
        RatchetSlopeCurve::LinearRampUp => t,
        RatchetSlopeCurve::LinearRampDown => 1.0 - t,
        RatchetSlopeCurve::ExponentialAccent => t * t,
        RatchetSlopeCurve::LogarithmicFade => 1.0 - t.sqrt(),
        RatchetSlopeCurve::TriangleArch => {
            if t <= 0.5 {
                t * 2.0
            } else {
                (1.0 - t) * 2.0
            }
        }
        RatchetSlopeCurve::AlternatingAccent => {
            if index % 2 == 0 {
                1.0
            } else {
                0.35
            }
        }
    };
    (val * 1000.0).round().clamp(0.0, 1000.0) as u16
}

fn compute_ratchet_boundaries(
    start_tick: u64,
    step_span_ticks: u64,
    subdivisions: u8,
    timing_curve: RatchetTimingCurve,
    skew_permille: u16,
) -> Vec<u64> {
    let n = subdivisions.max(1) as usize;
    let span = step_span_ticks.max(n as u64);
    let mut weights = Vec::with_capacity(n);
    let skew = (f64::from(skew_permille.clamp(0, 1000)) - 500.0) / 500.0;
    for i in 0..n {
        let t = if n <= 1 {
            0.0
        } else {
            (i as f64) / ((n - 1) as f64)
        };
        let w = match timing_curve {
            RatchetTimingCurve::Even => 1.0,
            RatchetTimingCurve::Accelerando => {
                let factor = 0.45 + 0.55 * skew.abs();
                (1.0 - factor * t).max(0.25)
            }
            RatchetTimingCurve::Ritardando => {
                let factor = 0.45 + 0.55 * skew.abs();
                0.45 + factor * t
            }
            RatchetTimingCurve::SwingPaired => {
                let ratio = 0.5 + 0.18 * skew.max(-1.0).min(1.0);
                if i % 2 == 0 {
                    ratio * 2.0
                } else {
                    (1.0 - ratio) * 2.0
                }
            }
            RatchetTimingCurve::BurstFront => {
                if i == 0 {
                    0.55
                } else if i + 1 == n {
                    1.65
                } else {
                    0.95
                }
            }
        };
        weights.push(w.max(0.1));
    }
    let total_weight: f64 = weights.iter().sum();
    let mut boundaries = Vec::with_capacity(n + 1);
    boundaries.push(start_tick);
    let mut acc_weight = 0.0;
    for (idx, w) in weights.iter().enumerate() {
        acc_weight += *w;
        if idx + 1 == n {
            boundaries.push(start_tick.saturating_add(span));
        } else {
            let frac = (acc_weight / total_weight).clamp(0.0, 1.0);
            let mut offset = (frac * (span as f64)).round() as u64;
            let prev = boundaries[idx].saturating_sub(start_tick);
            let min_next = prev.saturating_add(1);
            let max_next = span.saturating_sub((n - idx - 1) as u64);
            if offset < min_next {
                offset = min_next;
            }
            if offset > max_next {
                offset = max_next;
            }
            boundaries.push(start_tick.saturating_add(offset));
        }
    }
    boundaries
}

pub fn expand_ratchet_hits(
    config: &RatchetConfig,
    base_note: u8,
    base_velocity: u8,
    start_tick: u64,
    step_span_ticks: u64,
    master_seed: u64,
    lane_id: u32,
    cycle_index: u32,
    step_index: u8,
) -> Vec<RatchetHit> {
    let total = config.subdivisions.max(1);
    if total == 1 {
        let gate_ticks = ((u128::from(step_span_ticks.max(1))
            * u128::from(
                config
                    .gate_ratio_permille
                    .clamp(MIN_GATE_PERMILLE, MAX_GATE_PERMILLE),
            ))
            + 500)
            / 1000;
        return vec![RatchetHit {
            ratchet_index: 0,
            ratchet_total: 1,
            start_tick,
            duration_ticks: u64::try_from(gate_ticks.max(1)).unwrap_or(1),
            velocity: base_velocity.clamp(1, MAX_MIDI_VELOCITY),
            note: base_note.min(MAX_MIDI_NOTE),
        }];
    }

    let boundaries = compute_ratchet_boundaries(
        start_tick,
        step_span_ticks,
        total,
        config.timing_curve,
        config.timing_skew_permille,
    );
    let mut hits = Vec::with_capacity(total as usize);
    let start_ratio = 1000_i32;
    let end_ratio = i32::from(config.end_velocity_ratio_permille);

    for idx in 0..total {
        if !(config.preserve_first_hit && idx == 0)
            && config.sub_probability_permille < MAX_PERMILLE
        {
            let mut rng = SplitMix64Rng::from_context(
                master_seed,
                lane_id,
                cycle_index,
                step_index,
                0x900_u64.saturating_add(u64::from(idx)),
            );
            let roll = (rng.next_u64() % u64::from(MAX_PERMILLE)) as u16;
            if roll >= config.sub_probability_permille {
                continue;
            }
        }
        let seg_start = boundaries[idx as usize];
        let seg_end = boundaries[(idx + 1) as usize];
        let seg_len = seg_end.saturating_sub(seg_start).max(1);
        let dur_u128 = ((u128::from(seg_len)
            * u128::from(
                config
                    .gate_ratio_permille
                    .clamp(MIN_GATE_PERMILLE, MAX_GATE_PERMILLE),
            ))
            + 500)
            / 1000;
        let duration_ticks = u64::try_from(dur_u128.max(1)).unwrap_or(1);

        let curve_factor = i32::from(evaluate_slope_factor_permille(
            config.velocity_slope,
            idx,
            total,
        ));
        let vel_ratio = match config.velocity_slope {
            RatchetSlopeCurve::Flat => start_ratio,
            RatchetSlopeCurve::LinearRampUp | RatchetSlopeCurve::ExponentialAccent => {
                start_ratio + ((end_ratio - start_ratio) * curve_factor) / 1000
            }
            RatchetSlopeCurve::LinearRampDown | RatchetSlopeCurve::LogarithmicFade => {
                end_ratio + ((start_ratio - end_ratio) * curve_factor) / 1000
            }
            RatchetSlopeCurve::TriangleArch => {
                let min_ratio = start_ratio.min(end_ratio);
                let max_ratio = start_ratio.max(end_ratio);
                min_ratio + ((max_ratio - min_ratio) * curve_factor) / 1000
            }
            RatchetSlopeCurve::AlternatingAccent => {
                if idx % 2 == 0 {
                    start_ratio
                } else {
                    end_ratio
                }
            }
        };
        let vel_scaled = (i32::from(base_velocity) * vel_ratio + 500) / 1000;
        let velocity = vel_scaled.clamp(1, i32::from(MAX_MIDI_VELOCITY)) as u8;

        let pitch_delta = i32::from(config.pitch_step_semitones) * i32::from(idx);
        let note = (i32::from(base_note) + pitch_delta).clamp(0, i32::from(MAX_MIDI_NOTE)) as u8;

        hits.push(RatchetHit {
            ratchet_index: idx,
            ratchet_total: total,
            start_tick: seg_start,
            duration_ticks,
            velocity,
            note,
        });
    }
    hits
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepSpec {
    pub step_index: u8,
    pub active: bool,
    pub note: Option<u8>,
    pub velocity: Option<u8>,
    pub gate_permille: u16,
    pub micro_offset_ticks: i64,
    pub condition: TrigCondition,
    pub extra_conditions: Vec<TrigCondition>,
    pub condition_group_mode: ConditionGroupMode,
    pub ratchet: RatchetConfig,
    pub accent_offset: i16,
    pub velocity_jitter: u8,
    pub timing_jitter_ticks: u16,
    pub probability_override_permille: Option<u16>,
    pub tie_to_next: bool,
    pub mute_locked: bool,
    pub tag: String,
}

impl StepSpec {
    pub fn new(step_index: u8) -> Self {
        Self {
            step_index,
            active: true,
            note: None,
            velocity: None,
            gate_permille: 800,
            micro_offset_ticks: 0,
            condition: TrigCondition::Always,
            extra_conditions: Vec::new(),
            condition_group_mode: ConditionGroupMode::All,
            ratchet: RatchetConfig::default(),
            accent_offset: 0,
            velocity_jitter: 0,
            timing_jitter_ticks: 0,
            probability_override_permille: None,
            tie_to_next: false,
            mute_locked: false,
            tag: String::new(),
        }
    }

    pub fn validate(&self, lane_id: u32, length_steps: u8) -> Result<(), SequencerSpecError> {
        if self.step_index >= length_steps {
            return Err(SequencerSpecError::StepIndexOutOfRange {
                lane_id,
                step_index: self.step_index,
                length_steps,
            });
        }
        if let Some(n) = self.note
            && n > MAX_MIDI_NOTE
        {
            return Err(SequencerSpecError::InvalidMidiNote { lane_id, actual: n });
        }
        if let Some(v) = self.velocity
            && v > MAX_MIDI_VELOCITY
        {
            return Err(SequencerSpecError::InvalidMidiVelocity { lane_id, actual: v });
        }
        if self.gate_permille < MIN_GATE_PERMILLE || self.gate_permille > MAX_GATE_PERMILLE {
            return Err(SequencerSpecError::InvalidGatePermille {
                lane_id,
                step_index: self.step_index,
                actual: self.gate_permille,
            });
        }
        if self.micro_offset_ticks < -MAX_MICRO_OFFSET_TICKS
            || self.micro_offset_ticks > MAX_MICRO_OFFSET_TICKS
        {
            return Err(SequencerSpecError::InvalidMicroOffset {
                lane_id,
                step_index: self.step_index,
                actual: self.micro_offset_ticks,
            });
        }
        self.condition.validate(lane_id, self.step_index)?;
        for extra in &self.extra_conditions {
            extra.validate(lane_id, self.step_index)?;
        }
        if let Some(prob) = self.probability_override_permille
            && prob > MAX_PERMILLE
        {
            return Err(SequencerSpecError::InvalidProbabilityPermille {
                lane_id,
                step_index: self.step_index,
                actual: prob,
            });
        }
        self.ratchet.validate(lane_id, self.step_index)?;
        if self.accent_offset < -MAX_ACCENT_OFFSET_ABS || self.accent_offset > MAX_ACCENT_OFFSET_ABS
        {
            return Err(SequencerSpecError::InvalidAccentOffset {
                actual: self.accent_offset,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneSpec {
    pub lane_id: u32,
    pub name: String,
    pub channel: u8,
    pub default_note: u8,
    pub default_velocity: u8,
    pub muted: bool,
    pub solo: bool,
    pub clock: LaneClockConfig,
    pub lane_seed: u64,
    pub accent_every: u8,
    pub accent_boost: i16,
    pub steps: BTreeMap<u8, StepSpec>,
}

impl LaneSpec {
    pub fn new(lane_id: u32, name: &str, channel: u8, default_note: u8) -> Self {
        Self {
            lane_id,
            name: name.to_string(),
            channel,
            default_note,
            default_velocity: 100,
            muted: false,
            solo: false,
            clock: LaneClockConfig::default(),
            lane_seed: u64::from(lane_id).wrapping_mul(0x517cc1b727220a95),
            accent_every: 0,
            accent_boost: 0,
            steps: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), SequencerSpecError> {
        if self.name.trim().is_empty() {
            return Err(SequencerSpecError::EmptyLaneName {
                lane_id: self.lane_id,
            });
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(SequencerSpecError::InvalidMidiChannel {
                lane_id: self.lane_id,
                actual: self.channel,
            });
        }
        if self.default_note > MAX_MIDI_NOTE {
            return Err(SequencerSpecError::InvalidMidiNote {
                lane_id: self.lane_id,
                actual: self.default_note,
            });
        }
        if self.default_velocity > MAX_MIDI_VELOCITY {
            return Err(SequencerSpecError::InvalidMidiVelocity {
                lane_id: self.lane_id,
                actual: self.default_velocity,
            });
        }
        self.clock.validate(self.lane_id)?;
        if self.accent_boost < -MAX_ACCENT_OFFSET_ABS || self.accent_boost > MAX_ACCENT_OFFSET_ABS {
            return Err(SequencerSpecError::InvalidAccentOffset {
                actual: self.accent_boost,
            });
        }
        for (key, step) in &self.steps {
            if *key != step.step_index {
                return Err(SequencerSpecError::StepIndexOutOfRange {
                    lane_id: self.lane_id,
                    step_index: step.step_index,
                    length_steps: self.clock.length_steps,
                });
            }
            step.validate(self.lane_id, self.clock.length_steps)?;
        }
        Ok(())
    }

    pub fn apply_euclidean_steps(
        &mut self,
        pulses: u8,
        rotation: i16,
        condition: TrigCondition,
    ) -> Result<usize, SequencerSpecError> {
        let pattern = build_euclidean_pattern(self.clock.length_steps, pulses, rotation)?;
        self.steps.clear();
        for idx in &pattern {
            let mut step = StepSpec::new(*idx);
            step.condition = condition;
            self.steps.insert(*idx, step);
        }
        Ok(pattern.len())
    }
}

pub fn build_euclidean_pattern(
    steps: u8,
    pulses: u8,
    rotation: i16,
) -> Result<BTreeSet<u8>, SequencerSpecError> {
    if steps == 0 || steps > MAX_STEPS_PER_LANE || pulses > steps {
        return Err(SequencerSpecError::InvalidEuclideanArgs { steps, pulses });
    }
    let mut set = BTreeSet::new();
    if pulses == 0 {
        return Ok(set);
    }
    let s = i32::from(steps);
    let p = i32::from(pulses);
    let rot = i32::from(rotation).rem_euclid(s);
    let mut prev_bucket = -1_i32;
    for i in 0..s {
        let bucket = (i * p) / s;
        if bucket != prev_bucket || (i == 0 && p > 0) {
            let rotated = (i + rot).rem_euclid(s) as u8;
            set.insert(rotated);
            prev_bucket = bucket;
        }
    }
    let mut candidate = 0_u8;
    while (set.len() as u8) < pulses && candidate < steps {
        set.insert(candidate);
        candidate += 1;
    }
    Ok(set)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneCursorState {
    pub local_pos: u8,
    pub cycle_index: u32,
    pub moving_forward: bool,
    pub last_resolved_step: u8,
    pub prev_step_fired: bool,
    pub total_steps_processed: u64,
}

impl LaneCursorState {
    pub fn new(clock: &LaneClockConfig) -> Self {
        let start = clock.start_offset.min(clock.length_steps.saturating_sub(1));
        Self {
            local_pos: start,
            cycle_index: 1,
            moving_forward: true,
            last_resolved_step: start,
            prev_step_fired: false,
            total_steps_processed: 0,
        }
    }
}

pub fn apply_rotation(index: u8, length_steps: u8, rotation_steps: i16) -> u8 {
    let len = i32::from(length_steps.max(1));
    let raw = i32::from(index) + i32::from(rotation_steps);
    raw.rem_euclid(len) as u8
}

pub fn advance_lane_cursor(
    cursor: &mut LaneCursorState,
    clock: &LaneClockConfig,
    master_seed: u64,
    lane_id: u32,
) -> u8 {
    let len = clock.length_steps.max(1);
    if len == 1 {
        let resolved = 0;
        cursor.last_resolved_step = resolved;
        cursor.total_steps_processed = cursor.total_steps_processed.saturating_add(1);
        cursor.cycle_index = cursor.cycle_index.saturating_add(1);
        return resolved;
    }

    let current_step = match clock.direction {
        PlayDirection::Forward => {
            let step = apply_rotation(cursor.local_pos, len, clock.rotation_steps);
            let next = cursor.local_pos + 1;
            if next >= len {
                cursor.local_pos = 0;
                cursor.cycle_index = cursor.cycle_index.saturating_add(1);
            } else {
                cursor.local_pos = next;
            }
            step
        }
        PlayDirection::Backward => {
            let raw_idx = len.saturating_sub(1).saturating_sub(cursor.local_pos);
            let step = apply_rotation(raw_idx, len, clock.rotation_steps);
            let next = cursor.local_pos + 1;
            if next >= len {
                cursor.local_pos = 0;
                cursor.cycle_index = cursor.cycle_index.saturating_add(1);
            } else {
                cursor.local_pos = next;
            }
            step
        }
        PlayDirection::PingPongInclusive => {
            let step = apply_rotation(cursor.local_pos, len, clock.rotation_steps);
            if cursor.moving_forward {
                if cursor.local_pos + 1 >= len {
                    cursor.moving_forward = false;
                } else {
                    cursor.local_pos += 1;
                }
            } else if cursor.local_pos == 0 {
                cursor.moving_forward = true;
                cursor.cycle_index = cursor.cycle_index.saturating_add(1);
            } else {
                cursor.local_pos -= 1;
            }
            step
        }
        PlayDirection::PingPongExclusive => {
            let step = apply_rotation(cursor.local_pos, len, clock.rotation_steps);
            if cursor.moving_forward {
                if cursor.local_pos + 1 >= len {
                    cursor.moving_forward = false;
                    cursor.local_pos = len.saturating_sub(2);
                } else {
                    cursor.local_pos += 1;
                }
            } else if cursor.local_pos == 0 {
                cursor.moving_forward = true;
                cursor.local_pos = 1.min(len - 1);
                cursor.cycle_index = cursor.cycle_index.saturating_add(1);
            } else {
                cursor.local_pos -= 1;
            }
            step
        }
        PlayDirection::RandomWalk => {
            let mut rng = SplitMix64Rng::from_context(
                master_seed,
                lane_id,
                cursor.cycle_index,
                cursor.local_pos,
                0x505_u64.saturating_add(cursor.total_steps_processed),
            );
            let picked = (rng.next_u64() % u64::from(len)) as u8;
            let step = apply_rotation(picked, len, clock.rotation_steps);
            let next_pos = cursor.local_pos + 1;
            if next_pos >= len {
                cursor.local_pos = 0;
                cursor.cycle_index = cursor.cycle_index.saturating_add(1);
            } else {
                cursor.local_pos = next_pos;
            }
            step
        }
        PlayDirection::BrownianDrift => {
            let step = apply_rotation(cursor.local_pos, len, clock.rotation_steps);
            let mut rng = SplitMix64Rng::from_context(
                master_seed,
                lane_id,
                cursor.cycle_index,
                cursor.local_pos,
                0x606_u64.saturating_add(cursor.total_steps_processed),
            );
            let delta = (rng.next_u64() % 3) as i16 - 1;
            let next = (i32::from(cursor.local_pos) + i32::from(delta)).rem_euclid(i32::from(len));
            cursor.local_pos = next as u8;
            if cursor.total_steps_processed > 0
                && (cursor.total_steps_processed + 1).is_multiple_of(u64::from(len))
            {
                cursor.cycle_index = cursor.cycle_index.saturating_add(1);
            }
            step
        }
    };

    cursor.last_resolved_step = current_step;
    cursor.total_steps_processed = cursor.total_steps_processed.saturating_add(1);
    current_step
}

pub fn compute_swing_offset_ticks(
    logical_step_counter: u64,
    step_span_ticks: u64,
    swing_permille: u16,
) -> i64 {
    if !logical_step_counter.is_multiple_of(2) {
        let clamped = swing_permille.clamp(MIN_SWING_PERMILLE, MAX_SWING_PERMILLE);
        let delta_permille = i128::from(clamped) - 500_i128;
        let offset = (i128::from(step_span_ticks) * delta_permille * 2) / 1000_i128;
        offset.clamp(
            i128::from(-MAX_MICRO_OFFSET_TICKS),
            i128::from(MAX_MICRO_OFFSET_TICKS),
        ) as i64
    } else {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequencerPatternSpec {
    pub pattern_id: u32,
    pub name: String,
    pub ppq: u64,
    pub master_seed: u64,
    pub beats_per_bar: u8,
    pub default_fill_active: bool,
    pub global_transpose: i8,
    pub global_swing_permille: u16,
    pub lanes: BTreeMap<u32, LaneSpec>,
}

impl SequencerPatternSpec {
    pub fn new(pattern_id: u32, name: &str) -> Self {
        Self {
            pattern_id,
            name: name.to_string(),
            ppq: DEFAULT_PPQ,
            master_seed: 0x2027_0101_0099_u64,
            beats_per_bar: 4,
            default_fill_active: false,
            global_transpose: 0,
            global_swing_permille: 500,
            lanes: BTreeMap::new(),
        }
    }

    pub fn add_lane(&mut self, lane: LaneSpec) -> Result<(), SequencerSpecError> {
        if self.lanes.len() >= MAX_LANES {
            return Err(SequencerSpecError::TooManyLanes {
                actual: self.lanes.len() + 1,
                limit: MAX_LANES,
            });
        }
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(SequencerSpecError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        lane.validate()?;
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SequencerSpecError> {
        validate_ppq(self.ppq)?;
        if self.name.trim().is_empty() {
            return Err(SequencerSpecError::EmptyPatternName);
        }
        if self.lanes.len() > MAX_LANES {
            return Err(SequencerSpecError::TooManyLanes {
                actual: self.lanes.len(),
                limit: MAX_LANES,
            });
        }
        if self.global_swing_permille < MIN_SWING_PERMILLE
            || self.global_swing_permille > MAX_SWING_PERMILLE
        {
            return Err(SequencerSpecError::InvalidSwingPermille {
                actual: self.global_swing_permille,
            });
        }
        for (id, lane) in &self.lanes {
            if *id != lane.lane_id {
                return Err(SequencerSpecError::DuplicateLaneId {
                    lane_id: lane.lane_id,
                });
            }
            lane.validate()?;
            for step in lane.steps.values() {
                check_neighbor_reference(self, lane.lane_id, step.condition)?;
                for extra in &step.extra_conditions {
                    check_neighbor_reference(self, lane.lane_id, *extra)?;
                }
            }
        }
        Ok(())
    }

    pub fn bar_ticks(&self) -> Result<u64, SequencerSpecError> {
        validate_ppq(self.ppq)?;
        let beats = u64::from(self.beats_per_bar.max(1));
        self.ppq
            .checked_mul(beats)
            .ok_or_else(|| SequencerSpecError::ArithmeticOverflow {
                context: "计算小节刻度长度".to_string(),
            })
    }

    pub fn polymetric_lcm_steps(&self) -> u128 {
        let mut acc = 1_u128;
        for lane in self.lanes.values() {
            let len = u128::from(lane.clock.length_steps.max(1));
            acc = lcm_u128(acc, len);
        }
        acc
    }
}

fn check_neighbor_reference(
    pattern: &SequencerPatternSpec,
    lane_id: u32,
    cond: TrigCondition,
) -> Result<(), SequencerSpecError> {
    match cond {
        TrigCondition::NeighborFired { neighbor_lane_id }
        | TrigCondition::NotNeighborFired { neighbor_lane_id } => {
            if !pattern.lanes.contains_key(&neighbor_lane_id) {
                return Err(SequencerSpecError::MissingNeighborLane {
                    lane_id,
                    neighbor_lane_id,
                });
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn validate_ppq(ppq: u64) -> Result<(), SequencerSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(SequencerSpecError::InvalidPpq { actual: ppq });
    }
    Ok(())
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

fn lcm_u128(a: u128, b: u128) -> u128 {
    if a == 0 || b == 0 {
        return 0;
    }
    (a / gcd_u128(a, b)).saturating_mul(b)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmittedNoteEvent {
    pub lane_id: u32,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub cycle_index: u32,
    pub step_index: u8,
    pub ratchet_index: u8,
    pub ratchet_total: u8,
    pub tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepEvaluationTrace {
    pub lane_id: u32,
    pub cycle_index: u32,
    pub step_index: u8,
    pub start_tick: u64,
    pub fired: bool,
    pub roll_permille: Option<u16>,
    pub ratchet_emitted: u8,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventCollision {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub lane_a: u32,
    pub lane_b: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequencerRunReport {
    pub bars_simulated: u32,
    pub total_ticks: u64,
    pub events: Vec<EmittedNoteEvent>,
    pub traces: Vec<StepEvaluationTrace>,
    pub per_lane_fired: BTreeMap<u32, u32>,
    pub skipped_by_probability: u32,
    pub skipped_by_condition: u32,
    pub ratchet_subhits_emitted: u32,
    pub collisions: Vec<EventCollision>,
    pub fingerprint_fnv64: u64,
}

pub fn run_pattern_simulation(
    pattern: &SequencerPatternSpec,
    bars: u32,
    fill_active: bool,
) -> Result<SequencerRunReport, SequencerSpecError> {
    pattern.validate()?;
    if bars == 0 || bars > MAX_SIMULATION_BARS {
        return Err(SequencerSpecError::InvalidSimulationBars { actual: bars });
    }
    let bar_len = pattern.bar_ticks()?;
    let total_ticks = bar_len.checked_mul(u64::from(bars)).ok_or_else(|| {
        SequencerSpecError::ArithmeticOverflow {
            context: "计算模拟总刻度".to_string(),
        }
    })?;
    let any_solo = pattern.lanes.values().any(|l| l.solo);

    let mut events = Vec::new();
    let mut traces = Vec::new();
    let mut per_lane_fired = BTreeMap::new();
    let mut skipped_by_probability = 0_u32;
    let mut skipped_by_condition = 0_u32;
    let mut ratchet_subhits_emitted = 0_u32;
    let mut last_fired_by_lane: BTreeMap<u32, bool> = BTreeMap::new();

    let mut lane_ids: Vec<u32> = pattern.lanes.keys().copied().collect();
    lane_ids.sort_unstable();

    for lane_id in &lane_ids {
        let lane = match pattern.lanes.get(lane_id) {
            Some(l) => l,
            None => continue,
        };
        per_lane_fired.insert(*lane_id, 0);
        if lane.muted || (any_solo && !lane.solo) {
            last_fired_by_lane.insert(*lane_id, false);
            continue;
        }
        let step_span = lane.clock.effective_step_ticks(pattern.ppq)?;
        let effective_swing = if lane.clock.swing_permille != 500 {
            lane.clock.swing_permille
        } else {
            pattern.global_swing_permille
        };
        let mut cursor = LaneCursorState::new(&lane.clock);
        let mut logical_step = 0_u64;
        let mut cursor_tick = 0_u64;
        let mut lane_fired_total = 0_u32;

        while cursor_tick < total_ticks {
            let cycle_before = cursor.cycle_index;
            let resolved_step = advance_lane_cursor(
                &mut cursor,
                &lane.clock,
                pattern.master_seed ^ lane.lane_seed,
                lane.lane_id,
            );
            let swing_off = compute_swing_offset_ticks(logical_step, step_span, effective_swing);
            let base_tick = (cursor_tick as i128 + i128::from(swing_off)).max(0) as u64;

            if let Some(step) = lane.steps.get(&resolved_step) {
                if !step.active || step.mute_locked {
                    cursor.prev_step_fired = false;
                    last_fired_by_lane.insert(*lane_id, false);
                    traces.push(StepEvaluationTrace {
                        lane_id: *lane_id,
                        cycle_index: cycle_before,
                        step_index: resolved_step,
                        start_tick: base_tick,
                        fired: false,
                        roll_permille: None,
                        ratchet_emitted: 0,
                        reason_zh: if step.mute_locked {
                            "步进处于锁定静音状态".to_string()
                        } else {
                            "步进未激活".to_string()
                        },
                    });
                } else {
                    let ctx = ConditionEvalContext {
                        master_seed: pattern.master_seed ^ lane.lane_seed,
                        lane_id: lane.lane_id,
                        cycle_index: cycle_before,
                        step_index: resolved_step,
                        prev_step_fired: cursor.prev_step_fired,
                        neighbor_fired_map: last_fired_by_lane.clone(),
                        fill_active,
                    };
                    let eval = evaluate_condition_set(
                        step.condition,
                        &step.extra_conditions,
                        step.condition_group_mode,
                        step.probability_override_permille,
                        &ctx,
                    );
                    if eval.fired {
                        let mut jitter_rng = SplitMix64Rng::from_context(
                            pattern.master_seed ^ lane.lane_seed,
                            lane.lane_id,
                            cycle_before,
                            resolved_step,
                            0x333,
                        );
                        let time_jitter = if step.timing_jitter_ticks > 0 {
                            jitter_rng.next_signed_range(i64::from(step.timing_jitter_ticks))
                        } else {
                            0
                        };
                        let vel_jitter = if step.velocity_jitter > 0 {
                            jitter_rng.next_signed_range(i64::from(step.velocity_jitter))
                        } else {
                            0
                        };
                        let shifted_tick = (base_tick as i128
                            + i128::from(step.micro_offset_ticks)
                            + i128::from(time_jitter))
                        .max(0) as u64;
                        let accent_from_lane = if lane.accent_every > 0
                            && resolved_step.is_multiple_of(lane.accent_every)
                        {
                            i32::from(lane.accent_boost)
                        } else {
                            0
                        };
                        let raw_vel = i32::from(step.velocity.unwrap_or(lane.default_velocity))
                            + i32::from(step.accent_offset)
                            + accent_from_lane
                            + vel_jitter as i32;
                        let final_vel = raw_vel.clamp(1, i32::from(MAX_MIDI_VELOCITY)) as u8;
                        let raw_note = i32::from(step.note.unwrap_or(lane.default_note))
                            + i32::from(pattern.global_transpose);
                        let final_note = raw_note.clamp(0, i32::from(MAX_MIDI_NOTE)) as u8;

                        let span_for_step = if step.tie_to_next {
                            step_span.saturating_mul(2)
                        } else {
                            step_span
                        };
                        let mut effective_ratchet = step.ratchet.clone();
                        if effective_ratchet.subdivisions == 1 {
                            effective_ratchet.gate_ratio_permille = step.gate_permille;
                        }
                        let hits = expand_ratchet_hits(
                            &effective_ratchet,
                            final_note,
                            final_vel,
                            shifted_tick,
                            span_for_step,
                            pattern.master_seed ^ lane.lane_seed,
                            lane.lane_id,
                            cycle_before,
                            resolved_step,
                        );
                        let hit_count = hits.len() as u8;
                        if effective_ratchet.subdivisions > 1 {
                            ratchet_subhits_emitted =
                                ratchet_subhits_emitted.saturating_add(u32::from(hit_count));
                        }
                        for hit in hits {
                            if hit.start_tick < total_ticks {
                                events.push(EmittedNoteEvent {
                                    lane_id: lane.lane_id,
                                    channel: lane.channel,
                                    note: hit.note,
                                    velocity: hit.velocity,
                                    start_tick: hit.start_tick,
                                    duration_ticks: hit.duration_ticks,
                                    cycle_index: cycle_before,
                                    step_index: resolved_step,
                                    ratchet_index: hit.ratchet_index,
                                    ratchet_total: hit.ratchet_total,
                                    tag: step.tag.clone(),
                                });
                            }
                        }
                        cursor.prev_step_fired = true;
                        last_fired_by_lane.insert(*lane_id, true);
                        lane_fired_total = lane_fired_total.saturating_add(1);
                        traces.push(StepEvaluationTrace {
                            lane_id: *lane_id,
                            cycle_index: cycle_before,
                            step_index: resolved_step,
                            start_tick: shifted_tick,
                            fired: true,
                            roll_permille: eval.roll_permille,
                            ratchet_emitted: hit_count,
                            reason_zh: eval.reason_zh,
                        });
                    } else {
                        if eval.skipped_by_probability {
                            skipped_by_probability = skipped_by_probability.saturating_add(1);
                        } else {
                            skipped_by_condition = skipped_by_condition.saturating_add(1);
                        }
                        cursor.prev_step_fired = false;
                        last_fired_by_lane.insert(*lane_id, false);
                        traces.push(StepEvaluationTrace {
                            lane_id: *lane_id,
                            cycle_index: cycle_before,
                            step_index: resolved_step,
                            start_tick: base_tick,
                            fired: false,
                            roll_permille: eval.roll_permille,
                            ratchet_emitted: 0,
                            reason_zh: eval.reason_zh,
                        });
                    }
                }
            } else {
                cursor.prev_step_fired = false;
                last_fired_by_lane.insert(*lane_id, false);
            }

            logical_step = logical_step.saturating_add(1);
            cursor_tick = cursor_tick.saturating_add(step_span);
        }

        per_lane_fired.insert(*lane_id, lane_fired_total);
    }

    events.sort_by_key(|e| (e.start_tick, e.channel, e.note, e.lane_id, e.ratchet_index));
    let collisions = detect_event_collisions(&events);
    let fingerprint_fnv64 = compute_events_fingerprint(&events);

    Ok(SequencerRunReport {
        bars_simulated: bars,
        total_ticks,
        events,
        traces,
        per_lane_fired,
        skipped_by_probability,
        skipped_by_condition,
        ratchet_subhits_emitted,
        collisions,
        fingerprint_fnv64,
    })
}

pub fn detect_event_collisions(events: &[EmittedNoteEvent]) -> Vec<EventCollision> {
    let mut seen: BTreeMap<(u64, u8, u8), u32> = BTreeMap::new();
    let mut collisions = Vec::new();
    for ev in events {
        let key = (ev.start_tick, ev.channel, ev.note);
        if let Some(prev_lane) = seen.get(&key) {
            if *prev_lane != ev.lane_id {
                collisions.push(EventCollision {
                    tick: ev.start_tick,
                    channel: ev.channel,
                    note: ev.note,
                    lane_a: *prev_lane,
                    lane_b: ev.lane_id,
                });
            }
        } else {
            seen.insert(key, ev.lane_id);
        }
    }
    collisions
}

pub fn compute_events_fingerprint(events: &[EmittedNoteEvent]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for ev in events {
        for byte in ev.lane_id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in [
            ev.channel,
            ev.note,
            ev.velocity,
            ev.step_index,
            ev.ratchet_index,
        ] {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in ev.start_tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in ev.duration_ticks.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

pub fn build_four_on_floor_ratchet_preset() -> SequencerPatternSpec {
    let mut pattern = SequencerPatternSpec::new(1, "四拍底鼓与棘轮踩镲");
    pattern.master_seed = 42_u64;
    pattern.global_swing_permille = 540;

    let mut kick = LaneSpec::new(1, "底鼓", 9, 36);
    kick.default_velocity = 112;
    for idx in [0_u8, 4, 8, 12] {
        let mut s = StepSpec::new(idx);
        s.accent_offset = if idx == 0 { 10 } else { 0 };
        kick.steps.insert(idx, s);
    }
    let mut ghost_kick = StepSpec::new(15);
    ghost_kick.velocity = Some(70);
    ghost_kick.condition = TrigCondition::Ratio {
        hit_on: 2,
        cycle_len: 2,
    };
    kick.steps.insert(15, ghost_kick);

    let mut hat = LaneSpec::new(2, "闭镲", 9, 42);
    hat.default_velocity = 84;
    for idx in (0_u8..16).step_by(2) {
        let mut s = StepSpec::new(idx);
        s.condition = if idx % 4 == 2 {
            TrigCondition::Always
        } else {
            TrigCondition::Percent { permille: 750 }
        };
        if idx == 14 {
            s.ratchet = RatchetConfig {
                subdivisions: 4,
                velocity_slope: RatchetSlopeCurve::LinearRampUp,
                end_velocity_ratio_permille: 1200,
                gate_ratio_permille: 650,
                timing_curve: RatchetTimingCurve::Accelerando,
                timing_skew_permille: 650,
                pitch_step_semitones: 0,
                sub_probability_permille: 900,
                preserve_first_hit: true,
            };
        }
        hat.steps.insert(idx, s);
    }

    pattern.lanes.insert(kick.lane_id, kick);
    pattern.lanes.insert(hat.lane_id, hat);
    pattern
}

pub fn build_poly_euclidean_probability_preset() -> SequencerPatternSpec {
    let mut pattern = SequencerPatternSpec::new(2, "复节奏欧几里得概率组");
    pattern.master_seed = 1337_u64;

    let mut rim = LaneSpec::new(10, "边击", 9, 37);
    rim.clock.length_steps = 12;
    rim.default_velocity = 92;
    for idx in [0_u8, 3, 5, 7, 10] {
        let mut s = StepSpec::new(idx);
        s.condition = TrigCondition::Percent { permille: 820 };
        rim.steps.insert(idx, s);
    }

    let mut clap = LaneSpec::new(11, "拍手", 9, 39);
    clap.clock.length_steps = 16;
    clap.default_velocity = 100;
    for idx in [4_u8, 12] {
        let mut s = StepSpec::new(idx);
        s.condition = if idx == 12 {
            TrigCondition::NotFirstLoop
        } else {
            TrigCondition::Always
        };
        s.ratchet = RatchetConfig {
            subdivisions: 2,
            velocity_slope: RatchetSlopeCurve::LinearRampDown,
            end_velocity_ratio_permille: 550,
            gate_ratio_permille: 700,
            timing_curve: RatchetTimingCurve::Even,
            timing_skew_permille: 500,
            pitch_step_semitones: 0,
            sub_probability_permille: 1000,
            preserve_first_hit: true,
        };
        clap.steps.insert(idx, s);
    }

    let mut perc = LaneSpec::new(12, "沙锤补位", 9, 70);
    perc.clock.length_steps = 7;
    perc.clock.direction = PlayDirection::PingPongExclusive;
    perc.default_velocity = 76;
    for idx in [0_u8, 2, 4, 6] {
        let mut s = StepSpec::new(idx);
        s.condition = TrigCondition::NotNeighborFired {
            neighbor_lane_id: 11,
        };
        perc.steps.insert(idx, s);
    }

    pattern.lanes.insert(rim.lane_id, rim);
    pattern.lanes.insert(clap.lane_id, clap);
    pattern.lanes.insert(perc.lane_id, perc);
    pattern
}

pub fn encode_pattern_text(pattern: &SequencerPatternSpec) -> Result<String, SequencerSpecError> {
    pattern.validate()?;
    let mut lines = Vec::new();
    lines.push(format!(
        "PATTERN|{}|{}|{}|{}|{}|{}|{}|{}",
        pattern.pattern_id,
        escape_pipe(&pattern.name),
        pattern.ppq,
        pattern.master_seed,
        pattern.beats_per_bar,
        u8::from(pattern.default_fill_active),
        pattern.global_transpose,
        pattern.global_swing_permille
    ));
    for lane in pattern.lanes.values() {
        lines.push(format!(
            "LANE|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            lane.lane_id,
            escape_pipe(&lane.name),
            lane.channel,
            lane.default_note,
            lane.default_velocity,
            u8::from(lane.muted),
            u8::from(lane.solo),
            lane.clock.length_steps,
            lane.clock.start_offset,
            lane.clock.rotation_steps,
            lane.clock.direction.code(),
            lane.clock.resolution.code(),
            lane.clock.clock_divider,
            lane.clock.clock_multiplier,
            lane.clock.swing_permille,
            lane.lane_seed,
            lane.accent_every,
            lane.accent_boost
        ));
        for step in lane.steps.values() {
            let note_str = step.note.map(|v| v.to_string()).unwrap_or_default();
            let vel_str = step.velocity.map(|v| v.to_string()).unwrap_or_default();
            let prob_ov = step
                .probability_override_permille
                .map(|v| v.to_string())
                .unwrap_or_default();
            lines.push(format!(
                "STEP|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                lane.lane_id,
                step.step_index,
                u8::from(step.active),
                note_str,
                vel_str,
                step.gate_permille,
                step.micro_offset_ticks,
                step.condition.code(),
                step.condition_group_mode.code(),
                step.ratchet.subdivisions,
                step.ratchet.velocity_slope.code(),
                step.ratchet.end_velocity_ratio_permille,
                step.ratchet.gate_ratio_permille,
                step.ratchet.timing_curve.code(),
                step.ratchet.timing_skew_permille,
                step.ratchet.pitch_step_semitones,
                step.ratchet.sub_probability_permille,
                u8::from(step.ratchet.preserve_first_hit),
                step.accent_offset,
                prob_ov,
                u8::from(step.tie_to_next),
                escape_pipe(&step.tag)
            ));
        }
    }
    Ok(lines.join("\n"))
}

pub fn decode_pattern_text(text: &str) -> Result<SequencerPatternSpec, SequencerSpecError> {
    let mut pattern: Option<SequencerPatternSpec> = None;
    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_number = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        match parts.first().copied().unwrap_or("") {
            "PATTERN" => {
                if parts.len() != 9 {
                    return Err(SequencerSpecError::CodecSyntaxError {
                        line_number,
                        reason: "PATTERN 字段数量应为 9".to_string(),
                    });
                }
                let mut p = SequencerPatternSpec::new(
                    parse_u32(parts[1], "pattern_id")?,
                    &unescape_pipe(parts[2]),
                );
                p.ppq = parse_u64(parts[3], "ppq")?;
                p.master_seed = parse_u64(parts[4], "master_seed")?;
                p.beats_per_bar = parse_u8(parts[5], "beats_per_bar")?;
                p.default_fill_active = parse_bool_u8(parts[6], "default_fill_active")?;
                p.global_transpose = parse_i8(parts[7], "global_transpose")?;
                p.global_swing_permille = parse_u16(parts[8], "global_swing_permille")?;
                pattern = Some(p);
            }
            "LANE" => {
                let p = pattern
                    .as_mut()
                    .ok_or_else(|| SequencerSpecError::CodecSyntaxError {
                        line_number,
                        reason: "LANE 必须位于 PATTERN 之后".to_string(),
                    })?;
                if parts.len() != 19 {
                    return Err(SequencerSpecError::CodecSyntaxError {
                        line_number,
                        reason: "LANE 字段数量应为 19".to_string(),
                    });
                }
                let mut lane = LaneSpec::new(
                    parse_u32(parts[1], "lane_id")?,
                    &unescape_pipe(parts[2]),
                    parse_u8(parts[3], "channel")?,
                    parse_u8(parts[4], "default_note")?,
                );
                lane.default_velocity = parse_u8(parts[5], "default_velocity")?;
                lane.muted = parse_bool_u8(parts[6], "muted")?;
                lane.solo = parse_bool_u8(parts[7], "solo")?;
                lane.clock.length_steps = parse_u8(parts[8], "length_steps")?;
                lane.clock.start_offset = parse_u8(parts[9], "start_offset")?;
                lane.clock.rotation_steps = parse_i16(parts[10], "rotation_steps")?;
                lane.clock.direction = PlayDirection::from_code(parts[11])?;
                lane.clock.resolution = StepResolution::from_code(parts[12])?;
                lane.clock.clock_divider = parse_u8(parts[13], "clock_divider")?;
                lane.clock.clock_multiplier = parse_u8(parts[14], "clock_multiplier")?;
                lane.clock.swing_permille = parse_u16(parts[15], "swing_permille")?;
                lane.lane_seed = parse_u64(parts[16], "lane_seed")?;
                lane.accent_every = parse_u8(parts[17], "accent_every")?;
                lane.accent_boost = parse_i16(parts[18], "accent_boost")?;
                p.lanes.insert(lane.lane_id, lane);
            }
            "STEP" => {
                let p = pattern
                    .as_mut()
                    .ok_or_else(|| SequencerSpecError::CodecSyntaxError {
                        line_number,
                        reason: "STEP 必须位于 PATTERN 之后".to_string(),
                    })?;
                if parts.len() != 23 {
                    return Err(SequencerSpecError::CodecSyntaxError {
                        line_number,
                        reason: "STEP 字段数量应为 23".to_string(),
                    });
                }
                let lane_id = parse_u32(parts[1], "lane_id")?;
                let lane = p
                    .lanes
                    .get_mut(&lane_id)
                    .ok_or(SequencerSpecError::LaneNotFound { lane_id })?;
                let mut step = StepSpec::new(parse_u8(parts[2], "step_index")?);
                step.active = parse_bool_u8(parts[3], "active")?;
                step.note = if parts[4].is_empty() {
                    None
                } else {
                    Some(parse_u8(parts[4], "note")?)
                };
                step.velocity = if parts[5].is_empty() {
                    None
                } else {
                    Some(parse_u8(parts[5], "velocity")?)
                };
                step.gate_permille = parse_u16(parts[6], "gate_permille")?;
                step.micro_offset_ticks = parse_i64(parts[7], "micro_offset_ticks")?;
                step.condition = TrigCondition::from_code(parts[8])?;
                step.condition_group_mode = ConditionGroupMode::from_code(parts[9])?;
                step.ratchet.subdivisions = parse_u8(parts[10], "ratchet_subdivisions")?;
                step.ratchet.velocity_slope = RatchetSlopeCurve::from_code(parts[11])?;
                step.ratchet.end_velocity_ratio_permille =
                    parse_u16(parts[12], "end_velocity_ratio_permille")?;
                step.ratchet.gate_ratio_permille = parse_u16(parts[13], "gate_ratio_permille")?;
                step.ratchet.timing_curve = RatchetTimingCurve::from_code(parts[14])?;
                step.ratchet.timing_skew_permille = parse_u16(parts[15], "timing_skew_permille")?;
                step.ratchet.pitch_step_semitones = parse_i8(parts[16], "pitch_step_semitones")?;
                step.ratchet.sub_probability_permille =
                    parse_u16(parts[17], "sub_probability_permille")?;
                step.ratchet.preserve_first_hit = parse_bool_u8(parts[18], "preserve_first_hit")?;
                step.accent_offset = parse_i16(parts[19], "accent_offset")?;
                step.probability_override_permille = if parts[20].is_empty() {
                    None
                } else {
                    Some(parse_u16(parts[20], "probability_override_permille")?)
                };
                step.tie_to_next = parse_bool_u8(parts[21], "tie_to_next")?;
                step.tag = unescape_pipe(parts[22]);
                lane.steps.insert(step.step_index, step);
            }
            other => {
                return Err(SequencerSpecError::CodecSyntaxError {
                    line_number,
                    reason: format!("未知记录类型：{other}"),
                });
            }
        }
    }
    let result = pattern.ok_or_else(|| SequencerSpecError::CodecSyntaxError {
        line_number: 1,
        reason: "缺少 PATTERN 头记录".to_string(),
    })?;
    result.validate()?;
    Ok(result)
}

fn escape_pipe(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('|', "\\;")
}

fn unescape_pipe(raw: &str) -> String {
    raw.replace("\\;", "|").replace("\\\\", "\\")
}

fn parse_u8(raw: &str, field: &str) -> Result<u8, SequencerSpecError> {
    raw.parse::<u8>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_u16(raw: &str, field: &str) -> Result<u16, SequencerSpecError> {
    raw.parse::<u16>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_u32(raw: &str, field: &str) -> Result<u32, SequencerSpecError> {
    raw.parse::<u32>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_u64(raw: &str, field: &str) -> Result<u64, SequencerSpecError> {
    raw.parse::<u64>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_i8(raw: &str, field: &str) -> Result<i8, SequencerSpecError> {
    raw.parse::<i8>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_i16(raw: &str, field: &str) -> Result<i16, SequencerSpecError> {
    raw.parse::<i16>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_i64(raw: &str, field: &str) -> Result<i64, SequencerSpecError> {
    raw.parse::<i64>()
        .map_err(|_| SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_bool_u8(raw: &str, field: &str) -> Result<bool, SequencerSpecError> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(SequencerSpecError::CodecInvalidValue {
            field: field.to_string(),
            value: raw.to_string(),
        }),
    }
}

pub fn format_diagnostic_report_zh(
    pattern: &SequencerPatternSpec,
    report: &SequencerRunReport,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "步进音序器诊断报告：{}（编号 {}，PPQ={}）",
        pattern.name, pattern.pattern_id, pattern.ppq
    ));
    lines.push(format!(
        "模拟范围：{} 小节，共 {} 刻度，复节奏最小公倍步长 {}",
        report.bars_simulated,
        report.total_ticks,
        pattern.polymetric_lcm_steps()
    ));
    lines.push(format!(
        "事件统计：输出 {} 个音符，棘轮连击 {} 次，概率跳过 {} 次，条件跳过 {} 次，碰撞 {} 处",
        report.events.len(),
        report.ratchet_subhits_emitted,
        report.skipped_by_probability,
        report.skipped_by_condition,
        report.collisions.len()
    ));
    lines.push(format!("确定性指纹：0x{:016x}", report.fingerprint_fnv64));
    for (lane_id, fired) in &report.per_lane_fired {
        let name = pattern
            .lanes
            .get(lane_id)
            .map(|l| l.name.as_str())
            .unwrap_or("未知通道");
        lines.push(format!("通道 {lane_id}（{name}）：触发 {fired} 次"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
