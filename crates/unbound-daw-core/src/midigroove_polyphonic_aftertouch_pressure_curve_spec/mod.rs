#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_PRESSURE_7BIT: u8 = 127;
const MAX_PRESSURE_14BIT: u16 = 16383;
const MIN_BREAKPOINTS: usize = 2;
const MAX_BREAKPOINTS: usize = 32;
const MIN_GAMMA: f64 = 0.125;
const MAX_GAMMA: f64 = 8.0;
const MIN_SIGMOID_STEEPNESS: f64 = 0.5;
const MAX_SIGMOID_STEEPNESS: f64 = 24.0;
const MIN_QUANTIZE_STEPS: u16 = 2;
const MAX_QUANTIZE_STEPS: u16 = 128;
const MIN_WINDOW_SIZE: usize = 1;
const MAX_WINDOW_SIZE: usize = 64;
const MAX_STREAM_EVENTS: usize = 100_000;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_TICK_RATE_HZ: f64 = 960.0;
const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_TICK_RATE_HZ: f64 = 24.0;
const MAX_TICK_RATE_HZ: f64 = 19_200.0;
const EPSILON: f64 = 1e-9;
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq)]
pub enum PolyAftertouchError {
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidPressure7Bit {
        value: u8,
    },
    InvalidPressure14Bit {
        value: u16,
    },
    NonFiniteParameter {
        field: String,
    },
    ParameterOutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidDeadzoneBounds {
        low: f64,
        high: f64,
    },
    InvalidHysteresis {
        hysteresis: f64,
        max_allowed: f64,
    },
    InvalidBreakpointCount {
        count: usize,
        min: usize,
        max: usize,
    },
    NonMonotonicBreakpoints {
        index: usize,
        prev_x: f64,
        next_x: f64,
    },
    EmptyStream,
    InvalidEventOrder {
        prev_tick: u64,
        current_tick: u64,
    },
    PresetNotFound {
        id: String,
    },
    ZoneOverlap {
        note: u8,
        first_zone: String,
        second_zone: String,
    },
    EmptyZoneId,
    EmptyZoneLabel,
    DuplicateZoneId {
        id: String,
    },
    InvalidZoneRange {
        start: u8,
        end: u8,
    },
    InvalidSampleRate {
        rate_hz: f64,
    },
    InvalidTickRate {
        rate_hz: f64,
    },
    InvalidGammaExponent {
        gamma: f64,
    },
    InvalidBezierControlPoint {
        field: String,
        value: f64,
    },
    InvalidQuantizeSteps {
        steps: u16,
    },
    InvalidWindowSize {
        size: usize,
    },
    InvalidSlewRate {
        field: String,
        rate: f64,
    },
    InvalidCalibrationPair {
        note: u8,
        detail: String,
    },
    StreamCapacityExceeded {
        requested: usize,
        max: usize,
    },
    InvalidThinningThreshold {
        threshold: f64,
    },
    InvalidSnapshotPayload {
        detail: String,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    UnsupportedSchemaVersion {
        version: u32,
    },
    InvalidZoneGain {
        gain: f64,
    },
}

impl fmt::Display for PolyAftertouchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出有效范围 (0..=15): {channel}")
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音符编号超出有效范围 (0..=127): {note}")
            }
            Self::InvalidPressure7Bit { value } => {
                write!(f, "7 位复音触后压力值超出范围 (0..=127): {value}")
            }
            Self::InvalidPressure14Bit { value } => {
                write!(f, "14 位复音触后压力值超出范围 (0..=16383): {value}")
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 `{field}` 包含非有限数值 (NaN 或无穷大)")
            }
            Self::ParameterOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "参数 `{field}` 数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidDeadzoneBounds { low, high } => {
                write!(f, "死区阈值上下界无效: 下界 {low} 必须小于上界 {high}")
            }
            Self::InvalidHysteresis {
                hysteresis,
                max_allowed,
            } => {
                write!(
                    f,
                    "迟滞宽度 {hysteresis} 无效，必须位于 [0.0, {max_allowed}]"
                )
            }
            Self::InvalidBreakpointCount { count, min, max } => {
                write!(
                    f,
                    "分段折线控制点数量 {count} 无效，允许范围 [{min}, {max}]"
                )
            }
            Self::NonMonotonicBreakpoints {
                index,
                prev_x,
                next_x,
            } => {
                write!(
                    f,
                    "分段折线控制点横坐标必须严格递增，索引 {index} 处 {next_x} <= {prev_x}"
                )
            }
            Self::EmptyStream => write!(f, "复音触后事件流为空"),
            Self::InvalidEventOrder {
                prev_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "事件时间戳非单调递增: 当前 {current_tick} < 前一条 {prev_tick}"
                )
            }
            Self::PresetNotFound { id } => write!(f, "未找到指定的压感预设: {id}"),
            Self::ZoneOverlap {
                note,
                first_zone,
                second_zone,
            } => {
                write!(
                    f,
                    "键位音域重叠: 音符 {note} 同时属于区域 `{first_zone}` 与 `{second_zone}`"
                )
            }
            Self::EmptyZoneId => write!(f, "键位区域标识不能为空"),
            Self::EmptyZoneLabel => write!(f, "键位区域名称不能为空"),
            Self::DuplicateZoneId { id } => write!(f, "存在重复的键位区域标识: {id}"),
            Self::InvalidZoneRange { start, end } => {
                write!(f, "键位音域范围无效: 起始音符 {start} 大于结束音符 {end}")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 无效，允许范围 [1000.0, 384000.0]")
            }
            Self::InvalidTickRate { rate_hz } => {
                write!(
                    f,
                    "时钟 Tick 速率 {rate_hz} Hz 无效，允许范围 [24.0, 19200.0]"
                )
            }
            Self::InvalidGammaExponent { gamma } => {
                write!(f, "幂指数 gamma={gamma} 无效，允许范围 [0.125, 8.0]")
            }
            Self::InvalidBezierControlPoint { field, value } => {
                write!(
                    f,
                    "三次贝塞尔控制点 `{field}`={value} 无效，必须在 [0.0, 1.0]"
                )
            }
            Self::InvalidQuantizeSteps { steps } => {
                write!(f, "阶梯量化级数 {steps} 无效，允许范围 [2, 128]")
            }
            Self::InvalidWindowSize { size } => {
                write!(f, "滑动平均窗口大小 {size} 无效，允许范围 [1, 64]")
            }
            Self::InvalidSlewRate { field, rate } => {
                write!(f, "斜率限制参数 `{field}`={rate} 无效，必须为正有限值")
            }
            Self::InvalidCalibrationPair { note, detail } => {
                write!(f, "音符 {note} 硬件校准参数无效: {detail}")
            }
            Self::StreamCapacityExceeded { requested, max } => {
                write!(f, "事件流长度 {requested} 超出安全上限 {max}")
            }
            Self::InvalidThinningThreshold { threshold } => {
                write!(f, "事件抽稀差值阈值 {threshold} 无效，必须在 [0.0, 1.0]")
            }
            Self::InvalidSnapshotPayload { detail } => {
                write!(f, "快照文本格式无效: {detail}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不匹配: 期望 {expected}，实际 {actual}")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的快照架构版本: {version}")
            }
            Self::InvalidZoneGain { gain } => {
                write!(f, "键位区域增益 {gain} 无效，必须在 [0.0, 4.0]")
            }
        }
    }
}

impl Error for PolyAftertouchError {}

pub type SpecResult<T> = Result<T, PolyAftertouchError>;

fn ensure_finite(field: &str, value: f64) -> SpecResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(PolyAftertouchError::NonFiniteParameter {
            field: field.to_string(),
        })
    }
}

fn ensure_range(field: &str, value: f64, min: f64, max: f64) -> SpecResult<f64> {
    ensure_finite(field, value)?;
    if value < min || value > max {
        Err(PolyAftertouchError::ParameterOutOfRange {
            field: field.to_string(),
            value,
            min,
            max,
        })
    } else {
        Ok(value)
    }
}

