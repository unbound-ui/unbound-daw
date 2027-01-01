use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const MIN_STEPS_PER_CYCLE: usize = 2;
const MAX_STEPS_PER_CYCLE: usize = 256;
const MIN_SWING_PERCENT: f64 = 50.0;
const MAX_SWING_PERCENT: f64 = 75.0;
const MIN_TIMING_OFFSET_RATIO: f64 = -1.0;
const MAX_TIMING_OFFSET_RATIO: f64 = 1.0;
const MIN_VELOCITY_SCALE_PERCENT: f64 = 0.0;
const MAX_VELOCITY_SCALE_PERCENT: f64 = 200.0;
const MIN_DURATION_SCALE_PERCENT: f64 = 1.0;
const MAX_DURATION_SCALE_PERCENT: f64 = 400.0;
const MAX_DURATION_JITTER_PERCENT: f64 = 100.0;
const MAX_TIMING_JITTER_TICKS: u32 = 1920;
const MAX_VELOCITY_MIDI: u8 = 127;
const MAX_PITCH_MIDI: u8 = 127;
const MAX_CHANNEL_MIDI: u8 = 15;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON_ZERO: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum SwingGrooveError {
    InvalidPpq,
    InvalidBeatsPerBar,
    InvalidStepsPerCycle,
    InvalidSwingPercent,
    InvalidStepIndex,
    StepCountMismatch,
    NonFiniteParameter,
    TimingOffsetOutOfRange,
    TimingWeightOutOfRange,
    SwingSensitivityOutOfRange,
    VelocityScaleOutOfRange,
    VelocityBiasOutOfRange,
    DurationScaleOutOfRange,
    StrengthOutOfRange,
    DurationJitterOutOfRange,
    TimingJitterOutOfRange,
    VelocityJitterOutOfRange,
    InvalidRampRange,
    InvalidBoundaryRange,
    NotePitchOutOfRange,
    NoteVelocityOutOfRange,
    NoteChannelOutOfRange,
    NoteOutOfGridBounds,
    DuplicateNoteId,
    TickOverflow,
    EmptyNoteList,
}

impl SwingGrooveError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidPpq => "每四分音符分辨率超出允许范围（24 至 15360）",
            Self::InvalidBeatsPerBar => "每小节拍数必须大于零且不超过 64",
            Self::InvalidStepsPerCycle => "周期步进数必须位于 2 至 256 之间",
            Self::InvalidSwingPercent => "摇摆百分比必须位于 50.0 至 75.0 之间",
            Self::InvalidStepIndex => "步进索引超出当前律动周期范围",
            Self::StepCountMismatch => "步进权重数量与周期步进数不一致",
            Self::NonFiniteParameter => "参数包含非有限浮点值（空值或无穷大）",
            Self::TimingOffsetOutOfRange => "步进时间偏移比例必须位于 -1.0 至 1.0 之间",
            Self::TimingWeightOutOfRange => "步进时间权重必须位于 0.0 至 1.0 之间",
            Self::SwingSensitivityOutOfRange => "步进摇摆灵敏度必须位于 0.0 至 1.0 之间",
            Self::VelocityScaleOutOfRange => "力度百分比缩放必须位于 0.0 至 200.0 之间",
            Self::VelocityBiasOutOfRange => "力度偏移量必须位于 -127 至 127 之间",
            Self::DurationScaleOutOfRange => "时值百分比缩放必须位于 1.0 至 400.0 之间",
            Self::StrengthOutOfRange => "量化强度参数必须位于 0.0 至 1.0 之间",
            Self::DurationJitterOutOfRange => "时值随机微偏置百分比必须位于 0.0 至 100.0 之间",
            Self::TimingJitterOutOfRange => "时间随机微偏置刻数超出上限（1920）",
            Self::VelocityJitterOutOfRange => "力度随机微偏置超出上限（127）",
            Self::InvalidRampRange => "强度渐变量化的起止时刻区间无效",
            Self::InvalidBoundaryRange => "网格边界钳位区间无效（上限小于下限）",
            Self::NotePitchOutOfRange => "音符音高超出有效范围（0 至 127）",
            Self::NoteVelocityOutOfRange => "音符力度超出有效范围（0 至 127）",
            Self::NoteChannelOutOfRange => "音符通道超出有效范围（0 至 15）",
            Self::NoteOutOfGridBounds => "量化后音符位置超出网格边界且当前策略拒绝越界",
            Self::DuplicateNoteId => "输入音符列表中存在重复标识",
            Self::TickOverflow => "时刻或时值计算发生整数溢出",
            Self::EmptyNoteList => "输入音符列表为空",
        }
    }
}

impl fmt::Display for SwingGrooveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message_zh())
    }
}

