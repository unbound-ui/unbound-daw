use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MANIFEST_MAGIC: &str = "MIDIGROOVE_STEP_RATCHET_PROB_GATE_V1";
const MIN_PPQ: u32 = 96;
const MAX_PPQ: u32 = 9600;
const MAX_STEPS: usize = 256;
const MAX_RATCHET_COUNT: u8 = 32;
const MAX_SWING_PERMILLE: i32 = 400;
const MAX_GATE_PERMILLE: u16 = 4000;
const MAX_PROB_BPS: u16 = 10_000;
const MAX_RATIO_DENOM: u8 = 64;
const MAX_NOTES_PER_STEP: usize = 16;

pub type SpecResult<T> = Result<T, SequencerSpecError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequencerSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidStepDivision {
        ticks: u64,
    },
    InvalidStepCount {
        count: usize,
    },
    InvalidSwingPermille {
        swing: i32,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidRatchetCount {
        count: u8,
    },
    InvalidRatchetFactor {
        factor: u16,
    },
    InvalidRatchetWeights {
        reason: String,
    },
    InvalidGateRatio {
        ratio: u16,
    },
    InvalidGateLength {
        length: u16,
    },
    InvalidProbabilityBps {
        bps: u16,
    },
    InvalidRatioCondition {
        numerator: u8,
        denominator: u8,
    },
    InvalidMicroTimingOffset {
        value: i64,
    },
    InvalidStepIndex {
        index: usize,
        max_steps: usize,
    },
    TooManyNotesInStep {
        count: usize,
    },
    EmptyPatternId,
    EmptyLaneName {
        lane_id: u32,
    },
    LaneNotFound {
        lane_id: u32,
    },
    StepNotFound {
        lane_id: u32,
        step_index: usize,
    },
    EventOutOfBounds {
        lane_id: u32,
        step_index: usize,
        start_tick: i64,
        end_tick: i64,
    },
    PitchShiftOverflow {
        base_note: u8,
        shift: i16,
    },
    InvalidCycleCount {
        count: u64,
    },
    InvalidAuditTrials {
        trials: u64,
    },
    InvalidManifestFormat {
        reason: String,
    },
    ManifestChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for SequencerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符分辨率超出合法范围（96..=9600）：{ppq}")
            }
            Self::InvalidStepDivision { ticks } => {
                write!(f, "单步时值刻数必须大于零：{ticks}")
            }
            Self::InvalidStepCount { count } => {
                write!(f, "步进总数超出合法范围（1..=256）：{count}")
            }
            Self::InvalidSwingPermille { swing } => {
                write!(f, "摇摆偏移千分比超出合法范围（-400..=400）：{swing}")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "音高编号超出标准范围（0..=127）：{note}")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "通道编号超出标准范围（0..=15）：{channel}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值超出标准范围（1..=127）：{velocity}")
            }
            Self::InvalidRatchetCount { count } => {
                write!(f, "棘轮连击次数超出合法范围（1..=32）：{count}")
            }
            Self::InvalidRatchetFactor { factor } => {
                write!(f, "棘轮变速系数超出合法范围（100..=4000）：{factor}")
            }
            Self::InvalidRatchetWeights { reason } => {
                write!(f, "棘轮自定义权重非法：{reason}")
            }
            Self::InvalidGateRatio { ratio } => {
                write!(f, "子连击门限占比超出合法范围（1..=1000）：{ratio}")
            }
            Self::InvalidGateLength { length } => {
                write!(f, "步进门限长度千分比超出合法范围（1..=4000）：{length}")
            }
            Self::InvalidProbabilityBps { bps } => {
                write!(f, "概率基点超出合法范围（0..=10000）：{bps}")
            }
            Self::InvalidRatioCondition {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "周期条件比例非法（分子须为 1..=分母，分母须为 1..=64）：{numerator}:{denominator}"
                )
            }
            Self::InvalidMicroTimingOffset { value } => {
                write!(f, "微时序偏移值超出合法范围：{value}")
            }
            Self::InvalidStepIndex { index, max_steps } => {
                write!(f, "步进索引越界（索引 {index}，总数 {max_steps}）")
            }
            Self::TooManyNotesInStep { count } => {
                write!(f, "单步复音数超出上限（最多 16 个）：{count}")
            }
            Self::EmptyPatternId => write!(f, "乐段标识不能为空"),
            Self::EmptyLaneName { lane_id } => {
                write!(f, "轨道 {lane_id} 名称不能为空")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的音序轨道")
            }
            Self::StepNotFound {
                lane_id,
                step_index,
            } => {
                write!(f, "轨道 {lane_id} 中未找到第 {step_index} 步")
            }
            Self::EventOutOfBounds {
                lane_id,
                step_index,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 第 {step_index} 步偏移后超出乐段边界（起点 {start_tick}，终点 {end_tick}）"
                )
            }
            Self::PitchShiftOverflow { base_note, shift } => {
                write!(
                    f,
                    "棘轮移调后音高越界（基础音高 {base_note}，累计偏移 {shift}）"
                )
            }
            Self::InvalidCycleCount { count } => {
                write!(f, "展开循环轮数必须大于零：{count}")
            }
            Self::InvalidAuditTrials { trials } => {
                write!(f, "概率分布审计采样轮数必须大于零：{trials}")
            }
            Self::InvalidManifestFormat { reason } => {
                write!(f, "清单格式非法：{reason}")
            }
            Self::ManifestChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "清单校验和不匹配（期望 {expected:#018x}，实际 {actual:#018x}）"
                )
            }
        }
    }
}

