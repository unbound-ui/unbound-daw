use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 3840;
const MIN_STEPS: usize = 1;
const MAX_STEPS: usize = 256;
const MIN_SWING_RATIO: f64 = 0.25;
const MAX_SWING_RATIO: f64 = 0.75;
const MAX_MICRO_OFFSET_RATIO: f64 = 0.45;
const BEZIER_MAX_ITERS: usize = 48;
const BEZIER_EPS: f64 = 1.0e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_update_f64(hash: &mut u64, value: f64) {
    let normalized = normalize_zero(value);
    fnv_update_bytes(hash, &normalized.to_le_bytes());
}

fn fnv_update_u64(hash: &mut u64, value: u64) {
    fnv_update_bytes(hash, &value.to_le_bytes());
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepGlideCurveError {
    EmptyLaneName,
    InvalidStepCount { count: usize },
    InvalidPpq { ppq: u32 },
    InvalidBpm { bpm_bits: u64 },
    InvalidOutputRange,
    InvalidSwingRatio { ratio_bits: u64 },
    InvalidGrooveDepth { depth_bits: u64 },
    InvalidTension { tension_bits: u64 },
    InvalidGlideFraction { fraction_bits: u64 },
    InvalidBezierPoint,
    InvalidStepIndex { index: usize, total: usize },
    InvalidStepValue { value_bits: u64 },
    InvalidGateFraction { gate_bits: u64 },
    InvalidProbability { prob_bits: u64 },
    InvalidMicroOffset { offset_bits: u64 },
    InvalidTickProgress,
    InvalidBlockCount { count: usize },
    InvalidTickStep { tick_step: u64 },
    NegativeTimeSeconds,
    EmptyTimingTable,
}

impl StepGlideCurveError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyLaneName => String::from("自动化音序器通道名称不能为空"),
            Self::InvalidStepCount { count } => {
                format!("步数 {count} 超出有效范围（允许 {MIN_STEPS} 到 {MAX_STEPS} 步）")
            }
            Self::InvalidPpq { ppq } => {
                format!("每四分音符脉冲数 {ppq} 超出有效范围（允许 {MIN_PPQ} 到 {MAX_PPQ}）")
            }
            Self::InvalidBpm { bpm_bits } => {
                let bpm = f64::from_bits(*bpm_bits);
                format!("速度 {bpm:.2} BPM 无效（允许 {MIN_BPM} 到 {MAX_BPM} BPM）")
            }
            Self::InvalidOutputRange => {
                String::from("输出数值范围无效，下限必须小于上限且均为有限值")
            }
            Self::InvalidSwingRatio { ratio_bits } => {
                let ratio = f64::from_bits(*ratio_bits);
                format!(
                    "摆动比例 {ratio:.3} 超出有效范围（允许 {MIN_SWING_RATIO} 到 {MAX_SWING_RATIO}）"
                )
            }
            Self::InvalidGrooveDepth { depth_bits } => {
                let depth = f64::from_bits(*depth_bits);
                format!("律动深度 {depth:.3} 无效（允许 0.0 到 1.0）")
            }
            Self::InvalidTension { tension_bits } => {
                let tension = f64::from_bits(*tension_bits);
                format!("曲线张力 {tension:.3} 无效（允许 -1.0 到 1.0）")
            }
            Self::InvalidGlideFraction { fraction_bits } => {
                let fraction = f64::from_bits(*fraction_bits);
                format!("滑音占比 {fraction:.3} 无效（允许 0.0 到 1.0）")
            }
            Self::InvalidBezierPoint => {
                String::from("三次贝塞尔控制点无效，横坐标须在 0.0 到 1.0 之间且纵坐标为有限值")
            }
            Self::InvalidStepIndex { index, total } => {
                format!("步进索引 {index} 越界（总步数为 {total}）")
            }
            Self::InvalidStepValue { value_bits } => {
                let value = f64::from_bits(*value_bits);
                format!("步进数值 {value:.3} 无效（允许 0.0 到 1.0）")
            }
            Self::InvalidGateFraction { gate_bits } => {
                let gate = f64::from_bits(*gate_bits);
                format!("门限占比 {gate:.3} 无效（允许大于 0.0 且不超过 1.0）")
            }
            Self::InvalidProbability { prob_bits } => {
                let prob = f64::from_bits(*prob_bits);
                format!("触发概率 {prob:.3} 无效（允许 0.0 到 1.0）")
            }
            Self::InvalidMicroOffset { offset_bits } => {
                let offset = f64::from_bits(*offset_bits);
                format!(
                    "微时序偏移比例 {offset:.3} 超出有效范围（允许 -{MAX_MICRO_OFFSET_RATIO} 到 {MAX_MICRO_OFFSET_RATIO}）"
                )
            }
            Self::InvalidTickProgress => String::from("插值进度必须是 0.0 到 1.0 之间的有限数值"),
            Self::InvalidBlockCount { count } => {
                format!("批量采样点数 {count} 无效（必须大于 0）")
            }
            Self::InvalidTickStep { tick_step } => {
                format!("批量采样脉冲步长 {tick_step} 无效（必须大于 0）")
            }
            Self::NegativeTimeSeconds => String::from("时间秒数必须为非负有限数值"),
            Self::EmptyTimingTable => String::from("步进时序表为空，无法进行采样计算"),
        }
    }
}