impl Error for SwingGrooveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GrooveGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl GrooveGrid {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
        }
    }

    pub fn ticks_per_step(self, ppq: u32) -> Result<u32, SwingGrooveError> {
        validate_ppq(ppq)?;
        let ticks = match self {
            Self::Quarter => ppq,
            Self::Eighth => (ppq / 2).max(1),
            Self::Sixteenth => (ppq / 4).max(1),
            Self::ThirtySecond => (ppq / 8).max(1),
            Self::EighthTriplet => (ppq / 3).max(1),
            Self::SixteenthTriplet => (ppq / 6).max(1),
        };
        Ok(ticks)
    }

    pub fn default_steps_per_bar(self, beats_per_bar: u8) -> Result<usize, SwingGrooveError> {
        if beats_per_bar == 0 || beats_per_bar > 64 {
            return Err(SwingGrooveError::InvalidBeatsPerBar);
        }
        let per_beat: usize = match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Sixteenth => 4,
            Self::ThirtySecond => 8,
            Self::EighthTriplet => 3,
            Self::SixteenthTriplet => 6,
        };
        let total = usize::from(beats_per_bar)
            .checked_mul(per_beat)
            .ok_or(SwingGrooveError::InvalidStepsPerCycle)?;
        if !(MIN_STEPS_PER_CYCLE..=MAX_STEPS_PER_CYCLE).contains(&total) {
            return Err(SwingGrooveError::InvalidStepsPerCycle);
        }
        Ok(total)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingGroovePreset {
    Straight16th,
    ClassicMpc54,
    ClassicMpc58,
    ClassicMpc62,
    ClassicMpc66,
    ShuffleTriplet,
    LaidBackNeoSoul,
    PushedFunk,
}

