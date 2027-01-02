use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_LANE_LEN: usize = 1;
const MAX_LANE_LEN: usize = 64;
const MIN_DIVISION: u16 = 1;
const MAX_DIVISION: u16 = 64;
const MIN_SWING_PERCENT: f64 = 50.0;
const MAX_SWING_PERCENT: f64 = 75.0;
const MIN_RATCHET: u8 = 1;
const MAX_RATCHET: u8 = 8;
const MAX_GLIDE_SECONDS: f64 = 30.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MAX_ABS_WEIGHT: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ModLaneError {
    InvalidLaneLength { len: usize },
    InvalidClockDivision { numerator: u16, denominator: u16 },
    InvalidSwingRatio { percent: f64 },
    InvalidProbability { step_index: usize, value: f64 },
    InvalidRatchetCount { step_index: usize, count: u8 },
    InvalidStepValue { step_index: usize, value: f64 },
    InvalidGlideTime { seconds: f64 },
    InvalidTempoBpm { bpm: f64 },
    InvalidTargetWeight { weight: f64 },
    InvalidClampRange { min_val: f64, max_val: f64 },
    StepIndexOutOfRange { step_index: usize, len: usize },
    DuplicateTargetId { target_id: String },
    TargetNotFound { target_id: String },
    DuplicateLaneId { lane_id: String },
    LaneNotFound { lane_id: String },
    EmptyIdentifier { field: String },
    NonFiniteInput { field: String },
}

impl fmt::Display for ModLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLaneLength { len } => {
                write!(f, "步进通道长度无效：{}（允许范围 1..=64）", len)
            }
            Self::InvalidClockDivision {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "时钟分频无效：{}/{}（分子与分母允许范围 1..=64）",
                    numerator, denominator
                )
            }
            Self::InvalidSwingRatio { percent } => {
                write!(f, "摇摆比例无效：{}%（允许范围 50.0%..=75.0%）", percent)
            }
            Self::InvalidProbability { step_index, value } => {
                write!(
                    f,
                    "步进 {} 的触发概率无效：{}（允许范围 0.0..=1.0）",
                    step_index, value
                )
            }
            Self::InvalidRatchetCount { step_index, count } => {
                write!(
                    f,
                    "步进 {} 的棘轮重复次数无效：{}（允许范围 1..=8）",
                    step_index, count
                )
            }
            Self::InvalidStepValue { step_index, value } => {
                write!(
                    f,
                    "步进 {} 的调制值无效：{}（允许范围 0.0..=1.0）",
                    step_index, value
                )
            }
            Self::InvalidGlideTime { seconds } => {
                write!(f, "斜坡平滑时长无效：{} 秒（允许范围 0.0..=30.0）", seconds)
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(f, "速度 BPM 无效：{}（允许范围 20.0..=400.0）", bpm)
            }
            Self::InvalidTargetWeight { weight } => {
                write!(f, "目标调制权重无效：{}（允许范围 -2.0..=2.0）", weight)
            }
            Self::InvalidClampRange { min_val, max_val } => {
                write!(
                    f,
                    "输出限幅区间无效：[{}, {}]（要求最小值不大于最大值）",
                    min_val, max_val
                )
            }
            Self::StepIndexOutOfRange { step_index, len } => {
                write!(f, "步进索引越界：{}（通道长度 {}）", step_index, len)
            }
            Self::DuplicateTargetId { target_id } => {
                write!(f, "重复的调制目标标识：{}", target_id)
            }
            Self::TargetNotFound { target_id } => {
                write!(f, "未找到调制目标标识：{}", target_id)
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "重复的步进通道标识：{}", lane_id)
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到步进通道标识：{}", lane_id)
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段不能为空：{}", field)
            }
            Self::NonFiniteInput { field } => {
                write!(f, "输入字段包含非有限数值：{}", field)
            }
        }
    }
}

impl Error for ModLaneError {}