impl fmt::Display for StepGlideCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for StepGlideCurveError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideCurveShape {
    Hold,
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    SineEase,
    QuadraticIn,
    QuadraticOut,
    CubicBezier,
}

impl GlideCurveShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hold => "阶跃保持",
            Self::Linear => "线性滑音",
            Self::Exponential => "指数曲线",
            Self::Logarithmic => "对数曲线",
            Self::SCurve => "S 型平滑",
            Self::SineEase => "正弦缓动",
            Self::QuadraticIn => "二次缓入",
            Self::QuadraticOut => "二次缓出",
            Self::CubicBezier => "三次贝塞尔",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Hold => 0,
            Self::Linear => 1,
            Self::Exponential => 2,
            Self::Logarithmic => 3,
            Self::SCurve => 4,
            Self::SineEase => 5,
            Self::QuadraticIn => 6,
            Self::QuadraticOut => 7,
            Self::CubicBezier => 8,
        }
    }
}

impl fmt::Display for GlideCurveShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingGrid {
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl SwingGrid {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Eighth => "八分音符网格",
            Self::Sixteenth => "十六分音符网格",
            Self::ThirtySecond => "三十二分音符网格",
        }
    }

    pub fn base_step_ticks(self, ppq: u32) -> u64 {
        let base = u64::from(ppq);
        match self {
            Self::Eighth => (base / 2).max(1),
            Self::Sixteenth => (base / 4).max(1),
            Self::ThirtySecond => (base / 8).max(1),
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Eighth => 0,
            Self::Sixteenth => 1,
            Self::ThirtySecond => 2,
        }
    }
}

impl fmt::Display for SwingGrid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingFeel {
    Straight,
    Light,
    Medium,
    Heavy,
    Triplet,
    Custom,
}

impl SwingFeel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight => "平直无摆动",
            Self::Light => "轻度摆动",
            Self::Medium => "中度摆动",
            Self::Heavy => "重度摆动",
            Self::Triplet => "三连音摆动",
            Self::Custom => "自定义摆动",
        }
    }

    pub fn preset_ratio(self) -> Option<f64> {
        match self {
            Self::Straight => Some(0.50),
            Self::Light => Some(0.54),
            Self::Medium => Some(0.58),
            Self::Heavy => Some(0.62),
            Self::Triplet => Some(2.0 / 3.0),
            Self::Custom => None,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Straight => 0,
            Self::Light => 1,
            Self::Medium => 2,
            Self::Heavy => 3,
            Self::Triplet => 4,
            Self::Custom => 5,
        }
    }
}

impl fmt::Display for SwingFeel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideDirection {
    Bidirectional,
    RisingOnly,
    FallingOnly,
}

impl GlideDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bidirectional => "双向滑音",
            Self::RisingOnly => "仅上行滑音",
            Self::FallingOnly => "仅下行滑音",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Bidirectional => 0,
            Self::RisingOnly => 1,
            Self::FallingOnly => 2,
        }
    }
}

impl fmt::Display for GlideDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopBoundaryMode {
    WrapAround,
    ClampHold,
    JumpReset,
}