impl SwingGroovePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight16th => "平直十六分",
            Self::ClassicMpc54 => "经典鼓机 54%",
            Self::ClassicMpc58 => "经典鼓机 58%",
            Self::ClassicMpc62 => "经典鼓机 62%",
            Self::ClassicMpc66 => "经典鼓机 66%",
            Self::ShuffleTriplet => "三连音摇摆",
            Self::LaidBackNeoSoul => "松弛新灵魂",
            Self::PushedFunk => "前推放克",
        }
    }

    pub fn all() -> [Self; 8] {
        [
            Self::Straight16th,
            Self::ClassicMpc54,
            Self::ClassicMpc58,
            Self::ClassicMpc62,
            Self::ClassicMpc66,
            Self::ShuffleTriplet,
            Self::LaidBackNeoSoul,
            Self::PushedFunk,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveStepWeight {
    pub timing_offset_ratio: f64,
    pub timing_weight: f64,
    pub velocity_scale_percent: f64,
    pub velocity_bias: i16,
    pub duration_scale_percent: f64,
    pub swing_sensitivity: f64,
}

impl GrooveStepWeight {
    pub fn neutral() -> Self {
        Self {
            timing_offset_ratio: 0.0,
            timing_weight: 1.0,
            velocity_scale_percent: 100.0,
            velocity_bias: 0,
            duration_scale_percent: 100.0,
            swing_sensitivity: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        if !self.timing_offset_ratio.is_finite()
            || !self.timing_weight.is_finite()
            || !self.velocity_scale_percent.is_finite()
            || !self.duration_scale_percent.is_finite()
            || !self.swing_sensitivity.is_finite()
        {
            return Err(SwingGrooveError::NonFiniteParameter);
        }
        if !(MIN_TIMING_OFFSET_RATIO..=MAX_TIMING_OFFSET_RATIO).contains(&self.timing_offset_ratio)
        {
            return Err(SwingGrooveError::TimingOffsetOutOfRange);
        }
        if !(0.0..=1.0).contains(&self.timing_weight) {
            return Err(SwingGrooveError::TimingWeightOutOfRange);
        }
        if !(MIN_VELOCITY_SCALE_PERCENT..=MAX_VELOCITY_SCALE_PERCENT)
            .contains(&self.velocity_scale_percent)
        {
            return Err(SwingGrooveError::VelocityScaleOutOfRange);
        }
        if !(-127..=127).contains(&self.velocity_bias) {
            return Err(SwingGrooveError::VelocityBiasOutOfRange);
        }
        if !(MIN_DURATION_SCALE_PERCENT..=MAX_DURATION_SCALE_PERCENT)
            .contains(&self.duration_scale_percent)
        {
            return Err(SwingGrooveError::DurationScaleOutOfRange);
        }
        if !(0.0..=1.0).contains(&self.swing_sensitivity) {
            return Err(SwingGrooveError::SwingSensitivityOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwingGrooveTemplate {
    pub name_zh: String,
    pub ppq: u32,
    pub grid: GrooveGrid,
    pub beats_per_bar: u8,
    pub steps_per_cycle: usize,
    pub swing_percent: f64,
    pub steps: Vec<GrooveStepWeight>,
}

impl SwingGrooveTemplate {
    pub fn default_ppq() -> u32 {
        DEFAULT_PPQ
    }

    pub fn straight(
        ppq: u32,
        grid: GrooveGrid,
        beats_per_bar: u8,
    ) -> Result<Self, SwingGrooveError> {
        let steps_per_cycle = grid.default_steps_per_bar(beats_per_bar)?;
        let steps = vec![GrooveStepWeight::neutral(); steps_per_cycle];
        let template = Self {
            name_zh: String::from("平直网格模板"),
            ppq,
            grid,
            beats_per_bar,
            steps_per_cycle,
            swing_percent: 50.0,
            steps,
        };
        template.validate()?;
        Ok(template)
    }

    pub fn from_preset(preset: SwingGroovePreset, ppq: u32) -> Result<Self, SwingGrooveError> {
        let (grid, beats_per_bar, swing_percent, offset_even, offset_odd, vel_pattern, dur_pattern): (
            GrooveGrid,
            u8,
            f64,
            f64,
            f64,
            [f64; 4],
            [f64; 4],
        ) = match preset {
            SwingGroovePreset::Straight16th => (
                GrooveGrid::Sixteenth,
                4,
                50.0,
                0.0,
                0.0,
                [100.0, 100.0, 100.0, 100.0],
                [100.0, 100.0, 100.0, 100.0],
            ),
            SwingGroovePreset::ClassicMpc54 => (
                GrooveGrid::Sixteenth,
                4,
                54.0,
                0.0,
                0.0,
                [108.0, 86.0, 96.0, 84.0],
                [102.0, 92.0, 98.0, 90.0],
            ),
            SwingGroovePreset::ClassicMpc58 => (
                GrooveGrid::Sixteenth,
                4,
                58.0,
                0.0,
                0.0,
                [112.0, 82.0, 98.0, 80.0],
                [104.0, 88.0, 100.0, 86.0],
            ),
            SwingGroovePreset::ClassicMpc62 => (
                GrooveGrid::Sixteenth,
                4,
                62.0,
                0.0,
                0.0,
                [114.0, 78.0, 96.0, 76.0],
                [106.0, 84.0, 100.0, 82.0],
            ),
            SwingGroovePreset::ClassicMpc66 => (
                GrooveGrid::Sixteenth,
                4,
                66.0,
                0.0,
                0.0,
                [116.0, 74.0, 94.0, 72.0],
                [108.0, 80.0, 98.0, 78.0],
            ),
            SwingGroovePreset::ShuffleTriplet => (
                GrooveGrid::Eighth,
                4,
                66.666_666_666_666_67,
                0.0,
                0.0,
                [112.0, 82.0, 104.0, 80.0],
                [106.0, 86.0, 102.0, 84.0],
            ),
            SwingGroovePreset::LaidBackNeoSoul => (
                GrooveGrid::Sixteenth,
                4,
                59.0,
                0.04,
                0.09,
                [105.0, 80.0, 94.0, 78.0],
                [112.0, 94.0, 108.0, 92.0],
            ),
            SwingGroovePreset::PushedFunk => (
                GrooveGrid::Sixteenth,
                4,
                55.0,
                -0.04,
                -0.02,
                [118.0, 88.0, 106.0, 92.0],
                [90.0, 78.0, 86.0, 76.0],
            ),
        };

        let steps_per_cycle = grid.default_steps_per_bar(beats_per_bar)?;
        let mut steps = Vec::with_capacity(steps_per_cycle);
        for index in 0..steps_per_cycle {
            let phase = index % 4;
            let is_odd = index % 2 == 1;
            steps.push(GrooveStepWeight {
                timing_offset_ratio: if is_odd { offset_odd } else { offset_even },
                timing_weight: if is_odd { 0.92 } else { 1.0 },
                velocity_scale_percent: vel_pattern[phase],
                velocity_bias: 0,
                duration_scale_percent: dur_pattern[phase],
                swing_sensitivity: if is_odd { 1.0 } else { 0.0 },
            });
        }

        let template = Self {
            name_zh: String::from(preset.label_zh()),
            ppq,
            grid,
            beats_per_bar,
            steps_per_cycle,
            swing_percent,
            steps,
        };
        template.validate()?;
        Ok(template)
    }

    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        validate_ppq(self.ppq)?;
        if self.beats_per_bar == 0 || self.beats_per_bar > 64 {
            return Err(SwingGrooveError::InvalidBeatsPerBar);
        }
        if !(MIN_STEPS_PER_CYCLE..=MAX_STEPS_PER_CYCLE).contains(&self.steps_per_cycle) {
            return Err(SwingGrooveError::InvalidStepsPerCycle);
        }
        if !self.swing_percent.is_finite() {
            return Err(SwingGrooveError::NonFiniteParameter);
        }
        if !(MIN_SWING_PERCENT..=MAX_SWING_PERCENT).contains(&self.swing_percent) {
            return Err(SwingGrooveError::InvalidSwingPercent);
        }
        if self.steps.len() != self.steps_per_cycle {
            return Err(SwingGrooveError::StepCountMismatch);
        }
        let _ = self.grid.ticks_per_step(self.ppq)?;
        for step in &self.steps {
            step.validate()?;
        }
        Ok(())
    }

    pub fn set_step(
        &mut self,
        index: usize,
        weight: GrooveStepWeight,
    ) -> Result<(), SwingGrooveError> {
        if index >= self.steps_per_cycle || index >= self.steps.len() {
            return Err(SwingGrooveError::InvalidStepIndex);
        }
        weight.validate()?;
        self.steps[index] = weight;
        Ok(())
    }

    pub fn step_ticks(&self) -> Result<u32, SwingGrooveError> {
        self.grid.ticks_per_step(self.ppq)
    }

    pub fn cycle_ticks(&self) -> Result<u64, SwingGrooveError> {
        let step_ticks = u64::from(self.step_ticks()?);
        let cycle_steps =
            u64::try_from(self.steps_per_cycle).map_err(|_| SwingGrooveError::TickOverflow)?;
        step_ticks
            .checked_mul(cycle_steps)
            .ok_or(SwingGrooveError::TickOverflow)
    }

    pub fn swing_offset_ticks_for_step(&self, step_index: usize) -> Result<f64, SwingGrooveError> {
        if step_index >= self.steps_per_cycle || step_index >= self.steps.len() {
            return Err(SwingGrooveError::InvalidStepIndex);
        }
        let step = &self.steps[step_index];
        let step_ticks = f64::from(self.step_ticks()?);
        let normalized_swing = (self.swing_percent - 50.0) / 25.0;
        let pair_swing_ticks = if step_index % 2 == 1 {
            normalized_swing * 0.5 * step_ticks * step.swing_sensitivity
        } else {
            0.0
        };
        let micro_offset_ticks = step.timing_offset_ratio * step_ticks;
        Ok(clean_signed_zero(pair_swing_ticks + micro_offset_ticks))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitterDistribution {
    Uniform,
    Triangular,
}

impl JitterDistribution {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Uniform => "均匀分布",
            Self::Triangular => "三角分布",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HumanizeSpec {
    pub seed: u64,
    pub timing_jitter_ticks: u32,
    pub velocity_jitter: u8,
    pub duration_jitter_percent: f64,
    pub timing_distribution: JitterDistribution,
}

impl HumanizeSpec {
    pub fn disabled() -> Self {
        Self {
            seed: 0,
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
            duration_jitter_percent: 0.0,
            timing_distribution: JitterDistribution::Uniform,
        }
    }

    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        if self.timing_jitter_ticks > MAX_TIMING_JITTER_TICKS {
            return Err(SwingGrooveError::TimingJitterOutOfRange);
        }
        if self.velocity_jitter > MAX_VELOCITY_MIDI {
            return Err(SwingGrooveError::VelocityJitterOutOfRange);
        }
        if !self.duration_jitter_percent.is_finite() {
            return Err(SwingGrooveError::NonFiniteParameter);
        }
        if !(0.0..=MAX_DURATION_JITTER_PERCENT).contains(&self.duration_jitter_percent) {
            return Err(SwingGrooveError::DurationJitterOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrengthCurve {
    Linear,
    EaseIn,
    EaseOut,
    SmoothStep,
}

impl StrengthCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性渐变",
            Self::EaseIn => "缓入加速",
            Self::EaseOut => "缓出减速",
            Self::SmoothStep => "平滑过渡",
        }
    }

    pub fn evaluate(self, raw: f64) -> f64 {
        let t = raw.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientRamp {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_factor: f64,
    pub end_factor: f64,
    pub curve: StrengthCurve,
}

impl GradientRamp {
    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        if self.end_tick <= self.start_tick {
            return Err(SwingGrooveError::InvalidRampRange);
        }
        if !self.start_factor.is_finite() || !self.end_factor.is_finite() {
            return Err(SwingGrooveError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&self.start_factor) || !(0.0..=1.0).contains(&self.end_factor) {
            return Err(SwingGrooveError::StrengthOutOfRange);
        }
        Ok(())
    }

    pub fn factor_at_tick(&self, tick: u64) -> f64 {
        if tick <= self.start_tick {
            return self.start_factor;
        }
        if tick >= self.end_tick {
            return self.end_factor;
        }
        let span = self.end_tick.saturating_sub(self.start_tick) as f64;
        let pos = tick.saturating_sub(self.start_tick) as f64;
        let shaped = self.curve.evaluate(pos / span);
        self.start_factor + (self.end_factor - self.start_factor) * shaped
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizeStrengthSpec {
    pub timing_strength: f64,
    pub velocity_strength: f64,
    pub duration_strength: f64,
    pub pull_window_ticks: Option<u32>,
    pub strength_curve: StrengthCurve,
    pub gradient_ramp: Option<GradientRamp>,
}

impl QuantizeStrengthSpec {
    pub fn full() -> Self {
        Self {
            timing_strength: 1.0,
            velocity_strength: 1.0,
            duration_strength: 1.0,
            pull_window_ticks: None,
            strength_curve: StrengthCurve::Linear,
            gradient_ramp: None,
        }
    }

    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        if !self.timing_strength.is_finite()
            || !self.velocity_strength.is_finite()
            || !self.duration_strength.is_finite()
        {
            return Err(SwingGrooveError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&self.timing_strength)
            || !(0.0..=1.0).contains(&self.velocity_strength)
            || !(0.0..=1.0).contains(&self.duration_strength)
        {
            return Err(SwingGrooveError::StrengthOutOfRange);
        }
        if let Some(ramp) = self.gradient_ramp {
            ramp.validate()?;
        }
        Ok(())
    }

    pub fn effective_timing_strength(&self, note_tick: u64, step_weight: f64) -> f64 {
        let ramp_factor = match self.gradient_ramp {
            Some(ramp) => ramp.factor_at_tick(note_tick),
            None => 1.0,
        };
        let base = self.strength_curve.evaluate(self.timing_strength);
        (base * ramp_factor * step_weight).clamp(0.0, 1.0)
    }

    pub fn effective_factor(&self, base_strength: f64, note_tick: u64) -> f64 {
        let ramp_factor = match self.gradient_ramp {
            Some(ramp) => ramp.factor_at_tick(note_tick),
            None => 1.0,
        };
        let shaped = self.strength_curve.evaluate(base_strength);
        (shaped * ramp_factor).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryClampMode {
    ClampToZero,
    ClampToGridRange,
    WrapCycle,
    RejectOutOfBounds,
}

impl BoundaryClampMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampToZero => "钳位至零点",
            Self::ClampToGridRange => "钳位至网格区间",
            Self::WrapCycle => "周期回绕",
            Self::RejectOutOfBounds => "越界拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    AllowOverlap,
    TrimPreviousToNextStart,
}

impl OverlapPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AllowOverlap => "允许重叠",
            Self::TrimPreviousToNextStart => "裁剪前音避免重叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundarySpec {
    pub mode: BoundaryClampMode,
    pub grid_min_tick: u64,
    pub grid_max_tick: Option<u64>,
    pub clamp_note_end: bool,
    pub preserve_nonzero_duration: bool,
    pub overlap_policy: OverlapPolicy,
}

impl BoundarySpec {
    pub fn default_zero() -> Self {
        Self {
            mode: BoundaryClampMode::ClampToZero,
            grid_min_tick: 0,
            grid_max_tick: None,
            clamp_note_end: false,
            preserve_nonzero_duration: true,
            overlap_policy: OverlapPolicy::AllowOverlap,
        }
    }

    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        if let Some(max_tick) = self.grid_max_tick
            && max_tick < self.grid_min_tick
        {
            return Err(SwingGrooveError::InvalidBoundaryRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizeConfig {
    pub strength: QuantizeStrengthSpec,
    pub humanize: HumanizeSpec,
    pub boundary: BoundarySpec,
}

impl QuantizeConfig {
    pub fn standard() -> Self {
        Self {
            strength: QuantizeStrengthSpec::full(),
            humanize: HumanizeSpec::disabled(),
            boundary: BoundarySpec::default_zero(),
        }
    }

    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        self.strength.validate()?;
        self.humanize.validate()?;
        self.boundary.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub start_tick: u64,
    pub duration_tick: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), SwingGrooveError> {
        if self.pitch > MAX_PITCH_MIDI {
            return Err(SwingGrooveError::NotePitchOutOfRange);
        }
        if self.velocity > MAX_VELOCITY_MIDI {
            return Err(SwingGrooveError::NoteVelocityOutOfRange);
        }
        if self.channel > MAX_CHANNEL_MIDI {
            return Err(SwingGrooveError::NoteChannelOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizedNoteResult {
    pub id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub original_start_tick: u64,
    pub quantized_start_tick: u64,
    pub original_duration_tick: u64,
    pub quantized_duration_tick: u64,
    pub original_velocity: u8,
    pub quantized_velocity: u8,
    pub applied_timing_delta_ticks: i64,
    pub applied_velocity_delta: i16,
    pub applied_duration_delta_ticks: i64,
    pub step_index: usize,
    pub was_clamped: bool,
    pub was_outside_pull_window: bool,
    pub was_overlap_trimmed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeReport {
    pub notes: Vec<QuantizedNoteResult>,
    pub clamped_count: usize,
    pub skipped_window_count: usize,
    pub overlap_trimmed_count: usize,
    pub max_abs_timing_shift_ticks: u64,
    pub avg_abs_timing_shift_ticks: f64,
    pub step_usage_counts: BTreeMap<usize, usize>,
    pub fingerprint_fnv1a64: u64,
}

struct DeterministicMixer {
    state: u64,
}

impl DeterministicMixer {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_signed_unit(&mut self, distribution: JitterDistribution) -> f64 {
        match distribution {
            JitterDistribution::Uniform => {
                let raw = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
                raw * 2.0 - 1.0
            }
            JitterDistribution::Triangular => {
                let a = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
                let b = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
                a + b - 1.0
            }
        }
    }
}

pub fn quantize_notes_with_groove(
    template: &SwingGrooveTemplate,
    config: &QuantizeConfig,
    notes: &[MidiNoteEvent],
) -> Result<QuantizeReport, SwingGrooveError> {
    template.validate()?;
    config.validate()?;
    if notes.is_empty() {
        return Err(SwingGrooveError::EmptyNoteList);
    }

    let mut seen_ids = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen_ids.insert(note.id) {
            return Err(SwingGrooveError::DuplicateNoteId);
        }
    }

    let step_ticks_u32 = template.step_ticks()?;
    let step_ticks = u64::from(step_ticks_u32);
    let cycle_ticks = template.cycle_ticks()?;
    let mut results = Vec::with_capacity(notes.len());
    let mut step_usage_counts = BTreeMap::new();
    let mut clamped_count = 0usize;
    let mut skipped_window_count = 0usize;
    let mut max_abs_shift = 0u64;
    let mut total_abs_shift = 0f64;

    for note in notes {
        let nearest_step_abs = nearest_grid_step_index(note.start_tick, step_ticks)?;
        let base_grid_tick = nearest_step_abs
            .checked_mul(step_ticks)
            .ok_or(SwingGrooveError::TickOverflow)?;
        let cycle_step = (nearest_step_abs as usize) % template.steps_per_cycle;
        *step_usage_counts.entry(cycle_step).or_insert(0) += 1;

        let step_weight = template.steps[cycle_step];
        let raw_grid_distance = abs_diff_u64(note.start_tick, base_grid_tick);
        let outside_pull_window = match config.strength.pull_window_ticks {
            Some(window) => raw_grid_distance > u64::from(window),
            None => false,
        };

        let note_seed = mix_note_seed(config.humanize.seed, note.id, note.pitch, cycle_step);
        let mut mixer = DeterministicMixer::new(note_seed);
        let timing_jitter = if config.humanize.timing_jitter_ticks > 0 {
            mixer.next_signed_unit(config.humanize.timing_distribution)
                * f64::from(config.humanize.timing_jitter_ticks)
        } else {
            0.0
        };
        let velocity_jitter = if config.humanize.velocity_jitter > 0 {
            mixer.next_signed_unit(JitterDistribution::Uniform)
                * f64::from(config.humanize.velocity_jitter)
        } else {
            0.0
        };
        let duration_jitter_ratio = if config.humanize.duration_jitter_percent > 0.0 {
            mixer.next_signed_unit(JitterDistribution::Uniform)
                * (config.humanize.duration_jitter_percent / 100.0)
        } else {
            0.0
        };

        let mut target_start_i128 = i128::from(note.start_tick);
        if outside_pull_window {
            skipped_window_count += 1;
        } else {
            let swing_offset = template.swing_offset_ticks_for_step(cycle_step)?;
            let groove_target = base_grid_tick as f64 + swing_offset;
            let eff_timing = config
                .strength
                .effective_timing_strength(note.start_tick, step_weight.timing_weight);
            let moved_tick = note.start_tick as f64
                + (groove_target - note.start_tick as f64) * eff_timing
                + timing_jitter;
            target_start_i128 = moved_tick.round() as i128;
        }

        let (clamped_start, start_clamped) =
            apply_start_boundary(target_start_i128, cycle_ticks, &config.boundary)?;

        let quantized_velocity = apply_velocity_mapping(
            note.velocity,
            &step_weight,
            config
                .strength
                .effective_factor(config.strength.velocity_strength, note.start_tick),
            velocity_jitter,
            outside_pull_window,
        );

        let (quantized_duration, end_clamped) = apply_duration_mapping(
            note.duration_tick,
            clamped_start,
            &step_weight,
            config
                .strength
                .effective_factor(config.strength.duration_strength, note.start_tick),
            duration_jitter_ratio,
            &config.boundary,
            outside_pull_window,
        )?;

        let was_clamped = start_clamped || end_clamped;
        if was_clamped {
            clamped_count += 1;
        }

        let timing_delta = signed_diff_u64(clamped_start, note.start_tick);
        let abs_shift = timing_delta.unsigned_abs();
        if abs_shift > max_abs_shift {
            max_abs_shift = abs_shift;
        }
        total_abs_shift += abs_shift as f64;

        let velocity_delta = i16::from(quantized_velocity) - i16::from(note.velocity);
        let duration_delta = signed_diff_u64(quantized_duration, note.duration_tick);

        results.push(QuantizedNoteResult {
            id: note.id,
            pitch: note.pitch,
            channel: note.channel,
            original_start_tick: note.start_tick,
            quantized_start_tick: clamped_start,
            original_duration_tick: note.duration_tick,
            quantized_duration_tick: quantized_duration,
            original_velocity: note.velocity,
            quantized_velocity,
            applied_timing_delta_ticks: timing_delta,
            applied_velocity_delta: velocity_delta,
            applied_duration_delta_ticks: duration_delta,
            step_index: cycle_step,
            was_clamped,
            was_outside_pull_window: outside_pull_window,
            was_overlap_trimmed: false,
        });
    }

    results.sort_by_key(|item| (item.quantized_start_tick, item.channel, item.pitch, item.id));

    let mut overlap_trimmed_count = 0usize;
    if matches!(
        config.boundary.overlap_policy,
        OverlapPolicy::TrimPreviousToNextStart
    ) {
        let mut last_index_by_voice: BTreeMap<(u8, u8), usize> = BTreeMap::new();
        for idx in 0..results.len() {
            let key = (results[idx].channel, results[idx].pitch);
            let current_start = results[idx].quantized_start_tick;
            if let Some(&prev_idx) = last_index_by_voice.get(&key) {
                let prev_start = results[prev_idx].quantized_start_tick;
                let prev_dur = results[prev_idx].quantized_duration_tick;
                let prev_end = prev_start.saturating_add(prev_dur);
                if prev_end > current_start && current_start > prev_start {
                    let trimmed = current_start.saturating_sub(prev_start);
                    let final_dur = if config.boundary.preserve_nonzero_duration && prev_dur > 0 {
                        trimmed.max(1)
                    } else {
                        trimmed
                    };
                    if final_dur != prev_dur {
                        results[prev_idx].quantized_duration_tick = final_dur;
                        results[prev_idx].applied_duration_delta_ticks =
                            signed_diff_u64(final_dur, results[prev_idx].original_duration_tick);
                        results[prev_idx].was_overlap_trimmed = true;
                        overlap_trimmed_count += 1;
                    }
                }
            }
            last_index_by_voice.insert(key, idx);
        }
    }

    let avg_abs_timing_shift_ticks = total_abs_shift / (results.len() as f64);
    let fingerprint_fnv1a64 = compute_report_fingerprint(&results, template, config);

    Ok(QuantizeReport {
        notes: results,
        clamped_count,
        skipped_window_count,
        overlap_trimmed_count,
        max_abs_timing_shift_ticks: max_abs_shift,
        avg_abs_timing_shift_ticks,
        step_usage_counts,
        fingerprint_fnv1a64,
    })
}

fn validate_ppq(ppq: u32) -> Result<(), SwingGrooveError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(SwingGrooveError::InvalidPpq);
    }
    Ok(())
}

fn clean_signed_zero(value: f64) -> f64 {
    if value.abs() < EPSILON_ZERO {
        0.0
    } else {
        value
    }
}

fn nearest_grid_step_index(tick: u64, step_ticks: u64) -> Result<u64, SwingGrooveError> {
    if step_ticks == 0 {
        return Err(SwingGrooveError::InvalidPpq);
    }
    let half = step_ticks / 2;
    let rounded = tick
        .checked_add(half)
        .ok_or(SwingGrooveError::TickOverflow)?;
    Ok(rounded / step_ticks)
}

fn abs_diff_u64(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

fn signed_diff_u64(target: u64, original: u64) -> i64 {
    let diff = i128::from(target) - i128::from(original);
    diff.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

fn mix_note_seed(base_seed: u64, note_id: u64, pitch: u8, step_index: usize) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_u64(hash, base_seed);
    hash = fnv1a_u64(hash, note_id);
    hash = fnv1a_u64(hash, u64::from(pitch));
    fnv1a_u64(hash, step_index as u64)
}

fn apply_start_boundary(
    target_start: i128,
    cycle_ticks: u64,
    boundary: &BoundarySpec,
) -> Result<(u64, bool), SwingGrooveError> {
    let min_i = i128::from(boundary.grid_min_tick);
    let max_i = boundary.grid_max_tick.map(i128::from);
    match boundary.mode {
        BoundaryClampMode::ClampToZero => {
            if target_start < 0 {
                Ok((0, true))
            } else if target_start > i128::from(u64::MAX) {
                Ok((u64::MAX, true))
            } else {
                Ok((target_start as u64, false))
            }
        }
        BoundaryClampMode::ClampToGridRange => {
            if target_start < min_i {
                Ok((boundary.grid_min_tick, true))
            } else if let Some(max_val) = max_i
                && target_start > max_val
            {
                Ok((max_val as u64, true))
            } else if target_start > i128::from(u64::MAX) {
                Ok((u64::MAX, true))
            } else {
                Ok((target_start as u64, false))
            }
        }
        BoundaryClampMode::WrapCycle => {
            let cycle_i = i128::from(cycle_ticks.max(1));
            let base = boundary.grid_min_tick;
            let rel = target_start - i128::from(base);
            let wrapped_rel = rel.rem_euclid(cycle_i);
            let wrapped = base
                .checked_add(wrapped_rel as u64)
                .ok_or(SwingGrooveError::TickOverflow)?;
            let changed = wrapped_rel != rel;
            Ok((wrapped, changed))
        }
        BoundaryClampMode::RejectOutOfBounds => {
            if target_start < min_i || target_start > i128::from(u64::MAX) {
                return Err(SwingGrooveError::NoteOutOfGridBounds);
            }
            if let Some(max_val) = max_i
                && target_start > max_val
            {
                return Err(SwingGrooveError::NoteOutOfGridBounds);
            }
            Ok((target_start as u64, false))
        }
    }
}

fn apply_velocity_mapping(
    original_velocity: u8,
    step: &GrooveStepWeight,
    strength: f64,
    jitter: f64,
    outside_pull_window: bool,
) -> u8 {
    if original_velocity == 0 {
        return 0;
    }
    if outside_pull_window {
        return original_velocity;
    }
    let scaled = f64::from(original_velocity) * (step.velocity_scale_percent / 100.0)
        + f64::from(step.velocity_bias);
    let blended =
        f64::from(original_velocity) + (scaled - f64::from(original_velocity)) * strength + jitter;
    blended.round().clamp(1.0, f64::from(MAX_VELOCITY_MIDI)) as u8
}

fn apply_duration_mapping(
    original_duration: u64,
    clamped_start: u64,
    step: &GrooveStepWeight,
    strength: f64,
    jitter_ratio: f64,
    boundary: &BoundarySpec,
    outside_pull_window: bool,
) -> Result<(u64, bool), SwingGrooveError> {
    if original_duration == 0 {
        return Ok((0, false));
    }
    let mut target_dur = if outside_pull_window {
        original_duration
    } else {
        let scaled = (original_duration as f64) * (step.duration_scale_percent / 100.0);
        let blended = (original_duration as f64) + (scaled - original_duration as f64) * strength;
        let with_jitter = blended * (1.0 + jitter_ratio);
        let min_dur = if boundary.preserve_nonzero_duration {
            1.0
        } else {
            0.0
        };
        with_jitter.round().clamp(min_dur, u64::MAX as f64) as u64
    };

    let mut end_clamped = false;
    if boundary.clamp_note_end
        && let Some(max_tick) = boundary.grid_max_tick
    {
        if clamped_start >= max_tick {
            if matches!(boundary.mode, BoundaryClampMode::RejectOutOfBounds) {
                return Err(SwingGrooveError::NoteOutOfGridBounds);
            }
            target_dur = if boundary.preserve_nonzero_duration {
                1
            } else {
                0
            };
            end_clamped = true;
        } else {
            let max_dur = max_tick.saturating_sub(clamped_start);
            if target_dur > max_dur {
                if matches!(boundary.mode, BoundaryClampMode::RejectOutOfBounds) {
                    return Err(SwingGrooveError::NoteOutOfGridBounds);
                }
                target_dur = max_dur;
                end_clamped = true;
            }
        }
    }

    Ok((target_dur, end_clamped))
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_report_fingerprint(
    results: &[QuantizedNoteResult],
    template: &SwingGrooveTemplate,
    config: &QuantizeConfig,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_u64(hash, u64::from(template.ppq));
    hash = fnv1a_u64(hash, template.steps_per_cycle as u64);
    hash = fnv1a_u64(hash, template.swing_percent.to_bits());
    hash = fnv1a_u64(hash, config.humanize.seed);
    hash = fnv1a_bytes(hash, template.name_zh.as_bytes());
    for note in results {
        hash = fnv1a_u64(hash, note.id);
        hash = fnv1a_u64(hash, note.quantized_start_tick);
        hash = fnv1a_u64(hash, note.quantized_duration_tick);
        hash = fnv1a_u64(hash, u64::from(note.quantized_velocity));
        hash = fnv1a_u64(hash, note.step_index as u64);
        hash = fnv1a_u64(hash, u64::from(note.was_clamped));
        hash = fnv1a_u64(hash, u64::from(note.was_overlap_trimmed));
    }
    hash
}

#[cfg(test)]
mod tests;
