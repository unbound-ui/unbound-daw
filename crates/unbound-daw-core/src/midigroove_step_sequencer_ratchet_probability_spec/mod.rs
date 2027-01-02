#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const STANDARD_PPQ: u64 = 960;
const MIN_PATTERN_STEPS: usize = 1;
const MAX_PATTERN_STEPS: usize = 64;
const MIN_RATCHET_COUNT: u8 = 1;
const MAX_RATCHET_COUNT: u8 = 16;
const MAX_PROBABILITY_BPS: u16 = 10_000;
const MAX_GATE_PERCENT: u16 = 100;
const MAX_VELOCITY_SCALE_PCT: u16 = 200;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_SUPPORTED_PPQ: u32 = 9_600;
const MAX_LOOP_EVALUATION_COUNT: u32 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatchetSpecError {
    InvalidStepCount {
        actual: usize,
        min: usize,
        max: usize,
    },
    StepIndexOutOfRange {
        index: usize,
        total: usize,
    },
    InvalidStepDuration {
        duration_ticks: u64,
    },
    InvalidRatchetCount {
        count: u8,
        min: u8,
        max: u8,
    },
    InvalidProbabilityBps {
        bps: u16,
        max: u16,
    },
    InvalidTrigConditionRatio {
        hit: u8,
        cycle: u8,
    },
    InvalidGatePercent {
        gate_pct: u16,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityScalePct {
        scale_pct: u16,
        max: u16,
    },
    InvalidSwingPercent {
        swing_pct: u16,
    },
    InvalidCustomWeights {
        expected: usize,
        actual: usize,
    },
    InvalidZeroWeightSum,
    InvalidPpq {
        actual: u32,
    },
    InvalidLoopCount {
        loops: u32,
    },
    DuplicateStepIndex {
        index: usize,
    },
    StepNotFound {
        index: usize,
    },
    ArithmeticOverflow,
}

impl fmt::Display for RatchetSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount { actual, min, max } => {
                write!(f, "步进数量无效：{actual}，允许范围为 {min}..={max}")
            }
            Self::StepIndexOutOfRange { index, total } => {
                write!(f, "步进索引越界：{index}，当前总步进数为 {total}")
            }
            Self::InvalidStepDuration { duration_ticks } => {
                write!(f, "步进时值无效：{duration_ticks} ticks，必须大于 0")
            }
            Self::InvalidRatchetCount { count, min, max } => {
                write!(f, "连击棘轮次数无效：{count}，允许范围为 {min}..={max}")
            }
            Self::InvalidProbabilityBps { bps, max } => {
                write!(f, "触发概率基点无效：{bps}，允许范围为 0..={max}")
            }
            Self::InvalidTrigConditionRatio { hit, cycle } => {
                write!(
                    f,
                    "条件触发比例无效：{hit}:{cycle}，需满足 1 <= 命中 <= 周期"
                )
            }
            Self::InvalidGatePercent { gate_pct } => {
                write!(f, "门限百分比无效：{gate_pct}%，允许范围为 1..=100")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高超出范围：{note}，允许范围为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度超出范围：{velocity}，允许范围为 1..=127")
            }
            Self::InvalidVelocityScalePct { scale_pct, max } => {
                write!(f, "力度缩放百分比无效：{scale_pct}%，允许范围为 1..={max}")
            }
            Self::InvalidSwingPercent { swing_pct } => {
                write!(f, "摇摆比例无效：{swing_pct}%，允许范围为 50..=75")
            }
            Self::InvalidCustomWeights { expected, actual } => {
                write!(
                    f,
                    "自定义时间权重长度不匹配：期望 {expected} 项，实际为 {actual} 项"
                )
            }
            Self::InvalidZeroWeightSum => {
                write!(f, "自定义时间权重总和必须大于 0")
            }
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "时间基准 PPQ 无效：{actual}，允许范围为 1..={MAX_SUPPORTED_PPQ}"
                )
            }
            Self::InvalidLoopCount { loops } => {
                write!(
                    f,
                    "循环评估次数无效：{loops}，允许范围为 1..={MAX_LOOP_EVALUATION_COUNT}"
                )
            }
            Self::DuplicateStepIndex { index } => {
                write!(f, "检测到重复的步进索引：{index}")
            }
            Self::StepNotFound { index } => {
                write!(f, "未找到索引为 {index} 的步进配置")
            }
            Self::ArithmeticOverflow => {
                write!(f, "步进时间或概率计算发生整数溢出")
            }
        }
    }
}