impl LoopBoundaryMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WrapAround => "循环回绕",
            Self::ClampHold => "末值保持",
            Self::JumpReset => "归零跳转",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::WrapAround => 0,
            Self::ClampHold => 1,
            Self::JumpReset => 2,
        }
    }
}

impl fmt::Display for LoopBoundaryMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetriggerMode {
    AlwaysReset,
    LegatoTie,
    ContinuousPhase,
}

impl RetriggerMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AlwaysReset => "每次重触发",
            Self::LegatoTie => "连音保持",
            Self::ContinuousPhase => "相位连续",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::AlwaysReset => 0,
            Self::LegatoTie => 1,
            Self::ContinuousPhase => 2,
        }
    }
}

impl fmt::Display for RetriggerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezierParams {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Default for CubicBezierParams {
    fn default() -> Self {
        Self {
            x1: 0.42,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        }
    }
}

impl CubicBezierParams {
    pub fn validate(&self) -> Result<(), StepGlideCurveError> {
        if !self.x1.is_finite()
            || !self.x2.is_finite()
            || !self.y1.is_finite()
            || !self.y2.is_finite()
            || !(0.0..=1.0).contains(&self.x1)
            || !(0.0..=1.0).contains(&self.x2)
        {
            return Err(StepGlideCurveError::InvalidBezierPoint);
        }
        Ok(())
    }

    fn sample_x(self, u: f64) -> f64 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * self.x1 + 3.0 * inv * u * u * self.x2 + u * u * u
    }

    fn sample_y(self, u: f64) -> f64 {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * self.y1 + 3.0 * inv * u * u * self.y2 + u * u * u
    }
}

