#[cfg(test)]
mod tests;

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MAX_STEPS: u16 = 256;
const MAX_RATCHETS: u8 = 16;
const MAX_PERMILLE: u16 = 1000;
const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const DEFAULT_MAX_LANES: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EuclideanPolyrhythmError {
    InvalidStepCount {
        lane_id: String,
        steps: u16,
    },
    InvalidPulseCount {
        lane_id: String,
        pulses: u16,
        steps: u16,
    },
    InvalidLaneId,
    DuplicateLaneId {
        lane_id: String,
    },
    EmptySequencer,
    TooManyLanes {
        count: usize,
        max: usize,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSwing {
        permille: u16,
    },
    InvalidProbability {
        lane_id: String,
        step: u16,
        probability_permille: u16,
    },
    InvalidRatchetCount {
        lane_id: String,
        step: u16,
        ratchets: u8,
    },
    InvalidRatchetDecay {
        lane_id: String,
        step: u16,
        decay_permille: u16,
    },
    InvalidMicroOffset {
        lane_id: String,
        step: u16,
        offset_ticks: i16,
        limit_ticks: i16,
    },
    InvalidMicroOffsetLimit {
        limit_ticks: i16,
    },
    InvalidVelocity {
        lane_id: String,
        velocity: u8,
    },
    InvalidGate {
        lane_id: String,
        gate_permille: u16,
    },
    InvalidStepIndex {
        lane_id: String,
        step: u16,
        steps: u16,
    },
    InvalidNoteNumber {
        lane_id: String,
        note: u8,
    },
    InvalidChannel {
        lane_id: String,
        channel: u8,
    },
    InvalidDivider {
        lane_id: String,
        numerator: u16,
        denominator: u16,
    },
    InvalidCycleTicks {
        ticks: u64,
    },
    Overflow {
        context: &'static str,
    },
    LaneNotFound {
        lane_id: String,
    },
}

impl fmt::Display for EuclideanPolyrhythmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount { lane_id, steps } => {
                write!(
                    f,
                    "泳道 {lane_id} 的步长无效: {steps}，有效范围为 1..={MAX_STEPS}"
                )
            }
            Self::InvalidPulseCount {
                lane_id,
                pulses,
                steps,
            } => {
                write!(f, "泳道 {lane_id} 的脉冲数 {pulses} 超出步长 {steps}")
            }
            Self::InvalidLaneId => write!(f, "泳道标识不能为空或仅包含空白字符"),
            Self::DuplicateLaneId { lane_id } => write!(f, "泳道标识重复: {lane_id}"),
            Self::EmptySequencer => write!(f, "步进音序器至少需要包含一条泳道"),
            Self::TooManyLanes { count, max } => {
                write!(f, "泳道数量 {count} 超过上限 {max}")
            }
            Self::InvalidPpq { ppq } => write!(f, "每四分音符刻度数无效: {ppq}，必须大于 0"),
            Self::InvalidSwing { permille } => {
                write!(
                    f,
                    "摇摆比例无效: {permille}，有效范围为 {MIN_SWING_PERMILLE}..={MAX_SWING_PERMILLE}"
                )
            }
            Self::InvalidProbability {
                lane_id,
                step,
                probability_permille,
            } => {
                write!(
                    f,
                    "泳道 {lane_id} 第 {step} 步触发概率无效: {probability_permille}，有效范围为 0..={MAX_PERMILLE}"
                )
            }
            Self::InvalidRatchetCount {
                lane_id,
                step,
                ratchets,
            } => {
                write!(
                    f,
                    "泳道 {lane_id} 第 {step} 步棘轮连击次数无效: {ratchets}，有效范围为 1..={MAX_RATCHETS}"
                )
            }
            Self::InvalidRatchetDecay {
                lane_id,
                step,
                decay_permille,
            } => {
                write!(
                    f,
                    "泳道 {lane_id} 第 {step} 步棘轮衰减系数无效: {decay_permille}，有效范围为 0..={MAX_PERMILLE}"
                )
            }
            Self::InvalidMicroOffset {
                lane_id,
                step,
                offset_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "泳道 {lane_id} 第 {step} 步微偏移 {offset_ticks} 超出范围 ±{limit_ticks}"
                )
            }
            Self::InvalidMicroOffsetLimit { limit_ticks } => {
                write!(f, "微偏移上限无效: {limit_ticks}，不能为负数")
            }
            Self::InvalidVelocity { lane_id, velocity } => {
                write!(
                    f,
                    "泳道 {lane_id} 力度无效: {velocity}，有效范围为 1..={MAX_MIDI_VALUE}"
                )
            }
            Self::InvalidGate {
                lane_id,
                gate_permille,
            } => {
                write!(
                    f,
                    "泳道 {lane_id} 门限比例无效: {gate_permille}，有效范围为 1..={MAX_PERMILLE}"
                )
            }
            Self::InvalidStepIndex {
                lane_id,
                step,
                steps,
            } => {
                write!(f, "泳道 {lane_id} 步进索引 {step} 越界，当前步长为 {steps}")
            }
            Self::InvalidNoteNumber { lane_id, note } => {
                write!(
                    f,
                    "泳道 {lane_id} 音符号无效: {note}，有效范围为 0..={MAX_MIDI_VALUE}"
                )
            }
            Self::InvalidChannel { lane_id, channel } => {
                write!(
                    f,
                    "泳道 {lane_id} 通道号无效: {channel}，有效范围为 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidDivider {
                lane_id,
                numerator,
                denominator,
            } => {
                write!(f, "泳道 {lane_id} 分频比例无效: {numerator}/{denominator}")
            }
            Self::InvalidCycleTicks { ticks } => {
                write!(f, "循环周期刻度数无效: {ticks}，必须大于 0")
            }
            Self::Overflow { context } => {
                write!(f, "数值计算溢出: {context}")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到指定泳道: {lane_id}")
            }
        }
    }
}