impl Error for RatchetSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatchetTimingCurve {
    Even,
    Accelerating,
    Decelerating,
    SwingPairs { swing_pct: u16 },
    CustomWeights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatchetVelocityCurve {
    Flat,
    RampUp { start_pct: u16, end_pct: u16 },
    RampDown { start_pct: u16, end_pct: u16 },
    AccentFirst { first_pct: u16, rest_pct: u16 },
    AccentLast { rest_pct: u16, last_pct: u16 },
    Alternating { odd_pct: u16, even_pct: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RatchetConfig {
    pub count: u8,
    pub timing_curve: RatchetTimingCurve,
    pub velocity_curve: RatchetVelocityCurve,
    pub gate_pct: u16,
    pub pitch_step_semitones: i8,
}

impl RatchetConfig {
    pub fn single_hit() -> Self {
        Self {
            count: 1,
            timing_curve: RatchetTimingCurve::Even,
            velocity_curve: RatchetVelocityCurve::Flat,
            gate_pct: 90,
            pitch_step_semitones: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrigCondition {
    Always,
    Probability { bps: u16 },
    FillOnly,
    NotFill,
    CycleRatio { hit: u8, cycle: u8 },
    FirstLoopOnly,
    AfterFirstLoop,
    PrevTriggered,
    PrevNotTriggered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepSpec {
    pub step_index: usize,
    pub enabled: bool,
    pub midi_note: u8,
    pub base_velocity: u8,
    pub duration_ticks: u64,
    pub micro_timing_ticks: i64,
    pub condition: TrigCondition,
    pub ratchet: RatchetConfig,
    pub custom_weights: Vec<u16>,
    pub retrigger_tie: bool,
}

impl StepSpec {
    pub fn new(step_index: usize, midi_note: u8, base_velocity: u8, duration_ticks: u64) -> Self {
        Self {
            step_index,
            enabled: true,
            midi_note,
            base_velocity,
            duration_ticks,
            micro_timing_ticks: 0,
            condition: TrigCondition::Always,
            ratchet: RatchetConfig::single_hit(),
            custom_weights: Vec::new(),
            retrigger_tie: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubStepEvent {
    pub parent_step_index: usize,
    pub sub_index: u8,
    pub sub_count: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub midi_note: u8,
    pub velocity: u8,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepEvalRecord {
    pub step_index: usize,
    pub loop_index: u32,
    pub triggered: bool,
    pub roll_bps: Option<u16>,
    pub skip_reason: Option<&'static str>,
    pub sub_events: Vec<SubStepEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvalContext {
    pub loop_index: u32,
    pub fill_active: bool,
    pub start_tick_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalSummary {
    pub track_id: u32,
    pub loop_index: u32,
    pub total_steps: usize,
    pub triggered_steps: usize,
    pub skipped_steps: usize,
    pub total_sub_events: usize,
    pub records: Vec<StepEvalRecord>,
    pub active_indices: BTreeSet<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbabilityStatsReport {
    pub step_index: usize,
    pub configured_bps: u16,
    pub total_loops: u32,
    pub triggered_count: u32,
    pub observed_bps: u16,
    pub drift_bps: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotDigest {
    pub step_count: usize,
    pub enabled_count: usize,
    pub total_ratchet_hits: u64,
    pub hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternRatchetSpec {
    pub track_id: u32,
    pub ppq: u32,
    pub step_count: usize,
    pub step_duration_ticks: u64,
    pub seed: u64,
    pub steps: BTreeMap<usize, StepSpec>,
}

impl PatternRatchetSpec {
    pub fn new(track_id: u32, step_count: usize, seed: u64) -> Result<Self, RatchetSpecError> {
        if !(MIN_PATTERN_STEPS..=MAX_PATTERN_STEPS).contains(&step_count) {
            return Err(RatchetSpecError::InvalidStepCount {
                actual: step_count,
                min: MIN_PATTERN_STEPS,
                max: MAX_PATTERN_STEPS,
            });
        }
        Ok(Self {
            track_id,
            ppq: STANDARD_PPQ as u32,
            step_count,
            step_duration_ticks: STANDARD_PPQ / 4,
            seed,
            steps: BTreeMap::new(),
        })
    }

    pub fn insert_step(&mut self, spec: StepSpec) -> Result<(), RatchetSpecError> {
        if spec.step_index >= self.step_count {
            return Err(RatchetSpecError::StepIndexOutOfRange {
                index: spec.step_index,
                total: self.step_count,
            });
        }
        if self.steps.contains_key(&spec.step_index) {
            return Err(RatchetSpecError::DuplicateStepIndex {
                index: spec.step_index,
            });
        }
        validate_step_spec(&spec)?;
        self.steps.insert(spec.step_index, spec);
        Ok(())
    }

    pub fn upsert_step(&mut self, spec: StepSpec) -> Result<(), RatchetSpecError> {
        if spec.step_index >= self.step_count {
            return Err(RatchetSpecError::StepIndexOutOfRange {
                index: spec.step_index,
                total: self.step_count,
            });
        }
        validate_step_spec(&spec)?;
        self.steps.insert(spec.step_index, spec);
        Ok(())
    }

    pub fn remove_step(&mut self, step_index: usize) -> Option<StepSpec> {
        self.steps.remove(&step_index)
    }

    pub fn set_step_duration_ticks(&mut self, duration_ticks: u64) -> Result<(), RatchetSpecError> {
        if duration_ticks == 0 {
            return Err(RatchetSpecError::InvalidStepDuration { duration_ticks });
        }
        self.step_duration_ticks = duration_ticks;
        Ok(())
    }
}

pub fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub fn compute_deterministic_roll_bps(
    seed: u64,
    track_id: u32,
    loop_index: u32,
    step_index: usize,
) -> u16 {
    let s1 = splitmix64(seed ^ u64::from(track_id));
    let s2 = splitmix64(s1 ^ u64::from(loop_index).rotate_left(17));
    let s3 = splitmix64(s2 ^ (step_index as u64).rotate_left(33));
    (s3 % u64::from(MAX_PROBABILITY_BPS)) as u16
}

pub fn normalize_legacy_step_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, RatchetSpecError> {
    if source_ppq == 0 || source_ppq > MAX_SUPPORTED_PPQ {
        return Err(RatchetSpecError::InvalidPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(STANDARD_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| RatchetSpecError::ArithmeticOverflow)
}

fn validate_velocity_pct(scale_pct: u16) -> Result<(), RatchetSpecError> {
    if scale_pct == 0 || scale_pct > MAX_VELOCITY_SCALE_PCT {
        return Err(RatchetSpecError::InvalidVelocityScalePct {
            scale_pct,
            max: MAX_VELOCITY_SCALE_PCT,
        });
    }
    Ok(())
}

pub fn validate_ratchet_config(config: &RatchetConfig) -> Result<(), RatchetSpecError> {
    if !(MIN_RATCHET_COUNT..=MAX_RATCHET_COUNT).contains(&config.count) {
        return Err(RatchetSpecError::InvalidRatchetCount {
            count: config.count,
            min: MIN_RATCHET_COUNT,
            max: MAX_RATCHET_COUNT,
        });
    }
    if config.gate_pct == 0 || config.gate_pct > MAX_GATE_PERCENT {
        return Err(RatchetSpecError::InvalidGatePercent {
            gate_pct: config.gate_pct,
        });
    }
    if let RatchetTimingCurve::SwingPairs { swing_pct } = config.timing_curve
        && !(50..=75).contains(&swing_pct)
    {
        return Err(RatchetSpecError::InvalidSwingPercent { swing_pct });
    }
    match config.velocity_curve {
        RatchetVelocityCurve::Flat => {}
        RatchetVelocityCurve::RampUp { start_pct, end_pct }
        | RatchetVelocityCurve::RampDown { start_pct, end_pct } => {
            validate_velocity_pct(start_pct)?;
            validate_velocity_pct(end_pct)?;
        }
        RatchetVelocityCurve::AccentFirst {
            first_pct,
            rest_pct,
        } => {
            validate_velocity_pct(first_pct)?;
            validate_velocity_pct(rest_pct)?;
        }
        RatchetVelocityCurve::AccentLast { rest_pct, last_pct } => {
            validate_velocity_pct(rest_pct)?;
            validate_velocity_pct(last_pct)?;
        }
        RatchetVelocityCurve::Alternating { odd_pct, even_pct } => {
            validate_velocity_pct(odd_pct)?;
            validate_velocity_pct(even_pct)?;
        }
    }
    Ok(())
}

pub fn validate_trig_condition(cond: TrigCondition) -> Result<(), RatchetSpecError> {
    match cond {
        TrigCondition::Probability { bps } if bps > MAX_PROBABILITY_BPS => {
            Err(RatchetSpecError::InvalidProbabilityBps {
                bps,
                max: MAX_PROBABILITY_BPS,
            })
        }
        TrigCondition::CycleRatio { hit, cycle } if cycle == 0 || hit == 0 || hit > cycle => {
            Err(RatchetSpecError::InvalidTrigConditionRatio { hit, cycle })
        }
        _ => Ok(()),
    }
}

pub fn validate_step_spec(spec: &StepSpec) -> Result<(), RatchetSpecError> {
    if spec.midi_note > MAX_MIDI_VALUE {
        return Err(RatchetSpecError::InvalidMidiNote {
            note: spec.midi_note,
        });
    }
    if spec.base_velocity == 0 || spec.base_velocity > MAX_MIDI_VALUE {
        return Err(RatchetSpecError::InvalidVelocity {
            velocity: spec.base_velocity,
        });
    }
    if spec.duration_ticks == 0 {
        return Err(RatchetSpecError::InvalidStepDuration {
            duration_ticks: spec.duration_ticks,
        });
    }
    validate_trig_condition(spec.condition)?;
    validate_ratchet_config(&spec.ratchet)?;
    if spec.ratchet.timing_curve == RatchetTimingCurve::CustomWeights {
        let expected = usize::from(spec.ratchet.count);
        if spec.custom_weights.len() != expected {
            return Err(RatchetSpecError::InvalidCustomWeights {
                expected,
                actual: spec.custom_weights.len(),
            });
        }
        let sum: u64 = spec.custom_weights.iter().map(|w| u64::from(*w)).sum();
        if sum == 0 {
            return Err(RatchetSpecError::InvalidZeroWeightSum);
        }
    }
    Ok(())
}

fn build_timing_weights(
    count: u8,
    curve: RatchetTimingCurve,
    custom_weights: &[u16],
) -> Result<Vec<u64>, RatchetSpecError> {
    let n = usize::from(count);
    let mut weights = Vec::with_capacity(n);
    match curve {
        RatchetTimingCurve::Even => {
            weights.resize(n, 100);
        }
        RatchetTimingCurve::Accelerating => {
            for idx in 0..n {
                weights.push(((n - idx) as u64) * 100);
            }
        }
        RatchetTimingCurve::Decelerating => {
            for idx in 0..n {
                weights.push(((idx + 1) as u64) * 100);
            }
        }
        RatchetTimingCurve::SwingPairs { swing_pct } => {
            if !(50..=75).contains(&swing_pct) {
                return Err(RatchetSpecError::InvalidSwingPercent { swing_pct });
            }
            let first = u64::from(swing_pct) * 2;
            let second = u64::from(100 - swing_pct) * 2;
            for idx in 0..n {
                if idx + 1 == n && n % 2 == 1 {
                    weights.push(100);
                } else if idx % 2 == 0 {
                    weights.push(first);
                } else {
                    weights.push(second);
                }
            }
        }
        RatchetTimingCurve::CustomWeights => {
            if custom_weights.len() != n {
                return Err(RatchetSpecError::InvalidCustomWeights {
                    expected: n,
                    actual: custom_weights.len(),
                });
            }
            for w in custom_weights {
                weights.push(u64::from(*w));
            }
        }
    }
    let total: u64 = weights.iter().sum();
    if total == 0 {
        return Err(RatchetSpecError::InvalidZeroWeightSum);
    }
    Ok(weights)
}

fn interpolate_pct(start_pct: u16, end_pct: u16, idx: usize, count: usize) -> u16 {
    if count <= 1 {
        return start_pct;
    }
    let span = (count - 1) as i64;
    let delta = i64::from(end_pct) - i64::from(start_pct);
    let offset = (delta * (idx as i64)) / span;
    let result = i64::from(start_pct) + offset;
    result.clamp(1, i64::from(MAX_VELOCITY_SCALE_PCT)) as u16
}

fn compute_sub_velocity(
    base_velocity: u8,
    curve: RatchetVelocityCurve,
    idx: usize,
    count: usize,
) -> (u8, bool) {
    let pct = match curve {
        RatchetVelocityCurve::Flat => 100,
        RatchetVelocityCurve::RampUp { start_pct, end_pct } => {
            interpolate_pct(start_pct, end_pct, idx, count)
        }
        RatchetVelocityCurve::RampDown { start_pct, end_pct } => {
            interpolate_pct(start_pct, end_pct, idx, count)
        }
        RatchetVelocityCurve::AccentFirst {
            first_pct,
            rest_pct,
        } => {
            if idx == 0 {
                first_pct
            } else {
                rest_pct
            }
        }
        RatchetVelocityCurve::AccentLast { rest_pct, last_pct } => {
            if idx + 1 == count {
                last_pct
            } else {
                rest_pct
            }
        }
        RatchetVelocityCurve::Alternating { odd_pct, even_pct } => {
            if idx % 2 == 0 {
                odd_pct
            } else {
                even_pct
            }
        }
    };
    let scaled = (u32::from(base_velocity) * u32::from(pct) + 50) / 100;
    let velocity = scaled.clamp(1, u32::from(MAX_MIDI_VALUE)) as u8;
    let accented = pct > 100;
    (velocity, accented)
}

fn apply_micro_timing(base_tick: u64, delta_ticks: i64) -> u64 {
    if delta_ticks >= 0 {
        base_tick.saturating_add(delta_ticks as u64)
    } else {
        base_tick.saturating_sub(delta_ticks.unsigned_abs())
    }
}

pub fn expand_ratchet_sub_steps(
    step: &StepSpec,
    step_start_tick: u64,
) -> Result<Vec<SubStepEvent>, RatchetSpecError> {
    validate_step_spec(step)?;
    let count = step.ratchet.count;
    let n = usize::from(count);
    let weights = build_timing_weights(count, step.ratchet.timing_curve, &step.custom_weights)?;
    let weight_sum: u128 = weights.iter().map(|w| u128::from(*w)).sum();
    let total_dur = u128::from(step.duration_ticks);
    let adjusted_start = apply_micro_timing(step_start_tick, step.micro_timing_ticks);

    let mut events = Vec::with_capacity(n);
    let mut cumulative_weight: u128 = 0;

    for (idx, weight) in weights.iter().enumerate() {
        let start_offset_u128 = (cumulative_weight * total_dur) / weight_sum;
        let next_cumulative = cumulative_weight
            .checked_add(u128::from(*weight))
            .ok_or(RatchetSpecError::ArithmeticOverflow)?;
        let end_offset_u128 = (next_cumulative * total_dur) / weight_sum;
        cumulative_weight = next_cumulative;

        let start_offset =
            u64::try_from(start_offset_u128).map_err(|_| RatchetSpecError::ArithmeticOverflow)?;
        let raw_span_u128 = end_offset_u128.saturating_sub(start_offset_u128);
        let raw_span = u64::try_from(raw_span_u128)
            .map_err(|_| RatchetSpecError::ArithmeticOverflow)?
            .max(1);

        let gate_dur = if step.retrigger_tie && idx + 1 == n {
            raw_span
        } else {
            ((u128::from(raw_span) * u128::from(step.ratchet.gate_pct)) / 100)
                .max(1)
                .min(u128::from(raw_span)) as u64
        };

        let pitched_note = (i16::from(step.midi_note)
            + i16::from(step.ratchet.pitch_step_semitones) * (idx as i16))
            .clamp(0, i16::from(MAX_MIDI_VALUE)) as u8;

        let (velocity, accented) =
            compute_sub_velocity(step.base_velocity, step.ratchet.velocity_curve, idx, n);

        events.push(SubStepEvent {
            parent_step_index: step.step_index,
            sub_index: idx as u8,
            sub_count: count,
            start_tick: adjusted_start.saturating_add(start_offset),
            duration_ticks: gate_dur,
            midi_note: pitched_note,
            velocity,
            accented,
        });
    }

    Ok(events)
}

pub fn evaluate_condition(
    cond: TrigCondition,
    ctx: EvalContext,
    prev_triggered: bool,
    roll_bps: u16,
) -> (bool, Option<&'static str>) {
    match cond {
        TrigCondition::Always => (true, None),
        TrigCondition::Probability { bps } => {
            if bps >= MAX_PROBABILITY_BPS {
                (true, None)
            } else if bps == 0 {
                (false, Some("概率为零跳过"))
            } else if roll_bps < bps {
                (true, None)
            } else {
                (false, Some("未命中概率阈值"))
            }
        }
        TrigCondition::FillOnly => {
            if ctx.fill_active {
                (true, None)
            } else {
                (false, Some("非加花模式跳过"))
            }
        }
        TrigCondition::NotFill => {
            if !ctx.fill_active {
                (true, None)
            } else {
                (false, Some("加花模式下抑制"))
            }
        }
        TrigCondition::CycleRatio { hit, cycle } => {
            let phase = ((ctx.loop_index % u32::from(cycle)) + 1) as u8;
            if phase == hit {
                (true, None)
            } else {
                (false, Some("未命中周期比例"))
            }
        }
        TrigCondition::FirstLoopOnly => {
            if ctx.loop_index == 0 {
                (true, None)
            } else {
                (false, Some("仅首轮循环触发"))
            }
        }
        TrigCondition::AfterFirstLoop => {
            if ctx.loop_index > 0 {
                (true, None)
            } else {
                (false, Some("首轮循环跳过"))
            }
        }
        TrigCondition::PrevTriggered => {
            if prev_triggered {
                (true, None)
            } else {
                (false, Some("前一步未触发"))
            }
        }
        TrigCondition::PrevNotTriggered => {
            if !prev_triggered {
                (true, None)
            } else {
                (false, Some("前一步已触发"))
            }
        }
    }
}

pub fn evaluate_pattern_loop(
    pattern: &PatternRatchetSpec,
    ctx: EvalContext,
) -> Result<EvalSummary, RatchetSpecError> {
    if pattern.ppq == 0 || pattern.ppq > MAX_SUPPORTED_PPQ {
        return Err(RatchetSpecError::InvalidPpq {
            actual: pattern.ppq,
        });
    }
    if !(MIN_PATTERN_STEPS..=MAX_PATTERN_STEPS).contains(&pattern.step_count) {
        return Err(RatchetSpecError::InvalidStepCount {
            actual: pattern.step_count,
            min: MIN_PATTERN_STEPS,
            max: MAX_PATTERN_STEPS,
        });
    }
    if pattern.step_duration_ticks == 0 {
        return Err(RatchetSpecError::InvalidStepDuration {
            duration_ticks: pattern.step_duration_ticks,
        });
    }

    let mut records = Vec::with_capacity(pattern.steps.len());
    let mut active_indices = BTreeSet::new();
    let mut prev_triggered = false;
    let mut triggered_steps = 0usize;
    let mut skipped_steps = 0usize;
    let mut total_sub_events = 0usize;

    for (&step_index, step) in &pattern.steps {
        if step_index >= pattern.step_count {
            return Err(RatchetSpecError::StepIndexOutOfRange {
                index: step_index,
                total: pattern.step_count,
            });
        }
        if !step.enabled {
            records.push(StepEvalRecord {
                step_index,
                loop_index: ctx.loop_index,
                triggered: false,
                roll_bps: None,
                skip_reason: Some("步进已禁用"),
                sub_events: Vec::new(),
            });
            prev_triggered = false;
            skipped_steps += 1;
            continue;
        }

        let roll = match step.condition {
            TrigCondition::Probability { .. } => Some(compute_deterministic_roll_bps(
                pattern.seed,
                pattern.track_id,
                ctx.loop_index,
                step_index,
            )),
            _ => None,
        };
        let roll_val = roll.unwrap_or(0);
        let (should_fire, reason) =
            evaluate_condition(step.condition, ctx, prev_triggered, roll_val);

        if !should_fire {
            records.push(StepEvalRecord {
                step_index,
                loop_index: ctx.loop_index,
                triggered: false,
                roll_bps: roll,
                skip_reason: reason,
                sub_events: Vec::new(),
            });
            prev_triggered = false;
            skipped_steps += 1;
            continue;
        }

        let step_start_tick = ctx
            .start_tick_offset
            .checked_add(
                (step_index as u64)
                    .checked_mul(pattern.step_duration_ticks)
                    .ok_or(RatchetSpecError::ArithmeticOverflow)?,
            )
            .ok_or(RatchetSpecError::ArithmeticOverflow)?;

        let sub_events = expand_ratchet_sub_steps(step, step_start_tick)?;
        total_sub_events += sub_events.len();
        triggered_steps += 1;
        prev_triggered = true;
        active_indices.insert(step_index);

        records.push(StepEvalRecord {
            step_index,
            loop_index: ctx.loop_index,
            triggered: true,
            roll_bps: roll,
            skip_reason: None,
            sub_events,
        });
    }

    Ok(EvalSummary {
        track_id: pattern.track_id,
        loop_index: ctx.loop_index,
        total_steps: pattern.steps.len(),
        triggered_steps,
        skipped_steps,
        total_sub_events,
        records,
        active_indices,
    })
}

pub fn evaluate_multi_loop_stats(
    pattern: &PatternRatchetSpec,
    step_index: usize,
    loops: u32,
    fill_active: bool,
) -> Result<ProbabilityStatsReport, RatchetSpecError> {
    if loops == 0 || loops > MAX_LOOP_EVALUATION_COUNT {
        return Err(RatchetSpecError::InvalidLoopCount { loops });
    }
    let step = pattern
        .steps
        .get(&step_index)
        .ok_or(RatchetSpecError::StepNotFound { index: step_index })?;
    let configured_bps = match step.condition {
        TrigCondition::Probability { bps } => bps,
        TrigCondition::Always => MAX_PROBABILITY_BPS,
        _ => MAX_PROBABILITY_BPS,
    };

    let mut triggered_count: u32 = 0;
    for loop_index in 0..loops {
        let ctx = EvalContext {
            loop_index,
            fill_active,
            start_tick_offset: 0,
        };
        let roll =
            compute_deterministic_roll_bps(pattern.seed, pattern.track_id, loop_index, step_index);
        let (fired, _) = evaluate_condition(step.condition, ctx, false, roll);
        if step.enabled && fired {
            triggered_count += 1;
        }
    }

    let observed_bps =
        ((u64::from(triggered_count) * u64::from(MAX_PROBABILITY_BPS)) / u64::from(loops)) as u16;
    let drift_bps = i32::from(observed_bps) - i32::from(configured_bps);

    Ok(ProbabilityStatsReport {
        step_index,
        configured_bps,
        total_loops: loops,
        triggered_count,
        observed_bps,
        drift_bps,
    })
}

pub fn compute_pattern_digest(pattern: &PatternRatchetSpec) -> SnapshotDigest {
    let mut hash = splitmix64(pattern.seed ^ u64::from(pattern.track_id));
    hash = splitmix64(hash ^ (pattern.step_count as u64));
    hash = splitmix64(hash ^ u64::from(pattern.ppq));
    let mut enabled_count = 0usize;
    let mut total_ratchet_hits = 0u64;

    for (&idx, step) in &pattern.steps {
        hash = splitmix64(hash ^ (idx as u64));
        hash = splitmix64(hash ^ u64::from(step.midi_note));
        hash = splitmix64(hash ^ u64::from(step.base_velocity));
        hash = splitmix64(hash ^ u64::from(step.ratchet.count));
        if step.enabled {
            enabled_count += 1;
            total_ratchet_hits = total_ratchet_hits.saturating_add(u64::from(step.ratchet.count));
            hash = splitmix64(hash ^ 0xA5A5_5A5A);
        }
    }

    SnapshotDigest {
        step_count: pattern.steps.len(),
        enabled_count,
        total_ratchet_hits,
        hash,
    }
}
