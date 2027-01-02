use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SECONDS_PER_MINUTE: f64 = 60.0;
const TAYLOR_THRESHOLD: f64 = 1.0e-7;
const ZERO_DELTA_EPSILON: f64 = 1.0e-12;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_MIN_BPM: f64 = 1.0;
const DEFAULT_MAX_BPM: f64 = 999.0;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_EPSILON_SECONDS: f64 = 1.0e-12;
const DEFAULT_EPSILON_BEATS: f64 = 1.0e-12;
const DEFAULT_MAX_NEWTON_ITERS: usize = 64;
const DEFAULT_MAX_BISECTION_ITERS: usize = 96;
const MAX_CURVATURE_ABS: f64 = 24.0;
const MAX_QUADRATURE_SUBDIVISIONS: usize = 64;
const GAUSS_LEGENDRE_8_NODES: [f64; 8] = [
    -0.960_289_856_497_536_3,
    -0.796_666_477_413_626_7,
    -0.525_532_409_916_329,
    -0.183_434_642_495_649_8,
    0.183_434_642_495_649_8,
    0.525_532_409_916_329,
    0.796_666_477_413_626_7,
    0.960_289_856_497_536_3,
];
const GAUSS_LEGENDRE_8_WEIGHTS: [f64; 8] = [
    0.101_228_536_290_376_26,
    0.222_381_034_453_374_48,
    0.313_706_645_877_887_3,
    0.362_683_783_378_362,
    0.362_683_783_378_362,
    0.313_706_645_877_887_3,
    0.222_381_034_453_374_48,
    0.101_228_536_290_376_26,
];

pub type Result<T> = std::result::Result<T, TempoMapError>;

#[derive(Debug, Clone, PartialEq)]
pub enum TempoMapError {
    InvalidSampleRate {
        value: f64,
    },
    InvalidPpq {
        value: u32,
    },
    InvalidBpm {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidBpmBounds {
        min: f64,
        max: f64,
    },
    InvalidCurvature {
        value: f64,
        max_abs: f64,
    },
    InvalidTolerance {
        name: String,
        value: f64,
    },
    InvalidIterationLimit {
        name: String,
        value: usize,
    },
    InvalidTickPosition {
        value: i64,
    },
    InvalidBeatPosition {
        value: f64,
    },
    InvalidSecondsPosition {
        value: f64,
    },
    InvalidFramePosition {
        value: f64,
    },
    InvalidFrameRange {
        start: i64,
        end: i64,
    },
    InvalidTickRange {
        start: i64,
        end: i64,
    },
    InvalidBeatRange {
        start: f64,
        end: f64,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidBarIndex {
        bar: u64,
    },
    InvalidBarBeatTick {
        bar: u64,
        beat: u32,
        tick: u32,
    },
    MissingOriginNode,
    DuplicateNodeTick {
        tick: i64,
    },
    DuplicateNodeId {
        id: u64,
    },
    NodeNotFound {
        tick: i64,
    },
    TimeSignatureNotFound {
        tick: i64,
    },
    CannotRemoveOriginNode,
    CannotRemoveOriginTimeSignature,
    EmptyTempoMap,
    InvalidSegmentIndex {
        index: usize,
        count: usize,
    },
    NonMonotonicTimeline {
        segment_index: usize,
        detail: String,
    },
    NumericalConvergenceFailed {
        context: String,
        residual: f64,
    },
    PrecisionAuditFailed {
        max_error: f64,
        tolerance: f64,
    },
    ScaleFactorInvalid {
        factor: f64,
    },
    OverflowDetected {
        context: String,
    },
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率无效：{value} Hz，必须为大于零的有限浮点数")
            }
            Self::InvalidPpq { value } => {
                write!(f, "每四分音符刻度数 PPQ 无效：{value}，必须大于零")
            }
            Self::InvalidBpm { value, min, max } => {
                write!(f, "速度值无效：{value} BPM，允许范围为 [{min}, {max}]")
            }
            Self::InvalidBpmBounds { min, max } => {
                write!(f, "速度上下界配置无效：min={min}, max={max}")
            }
            Self::InvalidCurvature { value, max_abs } => {
                write!(f, "指数变速曲率无效：{value}，绝对值不得超过 {max_abs}")
            }
            Self::InvalidTolerance { name, value } => {
                write!(f, "数值容差配置 {name} 无效：{value}，必须为大于零的有限值")
            }
            Self::InvalidIterationLimit { name, value } => {
                write!(f, "迭代上限配置 {name} 无效：{value}，必须大于零")
            }
            Self::InvalidTickPosition { value } => {
                write!(f, "刻度位置无效：{value}，当前配置不允许负值位置")
            }
            Self::InvalidBeatPosition { value } => {
                write!(f, "拍点位置无效：{value}，必须为满足当前配置范围的有限值")
            }
            Self::InvalidSecondsPosition { value } => {
                write!(f, "时间秒数无效：{value}，必须为满足当前配置范围的有限值")
            }
            Self::InvalidFramePosition { value } => {
                write!(f, "采样帧位置无效：{value}，必须为满足当前配置范围的有限值")
            }
            Self::InvalidFrameRange { start, end } => {
                write!(f, "采样帧区间无效：起始帧 {start} 不得大于结束帧 {end}")
            }
            Self::InvalidTickRange { start, end } => {
                write!(f, "刻度区间无效：起始刻度 {start} 不得大于结束刻度 {end}")
            }
            Self::InvalidBeatRange { start, end } => {
                write!(f, "拍点区间无效：起始拍 {start} 不得大于结束拍 {end}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子须大于零且分母须为 2 的幂（1..=64）"
                )
            }
            Self::InvalidBarIndex { bar } => {
                write!(f, "小节序号无效：{bar}，小节序号从 1 开始")
            }
            Self::InvalidBarBeatTick { bar, beat, tick } => {
                write!(f, "小节拍刻度坐标无效：{bar}:{beat}:{tick}")
            }
            Self::MissingOriginNode => {
                write!(f, "变速表缺少刻度 0 处的起始速度节点")
            }
            Self::DuplicateNodeTick { tick } => {
                write!(f, "刻度 {tick} 处已存在速度节点，不允许重复插入")
            }
            Self::DuplicateNodeId { id } => {
                write!(f, "速度节点编号 {id} 已存在，不允许重复")
            }
            Self::NodeNotFound { tick } => {
                write!(f, "未在刻度 {tick} 处找到速度节点")
            }
            Self::TimeSignatureNotFound { tick } => {
                write!(f, "未在刻度 {tick} 处找到拍号变更事件")
            }
            Self::CannotRemoveOriginNode => {
                write!(f, "不允许删除刻度 0 处的起始速度节点")
            }
            Self::CannotRemoveOriginTimeSignature => {
                write!(f, "不允许删除刻度 0 处的初始拍号事件")
            }
            Self::EmptyTempoMap => {
                write!(f, "变速表为空，至少需要一个速度节点")
            }
            Self::InvalidSegmentIndex { index, count } => {
                write!(f, "变速段索引越界：{index}，当前共有 {count} 个变速段")
            }
            Self::NonMonotonicTimeline {
                segment_index,
                detail,
            } => {
                write!(f, "第 {segment_index} 个变速段出现非单调时间轴：{detail}")
            }
            Self::NumericalConvergenceFailed { context, residual } => {
                write!(f, "数值求解未收敛（{context}），残差：{residual}")
            }
            Self::PrecisionAuditFailed {
                max_error,
                tolerance,
            } => {
                write!(
                    f,
                    "精度校验未通过：最大误差 {max_error} 超过容差 {tolerance}"
                )
            }
            Self::ScaleFactorInvalid { factor } => {
                write!(f, "速度缩放系数无效：{factor}，必须为大于零的有限浮点数")
            }
            Self::OverflowDetected { context } => {
                write!(f, "数值转换发生溢出：{context}")
            }
        }
    }
}