impl std::error::Error for SequencerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingConfig {
    pub ppq: u32,
    pub step_division_ticks: u64,
    pub total_steps: usize,
    pub swing_permille: i32,
    pub global_micro_offset_ticks: i64,
}

impl TimingConfig {
    pub fn default_16th(total_steps: usize) -> SpecResult<Self> {
        let cfg = Self {
            ppq: 960,
            step_division_ticks: 240,
            total_steps,
            swing_permille: 0,
            global_micro_offset_ticks: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> SpecResult<()> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(SequencerSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.step_division_ticks == 0 {
            return Err(SequencerSpecError::InvalidStepDivision {
                ticks: self.step_division_ticks,
            });
        }
        if self.total_steps == 0 || self.total_steps > MAX_STEPS {
            return Err(SequencerSpecError::InvalidStepCount {
                count: self.total_steps,
            });
        }
        if !(-MAX_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&self.swing_permille) {
            return Err(SequencerSpecError::InvalidSwingPermille {
                swing: self.swing_permille,
            });
        }
        let max_offset = self.step_division_ticks as i64 * 4;
        if self.global_micro_offset_ticks < -max_offset
            || self.global_micro_offset_ticks > max_offset
        {
            return Err(SequencerSpecError::InvalidMicroTimingOffset {
                value: self.global_micro_offset_ticks,
            });
        }
        Ok(())
    }

    pub fn pattern_length_ticks(&self) -> u64 {
        self.step_division_ticks
            .saturating_mul(self.total_steps as u64)
    }

    pub fn swing_delta_for_step(&self, step_index: usize) -> i64 {
        if step_index % 2 == 1 {
            ((self.step_division_ticks as i128 * self.swing_permille as i128) / 1000) as i64
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatchetMode {
    Uniform,
    Accelerating { factor_permille: u16 },
    Decelerating { factor_permille: u16 },
    CustomWeights(Vec<u16>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityRamp {
    Flat,
    FadeIn { start_permille: u16 },
    FadeOut { end_permille: u16 },
    AccentFirst { accent_delta: i16, body_delta: i16 },
    Alternating { even_delta: i16, odd_delta: i16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatchetSpec {
    pub count: u8,
    pub mode: RatchetMode,
    pub velocity_ramp: VelocityRamp,
    pub gate_ratio_permille: u16,
    pub pitch_step_semitones: i8,
    pub drop_mask: u32,
}

impl Default for RatchetSpec {
    fn default() -> Self {
        Self {
            count: 1,
            mode: RatchetMode::Uniform,
            velocity_ramp: VelocityRamp::Flat,
            gate_ratio_permille: 1000,
            pitch_step_semitones: 0,
            drop_mask: 0,
        }
    }
}

impl RatchetSpec {
    pub fn uniform(count: u8) -> SpecResult<Self> {
        let spec = Self {
            count,
            ..Self::default()
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.count == 0 || self.count > MAX_RATCHET_COUNT {
            return Err(SequencerSpecError::InvalidRatchetCount { count: self.count });
        }
        if self.gate_ratio_permille == 0 || self.gate_ratio_permille > 1000 {
            return Err(SequencerSpecError::InvalidGateRatio {
                ratio: self.gate_ratio_permille,
            });
        }
        match &self.mode {
            RatchetMode::Uniform => {}
            RatchetMode::Accelerating { factor_permille }
            | RatchetMode::Decelerating { factor_permille } => {
                if !(100..=4000).contains(factor_permille) {
                    return Err(SequencerSpecError::InvalidRatchetFactor {
                        factor: *factor_permille,
                    });
                }
            }
            RatchetMode::CustomWeights(weights) => {
                if weights.len() != self.count as usize {
                    return Err(SequencerSpecError::InvalidRatchetWeights {
                        reason: format!(
                            "权重长度 {} 与连击次数 {} 不一致",
                            weights.len(),
                            self.count
                        ),
                    });
                }
                if weights.iter().any(|w| *w == 0) {
                    return Err(SequencerSpecError::InvalidRatchetWeights {
                        reason: "每个子连击权重均须大于零".to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn is_sub_dropped(&self, sub_index: u8) -> bool {
        if sub_index >= 32 {
            return false;
        }
        ((self.drop_mask >> sub_index) & 1) == 1
    }

    pub fn partition_durations(&self, total_ticks: u64) -> SpecResult<Vec<u64>> {
        self.validate()?;
        let count = self.count as usize;
        if count == 1 {
            return Ok(vec![total_ticks]);
        }
        let weights: Vec<u128> = match &self.mode {
            RatchetMode::Uniform => vec![1; count],
            RatchetMode::Accelerating { factor_permille } => {
                let mut ws = Vec::with_capacity(count);
                let base: u128 = 1000;
                let slope = *factor_permille as u128;
                for idx in 0..count {
                    let remain = (count - 1 - idx) as u128;
                    ws.push(base + (slope * remain) / (count as u128));
                }
                ws
            }
            RatchetMode::Decelerating { factor_permille } => {
                let mut ws = Vec::with_capacity(count);
                let base: u128 = 1000;
                let slope = *factor_permille as u128;
                for idx in 0..count {
                    ws.push(base + (slope * idx as u128) / (count as u128));
                }
                ws
            }
            RatchetMode::CustomWeights(raw) => raw.iter().map(|w| *w as u128).collect(),
        };

        let weight_sum: u128 = weights.iter().sum();
        let total = total_ticks as u128;
        let mut durations = Vec::with_capacity(count);
        let mut remainders: Vec<(u128, usize)> = Vec::with_capacity(count);
        let mut allocated: u128 = 0;

        for (idx, w) in weights.iter().enumerate() {
            let num = total.saturating_mul(*w);
            let q = num / weight_sum;
            let r = num % weight_sum;
            durations.push(q as u64);
            remainders.push((r, idx));
            allocated += q;
        }

        let mut leftover = total.saturating_sub(allocated) as usize;
        remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut cursor = 0usize;
        while leftover > 0 && !remainders.is_empty() {
            let target_idx = remainders[cursor].1;
            durations[target_idx] = durations[target_idx].saturating_add(1);
            leftover -= 1;
            cursor = (cursor + 1) % remainders.len();
        }
        Ok(durations)
    }

    pub fn velocity_for_sub(&self, base_velocity: u8, sub_index: u8) -> u8 {
        let count = self.count.max(1);
        let base = base_velocity as i32;
        let computed = match self.velocity_ramp {
            VelocityRamp::Flat => base,
            VelocityRamp::FadeIn { start_permille } => {
                if count == 1 {
                    base
                } else {
                    let start = start_permille.min(1000) as i32;
                    let scale = start + ((1000 - start) * sub_index as i32) / (count - 1) as i32;
                    (base * scale) / 1000
                }
            }
            VelocityRamp::FadeOut { end_permille } => {
                if count == 1 {
                    base
                } else {
                    let end = end_permille.min(1000) as i32;
                    let scale = 1000 - ((1000 - end) * sub_index as i32) / (count - 1) as i32;
                    (base * scale) / 1000
                }
            }
            VelocityRamp::AccentFirst {
                accent_delta,
                body_delta,
            } => {
                if sub_index == 0 {
                    base + accent_delta as i32
                } else {
                    base + body_delta as i32
                }
            }
            VelocityRamp::Alternating {
                even_delta,
                odd_delta,
            } => {
                if sub_index % 2 == 0 {
                    base + even_delta as i32
                } else {
                    base + odd_delta as i32
                }
            }
        };
        computed.clamp(1, 127) as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrigCondition {
    Always,
    PercentBps(u16),
    Ratio { numerator: u8, denominator: u8 },
    NotRatio { numerator: u8, denominator: u8 },
    FirstOnly,
    NotFirst,
    Fill,
    NotFill,
    PreviousFired,
    NotPreviousFired,
    NeighborFired,
    NotNeighborFired,
}

impl TrigCondition {
    pub fn from_percent(percent: u8) -> SpecResult<Self> {
        if percent > 100 {
            return Err(SequencerSpecError::InvalidProbabilityBps {
                bps: percent as u16 * 100,
            });
        }
        Ok(Self::PercentBps(percent as u16 * 100))
    }

    pub fn validate(&self) -> SpecResult<()> {
        match *self {
            Self::PercentBps(bps) => {
                if bps > MAX_PROB_BPS {
                    return Err(SequencerSpecError::InvalidProbabilityBps { bps });
                }
            }
            Self::Ratio {
                numerator,
                denominator,
            }
            | Self::NotRatio {
                numerator,
                denominator,
            } => {
                if denominator == 0
                    || denominator > MAX_RATIO_DENOM
                    || numerator == 0
                    || numerator > denominator
                {
                    return Err(SequencerSpecError::InvalidRatioCondition {
                        numerator,
                        denominator,
                    });
                }
            }
            Self::Always
            | Self::FirstOnly
            | Self::NotFirst
            | Self::Fill
            | Self::NotFill
            | Self::PreviousFired
            | Self::NotPreviousFired
            | Self::NeighborFired
            | Self::NotNeighborFired => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbabilityScope {
    PerStep,
    PerSubHit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicroTimingUnit {
    Ticks(i64),
    StepFractionPermille(i32),
}

impl MicroTimingUnit {
    pub fn resolve_ticks(&self, step_division_ticks: u64) -> SpecResult<i64> {
        match *self {
            Self::Ticks(ticks) => {
                let limit = step_division_ticks as i64 * 4;
                if ticks < -limit || ticks > limit {
                    return Err(SequencerSpecError::InvalidMicroTimingOffset { value: ticks });
                }
                Ok(ticks)
            }
            Self::StepFractionPermille(permille) => {
                if !(-500..=500).contains(&permille) {
                    return Err(SequencerSpecError::InvalidMicroTimingOffset {
                        value: permille as i64,
                    });
                }
                Ok(((step_division_ticks as i128 * permille as i128) / 1000) as i64)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Allow,
    TruncatePrevious,
    LegatoExtend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    ClampToPattern,
    WrapModulo,
    RejectOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSpec {
    pub length_permille: u16,
    pub min_ticks: u64,
    pub humanize_gate_bps: u16,
}

impl Default for GateSpec {
    fn default() -> Self {
        Self {
            length_permille: 800,
            min_ticks: 10,
            humanize_gate_bps: 0,
        }
    }
}

impl GateSpec {
    pub fn validate(&self) -> SpecResult<()> {
        if self.length_permille == 0 || self.length_permille > MAX_GATE_PERMILLE {
            return Err(SequencerSpecError::InvalidGateLength {
                length: self.length_permille,
            });
        }
        if self.humanize_gate_bps > MAX_PROB_BPS {
            return Err(SequencerSpecError::InvalidProbabilityBps {
                bps: self.humanize_gate_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepSpec {
    pub index: usize,
    pub active: bool,
    pub notes: Vec<u8>,
    pub velocity: u8,
    pub channel: u8,
    pub gate: GateSpec,
    pub ratchet: RatchetSpec,
    pub condition: TrigCondition,
    pub prob_scope: ProbabilityScope,
    pub micro_timing: MicroTimingUnit,
    pub label: String,
}

impl StepSpec {
    pub fn new_single(index: usize, note: u8, velocity: u8, channel: u8) -> SpecResult<Self> {
        let step = Self {
            index,
            active: true,
            notes: vec![note],
            velocity,
            channel,
            gate: GateSpec::default(),
            ratchet: RatchetSpec::default(),
            condition: TrigCondition::Always,
            prob_scope: ProbabilityScope::PerStep,
            micro_timing: MicroTimingUnit::Ticks(0),
            label: String::new(),
        };
        step.validate(MAX_STEPS, 240)?;
        Ok(step)
    }

    pub fn validate(&self, max_steps: usize, step_division_ticks: u64) -> SpecResult<()> {
        if self.index >= max_steps {
            return Err(SequencerSpecError::InvalidStepIndex {
                index: self.index,
                max_steps,
            });
        }
        if self.notes.len() > MAX_NOTES_PER_STEP {
            return Err(SequencerSpecError::TooManyNotesInStep {
                count: self.notes.len(),
            });
        }
        for note in &self.notes {
            if *note > 127 {
                return Err(SequencerSpecError::InvalidMidiNote { note: *note });
            }
        }
        if self.channel > 15 {
            return Err(SequencerSpecError::InvalidMidiChannel {
                channel: self.channel,
            });
        }
        if self.active && (self.velocity == 0 || self.velocity > 127) {
            return Err(SequencerSpecError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        self.gate.validate()?;
        self.ratchet.validate()?;
        self.condition.validate()?;
        let _ = self.micro_timing.resolve_ticks(step_division_ticks)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneSpec {
    pub lane_id: u32,
    pub name: String,
    pub default_channel: u8,
    pub muted: bool,
    pub solo: bool,
    pub accent_velocity_delta: i16,
    pub lane_micro_offset_ticks: i64,
    pub steps: BTreeMap<usize, StepSpec>,
}

impl LaneSpec {
    pub fn new(lane_id: u32, name: impl Into<String>, default_channel: u8) -> SpecResult<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(SequencerSpecError::EmptyLaneName { lane_id });
        }
        if default_channel > 15 {
            return Err(SequencerSpecError::InvalidMidiChannel {
                channel: default_channel,
            });
        }
        Ok(Self {
            lane_id,
            name,
            default_channel,
            muted: false,
            solo: false,
            accent_velocity_delta: 0,
            lane_micro_offset_ticks: 0,
            steps: BTreeMap::new(),
        })
    }

    pub fn insert_step(&mut self, step: StepSpec) -> SpecResult<()> {
        step.validate(MAX_STEPS, 240)?;
        self.steps.insert(step.index, step);
        Ok(())
    }

    pub fn validate(&self, timing: &TimingConfig) -> SpecResult<()> {
        if self.name.trim().is_empty() {
            return Err(SequencerSpecError::EmptyLaneName {
                lane_id: self.lane_id,
            });
        }
        if self.default_channel > 15 {
            return Err(SequencerSpecError::InvalidMidiChannel {
                channel: self.default_channel,
            });
        }
        let max_offset = timing.step_division_ticks as i64 * 4;
        if self.lane_micro_offset_ticks < -max_offset || self.lane_micro_offset_ticks > max_offset {
            return Err(SequencerSpecError::InvalidMicroTimingOffset {
                value: self.lane_micro_offset_ticks,
            });
        }
        for (idx, step) in &self.steps {
            if *idx != step.index {
                return Err(SequencerSpecError::InvalidStepIndex {
                    index: step.index,
                    max_steps: timing.total_steps,
                });
            }
            step.validate(timing.total_steps, timing.step_division_ticks)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternSpec {
    pub pattern_id: String,
    pub timing: TimingConfig,
    pub lanes: BTreeMap<u32, LaneSpec>,
    pub base_seed: u64,
    pub overlap_policy: OverlapPolicy,
    pub boundary_policy: BoundaryPolicy,
}

impl PatternSpec {
    pub fn new(
        pattern_id: impl Into<String>,
        timing: TimingConfig,
        base_seed: u64,
    ) -> SpecResult<Self> {
        let pattern_id = pattern_id.into();
        if pattern_id.trim().is_empty() {
            return Err(SequencerSpecError::EmptyPatternId);
        }
        timing.validate()?;
        Ok(Self {
            pattern_id,
            timing,
            lanes: BTreeMap::new(),
            base_seed,
            overlap_policy: OverlapPolicy::TruncatePrevious,
            boundary_policy: BoundaryPolicy::ClampToPattern,
        })
    }

    pub fn insert_lane(&mut self, lane: LaneSpec) -> SpecResult<()> {
        lane.validate(&self.timing)?;
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.pattern_id.trim().is_empty() {
            return Err(SequencerSpecError::EmptyPatternId);
        }
        self.timing.validate()?;
        for lane in self.lanes.values() {
            lane.validate(&self.timing)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedNoteEvent {
    pub cycle: u64,
    pub lane_id: u32,
    pub step_index: usize,
    pub sub_index: u8,
    pub sub_count: u8,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: i64,
    pub end_tick: i64,
    pub duration_ticks: u64,
    pub nominal_tick: i64,
    pub micro_delta_ticks: i64,
    pub swing_delta_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedStepRecord {
    pub cycle: u64,
    pub lane_id: u32,
    pub step_index: usize,
    pub sub_index: Option<u8>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpansionSummary {
    pub total_cycles: u64,
    pub total_active_steps: u64,
    pub total_emitted_events: usize,
    pub total_skipped_events: usize,
    pub total_truncated_overlaps: usize,
    pub total_boundary_adjustments: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionResult {
    pub events: Vec<ExpandedNoteEvent>,
    pub skipped: Vec<SkippedStepRecord>,
    pub summary: ExpansionSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbabilityAuditReport {
    pub lane_id: u32,
    pub step_index: usize,
    pub trials: u64,
    pub fired_count: u64,
    pub skipped_count: u64,
    pub observed_bps: u16,
    pub expected_bps: Option<u16>,
    pub max_abs_error_bps: Option<u16>,
}

fn mix_u64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub fn deterministic_roll_bps(
    seed: u64,
    cycle: u64,
    lane_id: u32,
    step_index: usize,
    sub_index: u8,
) -> u16 {
    let h1 = mix_u64(seed ^ cycle.wrapping_mul(0x517c_c1b7_2722_0a95));
    let h2 = mix_u64(h1 ^ ((lane_id as u64) << 32) ^ (step_index as u64));
    let h3 = mix_u64(h2 ^ ((sub_index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
    (h3 % (MAX_PROB_BPS as u64)) as u16
}

fn fnv_update(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= *byte as u64;
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_events_fingerprint(events: &[ExpandedNoteEvent]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_update(&mut hash, &(events.len() as u64).to_le_bytes());
    for ev in events {
        fnv_update(&mut hash, &ev.cycle.to_le_bytes());
        fnv_update(&mut hash, &ev.lane_id.to_le_bytes());
        fnv_update(&mut hash, &(ev.step_index as u64).to_le_bytes());
        fnv_update(
            &mut hash,
            &[
                ev.sub_index,
                ev.sub_count,
                ev.channel,
                ev.pitch,
                ev.velocity,
            ],
        );
        fnv_update(&mut hash, &ev.start_tick.to_le_bytes());
        fnv_update(&mut hash, &ev.end_tick.to_le_bytes());
        fnv_update(&mut hash, &ev.nominal_tick.to_le_bytes());
        fnv_update(&mut hash, &ev.micro_delta_ticks.to_le_bytes());
        fnv_update(&mut hash, &ev.swing_delta_ticks.to_le_bytes());
    }
    hash
}

fn evaluate_condition(
    condition: TrigCondition,
    seed: u64,
    cycle: u64,
    lane_id: u32,
    step_index: usize,
    sub_index: u8,
    fill_active: bool,
    prev_fired: bool,
    neighbor_fired: bool,
) -> (bool, Option<&'static str>) {
    match condition {
        TrigCondition::Always => (true, None),
        TrigCondition::PercentBps(bps) => {
            if bps == 0 {
                (false, Some("概率基点为零"))
            } else if bps >= MAX_PROB_BPS {
                (true, None)
            } else {
                let roll = deterministic_roll_bps(seed, cycle, lane_id, step_index, sub_index);
                if roll < bps {
                    (true, None)
                } else {
                    (false, Some("未通过确定性概率门控"))
                }
            }
        }
        TrigCondition::Ratio {
            numerator,
            denominator,
        } => {
            let slot = ((cycle % denominator as u64) + 1) as u8;
            if slot == numerator {
                (true, None)
            } else {
                (false, Some("未命中周期比例条件"))
            }
        }
        TrigCondition::NotRatio {
            numerator,
            denominator,
        } => {
            let slot = ((cycle % denominator as u64) + 1) as u8;
            if slot != numerator {
                (true, None)
            } else {
                (false, Some("命中反向周期比例抑制"))
            }
        }
        TrigCondition::FirstOnly => {
            if cycle == 0 {
                (true, None)
            } else {
                (false, Some("仅首轮触发"))
            }
        }
        TrigCondition::NotFirst => {
            if cycle > 0 {
                (true, None)
            } else {
                (false, Some("首轮抑制触发"))
            }
        }
        TrigCondition::Fill => {
            if fill_active {
                (true, None)
            } else {
                (false, Some("当前未处于加花模式"))
            }
        }
        TrigCondition::NotFill => {
            if !fill_active {
                (true, None)
            } else {
                (false, Some("加花模式下抑制触发"))
            }
        }
        TrigCondition::PreviousFired => {
            if prev_fired {
                (true, None)
            } else {
                (false, Some("前一步未触发"))
            }
        }
        TrigCondition::NotPreviousFired => {
            if !prev_fired {
                (true, None)
            } else {
                (false, Some("前一步已触发导致抑制"))
            }
        }
        TrigCondition::NeighborFired => {
            if neighbor_fired {
                (true, None)
            } else {
                (false, Some("相邻轨道同位置未触发"))
            }
        }
        TrigCondition::NotNeighborFired => {
            if !neighbor_fired {
                (true, None)
            } else {
                (false, Some("相邻轨道同位置已触发导致抑制"))
            }
        }
    }
}

fn apply_boundary(
    lane_id: u32,
    step_index: usize,
    start_tick: i64,
    end_tick: i64,
    window_start: i64,
    window_end: i64,
    pattern_len: i64,
    policy: BoundaryPolicy,
) -> SpecResult<(i64, i64, bool)> {
    if pattern_len <= 0 {
        return Err(SequencerSpecError::InvalidStepDivision { ticks: 0 });
    }
    let duration = end_tick.saturating_sub(start_tick).max(1);
    match policy {
        BoundaryPolicy::ClampToPattern => {
            let clamped_start = start_tick.clamp(window_start, window_end.saturating_sub(1));
            let clamped_end = end_tick.clamp(clamped_start.saturating_add(1), window_end);
            let adjusted = clamped_start != start_tick || clamped_end != end_tick;
            Ok((clamped_start, clamped_end, adjusted))
        }
        BoundaryPolicy::WrapModulo => {
            let rel = start_tick.saturating_sub(window_start);
            let wrapped_rel = ((rel % pattern_len) + pattern_len) % pattern_len;
            let new_start = window_start.saturating_add(wrapped_rel);
            let new_end = new_start.saturating_add(duration).min(window_end);
            let adjusted = new_start != start_tick || new_end != end_tick;
            Ok((new_start, new_end, adjusted))
        }
        BoundaryPolicy::RejectOutOfBounds => {
            if start_tick < window_start || end_tick > window_end {
                return Err(SequencerSpecError::EventOutOfBounds {
                    lane_id,
                    step_index,
                    start_tick,
                    end_tick,
                });
            }
            Ok((start_tick, end_tick, false))
        }
    }
}

fn apply_overlap_policy(events: &mut [ExpandedNoteEvent], policy: OverlapPolicy) -> usize {
    if policy == OverlapPolicy::Allow || events.len() < 2 {
        return 0;
    }
    let mut adjustments = 0usize;
    let mut last_by_key: BTreeMap<(u32, u8, u8), usize> = BTreeMap::new();
    for idx in 0..events.len() {
        let key = (events[idx].lane_id, events[idx].channel, events[idx].pitch);
        if let Some(&prev_idx) = last_by_key.get(&key) {
            let curr_start = events[idx].start_tick;
            let prev_end = events[prev_idx].end_tick;
            match policy {
                OverlapPolicy::Allow => {}
                OverlapPolicy::TruncatePrevious => {
                    if prev_end > curr_start {
                        let new_end = curr_start.max(events[prev_idx].start_tick.saturating_add(1));
                        events[prev_idx].end_tick = new_end;
                        events[prev_idx].duration_ticks =
                            new_end.saturating_sub(events[prev_idx].start_tick) as u64;
                        adjustments += 1;
                    }
                }
                OverlapPolicy::LegatoExtend => {
                    if prev_end < curr_start {
                        events[prev_idx].end_tick = curr_start;
                        events[prev_idx].duration_ticks =
                            curr_start.saturating_sub(events[prev_idx].start_tick) as u64;
                        adjustments += 1;
                    }
                }
            }
        }
        last_by_key.insert(key, idx);
    }
    adjustments
}

pub fn expand_pattern(
    pattern: &PatternSpec,
    start_cycle: u64,
    cycle_count: u64,
    fill_active: bool,
) -> SpecResult<ExpansionResult> {
    pattern.validate()?;
    if cycle_count == 0 {
        return Err(SequencerSpecError::InvalidCycleCount { count: cycle_count });
    }

    let any_solo = pattern.lanes.values().any(|l| l.solo);
    let step_ticks = pattern.timing.step_division_ticks;
    let pattern_len = pattern.timing.pattern_length_ticks() as i64;
    let mut events: Vec<ExpandedNoteEvent> = Vec::new();
    let mut skipped: Vec<SkippedStepRecord> = Vec::new();
    let mut total_active_steps: u64 = 0;
    let mut total_boundary_adjustments: usize = 0;

    let mut lane_ids: Vec<u32> = pattern.lanes.keys().copied().collect();
    lane_ids.sort_unstable();

    for offset in 0..cycle_count {
        let cycle = start_cycle.saturating_add(offset);
        let window_start = (cycle as i64).saturating_mul(pattern_len);
        let window_end = window_start.saturating_add(pattern_len);
        let mut prev_lane_fired_steps: BTreeSet<usize> = BTreeSet::new();

        for &lane_id in &lane_ids {
            let lane = match pattern.lanes.get(&lane_id) {
                Some(l) => l,
                None => continue,
            };
            let audible = if any_solo { lane.solo } else { !lane.muted };
            let mut this_lane_fired_steps: BTreeSet<usize> = BTreeSet::new();
            let mut prev_step_fired = false;

            for step_index in 0..pattern.timing.total_steps {
                let step = match lane.steps.get(&step_index) {
                    Some(s) if s.active && !s.notes.is_empty() => s,
                    _ => {
                        prev_step_fired = false;
                        continue;
                    }
                };
                total_active_steps += 1;
                if !audible {
                    skipped.push(SkippedStepRecord {
                        cycle,
                        lane_id,
                        step_index,
                        sub_index: None,
                        reason: "轨道处于静音或非独奏状态".to_string(),
                    });
                    prev_step_fired = false;
                    continue;
                }

                let neighbor_fired = prev_lane_fired_steps.contains(&step_index);
                let step_micro_ticks = step.micro_timing.resolve_ticks(step_ticks)?;
                let total_micro_ticks = pattern
                    .timing
                    .global_micro_offset_ticks
                    .saturating_add(lane.lane_micro_offset_ticks)
                    .saturating_add(step_micro_ticks);
                let swing_ticks = pattern.timing.swing_delta_for_step(step_index);
                let nominal_tick = window_start
                    .saturating_add((step_index as i64).saturating_mul(step_ticks as i64));

                let step_gate_total = ((step_ticks as u128 * step.gate.length_permille as u128)
                    / 1000)
                    .max(step.gate.min_ticks as u128) as u64;

                let per_step_pass = match step.prob_scope {
                    ProbabilityScope::PerStep => {
                        let (ok, reason) = evaluate_condition(
                            step.condition,
                            pattern.base_seed,
                            cycle,
                            lane_id,
                            step_index,
                            0,
                            fill_active,
                            prev_step_fired,
                            neighbor_fired,
                        );
                        if !ok {
                            skipped.push(SkippedStepRecord {
                                cycle,
                                lane_id,
                                step_index,
                                sub_index: None,
                                reason: reason.unwrap_or("条件未满足").to_string(),
                            });
                            prev_step_fired = false;
                            continue;
                        }
                        true
                    }
                    ProbabilityScope::PerSubHit => true,
                };

                let _ = per_step_pass;
                let sub_durations = step.ratchet.partition_durations(step_ticks)?;
                let mut cursor_rel_tick: i64 = 0;
                let mut any_sub_fired = false;

                for (sub_idx_usize, sub_interval) in sub_durations.iter().enumerate() {
                    let sub_index = sub_idx_usize as u8;
                    if step.ratchet.is_sub_dropped(sub_index) {
                        skipped.push(SkippedStepRecord {
                            cycle,
                            lane_id,
                            step_index,
                            sub_index: Some(sub_index),
                            reason: "被棘轮剔除掩码跳过".to_string(),
                        });
                        cursor_rel_tick = cursor_rel_tick.saturating_add(*sub_interval as i64);
                        continue;
                    }

                    if step.prob_scope == ProbabilityScope::PerSubHit {
                        let (ok, reason) = evaluate_condition(
                            step.condition,
                            pattern.base_seed,
                            cycle,
                            lane_id,
                            step_index,
                            sub_index,
                            fill_active,
                            prev_step_fired,
                            neighbor_fired,
                        );
                        if !ok {
                            skipped.push(SkippedStepRecord {
                                cycle,
                                lane_id,
                                step_index,
                                sub_index: Some(sub_index),
                                reason: reason.unwrap_or("子连击条件未满足").to_string(),
                            });
                            cursor_rel_tick = cursor_rel_tick.saturating_add(*sub_interval as i64);
                            continue;
                        }
                    }

                    let raw_start = nominal_tick
                        .saturating_add(swing_ticks)
                        .saturating_add(total_micro_ticks)
                        .saturating_add(cursor_rel_tick);
                    let base_sub_gate = if step.ratchet.count == 1 {
                        step_gate_total
                    } else {
                        (((*sub_interval as u128) * (step.ratchet.gate_ratio_permille as u128))
                            / 1000)
                            .max(step.gate.min_ticks as u128) as u64
                    };

                    let final_sub_gate = if step.gate.humanize_gate_bps == 0 {
                        base_sub_gate
                    } else {
                        let roll = deterministic_roll_bps(
                            pattern.base_seed ^ 0x55aa_55aa_55aa_55aa,
                            cycle,
                            lane_id,
                            step_index,
                            sub_index,
                        );
                        let centered = roll as i64 - (MAX_PROB_BPS as i64 / 2);
                        let delta_bps =
                            (centered * step.gate.humanize_gate_bps as i64) / (MAX_PROB_BPS as i64);
                        let scaled =
                            (base_sub_gate as i128 * (10_000 + delta_bps as i128)) / 10_000;
                        scaled.max(step.gate.min_ticks as i128) as u64
                    };

                    let raw_end = raw_start.saturating_add(final_sub_gate as i64);
                    let (start_tick, end_tick, adjusted) = apply_boundary(
                        lane_id,
                        step_index,
                        raw_start,
                        raw_end,
                        window_start,
                        window_end,
                        pattern_len,
                        pattern.boundary_policy,
                    )?;
                    if adjusted {
                        total_boundary_adjustments += 1;
                    }

                    let vel_with_lane =
                        (step.velocity as i16 + lane.accent_velocity_delta).clamp(1, 127) as u8;
                    let sub_velocity = step.ratchet.velocity_for_sub(vel_with_lane, sub_index);
                    let pitch_shift =
                        (step.ratchet.pitch_step_semitones as i16).saturating_mul(sub_index as i16);

                    for &base_note in &step.notes {
                        let shifted = base_note as i16 + pitch_shift;
                        if !(0..=127).contains(&shifted) {
                            return Err(SequencerSpecError::PitchShiftOverflow {
                                base_note,
                                shift: pitch_shift,
                            });
                        }
                        events.push(ExpandedNoteEvent {
                            cycle,
                            lane_id,
                            step_index,
                            sub_index,
                            sub_count: step.ratchet.count,
                            channel: step.channel,
                            pitch: shifted as u8,
                            velocity: sub_velocity,
                            start_tick,
                            end_tick,
                            duration_ticks: end_tick.saturating_sub(start_tick) as u64,
                            nominal_tick,
                            micro_delta_ticks: total_micro_ticks,
                            swing_delta_ticks: swing_ticks,
                        });
                    }

                    any_sub_fired = true;
                    cursor_rel_tick = cursor_rel_tick.saturating_add(*sub_interval as i64);
                }

                prev_step_fired = any_sub_fired;
                if any_sub_fired {
                    this_lane_fired_steps.insert(step_index);
                }
            }
            prev_lane_fired_steps = this_lane_fired_steps;
        }
    }

    events.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.lane_id.cmp(&b.lane_id))
            .then_with(|| a.step_index.cmp(&b.step_index))
            .then_with(|| a.sub_index.cmp(&b.sub_index))
            .then_with(|| a.pitch.cmp(&b.pitch))
    });

    let total_truncated_overlaps = apply_overlap_policy(&mut events, pattern.overlap_policy);
    let fingerprint = compute_events_fingerprint(&events);
    let summary = ExpansionSummary {
        total_cycles: cycle_count,
        total_active_steps,
        total_emitted_events: events.len(),
        total_skipped_events: skipped.len(),
        total_truncated_overlaps,
        total_boundary_adjustments,
        fingerprint,
    };

    Ok(ExpansionResult {
        events,
        skipped,
        summary,
    })
}

pub fn audit_probability_distribution(
    pattern: &PatternSpec,
    lane_id: u32,
    step_index: usize,
    trials: u64,
) -> SpecResult<ProbabilityAuditReport> {
    pattern.validate()?;
    if trials == 0 {
        return Err(SequencerSpecError::InvalidAuditTrials { trials });
    }
    let lane = pattern
        .lanes
        .get(&lane_id)
        .ok_or(SequencerSpecError::LaneNotFound { lane_id })?;
    let step = lane
        .steps
        .get(&step_index)
        .ok_or(SequencerSpecError::StepNotFound {
            lane_id,
            step_index,
        })?;

    let mut fired_count: u64 = 0;
    for cycle in 0..trials {
        let (ok, _) = evaluate_condition(
            step.condition,
            pattern.base_seed,
            cycle,
            lane_id,
            step_index,
            0,
            false,
            true,
            true,
        );
        if ok {
            fired_count += 1;
        }
    }
    let skipped_count = trials.saturating_sub(fired_count);
    let observed_bps = ((fired_count as u128 * MAX_PROB_BPS as u128) / trials as u128) as u16;
    let expected_bps = match step.condition {
        TrigCondition::Always => Some(MAX_PROB_BPS),
        TrigCondition::PercentBps(bps) => Some(bps),
        TrigCondition::Ratio { denominator, .. } => {
            Some((MAX_PROB_BPS as u32 / denominator as u32) as u16)
        }
        TrigCondition::NotRatio { denominator, .. } => {
            let single = (MAX_PROB_BPS as u32 / denominator as u32) as u16;
            Some(MAX_PROB_BPS.saturating_sub(single))
        }
        _ => None,
    };
    let max_abs_error_bps = expected_bps.map(|exp| observed_bps.abs_diff(exp));

    Ok(ProbabilityAuditReport {
        lane_id,
        step_index,
        trials,
        fired_count,
        skipped_count,
        observed_bps,
        expected_bps,
        max_abs_error_bps,
    })
}

pub fn export_manifest_text(pattern: &PatternSpec, result: &ExpansionResult) -> String {
    let mut lines = Vec::new();
    lines.push(format!("MAGIC={MANIFEST_MAGIC}"));
    lines.push(format!("PATTERN_ID={}", pattern.pattern_id));
    lines.push(format!("PPQ={}", pattern.timing.ppq));
    lines.push(format!("TOTAL_STEPS={}", pattern.timing.total_steps));
    lines.push(format!(
        "TOTAL_EVENTS={}",
        result.summary.total_emitted_events
    ));
    lines.push(format!(
        "TOTAL_SKIPPED={}",
        result.summary.total_skipped_events
    ));
    lines.push(format!("FINGERPRINT={:#018x}", result.summary.fingerprint));
    for ev in &result.events {
        lines.push(format!(
            "EVT|c={}|l={}|s={}|r={}/{}|ch={}|p={}|v={}|st={}|et={}",
            ev.cycle,
            ev.lane_id,
            ev.step_index,
            ev.sub_index,
            ev.sub_count,
            ev.channel,
            ev.pitch,
            ev.velocity,
            ev.start_tick,
            ev.end_tick
        ));
    }
    let body = lines.join("\n");
    let mut checksum = FNV_OFFSET_BASIS;
    fnv_update(&mut checksum, body.as_bytes());
    format!("{body}\nCHECKSUM={checksum:#018x}\n")
}

pub fn verify_manifest_checksum(manifest: &str) -> SpecResult<bool> {
    let trimmed = manifest.trim_end();
    let (body, checksum_line) =
        trimmed
            .rsplit_once('\n')
            .ok_or_else(|| SequencerSpecError::InvalidManifestFormat {
                reason: "清单缺少校验行".to_string(),
            })?;
    if !body.starts_with(&format!("MAGIC={MANIFEST_MAGIC}")) {
        return Err(SequencerSpecError::InvalidManifestFormat {
            reason: "清单魔数头不匹配".to_string(),
        });
    }
    let hex_part = checksum_line.strip_prefix("CHECKSUM=0x").ok_or_else(|| {
        SequencerSpecError::InvalidManifestFormat {
            reason: "清单校验和前缀非法".to_string(),
        }
    })?;
    let expected = u64::from_str_radix(hex_part, 16).map_err(|_| {
        SequencerSpecError::InvalidManifestFormat {
            reason: "清单校验和不是有效十六进制数".to_string(),
        }
    })?;
    let mut actual = FNV_OFFSET_BASIS;
    fnv_update(&mut actual, body.as_bytes());
    if actual != expected {
        return Err(SequencerSpecError::ManifestChecksumMismatch { expected, actual });
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