impl Error for EuclideanPolyrhythmError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StepDivision {
    pub numerator: u16,
    pub denominator: u16,
}

impl StepDivision {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, EuclideanPolyrhythmError> {
        if numerator == 0 || denominator == 0 {
            return Err(EuclideanPolyrhythmError::InvalidDivider {
                lane_id: String::from("全局"),
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        }
        .normalized())
    }

    pub fn quarter() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }

    pub fn eighth() -> Self {
        Self {
            numerator: 1,
            denominator: 2,
        }
    }

    pub fn sixteenth() -> Self {
        Self {
            numerator: 1,
            denominator: 4,
        }
    }

    pub fn triplet_eighth() -> Self {
        Self {
            numerator: 1,
            denominator: 3,
        }
    }

    pub fn normalized(self) -> Self {
        let g = gcd_u64(u64::from(self.numerator), u64::from(self.denominator));
        if g == 0 {
            return self;
        }
        Self {
            numerator: (u64::from(self.numerator) / g) as u16,
            denominator: (u64::from(self.denominator) / g) as u16,
        }
    }

    pub fn ticks_per_step(self, ppq: u32, lane_id: &str) -> Result<u64, EuclideanPolyrhythmError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(EuclideanPolyrhythmError::InvalidDivider {
                lane_id: lane_id.to_owned(),
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let num = u64::from(ppq)
            .checked_mul(u64::from(self.numerator))
            .ok_or(EuclideanPolyrhythmError::Overflow {
                context: "步长刻度乘法",
            })?;
        let ticks = num / u64::from(self.denominator);
        if ticks == 0 {
            return Err(EuclideanPolyrhythmError::InvalidCycleTicks { ticks: 0 });
        }
        Ok(ticks)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepModifier {
    pub probability_permille: u16,
    pub ratchet_count: u8,
    pub ratchet_decay_permille: u16,
    pub micro_offset_ticks: i16,
    pub velocity_override: Option<u8>,
    pub accent: bool,
    pub muted: bool,
}

impl Default for StepModifier {
    fn default() -> Self {
        Self {
            probability_permille: MAX_PERMILLE,
            ratchet_count: 1,
            ratchet_decay_permille: MAX_PERMILLE,
            micro_offset_ticks: 0,
            velocity_override: None,
            accent: false,
            muted: false,
        }
    }
}

impl StepModifier {
    pub fn validate(
        &self,
        lane_id: &str,
        step: u16,
        max_micro_offset_ticks: i16,
    ) -> Result<(), EuclideanPolyrhythmError> {
        if self.probability_permille > MAX_PERMILLE {
            return Err(EuclideanPolyrhythmError::InvalidProbability {
                lane_id: lane_id.to_owned(),
                step,
                probability_permille: self.probability_permille,
            });
        }
        if self.ratchet_count == 0 || self.ratchet_count > MAX_RATCHETS {
            return Err(EuclideanPolyrhythmError::InvalidRatchetCount {
                lane_id: lane_id.to_owned(),
                step,
                ratchets: self.ratchet_count,
            });
        }
        if self.ratchet_decay_permille > MAX_PERMILLE {
            return Err(EuclideanPolyrhythmError::InvalidRatchetDecay {
                lane_id: lane_id.to_owned(),
                step,
                decay_permille: self.ratchet_decay_permille,
            });
        }
        let abs_offset = self.micro_offset_ticks.unsigned_abs();
        let abs_limit = max_micro_offset_ticks.unsigned_abs();
        if abs_offset > abs_limit {
            return Err(EuclideanPolyrhythmError::InvalidMicroOffset {
                lane_id: lane_id.to_owned(),
                step,
                offset_ticks: self.micro_offset_ticks,
                limit_ticks: max_micro_offset_ticks,
            });
        }
        if let Some(velocity) = self.velocity_override
            && (velocity == 0 || velocity > MAX_MIDI_VALUE)
        {
            return Err(EuclideanPolyrhythmError::InvalidVelocity {
                lane_id: lane_id.to_owned(),
                velocity,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EuclideanPattern {
    steps: u16,
    pulses: u16,
    rotation: i32,
    base_pattern: Vec<bool>,
    rotated_pattern: Vec<bool>,
}

impl EuclideanPattern {
    pub fn new(
        lane_id: &str,
        steps: u16,
        pulses: u16,
        rotation: i32,
    ) -> Result<Self, EuclideanPolyrhythmError> {
        let base_pattern = bjorklund_distribution(lane_id, steps, pulses)?;
        let rotated_pattern = rotate_pattern(&base_pattern, rotation);
        Ok(Self {
            steps,
            pulses,
            rotation,
            base_pattern,
            rotated_pattern,
        })
    }

    pub fn steps(&self) -> u16 {
        self.steps
    }

    pub fn pulses(&self) -> u16 {
        self.pulses
    }

    pub fn rotation(&self) -> i32 {
        self.rotation
    }

    pub fn base_bits(&self) -> &[bool] {
        &self.base_pattern
    }

    pub fn bits(&self) -> &[bool] {
        &self.rotated_pattern
    }

    pub fn is_active(&self, step: u16) -> bool {
        if self.steps == 0 {
            return false;
        }
        let idx = usize::from(step % self.steps);
        self.rotated_pattern.get(idx).copied().unwrap_or(false)
    }

    pub fn active_indices(&self) -> Vec<u16> {
        let mut indices = Vec::with_capacity(usize::from(self.pulses));
        for (idx, active) in self.rotated_pattern.iter().copied().enumerate() {
            if active {
                indices.push(idx as u16);
            }
        }
        indices
    }

    pub fn density_permille(&self) -> u16 {
        if self.steps == 0 {
            return 0;
        }
        ((u32::from(self.pulses) * u32::from(MAX_PERMILLE)) / u32::from(self.steps)) as u16
    }

    pub fn rotate(&self, delta: i32) -> Self {
        let next_rotation = self.rotation.wrapping_add(delta);
        let rotated_pattern = rotate_pattern(&self.base_pattern, next_rotation);
        Self {
            steps: self.steps,
            pulses: self.pulses,
            rotation: next_rotation,
            base_pattern: self.base_pattern.clone(),
            rotated_pattern,
        }
    }

    pub fn complement(&self) -> Self {
        let base_pattern: Vec<bool> = self.base_pattern.iter().copied().map(|v| !v).collect();
        let rotated_pattern = rotate_pattern(&base_pattern, self.rotation);
        let pulses = self.steps.saturating_sub(self.pulses);
        Self {
            steps: self.steps,
            pulses,
            rotation: self.rotation,
            base_pattern,
            rotated_pattern,
        }
    }

    pub fn inter_onset_intervals(&self) -> Vec<u16> {
        let indices = self.active_indices();
        if indices.is_empty() {
            return Vec::new();
        }
        if indices.len() == 1 {
            return vec![self.steps];
        }
        let mut intervals = Vec::with_capacity(indices.len());
        for i in 0..indices.len() {
            let current = indices[i];
            let next = if i + 1 < indices.len() {
                indices[i + 1]
            } else {
                indices[0] + self.steps
            };
            intervals.push(next - current);
        }
        intervals
    }

    pub fn is_maximally_even(&self) -> bool {
        let intervals = self.inter_onset_intervals();
        if intervals.len() <= 1 {
            return true;
        }
        let mut min_gap = u16::MAX;
        let mut max_gap = 0u16;
        for gap in intervals {
            if gap < min_gap {
                min_gap = gap;
            }
            if gap > max_gap {
                max_gap = gap;
            }
        }
        max_gap.saturating_sub(min_gap) <= 1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyrhythmLane {
    pub lane_id: String,
    pub midi_note: u8,
    pub channel: u8,
    pub base_velocity: u8,
    pub accent_boost: u8,
    pub gate_permille: u16,
    pub division: StepDivision,
    pub pattern: EuclideanPattern,
    pub modifiers: BTreeMap<u16, StepModifier>,
    pub muted: bool,
    pub solo: bool,
}

impl PolyrhythmLane {
    pub fn new(
        lane_id: impl Into<String>,
        midi_note: u8,
        channel: u8,
        base_velocity: u8,
        division: StepDivision,
        steps: u16,
        pulses: u16,
        rotation: i32,
    ) -> Result<Self, EuclideanPolyrhythmError> {
        let lane_id = lane_id.into();
        if lane_id.trim().is_empty() {
            return Err(EuclideanPolyrhythmError::InvalidLaneId);
        }
        let pattern = EuclideanPattern::new(&lane_id, steps, pulses, rotation)?;
        let lane = Self {
            lane_id,
            midi_note,
            channel,
            base_velocity,
            accent_boost: 20,
            gate_permille: 500,
            division,
            pattern,
            modifiers: BTreeMap::new(),
            muted: false,
            solo: false,
        };
        lane.validate(240)?;
        Ok(lane)
    }

    pub fn set_modifier(
        &mut self,
        step: u16,
        modifier: StepModifier,
        max_micro_offset_ticks: i16,
    ) -> Result<(), EuclideanPolyrhythmError> {
        if step >= self.pattern.steps() {
            return Err(EuclideanPolyrhythmError::InvalidStepIndex {
                lane_id: self.lane_id.clone(),
                step,
                steps: self.pattern.steps(),
            });
        }
        modifier.validate(&self.lane_id, step, max_micro_offset_ticks)?;
        self.modifiers.insert(step, modifier);
        Ok(())
    }

    pub fn validate(&self, max_micro_offset_ticks: i16) -> Result<(), EuclideanPolyrhythmError> {
        if self.lane_id.trim().is_empty() {
            return Err(EuclideanPolyrhythmError::InvalidLaneId);
        }
        if self.midi_note > MAX_MIDI_VALUE {
            return Err(EuclideanPolyrhythmError::InvalidNoteNumber {
                lane_id: self.lane_id.clone(),
                note: self.midi_note,
            });
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(EuclideanPolyrhythmError::InvalidChannel {
                lane_id: self.lane_id.clone(),
                channel: self.channel,
            });
        }
        if self.base_velocity == 0 || self.base_velocity > MAX_MIDI_VALUE {
            return Err(EuclideanPolyrhythmError::InvalidVelocity {
                lane_id: self.lane_id.clone(),
                velocity: self.base_velocity,
            });
        }
        if self.gate_permille == 0 || self.gate_permille > MAX_PERMILLE {
            return Err(EuclideanPolyrhythmError::InvalidGate {
                lane_id: self.lane_id.clone(),
                gate_permille: self.gate_permille,
            });
        }
        if self.division.numerator == 0 || self.division.denominator == 0 {
            return Err(EuclideanPolyrhythmError::InvalidDivider {
                lane_id: self.lane_id.clone(),
                numerator: self.division.numerator,
                denominator: self.division.denominator,
            });
        }
        if self.pattern.steps() == 0 || self.pattern.steps() > MAX_STEPS {
            return Err(EuclideanPolyrhythmError::InvalidStepCount {
                lane_id: self.lane_id.clone(),
                steps: self.pattern.steps(),
            });
        }
        if self.pattern.pulses() > self.pattern.steps() {
            return Err(EuclideanPolyrhythmError::InvalidPulseCount {
                lane_id: self.lane_id.clone(),
                pulses: self.pattern.pulses(),
                steps: self.pattern.steps(),
            });
        }
        for (step, modifier) in &self.modifiers {
            if *step >= self.pattern.steps() {
                return Err(EuclideanPolyrhythmError::InvalidStepIndex {
                    lane_id: self.lane_id.clone(),
                    step: *step,
                    steps: self.pattern.steps(),
                });
            }
            modifier.validate(&self.lane_id, *step, max_micro_offset_ticks)?;
        }
        Ok(())
    }

    pub fn loop_ticks(&self, ppq: u32) -> Result<u64, EuclideanPolyrhythmError> {
        let step_ticks = self.division.ticks_per_step(ppq, &self.lane_id)?;
        let total = step_ticks
            .checked_mul(u64::from(self.pattern.steps()))
            .ok_or(EuclideanPolyrhythmError::Overflow {
                context: "泳道循环刻度乘法",
            })?;
        if total == 0 {
            return Err(EuclideanPolyrhythmError::InvalidCycleTicks { ticks: 0 });
        }
        Ok(total)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyrhythmConfig {
    pub ppq: u32,
    pub swing_permille: u16,
    pub max_micro_offset_ticks: i16,
    pub max_lanes: usize,
    pub seed: u64,
    pub lanes: BTreeMap<String, PolyrhythmLane>,
}

impl PolyrhythmConfig {
    pub fn new(ppq: u32, seed: u64) -> Result<Self, EuclideanPolyrhythmError> {
        if ppq == 0 {
            return Err(EuclideanPolyrhythmError::InvalidPpq { ppq });
        }
        Ok(Self {
            ppq,
            swing_permille: MIN_SWING_PERMILLE,
            max_micro_offset_ticks: 240,
            max_lanes: DEFAULT_MAX_LANES,
            seed,
            lanes: BTreeMap::new(),
        })
    }

    pub fn add_lane(&mut self, lane: PolyrhythmLane) -> Result<(), EuclideanPolyrhythmError> {
        lane.validate(self.max_micro_offset_ticks)?;
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(EuclideanPolyrhythmError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        if self.lanes.len() >= self.max_lanes {
            return Err(EuclideanPolyrhythmError::TooManyLanes {
                count: self.lanes.len() + 1,
                max: self.max_lanes,
            });
        }
        self.lanes.insert(lane.lane_id.clone(), lane);
        Ok(())
    }

    pub fn remove_lane(
        &mut self,
        lane_id: &str,
    ) -> Result<PolyrhythmLane, EuclideanPolyrhythmError> {
        self.lanes
            .remove(lane_id)
            .ok_or_else(|| EuclideanPolyrhythmError::LaneNotFound {
                lane_id: lane_id.to_owned(),
            })
    }

    pub fn validate(&self) -> Result<(), EuclideanPolyrhythmError> {
        if self.ppq == 0 {
            return Err(EuclideanPolyrhythmError::InvalidPpq { ppq: self.ppq });
        }
        if self.swing_permille < MIN_SWING_PERMILLE || self.swing_permille > MAX_SWING_PERMILLE {
            return Err(EuclideanPolyrhythmError::InvalidSwing {
                permille: self.swing_permille,
            });
        }
        if self.max_micro_offset_ticks < 0 {
            return Err(EuclideanPolyrhythmError::InvalidMicroOffsetLimit {
                limit_ticks: self.max_micro_offset_ticks,
            });
        }
        if self.lanes.is_empty() {
            return Err(EuclideanPolyrhythmError::EmptySequencer);
        }
        if self.lanes.len() > self.max_lanes {
            return Err(EuclideanPolyrhythmError::TooManyLanes {
                count: self.lanes.len(),
                max: self.max_lanes,
            });
        }
        for (key, lane) in &self.lanes {
            if key != &lane.lane_id {
                return Err(EuclideanPolyrhythmError::DuplicateLaneId {
                    lane_id: lane.lane_id.clone(),
                });
            }
            lane.validate(self.max_micro_offset_ticks)?;
        }
        Ok(())
    }

    pub fn lcm_step_period(&self) -> Result<u64, EuclideanPolyrhythmError> {
        self.validate()?;
        let mut period = 1u64;
        for lane in self.lanes.values() {
            period = checked_lcm_u64(period, u64::from(lane.pattern.steps()))?;
        }
        Ok(period)
    }

    pub fn lcm_tick_period(&self) -> Result<u64, EuclideanPolyrhythmError> {
        self.validate()?;
        let mut period = 1u64;
        for lane in self.lanes.values() {
            let lane_ticks = lane.loop_ticks(self.ppq)?;
            period = checked_lcm_u64(period, lane_ticks)?;
        }
        Ok(period)
    }

    pub fn active_lane_ids(&self) -> BTreeSet<String> {
        let any_solo = self.lanes.values().any(|lane| lane.solo);
        let mut active = BTreeSet::new();
        for (id, lane) in &self.lanes {
            let enabled = if any_solo { lane.solo } else { !lane.muted };
            if enabled {
                active.insert(id.clone());
            }
        }
        active
    }

    pub fn compile_cycle(&self, cycle_index: u64) -> Result<CycleReport, EuclideanPolyrhythmError> {
        self.validate()?;
        let total_cycle_steps = self.lcm_step_period()?;
        let total_cycle_ticks = self.lcm_tick_period()?;
        let active_ids = self.active_lane_ids();

        let mut events = Vec::new();
        let mut hits_per_lane = BTreeMap::new();
        let mut lane_cycles_in_master = BTreeMap::new();
        let mut density_by_lane_permille = BTreeMap::new();
        let mut tick_lane_occupancy: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();

        for (lane_id, lane) in &self.lanes {
            density_by_lane_permille.insert(lane_id.clone(), lane.pattern.density_permille());
            let lane_ticks = lane.loop_ticks(self.ppq)?;
            let repetitions = total_cycle_ticks / lane_ticks;
            lane_cycles_in_master.insert(lane_id.clone(), repetitions);

            if !active_ids.contains(lane_id) {
                hits_per_lane.insert(lane_id.clone(), 0);
                continue;
            }

            let step_ticks = lane.division.ticks_per_step(self.ppq, lane_id)?;
            let steps = lane.pattern.steps();
            let lane_hash = fnv1a_64(lane_id);
            let mut lane_hits = 0usize;

            for rep in 0..repetitions {
                let rep_base_tick =
                    rep.checked_mul(lane_ticks)
                        .ok_or(EuclideanPolyrhythmError::Overflow {
                            context: "泳道重复基址刻度",
                        })?;
                let rep_step_base = rep.checked_mul(u64::from(steps)).ok_or(
                    EuclideanPolyrhythmError::Overflow {
                        context: "泳道重复步进基址",
                    },
                )?;

                for step in 0..steps {
                    if !lane.pattern.is_active(step) {
                        continue;
                    }
                    let default_mod = StepModifier::default();
                    let modifier = lane.modifiers.get(&step).unwrap_or(&default_mod);
                    if modifier.muted || modifier.probability_permille == 0 {
                        continue;
                    }
                    let global_step = rep_step_base + u64::from(step);
                    if modifier.probability_permille < MAX_PERMILLE {
                        let roll = deterministic_roll_permille(
                            self.seed,
                            cycle_index,
                            lane_hash,
                            global_step,
                        );
                        if roll >= modifier.probability_permille {
                            continue;
                        }
                    }

                    let base_step_tick = rep_base_tick
                        .checked_add(u64::from(step) * step_ticks)
                        .ok_or(EuclideanPolyrhythmError::Overflow {
                            context: "步进起始刻度",
                        })?;
                    let swing_shift = compute_swing_offset(step, step_ticks, self.swing_permille);
                    let combined_offset = i64::from(modifier.micro_offset_ticks) + swing_shift;
                    let step_start_tick = apply_signed_offset(base_step_tick, combined_offset);

                    let ratchet_count = modifier.ratchet_count;
                    let sub_step_ticks = (step_ticks / u64::from(ratchet_count)).max(1);
                    let gate_ticks = ((sub_step_ticks
                        .saturating_mul(u64::from(lane.gate_permille)))
                        / u64::from(MAX_PERMILLE))
                    .max(1);

                    let mut current_velocity =
                        modifier.velocity_override.unwrap_or(lane.base_velocity);
                    if modifier.accent {
                        current_velocity = current_velocity
                            .saturating_add(lane.accent_boost)
                            .min(MAX_MIDI_VALUE);
                    }

                    for ratchet_index in 0..ratchet_count {
                        let hit_tick = step_start_tick
                            .saturating_add(u64::from(ratchet_index) * sub_step_ticks);
                        if hit_tick >= total_cycle_ticks {
                            continue;
                        }
                        let hit_velocity = if ratchet_index == 0 {
                            current_velocity
                        } else {
                            let scaled = (u32::from(current_velocity)
                                * u32::from(modifier.ratchet_decay_permille))
                                / u32::from(MAX_PERMILLE);
                            scaled.clamp(1, u32::from(MAX_MIDI_VALUE)) as u8
                        };
                        current_velocity = hit_velocity;

                        tick_lane_occupancy
                            .entry(hit_tick)
                            .or_default()
                            .insert(lane_id.clone());

                        events.push(TriggeredHit {
                            lane_id: lane_id.clone(),
                            cycle_index,
                            cycle_step: global_step,
                            lane_step: step,
                            ratchet_index,
                            ratchet_total: ratchet_count,
                            tick: hit_tick,
                            gate_ticks,
                            midi_note: lane.midi_note,
                            channel: lane.channel,
                            velocity: hit_velocity,
                            probability_permille: modifier.probability_permille,
                            accented: modifier.accent,
                            micro_offset_ticks: modifier.micro_offset_ticks,
                        });
                        lane_hits += 1;
                    }
                }
            }

            hits_per_lane.insert(lane_id.clone(), lane_hits);
        }

        events.sort_by(|a, b| {
            a.tick
                .cmp(&b.tick)
                .then_with(|| a.lane_id.cmp(&b.lane_id))
                .then_with(|| a.ratchet_index.cmp(&b.ratchet_index))
                .then_with(|| a.midi_note.cmp(&b.midi_note))
        });

        let mut poly_alignment_ticks = BTreeSet::new();
        for (tick, lanes_at_tick) in tick_lane_occupancy {
            if lanes_at_tick.len() >= 2 {
                poly_alignment_ticks.insert(tick);
            }
        }

        let total_hits = events.len();
        Ok(CycleReport {
            cycle_index,
            total_cycle_steps,
            total_cycle_ticks,
            active_lane_count: active_ids.len(),
            total_hits,
            hits_per_lane,
            lane_cycles_in_master,
            density_by_lane_permille,
            poly_alignment_ticks,
            events,
        })
    }

    pub fn compile_range(
        &self,
        start_cycle: u64,
        cycle_count: u64,
    ) -> Result<Vec<CycleReport>, EuclideanPolyrhythmError> {
        let mut reports = Vec::with_capacity(cycle_count as usize);
        for offset in 0..cycle_count {
            let index =
                start_cycle
                    .checked_add(offset)
                    .ok_or(EuclideanPolyrhythmError::Overflow {
                        context: "周期范围索引",
                    })?;
            reports.push(self.compile_cycle(index)?);
        }
        Ok(reports)
    }

    pub fn phase_collision_matrix(
        &self,
    ) -> Result<BTreeMap<(String, String), u64>, EuclideanPolyrhythmError> {
        self.validate()?;
        let total_cycle_ticks = self.lcm_tick_period()?;
        let active_ids = self.active_lane_ids();
        let mut lane_ticks_map: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();

        for (lane_id, lane) in &self.lanes {
            if !active_ids.contains(lane_id) {
                continue;
            }
            let lane_ticks = lane.loop_ticks(self.ppq)?;
            let step_ticks = lane.division.ticks_per_step(self.ppq, lane_id)?;
            let repetitions = total_cycle_ticks / lane_ticks;
            let mut ticks = BTreeSet::new();

            for rep in 0..repetitions {
                let rep_base = rep * lane_ticks;
                for step in 0..lane.pattern.steps() {
                    if !lane.pattern.is_active(step) {
                        continue;
                    }
                    let tick = rep_base + u64::from(step) * step_ticks;
                    let shift = compute_swing_offset(step, step_ticks, self.swing_permille);
                    ticks.insert(apply_signed_offset(tick, shift));
                }
            }
            lane_ticks_map.insert(lane_id.clone(), ticks);
        }

        let keys: Vec<String> = lane_ticks_map.keys().cloned().collect();
        let mut matrix = BTreeMap::new();
        for i in 0..keys.len() {
            for j in (i + 1)..keys.len() {
                let left = &keys[i];
                let right = &keys[j];
                let overlap = match (lane_ticks_map.get(left), lane_ticks_map.get(right)) {
                    (Some(a), Some(b)) => a.intersection(b).count() as u64,
                    _ => 0,
                };
                matrix.insert((left.clone(), right.clone()), overlap);
            }
        }
        Ok(matrix)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggeredHit {
    pub lane_id: String,
    pub cycle_index: u64,
    pub cycle_step: u64,
    pub lane_step: u16,
    pub ratchet_index: u8,
    pub ratchet_total: u8,
    pub tick: u64,
    pub gate_ticks: u64,
    pub midi_note: u8,
    pub channel: u8,
    pub velocity: u8,
    pub probability_permille: u16,
    pub accented: bool,
    pub micro_offset_ticks: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleReport {
    pub cycle_index: u64,
    pub total_cycle_steps: u64,
    pub total_cycle_ticks: u64,
    pub active_lane_count: usize,
    pub total_hits: usize,
    pub hits_per_lane: BTreeMap<String, usize>,
    pub lane_cycles_in_master: BTreeMap<String, u64>,
    pub density_by_lane_permille: BTreeMap<String, u16>,
    pub poly_alignment_ticks: BTreeSet<u64>,
    pub events: Vec<TriggeredHit>,
}

pub fn bjorklund_distribution(
    lane_id: &str,
    steps: u16,
    pulses: u16,
) -> Result<Vec<bool>, EuclideanPolyrhythmError> {
    if steps == 0 || steps > MAX_STEPS {
        return Err(EuclideanPolyrhythmError::InvalidStepCount {
            lane_id: lane_id.to_owned(),
            steps,
        });
    }
    if pulses > steps {
        return Err(EuclideanPolyrhythmError::InvalidPulseCount {
            lane_id: lane_id.to_owned(),
            pulses,
            steps,
        });
    }
    if pulses == 0 {
        return Ok(vec![false; usize::from(steps)]);
    }
    if pulses == steps {
        return Ok(vec![true; usize::from(steps)]);
    }

    let mut groups: Vec<Vec<bool>> = (0..pulses).map(|_| vec![true]).collect();
    let mut remainder: Vec<Vec<bool>> = (0..(steps - pulses)).map(|_| vec![false]).collect();

    while remainder.len() > 1 {
        let pair_count = groups.len().min(remainder.len());
        let mut next_groups = Vec::with_capacity(pair_count);
        let mut rem_iter = remainder.into_iter();
        let mut grp_iter = groups.into_iter();

        for _ in 0..pair_count {
            if let (Some(mut g), Some(r)) = (grp_iter.next(), rem_iter.next()) {
                g.extend(r);
                next_groups.push(g);
            }
        }

        let mut next_remainder: Vec<Vec<bool>> = grp_iter.collect();
        next_remainder.extend(rem_iter);

        groups = next_groups;
        remainder = next_remainder;
    }

    let mut pattern = Vec::with_capacity(usize::from(steps));
    for group in groups {
        pattern.extend(group);
    }
    for tail in remainder {
        pattern.extend(tail);
    }
    Ok(pattern)
}

pub fn rotate_pattern(pattern: &[bool], rotation: i32) -> Vec<bool> {
    let len = pattern.len();
    if len == 0 {
        return Vec::new();
    }
    let shift = rotation.rem_euclid(len as i32) as usize;
    let mut rotated = vec![false; len];
    for (idx, value) in pattern.iter().copied().enumerate() {
        let target = (idx + shift) % len;
        rotated[target] = value;
    }
    rotated
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

pub fn checked_lcm_u64(a: u64, b: u64) -> Result<u64, EuclideanPolyrhythmError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u64(a, b);
    let reduced = a / g;
    reduced
        .checked_mul(b)
        .ok_or(EuclideanPolyrhythmError::Overflow {
            context: "最小公倍数计算",
        })
}

pub fn deterministic_roll_permille(seed: u64, cycle_index: u64, lane_hash: u64, step: u64) -> u16 {
    let mut z = seed
        .wrapping_add(cycle_index.wrapping_mul(0x9e3779b97f4a7c15))
        .wrapping_add(lane_hash.rotate_left(17))
        .wrapping_add(step.wrapping_mul(0xbf58476d1ce4e5b9));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^= z >> 31;
    (z % u64::from(MAX_PERMILLE)) as u16
}

fn fnv1a_64(text: &str) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_swing_offset(step: u16, step_ticks: u64, swing_permille: u16) -> i64 {
    if step % 2 == 0 || swing_permille == MIN_SWING_PERMILLE {
        return 0;
    }
    let ratio = i64::from(swing_permille - MIN_SWING_PERMILLE);
    let pair_ticks = i64::from(step_ticks as u32) * 2;
    (pair_ticks * ratio) / i64::from(MAX_PERMILLE)
}

fn apply_signed_offset(base_tick: u64, offset: i64) -> u64 {
    if offset >= 0 {
        base_tick.saturating_add(offset as u64)
    } else {
        base_tick.saturating_sub(offset.unsigned_abs())
    }
}