pub fn evaluate_cubic_bezier(
    params: CubicBezierParams,
    x: f64,
) -> Result<f64, StepGlideCurveError> {
    params.validate()?;
    if !x.is_finite() || !(0.0..=1.0).contains(&x) {
        return Err(StepGlideCurveError::InvalidTickProgress);
    }
    if x == 0.0 {
        return Ok(0.0);
    }
    if x == 1.0 {
        return Ok(1.0);
    }
    let mut low = 0.0;
    let mut high = 1.0;
    let mut mid = x;
    for _ in 0..BEZIER_MAX_ITERS {
        mid = 0.5 * (low + high);
        let current_x = params.sample_x(mid);
        if (current_x - x).abs() <= BEZIER_EPS {
            break;
        }
        if current_x < x {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(normalize_zero(params.sample_y(mid)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingSpec {
    pub grid: SwingGrid,
    pub feel: SwingFeel,
    pub ratio: f64,
    pub groove_depth: f64,
    pub offset_ticks: i64,
}

impl Default for SwingSpec {
    fn default() -> Self {
        Self {
            grid: SwingGrid::Sixteenth,
            feel: SwingFeel::Straight,
            ratio: 0.50,
            groove_depth: 1.0,
            offset_ticks: 0,
        }
    }
}

impl SwingSpec {
    pub fn validate(&self) -> Result<(), StepGlideCurveError> {
        if !self.ratio.is_finite() || !(MIN_SWING_RATIO..=MAX_SWING_RATIO).contains(&self.ratio) {
            return Err(StepGlideCurveError::InvalidSwingRatio {
                ratio_bits: self.ratio.to_bits(),
            });
        }
        if !self.groove_depth.is_finite() || !(0.0..=1.0).contains(&self.groove_depth) {
            return Err(StepGlideCurveError::InvalidGrooveDepth {
                depth_bits: self.groove_depth.to_bits(),
            });
        }
        Ok(())
    }

    pub fn effective_ratio(&self) -> Result<f64, StepGlideCurveError> {
        self.validate()?;
        let target_ratio = self.feel.preset_ratio().unwrap_or(self.ratio);
        let blended = 0.50 + (target_ratio - 0.50) * self.groove_depth;
        Ok(normalize_zero(
            blended.clamp(MIN_SWING_RATIO, MAX_SWING_RATIO),
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlideSegmentSpec {
    pub shape: GlideCurveShape,
    pub tension: f64,
    pub glide_fraction: f64,
    pub direction: GlideDirection,
    pub bezier: CubicBezierParams,
}

impl Default for GlideSegmentSpec {
    fn default() -> Self {
        Self {
            shape: GlideCurveShape::Linear,
            tension: 0.0,
            glide_fraction: 1.0,
            direction: GlideDirection::Bidirectional,
            bezier: CubicBezierParams::default(),
        }
    }
}

impl GlideSegmentSpec {
    pub fn validate(&self) -> Result<(), StepGlideCurveError> {
        if !self.tension.is_finite() || !(-1.0..=1.0).contains(&self.tension) {
            return Err(StepGlideCurveError::InvalidTension {
                tension_bits: self.tension.to_bits(),
            });
        }
        if !self.glide_fraction.is_finite() || !(0.0..=1.0).contains(&self.glide_fraction) {
            return Err(StepGlideCurveError::InvalidGlideFraction {
                fraction_bits: self.glide_fraction.to_bits(),
            });
        }
        self.bezier.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SequencerStep {
    pub index: usize,
    pub value: f64,
    pub enabled: bool,
    pub tie_next: bool,
    pub gate_fraction: f64,
    pub glide_override: Option<GlideSegmentSpec>,
    pub probability: f64,
    pub micro_offset_ratio: f64,
}

impl SequencerStep {
    pub fn new(index: usize, value: f64) -> Self {
        Self {
            index,
            value,
            enabled: true,
            tie_next: false,
            gate_fraction: 1.0,
            glide_override: None,
            probability: 1.0,
            micro_offset_ratio: 0.0,
        }
    }

    pub fn validate(&self, total_steps: usize) -> Result<(), StepGlideCurveError> {
        if self.index >= total_steps {
            return Err(StepGlideCurveError::InvalidStepIndex {
                index: self.index,
                total: total_steps,
            });
        }
        if !self.value.is_finite() || !(0.0..=1.0).contains(&self.value) {
            return Err(StepGlideCurveError::InvalidStepValue {
                value_bits: self.value.to_bits(),
            });
        }
        if !self.gate_fraction.is_finite()
            || !(0.0 < self.gate_fraction && self.gate_fraction <= 1.0)
        {
            return Err(StepGlideCurveError::InvalidGateFraction {
                gate_bits: self.gate_fraction.to_bits(),
            });
        }
        if !self.probability.is_finite() || !(0.0..=1.0).contains(&self.probability) {
            return Err(StepGlideCurveError::InvalidProbability {
                prob_bits: self.probability.to_bits(),
            });
        }
        if !self.micro_offset_ratio.is_finite()
            || !(-MAX_MICRO_OFFSET_RATIO..=MAX_MICRO_OFFSET_RATIO)
                .contains(&self.micro_offset_ratio)
        {
            return Err(StepGlideCurveError::InvalidMicroOffset {
                offset_bits: self.micro_offset_ratio.to_bits(),
            });
        }
        if let Some(ref glide) = self.glide_override {
            glide.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SequencerLaneConfig {
    pub lane_id: u64,
    pub name: String,
    pub total_steps: usize,
    pub ppq: u32,
    pub bpm: f64,
    pub swing: SwingSpec,
    pub default_glide: GlideSegmentSpec,
    pub loop_mode: LoopBoundaryMode,
    pub retrigger_mode: RetriggerMode,
    pub min_output: f64,
    pub max_output: f64,
}

impl Default for SequencerLaneConfig {
    fn default() -> Self {
        Self {
            lane_id: 1,
            name: String::from("滤波截止自动化"),
            total_steps: 16,
            ppq: 480,
            bpm: 120.0,
            swing: SwingSpec::default(),
            default_glide: GlideSegmentSpec::default(),
            loop_mode: LoopBoundaryMode::WrapAround,
            retrigger_mode: RetriggerMode::AlwaysReset,
            min_output: 0.0,
            max_output: 1.0,
        }
    }
}

impl SequencerLaneConfig {
    pub fn validate(&self) -> Result<(), StepGlideCurveError> {
        if self.name.trim().is_empty() {
            return Err(StepGlideCurveError::EmptyLaneName);
        }
        if !(MIN_STEPS..=MAX_STEPS).contains(&self.total_steps) {
            return Err(StepGlideCurveError::InvalidStepCount {
                count: self.total_steps,
            });
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(StepGlideCurveError::InvalidPpq { ppq: self.ppq });
        }
        if !self.bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&self.bpm) {
            return Err(StepGlideCurveError::InvalidBpm {
                bpm_bits: self.bpm.to_bits(),
            });
        }
        if !self.min_output.is_finite()
            || !self.max_output.is_finite()
            || self.min_output >= self.max_output
        {
            return Err(StepGlideCurveError::InvalidOutputRange);
        }
        self.swing.validate()?;
        self.default_glide.validate()?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedStepTiming {
    pub step_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub gate_end_tick: u64,
    pub duration_ticks: u64,
    pub is_swung_offbeat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepInterpolationSample {
    pub tick: u64,
    pub step_index: usize,
    pub next_step_index: usize,
    pub local_progress: f64,
    pub curved_progress: f64,
    pub normalized_value: f64,
    pub scaled_value: f64,
    pub glide_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlideLaneTelemetry {
    pub total_steps: usize,
    pub enabled_steps: usize,
    pub tied_steps: usize,
    pub override_steps: usize,
    pub loop_duration_ticks: u64,
    pub digest_fnv1a64: u64,
}

pub fn evaluate_curve_progress(
    shape: GlideCurveShape,
    t: f64,
    tension: f64,
    bezier: CubicBezierParams,
) -> Result<f64, StepGlideCurveError> {
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(StepGlideCurveError::InvalidTickProgress);
    }
    if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
        return Err(StepGlideCurveError::InvalidTension {
            tension_bits: tension.to_bits(),
        });
    }
    if t == 0.0 {
        return Ok(0.0);
    }
    if t == 1.0 && shape != GlideCurveShape::Hold {
        return Ok(1.0);
    }
    let result = match shape {
        GlideCurveShape::Hold => 0.0,
        GlideCurveShape::Linear => t,
        GlideCurveShape::Exponential => {
            let exponent = 2.0 + 3.0 * tension.abs();
            if tension < 0.0 {
                1.0 - (1.0 - t).powf(exponent)
            } else {
                t.powf(exponent)
            }
        }
        GlideCurveShape::Logarithmic => {
            let steepness = 3.0 + 12.0 * (0.5 * (tension + 1.0));
            let num = (1.0 + steepness * t).ln();
            let den = (1.0 + steepness).ln();
            if den == 0.0 { t } else { num / den }
        }
        GlideCurveShape::SCurve => {
            let smooth = t * t * (3.0 - 2.0 * t);
            let k = 1.0 + 1.5 * tension.abs();
            if tension < 0.0 {
                t + (smooth - t) * (1.0 - 0.5 * tension.abs())
            } else {
                let s = 0.5 * (1.0 + ((2.0 * t - 1.0) * k).tanh() / k.tanh());
                s
            }
        }
        GlideCurveShape::SineEase => {
            let pi = std::f64::consts::PI;
            0.5 * (1.0 - (pi * t).cos())
        }
        GlideCurveShape::QuadraticIn => t * t,
        GlideCurveShape::QuadraticOut => 1.0 - (1.0 - t) * (1.0 - t),
        GlideCurveShape::CubicBezier => evaluate_cubic_bezier(bezier, t)?,
    };
    Ok(normalize_zero(result.clamp(0.0, 1.0)))
}

pub fn interpolate_step_pair(
    from_value: f64,
    to_value: f64,
    local_t: f64,
    glide: GlideSegmentSpec,
) -> Result<(f64, f64, bool), StepGlideCurveError> {
    if !from_value.is_finite() || !(0.0..=1.0).contains(&from_value) {
        return Err(StepGlideCurveError::InvalidStepValue {
            value_bits: from_value.to_bits(),
        });
    }
    if !to_value.is_finite() || !(0.0..=1.0).contains(&to_value) {
        return Err(StepGlideCurveError::InvalidStepValue {
            value_bits: to_value.to_bits(),
        });
    }
    if !local_t.is_finite() || !(0.0..=1.0).contains(&local_t) {
        return Err(StepGlideCurveError::InvalidTickProgress);
    }
    glide.validate()?;
    let direction_allows = match glide.direction {
        GlideDirection::Bidirectional => true,
        GlideDirection::RisingOnly => to_value > from_value,
        GlideDirection::FallingOnly => to_value < from_value,
    };
    if !direction_allows || glide.shape == GlideCurveShape::Hold || glide.glide_fraction == 0.0 {
        return Ok((0.0, normalize_zero(from_value), false));
    }
    let scaled_t = if local_t >= glide.glide_fraction {
        1.0
    } else {
        local_t / glide.glide_fraction
    };
    let curved = evaluate_curve_progress(glide.shape, scaled_t, glide.tension, glide.bezier)?;
    let value = from_value + (to_value - from_value) * curved;
    Ok((curved, normalize_zero(value.clamp(0.0, 1.0)), true))
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepSequencerGlideSpec {
    config: SequencerLaneConfig,
    steps: BTreeMap<usize, SequencerStep>,
}

impl StepSequencerGlideSpec {
    pub fn new(config: SequencerLaneConfig) -> Result<Self, StepGlideCurveError> {
        config.validate()?;
        let mut steps = BTreeMap::new();
        for index in 0..config.total_steps {
            steps.insert(index, SequencerStep::new(index, 0.0));
        }
        Ok(Self { config, steps })
    }

    pub fn config(&self) -> &SequencerLaneConfig {
        &self.config
    }

    pub fn set_step(&mut self, step: SequencerStep) -> Result<(), StepGlideCurveError> {
        step.validate(self.config.total_steps)?;
        self.steps.insert(step.index, step);
        Ok(())
    }

    pub fn get_step(&self, index: usize) -> Result<&SequencerStep, StepGlideCurveError> {
        self.steps
            .get(&index)
            .ok_or(StepGlideCurveError::InvalidStepIndex {
                index,
                total: self.config.total_steps,
            })
    }

    pub fn steps(&self) -> &BTreeMap<usize, SequencerStep> {
        &self.steps
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, StepGlideCurveError> {
        self.config.validate()?;
        let ticks_per_sec = (self.config.bpm / 60.0) * f64::from(self.config.ppq);
        Ok(normalize_zero(tick as f64 / ticks_per_sec))
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<u64, StepGlideCurveError> {
        self.config.validate()?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(StepGlideCurveError::NegativeTimeSeconds);
        }
        let ticks_per_sec = (self.config.bpm / 60.0) * f64::from(self.config.ppq);
        Ok((seconds * ticks_per_sec).round().max(0.0) as u64)
    }

    pub fn resolve_step_timings(&self) -> Result<Vec<ResolvedStepTiming>, StepGlideCurveError> {
        self.config.validate()?;
        let base_step = self.config.swing.grid.base_step_ticks(self.config.ppq);
        let pair_ticks = base_step.saturating_mul(2);
        let eff_ratio = self.config.swing.effective_ratio()?;
        let even_ticks = ((pair_ticks as f64) * eff_ratio).round().max(1.0) as u64;
        let odd_ticks = pair_ticks.saturating_sub(even_ticks).max(1);
        let total = self.config.total_steps;
        let mut raw_starts = Vec::with_capacity(total);
        let mut raw_durations = Vec::with_capacity(total);
        let mut cursor = 0_u64;
        for index in 0..total {
            let is_offbeat = index % 2 == 1;
            let dur = if is_offbeat { odd_ticks } else { even_ticks };
            raw_starts.push(cursor);
            raw_durations.push(dur);
            cursor = cursor.saturating_add(dur);
        }
        let loop_total = cursor;
        let mut timings = Vec::with_capacity(total);
        for index in 0..total {
            let step = self.get_step(index)?;
            let base_start = raw_starts[index];
            let base_dur = raw_durations[index];
            let micro_shift = (base_dur as f64 * step.micro_offset_ratio).round() as i64;
            let total_shift = micro_shift.saturating_add(self.config.swing.offset_ticks);
            let shifted_start = if index == 0 {
                0
            } else {
                let candidate = (base_start as i128) + i128::from(total_shift);
                let prev_start = raw_starts[index - 1] as i128 + 1;
                let max_start = (base_start.saturating_add(base_dur).saturating_sub(1)) as i128;
                candidate.clamp(prev_start, max_start) as u64
            };
            let end_tick = if index + 1 < total {
                let next_step = self.get_step(index + 1)?;
                let next_dur = raw_durations[index + 1];
                let next_shift = (next_dur as f64 * next_step.micro_offset_ratio).round() as i64;
                let next_total = next_shift.saturating_add(self.config.swing.offset_ticks);
                let candidate = (raw_starts[index + 1] as i128) + i128::from(next_total);
                let min_end = (shifted_start + 1) as i128;
                let max_end = (raw_starts[index + 1]
                    .saturating_add(next_dur)
                    .saturating_sub(1)) as i128;
                candidate.clamp(min_end, max_end) as u64
            } else {
                loop_total.max(shifted_start + 1)
            };
            let duration_ticks = end_tick.saturating_sub(shifted_start).max(1);
            let gate_duration = if step.tie_next {
                duration_ticks
            } else {
                ((duration_ticks as f64) * step.gate_fraction)
                    .round()
                    .clamp(1.0, duration_ticks as f64) as u64
            };
            timings.push(ResolvedStepTiming {
                step_index: index,
                start_tick: shifted_start,
                end_tick,
                gate_end_tick: shifted_start.saturating_add(gate_duration),
                duration_ticks,
                is_swung_offbeat: index % 2 == 1,
            });
        }
        Ok(timings)
    }

    pub fn loop_duration_ticks(&self) -> Result<u64, StepGlideCurveError> {
        let timings = self.resolve_step_timings()?;
        timings
            .last()
            .map(|entry| entry.end_tick)
            .ok_or(StepGlideCurveError::EmptyTimingTable)
    }

    pub fn sample_at_tick(
        &self,
        tick: u64,
    ) -> Result<StepInterpolationSample, StepGlideCurveError> {
        let timings = self.resolve_step_timings()?;
        let last = timings
            .last()
            .copied()
            .ok_or(StepGlideCurveError::EmptyTimingTable)?;
        let loop_len = last.end_tick.max(1);
        let mapped_tick = match self.config.loop_mode {
            LoopBoundaryMode::WrapAround => tick % loop_len,
            LoopBoundaryMode::ClampHold => tick.min(loop_len),
            LoopBoundaryMode::JumpReset => {
                if tick >= loop_len {
                    return Ok(StepInterpolationSample {
                        tick,
                        step_index: last.step_index,
                        next_step_index: 0,
                        local_progress: 1.0,
                        curved_progress: 1.0,
                        normalized_value: 0.0,
                        scaled_value: normalize_zero(self.config.min_output),
                        glide_active: false,
                    });
                }
                tick
            }
        };
        if self.config.loop_mode == LoopBoundaryMode::ClampHold && tick >= loop_len {
            let final_step = self.get_step(last.step_index)?;
            let scaled = self.scale_output(final_step.value);
            return Ok(StepInterpolationSample {
                tick,
                step_index: last.step_index,
                next_step_index: last.step_index,
                local_progress: 1.0,
                curved_progress: 1.0,
                normalized_value: normalize_zero(final_step.value),
                scaled_value: scaled,
                glide_active: false,
            });
        }
        let mut active = timings[0];
        for &entry in &timings {
            if mapped_tick >= entry.start_tick && mapped_tick < entry.end_tick {
                active = entry;
                break;
            }
        }
        let current_step = self.get_step(active.step_index)?;
        let next_index = (active.step_index + 1) % self.config.total_steps;
        let next_step = self.get_step(next_index)?;
        let elapsed = mapped_tick.saturating_sub(active.start_tick);
        let local_progress = (elapsed as f64 / active.duration_ticks as f64).clamp(0.0, 1.0);
        if !current_step.enabled {
            let scaled = self.scale_output(0.0);
            return Ok(StepInterpolationSample {
                tick,
                step_index: active.step_index,
                next_step_index: next_index,
                local_progress: normalize_zero(local_progress),
                curved_progress: 0.0,
                normalized_value: 0.0,
                scaled_value: scaled,
                glide_active: false,
            });
        }
        let hold_by_tie =
            current_step.tie_next && self.config.retrigger_mode == RetriggerMode::LegatoTie;
        if hold_by_tie || !next_step.enabled {
            let scaled = self.scale_output(current_step.value);
            return Ok(StepInterpolationSample {
                tick,
                step_index: active.step_index,
                next_step_index: next_index,
                local_progress: normalize_zero(local_progress),
                curved_progress: 0.0,
                normalized_value: normalize_zero(current_step.value),
                scaled_value: scaled,
                glide_active: false,
            });
        }
        let glide = current_step
            .glide_override
            .unwrap_or(self.config.default_glide);
        let (curved_progress, normalized_value, glide_active) =
            interpolate_step_pair(current_step.value, next_step.value, local_progress, glide)?;
        let scaled_value = self.scale_output(normalized_value);
        Ok(StepInterpolationSample {
            tick,
            step_index: active.step_index,
            next_step_index: next_index,
            local_progress: normalize_zero(local_progress),
            curved_progress,
            normalized_value,
            scaled_value,
            glide_active,
        })
    }

    pub fn sample_uniform_block(
        &self,
        start_tick: u64,
        tick_step: u64,
        count: usize,
    ) -> Result<Vec<StepInterpolationSample>, StepGlideCurveError> {
        if count == 0 {
            return Err(StepGlideCurveError::InvalidBlockCount { count });
        }
        if tick_step == 0 {
            return Err(StepGlideCurveError::InvalidTickStep { tick_step });
        }
        let mut out = Vec::with_capacity(count);
        let mut cursor = start_tick;
        for _ in 0..count {
            out.push(self.sample_at_tick(cursor)?);
            cursor = cursor.saturating_add(tick_step);
        }
        Ok(out)
    }

    pub fn compute_telemetry(&self) -> Result<GlideLaneTelemetry, StepGlideCurveError> {
        let loop_duration_ticks = self.loop_duration_ticks()?;
        let mut enabled_steps = 0_usize;
        let mut tied_steps = 0_usize;
        let mut override_steps = 0_usize;
        let mut hash = FNV_OFFSET_BASIS;
        fnv_update_u64(&mut hash, self.config.lane_id);
        fnv_update_bytes(&mut hash, self.config.name.as_bytes());
        fnv_update_u64(&mut hash, self.config.total_steps as u64);
        fnv_update_u64(&mut hash, u64::from(self.config.ppq));
        fnv_update_f64(&mut hash, self.config.bpm);
        fnv_update_bytes(
            &mut hash,
            &[
                self.config.swing.grid.code(),
                self.config.swing.feel.code(),
                self.config.default_glide.shape.code(),
                self.config.default_glide.direction.code(),
                self.config.loop_mode.code(),
                self.config.retrigger_mode.code(),
            ],
        );
        fnv_update_f64(&mut hash, self.config.swing.ratio);
        fnv_update_f64(&mut hash, self.config.swing.groove_depth);
        fnv_update_u64(&mut hash, self.config.swing.offset_ticks as u64);
        fnv_update_f64(&mut hash, self.config.min_output);
        fnv_update_f64(&mut hash, self.config.max_output);
        for (&index, step) in &self.steps {
            if step.enabled {
                enabled_steps += 1;
            }
            if step.tie_next {
                tied_steps += 1;
            }
            if step.glide_override.is_some() {
                override_steps += 1;
            }
            fnv_update_u64(&mut hash, index as u64);
            fnv_update_f64(&mut hash, step.value);
            fnv_update_bytes(
                &mut hash,
                &[u8::from(step.enabled), u8::from(step.tie_next)],
            );
            fnv_update_f64(&mut hash, step.gate_fraction);
            fnv_update_f64(&mut hash, step.probability);
            fnv_update_f64(&mut hash, step.micro_offset_ratio);
            if let Some(ref glide) = step.glide_override {
                fnv_update_bytes(&mut hash, &[1, glide.shape.code(), glide.direction.code()]);
                fnv_update_f64(&mut hash, glide.tension);
                fnv_update_f64(&mut hash, glide.glide_fraction);
            } else {
                fnv_update_bytes(&mut hash, &[0]);
            }
        }
        Ok(GlideLaneTelemetry {
            total_steps: self.config.total_steps,
            enabled_steps,
            tied_steps,
            override_steps,
            loop_duration_ticks,
            digest_fnv1a64: hash,
        })
    }

    fn scale_output(&self, normalized: f64) -> f64 {
        let span = self.config.max_output - self.config.min_output;
        normalize_zero(self.config.min_output + normalized.clamp(0.0, 1.0) * span)
    }
}

#[cfg(test)]
mod tests;
