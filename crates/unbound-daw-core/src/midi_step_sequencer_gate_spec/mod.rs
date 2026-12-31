use std::error::Error;
use std::fmt;

const CANONICAL_PPQ: u32 = 960;
const MIN_PPQ: u32 = 1;
const MAX_PPQ: u32 = 9600;
const MIN_LANE_STEPS: u8 = 1;
const MAX_LANE_STEPS: u8 = 64;
const MIN_GATE_PERCENT: u16 = 1;
const MAX_GATE_PERCENT: u16 = 400;
const MAX_PROBABILITY_PERCENT: u8 = 100;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_ACCENT_BOOST: i16 = -64;
const MAX_ACCENT_BOOST: i16 = 64;
const MIN_GHOST_SCALE_PERCENT: u8 = 10;
const MAX_GHOST_SCALE_PERCENT: u8 = 100;
const MIN_SWING_PERCENT: u8 = 50;
const MAX_SWING_PERCENT: u8 = 75;
const MIN_RATCHET_COUNT: u8 = 1;
const MAX_RATCHET_COUNT: u8 = 8;
const MIN_MICRO_OFFSET_PERCENT: i8 = -49;
const MAX_MICRO_OFFSET_PERCENT: i8 = 49;
const MIN_BARS: u32 = 1;
const MAX_BARS: u32 = 64;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_CYCLE_CONDITION_TOTAL: u8 = 16;
const MAX_LANES: usize = 64;
const MAX_CYCLES_PER_LANE: u32 = 4096;
const SPLITMIX64_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX64_MUL1: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX64_MUL2: u64 = 0x94D0_49BB_1331_11EB;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepSeqGateError {
    InvalidPpq {
        ppq: u32,
    },
    EmptyPattern,
    TooManyLanes {
        count: usize,
    },
    EmptyLane {
        lane_id: u16,
    },
    InvalidStepCount {
        lane_id: u16,
        count: usize,
    },
    InvalidMidiNote {
        lane_id: u16,
        note: u8,
    },
    InvalidMidiChannel {
        lane_id: u16,
        channel: u8,
    },
    InvalidVelocity {
        lane_id: u16,
        step: usize,
        velocity: u8,
    },
    InvalidProbability {
        lane_id: u16,
        step: usize,
        percent: u8,
    },
    InvalidGatePercent {
        lane_id: u16,
        step: usize,
        gate_percent: u16,
    },
    InvalidAccentBoost {
        lane_id: u16,
        boost: i16,
    },
    InvalidGhostScale {
        lane_id: u16,
        scale_percent: u8,
    },
    InvalidSwingPercent {
        lane_id: u16,
        swing_percent: u8,
    },
    InvalidRatchetCount {
        lane_id: u16,
        step: usize,
        ratchet: u8,
    },
    InvalidMicroOffsetPercent {
        lane_id: u16,
        step: usize,
        offset_percent: i8,
    },
    InvalidTriggerConditionCycle {
        lane_id: u16,
        step: usize,
        cycle_index: u8,
        cycle_total: u8,
    },
    InvalidBarCount {
        bars: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    CycleLimitExceeded {
        lane_id: u16,
        cycles: u32,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for StepSeqGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "无效的 PPQ 精度：{ppq}（允许范围 {MIN_PPQ}..={MAX_PPQ}）"
                )
            }
            Self::EmptyPattern => write!(f, "步进音序器模式至少需要包含一条轨道"),
            Self::TooManyLanes { count } => {
                write!(f, "轨道数量超限：{count}（允许上限 {MAX_LANES}）")
            }
            Self::EmptyLane { lane_id } => write!(f, "轨道 {lane_id} 不包含任何步进单元"),
            Self::InvalidStepCount { lane_id, count } => {
                write!(
                    f,
                    "轨道 {lane_id} 步长数量无效：{count}（允许范围 {MIN_LANE_STEPS}..={MAX_LANE_STEPS}）"
                )
            }
            Self::InvalidMidiNote { lane_id, note } => {
                write!(
                    f,
                    "轨道 {lane_id} 基准 MIDI 音高无效：{note}（允许范围 0..={MAX_MIDI_NOTE}）"
                )
            }
            Self::InvalidMidiChannel { lane_id, channel } => {
                write!(
                    f,
                    "轨道 {lane_id} MIDI 通道无效：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidVelocity {
                lane_id,
                step,
                velocity,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step} 步力度无效：{velocity}（允许范围 {MIN_VELOCITY}..={MAX_VELOCITY}）"
                )
            }
            Self::InvalidProbability {
                lane_id,
                step,
                percent,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step} 步触发概率无效：{percent}%（允许范围 0..={MAX_PROBABILITY_PERCENT}%）"
                )
            }
            Self::InvalidGatePercent {
                lane_id,
                step,
                gate_percent,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step} 步门限比例无效：{gate_percent}%（允许范围 {MIN_GATE_PERCENT}..={MAX_GATE_PERCENT}%）"
                )
            }
            Self::InvalidAccentBoost { lane_id, boost } => {
                write!(
                    f,
                    "轨道 {lane_id} 重音增益无效：{boost}（允许范围 {MIN_ACCENT_BOOST}..={MAX_ACCENT_BOOST}）"
                )
            }
            Self::InvalidGhostScale {
                lane_id,
                scale_percent,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 幽灵音缩放无效：{scale_percent}%（允许范围 {MIN_GHOST_SCALE_PERCENT}..={MAX_GHOST_SCALE_PERCENT}%）"
                )
            }
            Self::InvalidSwingPercent {
                lane_id,
                swing_percent,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 摇摆比例无效：{swing_percent}%（允许范围 {MIN_SWING_PERCENT}..={MAX_SWING_PERCENT}%）"
                )
            }
            Self::InvalidRatchetCount {
                lane_id,
                step,
                ratchet,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step} 步连击细分无效：{ratchet}（允许范围 {MIN_RATCHET_COUNT}..={MAX_RATCHET_COUNT}）"
                )
            }
            Self::InvalidMicroOffsetPercent {
                lane_id,
                step,
                offset_percent,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step} 步微偏移无效：{offset_percent}%（允许范围 {MIN_MICRO_OFFSET_PERCENT}..={MAX_MICRO_OFFSET_PERCENT}%）"
                )
            }
            Self::InvalidTriggerConditionCycle {
                lane_id,
                step,
                cycle_index,
                cycle_total,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step} 步循环条件无效：{cycle_index}/{cycle_total}（要求 1 <= 索引 <= 总周期 <= {MAX_CYCLE_CONDITION_TOTAL}）"
                )
            }
            Self::InvalidBarCount { bars } => {
                write!(
                    f,
                    "渲染小节数无效：{bars}（允许范围 {MIN_BARS}..={MAX_BARS}）"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号无效：{numerator}/{denominator}")
            }
            Self::CycleLimitExceeded { lane_id, cycles } => {
                write!(
                    f,
                    "轨道 {lane_id} 需要展开的循环次数超限：{cycles}（允许上限 {MAX_CYCLES_PER_LANE}）"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间轴数值计算溢出：{context}")
            }
        }
    }
}