fn check_finite(value: f64, field: &str) -> Result<f64, ModLaneError> {
    if !value.is_finite() {
        return Err(ModLaneError::NonFiniteInput {
            field: field.to_string(),
        });
    }
    Ok(value)
}

fn check_bpm(bpm: f64) -> Result<f64, ModLaneError> {
    let valid = check_finite(bpm, "bpm")?;
    if !(MIN_BPM..=MAX_BPM).contains(&valid) {
        return Err(ModLaneError::InvalidTempoBpm { bpm: valid });
    }
    Ok(valid)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockDivision {
    pub numerator: u16,
    pub denominator: u16,
}

impl ClockDivision {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, ModLaneError> {
        if !(MIN_DIVISION..=MAX_DIVISION).contains(&numerator)
            || !(MIN_DIVISION..=MAX_DIVISION).contains(&denominator)
        {
            return Err(ModLaneError::InvalidClockDivision {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn step_duration_beats(self) -> f64 {
        4.0 * f64::from(self.numerator) / f64::from(self.denominator)
    }

    pub fn step_duration_seconds(self, bpm: f64) -> Result<f64, ModLaneError> {
        let valid_bpm = check_bpm(bpm)?;
        Ok(self.step_duration_beats() * 60.0 / valid_bpm)
    }

    pub fn total_cycle_beats(self, lane_len: usize) -> f64 {
        self.step_duration_beats() * (lane_len as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayDirection {
    Forward,
    Backward,
    Pendulum,
    RandomSeeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    Trigger,
    Hold,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideCurve {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingSpec {
    pub percent: f64,
}

impl SwingSpec {
    pub fn straight() -> Self {
        Self {
            percent: MIN_SWING_PERCENT,
        }
    }

    pub fn new(percent: f64) -> Result<Self, ModLaneError> {
        let valid = check_finite(percent, "swing_percent")?;
        if !(MIN_SWING_PERCENT..=MAX_SWING_PERCENT).contains(&valid) {
            return Err(ModLaneError::InvalidSwingRatio { percent: valid });
        }
        Ok(Self { percent: valid })
    }

    pub fn delay_fraction(self) -> f64 {
        (self.percent - MIN_SWING_PERCENT) / MIN_SWING_PERCENT
    }

    pub fn offset_beats(self, step_position: usize, step_duration_beats: f64) -> f64 {
        if step_position % 2 == 0 {
            0.0
        } else {
            self.delay_fraction() * step_duration_beats
        }
    }

    pub fn pair_duration_beats(self, step_duration_beats: f64) -> (f64, f64) {
        let delay = self.delay_fraction() * step_duration_beats;
        (step_duration_beats + delay, step_duration_beats - delay)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideSpec {
    pub time_seconds: f64,
    pub curve: GlideCurve,
}

impl GlideSpec {
    pub fn instant() -> Self {
        Self {
            time_seconds: 0.0,
            curve: GlideCurve::Linear,
        }
    }

    pub fn new(time_seconds: f64, curve: GlideCurve) -> Result<Self, ModLaneError> {
        let valid = check_finite(time_seconds, "glide_time_seconds")?;
        if !(0.0..=MAX_GLIDE_SECONDS).contains(&valid) {
            return Err(ModLaneError::InvalidGlideTime { seconds: valid });
        }
        Ok(Self {
            time_seconds: valid,
            curve,
        })
    }

    pub fn shaped_progress(self, ratio: f64) -> f64 {
        let t = ratio.clamp(0.0, 1.0);
        match self.curve {
            GlideCurve::Linear => t,
            GlideCurve::Exponential => t * t,
            GlideCurve::Logarithmic => 1.0 - (1.0 - t) * (1.0 - t),
            GlideCurve::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }

    pub fn sample(self, start_value: f64, end_value: f64, elapsed_seconds: f64) -> f64 {
        if self.time_seconds <= 0.0 || elapsed_seconds >= self.time_seconds {
            return end_value;
        }
        if elapsed_seconds <= 0.0 {
            return start_value;
        }
        let progress = self.shaped_progress(elapsed_seconds / self.time_seconds);
        start_value + (end_value - start_value) * progress
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        let initial = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state: initial }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let upper = self.next_u64() >> 11;
        (upper as f64) / ((1_u64 << 53) as f64)
    }

    pub fn next_usize_bound(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        ((self.next_u64() as usize) % bound).min(bound - 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepCell {
    pub value: f64,
    pub mode: StepMode,
    pub probability: f64,
    pub ratchet: u8,
    pub glide_override: Option<GlideSpec>,
}

impl StepCell {
    pub fn new(
        step_index: usize,
        value: f64,
        mode: StepMode,
        probability: f64,
        ratchet: u8,
        glide_override: Option<GlideSpec>,
    ) -> Result<Self, ModLaneError> {
        let valid_value = check_finite(value, "step_value")?;
        if !(0.0..=1.0).contains(&valid_value) {
            return Err(ModLaneError::InvalidStepValue {
                step_index,
                value: valid_value,
            });
        }
        let valid_prob = check_finite(probability, "probability")?;
        if !(0.0..=1.0).contains(&valid_prob) {
            return Err(ModLaneError::InvalidProbability {
                step_index,
                value: valid_prob,
            });
        }
        if !(MIN_RATCHET..=MAX_RATCHET).contains(&ratchet) {
            return Err(ModLaneError::InvalidRatchetCount {
                step_index,
                count: ratchet,
            });
        }
        if let Some(glide) = glide_override {
            let _ = GlideSpec::new(glide.time_seconds, glide.curve)?;
        }
        Ok(Self {
            value: valid_value,
            mode,
            probability: valid_prob,
            ratchet,
            glide_override,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModTargetBinding {
    pub target_id: String,
    pub weight: f64,
    pub bipolar: bool,
    pub clamp_min: f64,
    pub clamp_max: f64,
}

impl ModTargetBinding {
    pub fn new(
        target_id: impl Into<String>,
        weight: f64,
        bipolar: bool,
        clamp_min: f64,
        clamp_max: f64,
    ) -> Result<Self, ModLaneError> {
        let id = target_id.into();
        if id.trim().is_empty() {
            return Err(ModLaneError::EmptyIdentifier {
                field: "target_id".to_string(),
            });
        }
        let valid_weight = check_finite(weight, "target_weight")?;
        if !(-MAX_ABS_WEIGHT..=MAX_ABS_WEIGHT).contains(&valid_weight) {
            return Err(ModLaneError::InvalidTargetWeight {
                weight: valid_weight,
            });
        }
        let valid_min = check_finite(clamp_min, "clamp_min")?;
        let valid_max = check_finite(clamp_max, "clamp_max")?;
        if valid_min > valid_max {
            return Err(ModLaneError::InvalidClampRange {
                min_val: valid_min,
                max_val: valid_max,
            });
        }
        Ok(Self {
            target_id: id,
            weight: valid_weight,
            bipolar,
            clamp_min: valid_min,
            clamp_max: valid_max,
        })
    }

    pub fn apply(&self, lane_value: f64) -> f64 {
        let mapped = if self.bipolar {
            lane_value * 2.0 - 1.0
        } else {
            lane_value
        };
        (mapped * self.weight).clamp(self.clamp_min, self.clamp_max)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepEvent {
    pub tick: u64,
    pub step_index: usize,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub value: f64,
    pub previous_value: f64,
    pub mode: StepMode,
    pub triggered: bool,
    pub probability_roll: f64,
    pub ratchet_index: u8,
    pub ratchet_total: u8,
    pub effective_glide: GlideSpec,
}

impl StepEvent {
    pub fn sample_value(&self, offset_seconds: f64) -> f64 {
        if !self.triggered || self.mode != StepMode::Trigger {
            return self.value;
        }
        self.effective_glide
            .sample(self.previous_value, self.value, offset_seconds)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModLaneSpec {
    pub lane_id: String,
    pub steps: Vec<StepCell>,
    pub division: ClockDivision,
    pub direction: PlayDirection,
    pub swing: SwingSpec,
    pub default_glide: GlideSpec,
    pub seed: u64,
    pub targets: BTreeMap<String, ModTargetBinding>,
}

impl ModLaneSpec {
    pub fn new(
        lane_id: impl Into<String>,
        steps: Vec<StepCell>,
        division: ClockDivision,
        direction: PlayDirection,
        swing: SwingSpec,
        default_glide: GlideSpec,
        seed: u64,
    ) -> Result<Self, ModLaneError> {
        let id = lane_id.into();
        if id.trim().is_empty() {
            return Err(ModLaneError::EmptyIdentifier {
                field: "lane_id".to_string(),
            });
        }
        if !(MIN_LANE_LEN..=MAX_LANE_LEN).contains(&steps.len()) {
            return Err(ModLaneError::InvalidLaneLength { len: steps.len() });
        }
        let _ = ClockDivision::new(division.numerator, division.denominator)?;
        let _ = SwingSpec::new(swing.percent)?;
        let _ = GlideSpec::new(default_glide.time_seconds, default_glide.curve)?;
        for (idx, cell) in steps.iter().enumerate() {
            let _ = StepCell::new(
                idx,
                cell.value,
                cell.mode,
                cell.probability,
                cell.ratchet,
                cell.glide_override,
            )?;
        }
        Ok(Self {
            lane_id: id,
            steps,
            division,
            direction,
            swing,
            default_glide,
            seed,
            targets: BTreeMap::new(),
        })
    }

    pub fn bind_target(&mut self, binding: ModTargetBinding) -> Result<(), ModLaneError> {
        if self.targets.contains_key(&binding.target_id) {
            return Err(ModLaneError::DuplicateTargetId {
                target_id: binding.target_id,
            });
        }
        self.targets.insert(binding.target_id.clone(), binding);
        Ok(())
    }

    pub fn unbind_target(&mut self, target_id: &str) -> Result<ModTargetBinding, ModLaneError> {
        self.targets
            .remove(target_id)
            .ok_or_else(|| ModLaneError::TargetNotFound {
                target_id: target_id.to_string(),
            })
    }

    pub fn set_step(&mut self, step_index: usize, cell: StepCell) -> Result<(), ModLaneError> {
        let len = self.steps.len();
        if step_index >= len {
            return Err(ModLaneError::StepIndexOutOfRange { step_index, len });
        }
        let validated = StepCell::new(
            step_index,
            cell.value,
            cell.mode,
            cell.probability,
            cell.ratchet,
            cell.glide_override,
        )?;
        self.steps[step_index] = validated;
        Ok(())
    }

    pub fn active_step_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|cell| cell.mode != StepMode::Skip)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneRuntimeState {
    pub cursor: usize,
    pub pendulum_forward: bool,
    pub last_value: f64,
    pub elapsed_beats: f64,
    pub tick: u64,
    pub prng: DeterministicPrng,
}

impl LaneRuntimeState {
    pub fn new(lane: &ModLaneSpec) -> Self {
        let start_cursor = match lane.direction {
            PlayDirection::Backward => lane.steps.len().saturating_sub(1),
            PlayDirection::Forward | PlayDirection::Pendulum | PlayDirection::RandomSeeded => 0,
        };
        Self {
            cursor: start_cursor,
            pendulum_forward: true,
            last_value: 0.0,
            elapsed_beats: 0.0,
            tick: 0,
            prng: DeterministicPrng::new(lane.seed),
        }
    }

    fn next_cursor(&mut self, lane: &ModLaneSpec) -> usize {
        let len = lane.steps.len();
        if len <= 1 {
            return 0;
        }
        match lane.direction {
            PlayDirection::Forward => (self.cursor + 1) % len,
            PlayDirection::Backward => {
                if self.cursor == 0 {
                    len - 1
                } else {
                    self.cursor - 1
                }
            }
            PlayDirection::Pendulum => {
                if self.pendulum_forward {
                    if self.cursor + 1 >= len {
                        self.pendulum_forward = false;
                        self.cursor - 1
                    } else {
                        self.cursor + 1
                    }
                } else if self.cursor == 0 {
                    self.pendulum_forward = true;
                    1
                } else {
                    self.cursor - 1
                }
            }
            PlayDirection::RandomSeeded => self.prng.next_usize_bound(len),
        }
    }

    pub fn advance_step(
        &mut self,
        lane: &ModLaneSpec,
        bpm: f64,
    ) -> Result<Vec<StepEvent>, ModLaneError> {
        let valid_bpm = check_bpm(bpm)?;
        let len = lane.steps.len();
        if !(MIN_LANE_LEN..=MAX_LANE_LEN).contains(&len) {
            return Err(ModLaneError::InvalidLaneLength { len });
        }

        let current_index = if self.cursor >= len { 0 } else { self.cursor };
        let cell = lane.steps[current_index];
        let base_step_beats = lane.division.step_duration_beats();
        let (first_dur, second_dur) = lane.swing.pair_duration_beats(base_step_beats);
        let step_position = (self.tick as usize) % 2;
        let step_start_beat = self.elapsed_beats;
        let step_duration_beats = if step_position == 0 {
            first_dur
        } else {
            second_dur
        };
        let beats_to_seconds = 60.0 / valid_bpm;
        let effective_glide = match cell.glide_override {
            Some(glide) => glide,
            None => lane.default_glide,
        };

        let roll = self.prng.next_unit_f64();
        let triggered = match cell.mode {
            StepMode::Trigger => roll < cell.probability,
            StepMode::Hold | StepMode::Skip => false,
        };

        let mut events = Vec::new();
        let prev_val = self.last_value;

        match cell.mode {
            StepMode::Skip => {
                events.push(StepEvent {
                    tick: self.tick,
                    step_index: current_index,
                    start_beat: step_start_beat,
                    duration_beats: step_duration_beats,
                    start_seconds: step_start_beat * beats_to_seconds,
                    duration_seconds: step_duration_beats * beats_to_seconds,
                    value: prev_val,
                    previous_value: prev_val,
                    mode: StepMode::Skip,
                    triggered: false,
                    probability_roll: roll,
                    ratchet_index: 0,
                    ratchet_total: 1,
                    effective_glide: GlideSpec::instant(),
                });
            }
            StepMode::Hold => {
                events.push(StepEvent {
                    tick: self.tick,
                    step_index: current_index,
                    start_beat: step_start_beat,
                    duration_beats: step_duration_beats,
                    start_seconds: step_start_beat * beats_to_seconds,
                    duration_seconds: step_duration_beats * beats_to_seconds,
                    value: prev_val,
                    previous_value: prev_val,
                    mode: StepMode::Hold,
                    triggered: false,
                    probability_roll: roll,
                    ratchet_index: 0,
                    ratchet_total: 1,
                    effective_glide,
                });
            }
            StepMode::Trigger => {
                let ratchet_total = if triggered { cell.ratchet } else { 1 };
                let sub_beats = step_duration_beats / f64::from(ratchet_total);
                let target_value = if triggered { cell.value } else { prev_val };
                for r in 0..ratchet_total {
                    let sub_start_beat = step_start_beat + f64::from(r) * sub_beats;
                    let sub_prev = if r == 0 { prev_val } else { target_value };
                    events.push(StepEvent {
                        tick: self.tick,
                        step_index: current_index,
                        start_beat: sub_start_beat,
                        duration_beats: sub_beats,
                        start_seconds: sub_start_beat * beats_to_seconds,
                        duration_seconds: sub_beats * beats_to_seconds,
                        value: target_value,
                        previous_value: sub_prev,
                        mode: StepMode::Trigger,
                        triggered,
                        probability_roll: roll,
                        ratchet_index: r,
                        ratchet_total,
                        effective_glide,
                    });
                }
                if triggered {
                    self.last_value = cell.value;
                }
            }
        }

        self.elapsed_beats += step_duration_beats;
        self.tick = self.tick.saturating_add(1);
        self.cursor = self.next_cursor(lane);
        Ok(events)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneMatrixSummary {
    pub lane_count: usize,
    pub total_steps: usize,
    pub active_steps: usize,
    pub unique_targets: BTreeSet<String>,
    pub cycle_beats_by_lane: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationMatrixSpec {
    pub bpm: f64,
    pub lanes: BTreeMap<String, ModLaneSpec>,
}

impl ModulationMatrixSpec {
    pub fn new(bpm: f64) -> Result<Self, ModLaneError> {
        let valid_bpm = check_bpm(bpm)?;
        Ok(Self {
            bpm: valid_bpm,
            lanes: BTreeMap::new(),
        })
    }

    pub fn add_lane(&mut self, lane: ModLaneSpec) -> Result<(), ModLaneError> {
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(ModLaneError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        self.lanes.insert(lane.lane_id.clone(), lane);
        Ok(())
    }

    pub fn remove_lane(&mut self, lane_id: &str) -> Result<ModLaneSpec, ModLaneError> {
        self.lanes
            .remove(lane_id)
            .ok_or_else(|| ModLaneError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })
    }

    pub fn get_lane(&self, lane_id: &str) -> Result<&ModLaneSpec, ModLaneError> {
        self.lanes
            .get(lane_id)
            .ok_or_else(|| ModLaneError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })
    }

    pub fn simulate_ticks(
        &self,
        lane_id: &str,
        ticks: usize,
    ) -> Result<Vec<StepEvent>, ModLaneError> {
        let lane = self.get_lane(lane_id)?;
        let mut state = LaneRuntimeState::new(lane);
        let mut out = Vec::new();
        for _ in 0..ticks {
            let events = state.advance_step(lane, self.bpm)?;
            out.extend(events);
        }
        Ok(out)
    }

    pub fn simulate_all_polyrhythmic(
        &self,
        max_beats: f64,
    ) -> Result<BTreeMap<String, Vec<StepEvent>>, ModLaneError> {
        let limit = check_finite(max_beats, "max_beats")?;
        let mut result = BTreeMap::new();
        for (lane_id, lane) in &self.lanes {
            let mut state = LaneRuntimeState::new(lane);
            let mut lane_events = Vec::new();
            while state.elapsed_beats < limit {
                let events = state.advance_step(lane, self.bpm)?;
                lane_events.extend(events);
            }
            result.insert(lane_id.clone(), lane_events);
        }
        Ok(result)
    }

    pub fn aggregate_target_outputs(
        &self,
        lane_values: &BTreeMap<String, f64>,
    ) -> Result<BTreeMap<String, f64>, ModLaneError> {
        let mut totals: BTreeMap<String, f64> = BTreeMap::new();
        for (lane_id, value) in lane_values {
            let lane = self.get_lane(lane_id)?;
            let valid_value = check_finite(*value, "lane_value")?;
            for (target_id, binding) in &lane.targets {
                let contribution = binding.apply(valid_value);
                let entry = totals.entry(target_id.clone()).or_insert(0.0);
                *entry += contribution;
            }
        }
        Ok(totals)
    }

    pub fn summary_report(&self) -> LaneMatrixSummary {
        let mut total_steps = 0;
        let mut active_steps = 0;
        let mut unique_targets = BTreeSet::new();
        let mut cycle_beats_by_lane = BTreeMap::new();

        for (lane_id, lane) in &self.lanes {
            total_steps += lane.steps.len();
            active_steps += lane.active_step_count();
            for target_id in lane.targets.keys() {
                unique_targets.insert(target_id.clone());
            }
            cycle_beats_by_lane.insert(
                lane_id.clone(),
                lane.division.total_cycle_beats(lane.steps.len()),
            );
        }

        LaneMatrixSummary {
            lane_count: self.lanes.len(),
            total_steps,
            active_steps,
            unique_targets,
            cycle_beats_by_lane,
        }
    }
}

#[cfg(test)]
mod tests;