fn clamp01(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn compute_fnv1a_hex(data: &str) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in data.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PressureResolution {
    Bit7,
    Bit14,
    Normalized,
}

impl PressureResolution {
    pub fn max_integer_value(self) -> u16 {
        match self {
            Self::Bit7 => u16::from(MAX_PRESSURE_7BIT),
            Self::Bit14 => MAX_PRESSURE_14BIT,
            Self::Normalized => MAX_PRESSURE_14BIT,
        }
    }

    pub fn normalize_raw(self, raw: u16) -> SpecResult<f64> {
        match self {
            Self::Bit7 => {
                if raw > u16::from(MAX_PRESSURE_7BIT) {
                    return Err(PolyAftertouchError::InvalidPressure7Bit { value: raw as u8 });
                }
                Ok(f64::from(raw) / f64::from(MAX_PRESSURE_7BIT))
            }
            Self::Bit14 | Self::Normalized => {
                if raw > MAX_PRESSURE_14BIT {
                    return Err(PolyAftertouchError::InvalidPressure14Bit { value: raw });
                }
                Ok(f64::from(raw) / f64::from(MAX_PRESSURE_14BIT))
            }
        }
    }

    pub fn denormalize_7bit(norm: f64) -> u8 {
        let clamped = clamp01(norm);
        (clamped * f64::from(MAX_PRESSURE_7BIT)).round() as u8
    }

    pub fn denormalize_14bit(norm: f64) -> u16 {
        let clamped = clamp01(norm);
        (clamped * f64::from(MAX_PRESSURE_14BIT)).round() as u16
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bit7 => "7bit",
            Self::Bit14 => "14bit",
            Self::Normalized => "norm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveShapeKind {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    InverseSCurve,
    CubicBezier,
    StepQuantized,
    PiecewiseLinear,
    DeadzoneRamp,
    SoftKneeLimit,
    Sigmoid,
    CustomSpline,
}

impl CurveShapeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Exponential => "exponential",
            Self::Logarithmic => "logarithmic",
            Self::SCurve => "s_curve",
            Self::InverseSCurve => "inverse_s_curve",
            Self::CubicBezier => "cubic_bezier",
            Self::StepQuantized => "step_quantized",
            Self::PiecewiseLinear => "piecewise_linear",
            Self::DeadzoneRamp => "deadzone_ramp",
            Self::SoftKneeLimit => "soft_knee_limit",
            Self::Sigmoid => "sigmoid",
            Self::CustomSpline => "custom_spline",
        }
    }

    pub fn parse_key(text: &str) -> SpecResult<Self> {
        match text.trim() {
            "linear" => Ok(Self::Linear),
            "exponential" => Ok(Self::Exponential),
            "logarithmic" => Ok(Self::Logarithmic),
            "s_curve" => Ok(Self::SCurve),
            "inverse_s_curve" => Ok(Self::InverseSCurve),
            "cubic_bezier" => Ok(Self::CubicBezier),
            "step_quantized" => Ok(Self::StepQuantized),
            "piecewise_linear" => Ok(Self::PiecewiseLinear),
            "deadzone_ramp" => Ok(Self::DeadzoneRamp),
            "soft_knee_limit" => Ok(Self::SoftKneeLimit),
            "sigmoid" => Ok(Self::Sigmoid),
            "custom_spline" => Ok(Self::CustomSpline),
            other => Err(PolyAftertouchError::InvalidSnapshotPayload {
                detail: format!("未知曲线类型: {other}"),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvePoint {
    pub x: f64,
    pub y: f64,
}

impl CurvePoint {
    pub fn new(x: f64, y: f64) -> SpecResult<Self> {
        let valid_x = ensure_range("curve_point.x", x, 0.0, 1.0)?;
        let valid_y = ensure_range("curve_point.y", y, 0.0, 1.0)?;
        Ok(Self {
            x: valid_x,
            y: valid_y,
        })
    }

    pub fn validate(&self) -> SpecResult<()> {
        ensure_range("curve_point.x", self.x, 0.0, 1.0)?;
        ensure_range("curve_point.y", self.y, 0.0, 1.0)?;
        Ok(())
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
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        }
    }
}

impl CubicBezierParams {
    pub fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> SpecResult<Self> {
        let params = Self { x1, y1, x2, y2 };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> SpecResult<()> {
        for (name, val) in [
            ("x1", self.x1),
            ("y1", self.y1),
            ("x2", self.x2),
            ("y2", self.y2),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(PolyAftertouchError::InvalidBezierControlPoint {
                    field: name.to_string(),
                    value: val,
                });
            }
        }
        Ok(())
    }

    fn sample_x(&self, t: f64) -> f64 {
        let mt = 1.0 - t;
        3.0 * mt * mt * t * self.x1 + 3.0 * mt * t * t * self.x2 + t * t * t
    }

    fn sample_y(&self, t: f64) -> f64 {
        let mt = 1.0 - t;
        3.0 * mt * mt * t * self.y1 + 3.0 * mt * t * t * self.y2 + t * t * t
    }

    fn sample_dx(&self, t: f64) -> f64 {
        let mt = 1.0 - t;
        3.0 * mt * mt * self.x1 + 6.0 * mt * t * (self.x2 - self.x1) + 3.0 * t * t * (1.0 - self.x2)
    }

    pub fn evaluate(&self, x: f64) -> f64 {
        let target = clamp01(x);
        if target <= EPSILON {
            return 0.0;
        }
        if target >= 1.0 - EPSILON {
            return 1.0;
        }
        let mut t = target;
        for _ in 0..8 {
            let err = self.sample_x(t) - target;
            if err.abs() < 1e-7 {
                return clamp01(self.sample_y(t));
            }
            let dx = self.sample_dx(t);
            if dx.abs() < 1e-7 {
                break;
            }
            t = clamp01(t - err / dx);
        }
        let mut low = 0.0;
        let mut high = 1.0;
        let mut mid = target;
        for _ in 0..24 {
            mid = 0.5 * (low + high);
            let sample = self.sample_x(mid);
            if (sample - target).abs() < 1e-7 {
                break;
            }
            if sample < target {
                low = mid;
            } else {
                high = mid;
            }
        }
        clamp01(self.sample_y(mid))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurveSpec {
    pub shape: CurveShapeKind,
    pub gamma: f64,
    pub sigmoid_steepness: f64,
    pub bezier: CubicBezierParams,
    pub quantize_steps: u16,
    pub soft_knee_threshold: f64,
    pub soft_knee_ratio: f64,
    pub output_floor: f64,
    pub output_ceiling: f64,
    pub invert: bool,
    pub breakpoints: Vec<CurvePoint>,
}

impl Default for CurveSpec {
    fn default() -> Self {
        Self {
            shape: CurveShapeKind::Linear,
            gamma: 1.0,
            sigmoid_steepness: 6.0,
            bezier: CubicBezierParams::default(),
            quantize_steps: 16,
            soft_knee_threshold: 0.7,
            soft_knee_ratio: 0.35,
            output_floor: 0.0,
            output_ceiling: 1.0,
            invert: false,
            breakpoints: vec![CurvePoint { x: 0.0, y: 0.0 }, CurvePoint { x: 1.0, y: 1.0 }],
        }
    }
}

impl CurveSpec {
    pub fn linear() -> Self {
        Self::default()
    }

    pub fn exponential(gamma: f64) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::Exponential;
        spec.gamma = gamma;
        spec.validate()?;
        Ok(spec)
    }

    pub fn logarithmic(gamma: f64) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::Logarithmic;
        spec.gamma = gamma;
        spec.validate()?;
        Ok(spec)
    }

    pub fn s_curve(gamma: f64) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::SCurve;
        spec.gamma = gamma;
        spec.validate()?;
        Ok(spec)
    }

    pub fn cubic_bezier(params: CubicBezierParams) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::CubicBezier;
        spec.bezier = params;
        spec.validate()?;
        Ok(spec)
    }

    pub fn piecewise(points: Vec<CurvePoint>) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::PiecewiseLinear;
        spec.breakpoints = points;
        spec.validate()?;
        Ok(spec)
    }

    pub fn spline(points: Vec<CurvePoint>) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::CustomSpline;
        spec.breakpoints = points;
        spec.validate()?;
        Ok(spec)
    }

    pub fn step_quantized(steps: u16) -> SpecResult<Self> {
        let mut spec = Self::default();
        spec.shape = CurveShapeKind::StepQuantized;
        spec.quantize_steps = steps;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> SpecResult<()> {
        if !self.gamma.is_finite() || self.gamma < MIN_GAMMA || self.gamma > MAX_GAMMA {
            return Err(PolyAftertouchError::InvalidGammaExponent { gamma: self.gamma });
        }
        ensure_range(
            "curve.sigmoid_steepness",
            self.sigmoid_steepness,
            MIN_SIGMOID_STEEPNESS,
            MAX_SIGMOID_STEEPNESS,
        )?;
        self.bezier.validate()?;
        if self.quantize_steps < MIN_QUANTIZE_STEPS || self.quantize_steps > MAX_QUANTIZE_STEPS {
            return Err(PolyAftertouchError::InvalidQuantizeSteps {
                steps: self.quantize_steps,
            });
        }
        ensure_range(
            "curve.soft_knee_threshold",
            self.soft_knee_threshold,
            0.05,
            0.98,
        )?;
        ensure_range("curve.soft_knee_ratio", self.soft_knee_ratio, 0.01, 1.0)?;
        ensure_range("curve.output_floor", self.output_floor, 0.0, 1.0)?;
        ensure_range("curve.output_ceiling", self.output_ceiling, 0.0, 1.0)?;
        if self.output_floor > self.output_ceiling {
            return Err(PolyAftertouchError::InvalidDeadzoneBounds {
                low: self.output_floor,
                high: self.output_ceiling,
            });
        }
        if matches!(
            self.shape,
            CurveShapeKind::PiecewiseLinear | CurveShapeKind::CustomSpline
        ) {
            validate_breakpoints(&self.breakpoints)?;
        }
        Ok(())
    }

    pub fn evaluate(&self, input: f64) -> f64 {
        let x = clamp01(input);
        let raw_y = match self.shape {
            CurveShapeKind::Linear => x,
            CurveShapeKind::Exponential => x.powf(self.gamma),
            CurveShapeKind::Logarithmic => {
                let scale = (1.0 + self.gamma * 4.0).ln();
                if scale <= EPSILON {
                    x
                } else {
                    (1.0 + self.gamma * 4.0 * x).ln() / scale
                }
            }
            CurveShapeKind::SCurve => {
                let h = x * x * (3.0 - 2.0 * x);
                let blend = clamp01((self.gamma - MIN_GAMMA) / (MAX_GAMMA - MIN_GAMMA));
                let s2 = h * h * (3.0 - 2.0 * h);
                h * (1.0 - blend * 0.5) + s2 * (blend * 0.5)
            }
            CurveShapeKind::InverseSCurve => {
                let centered = x - 0.5;
                let signed = if centered >= 0.0 { 1.0 } else { -1.0 };
                let magnitude = (centered.abs() * 2.0).powf(1.0 / self.gamma.max(0.5));
                0.5 + 0.5 * signed * magnitude
            }
            CurveShapeKind::CubicBezier => self.bezier.evaluate(x),
            CurveShapeKind::StepQuantized => {
                let denom = f64::from(self.quantize_steps.saturating_sub(1).max(1));
                (x * denom).round() / denom
            }
            CurveShapeKind::PiecewiseLinear => evaluate_piecewise_linear(&self.breakpoints, x),
            CurveShapeKind::DeadzoneRamp => {
                let t = clamp01((x - 0.15) / 0.85);
                t.powf(self.gamma)
            }
            CurveShapeKind::SoftKneeLimit => {
                if x <= self.soft_knee_threshold {
                    x
                } else {
                    let excess = x - self.soft_knee_threshold;
                    let max_excess = (1.0 - self.soft_knee_threshold).max(EPSILON);
                    let compressed = excess * self.soft_knee_ratio
                        / (1.0 + excess * (1.0 - self.soft_knee_ratio) / max_excess);
                    self.soft_knee_threshold + compressed
                }
            }
            CurveShapeKind::Sigmoid => {
                let k = self.sigmoid_steepness;
                let s = |v: f64| 1.0 / (1.0 + (-k * (v - 0.5)).exp());
                let lo = s(0.0);
                let hi = s(1.0);
                let span = (hi - lo).max(EPSILON);
                (s(x) - lo) / span
            }
            CurveShapeKind::CustomSpline => evaluate_catmull_rom(&self.breakpoints, x),
        };
        let shaped = if self.invert {
            1.0 - clamp01(raw_y)
        } else {
            clamp01(raw_y)
        };
        self.output_floor + shaped * (self.output_ceiling - self.output_floor)
    }
}

fn validate_breakpoints(points: &[CurvePoint]) -> SpecResult<()> {
    if points.len() < MIN_BREAKPOINTS || points.len() > MAX_BREAKPOINTS {
        return Err(PolyAftertouchError::InvalidBreakpointCount {
            count: points.len(),
            min: MIN_BREAKPOINTS,
            max: MAX_BREAKPOINTS,
        });
    }
    for (idx, pt) in points.iter().enumerate() {
        pt.validate()?;
        if idx > 0 {
            let prev = points[idx - 1];
            if pt.x <= prev.x + EPSILON {
                return Err(PolyAftertouchError::NonMonotonicBreakpoints {
                    index: idx,
                    prev_x: prev.x,
                    next_x: pt.x,
                });
            }
        }
    }
    Ok(())
}