impl Error for TempoMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickPos(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct BeatPos(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleFrame(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct TimeSeconds(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct BpmValue(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct SampleRateHz(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameRoundingMode {
    #[default]
    Nearest,
    Floor,
    Ceil,
    Truncate,
}

impl FrameRoundingMode {
    pub fn apply(self, value: f64) -> Result<i64> {
        if !value.is_finite() {
            return Err(TempoMapError::InvalidFramePosition { value });
        }
        let rounded = match self {
            Self::Nearest => value.round(),
            Self::Floor => value.floor(),
            Self::Ceil => value.ceil(),
            Self::Truncate => value.trunc(),
        };
        if rounded < (i64::MIN as f64) || rounded > (i64::MAX as f64) {
            return Err(TempoMapError::OverflowDetected {
                context: format!("采样帧 {rounded} 超出 i64 表示范围"),
            });
        }
        Ok(rounded as i64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridDivision {
    WholeBar,
    Beat,
    HalfBeat,
    QuarterBeat,
    EighthNote,
    SixteenthNote,
    ThirtySecondNote,
    TripletQuarter,
    TripletEighth,
    CustomTicks(u32),
}

impl GridDivision {
    pub fn ticks(self, ppq: u32, signature: TimeSignature) -> u32 {
        let base = ppq.max(1);
        match self {
            Self::WholeBar => signature.ticks_per_bar(base),
            Self::Beat => signature.ticks_per_beat_unit(base),
            Self::HalfBeat => (signature.ticks_per_beat_unit(base) / 2).max(1),
            Self::QuarterBeat => (signature.ticks_per_beat_unit(base) / 4).max(1),
            Self::EighthNote => (base / 2).max(1),
            Self::SixteenthNote => (base / 4).max(1),
            Self::ThirtySecondNote => (base / 8).max(1),
            Self::TripletQuarter => ((base * 2) / 3).max(1),
            Self::TripletEighth => (base / 3).max(1),
            Self::CustomTicks(t) => t.max(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TempoCurveShape {
    #[default]
    Step,
    Linear,
    Exponential {
        curvature: f64,
    },
}

impl TempoCurveShape {
    pub fn is_ramp(self) -> bool {
        !matches!(self, Self::Step)
    }

    pub fn validate(self) -> Result<()> {
        match self {
            Self::Step | Self::Linear => Ok(()),
            Self::Exponential { curvature } => {
                if !curvature.is_finite() || curvature.abs() > MAX_CURVATURE_ABS {
                    return Err(TempoMapError::InvalidCurvature {
                        value: curvature,
                        max_abs: MAX_CURVATURE_ABS,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn kind_name(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Linear => "linear",
            Self::Exponential { .. } => "exponential",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapConfig {
    pub sample_rate_hz: f64,
    pub ppq: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub default_bpm: f64,
    pub epsilon_seconds: f64,
    pub epsilon_beats: f64,
    pub max_newton_iterations: usize,
    pub max_bisection_iterations: usize,
    pub allow_negative_positions: bool,
}

impl Default for TempoMapConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            ppq: DEFAULT_PPQ,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            default_bpm: DEFAULT_BPM,
            epsilon_seconds: DEFAULT_EPSILON_SECONDS,
            epsilon_beats: DEFAULT_EPSILON_BEATS,
            max_newton_iterations: DEFAULT_MAX_NEWTON_ITERS,
            max_bisection_iterations: DEFAULT_MAX_BISECTION_ITERS,
            allow_negative_positions: false,
        }
    }
}

impl TempoMapConfig {
    pub fn validate(&self) -> Result<()> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(TempoMapError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.ppq == 0 {
            return Err(TempoMapError::InvalidPpq { value: self.ppq });
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.max_bpm < self.min_bpm
        {
            return Err(TempoMapError::InvalidBpmBounds {
                min: self.min_bpm,
                max: self.max_bpm,
            });
        }
        self.validate_bpm(self.default_bpm)?;
        if !self.epsilon_seconds.is_finite() || self.epsilon_seconds <= 0.0 {
            return Err(TempoMapError::InvalidTolerance {
                name: "epsilon_seconds".to_string(),
                value: self.epsilon_seconds,
            });
        }
        if !self.epsilon_beats.is_finite() || self.epsilon_beats <= 0.0 {
            return Err(TempoMapError::InvalidTolerance {
                name: "epsilon_beats".to_string(),
                value: self.epsilon_beats,
            });
        }
        if self.max_newton_iterations == 0 {
            return Err(TempoMapError::InvalidIterationLimit {
                name: "max_newton_iterations".to_string(),
                value: self.max_newton_iterations,
            });
        }
        if self.max_bisection_iterations == 0 {
            return Err(TempoMapError::InvalidIterationLimit {
                name: "max_bisection_iterations".to_string(),
                value: self.max_bisection_iterations,
            });
        }
        Ok(())
    }

    pub fn validate_bpm(&self, bpm: f64) -> Result<()> {
        if !bpm.is_finite() || bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(TempoMapError::InvalidBpm {
                value: bpm,
                min: self.min_bpm,
                max: self.max_bpm,
            });
        }
        Ok(())
    }

    pub fn validate_tick(&self, tick: i64) -> Result<()> {
        if !self.allow_negative_positions && tick < 0 {
            return Err(TempoMapError::InvalidTickPosition { value: tick });
        }
        Ok(())
    }

    pub fn validate_beat(&self, beat: f64) -> Result<()> {
        if !beat.is_finite() || (!self.allow_negative_positions && beat < 0.0) {
            return Err(TempoMapError::InvalidBeatPosition { value: beat });
        }
        Ok(())
    }

    pub fn validate_seconds(&self, seconds: f64) -> Result<()> {
        if !seconds.is_finite() || (!self.allow_negative_positions && seconds < 0.0) {
            return Err(TempoMapError::InvalidSecondsPosition { value: seconds });
        }
        Ok(())
    }

    pub fn validate_frame_f64(&self, frame: f64) -> Result<()> {
        if !frame.is_finite() || (!self.allow_negative_positions && frame < 0.0) {
            return Err(TempoMapError::InvalidFramePosition { value: frame });
        }
        Ok(())
    }

    pub fn tick_to_beat(&self, tick: i64) -> f64 {
        (tick as f64) / (self.ppq as f64)
    }

    pub fn beat_to_tick_f64(&self, beat: f64) -> f64 {
        beat * (self.ppq as f64)
    }

    pub fn beat_to_tick_rounded(&self, beat: f64) -> Result<i64> {
        let value = self.beat_to_tick_f64(beat);
        if !value.is_finite() || value < (i64::MIN as f64) || value > (i64::MAX as f64) {
            return Err(TempoMapError::OverflowDetected {
                context: format!("拍点 {beat} 转换为刻度时超出 i64 范围"),
            });
        }
        Ok(value.round() as i64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoNode {
    pub id: u64,
    pub tick: i64,
    pub bpm: f64,
    pub curve: TempoCurveShape,
    pub label: String,
}

impl TempoNode {
    pub fn new(id: u64, tick: i64, bpm: f64, curve: TempoCurveShape) -> Self {
        Self {
            id,
            tick,
            bpm,
            curve,
            label: String::new(),
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn beat(&self, ppq: u32) -> f64 {
        (self.tick as f64) / (ppq.max(1) as f64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoSegment {
    pub index: usize,
    pub node_id: u64,
    pub start_tick: i64,
    pub end_tick: Option<i64>,
    pub start_beat: f64,
    pub end_beat: Option<f64>,
    pub start_seconds: f64,
    pub end_seconds: Option<f64>,
    pub start_frame: f64,
    pub end_frame: Option<f64>,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub curve: TempoCurveShape,
    pub duration_beats: Option<f64>,
    pub duration_seconds: Option<f64>,
    pub duration_frames: Option<f64>,
}

impl TempoSegment {
    pub fn is_open_ended(&self) -> bool {
        self.end_beat.is_none()
    }

    pub fn is_constant_bpm(&self) -> bool {
        match self.curve {
            TempoCurveShape::Step => true,
            TempoCurveShape::Linear | TempoCurveShape::Exponential { .. } => {
                (self.end_bpm - self.start_bpm).abs() <= ZERO_DELTA_EPSILON
            }
        }
    }

    pub fn bpm_at_beat(&self, beat: f64) -> f64 {
        let delta_b = (beat - self.start_beat).max(0.0);
        if self.is_constant_bpm() {
            return self.start_bpm;
        }
        let Some(total_beats) = self.duration_beats else {
            return self.start_bpm;
        };
        if total_beats <= ZERO_DELTA_EPSILON {
            return self.start_bpm;
        }
        let u = (delta_b / total_beats).clamp(0.0, 1.0);
        bpm_at_normalized(self.start_bpm, self.end_bpm, self.curve, u)
    }

    pub fn integrate_from_start_beats(&self, delta_beats: f64) -> Result<f64> {
        if !delta_beats.is_finite() {
            return Err(TempoMapError::InvalidBeatPosition { value: delta_beats });
        }
        if delta_beats == 0.0 {
            return Ok(0.0);
        }
        if self.is_constant_bpm() {
            return Ok(delta_beats * SECONDS_PER_MINUTE / self.start_bpm);
        }
        let Some(total_beats) = self.duration_beats else {
            return Ok(delta_beats * SECONDS_PER_MINUTE / self.start_bpm);
        };
        if total_beats <= ZERO_DELTA_EPSILON {
            return Ok(0.0);
        }
        match self.curve {
            TempoCurveShape::Step => Ok(delta_beats * SECONDS_PER_MINUTE / self.start_bpm),
            TempoCurveShape::Linear => Ok(integrate_linear_bpm(
                self.start_bpm,
                self.end_bpm,
                total_beats,
                delta_beats,
            )),
            TempoCurveShape::Exponential { curvature } => {
                if curvature.abs() <= TAYLOR_THRESHOLD {
                    Ok(integrate_geometric_bpm(
                        self.start_bpm,
                        self.end_bpm,
                        total_beats,
                        delta_beats,
                    ))
                } else {
                    Ok(integrate_curved_exponential_bpm(
                        self.start_bpm,
                        self.end_bpm,
                        total_beats,
                        delta_beats,
                        curvature,
                    ))
                }
            }
        }
    }

    pub fn invert_seconds_to_delta_beats(
        &self,
        delta_seconds: f64,
        epsilon_seconds: f64,
        epsilon_beats: f64,
        max_newton_iters: usize,
        max_bisection_iters: usize,
    ) -> Result<f64> {
        if !delta_seconds.is_finite() {
            return Err(TempoMapError::InvalidSecondsPosition {
                value: delta_seconds,
            });
        }
        if delta_seconds == 0.0 {
            return Ok(0.0);
        }
        if self.is_constant_bpm() {
            return Ok(delta_seconds * self.start_bpm / SECONDS_PER_MINUTE);
        }
        let Some(total_beats) = self.duration_beats else {
            return Ok(delta_seconds * self.start_bpm / SECONDS_PER_MINUTE);
        };
        if total_beats <= ZERO_DELTA_EPSILON {
            return Ok(0.0);
        }
        match self.curve {
            TempoCurveShape::Step => Ok(delta_seconds * self.start_bpm / SECONDS_PER_MINUTE),
            TempoCurveShape::Linear => Ok(invert_linear_bpm(
                self.start_bpm,
                self.end_bpm,
                total_beats,
                delta_seconds,
            )),
            TempoCurveShape::Exponential { curvature } => {
                if curvature.abs() <= TAYLOR_THRESHOLD {
                    Ok(invert_geometric_bpm(
                        self.start_bpm,
                        self.end_bpm,
                        total_beats,
                        delta_seconds,
                    ))
                } else {
                    invert_curved_exponential_bpm(
                        self.start_bpm,
                        self.end_bpm,
                        total_beats,
                        delta_seconds,
                        curvature,
                        epsilon_seconds,
                        epsilon_beats,
                        max_newton_iters,
                        max_bisection_iters,
                    )
                }
            }
        }
    }

    pub fn derivative_dt_db(&self, beat: f64) -> f64 {
        let bpm = self.bpm_at_beat(beat);
        SECONDS_PER_MINUTE / bpm
    }

    pub fn derivative_db_dt(&self, beat: f64) -> f64 {
        let bpm = self.bpm_at_beat(beat);
        bpm / SECONDS_PER_MINUTE
    }

    pub fn average_bpm(&self) -> f64 {
        match (self.duration_beats, self.duration_seconds) {
            (Some(db), Some(dt)) if dt > ZERO_DELTA_EPSILON => db * SECONDS_PER_MINUTE / dt,
            _ => self.start_bpm,
        }
    }

    pub fn min_bpm(&self) -> f64 {
        if self.is_constant_bpm() {
            self.start_bpm
        } else {
            self.start_bpm.min(self.end_bpm)
        }
    }

    pub fn max_bpm(&self) -> f64 {
        if self.is_constant_bpm() {
            self.start_bpm
        } else {
            self.start_bpm.max(self.end_bpm)
        }
    }
}

fn bpm_at_normalized(start_bpm: f64, end_bpm: f64, curve: TempoCurveShape, u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    match curve {
        TempoCurveShape::Step => start_bpm,
        TempoCurveShape::Linear => start_bpm + (end_bpm - start_bpm) * clamped,
        TempoCurveShape::Exponential { curvature } => {
            if curvature.abs() <= TAYLOR_THRESHOLD {
                let ratio = end_bpm / start_bpm;
                start_bpm * ratio.powf(clamped)
            } else {
                let denom = curvature.exp_m1();
                let weight = (curvature * clamped).exp_m1() / denom;
                start_bpm + (end_bpm - start_bpm) * weight
            }
        }
    }
}

fn ratio_ln1p_over_x(x: f64) -> f64 {
    if x.abs() < TAYLOR_THRESHOLD {
        1.0 - 0.5 * x + (x * x) / 3.0 - (x * x * x) / 4.0 + (x * x * x * x) / 5.0
    } else {
        x.ln_1p() / x
    }
}

fn ratio_expm1_over_y(y: f64) -> f64 {
    if y.abs() < TAYLOR_THRESHOLD {
        1.0 + 0.5 * y + (y * y) / 6.0 + (y * y * y) / 24.0 + (y * y * y * y) / 120.0
    } else {
        y.exp_m1() / y
    }
}

fn ratio_neg_expm1_neg_over_z(z: f64) -> f64 {
    if z.abs() < TAYLOR_THRESHOLD {
        1.0 - 0.5 * z + (z * z) / 6.0 - (z * z * z) / 24.0 + (z * z * z * z) / 120.0
    } else {
        (-((-z).exp_m1())) / z
    }
}

fn integrate_linear_bpm(start_bpm: f64, end_bpm: f64, total_beats: f64, delta_beats: f64) -> f64 {
    let slope = (end_bpm - start_bpm) / total_beats;
    let x = (slope * delta_beats) / start_bpm;
    (SECONDS_PER_MINUTE * delta_beats / start_bpm) * ratio_ln1p_over_x(x)
}

fn invert_linear_bpm(start_bpm: f64, end_bpm: f64, total_beats: f64, delta_seconds: f64) -> f64 {
    let slope = (end_bpm - start_bpm) / total_beats;
    let y = (slope * delta_seconds) / SECONDS_PER_MINUTE;
    (start_bpm * delta_seconds / SECONDS_PER_MINUTE) * ratio_expm1_over_y(y)
}

fn integrate_geometric_bpm(
    start_bpm: f64,
    end_bpm: f64,
    total_beats: f64,
    delta_beats: f64,
) -> f64 {
    let r = (end_bpm / start_bpm).ln();
    let u = delta_beats / total_beats;
    let z = r * u;
    (SECONDS_PER_MINUTE * delta_beats / start_bpm) * ratio_neg_expm1_neg_over_z(z)
}

fn invert_geometric_bpm(start_bpm: f64, end_bpm: f64, total_beats: f64, delta_seconds: f64) -> f64 {
    let r = (end_bpm / start_bpm).ln();
    let scale = (start_bpm * delta_seconds) / (SECONDS_PER_MINUTE * total_beats);
    let inner = (-r * scale).clamp(-0.999_999_999_999, f64::INFINITY);
    if r.abs() < TAYLOR_THRESHOLD {
        return scale * total_beats * (1.0 + 0.5 * r * scale + (r * scale) * (r * scale) / 3.0);
    }
    let u = -(inner.ln_1p() / r);
    (u * total_beats).clamp(0.0, total_beats)
}

fn choose_quadrature_subdivisions(
    start_bpm: f64,
    end_bpm: f64,
    curvature: f64,
    u_end: f64,
) -> usize {
    let ratio = (end_bpm / start_bpm).max(start_bpm / end_bpm).ln().abs();
    let complexity = (curvature.abs() * 0.6 + ratio * 2.5) * u_end.max(0.25);
    let n = (complexity.ceil() as usize).max(2);
    n.min(MAX_QUADRATURE_SUBDIVISIONS)
}

fn integrate_curved_exponential_bpm(
    start_bpm: f64,
    end_bpm: f64,
    total_beats: f64,
    delta_beats: f64,
    curvature: f64,
) -> f64 {
    let u_end = (delta_beats / total_beats).clamp(0.0, 1.0);
    if u_end == 0.0 {
        return 0.0;
    }
    let subdivisions = choose_quadrature_subdivisions(start_bpm, end_bpm, curvature, u_end);
    let h = u_end / (subdivisions as f64);
    let curve = TempoCurveShape::Exponential { curvature };
    let mut sum = 0.0;
    for sub in 0..subdivisions {
        let a = (sub as f64) * h;
        let b = a + h;
        let mid = 0.5 * (a + b);
        let half = 0.5 * (b - a);
        let mut local = 0.0;
        for i in 0..8 {
            let u = mid + half * GAUSS_LEGENDRE_8_NODES[i];
            let bpm = bpm_at_normalized(start_bpm, end_bpm, curve, u);
            local += GAUSS_LEGENDRE_8_WEIGHTS[i] * (SECONDS_PER_MINUTE / bpm);
        }
        sum += half * local;
    }
    sum * total_beats
}

fn invert_curved_exponential_bpm(
    start_bpm: f64,
    end_bpm: f64,
    total_beats: f64,
    target_seconds: f64,
    curvature: f64,
    epsilon_seconds: f64,
    epsilon_beats: f64,
    max_newton_iters: usize,
    max_bisection_iters: usize,
) -> Result<f64> {
    let curve = TempoCurveShape::Exponential { curvature };
    let mut lo = 0.0;
    let mut hi = total_beats;
    let total_sec =
        integrate_curved_exponential_bpm(start_bpm, end_bpm, total_beats, total_beats, curvature);
    if target_seconds <= 0.0 {
        return Ok(0.0);
    }
    if target_seconds >= total_sec - epsilon_seconds {
        return Ok(total_beats);
    }
    let mut x = (target_seconds / total_sec).clamp(0.0, 1.0) * total_beats;
    for _ in 0..max_newton_iters {
        let fx = integrate_curved_exponential_bpm(start_bpm, end_bpm, total_beats, x, curvature)
            - target_seconds;
        if fx.abs() <= epsilon_seconds {
            return Ok(x);
        }
        if fx < 0.0 {
            lo = x;
        } else {
            hi = x;
        }
        if (hi - lo) <= epsilon_beats {
            return Ok(0.5 * (lo + hi));
        }
        let u = (x / total_beats).clamp(0.0, 1.0);
        let bpm = bpm_at_normalized(start_bpm, end_bpm, curve, u);
        let dfx = SECONDS_PER_MINUTE / bpm;
        let candidate = x - fx / dfx;
        if candidate > lo && candidate < hi {
            x = candidate;
        } else {
            x = 0.5 * (lo + hi);
        }
    }
    let mut a = lo;
    let mut b = hi;
    for _ in 0..max_bisection_iters {
        let mid = 0.5 * (a + b);
        let fm = integrate_curved_exponential_bpm(start_bpm, end_bpm, total_beats, mid, curvature)
            - target_seconds;
        if fm.abs() <= epsilon_seconds || (b - a) <= epsilon_beats {
            return Ok(mid);
        }
        if fm < 0.0 {
            a = mid;
        } else {
            b = mid;
        }
    }
    let residual = (integrate_curved_exponential_bpm(
        start_bpm,
        end_bpm,
        total_beats,
        0.5 * (a + b),
        curvature,
    ) - target_seconds)
        .abs();
    if residual <= epsilon_seconds * 100.0 {
        return Ok(0.5 * (a + b));
    }
    Err(TempoMapError::NumericalConvergenceFailed {
        context: "曲线指数变速段拍点反解".to_string(),
        residual,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(self) -> Result<()> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64);
        if self.numerator == 0 || !valid_denom {
            return Err(TempoMapError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beats_per_bar_quarter(self) -> f64 {
        (self.numerator as f64) * 4.0 / (self.denominator as f64)
    }

    pub fn ticks_per_beat_unit(self, ppq: u32) -> u32 {
        ((ppq as u64) * 4 / (self.denominator as u64)).max(1) as u32
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u32 {
        ((ppq as u64) * 4 * (self.numerator as u64) / (self.denominator as u64)).max(1) as u32
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignatureEvent {
    pub bar: u64,
    pub tick: i64,
    pub beat: f64,
    pub signature: TimeSignature,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u32,
    pub tick: u32,
    pub sub_tick_fraction: f64,
}

impl BarBeatTick {
    pub fn new(bar: u64, beat: u32, tick: u32) -> Self {
        Self {
            bar,
            beat,
            tick,
            sub_tick_fraction: 0.0,
        }
    }

    pub fn format_display(&self) -> String {
        format!("{}:{}:{:03}", self.bar, self.beat, self.tick)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignatureMap {
    ppq: u32,
    events_by_tick: BTreeMap<i64, TimeSignature>,
    compiled: Vec<TimeSignatureEvent>,
}

impl TimeSignatureMap {
    pub fn new(ppq: u32, initial: TimeSignature) -> Result<Self> {
        if ppq == 0 {
            return Err(TempoMapError::InvalidPpq { value: ppq });
        }
        initial.validate()?;
        let mut events_by_tick = BTreeMap::new();
        events_by_tick.insert(0, initial);
        let mut map = Self {
            ppq,
            events_by_tick,
            compiled: Vec::new(),
        };
        map.rebuild()?;
        Ok(map)
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn set_ppq(&mut self, ppq: u32) -> Result<()> {
        if ppq == 0 {
            return Err(TempoMapError::InvalidPpq { value: ppq });
        }
        self.ppq = ppq;
        self.rebuild()
    }

    pub fn len(&self) -> usize {
        self.compiled.len()
    }

    pub fn is_empty(&self) -> bool {
        self.compiled.is_empty()
    }

    pub fn events(&self) -> &[TimeSignatureEvent] {
        &self.compiled
    }

    pub fn insert(&mut self, tick: i64, signature: TimeSignature) -> Result<()> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTickPosition { value: tick });
        }
        signature.validate()?;
        self.events_by_tick.insert(tick, signature);
        self.rebuild()
    }

    pub fn remove(&mut self, tick: i64) -> Result<TimeSignature> {
        if tick == 0 {
            return Err(TempoMapError::CannotRemoveOriginTimeSignature);
        }
        let removed = self
            .events_by_tick
            .remove(&tick)
            .ok_or(TempoMapError::TimeSignatureNotFound { tick })?;
        self.rebuild()?;
        Ok(removed)
    }

    pub fn rebuild(&mut self) -> Result<()> {
        if !self.events_by_tick.contains_key(&0) {
            return Err(TempoMapError::CannotRemoveOriginTimeSignature);
        }
        self.compiled.clear();
        let mut current_bar: u64 = 1;
        let mut prev_tick: i64 = 0;
        let mut prev_sig = TimeSignature::default();
        for (idx, (&tick, &sig)) in self.events_by_tick.iter().enumerate() {
            sig.validate()?;
            if idx == 0 {
                current_bar = 1;
            } else {
                let delta_ticks = tick - prev_tick;
                let tpb = i64::from(prev_sig.ticks_per_bar(self.ppq));
                let whole_bars = delta_ticks / tpb;
                let remainder = delta_ticks % tpb;
                current_bar += whole_bars as u64;
                if remainder > 0 {
                    current_bar += 1;
                }
            }
            self.compiled.push(TimeSignatureEvent {
                bar: current_bar,
                tick,
                beat: (tick as f64) / (self.ppq as f64),
                signature: sig,
            });
            prev_tick = tick;
            prev_sig = sig;
        }
        Ok(())
    }

    pub fn find_event_index_by_tick(&self, tick: i64) -> usize {
        match self.compiled.binary_search_by_key(&tick, |e| e.tick) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    pub fn find_event_index_by_beat(&self, beat: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.compiled.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.compiled[mid].beat <= beat {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn find_event_index_by_bar(&self, bar: u64) -> usize {
        match self.compiled.binary_search_by_key(&bar, |e| e.bar) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    pub fn signature_at_tick(&self, tick: i64) -> TimeSignature {
        self.compiled[self.find_event_index_by_tick(tick)].signature
    }

    pub fn signature_at_beat(&self, beat: f64) -> TimeSignature {
        self.compiled[self.find_event_index_by_beat(beat)].signature
    }

    pub fn bar_start_tick(&self, bar: u64) -> Result<i64> {
        if bar == 0 {
            return Err(TempoMapError::InvalidBarIndex { bar });
        }
        let event = &self.compiled[self.find_event_index_by_bar(bar)];
        let bars_after = bar.saturating_sub(event.bar);
        let tpb = i64::from(event.signature.ticks_per_bar(self.ppq));
        let offset = (bars_after as i64).checked_mul(tpb).ok_or_else(|| {
            TempoMapError::OverflowDetected {
                context: format!("计算小节 {bar} 起始刻度溢出"),
            }
        })?;
        event
            .tick
            .checked_add(offset)
            .ok_or_else(|| TempoMapError::OverflowDetected {
                context: format!("计算小节 {bar} 起始刻度加法溢出"),
            })
    }

    pub fn bar_length_ticks(&self, bar: u64) -> Result<u32> {
        if bar == 0 {
            return Err(TempoMapError::InvalidBarIndex { bar });
        }
        let idx = self.find_event_index_by_bar(bar);
        let event = &self.compiled[idx];
        let nominal = event.signature.ticks_per_bar(self.ppq);
        let start = self.bar_start_tick(bar)?;
        if let Some(next) = self.compiled.get(idx + 1) {
            let gap = next.tick - start;
            if gap > 0 && gap < i64::from(nominal) {
                return Ok(gap as u32);
            }
        }
        Ok(nominal)
    }

    pub fn bar_length_beats(&self, bar: u64) -> Result<f64> {
        Ok((self.bar_length_ticks(bar)? as f64) / (self.ppq as f64))
    }

    pub fn tick_to_bbt(&self, tick: i64) -> Result<BarBeatTick> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTickPosition { value: tick });
        }
        let event = &self.compiled[self.find_event_index_by_tick(tick)];
        let delta = tick - event.tick;
        let ticks_per_bar = i64::from(event.signature.ticks_per_bar(self.ppq));
        let ticks_per_beat = i64::from(event.signature.ticks_per_beat_unit(self.ppq));
        let bars_offset = (delta / ticks_per_bar) as u64;
        let rem_bar = delta % ticks_per_bar;
        let beat_offset = (rem_bar / ticks_per_beat) as u32;
        let tick_in_beat = (rem_bar % ticks_per_beat) as u32;
        Ok(BarBeatTick {
            bar: event.bar + bars_offset,
            beat: 1 + beat_offset,
            tick: tick_in_beat,
            sub_tick_fraction: 0.0,
        })
    }

    pub fn bbt_to_tick(&self, bbt: BarBeatTick) -> Result<i64> {
        if bbt.bar == 0 || bbt.beat == 0 {
            return Err(TempoMapError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        let event = &self.compiled[self.find_event_index_by_bar(bbt.bar)];
        let ticks_per_beat = i64::from(event.signature.ticks_per_beat_unit(self.ppq));
        let bar_start = self.bar_start_tick(bbt.bar)?;
        let beat_offset = i64::from(bbt.beat - 1)
            .checked_mul(ticks_per_beat)
            .ok_or_else(|| TempoMapError::OverflowDetected {
                context: "BBT 拍内刻度乘法溢出".to_string(),
            })?;
        bar_start
            .checked_add(beat_offset)
            .and_then(|v| v.checked_add(i64::from(bbt.tick)))
            .ok_or_else(|| TempoMapError::OverflowDetected {
                context: "BBT 转刻度加法溢出".to_string(),
            })
    }

    pub fn beat_to_bbt(&self, beat: f64) -> Result<BarBeatTick> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(TempoMapError::InvalidBeatPosition { value: beat });
        }
        let tick_f64 = beat * (self.ppq as f64);
        let tick_floor = tick_f64.floor() as i64;
        let frac = tick_f64 - (tick_floor as f64);
        let mut bbt = self.tick_to_bbt(tick_floor)?;
        bbt.sub_tick_fraction = frac;
        Ok(bbt)
    }

    pub fn bbt_to_beat(&self, bbt: BarBeatTick) -> Result<f64> {
        let tick = self.bbt_to_tick(bbt)?;
        Ok(((tick as f64) + bbt.sub_tick_fraction) / (self.ppq as f64))
    }

    pub fn quantize_tick_to_grid(&self, tick: i64, division: GridDivision) -> Result<i64> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTickPosition { value: tick });
        }
        let event = &self.compiled[self.find_event_index_by_tick(tick)];
        let step = i64::from(division.ticks(self.ppq, event.signature));
        let rel = tick - event.tick;
        let snapped_rel = ((rel + step / 2) / step) * step;
        Ok(event.tick + snapped_rel)
    }

    pub fn snap_tick_to_bar(&self, tick: i64) -> Result<i64> {
        self.quantize_tick_to_grid(tick, GridDivision::WholeBar)
    }

    pub fn snap_tick_to_beat(&self, tick: i64) -> Result<i64> {
        self.quantize_tick_to_grid(tick, GridDivision::Beat)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridMarker {
    pub tick: i64,
    pub beat: f64,
    pub seconds: f64,
    pub frame: i64,
    pub bbt: BarBeatTick,
    pub is_bar_start: bool,
    pub signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportRange {
    pub start_tick: i64,
    pub end_tick: i64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub start_frame: i64,
    pub end_frame: i64,
}

impl TransportRange {
    pub fn duration_ticks(&self) -> i64 {
        self.end_tick - self.start_tick
    }

    pub fn duration_beats(&self) -> f64 {
        self.end_beat - self.start_beat
    }

    pub fn duration_seconds(&self) -> f64 {
        self.end_seconds - self.start_seconds
    }

    pub fn duration_frames(&self) -> i64 {
        self.end_frame - self.start_frame
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripErrorStats {
    pub sample_count: usize,
    pub max_abs_error: f64,
    pub rms_error: f64,
    pub mean_abs_error: f64,
    pub worst_input: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentPrecisionReport {
    pub segment_index: usize,
    pub curve_kind: &'static str,
    pub start_beat: f64,
    pub end_beat: Option<f64>,
    pub analytical_vs_quadrature_error: f64,
    pub max_round_trip_beat_error: f64,
    pub max_round_trip_seconds_error: f64,
    pub binary_search_ok: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrecisionAuditReport {
    pub sample_rate_hz: f64,
    pub ppq: u32,
    pub segment_count: usize,
    pub monotonic_ok: bool,
    pub continuity_ok: bool,
    pub binary_search_ok: bool,
    pub beat_seconds_round_trip: RoundTripErrorStats,
    pub tick_frame_round_trip: RoundTripErrorStats,
    pub per_segment: Vec<SegmentPrecisionReport>,
    pub max_continuity_gap_seconds: f64,
}

impl PrecisionAuditReport {
    pub fn passed(&self, tolerance_seconds: f64, tolerance_beats: f64) -> bool {
        self.monotonic_ok
            && self.continuity_ok
            && self.binary_search_ok
            && self.max_continuity_gap_seconds <= tolerance_seconds
            && self.beat_seconds_round_trip.max_abs_error <= tolerance_beats
            && self
                .per_segment
                .iter()
                .all(|s| s.max_round_trip_seconds_error <= tolerance_seconds * 10.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapStats {
    pub node_count: usize,
    pub segment_count: usize,
    pub time_signature_count: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub step_segment_count: usize,
    pub linear_ramp_count: usize,
    pub exponential_ramp_count: usize,
    pub last_node_tick: i64,
    pub last_node_seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapDiff {
    pub added_node_ticks: Vec<i64>,
    pub removed_node_ticks: Vec<i64>,
    pub modified_node_ticks: Vec<i64>,
    pub added_ts_ticks: Vec<i64>,
    pub removed_ts_ticks: Vec<i64>,
    pub modified_ts_ticks: Vec<i64>,
}

impl TempoMapDiff {
    pub fn is_empty(&self) -> bool {
        self.added_node_ticks.is_empty()
            && self.removed_node_ticks.is_empty()
            && self.modified_node_ticks.is_empty()
            && self.added_ts_ticks.is_empty()
            && self.removed_ts_ticks.is_empty()
            && self.modified_ts_ticks.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalSnapshotRow {
    pub tick: i64,
    pub beat: f64,
    pub seconds: f64,
    pub frame: i64,
    pub bpm: f64,
    pub curve: &'static str,
    pub time_signature: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    config: TempoMapConfig,
    nodes_by_tick: BTreeMap<i64, TempoNode>,
    node_ids: BTreeSet<u64>,
    segments: Vec<TempoSegment>,
    time_signatures: TimeSignatureMap,
    next_node_id: u64,
}

impl TempoMap {
    pub fn new(config: TempoMapConfig) -> Result<Self> {
        config.validate()?;
        let mut nodes_by_tick = BTreeMap::new();
        let origin = TempoNode::new(1, 0, config.default_bpm, TempoCurveShape::Step);
        nodes_by_tick.insert(0, origin);
        let mut node_ids = BTreeSet::new();
        node_ids.insert(1);
        let time_signatures = TimeSignatureMap::new(config.ppq, TimeSignature::default())?;
        let mut map = Self {
            config,
            nodes_by_tick,
            node_ids,
            segments: Vec::new(),
            time_signatures,
            next_node_id: 2,
        };
        map.rebuild()?;
        Ok(map)
    }

    pub fn from_bpm(sample_rate_hz: f64, ppq: u32, bpm: f64) -> Result<Self> {
        let config = TempoMapConfig {
            sample_rate_hz,
            ppq,
            default_bpm: bpm,
            ..TempoMapConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> &TempoMapConfig {
        &self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.config.sample_rate_hz
    }

    pub fn ppq(&self) -> u32 {
        self.config.ppq
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<()> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(TempoMapError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        self.config.sample_rate_hz = sample_rate_hz;
        self.rebuild()
    }

    pub fn node_count(&self) -> usize {
        self.nodes_by_tick.len()
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn nodes(&self) -> impl Iterator<Item = &TempoNode> {
        self.nodes_by_tick.values()
    }

    pub fn node_at_tick(&self, tick: i64) -> Option<&TempoNode> {
        self.nodes_by_tick.get(&tick)
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn segment(&self, index: usize) -> Result<&TempoSegment> {
        self.segments
            .get(index)
            .ok_or(TempoMapError::InvalidSegmentIndex {
                index,
                count: self.segments.len(),
            })
    }

    pub fn time_signatures(&self) -> &TimeSignatureMap {
        &self.time_signatures
    }

    pub fn allocate_node_id(&mut self) -> u64 {
        while self.node_ids.contains(&self.next_node_id) {
            self.next_node_id += 1;
        }
        let id = self.next_node_id;
        self.next_node_id += 1;
        id
    }

    pub fn insert_node(&mut self, node: TempoNode) -> Result<()> {
        self.config.validate_tick(node.tick)?;
        self.config.validate_bpm(node.bpm)?;
        node.curve.validate()?;
        if self.nodes_by_tick.contains_key(&node.tick) {
            return Err(TempoMapError::DuplicateNodeTick { tick: node.tick });
        }
        if self.node_ids.contains(&node.id) {
            return Err(TempoMapError::DuplicateNodeId { id: node.id });
        }
        self.node_ids.insert(node.id);
        self.next_node_id = self.next_node_id.max(node.id.saturating_add(1));
        self.nodes_by_tick.insert(node.tick, node);
        self.rebuild()
    }

    pub fn add_node(&mut self, tick: i64, bpm: f64, curve: TempoCurveShape) -> Result<u64> {
        let id = self.allocate_node_id();
        let node = TempoNode::new(id, tick, bpm, curve);
        self.insert_node(node)?;
        Ok(id)
    }

    pub fn upsert_node(&mut self, tick: i64, bpm: f64, curve: TempoCurveShape) -> Result<u64> {
        self.config.validate_tick(tick)?;
        self.config.validate_bpm(bpm)?;
        curve.validate()?;
        if let Some(existing) = self.nodes_by_tick.get_mut(&tick) {
            existing.bpm = bpm;
            existing.curve = curve;
            let id = existing.id;
            self.rebuild()?;
            Ok(id)
        } else {
            self.add_node(tick, bpm, curve)
        }
    }

    pub fn update_node_bpm(&mut self, tick: i64, bpm: f64) -> Result<()> {
        self.config.validate_bpm(bpm)?;
        let node = self
            .nodes_by_tick
            .get_mut(&tick)
            .ok_or(TempoMapError::NodeNotFound { tick })?;
        node.bpm = bpm;
        self.rebuild()
    }

    pub fn update_node_curve(&mut self, tick: i64, curve: TempoCurveShape) -> Result<()> {
        curve.validate()?;
        let node = self
            .nodes_by_tick
            .get_mut(&tick)
            .ok_or(TempoMapError::NodeNotFound { tick })?;
        node.curve = curve;
        self.rebuild()
    }

    pub fn remove_node(&mut self, tick: i64) -> Result<TempoNode> {
        if tick == 0 {
            return Err(TempoMapError::CannotRemoveOriginNode);
        }
        let removed = self
            .nodes_by_tick
            .remove(&tick)
            .ok_or(TempoMapError::NodeNotFound { tick })?;
        self.node_ids.remove(&removed.id);
        self.rebuild()?;
        Ok(removed)
    }

    pub fn insert_time_signature(&mut self, tick: i64, signature: TimeSignature) -> Result<()> {
        self.time_signatures.insert(tick, signature)
    }

    pub fn remove_time_signature(&mut self, tick: i64) -> Result<TimeSignature> {
        self.time_signatures.remove(tick)
    }

    pub fn clear_to_default(&mut self, bpm: f64) -> Result<()> {
        self.config.validate_bpm(bpm)?;
        self.nodes_by_tick.clear();
        self.node_ids.clear();
        self.nodes_by_tick
            .insert(0, TempoNode::new(1, 0, bpm, TempoCurveShape::Step));
        self.node_ids.insert(1);
        self.next_node_id = 2;
        self.time_signatures = TimeSignatureMap::new(self.config.ppq, TimeSignature::default())?;
        self.rebuild()
    }

    pub fn rebuild(&mut self) -> Result<()> {
        if self.nodes_by_tick.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        if !self.nodes_by_tick.contains_key(&0) {
            return Err(TempoMapError::MissingOriginNode);
        }
        let ordered: Vec<&TempoNode> = self.nodes_by_tick.values().collect();
        self.segments.clear();
        self.segments.reserve(ordered.len());
        let mut cursor_seconds = 0.0;
        let sr = self.config.sample_rate_hz;
        for idx in 0..ordered.len() {
            let cur = ordered[idx];
            self.config.validate_bpm(cur.bpm)?;
            cur.curve.validate()?;
            let start_beat = cur.beat(self.config.ppq);
            let next = ordered.get(idx + 1).copied();
            let (end_tick, end_beat, end_bpm, duration_beats) = match next {
                Some(n) => {
                    let nb = n.beat(self.config.ppq);
                    (Some(n.tick), Some(nb), n.bpm, Some(nb - start_beat))
                }
                None => (None, None, cur.bpm, None),
            };
            let mut seg = TempoSegment {
                index: idx,
                node_id: cur.id,
                start_tick: cur.tick,
                end_tick,
                start_beat,
                end_beat,
                start_seconds: cursor_seconds,
                end_seconds: None,
                start_frame: cursor_seconds * sr,
                end_frame: None,
                start_bpm: cur.bpm,
                end_bpm,
                curve: cur.curve,
                duration_beats,
                duration_seconds: None,
                duration_frames: None,
            };
            if let Some(db) = duration_beats {
                if db <= 0.0 {
                    return Err(TempoMapError::NonMonotonicTimeline {
                        segment_index: idx,
                        detail: format!("拍点长度非正：{db}"),
                    });
                }
                let dt = seg.integrate_from_start_beats(db)?;
                if !dt.is_finite() || dt <= 0.0 {
                    return Err(TempoMapError::NonMonotonicTimeline {
                        segment_index: idx,
                        detail: format!("时间积分长度非正：{dt}"),
                    });
                }
                cursor_seconds += dt;
                seg.duration_seconds = Some(dt);
                seg.end_seconds = Some(cursor_seconds);
                seg.duration_frames = Some(dt * sr);
                seg.end_frame = Some(cursor_seconds * sr);
            }
            self.segments.push(seg);
        }
        Ok(())
    }

    pub fn find_segment_index_by_beat(&self, beat: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_beat <= beat {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn find_segment_index_by_tick(&self, tick: i64) -> usize {
        match self.segments.binary_search_by_key(&tick, |s| s.start_tick) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    pub fn find_segment_index_by_seconds(&self, seconds: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_seconds <= seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn find_segment_index_by_frame(&self, frame: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_frame <= frame {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64> {
        self.config.validate_beat(beat)?;
        if beat < 0.0 {
            return Ok(self.segments[0].start_bpm);
        }
        let seg = &self.segments[self.find_segment_index_by_beat(beat)];
        Ok(seg.bpm_at_beat(beat))
    }

    pub fn bpm_at_tick(&self, tick: i64) -> Result<f64> {
        self.config.validate_tick(tick)?;
        self.bpm_at_beat(self.config.tick_to_beat(tick))
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64> {
        let beat = self.seconds_to_beat(seconds)?;
        self.bpm_at_beat(beat)
    }

    pub fn bpm_at_frame(&self, frame: f64) -> Result<f64> {
        let beat = self.frame_to_beat(frame)?;
        self.bpm_at_beat(beat)
    }

    pub fn curve_at_beat(&self, beat: f64) -> Result<TempoCurveShape> {
        self.config.validate_beat(beat)?;
        if beat < 0.0 {
            return Ok(TempoCurveShape::Step);
        }
        Ok(self.segments[self.find_segment_index_by_beat(beat)].curve)
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64> {
        self.config.validate_beat(beat)?;
        if beat == 0.0 {
            return Ok(0.0);
        }
        if beat < 0.0 {
            return Ok(beat * SECONDS_PER_MINUTE / self.segments[0].start_bpm);
        }
        let seg = &self.segments[self.find_segment_index_by_beat(beat)];
        let delta_beats = beat - seg.start_beat;
        let delta_seconds = seg.integrate_from_start_beats(delta_beats)?;
        Ok(seg.start_seconds + delta_seconds)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64> {
        self.config.validate_seconds(seconds)?;
        if seconds == 0.0 {
            return Ok(0.0);
        }
        if seconds < 0.0 {
            return Ok(seconds * self.segments[0].start_bpm / SECONDS_PER_MINUTE);
        }
        let seg = &self.segments[self.find_segment_index_by_seconds(seconds)];
        let delta_seconds = seconds - seg.start_seconds;
        let delta_beats = seg.invert_seconds_to_delta_beats(
            delta_seconds,
            self.config.epsilon_seconds,
            self.config.epsilon_beats,
            self.config.max_newton_iterations,
            self.config.max_bisection_iterations,
        )?;
        Ok(seg.start_beat + delta_beats)
    }

    pub fn tick_to_seconds(&self, tick: i64) -> Result<f64> {
        self.config.validate_tick(tick)?;
        self.beat_to_seconds(self.config.tick_to_beat(tick))
    }

    pub fn seconds_to_tick_f64(&self, seconds: f64) -> Result<f64> {
        Ok(self.config.beat_to_tick_f64(self.seconds_to_beat(seconds)?))
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<i64> {
        let beat = self.seconds_to_beat(seconds)?;
        self.config.beat_to_tick_rounded(beat)
    }

    pub fn seconds_to_frame_f64(&self, seconds: f64) -> Result<f64> {
        self.config.validate_seconds(seconds)?;
        Ok(seconds * self.config.sample_rate_hz)
    }

    pub fn seconds_to_frame(&self, seconds: f64, rounding: FrameRoundingMode) -> Result<i64> {
        rounding.apply(self.seconds_to_frame_f64(seconds)?)
    }

    pub fn frame_to_seconds(&self, frame: f64) -> Result<f64> {
        self.config.validate_frame_f64(frame)?;
        Ok(frame / self.config.sample_rate_hz)
    }

    pub fn beat_to_frame_f64(&self, beat: f64) -> Result<f64> {
        Ok(self.beat_to_seconds(beat)? * self.config.sample_rate_hz)
    }

    pub fn beat_to_frame(&self, beat: f64, rounding: FrameRoundingMode) -> Result<i64> {
        rounding.apply(self.beat_to_frame_f64(beat)?)
    }

    pub fn frame_to_beat(&self, frame: f64) -> Result<f64> {
        let seconds = self.frame_to_seconds(frame)?;
        self.seconds_to_beat(seconds)
    }

    pub fn tick_to_frame_f64(&self, tick: i64) -> Result<f64> {
        Ok(self.tick_to_seconds(tick)? * self.config.sample_rate_hz)
    }

    pub fn tick_to_frame(&self, tick: i64, rounding: FrameRoundingMode) -> Result<i64> {
        rounding.apply(self.tick_to_frame_f64(tick)?)
    }

    pub fn frame_to_tick_f64(&self, frame: f64) -> Result<f64> {
        Ok(self.config.beat_to_tick_f64(self.frame_to_beat(frame)?))
    }

    pub fn frame_to_tick(&self, frame: f64) -> Result<i64> {
        self.config.beat_to_tick_rounded(self.frame_to_beat(frame)?)
    }

    pub fn bbt_to_seconds(&self, bbt: BarBeatTick) -> Result<f64> {
        self.beat_to_seconds(self.time_signatures.bbt_to_beat(bbt)?)
    }

    pub fn seconds_to_bbt(&self, seconds: f64) -> Result<BarBeatTick> {
        self.time_signatures
            .beat_to_bbt(self.seconds_to_beat(seconds)?)
    }

    pub fn bbt_to_frame(&self, bbt: BarBeatTick, rounding: FrameRoundingMode) -> Result<i64> {
        rounding.apply(self.bbt_to_seconds(bbt)? * self.config.sample_rate_hz)
    }

    pub fn frame_to_bbt(&self, frame: f64) -> Result<BarBeatTick> {
        self.time_signatures.beat_to_bbt(self.frame_to_beat(frame)?)
    }

    pub fn duration_between_beats_seconds(&self, start_beat: f64, end_beat: f64) -> Result<f64> {
        if !start_beat.is_finite() || !end_beat.is_finite() || start_beat > end_beat {
            return Err(TempoMapError::InvalidBeatRange {
                start: start_beat,
                end: end_beat,
            });
        }
        Ok(self.beat_to_seconds(end_beat)? - self.beat_to_seconds(start_beat)?)
    }

    pub fn duration_between_ticks_seconds(&self, start_tick: i64, end_tick: i64) -> Result<f64> {
        if start_tick > end_tick {
            return Err(TempoMapError::InvalidTickRange {
                start: start_tick,
                end: end_tick,
            });
        }
        Ok(self.tick_to_seconds(end_tick)? - self.tick_to_seconds(start_tick)?)
    }

    pub fn duration_between_ticks_frames(
        &self,
        start_tick: i64,
        end_tick: i64,
        rounding: FrameRoundingMode,
    ) -> Result<i64> {
        if start_tick > end_tick {
            return Err(TempoMapError::InvalidTickRange {
                start: start_tick,
                end: end_tick,
            });
        }
        let s = self.tick_to_frame(start_tick, rounding)?;
        let e = self.tick_to_frame(end_tick, rounding)?;
        Ok(e - s)
    }

    pub fn duration_between_frames_beats(&self, start_frame: i64, end_frame: i64) -> Result<f64> {
        if start_frame > end_frame {
            return Err(TempoMapError::InvalidFrameRange {
                start: start_frame,
                end: end_frame,
            });
        }
        Ok(self.frame_to_beat(end_frame as f64)? - self.frame_to_beat(start_frame as f64)?)
    }

    pub fn duration_between_frames_ticks(&self, start_frame: i64, end_frame: i64) -> Result<i64> {
        if start_frame > end_frame {
            return Err(TempoMapError::InvalidFrameRange {
                start: start_frame,
                end: end_frame,
            });
        }
        Ok(self.frame_to_tick(end_frame as f64)? - self.frame_to_tick(start_frame as f64)?)
    }

    pub fn build_transport_range(
        &self,
        start_tick: i64,
        end_tick: i64,
        rounding: FrameRoundingMode,
    ) -> Result<TransportRange> {
        if start_tick > end_tick {
            return Err(TempoMapError::InvalidTickRange {
                start: start_tick,
                end: end_tick,
            });
        }
        let start_beat = self.config.tick_to_beat(start_tick);
        let end_beat = self.config.tick_to_beat(end_tick);
        let start_seconds = self.beat_to_seconds(start_beat)?;
        let end_seconds = self.beat_to_seconds(end_beat)?;
        let start_frame = rounding.apply(start_seconds * self.config.sample_rate_hz)?;
        let end_frame = rounding.apply(end_seconds * self.config.sample_rate_hz)?;
        Ok(TransportRange {
            start_tick,
            end_tick,
            start_beat,
            end_beat,
            start_seconds,
            end_seconds,
            start_frame,
            end_frame,
        })
    }

    pub fn convert_beats_to_frames_batch(
        &self,
        beats: &[f64],
        rounding: FrameRoundingMode,
    ) -> Result<Vec<i64>> {
        let mut out = Vec::with_capacity(beats.len());
        for &beat in beats {
            out.push(self.beat_to_frame(beat, rounding)?);
        }
        Ok(out)
    }

    pub fn convert_frames_to_beats_batch(&self, frames: &[i64]) -> Result<Vec<f64>> {
        let mut out = Vec::with_capacity(frames.len());
        for &frame in frames {
            out.push(self.frame_to_beat(frame as f64)?);
        }
        Ok(out)
    }

    pub fn convert_ticks_to_seconds_batch(&self, ticks: &[i64]) -> Result<Vec<f64>> {
        let mut out = Vec::with_capacity(ticks.len());
        for &tick in ticks {
            out.push(self.tick_to_seconds(tick)?);
        }
        Ok(out)
    }

    pub fn sample_tempo_curve_over_frames(
        &self,
        start_frame: i64,
        frame_count: usize,
        stride: usize,
    ) -> Result<Vec<f64>> {
        let step = stride.max(1) as i64;
        let mut out = Vec::new();
        for i in 0..frame_count {
            let f = start_frame + (i as i64) * step;
            out.push(self.bpm_at_frame(f as f64)?);
        }
        Ok(out)
    }

    pub fn sample_beat_grid_in_frame_range(
        &self,
        start_frame: i64,
        end_frame: i64,
        division: GridDivision,
        rounding: FrameRoundingMode,
    ) -> Result<Vec<GridMarker>> {
        if start_frame > end_frame {
            return Err(TempoMapError::InvalidFrameRange {
                start: start_frame,
                end: end_frame,
            });
        }
        let start_tick = self.frame_to_tick(start_frame as f64)?.max(0);
        let end_tick = self.frame_to_tick(end_frame as f64)?.max(start_tick);
        let mut cursor = self
            .time_signatures
            .quantize_tick_to_grid(start_tick, division)?;
        if cursor < start_tick {
            let sig = self.time_signatures.signature_at_tick(cursor);
            cursor += i64::from(division.ticks(self.config.ppq, sig));
        }
        let mut markers = Vec::new();
        let max_guard = 100_000usize;
        while cursor <= end_tick && markers.len() < max_guard {
            let sig = self.time_signatures.signature_at_tick(cursor);
            let seconds = self.tick_to_seconds(cursor)?;
            let frame = rounding.apply(seconds * self.config.sample_rate_hz)?;
            if frame >= start_frame && frame <= end_frame {
                let bbt = self.time_signatures.tick_to_bbt(cursor)?;
                markers.push(GridMarker {
                    tick: cursor,
                    beat: self.config.tick_to_beat(cursor),
                    seconds,
                    frame,
                    is_bar_start: bbt.beat == 1 && bbt.tick == 0,
                    bbt,
                    signature: sig,
                });
            }
            let step = i64::from(division.ticks(self.config.ppq, sig));
            cursor += step;
        }
        Ok(markers)
    }

    pub fn scale_tempo_region(
        &mut self,
        start_tick: i64,
        end_tick: i64,
        factor: f64,
    ) -> Result<usize> {
        if start_tick > end_tick {
            return Err(TempoMapError::InvalidTickRange {
                start: start_tick,
                end: end_tick,
            });
        }
        if !factor.is_finite() || factor <= 0.0 {
            return Err(TempoMapError::ScaleFactorInvalid { factor });
        }
        let mut targets = Vec::new();
        for (&tick, node) in &self.nodes_by_tick {
            if tick >= start_tick && tick <= end_tick {
                let new_bpm = node.bpm * factor;
                self.config.validate_bpm(new_bpm)?;
                targets.push((tick, new_bpm));
            }
        }
        let count = targets.len();
        for (tick, new_bpm) in targets {
            if let Some(node) = self.nodes_by_tick.get_mut(&tick) {
                node.bpm = new_bpm;
            }
        }
        self.rebuild()?;
        Ok(count)
    }

    pub fn shift_tempo_nodes_after(&mut self, anchor_tick: i64, delta_ticks: i64) -> Result<usize> {
        if delta_ticks == 0 {
            return Ok(0);
        }
        let mut moved = Vec::new();
        let mut retained = BTreeMap::new();
        for (&tick, node) in &self.nodes_by_tick {
            if tick > anchor_tick {
                let new_tick = tick.checked_add(delta_ticks).ok_or_else(|| {
                    TempoMapError::OverflowDetected {
                        context: "平移速度节点刻度溢出".to_string(),
                    }
                })?;
                if new_tick <= 0 {
                    return Err(TempoMapError::InvalidTickPosition { value: new_tick });
                }
                let mut cloned = node.clone();
                cloned.tick = new_tick;
                moved.push(cloned);
            } else {
                retained.insert(tick, node.clone());
            }
        }
        for node in &moved {
            if retained.contains_key(&node.tick) {
                return Err(TempoMapError::DuplicateNodeTick { tick: node.tick });
            }
            retained.insert(node.tick, node.clone());
        }
        let moved_count = moved.len();
        self.nodes_by_tick = retained;
        self.rebuild()?;
        Ok(moved_count)
    }

    pub fn resample_to_sample_rate(&self, sample_rate_hz: f64) -> Result<Self> {
        let mut cloned = self.clone();
        cloned.set_sample_rate(sample_rate_hz)?;
        Ok(cloned)
    }

    pub fn verify_monotonicity(&self) -> bool {
        let mut prev_tick = i64::MIN;
        let mut prev_beat = f64::NEG_INFINITY;
        let mut prev_sec = f64::NEG_INFINITY;
        for (idx, seg) in self.segments.iter().enumerate() {
            if idx > 0 {
                if seg.start_tick <= prev_tick
                    || seg.start_beat <= prev_beat
                    || seg.start_seconds <= prev_sec
                {
                    return false;
                }
            }
            if let (Some(eb), Some(es)) = (seg.end_beat, seg.end_seconds) {
                if eb <= seg.start_beat || es <= seg.start_seconds {
                    return false;
                }
            }
            prev_tick = seg.start_tick;
            prev_beat = seg.start_beat;
            prev_sec = seg.start_seconds;
        }
        true
    }

    pub fn verify_continuity(&self) -> (bool, f64) {
        let mut max_gap = 0.0_f64;
        for pair in self.segments.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            let Some(end_sec) = left.end_seconds else {
                return (false, f64::INFINITY);
            };
            let gap = (end_sec - right.start_seconds).abs();
            if gap > max_gap {
                max_gap = gap;
            }
        }
        (max_gap <= self.config.epsilon_seconds * 100.0, max_gap)
    }

    pub fn verify_binary_search_boundary_alignment(&self) -> bool {
        for (idx, seg) in self.segments.iter().enumerate() {
            if self.find_segment_index_by_tick(seg.start_tick) != idx {
                return false;
            }
            if self.find_segment_index_by_beat(seg.start_beat) != idx {
                return false;
            }
            if self.find_segment_index_by_seconds(seg.start_seconds) != idx {
                return false;
            }
            if self.find_segment_index_by_frame(seg.start_frame) != idx {
                return false;
            }
        }
        true
    }

    pub fn verify_round_trip_beat_seconds(
        &self,
        samples_per_segment: usize,
    ) -> Result<RoundTripErrorStats> {
        let count_per = samples_per_segment.max(2);
        let mut sample_count = 0usize;
        let mut max_abs_error = 0.0_f64;
        let mut sum_abs = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut worst_input = 0.0_f64;
        for seg in &self.segments {
            let span = seg.duration_beats.unwrap_or(16.0);
            for k in 0..count_per {
                let frac = (k as f64) / (count_per as f64);
                let beat = seg.start_beat + span * frac;
                let sec = self.beat_to_seconds(beat)?;
                let back = self.seconds_to_beat(sec)?;
                let err = (back - beat).abs();
                if err > max_abs_error {
                    max_abs_error = err;
                    worst_input = beat;
                }
                sum_abs += err;
                sum_sq += err * err;
                sample_count += 1;
            }
        }
        let n = sample_count.max(1) as f64;
        Ok(RoundTripErrorStats {
            sample_count,
            max_abs_error,
            rms_error: (sum_sq / n).sqrt(),
            mean_abs_error: sum_abs / n,
            worst_input,
        })
    }

    pub fn verify_round_trip_tick_frame(
        &self,
        samples_per_segment: usize,
    ) -> Result<RoundTripErrorStats> {
        let count_per = samples_per_segment.max(2);
        let mut sample_count = 0usize;
        let mut max_abs_error = 0.0_f64;
        let mut sum_abs = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut worst_input = 0.0_f64;
        for seg in &self.segments {
            let span = seg
                .end_tick
                .map(|et| et - seg.start_tick)
                .unwrap_or(i64::from(self.config.ppq) * 16);
            for k in 0..count_per {
                let tick = seg.start_tick + (span * (k as i64)) / (count_per as i64);
                let frame_f64 = self.tick_to_frame_f64(tick)?;
                let back = self.frame_to_tick_f64(frame_f64)?;
                let err = (back - (tick as f64)).abs();
                if err > max_abs_error {
                    max_abs_error = err;
                    worst_input = tick as f64;
                }
                sum_abs += err;
                sum_sq += err * err;
                sample_count += 1;
            }
        }
        let n = sample_count.max(1) as f64;
        Ok(RoundTripErrorStats {
            sample_count,
            max_abs_error,
            rms_error: (sum_sq / n).sqrt(),
            mean_abs_error: sum_abs / n,
            worst_input,
        })
    }

    pub fn run_full_precision_audit(
        &self,
        samples_per_segment: usize,
    ) -> Result<PrecisionAuditReport> {
        let monotonic_ok = self.verify_monotonicity();
        let (continuity_ok, max_continuity_gap_seconds) = self.verify_continuity();
        let binary_search_ok = self.verify_binary_search_boundary_alignment();
        let beat_seconds_round_trip = self.verify_round_trip_beat_seconds(samples_per_segment)?;
        let tick_frame_round_trip = self.verify_round_trip_tick_frame(samples_per_segment)?;
        let mut per_segment = Vec::with_capacity(self.segments.len());
        let check_steps = samples_per_segment.max(4);
        for seg in &self.segments {
            let span = seg.duration_beats.unwrap_or(8.0);
            let mut max_rt_b = 0.0_f64;
            let mut max_rt_s = 0.0_f64;
            let mut quad_err = 0.0_f64;
            for k in 0..check_steps {
                let db = span * ((k as f64) / (check_steps as f64));
                let ds = seg.integrate_from_start_beats(db)?;
                let back_db = seg.invert_seconds_to_delta_beats(
                    ds,
                    self.config.epsilon_seconds,
                    self.config.epsilon_beats,
                    self.config.max_newton_iterations,
                    self.config.max_bisection_iterations,
                )?;
                let back_ds = seg.integrate_from_start_beats(back_db)?;
                max_rt_b = max_rt_b.max((back_db - db).abs());
                max_rt_s = max_rt_s.max((back_ds - ds).abs());
            }
            if let (Some(total_b), Some(total_s)) = (seg.duration_beats, seg.duration_seconds) {
                let quad_s = integrate_reference_quadrature(seg, total_b, 32);
                quad_err = (quad_s - total_s).abs();
            }
            let bs_ok = self.find_segment_index_by_tick(seg.start_tick) == seg.index
                && self.find_segment_index_by_seconds(seg.start_seconds) == seg.index;
            per_segment.push(SegmentPrecisionReport {
                segment_index: seg.index,
                curve_kind: seg.curve.kind_name(),
                start_beat: seg.start_beat,
                end_beat: seg.end_beat,
                analytical_vs_quadrature_error: quad_err,
                max_round_trip_beat_error: max_rt_b,
                max_round_trip_seconds_error: max_rt_s,
                binary_search_ok: bs_ok,
            });
        }
        Ok(PrecisionAuditReport {
            sample_rate_hz: self.config.sample_rate_hz,
            ppq: self.config.ppq,
            segment_count: self.segments.len(),
            monotonic_ok,
            continuity_ok,
            binary_search_ok,
            beat_seconds_round_trip,
            tick_frame_round_trip,
            per_segment,
            max_continuity_gap_seconds,
        })
    }

    pub fn stats(&self) -> TempoMapStats {
        let mut min_bpm = f64::INFINITY;
        let mut max_bpm = f64::NEG_INFINITY;
        let mut step_count = 0usize;
        let mut linear_count = 0usize;
        let mut exp_count = 0usize;
        for seg in &self.segments {
            min_bpm = min_bpm.min(seg.min_bpm());
            max_bpm = max_bpm.max(seg.max_bpm());
            match seg.curve {
                TempoCurveShape::Step => step_count += 1,
                TempoCurveShape::Linear => linear_count += 1,
                TempoCurveShape::Exponential { .. } => exp_count += 1,
            }
        }
        let last = &self.segments[self.segments.len() - 1];
        TempoMapStats {
            node_count: self.nodes_by_tick.len(),
            segment_count: self.segments.len(),
            time_signature_count: self.time_signatures.len(),
            min_bpm,
            max_bpm,
            step_segment_count: step_count,
            linear_ramp_count: linear_count,
            exponential_ramp_count: exp_count,
            last_node_tick: last.start_tick,
            last_node_seconds: last.start_seconds,
        }
    }

    pub fn diff(&self, other: &Self) -> TempoMapDiff {
        let mut added_node_ticks = Vec::new();
        let mut removed_node_ticks = Vec::new();
        let mut modified_node_ticks = Vec::new();
        for (&tick, node) in &other.nodes_by_tick {
            match self.nodes_by_tick.get(&tick) {
                None => added_node_ticks.push(tick),
                Some(prev) => {
                    if (prev.bpm - node.bpm).abs() > ZERO_DELTA_EPSILON || prev.curve != node.curve
                    {
                        modified_node_ticks.push(tick);
                    }
                }
            }
        }
        for &tick in self.nodes_by_tick.keys() {
            if !other.nodes_by_tick.contains_key(&tick) {
                removed_node_ticks.push(tick);
            }
        }
        let mut added_ts_ticks = Vec::new();
        let mut removed_ts_ticks = Vec::new();
        let mut modified_ts_ticks = Vec::new();
        for (&tick, sig) in &other.time_signatures.events_by_tick {
            match self.time_signatures.events_by_tick.get(&tick) {
                None => added_ts_ticks.push(tick),
                Some(prev) if prev != sig => modified_ts_ticks.push(tick),
                _ => {}
            }
        }
        for &tick in self.time_signatures.events_by_tick.keys() {
            if !other.time_signatures.events_by_tick.contains_key(&tick) {
                removed_ts_ticks.push(tick);
            }
        }
        TempoMapDiff {
            added_node_ticks,
            removed_node_ticks,
            modified_node_ticks,
            added_ts_ticks,
            removed_ts_ticks,
            modified_ts_ticks,
        }
    }

    pub fn export_canonical_snapshot(
        &self,
        rounding: FrameRoundingMode,
    ) -> Result<Vec<CanonicalSnapshotRow>> {
        let mut rows = Vec::with_capacity(self.segments.len());
        for seg in &self.segments {
            let sig = self.time_signatures.signature_at_tick(seg.start_tick);
            rows.push(CanonicalSnapshotRow {
                tick: seg.start_tick,
                beat: seg.start_beat,
                seconds: seg.start_seconds,
                frame: rounding.apply(seg.start_frame)?,
                bpm: seg.start_bpm,
                curve: seg.curve.kind_name(),
                time_signature: sig.to_string(),
            });
        }
        Ok(rows)
    }

    pub fn format_timecode_hms_ms(&self, seconds: f64) -> Result<String> {
        self.config.validate_seconds(seconds)?;
        let sign = if seconds < 0.0 { "-" } else { "" };
        let abs = seconds.abs();
        let total_ms = (abs * 1000.0).round() as u64;
        let ms = total_ms % 1000;
        let total_sec = total_ms / 1000;
        let sec = total_sec % 60;
        let total_min = total_sec / 60;
        let min = total_min % 60;
        let hour = total_min / 60;
        Ok(format!("{sign}{hour:02}:{min:02}:{sec:02}.{ms:03}"))
    }
}

fn integrate_reference_quadrature(
    seg: &TempoSegment,
    delta_beats: f64,
    subdivisions: usize,
) -> f64 {
    if delta_beats <= 0.0 {
        return 0.0;
    }
    let n = subdivisions.max(1);
    let h = delta_beats / (n as f64);
    let mut sum = 0.0;
    for sub in 0..n {
        let a = (sub as f64) * h;
        let b = a + h;
        let mid = 0.5 * (a + b);
        let half = 0.5 * (b - a);
        let mut local = 0.0;
        for i in 0..8 {
            let db = mid + half * GAUSS_LEGENDRE_8_NODES[i];
            let bpm = seg.bpm_at_beat(seg.start_beat + db);
            local += GAUSS_LEGENDRE_8_WEIGHTS[i] * (SECONDS_PER_MINUTE / bpm);
        }
        sum += half * local;
    }
    sum
}