impl Error for StepSeqGateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDivision {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
}

impl StepDivision {
    pub fn ticks_at_ppq(self, ppq: u32) -> Result<u64, StepSeqGateError> {
        validate_ppq(ppq)?;
        let (num, den): (u128, u128) = match self {
            Self::Quarter => (1, 1),
            Self::Eighth => (1, 2),
            Self::EighthTriplet => (1, 3),
            Self::Sixteenth => (1, 4),
            Self::SixteenthTriplet => (1, 6),
            Self::ThirtySecond => (1, 8),
            Self::ThirtySecondTriplet => (1, 12),
            Self::SixtyFourth => (1, 16),
        };
        let numer =
            u128::from(ppq)
                .checked_mul(num)
                .ok_or(StepSeqGateError::ArithmeticOverflow {
                    context: "步长分子",
                })?;
        let rounded = numer
            .checked_add(den / 2)
            .ok_or(StepSeqGateError::ArithmeticOverflow {
                context: "步长舍入",
            })?
            / den;
        let ticks = u64::try_from(rounded).map_err(|_| StepSeqGateError::ArithmeticOverflow {
            context: "步长 tick 转换",
        })?;
        Ok(ticks.max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepProbabilityCondition {
    Always,
    Chance { percent: u8 },
    EveryNCycles { cycle_index: u8, cycle_total: u8 },
    SkipFirst,
    OnlyFirst,
    FillOnly,
    NotFill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentLevel {
    Ghost,
    Normal,
    Accent,
    SuperAccent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieMode {
    Off,
    TieFromPrevious,
    LegatoOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolyrhythmLoopMode {
    Independent,
    ResetOnBar,
    ResetOnPatternMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepCell {
    pub active: bool,
    pub note_offset: i8,
    pub velocity: u8,
    pub gate_percent: u16,
    pub probability: StepProbabilityCondition,
    pub tie_mode: TieMode,
    pub accent: AccentLevel,
    pub ratchet: u8,
    pub micro_offset_percent: i8,
    pub mute: bool,
}

impl StepCell {
    pub fn rest() -> Self {
        Self {
            active: false,
            note_offset: 0,
            velocity: 100,
            gate_percent: 85,
            probability: StepProbabilityCondition::Always,
            tie_mode: TieMode::Off,
            accent: AccentLevel::Normal,
            ratchet: 1,
            micro_offset_percent: 0,
            mute: false,
        }
    }

    pub fn hit(velocity: u8, gate_percent: u16) -> Self {
        Self {
            active: true,
            note_offset: 0,
            velocity,
            gate_percent,
            probability: StepProbabilityCondition::Always,
            tie_mode: TieMode::Off,
            accent: AccentLevel::Normal,
            ratchet: 1,
            micro_offset_percent: 0,
            mute: false,
        }
    }

    pub fn tied(gate_percent: u16) -> Self {
        Self {
            active: true,
            note_offset: 0,
            velocity: 100,
            gate_percent,
            probability: StepProbabilityCondition::Always,
            tie_mode: TieMode::TieFromPrevious,
            accent: AccentLevel::Normal,
            ratchet: 1,
            micro_offset_percent: 0,
            mute: false,
        }
    }

    pub fn validate(&self, lane_id: u16, step_index: usize) -> Result<(), StepSeqGateError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.velocity) {
            return Err(StepSeqGateError::InvalidVelocity {
                lane_id,
                step: step_index,
                velocity: self.velocity,
            });
        }
        if !(MIN_GATE_PERCENT..=MAX_GATE_PERCENT).contains(&self.gate_percent) {
            return Err(StepSeqGateError::InvalidGatePercent {
                lane_id,
                step: step_index,
                gate_percent: self.gate_percent,
            });
        }
        if !(MIN_RATCHET_COUNT..=MAX_RATCHET_COUNT).contains(&self.ratchet) {
            return Err(StepSeqGateError::InvalidRatchetCount {
                lane_id,
                step: step_index,
                ratchet: self.ratchet,
            });
        }
        if !(MIN_MICRO_OFFSET_PERCENT..=MAX_MICRO_OFFSET_PERCENT)
            .contains(&self.micro_offset_percent)
        {
            return Err(StepSeqGateError::InvalidMicroOffsetPercent {
                lane_id,
                step: step_index,
                offset_percent: self.micro_offset_percent,
            });
        }
        match self.probability {
            StepProbabilityCondition::Chance { percent } if percent > MAX_PROBABILITY_PERCENT => {
                return Err(StepSeqGateError::InvalidProbability {
                    lane_id,
                    step: step_index,
                    percent,
                });
            }
            StepProbabilityCondition::EveryNCycles {
                cycle_index,
                cycle_total,
            } if cycle_total == 0
                || cycle_total > MAX_CYCLE_CONDITION_TOTAL
                || cycle_index == 0
                || cycle_index > cycle_total =>
            {
                return Err(StepSeqGateError::InvalidTriggerConditionCycle {
                    lane_id,
                    step: step_index,
                    cycle_index,
                    cycle_total,
                });
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureSpec {
    pub fn common_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(&self) -> Result<(), StepSeqGateError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > MAX_TIME_SIG_NUMERATOR || !valid_denom {
            return Err(StepSeqGateError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, StepSeqGateError> {
        validate_ppq(ppq)?;
        self.validate()?;
        let numer = u128::from(ppq)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(u128::from(self.numerator)))
            .ok_or(StepSeqGateError::ArithmeticOverflow {
                context: "小节长度分子",
            })?;
        let denom = u128::from(self.denominator);
        let ticks = numer / denom;
        u64::try_from(ticks).map_err(|_| StepSeqGateError::ArithmeticOverflow {
            context: "小节长度转换",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequencerLaneSpec {
    pub lane_id: u16,
    pub midi_channel: u8,
    pub base_note: u8,
    pub division: StepDivision,
    pub swing_percent: u8,
    pub accent_boost: i16,
    pub ghost_scale_percent: u8,
    pub loop_mode: PolyrhythmLoopMode,
    pub muted: bool,
    pub steps: Vec<StepCell>,
}

impl SequencerLaneSpec {
    pub fn validate(&self) -> Result<(), StepSeqGateError> {
        if self.midi_channel > MAX_MIDI_CHANNEL {
            return Err(StepSeqGateError::InvalidMidiChannel {
                lane_id: self.lane_id,
                channel: self.midi_channel,
            });
        }
        if self.base_note > MAX_MIDI_NOTE {
            return Err(StepSeqGateError::InvalidMidiNote {
                lane_id: self.lane_id,
                note: self.base_note,
            });
        }
        if !(MIN_SWING_PERCENT..=MAX_SWING_PERCENT).contains(&self.swing_percent) {
            return Err(StepSeqGateError::InvalidSwingPercent {
                lane_id: self.lane_id,
                swing_percent: self.swing_percent,
            });
        }
        if !(MIN_ACCENT_BOOST..=MAX_ACCENT_BOOST).contains(&self.accent_boost) {
            return Err(StepSeqGateError::InvalidAccentBoost {
                lane_id: self.lane_id,
                boost: self.accent_boost,
            });
        }
        if !(MIN_GHOST_SCALE_PERCENT..=MAX_GHOST_SCALE_PERCENT).contains(&self.ghost_scale_percent)
        {
            return Err(StepSeqGateError::InvalidGhostScale {
                lane_id: self.lane_id,
                scale_percent: self.ghost_scale_percent,
            });
        }
        if self.steps.is_empty() {
            return Err(StepSeqGateError::EmptyLane {
                lane_id: self.lane_id,
            });
        }
        if self.steps.len() < usize::from(MIN_LANE_STEPS)
            || self.steps.len() > usize::from(MAX_LANE_STEPS)
        {
            return Err(StepSeqGateError::InvalidStepCount {
                lane_id: self.lane_id,
                count: self.steps.len(),
            });
        }
        for (idx, cell) in self.steps.iter().enumerate() {
            cell.validate(self.lane_id, idx)?;
        }
        Ok(())
    }

    pub fn cycle_length_ticks(&self, ppq: u32) -> Result<u64, StepSeqGateError> {
        self.validate()?;
        let step_ticks = self.division.ticks_at_ppq(ppq)?;
        step_ticks.checked_mul(self.steps.len() as u64).ok_or(
            StepSeqGateError::ArithmeticOverflow {
                context: "轨道循环长度",
            },
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequencerPatternSpec {
    pub ppq: u32,
    pub time_signature: TimeSignatureSpec,
    pub master_bars: u32,
    pub seed: u64,
    pub fill_active: bool,
    pub lanes: Vec<SequencerLaneSpec>,
}

impl SequencerPatternSpec {
    pub fn canonical(master_bars: u32, seed: u64, lanes: Vec<SequencerLaneSpec>) -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            time_signature: TimeSignatureSpec::common_four_four(),
            master_bars,
            seed,
            fill_active: false,
            lanes,
        }
    }

    pub fn validate(&self) -> Result<(), StepSeqGateError> {
        validate_ppq(self.ppq)?;
        self.time_signature.validate()?;
        if !(MIN_BARS..=MAX_BARS).contains(&self.master_bars) {
            return Err(StepSeqGateError::InvalidBarCount {
                bars: self.master_bars,
            });
        }
        if self.lanes.is_empty() {
            return Err(StepSeqGateError::EmptyPattern);
        }
        if self.lanes.len() > MAX_LANES {
            return Err(StepSeqGateError::TooManyLanes {
                count: self.lanes.len(),
            });
        }
        for lane in &self.lanes {
            lane.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedStepNote {
    pub lane_id: u16,
    pub midi_channel: u8,
    pub midi_note: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub source_step_index: u8,
    pub source_cycle: u32,
    pub ratchet_index: u8,
    pub tied_steps: u8,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneEvaluationSummary {
    pub lane_id: u16,
    pub cycle_ticks: u64,
    pub triggered_steps: u32,
    pub skipped_by_probability: u32,
    pub merged_tie_steps: u32,
    pub emitted_notes: u32,
    pub accented_notes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternEvaluationResult {
    pub total_duration_ticks: u64,
    pub polymetric_lcm_ticks: Option<u64>,
    pub notes: Vec<RenderedStepNote>,
    pub lane_summaries: Vec<LaneEvaluationSummary>,
}

fn validate_ppq(ppq: u32) -> Result<(), StepSeqGateError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(StepSeqGateError::InvalidPpq { ppq });
    }
    Ok(())
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(SPLITMIX64_GAMMA);
    x = (x ^ (x >> 30)).wrapping_mul(SPLITMIX64_MUL1);
    x = (x ^ (x >> 27)).wrapping_mul(SPLITMIX64_MUL2);
    x ^ (x >> 31)
}

pub fn probability_roll_percent(seed: u64, lane_id: u16, cycle: u32, step_index: u8) -> u8 {
    let mixed = seed ^ (u64::from(lane_id) << 40) ^ (u64::from(cycle) << 8) ^ u64::from(step_index);
    (splitmix64(mixed) % 100) as u8
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn checked_lcm_u64(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    let g = gcd_u64(a, b);
    (a / g).checked_mul(b)
}

pub fn compute_pattern_lcm_ticks(
    lanes: &[SequencerLaneSpec],
    ppq: u32,
) -> Result<Option<u64>, StepSeqGateError> {
    validate_ppq(ppq)?;
    let mut acc: Option<u64> = None;
    for lane in lanes {
        if lane.muted {
            continue;
        }
        let len = lane.cycle_length_ticks(ppq)?;
        acc = match acc {
            None => Some(len),
            Some(cur) => Some(match checked_lcm_u64(cur, len) {
                Some(v) => v,
                None => return Ok(None),
            }),
        };
    }
    Ok(acc)
}

pub fn compute_accented_velocity(
    base_velocity: u8,
    accent: AccentLevel,
    accent_boost: i16,
    ghost_scale_percent: u8,
) -> u8 {
    let raw: i16 = match accent {
        AccentLevel::Ghost => {
            let scaled = u32::from(base_velocity) * u32::from(ghost_scale_percent) / 100;
            scaled.min(u32::from(MAX_VELOCITY)) as i16
        }
        AccentLevel::Normal => i16::from(base_velocity),
        AccentLevel::Accent => i16::from(base_velocity).saturating_add(accent_boost),
        AccentLevel::SuperAccent => {
            i16::from(base_velocity).saturating_add(accent_boost.saturating_mul(2))
        }
    };
    raw.clamp(i16::from(MIN_VELOCITY), i16::from(MAX_VELOCITY)) as u8
}

fn evaluate_probability(
    condition: StepProbabilityCondition,
    seed: u64,
    lane_id: u16,
    cycle: u32,
    step_index: u8,
    fill_active: bool,
) -> bool {
    match condition {
        StepProbabilityCondition::Always => true,
        StepProbabilityCondition::Chance { percent } => {
            if percent == 0 {
                false
            } else if percent >= MAX_PROBABILITY_PERCENT {
                true
            } else {
                probability_roll_percent(seed, lane_id, cycle, step_index) < percent
            }
        }
        StepProbabilityCondition::EveryNCycles {
            cycle_index,
            cycle_total,
        } => {
            let pos = (cycle % u32::from(cycle_total)) + 1;
            pos == u32::from(cycle_index)
        }
        StepProbabilityCondition::SkipFirst => cycle > 0,
        StepProbabilityCondition::OnlyFirst => cycle == 0,
        StepProbabilityCondition::FillOnly => fill_active,
        StepProbabilityCondition::NotFill => !fill_active,
    }
}

fn apply_note_offset(base_note: u8, offset: i8) -> u8 {
    let shifted = i16::from(base_note) + i16::from(offset);
    shifted.clamp(0, i16::from(MAX_MIDI_NOTE)) as u8
}

fn step_swing_offset_ticks(step_ticks: u64, step_index: usize, swing_percent: u8) -> u64 {
    if step_index.is_multiple_of(2) || swing_percent <= MIN_SWING_PERCENT {
        return 0;
    }
    let delta = u128::from(swing_percent - MIN_SWING_PERCENT);
    ((u128::from(step_ticks) * delta) / 50) as u64
}

fn compute_step_start_tick(
    raw_tick: u64,
    step_ticks: u64,
    step_index: usize,
    swing_percent: u8,
    micro_offset_percent: i8,
) -> u64 {
    let swing = step_swing_offset_ticks(step_ticks, step_index, swing_percent);
    let micro_signed = (i128::from(step_ticks) * i128::from(micro_offset_percent)) / 100;
    let combined = i128::from(raw_tick) + i128::from(swing) + micro_signed;
    combined.max(0) as u64
}

fn scaled_gate_ticks(base_ticks: u64, gate_percent: u16) -> u64 {
    let ticks = (u128::from(base_ticks) * u128::from(gate_percent) + 50) / 100;
    (ticks as u64).max(1)
}

pub fn evaluate_pattern(
    pattern: &SequencerPatternSpec,
) -> Result<PatternEvaluationResult, StepSeqGateError> {
    pattern.validate()?;
    let bar_ticks = pattern.time_signature.bar_ticks(pattern.ppq)?;
    let total_duration_ticks = bar_ticks
        .checked_mul(u64::from(pattern.master_bars))
        .ok_or(StepSeqGateError::ArithmeticOverflow {
            context: "模式总时长",
        })?;
    let polymetric_lcm_ticks = compute_pattern_lcm_ticks(&pattern.lanes, pattern.ppq)?;

    let mut all_notes = Vec::new();
    let mut lane_summaries = Vec::with_capacity(pattern.lanes.len());

    for lane in &pattern.lanes {
        let step_ticks = lane.division.ticks_at_ppq(pattern.ppq)?;
        let cycle_ticks = lane.cycle_length_ticks(pattern.ppq)?;
        let mut summary = LaneEvaluationSummary {
            lane_id: lane.lane_id,
            cycle_ticks,
            triggered_steps: 0,
            skipped_by_probability: 0,
            merged_tie_steps: 0,
            emitted_notes: 0,
            accented_notes: 0,
        };

        if lane.muted {
            lane_summaries.push(summary);
            continue;
        }

        let mut lane_notes: Vec<RenderedStepNote> = Vec::new();
        let mut global_step_index: u32 = 0;

        let reset_period_ticks = match lane.loop_mode {
            PolyrhythmLoopMode::Independent => total_duration_ticks,
            PolyrhythmLoopMode::ResetOnBar => bar_ticks,
            PolyrhythmLoopMode::ResetOnPatternMaster => total_duration_ticks,
        };

        let mut segment_start = 0_u64;
        while segment_start < total_duration_ticks {
            let segment_end = segment_start
                .saturating_add(reset_period_ticks)
                .min(total_duration_ticks);
            let mut cursor = segment_start;
            let mut local_step_in_segment: usize = 0;

            while cursor < segment_end {
                let cycle = match lane.loop_mode {
                    PolyrhythmLoopMode::Independent => global_step_index / lane.steps.len() as u32,
                    PolyrhythmLoopMode::ResetOnBar => {
                        let bar_idx = segment_start / bar_ticks;
                        let local_cycle = local_step_in_segment / lane.steps.len();
                        bar_idx as u32 + local_cycle as u32
                    }
                    PolyrhythmLoopMode::ResetOnPatternMaster => {
                        local_step_in_segment as u32 / lane.steps.len() as u32
                    }
                };
                if cycle >= MAX_CYCLES_PER_LANE {
                    return Err(StepSeqGateError::CycleLimitExceeded {
                        lane_id: lane.lane_id,
                        cycles: cycle + 1,
                    });
                }

                let step_idx = match lane.loop_mode {
                    PolyrhythmLoopMode::Independent => {
                        (global_step_index as usize) % lane.steps.len()
                    }
                    PolyrhythmLoopMode::ResetOnBar | PolyrhythmLoopMode::ResetOnPatternMaster => {
                        local_step_in_segment % lane.steps.len()
                    }
                };

                let cell = lane.steps[step_idx];
                if !cell.active || cell.mute {
                    cursor = cursor.saturating_add(step_ticks);
                    global_step_index = global_step_index.saturating_add(1);
                    local_step_in_segment = local_step_in_segment.saturating_add(1);
                    continue;
                }

                if cell.tie_mode == TieMode::TieFromPrevious {
                    if let Some(prev) = lane_notes.last_mut() {
                        let tie_end = cursor
                            .saturating_add(scaled_gate_ticks(step_ticks, cell.gate_percent))
                            .min(total_duration_ticks);
                        if tie_end > prev.start_tick {
                            prev.duration_ticks = tie_end - prev.start_tick;
                            prev.tied_steps = prev.tied_steps.saturating_add(1);
                            summary.merged_tie_steps = summary.merged_tie_steps.saturating_add(1);
                        }
                    }
                    cursor = cursor.saturating_add(step_ticks);
                    global_step_index = global_step_index.saturating_add(1);
                    local_step_in_segment = local_step_in_segment.saturating_add(1);
                    continue;
                }

                let prob_ok = evaluate_probability(
                    cell.probability,
                    pattern.seed,
                    lane.lane_id,
                    cycle,
                    step_idx as u8,
                    pattern.fill_active,
                );
                if !prob_ok {
                    summary.skipped_by_probability =
                        summary.skipped_by_probability.saturating_add(1);
                    cursor = cursor.saturating_add(step_ticks);
                    global_step_index = global_step_index.saturating_add(1);
                    local_step_in_segment = local_step_in_segment.saturating_add(1);
                    continue;
                }

                summary.triggered_steps = summary.triggered_steps.saturating_add(1);

                let start_tick = compute_step_start_tick(
                    cursor,
                    step_ticks,
                    step_idx,
                    lane.swing_percent,
                    cell.micro_offset_percent,
                );
                let note_num = apply_note_offset(lane.base_note, cell.note_offset);
                let velocity = compute_accented_velocity(
                    cell.velocity,
                    cell.accent,
                    lane.accent_boost,
                    lane.ghost_scale_percent,
                );
                let accented =
                    matches!(cell.accent, AccentLevel::Accent | AccentLevel::SuperAccent);
                if accented {
                    summary.accented_notes = summary.accented_notes.saturating_add(1);
                }

                let effective_gate = match cell.tie_mode {
                    TieMode::LegatoOverlap => cell.gate_percent.max(105),
                    TieMode::Off | TieMode::TieFromPrevious => cell.gate_percent,
                };

                let ratchet_count = u64::from(cell.ratchet);
                let sub_step_ticks = (step_ticks / ratchet_count).max(1);
                let sub_duration = scaled_gate_ticks(sub_step_ticks, effective_gate);

                for r_idx in 0..cell.ratchet {
                    let sub_start = start_tick.saturating_add(sub_step_ticks * u64::from(r_idx));
                    if sub_start >= total_duration_ticks {
                        break;
                    }
                    let clamped_duration = sub_duration
                        .min(total_duration_ticks.saturating_sub(sub_start))
                        .max(1);
                    lane_notes.push(RenderedStepNote {
                        lane_id: lane.lane_id,
                        midi_channel: lane.midi_channel,
                        midi_note: note_num,
                        start_tick: sub_start,
                        duration_ticks: clamped_duration,
                        velocity,
                        source_step_index: step_idx as u8,
                        source_cycle: cycle,
                        ratchet_index: r_idx,
                        tied_steps: 0,
                        accented,
                    });
                    summary.emitted_notes = summary.emitted_notes.saturating_add(1);
                }

                cursor = cursor.saturating_add(step_ticks);
                global_step_index = global_step_index.saturating_add(1);
                local_step_in_segment = local_step_in_segment.saturating_add(1);
            }

            segment_start = segment_end;
        }

        all_notes.extend(lane_notes);
        lane_summaries.push(summary);
    }

    all_notes.sort_by_key(|n| {
        (
            n.start_tick,
            n.lane_id,
            n.midi_channel,
            n.midi_note,
            n.ratchet_index,
        )
    });

    Ok(PatternEvaluationResult {
        total_duration_ticks,
        polymetric_lcm_ticks,
        notes: all_notes,
        lane_summaries,
    })
}

#[cfg(test)]
mod tests;