fn evaluate_piecewise_linear(points: &[CurvePoint], x: f64) -> f64 {
    if points.is_empty() {
        return x;
    }
    if x <= points[0].x {
        return points[0].y;
    }
    let last_idx = points.len() - 1;
    if x >= points[last_idx].x {
        return points[last_idx].y;
    }
    for idx in 0..last_idx {
        let a = points[idx];
        let b = points[idx + 1];
        if x >= a.x && x <= b.x {
            let span = (b.x - a.x).max(EPSILON);
            let t = (x - a.x) / span;
            return a.y + t * (b.y - a.y);
        }
    }
    points[last_idx].y
}

fn evaluate_catmull_rom(points: &[CurvePoint], x: f64) -> f64 {
    if points.len() < 2 {
        return x;
    }
    if x <= points[0].x {
        return points[0].y;
    }
    let last = points.len() - 1;
    if x >= points[last].x {
        return points[last].y;
    }
    let mut seg = 0;
    for idx in 0..last {
        if x >= points[idx].x && x <= points[idx + 1].x {
            seg = idx;
            break;
        }
    }
    let p0 = if seg == 0 { points[0] } else { points[seg - 1] };
    let p1 = points[seg];
    let p2 = points[seg + 1];
    let p3 = if seg + 2 <= last {
        points[seg + 2]
    } else {
        points[last]
    };
    let span = (p2.x - p1.x).max(EPSILON);
    let t = clamp01((x - p1.x) / span);
    let t2 = t * t;
    let t3 = t2 * t;
    let y = 0.5
        * ((2.0 * p1.y)
            + (-p0.y + p2.y) * t
            + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
            + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
    clamp01(y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeadzoneMode {
    HardCut,
    LinearRescale,
    SmoothStep,
    HysteresisGate,
}

impl DeadzoneMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HardCut => "hard_cut",
            Self::LinearRescale => "linear_rescale",
            Self::SmoothStep => "smooth_step",
            Self::HysteresisGate => "hysteresis_gate",
        }
    }

    pub fn parse_key(text: &str) -> SpecResult<Self> {
        match text.trim() {
            "hard_cut" => Ok(Self::HardCut),
            "linear_rescale" => Ok(Self::LinearRescale),
            "smooth_step" => Ok(Self::SmoothStep),
            "hysteresis_gate" => Ok(Self::HysteresisGate),
            other => Err(PolyAftertouchError::InvalidSnapshotPayload {
                detail: format!("未知死区模式: {other}"),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeadzoneConfig {
    pub lower_threshold: f64,
    pub upper_threshold: f64,
    pub hysteresis: f64,
    pub release_floor: f64,
    pub mode: DeadzoneMode,
    pub hold_ticks: u64,
}

impl Default for DeadzoneConfig {
    fn default() -> Self {
        Self {
            lower_threshold: 0.04,
            upper_threshold: 0.96,
            hysteresis: 0.015,
            release_floor: 0.0,
            mode: DeadzoneMode::LinearRescale,
            hold_ticks: 0,
        }
    }
}

impl DeadzoneConfig {
    pub fn validate(&self) -> SpecResult<()> {
        ensure_range("deadzone.lower_threshold", self.lower_threshold, 0.0, 0.95)?;
        ensure_range("deadzone.upper_threshold", self.upper_threshold, 0.05, 1.0)?;
        if self.lower_threshold >= self.upper_threshold {
            return Err(PolyAftertouchError::InvalidDeadzoneBounds {
                low: self.lower_threshold,
                high: self.upper_threshold,
            });
        }
        let max_hyst = (self.upper_threshold - self.lower_threshold) * 0.5;
        if !self.hysteresis.is_finite() || self.hysteresis < 0.0 || self.hysteresis > max_hyst {
            return Err(PolyAftertouchError::InvalidHysteresis {
                hysteresis: self.hysteresis,
                max_allowed: max_hyst,
            });
        }
        ensure_range("deadzone.release_floor", self.release_floor, 0.0, 0.5)?;
        Ok(())
    }

    pub fn apply_stateless(&self, raw_norm: f64) -> f64 {
        let x = clamp01(raw_norm);
        if x <= self.lower_threshold {
            return self.release_floor;
        }
        if x >= self.upper_threshold {
            return 1.0;
        }
        match self.mode {
            DeadzoneMode::HardCut => x,
            DeadzoneMode::LinearRescale | DeadzoneMode::HysteresisGate => {
                let span = (self.upper_threshold - self.lower_threshold).max(EPSILON);
                clamp01((x - self.lower_threshold) / span)
            }
            DeadzoneMode::SmoothStep => {
                let span = (self.upper_threshold - self.lower_threshold).max(EPSILON);
                let t = clamp01((x - self.lower_threshold) / span);
                t * t * (3.0 - 2.0 * t)
            }
        }
    }

    pub fn apply_with_gate(
        &self,
        raw_norm: f64,
        gate_open: &mut bool,
        hold_remaining: &mut u64,
    ) -> f64 {
        let x = clamp01(raw_norm);
        match self.mode {
            DeadzoneMode::HysteresisGate => {
                let open_thresh = self.lower_threshold + self.hysteresis * 0.5;
                let close_thresh = (self.lower_threshold - self.hysteresis * 0.5).max(0.0);
                if *gate_open {
                    if x <= close_thresh {
                        if *hold_remaining > 0 {
                            *hold_remaining = hold_remaining.saturating_sub(1);
                            return self.release_floor;
                        }
                        *gate_open = false;
                        return self.release_floor;
                    }
                    *hold_remaining = self.hold_ticks;
                } else {
                    if x >= open_thresh {
                        *gate_open = true;
                        *hold_remaining = self.hold_ticks;
                    } else {
                        return self.release_floor;
                    }
                }
                if x >= self.upper_threshold {
                    return 1.0;
                }
                let span = (self.upper_threshold - close_thresh).max(EPSILON);
                clamp01((x - close_thresh) / span)
            }
            _ => {
                let out = self.apply_stateless(x);
                *gate_open = out > self.release_floor + EPSILON;
                *hold_remaining = if *gate_open { self.hold_ticks } else { 0 };
                out
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmoothingFilterKind {
    None,
    OnePole,
    AsymmetricAttackRelease,
    MedianOfThree,
    MovingAverage,
    SlewLimited,
}

impl SmoothingFilterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::OnePole => "one_pole",
            Self::AsymmetricAttackRelease => "asymmetric_ar",
            Self::MedianOfThree => "median_of_three",
            Self::MovingAverage => "moving_average",
            Self::SlewLimited => "slew_limited",
        }
    }

    pub fn parse_key(text: &str) -> SpecResult<Self> {
        match text.trim() {
            "none" => Ok(Self::None),
            "one_pole" => Ok(Self::OnePole),
            "asymmetric_ar" => Ok(Self::AsymmetricAttackRelease),
            "median_of_three" => Ok(Self::MedianOfThree),
            "moving_average" => Ok(Self::MovingAverage),
            "slew_limited" => Ok(Self::SlewLimited),
            other => Err(PolyAftertouchError::InvalidSnapshotPayload {
                detail: format!("未知滤波类型: {other}"),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SmoothingConfig {
    pub kind: SmoothingFilterKind,
    pub attack_coeff: f64,
    pub release_coeff: f64,
    pub slew_up_per_tick: f64,
    pub slew_down_per_tick: f64,
    pub window_size: usize,
}

impl Default for SmoothingConfig {
    fn default() -> Self {
        Self {
            kind: SmoothingFilterKind::None,
            attack_coeff: 0.35,
            release_coeff: 0.15,
            slew_up_per_tick: 0.05,
            slew_down_per_tick: 0.03,
            window_size: 4,
        }
    }
}

impl SmoothingConfig {
    pub fn validate(&self) -> SpecResult<()> {
        ensure_range("smoothing.attack_coeff", self.attack_coeff, 0.0, 1.0)?;
        ensure_range("smoothing.release_coeff", self.release_coeff, 0.0, 1.0)?;
        if !self.slew_up_per_tick.is_finite() || self.slew_up_per_tick <= 0.0 {
            return Err(PolyAftertouchError::InvalidSlewRate {
                field: "slew_up_per_tick".to_string(),
                rate: self.slew_up_per_tick,
            });
        }
        if !self.slew_down_per_tick.is_finite() || self.slew_down_per_tick <= 0.0 {
            return Err(PolyAftertouchError::InvalidSlewRate {
                field: "slew_down_per_tick".to_string(),
                rate: self.slew_down_per_tick,
            });
        }
        if self.window_size < MIN_WINDOW_SIZE || self.window_size > MAX_WINDOW_SIZE {
            return Err(PolyAftertouchError::InvalidWindowSize {
                size: self.window_size,
            });
        }
        Ok(())
    }

    pub fn coeff_from_time_ms(time_ms: f64, tick_rate_hz: f64) -> SpecResult<f64> {
        ensure_range("smoothing.time_ms", time_ms, 0.0, 5000.0)?;
        if !tick_rate_hz.is_finite()
            || tick_rate_hz < MIN_TICK_RATE_HZ
            || tick_rate_hz > MAX_TICK_RATE_HZ
        {
            return Err(PolyAftertouchError::InvalidTickRate {
                rate_hz: tick_rate_hz,
            });
        }
        if time_ms <= EPSILON {
            return Ok(1.0);
        }
        let ticks = (time_ms / 1000.0) * tick_rate_hz;
        Ok(clamp01(1.0 - (-1.0 / ticks.max(EPSILON)).exp()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThinningPolicy {
    pub enabled: bool,
    pub min_delta_norm: f64,
    pub min_interval_ticks: u64,
    pub always_keep_zero: bool,
    pub always_keep_peak: bool,
}

impl Default for ThinningPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            min_delta_norm: 0.008,
            min_interval_ticks: 0,
            always_keep_zero: true,
            always_keep_peak: true,
        }
    }
}

impl ThinningPolicy {
    pub fn validate(&self) -> SpecResult<()> {
        if !self.min_delta_norm.is_finite()
            || self.min_delta_norm < 0.0
            || self.min_delta_norm > 1.0
        {
            return Err(PolyAftertouchError::InvalidThinningThreshold {
                threshold: self.min_delta_norm,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyZoneRange {
    pub start_note: u8,
    pub end_note: u8,
}

impl KeyZoneRange {
    pub fn new(start_note: u8, end_note: u8) -> SpecResult<Self> {
        let range = Self {
            start_note,
            end_note,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn full_keyboard() -> Self {
        Self {
            start_note: 0,
            end_note: MAX_MIDI_NOTE,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.start_note > MAX_MIDI_NOTE {
            return Err(PolyAftertouchError::InvalidNote {
                note: self.start_note,
            });
        }
        if self.end_note > MAX_MIDI_NOTE {
            return Err(PolyAftertouchError::InvalidNote {
                note: self.end_note,
            });
        }
        if self.start_note > self.end_note {
            return Err(PolyAftertouchError::InvalidZoneRange {
                start: self.start_note,
                end: self.end_note,
            });
        }
        Ok(())
    }

    pub fn contains(&self, note: u8) -> bool {
        note >= self.start_note && note <= self.end_note
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_note <= other.end_note && other.start_note <= self.end_note
    }

    pub fn note_count(&self) -> usize {
        usize::from(self.end_note.saturating_sub(self.start_note)) + 1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZoneProfile {
    pub id: String,
    pub label: String,
    pub range: KeyZoneRange,
    pub curve: CurveSpec,
    pub deadzone: DeadzoneConfig,
    pub smoothing: SmoothingConfig,
    pub thinning: ThinningPolicy,
    pub gain: f64,
    pub offset: f64,
    pub enabled: bool,
    pub priority: i32,
}

impl ZoneProfile {
    pub fn new(id: &str, label: &str, range: KeyZoneRange) -> SpecResult<Self> {
        if id.trim().is_empty() {
            return Err(PolyAftertouchError::EmptyZoneId);
        }
        if label.trim().is_empty() {
            return Err(PolyAftertouchError::EmptyZoneLabel);
        }
        range.validate()?;
        Ok(Self {
            id: id.trim().to_string(),
            label: label.trim().to_string(),
            range,
            curve: CurveSpec::default(),
            deadzone: DeadzoneConfig::default(),
            smoothing: SmoothingConfig::default(),
            thinning: ThinningPolicy::default(),
            gain: 1.0,
            offset: 0.0,
            enabled: true,
            priority: 0,
        })
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.id.trim().is_empty() {
            return Err(PolyAftertouchError::EmptyZoneId);
        }
        if self.label.trim().is_empty() {
            return Err(PolyAftertouchError::EmptyZoneLabel);
        }
        self.range.validate()?;
        self.curve.validate()?;
        self.deadzone.validate()?;
        self.smoothing.validate()?;
        self.thinning.validate()?;
        if !self.gain.is_finite() || self.gain < 0.0 || self.gain > 4.0 {
            return Err(PolyAftertouchError::InvalidZoneGain { gain: self.gain });
        }
        ensure_range("zone.offset", self.offset, -1.0, 1.0)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteCalibration {
    pub note: u8,
    pub baseline_offset: f64,
    pub peak_scale: f64,
    pub min_trigger: f64,
    pub max_saturation: f64,
}

impl NoteCalibration {
    pub fn neutral(note: u8) -> SpecResult<Self> {
        if note > MAX_MIDI_NOTE {
            return Err(PolyAftertouchError::InvalidNote { note });
        }
        Ok(Self {
            note,
            baseline_offset: 0.0,
            peak_scale: 1.0,
            min_trigger: 0.0,
            max_saturation: 1.0,
        })
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.note > MAX_MIDI_NOTE {
            return Err(PolyAftertouchError::InvalidNote { note: self.note });
        }
        ensure_range(
            "calibration.baseline_offset",
            self.baseline_offset,
            -0.5,
            0.5,
        )?;
        ensure_range("calibration.peak_scale", self.peak_scale, 0.25, 4.0)?;
        ensure_range("calibration.min_trigger", self.min_trigger, 0.0, 0.9)?;
        ensure_range("calibration.max_saturation", self.max_saturation, 0.1, 1.0)?;
        if self.min_trigger >= self.max_saturation {
            return Err(PolyAftertouchError::InvalidCalibrationPair {
                note: self.note,
                detail: "最小触发点必须小于最大饱和点".to_string(),
            });
        }
        Ok(())
    }

    pub fn apply(&self, norm_input: f64) -> f64 {
        let shifted = clamp01((norm_input - self.baseline_offset) * self.peak_scale);
        if shifted <= self.min_trigger {
            return 0.0;
        }
        if shifted >= self.max_saturation {
            return 1.0;
        }
        let span = (self.max_saturation - self.min_trigger).max(EPSILON);
        clamp01((shifted - self.min_trigger) / span)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalibrationTable {
    entries: BTreeMap<u8, NoteCalibration>,
}

impl CalibrationTable {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn set(&mut self, calibration: NoteCalibration) -> SpecResult<()> {
        calibration.validate()?;
        self.entries.insert(calibration.note, calibration);
        Ok(())
    }

    pub fn get(&self, note: u8) -> Option<&NoteCalibration> {
        self.entries.get(&note)
    }

    pub fn remove(&mut self, note: u8) -> Option<NoteCalibration> {
        self.entries.remove(&note)
    }

    pub fn apply(&self, note: u8, norm_input: f64) -> f64 {
        match self.entries.get(&note) {
            Some(cal) => cal.apply(norm_input),
            None => clamp01(norm_input),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn notes(&self) -> Vec<u8> {
        self.entries.keys().copied().collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetCategory {
    General,
    Strings,
    Brass,
    Woodwind,
    Pad,
    Lead,
    Percussion,
    MpeExpressive,
    HardwareCompensation,
}

impl PresetCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::General => "通用",
            Self::Strings => "弦乐",
            Self::Brass => "铜管",
            Self::Woodwind => "木管",
            Self::Pad => "铺底音色",
            Self::Lead => "独奏主音",
            Self::Percussion => "打击乐",
            Self::MpeExpressive => "MPE 表现力",
            Self::HardwareCompensation => "硬件补偿",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurvePreset {
    pub id: String,
    pub name: String,
    pub category: PresetCategory,
    pub curve: CurveSpec,
    pub deadzone: DeadzoneConfig,
    pub smoothing: SmoothingConfig,
    pub thinning: ThinningPolicy,
}

impl CurvePreset {
    pub fn validate(&self) -> SpecResult<()> {
        if self.id.trim().is_empty() {
            return Err(PolyAftertouchError::EmptyZoneId);
        }
        self.curve.validate()?;
        self.deadzone.validate()?;
        self.smoothing.validate()?;
        self.thinning.validate()?;
        Ok(())
    }

    pub fn builtin_presets() -> Vec<Self> {
        let mut list = Vec::new();
        list.push(Self {
            id: "linear_neutral".to_string(),
            name: "线性中性".to_string(),
            category: PresetCategory::General,
            curve: CurveSpec::linear(),
            deadzone: DeadzoneConfig::default(),
            smoothing: SmoothingConfig::default(),
            thinning: ThinningPolicy::default(),
        });
        list.push(Self {
            id: "strings_vibrato".to_string(),
            name: "弦乐揉弦".to_string(),
            category: PresetCategory::Strings,
            curve: CurveSpec {
                shape: CurveShapeKind::SCurve,
                gamma: 2.2,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.08,
                upper_threshold: 0.94,
                hysteresis: 0.02,
                release_floor: 0.0,
                mode: DeadzoneMode::SmoothStep,
                hold_ticks: 4,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::AsymmetricAttackRelease,
                attack_coeff: 0.45,
                release_coeff: 0.12,
                slew_up_per_tick: 0.06,
                slew_down_per_tick: 0.025,
                window_size: 4,
            },
            thinning: ThinningPolicy {
                enabled: true,
                min_delta_norm: 0.008,
                min_interval_ticks: 2,
                always_keep_zero: true,
                always_keep_peak: true,
            },
        });
        list.push(Self {
            id: "brass_swell".to_string(),
            name: "铜管渐强".to_string(),
            category: PresetCategory::Brass,
            curve: CurveSpec {
                shape: CurveShapeKind::Exponential,
                gamma: 1.85,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.1,
                upper_threshold: 0.95,
                hysteresis: 0.02,
                release_floor: 0.0,
                mode: DeadzoneMode::HysteresisGate,
                hold_ticks: 6,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::OnePole,
                attack_coeff: 0.3,
                release_coeff: 0.18,
                slew_up_per_tick: 0.04,
                slew_down_per_tick: 0.03,
                window_size: 4,
            },
            thinning: ThinningPolicy::default(),
        });
        list.push(Self {
            id: "woodwind_breath".to_string(),
            name: "木管气息".to_string(),
            category: PresetCategory::Woodwind,
            curve: CurveSpec {
                shape: CurveShapeKind::Logarithmic,
                gamma: 1.6,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.03,
                upper_threshold: 0.97,
                hysteresis: 0.01,
                release_floor: 0.0,
                mode: DeadzoneMode::LinearRescale,
                hold_ticks: 2,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::AsymmetricAttackRelease,
                attack_coeff: 0.5,
                release_coeff: 0.22,
                slew_up_per_tick: 0.08,
                slew_down_per_tick: 0.04,
                window_size: 3,
            },
            thinning: ThinningPolicy::default(),
        });
        list.push(Self {
            id: "pad_velvet".to_string(),
            name: "丝绒铺底".to_string(),
            category: PresetCategory::Pad,
            curve: CurveSpec {
                shape: CurveShapeKind::Sigmoid,
                sigmoid_steepness: 7.5,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.06,
                upper_threshold: 0.92,
                hysteresis: 0.02,
                release_floor: 0.0,
                mode: DeadzoneMode::SmoothStep,
                hold_ticks: 8,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::MovingAverage,
                attack_coeff: 0.2,
                release_coeff: 0.1,
                slew_up_per_tick: 0.02,
                slew_down_per_tick: 0.015,
                window_size: 6,
            },
            thinning: ThinningPolicy {
                enabled: true,
                min_delta_norm: 0.01,
                min_interval_ticks: 4,
                always_keep_zero: true,
                always_keep_peak: true,
            },
        });
        list.push(Self {
            id: "lead_aggressive".to_string(),
            name: "激进独奏".to_string(),
            category: PresetCategory::Lead,
            curve: CurveSpec {
                shape: CurveShapeKind::CubicBezier,
                bezier: CubicBezierParams {
                    x1: 0.15,
                    y1: 0.65,
                    x2: 0.35,
                    y2: 1.0,
                },
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.05,
                upper_threshold: 0.88,
                hysteresis: 0.015,
                release_floor: 0.0,
                mode: DeadzoneMode::LinearRescale,
                hold_ticks: 0,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::SlewLimited,
                attack_coeff: 0.6,
                release_coeff: 0.35,
                slew_up_per_tick: 0.12,
                slew_down_per_tick: 0.06,
                window_size: 3,
            },
            thinning: ThinningPolicy::default(),
        });
        list.push(Self {
            id: "percussion_gate".to_string(),
            name: "打击乐门限".to_string(),
            category: PresetCategory::Percussion,
            curve: CurveSpec {
                shape: CurveShapeKind::StepQuantized,
                quantize_steps: 8,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.15,
                upper_threshold: 0.9,
                hysteresis: 0.04,
                release_floor: 0.0,
                mode: DeadzoneMode::HysteresisGate,
                hold_ticks: 3,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::MedianOfThree,
                attack_coeff: 0.7,
                release_coeff: 0.4,
                slew_up_per_tick: 0.2,
                slew_down_per_tick: 0.15,
                window_size: 3,
            },
            thinning: ThinningPolicy::default(),
        });
        list.push(Self {
            id: "mpe_expressive".to_string(),
            name: "MPE 细腻压感".to_string(),
            category: PresetCategory::MpeExpressive,
            curve: CurveSpec {
                shape: CurveShapeKind::CubicBezier,
                bezier: CubicBezierParams {
                    x1: 0.35,
                    y1: 0.1,
                    x2: 0.65,
                    y2: 0.95,
                },
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.02,
                upper_threshold: 0.98,
                hysteresis: 0.008,
                release_floor: 0.0,
                mode: DeadzoneMode::SmoothStep,
                hold_ticks: 0,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::OnePole,
                attack_coeff: 0.55,
                release_coeff: 0.35,
                slew_up_per_tick: 0.1,
                slew_down_per_tick: 0.08,
                window_size: 2,
            },
            thinning: ThinningPolicy {
                enabled: true,
                min_delta_norm: 0.004,
                min_interval_ticks: 1,
                always_keep_zero: true,
                always_keep_peak: true,
            },
        });
        list.push(Self {
            id: "heavy_keybed_comp".to_string(),
            name: "重锤键盘补偿".to_string(),
            category: PresetCategory::HardwareCompensation,
            curve: CurveSpec {
                shape: CurveShapeKind::Logarithmic,
                gamma: 2.5,
                soft_knee_threshold: 0.78,
                soft_knee_ratio: 0.4,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.12,
                upper_threshold: 0.85,
                hysteresis: 0.025,
                release_floor: 0.0,
                mode: DeadzoneMode::LinearRescale,
                hold_ticks: 2,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::MedianOfThree,
                attack_coeff: 0.5,
                release_coeff: 0.25,
                slew_up_per_tick: 0.08,
                slew_down_per_tick: 0.05,
                window_size: 3,
            },
            thinning: ThinningPolicy::default(),
        });
        list.push(Self {
            id: "soft_touch_limit".to_string(),
            name: "轻触防误触发".to_string(),
            category: PresetCategory::HardwareCompensation,
            curve: CurveSpec {
                shape: CurveShapeKind::SoftKneeLimit,
                soft_knee_threshold: 0.65,
                soft_knee_ratio: 0.35,
                ..CurveSpec::default()
            },
            deadzone: DeadzoneConfig {
                lower_threshold: 0.14,
                upper_threshold: 0.96,
                hysteresis: 0.03,
                release_floor: 0.0,
                mode: DeadzoneMode::HysteresisGate,
                hold_ticks: 5,
            },
            smoothing: SmoothingConfig {
                kind: SmoothingFilterKind::OnePole,
                attack_coeff: 0.25,
                release_coeff: 0.2,
                slew_up_per_tick: 0.05,
                slew_down_per_tick: 0.04,
                window_size: 4,
            },
            thinning: ThinningPolicy::default(),
        });
        list
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolyAftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub raw_pressure: u16,
    pub resolution: PressureResolution,
}

impl PolyAftertouchEvent {
    pub fn from_7bit(tick: u64, channel: u8, note: u8, pressure: u8) -> SpecResult<Self> {
        let ev = Self {
            tick,
            channel,
            note,
            raw_pressure: u16::from(pressure),
            resolution: PressureResolution::Bit7,
        };
        ev.validate()?;
        Ok(ev)
    }

    pub fn from_14bit(tick: u64, channel: u8, note: u8, pressure: u16) -> SpecResult<Self> {
        let ev = Self {
            tick,
            channel,
            note,
            raw_pressure: pressure,
            resolution: PressureResolution::Bit14,
        };
        ev.validate()?;
        Ok(ev)
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(PolyAftertouchError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.note > MAX_MIDI_NOTE {
            return Err(PolyAftertouchError::InvalidNote { note: self.note });
        }
        let _ = self.resolution.normalize_raw(self.raw_pressure)?;
        Ok(())
    }

    pub fn normalized_pressure(&self) -> SpecResult<f64> {
        self.resolution.normalize_raw(self.raw_pressure)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessedAftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub raw_pressure: u16,
    pub normalized_input: f64,
    pub after_calibration: f64,
    pub after_deadzone: f64,
    pub after_curve: f64,
    pub after_smoothing: f64,
    pub output_norm: f64,
    pub output_7bit: u8,
    pub output_14bit: u16,
    pub zone_id: Option<String>,
    pub gate_active: bool,
    pub thinned: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceFilterState {
    pub last_raw_norm: f64,
    pub last_deadzone: f64,
    pub last_smoothed: f64,
    pub last_output_norm: f64,
    pub last_output_tick: Option<u64>,
    pub gate_open: bool,
    pub hold_remaining: u64,
    pub median_history: [f64; 3],
    pub median_count: usize,
    pub avg_ring: Vec<f64>,
    pub peak_seen: f64,
    pub event_count: usize,
    pub suppressed_count: usize,
    pub thinned_count: usize,
    pub gate_transitions: usize,
}

impl Default for VoiceFilterState {
    fn default() -> Self {
        Self {
            last_raw_norm: 0.0,
            last_deadzone: 0.0,
            last_smoothed: 0.0,
            last_output_norm: 0.0,
            last_output_tick: None,
            gate_open: false,
            hold_remaining: 0,
            median_history: [0.0; 3],
            median_count: 0,
            avg_ring: Vec::new(),
            peak_seen: 0.0,
            event_count: 0,
            suppressed_count: 0,
            thinned_count: 0,
            gate_transitions: 0,
        }
    }
}

impl VoiceFilterState {
    fn push_median(&mut self, value: f64) -> f64 {
        self.median_history[0] = self.median_history[1];
        self.median_history[1] = self.median_history[2];
        self.median_history[2] = value;
        if self.median_count < 3 {
            self.median_count += 1;
        }
        if self.median_count == 1 {
            return value;
        }
        if self.median_count == 2 {
            return 0.5 * (self.median_history[1] + self.median_history[2]);
        }
        let mut triple = self.median_history;
        if triple[0] > triple[1] {
            triple.swap(0, 1);
        }
        if triple[1] > triple[2] {
            triple.swap(1, 2);
        }
        if triple[0] > triple[1] {
            triple.swap(0, 1);
        }
        triple[1]
    }

    fn push_moving_average(&mut self, value: f64, window_size: usize) -> f64 {
        let cap = window_size.clamp(MIN_WINDOW_SIZE, MAX_WINDOW_SIZE);
        self.avg_ring.push(value);
        if self.avg_ring.len() > cap {
            let drain = self.avg_ring.len() - cap;
            self.avg_ring.drain(0..drain);
        }
        let sum: f64 = self.avg_ring.iter().copied().sum();
        sum / (self.avg_ring.len() as f64)
    }

    pub fn apply_smoothing(&mut self, target: f64, cfg: &SmoothingConfig) -> f64 {
        let x = clamp01(target);
        let prev = self.last_smoothed;
        let out = match cfg.kind {
            SmoothingFilterKind::None => x,
            SmoothingFilterKind::OnePole => {
                if self.event_count == 0 {
                    x
                } else {
                    prev + (x - prev) * cfg.attack_coeff
                }
            }
            SmoothingFilterKind::AsymmetricAttackRelease => {
                if self.event_count == 0 {
                    x
                } else {
                    let coeff = if x >= prev {
                        cfg.attack_coeff
                    } else {
                        cfg.release_coeff
                    };
                    prev + (x - prev) * coeff
                }
            }
            SmoothingFilterKind::MedianOfThree => self.push_median(x),
            SmoothingFilterKind::MovingAverage => self.push_moving_average(x, cfg.window_size),
            SmoothingFilterKind::SlewLimited => {
                if self.event_count == 0 {
                    x
                } else {
                    let delta = x - prev;
                    if delta > cfg.slew_up_per_tick {
                        prev + cfg.slew_up_per_tick
                    } else if delta < -cfg.slew_down_per_tick {
                        prev - cfg.slew_down_per_tick
                    } else {
                        x
                    }
                }
            }
        };
        let clamped = clamp01(out);
        self.last_smoothed = clamped;
        clamped
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LutTable {
    table_7bit: [u8; 128],
    table_256: [f64; 256],
}

impl LutTable {
    pub fn build(curve: &CurveSpec, deadzone: &DeadzoneConfig) -> SpecResult<Self> {
        curve.validate()?;
        deadzone.validate()?;
        let mut table_7bit = [0u8; 128];
        for idx in 0..128usize {
            let norm = (idx as f64) / f64::from(MAX_PRESSURE_7BIT);
            let dz = deadzone.apply_stateless(norm);
            let shaped = curve.evaluate(dz);
            table_7bit[idx] = PressureResolution::denormalize_7bit(shaped);
        }
        let mut table_256 = [0.0f64; 256];
        for idx in 0..256usize {
            let norm = (idx as f64) / 255.0;
            let dz = deadzone.apply_stateless(norm);
            table_256[idx] = clamp01(curve.evaluate(dz));
        }
        Ok(Self {
            table_7bit,
            table_256,
        })
    }

    pub fn lookup_7bit(&self, pressure: u8) -> u8 {
        let idx = usize::from(pressure.min(MAX_PRESSURE_7BIT));
        self.table_7bit[idx]
    }

    pub fn lookup_normalized(&self, norm: f64) -> f64 {
        let x = clamp01(norm) * 255.0;
        let lo = (x.floor() as usize).min(255);
        let hi = (lo + 1).min(255);
        let frac = x - (lo as f64);
        self.table_256[lo] + frac * (self.table_256[hi] - self.table_256[lo])
    }

    pub fn table_7bit(&self) -> &[u8; 128] {
        &self.table_7bit
    }

    pub fn table_256(&self) -> &[f64; 256] {
        &self.table_256
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurveDiagnostics {
    pub sample_count: usize,
    pub linearity_rmse: f64,
    pub max_deviation: f64,
    pub monotonicity_violations: usize,
    pub effective_dynamic_range: f64,
    pub deadzone_ratio: f64,
    pub slope_min: f64,
    pub slope_max: f64,
    pub inflection_count: usize,
}

impl CurveDiagnostics {
    pub fn analyze(
        curve: &CurveSpec,
        deadzone: &DeadzoneConfig,
        samples: usize,
    ) -> SpecResult<Self> {
        curve.validate()?;
        deadzone.validate()?;
        let count = samples.max(16);
        let mut values = Vec::with_capacity(count);
        let mut sq_err_sum = 0.0;
        let mut max_dev = 0.0;
        let mut min_out = 1.0f64;
        let mut max_out = 0.0f64;
        let mut zero_count = 0usize;
        for idx in 0..count {
            let x = (idx as f64) / ((count - 1) as f64);
            let dz = deadzone.apply_stateless(x);
            let y = clamp01(curve.evaluate(dz));
            values.push(y);
            let diff = y - x;
            sq_err_sum += diff * diff;
            if diff.abs() > max_dev {
                max_dev = diff.abs();
            }
            if y < min_out {
                min_out = y;
            }
            if y > max_out {
                max_out = y;
            }
            if y <= deadzone.release_floor + EPSILON {
                zero_count += 1;
            }
        }
        let step = 1.0 / ((count - 1) as f64);
        let mut mono_violations = 0usize;
        let mut slope_min = f64::INFINITY;
        let mut slope_max = f64::NEG_INFINITY;
        let mut slopes = Vec::with_capacity(count.saturating_sub(1));
        for idx in 1..count {
            let slope = (values[idx] - values[idx - 1]) / step;
            slopes.push(slope);
            if slope < -1e-6 {
                mono_violations += 1;
            }
            if slope < slope_min {
                slope_min = slope;
            }
            if slope > slope_max {
                slope_max = slope;
            }
        }
        let mut inflection_count = 0usize;
        if slopes.len() >= 3 {
            let mut prev_accel_sign = 0i8;
            for idx in 1..slopes.len() {
                let accel = slopes[idx] - slopes[idx - 1];
                let sign = if accel > 1e-4 {
                    1
                } else if accel < -1e-4 {
                    -1
                } else {
                    0
                };
                if sign != 0 {
                    if prev_accel_sign != 0 && sign != prev_accel_sign {
                        inflection_count += 1;
                    }
                    prev_accel_sign = sign;
                }
            }
        }
        Ok(Self {
            sample_count: count,
            linearity_rmse: (sq_err_sum / (count as f64)).sqrt(),
            max_deviation: max_dev,
            monotonicity_violations: mono_violations,
            effective_dynamic_range: (max_out - min_out).max(0.0),
            deadzone_ratio: (zero_count as f64) / (count as f64),
            slope_min: if slope_min.is_finite() {
                slope_min
            } else {
                0.0
            },
            slope_max: if slope_max.is_finite() {
                slope_max
            } else {
                0.0
            },
            inflection_count,
        })
    }

    pub fn is_monotonic(&self) -> bool {
        self.monotonicity_violations == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelFallbackMode {
    Max,
    Mean,
    Latest,
    SumClamped,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPressurePoint {
    pub tick: u64,
    pub channel: u8,
    pub pressure_norm: f64,
    pub pressure_7bit: u8,
    pub active_voice_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPressureFallbackSummary {
    pub mode: ChannelFallbackMode,
    pub points: Vec<ChannelPressurePoint>,
    pub peak_norm: f64,
    pub mean_norm: f64,
}

impl ChannelPressureFallbackSummary {
    pub fn reduce(events: &[ProcessedAftertouchEvent], mode: ChannelFallbackMode) -> Self {
        let mut active: BTreeMap<(u8, u8), f64> = BTreeMap::new();
        let mut grouped: BTreeMap<(u64, u8), Vec<f64>> = BTreeMap::new();
        for ev in events {
            if ev.thinned {
                continue;
            }
            if ev.output_norm <= EPSILON {
                active.remove(&(ev.channel, ev.note));
            } else {
                active.insert((ev.channel, ev.note), ev.output_norm);
            }
            let val = match mode {
                ChannelFallbackMode::Latest => ev.output_norm,
                ChannelFallbackMode::Max => active
                    .iter()
                    .filter(|((ch, _), _)| *ch == ev.channel)
                    .map(|(_, v)| *v)
                    .fold(0.0f64, f64::max),
                ChannelFallbackMode::Mean => {
                    let mut sum = 0.0;
                    let mut cnt = 0usize;
                    for ((ch, _), v) in &active {
                        if *ch == ev.channel {
                            sum += *v;
                            cnt += 1;
                        }
                    }
                    if cnt == 0 { 0.0 } else { sum / (cnt as f64) }
                }
                ChannelFallbackMode::SumClamped => {
                    let sum: f64 = active
                        .iter()
                        .filter(|((ch, _), _)| *ch == ev.channel)
                        .map(|(_, v)| *v)
                        .sum();
                    clamp01(sum)
                }
            };
            grouped
                .entry((ev.tick, ev.channel))
                .or_default()
                .push(clamp01(val));
        }
        let mut points = Vec::new();
        let mut peak_norm = 0.0f64;
        let mut total_norm = 0.0f64;
        for ((tick, channel), vals) in grouped {
            let final_val = vals.last().copied().unwrap_or(0.0);
            if final_val > peak_norm {
                peak_norm = final_val;
            }
            total_norm += final_val;
            points.push(ChannelPressurePoint {
                tick,
                channel,
                pressure_norm: final_val,
                pressure_7bit: PressureResolution::denormalize_7bit(final_val),
                active_voice_count: vals.len(),
            });
        }
        let mean_norm = if points.is_empty() {
            0.0
        } else {
            total_norm / (points.len() as f64)
        };
        Self {
            mode,
            points,
            peak_norm,
            mean_norm,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamStatistics {
    pub total_input: usize,
    pub total_output: usize,
    pub total_suppressed_deadzone: usize,
    pub total_thinned: usize,
    pub total_gate_transitions: usize,
    pub unique_notes: BTreeSet<u8>,
    pub unique_channels: BTreeSet<u8>,
    pub mean_input: f64,
    pub mean_output: f64,
    pub max_output: f64,
    pub peak_note: Option<u8>,
    pub min_tick: Option<u64>,
    pub max_tick: Option<u64>,
    pub per_note_counts: BTreeMap<u8, usize>,
    pub per_channel_counts: BTreeMap<u8, usize>,
    pub per_zone_counts: BTreeMap<String, usize>,
}

impl StreamStatistics {
    pub fn from_processed(events: &[ProcessedAftertouchEvent]) -> Self {
        let mut stats = Self::default();
        if events.is_empty() {
            return stats;
        }
        let mut input_sum = 0.0;
        let mut output_sum = 0.0;
        for ev in events {
            stats.total_input += 1;
            input_sum += ev.normalized_input;
            stats.unique_notes.insert(ev.note);
            stats.unique_channels.insert(ev.channel);
            *stats.per_note_counts.entry(ev.note).or_insert(0) += 1;
            *stats.per_channel_counts.entry(ev.channel).or_insert(0) += 1;
            if let Some(zone_id) = &ev.zone_id {
                *stats.per_zone_counts.entry(zone_id.clone()).or_insert(0) += 1;
            }
            stats.min_tick = Some(match stats.min_tick {
                Some(v) => v.min(ev.tick),
                None => ev.tick,
            });
            stats.max_tick = Some(match stats.max_tick {
                Some(v) => v.max(ev.tick),
                None => ev.tick,
            });
            if ev.after_deadzone <= EPSILON {
                stats.total_suppressed_deadzone += 1;
            }
            if ev.thinned {
                stats.total_thinned += 1;
            } else {
                stats.total_output += 1;
                output_sum += ev.output_norm;
                if ev.output_norm > stats.max_output {
                    stats.max_output = ev.output_norm;
                    stats.peak_note = Some(ev.note);
                }
            }
        }
        stats.mean_input = input_sum / (stats.total_input as f64);
        if stats.total_output > 0 {
            stats.mean_output = output_sum / (stats.total_output as f64);
        }
        stats
    }

    pub fn thinning_ratio(&self) -> f64 {
        if self.total_input == 0 {
            0.0
        } else {
            (self.total_thinned as f64) / (self.total_input as f64)
        }
    }

    pub fn suppression_ratio(&self) -> f64 {
        if self.total_input == 0 {
            0.0
        } else {
            (self.total_suppressed_deadzone as f64) / (self.total_input as f64)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotRecord {
    pub schema_version: u32,
    pub payload: String,
    pub checksum: String,
}

impl SnapshotRecord {
    pub fn encode(
        curve: &CurveSpec,
        deadzone: &DeadzoneConfig,
        smoothing: &SmoothingConfig,
        thinning: &ThinningPolicy,
    ) -> SpecResult<Self> {
        curve.validate()?;
        deadzone.validate()?;
        smoothing.validate()?;
        thinning.validate()?;
        let mut lines = Vec::new();
        lines.push(format!("curve.shape={}", curve.shape.as_str()));
        lines.push(format!("curve.gamma={:.8}", curve.gamma));
        lines.push(format!(
            "curve.sigmoid_steepness={:.8}",
            curve.sigmoid_steepness
        ));
        lines.push(format!(
            "curve.bezier={:.8},{:.8},{:.8},{:.8}",
            curve.bezier.x1, curve.bezier.y1, curve.bezier.x2, curve.bezier.y2
        ));
        lines.push(format!("curve.quantize_steps={}", curve.quantize_steps));
        lines.push(format!(
            "curve.soft_knee_threshold={:.8}",
            curve.soft_knee_threshold
        ));
        lines.push(format!(
            "curve.soft_knee_ratio={:.8}",
            curve.soft_knee_ratio
        ));
        lines.push(format!("curve.output_floor={:.8}", curve.output_floor));
        lines.push(format!("curve.output_ceiling={:.8}", curve.output_ceiling));
        lines.push(format!("curve.invert={}", curve.invert));
        let bp_joined = curve
            .breakpoints
            .iter()
            .map(|p| format!("{:.8}:{:.8}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(";");
        lines.push(format!("curve.breakpoints={bp_joined}"));
        lines.push(format!("deadzone.mode={}", deadzone.mode.as_str()));
        lines.push(format!(
            "deadzone.lower_threshold={:.8}",
            deadzone.lower_threshold
        ));
        lines.push(format!(
            "deadzone.upper_threshold={:.8}",
            deadzone.upper_threshold
        ));
        lines.push(format!("deadzone.hysteresis={:.8}", deadzone.hysteresis));
        lines.push(format!(
            "deadzone.release_floor={:.8}",
            deadzone.release_floor
        ));
        lines.push(format!("deadzone.hold_ticks={}", deadzone.hold_ticks));
        lines.push(format!("smoothing.kind={}", smoothing.kind.as_str()));
        lines.push(format!(
            "smoothing.attack_coeff={:.8}",
            smoothing.attack_coeff
        ));
        lines.push(format!(
            "smoothing.release_coeff={:.8}",
            smoothing.release_coeff
        ));
        lines.push(format!(
            "smoothing.slew_up_per_tick={:.8}",
            smoothing.slew_up_per_tick
        ));
        lines.push(format!(
            "smoothing.slew_down_per_tick={:.8}",
            smoothing.slew_down_per_tick
        ));
        lines.push(format!("smoothing.window_size={}", smoothing.window_size));
        lines.push(format!("thinning.enabled={}", thinning.enabled));
        lines.push(format!(
            "thinning.min_delta_norm={:.8}",
            thinning.min_delta_norm
        ));
        lines.push(format!(
            "thinning.min_interval_ticks={}",
            thinning.min_interval_ticks
        ));
        lines.push(format!(
            "thinning.always_keep_zero={}",
            thinning.always_keep_zero
        ));
        lines.push(format!(
            "thinning.always_keep_peak={}",
            thinning.always_keep_peak
        ));
        let payload = lines.join("\n");
        let checksum = compute_fnv1a_hex(&payload);
        Ok(Self {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            payload,
            checksum,
        })
    }

    pub fn decode(
        &self,
    ) -> SpecResult<(CurveSpec, DeadzoneConfig, SmoothingConfig, ThinningPolicy)> {
        if self.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(PolyAftertouchError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        let actual_checksum = compute_fnv1a_hex(&self.payload);
        if actual_checksum != self.checksum {
            return Err(PolyAftertouchError::ChecksumMismatch {
                expected: self.checksum.clone(),
                actual: actual_checksum,
            });
        }
        let mut map: BTreeMap<&str, &str> = BTreeMap::new();
        for line in self.payload.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let (k, v) = line.split_once('=').ok_or_else(|| {
                PolyAftertouchError::InvalidSnapshotPayload {
                    detail: format!("缺少分隔符 `=`: {line}"),
                }
            })?;
            map.insert(k.trim(), v.trim());
        }
        let mut curve = CurveSpec::default();
        if let Some(v) = map.get("curve.shape") {
            curve.shape = CurveShapeKind::parse_key(v)?;
        }
        if let Some(v) = map.get("curve.gamma") {
            curve.gamma = parse_f64_field("curve.gamma", v)?;
        }
        if let Some(v) = map.get("curve.sigmoid_steepness") {
            curve.sigmoid_steepness = parse_f64_field("curve.sigmoid_steepness", v)?;
        }
        if let Some(v) = map.get("curve.bezier") {
            let parts: Vec<&str> = v.split(',').collect();
            if parts.len() != 4 {
                return Err(PolyAftertouchError::InvalidSnapshotPayload {
                    detail: "贝塞尔参数需要 4 个分量".to_string(),
                });
            }
            curve.bezier = CubicBezierParams::new(
                parse_f64_field("curve.bezier.x1", parts[0])?,
                parse_f64_field("curve.bezier.y1", parts[1])?,
                parse_f64_field("curve.bezier.x2", parts[2])?,
                parse_f64_field("curve.bezier.y2", parts[3])?,
            )?;
        }
        if let Some(v) = map.get("curve.quantize_steps") {
            curve.quantize_steps = parse_u16_field("curve.quantize_steps", v)?;
        }
        if let Some(v) = map.get("curve.soft_knee_threshold") {
            curve.soft_knee_threshold = parse_f64_field("curve.soft_knee_threshold", v)?;
        }
        if let Some(v) = map.get("curve.soft_knee_ratio") {
            curve.soft_knee_ratio = parse_f64_field("curve.soft_knee_ratio", v)?;
        }
        if let Some(v) = map.get("curve.output_floor") {
            curve.output_floor = parse_f64_field("curve.output_floor", v)?;
        }
        if let Some(v) = map.get("curve.output_ceiling") {
            curve.output_ceiling = parse_f64_field("curve.output_ceiling", v)?;
        }
        if let Some(v) = map.get("curve.invert") {
            curve.invert = parse_bool_field("curve.invert", v)?;
        }
        if let Some(v) = map.get("curve.breakpoints") {
            let mut pts = Vec::new();
            for pair in v.split(';') {
                if pair.trim().is_empty() {
                    continue;
                }
                let (px, py) = pair.split_once(':').ok_or_else(|| {
                    PolyAftertouchError::InvalidSnapshotPayload {
                        detail: format!("折线点格式无效: {pair}"),
                    }
                })?;
                pts.push(CurvePoint::new(
                    parse_f64_field("bp.x", px)?,
                    parse_f64_field("bp.y", py)?,
                )?);
            }
            if !pts.is_empty() {
                curve.breakpoints = pts;
            }
        }
        let mut deadzone = DeadzoneConfig::default();
        if let Some(v) = map.get("deadzone.mode") {
            deadzone.mode = DeadzoneMode::parse_key(v)?;
        }
        if let Some(v) = map.get("deadzone.lower_threshold") {
            deadzone.lower_threshold = parse_f64_field("deadzone.lower_threshold", v)?;
        }
        if let Some(v) = map.get("deadzone.upper_threshold") {
            deadzone.upper_threshold = parse_f64_field("deadzone.upper_threshold", v)?;
        }
        if let Some(v) = map.get("deadzone.hysteresis") {
            deadzone.hysteresis = parse_f64_field("deadzone.hysteresis", v)?;
        }
        if let Some(v) = map.get("deadzone.release_floor") {
            deadzone.release_floor = parse_f64_field("deadzone.release_floor", v)?;
        }
        if let Some(v) = map.get("deadzone.hold_ticks") {
            deadzone.hold_ticks = parse_u64_field("deadzone.hold_ticks", v)?;
        }
        let mut smoothing = SmoothingConfig::default();
        if let Some(v) = map.get("smoothing.kind") {
            smoothing.kind = SmoothingFilterKind::parse_key(v)?;
        }
        if let Some(v) = map.get("smoothing.attack_coeff") {
            smoothing.attack_coeff = parse_f64_field("smoothing.attack_coeff", v)?;
        }
        if let Some(v) = map.get("smoothing.release_coeff") {
            smoothing.release_coeff = parse_f64_field("smoothing.release_coeff", v)?;
        }
        if let Some(v) = map.get("smoothing.slew_up_per_tick") {
            smoothing.slew_up_per_tick = parse_f64_field("smoothing.slew_up_per_tick", v)?;
        }
        if let Some(v) = map.get("smoothing.slew_down_per_tick") {
            smoothing.slew_down_per_tick = parse_f64_field("smoothing.slew_down_per_tick", v)?;
        }
        if let Some(v) = map.get("smoothing.window_size") {
            smoothing.window_size = parse_u64_field("smoothing.window_size", v)? as usize;
        }
        let mut thinning = ThinningPolicy::default();
        if let Some(v) = map.get("thinning.enabled") {
            thinning.enabled = parse_bool_field("thinning.enabled", v)?;
        }
        if let Some(v) = map.get("thinning.min_delta_norm") {
            thinning.min_delta_norm = parse_f64_field("thinning.min_delta_norm", v)?;
        }
        if let Some(v) = map.get("thinning.min_interval_ticks") {
            thinning.min_interval_ticks = parse_u64_field("thinning.min_interval_ticks", v)?;
        }
        if let Some(v) = map.get("thinning.always_keep_zero") {
            thinning.always_keep_zero = parse_bool_field("thinning.always_keep_zero", v)?;
        }
        if let Some(v) = map.get("thinning.always_keep_peak") {
            thinning.always_keep_peak = parse_bool_field("thinning.always_keep_peak", v)?;
        }
        curve.validate()?;
        deadzone.validate()?;
        smoothing.validate()?;
        thinning.validate()?;
        Ok((curve, deadzone, smoothing, thinning))
    }
}

fn parse_f64_field(field: &str, text: &str) -> SpecResult<f64> {
    let val = text
        .parse::<f64>()
        .map_err(|_| PolyAftertouchError::InvalidSnapshotPayload {
            detail: format!("字段 `{field}` 浮点解析失败: {text}"),
        })?;
    ensure_finite(field, val)
}

fn parse_u16_field(field: &str, text: &str) -> SpecResult<u16> {
    text.parse::<u16>()
        .map_err(|_| PolyAftertouchError::InvalidSnapshotPayload {
            detail: format!("字段 `{field}` 整数解析失败: {text}"),
        })
}

fn parse_u64_field(field: &str, text: &str) -> SpecResult<u64> {
    text.parse::<u64>()
        .map_err(|_| PolyAftertouchError::InvalidSnapshotPayload {
            detail: format!("字段 `{field}` 整数解析失败: {text}"),
        })
}

fn parse_bool_field(field: &str, text: &str) -> SpecResult<bool> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(PolyAftertouchError::InvalidSnapshotPayload {
            detail: format!("字段 `{field}` 布尔值解析失败: {text}"),
        }),
    }
}

#[derive(Clone, Debug)]
pub struct PressureCurveEngine {
    default_curve: CurveSpec,
    default_deadzone: DeadzoneConfig,
    default_smoothing: SmoothingConfig,
    default_thinning: ThinningPolicy,
    zones: BTreeMap<String, ZoneProfile>,
    calibration: CalibrationTable,
    presets: BTreeMap<String, CurvePreset>,
    voice_states: BTreeMap<(u8, u8), VoiceFilterState>,
    sample_rate_hz: f64,
    tick_rate_hz: f64,
    last_tick: Option<u64>,
    total_gate_transitions: usize,
}

impl Default for PressureCurveEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PressureCurveEngine {
    pub fn new() -> Self {
        let mut presets = BTreeMap::new();
        for preset in CurvePreset::builtin_presets() {
            presets.insert(preset.id.clone(), preset);
        }
        Self {
            default_curve: CurveSpec::default(),
            default_deadzone: DeadzoneConfig::default(),
            default_smoothing: SmoothingConfig::default(),
            default_thinning: ThinningPolicy::default(),
            zones: BTreeMap::new(),
            calibration: CalibrationTable::new(),
            presets,
            voice_states: BTreeMap::new(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            tick_rate_hz: DEFAULT_TICK_RATE_HZ,
            last_tick: None,
            total_gate_transitions: 0,
        }
    }

    pub fn set_sample_rate(&mut self, rate_hz: f64) -> SpecResult<()> {
        if !rate_hz.is_finite() || rate_hz < MIN_SAMPLE_RATE_HZ || rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PolyAftertouchError::InvalidSampleRate { rate_hz });
        }
        self.sample_rate_hz = rate_hz;
        Ok(())
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_tick_rate(&mut self, rate_hz: f64) -> SpecResult<()> {
        if !rate_hz.is_finite() || rate_hz < MIN_TICK_RATE_HZ || rate_hz > MAX_TICK_RATE_HZ {
            return Err(PolyAftertouchError::InvalidTickRate { rate_hz });
        }
        self.tick_rate_hz = rate_hz;
        Ok(())
    }

    pub fn tick_rate_hz(&self) -> f64 {
        self.tick_rate_hz
    }

    pub fn set_default_curve(&mut self, curve: CurveSpec) -> SpecResult<()> {
        curve.validate()?;
        self.default_curve = curve;
        Ok(())
    }

    pub fn set_default_deadzone(&mut self, deadzone: DeadzoneConfig) -> SpecResult<()> {
        deadzone.validate()?;
        self.default_deadzone = deadzone;
        Ok(())
    }

    pub fn set_default_smoothing(&mut self, smoothing: SmoothingConfig) -> SpecResult<()> {
        smoothing.validate()?;
        self.default_smoothing = smoothing;
        Ok(())
    }

    pub fn set_default_thinning(&mut self, thinning: ThinningPolicy) -> SpecResult<()> {
        thinning.validate()?;
        self.default_thinning = thinning;
        Ok(())
    }

    pub fn default_curve(&self) -> &CurveSpec {
        &self.default_curve
    }

    pub fn default_deadzone(&self) -> &DeadzoneConfig {
        &self.default_deadzone
    }

    pub fn default_smoothing(&self) -> &SmoothingConfig {
        &self.default_smoothing
    }

    pub fn default_thinning(&self) -> &ThinningPolicy {
        &self.default_thinning
    }

    pub fn apply_preset(&mut self, preset_id: &str) -> SpecResult<()> {
        let preset = self
            .presets
            .get(preset_id)
            .ok_or_else(|| PolyAftertouchError::PresetNotFound {
                id: preset_id.to_string(),
            })?
            .clone();
        self.default_curve = preset.curve;
        self.default_deadzone = preset.deadzone;
        self.default_smoothing = preset.smoothing;
        self.default_thinning = preset.thinning;
        Ok(())
    }

    pub fn register_preset(&mut self, preset: CurvePreset) -> SpecResult<()> {
        preset.validate()?;
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn preset_ids(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn get_preset(&self, id: &str) -> Option<&CurvePreset> {
        self.presets.get(id)
    }

    pub fn calibration_mut(&mut self) -> &mut CalibrationTable {
        &mut self.calibration
    }

    pub fn calibration(&self) -> &CalibrationTable {
        &self.calibration
    }

    pub fn add_zone(&mut self, zone: ZoneProfile) -> SpecResult<()> {
        zone.validate()?;
        if self.zones.contains_key(&zone.id) {
            return Err(PolyAftertouchError::DuplicateZoneId { id: zone.id });
        }
        self.zones.insert(zone.id.clone(), zone);
        Ok(())
    }

    pub fn remove_zone(&mut self, id: &str) -> Option<ZoneProfile> {
        self.zones.remove(id)
    }

    pub fn zones(&self) -> Vec<&ZoneProfile> {
        self.zones.values().collect()
    }

    pub fn validate_no_zone_overlap(&self) -> SpecResult<()> {
        let enabled: Vec<&ZoneProfile> = self.zones.values().filter(|z| z.enabled).collect();
        for i in 0..enabled.len() {
            for j in (i + 1)..enabled.len() {
                if enabled[i].range.overlaps(&enabled[j].range) {
                    let overlap_note = enabled[i].range.start_note.max(enabled[j].range.start_note);
                    return Err(PolyAftertouchError::ZoneOverlap {
                        note: overlap_note,
                        first_zone: enabled[i].id.clone(),
                        second_zone: enabled[j].id.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn resolve_zone(&self, note: u8) -> Option<&ZoneProfile> {
        let mut best: Option<&ZoneProfile> = None;
        for zone in self.zones.values() {
            if !zone.enabled || !zone.range.contains(note) {
                continue;
            }
            match best {
                None => best = Some(zone),
                Some(cur) => {
                    if zone.priority > cur.priority
                        || (zone.priority == cur.priority && zone.id < cur.id)
                    {
                        best = Some(zone);
                    }
                }
            }
        }
        best
    }

    pub fn process_event(
        &mut self,
        event: PolyAftertouchEvent,
    ) -> SpecResult<ProcessedAftertouchEvent> {
        event.validate()?;
        if let Some(prev) = self.last_tick
            && event.tick < prev
        {
            return Err(PolyAftertouchError::InvalidEventOrder {
                prev_tick: prev,
                current_tick: event.tick,
            });
        }
        let norm_input = event.normalized_pressure()?;
        let after_cal = self.calibration.apply(event.note, norm_input);
        let zone = self.resolve_zone(event.note).cloned();
        let (curve, deadzone, smoothing, thinning, gain, offset, zone_id) = match zone {
            Some(z) => (
                z.curve,
                z.deadzone,
                z.smoothing,
                z.thinning,
                z.gain,
                z.offset,
                Some(z.id),
            ),
            None => (
                self.default_curve.clone(),
                self.default_deadzone.clone(),
                self.default_smoothing.clone(),
                self.default_thinning.clone(),
                1.0,
                0.0,
                None,
            ),
        };
        let key = (event.channel, event.note);
        let state = self.voice_states.entry(key).or_default();
        let prev_gate = state.gate_open;
        let after_dz =
            deadzone.apply_with_gate(after_cal, &mut state.gate_open, &mut state.hold_remaining);
        if state.gate_open != prev_gate {
            state.gate_transitions += 1;
            self.total_gate_transitions += 1;
        }
        if after_dz <= deadzone.release_floor + EPSILON {
            state.suppressed_count += 1;
        }
        let after_curve = clamp01(curve.evaluate(after_dz));
        let after_smooth = state.apply_smoothing(after_curve, &smoothing);
        let output_norm = clamp01(after_smooth * gain + offset);
        let mut thinned = false;
        if thinning.enabled
            && let Some(prev_tick) = state.last_output_tick
        {
            let is_zero = output_norm <= EPSILON;
            let is_peak = output_norm >= 1.0 - EPSILON;
            let keep_forced =
                (is_zero && thinning.always_keep_zero) || (is_peak && thinning.always_keep_peak);
            if !keep_forced {
                let delta = (output_norm - state.last_output_norm).abs();
                let dt = event.tick.saturating_sub(prev_tick);
                if delta < thinning.min_delta_norm || dt < thinning.min_interval_ticks {
                    thinned = true;
                }
            }
        }
        state.last_raw_norm = norm_input;
        state.last_deadzone = after_dz;
        if output_norm > state.peak_seen {
            state.peak_seen = output_norm;
        }
        state.event_count += 1;
        if thinned {
            state.thinned_count += 1;
        } else {
            state.last_output_norm = output_norm;
            state.last_output_tick = Some(event.tick);
        }
        self.last_tick = Some(event.tick);
        Ok(ProcessedAftertouchEvent {
            tick: event.tick,
            channel: event.channel,
            note: event.note,
            raw_pressure: event.raw_pressure,
            normalized_input: norm_input,
            after_calibration: after_cal,
            after_deadzone: after_dz,
            after_curve,
            after_smoothing: after_smooth,
            output_norm,
            output_7bit: PressureResolution::denormalize_7bit(output_norm),
            output_14bit: PressureResolution::denormalize_14bit(output_norm),
            zone_id,
            gate_active: state.gate_open,
            thinned,
        })
    }

    pub fn process_stream(
        &mut self,
        events: &[PolyAftertouchEvent],
    ) -> SpecResult<(Vec<ProcessedAftertouchEvent>, StreamStatistics)> {
        if events.is_empty() {
            return Err(PolyAftertouchError::EmptyStream);
        }
        if events.len() > MAX_STREAM_EVENTS {
            return Err(PolyAftertouchError::StreamCapacityExceeded {
                requested: events.len(),
                max: MAX_STREAM_EVENTS,
            });
        }
        let mut results = Vec::with_capacity(events.len());
        let transitions_before = self.total_gate_transitions;
        for event in events {
            results.push(self.process_event(*event)?);
        }
        let mut stats = StreamStatistics::from_processed(&results);
        stats.total_gate_transitions = self
            .total_gate_transitions
            .saturating_sub(transitions_before);
        Ok((results, stats))
    }

    pub fn build_default_lut(&self) -> SpecResult<LutTable> {
        LutTable::build(&self.default_curve, &self.default_deadzone)
    }

    pub fn diagnose_default_curve(&self, samples: usize) -> SpecResult<CurveDiagnostics> {
        CurveDiagnostics::analyze(&self.default_curve, &self.default_deadzone, samples)
    }

    pub fn export_snapshot(&self) -> SpecResult<SnapshotRecord> {
        SnapshotRecord::encode(
            &self.default_curve,
            &self.default_deadzone,
            &self.default_smoothing,
            &self.default_thinning,
        )
    }

    pub fn import_snapshot(&mut self, record: &SnapshotRecord) -> SpecResult<()> {
        let (curve, deadzone, smoothing, thinning) = record.decode()?;
        self.default_curve = curve;
        self.default_deadzone = deadzone;
        self.default_smoothing = smoothing;
        self.default_thinning = thinning;
        Ok(())
    }

    pub fn voice_state(&self, channel: u8, note: u8) -> Option<&VoiceFilterState> {
        self.voice_states.get(&(channel, note))
    }

    pub fn active_voice_count(&self) -> usize {
        self.voice_states.values().filter(|s| s.gate_open).count()
    }

    pub fn reset_note(&mut self, channel: u8, note: u8) {
        self.voice_states.remove(&(channel, note));
    }

    pub fn reset_channel(&mut self, channel: u8) {
        self.voice_states.retain(|(ch, _), _| *ch != channel);
    }

    pub fn reset_all_states(&mut self) {
        self.voice_states.clear();
        self.last_tick = None;
        self.total_gate_transitions = 0;
    }
}
