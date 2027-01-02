use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MIDI_CHANNEL_COUNT: u8 = 16;
const MIDI_MAX_CC_NUMBER: u8 = 127;
const MIDI_MAX_VALUE_7BIT: u8 = 127;
const MIDI_MAX_VALUE_14BIT: u16 = 16_383;
const MIDI_CC_LSB_OFFSET: u8 = 32;
const MAX_NODES_PER_LANE: usize = 4_096;
const COMPILED_LUT_POINTS: usize = 64;
const MIDI_SERIAL_BYTES_PER_SEC: u64 = 3_125;
const STANDARD_CC_BYTES: u16 = 3;
const MAX_BEZIER_ITERS: u32 = 16;
const BEZIER_SOLVE_EPS: f64 = 1e-9;
const DEFAULT_THROTTLE_WINDOW_US: u64 = 1_000;
const DEFAULT_MAX_EVENTS_GLOBAL: u32 = 24;
const DEFAULT_MAX_EVENTS_CHANNEL: u32 = 12;
const MAX_HISTORY_SNAPSHOTS: usize = 64;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn max_value_7bit() -> u8 {
    MIDI_MAX_VALUE_7BIT
}

pub fn max_value_14bit() -> u16 {
    MIDI_MAX_VALUE_14BIT
}

pub fn max_nodes_per_lane() -> usize {
    MAX_NODES_PER_LANE
}

pub fn compiled_lut_points() -> usize {
    COMPILED_LUT_POINTS
}

pub fn midi_serial_bytes_per_sec() -> u64 {
    MIDI_SERIAL_BYTES_PER_SEC
}

#[derive(Clone, Debug, PartialEq)]
pub enum CcLaneError {
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc: u8,
    },
    InvalidLsbPair {
        msb_cc: u8,
    },
    ValueOutOfRange7Bit {
        value: u8,
    },
    ValueOutOfRange14Bit {
        value: u16,
    },
    NodeLimitExceeded {
        current: usize,
        limit: usize,
    },
    DuplicateTick {
        tick: u64,
    },
    NodeNotFound {
        node_id: u64,
    },
    TickNotFound {
        tick: u64,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidStepTicks {
        step_ticks: u64,
    },
    InvalidCurveParameter {
        param_name: &'static str,
        value: f64,
    },
    InvalidTolerance {
        epsilon: f64,
    },
    InvalidThrottleConfig {
        reason: &'static str,
    },
    EmptyLane,
    UnsupportedLegacyPpq {
        ppq: u32,
    },
    InvalidNormalizedValue {
        value: f64,
    },
    TickOverflow {
        raw_tick: u64,
    },
    ResolutionMismatch {
        expected: CcResolution,
        actual: CcResolution,
    },
}

impl fmt::Display for CcLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道编号：{channel}，有效范围为 0..=15")
            }
            Self::InvalidCcNumber { cc } => {
                write!(f, "无效的 MIDI CC 编号：{cc}，有效范围为 0..=127")
            }
            Self::InvalidLsbPair { msb_cc } => {
                write!(
                    f,
                    "CC {msb_cc} 不支持 14 位 MSB/LSB 配对，仅 0..=31 允许配对"
                )
            }
            Self::ValueOutOfRange7Bit { value } => {
                write!(f, "7 位 CC 数值越界：{value}，有效范围为 0..=127")
            }
            Self::ValueOutOfRange14Bit { value } => {
                write!(f, "14 位 CC 数值越界：{value}，有效范围为 0..=16383")
            }
            Self::NodeLimitExceeded { current, limit } => {
                write!(f, "曲线节点数量超出上限：当前 {current}，上限 {limit}")
            }
            Self::DuplicateTick { tick } => {
                write!(f, "时刻 tick={tick} 已存在曲线节点，禁止重复插入")
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到编号为 {node_id} 的曲线节点")
            }
            Self::TickNotFound { tick } => {
                write!(f, "未找到时刻 tick={tick} 对应的曲线节点")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(f, "无效的时间范围：起始 {start_tick} 大于结束 {end_tick}")
            }
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "无效的采样步长：{step_ticks}，必须大于 0")
            }
            Self::InvalidCurveParameter { param_name, value } => {
                write!(f, "曲线参数 {param_name} 非法或越界：{value}")
            }
            Self::InvalidTolerance { epsilon } => {
                write!(f, "抽稀容差参数非法：{epsilon}，必须为有限非负数")
            }
            Self::InvalidThrottleConfig { reason } => {
                write!(f, "通道限流配置非法：{reason}")
            }
            Self::EmptyLane => write!(f, "控制器曲线泳道为空，无法执行此操作"),
            Self::UnsupportedLegacyPpq { ppq } => {
                write!(f, "不支持的历史 PPQ 基准：{ppq}，有效范围为 1..=9600")
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化数值非法：{value}，必须为 0.0..=1.0 的有限浮点数")
            }
            Self::TickOverflow { raw_tick } => {
                write!(f, "Tick 换算发生整数溢出：原始值 {raw_tick}")
            }
            Self::ResolutionMismatch { expected, actual } => {
                write!(f, "CC 分辨率不匹配：期望 {expected:?}，实际 {actual:?}")
            }
        }
    }
}

impl Error for CcLaneError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CcResolution {
    Bit7,
    Bit14,
}

impl CcResolution {
    pub fn max_raw_value(self) -> u16 {
        match self {
            Self::Bit7 => u16::from(MIDI_MAX_VALUE_7BIT),
            Self::Bit14 => MIDI_MAX_VALUE_14BIT,
        }
    }

    pub fn byte_cost(self) -> u16 {
        match self {
            Self::Bit7 => STANDARD_CC_BYTES,
            Self::Bit14 => STANDARD_CC_BYTES * 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CcCategory {
    HighResPairMsb,
    HighResPairLsb,
    Switch,
    Continuous,
    RpnNrpn,
    ChannelMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CcEventPriority {
    Background = 0,
    Continuous = 1,
    Important = 2,
    Critical = 3,
}

impl CcEventPriority {
    pub fn is_critical(self) -> bool {
        self == Self::Critical
    }
}

pub fn classify_cc_number(cc: u8) -> CcCategory {
    match cc {
        0..=31 => CcCategory::HighResPairMsb,
        32..=63 => CcCategory::HighResPairLsb,
        64..=69 => CcCategory::Switch,
        96..=101 => CcCategory::RpnNrpn,
        120..=127 => CcCategory::ChannelMode,
        _ => CcCategory::Continuous,
    }
}

pub fn is_sustain_cc(cc: u8) -> bool {
    cc == 64
}

pub fn is_reset_all_controllers_cc(cc: u8) -> bool {
    cc == 121
}

pub fn is_all_notes_or_sound_off_cc(cc: u8) -> bool {
    matches!(cc, 120 | 123)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CcLaneKey {
    channel: u8,
    cc_msb: u8,
    resolution: CcResolution,
}

impl CcLaneKey {
    pub fn new(channel: u8, cc_msb: u8, resolution: CcResolution) -> Result<Self, CcLaneError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(CcLaneError::InvalidChannel { channel });
        }
        if cc_msb > MIDI_MAX_CC_NUMBER {
            return Err(CcLaneError::InvalidCcNumber { cc: cc_msb });
        }
        if resolution == CcResolution::Bit14 && cc_msb >= MIDI_CC_LSB_OFFSET {
            return Err(CcLaneError::InvalidLsbPair { msb_cc: cc_msb });
        }
        Ok(Self {
            channel,
            cc_msb,
            resolution,
        })
    }

    pub fn new_7bit(channel: u8, cc: u8) -> Result<Self, CcLaneError> {
        Self::new(channel, cc, CcResolution::Bit7)
    }

    pub fn new_14bit(channel: u8, cc_msb: u8) -> Result<Self, CcLaneError> {
        Self::new(channel, cc_msb, CcResolution::Bit14)
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn cc_msb(self) -> u8 {
        self.cc_msb
    }

    pub fn resolution(self) -> CcResolution {
        self.resolution
    }

    pub fn lsb_cc(self) -> Option<u8> {
        if self.resolution == CcResolution::Bit14 && self.cc_msb < MIDI_CC_LSB_OFFSET {
            Some(self.cc_msb + MIDI_CC_LSB_OFFSET)
        } else {
            None
        }
    }

    pub fn category(self) -> CcCategory {
        classify_cc_number(self.cc_msb)
    }

    pub fn is_sustain_pedal(self) -> bool {
        is_sustain_cc(self.cc_msb)
    }

    pub fn is_critical_control(self) -> bool {
        is_sustain_cc(self.cc_msb)
            || is_reset_all_controllers_cc(self.cc_msb)
            || is_all_notes_or_sound_off_cc(self.cc_msb)
    }

    pub fn default_priority(self) -> CcEventPriority {
        if is_reset_all_controllers_cc(self.cc_msb) || is_all_notes_or_sound_off_cc(self.cc_msb) {
            CcEventPriority::Critical
        } else if is_sustain_cc(self.cc_msb) || self.category() == CcCategory::Switch {
            CcEventPriority::Important
        } else {
            CcEventPriority::Continuous
        }
    }

    pub fn default_center_value(self) -> CcValue {
        match self.cc_msb {
            7 => CcValue::from_normalized_clamped(100.0 / 127.0, self.resolution),
            10 => CcValue::from_normalized_clamped(64.0 / 127.0, self.resolution),
            11 => CcValue::from_normalized_clamped(1.0, self.resolution),
            71..=79 => CcValue::from_normalized_clamped(64.0 / 127.0, self.resolution),
            _ => CcValue::zero(self.resolution),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CcValue {
    raw_14bit: u16,
    resolution: CcResolution,
}

impl CcValue {
    pub fn zero(resolution: CcResolution) -> Self {
        Self {
            raw_14bit: 0,
            resolution,
        }
    }

    pub fn max_value(resolution: CcResolution) -> Self {
        Self {
            raw_14bit: MIDI_MAX_VALUE_14BIT,
            resolution,
        }
    }

    pub fn from_7bit(value: u8) -> Result<Self, CcLaneError> {
        if value > MIDI_MAX_VALUE_7BIT {
            return Err(CcLaneError::ValueOutOfRange7Bit { value });
        }
        Ok(Self {
            raw_14bit: u16::from(value) << 7,
            resolution: CcResolution::Bit7,
        })
    }

    pub fn from_14bit(value: u16) -> Result<Self, CcLaneError> {
        if value > MIDI_MAX_VALUE_14BIT {
            return Err(CcLaneError::ValueOutOfRange14Bit { value });
        }
        Ok(Self {
            raw_14bit: value,
            resolution: CcResolution::Bit14,
        })
    }

    pub fn from_msb_lsb(msb: u8, lsb: u8) -> Result<Self, CcLaneError> {
        if msb > MIDI_MAX_VALUE_7BIT {
            return Err(CcLaneError::ValueOutOfRange7Bit { value: msb });
        }
        if lsb > MIDI_MAX_VALUE_7BIT {
            return Err(CcLaneError::ValueOutOfRange7Bit { value: lsb });
        }
        let combined = (u16::from(msb) << 7) | u16::from(lsb);
        Ok(Self {
            raw_14bit: combined,
            resolution: CcResolution::Bit14,
        })
    }

    pub fn from_normalized(value: f64, resolution: CcResolution) -> Result<Self, CcLaneError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(CcLaneError::InvalidNormalizedValue { value });
        }
        Ok(Self::from_normalized_clamped(value, resolution))
    }

    pub fn from_normalized_clamped(value: f64, resolution: CcResolution) -> Self {
        let safe = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match resolution {
            CcResolution::Bit7 => {
                let quantized = (safe * f64::from(MIDI_MAX_VALUE_7BIT)).round();
                let clamped = quantized.clamp(0.0, f64::from(MIDI_MAX_VALUE_7BIT)) as u8;
                Self {
                    raw_14bit: u16::from(clamped) << 7,
                    resolution,
                }
            }
            CcResolution::Bit14 => {
                let quantized = (safe * f64::from(MIDI_MAX_VALUE_14BIT)).round();
                let clamped = quantized.clamp(0.0, f64::from(MIDI_MAX_VALUE_14BIT)) as u16;
                Self {
                    raw_14bit: clamped,
                    resolution,
                }
            }
        }
    }

    pub fn resolution(self) -> CcResolution {
        self.resolution
    }

    pub fn as_7bit(self) -> u8 {
        ((self.raw_14bit >> 7) as u8).min(MIDI_MAX_VALUE_7BIT)
    }

    pub fn as_14bit(self) -> u16 {
        self.raw_14bit.min(MIDI_MAX_VALUE_14BIT)
    }

    pub fn to_msb_lsb(self) -> (u8, u8) {
        let msb = ((self.raw_14bit >> 7) as u8) & MIDI_MAX_VALUE_7BIT;
        let lsb = match self.resolution {
            CcResolution::Bit7 => 0,
            CcResolution::Bit14 => (self.raw_14bit as u8) & MIDI_MAX_VALUE_7BIT,
        };
        (msb, lsb)
    }

    pub fn to_normalized(self) -> f64 {
        match self.resolution {
            CcResolution::Bit7 => f64::from(self.as_7bit()) / f64::from(MIDI_MAX_VALUE_7BIT),
            CcResolution::Bit14 => f64::from(self.as_14bit()) / f64::from(MIDI_MAX_VALUE_14BIT),
        }
    }

    pub fn quantize_to(self, target: CcResolution) -> Self {
        match target {
            CcResolution::Bit7 => Self {
                raw_14bit: u16::from(self.as_7bit()) << 7,
                resolution: CcResolution::Bit7,
            },
            CcResolution::Bit14 => Self {
                raw_14bit: self.as_14bit(),
                resolution: CcResolution::Bit14,
            },
        }
    }

    pub fn abs_diff_normalized(self, other: Self) -> f64 {
        (self.to_normalized() - other.to_normalized()).abs()
    }

    pub fn abs_diff_7bit(self, other: Self) -> u8 {
        self.as_7bit().abs_diff(other.as_7bit())
    }

    pub fn abs_diff_14bit(self, other: Self) -> u16 {
        self.as_14bit().abs_diff(other.as_14bit())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveShape {
    Step,
    Linear,
    SCurve { smoothness: f64 },
    Exponential { curvature: f64 },
    Logarithmic { curvature: f64 },
    QuadraticBezier { cx: f64, cy: f64 },
    CubicBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
    HermiteTension { tension: f64 },
}

impl CurveShape {
    pub fn default_s_curve() -> Self {
        Self::SCurve { smoothness: 1.0 }
    }

    pub fn ease_in_cubic() -> Self {
        Self::CubicBezier {
            x1: 0.42,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        }
    }

    pub fn ease_out_cubic() -> Self {
        Self::CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        }
    }

    pub fn ease_in_out_cubic() -> Self {
        Self::CubicBezier {
            x1: 0.42,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        }
    }

    pub fn is_step(self) -> bool {
        matches!(self, Self::Step)
    }

    pub fn validate(self) -> Result<(), CcLaneError> {
        match self {
            Self::Step | Self::Linear => Ok(()),
            Self::SCurve { smoothness } => {
                if !smoothness.is_finite() || !(0.0..=2.0).contains(&smoothness) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "smoothness",
                        value: smoothness,
                    });
                }
                Ok(())
            }
            Self::Exponential { curvature } | Self::Logarithmic { curvature } => {
                if !curvature.is_finite() || !(-8.0..=8.0).contains(&curvature) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "curvature",
                        value: curvature,
                    });
                }
                Ok(())
            }
            Self::QuadraticBezier { cx, cy } => {
                if !cx.is_finite() || !(0.0..=1.0).contains(&cx) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "cx",
                        value: cx,
                    });
                }
                if !cy.is_finite() || !(-1.0..=2.0).contains(&cy) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "cy",
                        value: cy,
                    });
                }
                Ok(())
            }
            Self::CubicBezier { x1, y1, x2, y2 } => {
                if !x1.is_finite() || !(0.0..=1.0).contains(&x1) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "x1",
                        value: x1,
                    });
                }
                if !x2.is_finite() || !(0.0..=1.0).contains(&x2) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "x2",
                        value: x2,
                    });
                }
                if !y1.is_finite() || !(-1.0..=2.0).contains(&y1) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "y1",
                        value: y1,
                    });
                }
                if !y2.is_finite() || !(-1.0..=2.0).contains(&y2) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "y2",
                        value: y2,
                    });
                }
                Ok(())
            }
            Self::HermiteTension { tension } => {
                if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
                    return Err(CcLaneError::InvalidCurveParameter {
                        param_name: "tension",
                        value: tension,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(self, t: f64) -> f64 {
        let clamped = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped <= 0.0 {
            return 0.0;
        }
        if clamped >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Step => 0.0,
            Self::Linear => clamped,
            Self::SCurve { smoothness } => smoothstep_s_curve(clamped, smoothness),
            Self::Exponential { curvature } => eval_exponential_curve(clamped, curvature),
            Self::Logarithmic { curvature } => {
                1.0 - eval_exponential_curve(1.0 - clamped, curvature)
            }
            Self::QuadraticBezier { cx, cy } => {
                quadratic_bezier_eval_y_for_x(cx, cy, clamped).clamp(0.0, 1.0)
            }
            Self::CubicBezier { x1, y1, x2, y2 } => {
                cubic_bezier_eval_y_for_x(x1, y1, x2, y2, clamped).clamp(0.0, 1.0)
            }
            Self::HermiteTension { tension } => hermite_s_curve(clamped, tension),
        }
    }

    pub fn evaluate_derivative(self, t: f64) -> f64 {
        if self.is_step() {
            return 0.0;
        }
        let h = 1e-4;
        let left = (t - h).clamp(0.0, 1.0);
        let right = (t + h).clamp(0.0, 1.0);
        let span = right - left;
        if span <= 1e-12 {
            return 0.0;
        }
        (self.evaluate(right) - self.evaluate(left)) / span
    }
}

pub fn eval_exponential_curve(t: f64, curvature: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    if curvature.abs() < 1e-6 {
        return x;
    }
    let denom = curvature.exp() - 1.0;
    if denom.abs() < 1e-12 {
        return x;
    }
    ((curvature * x).exp() - 1.0) / denom
}

pub fn smoothstep_s_curve(t: f64, smoothness: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    let s = x * x * (3.0 - 2.0 * x);
    let blend = smoothness.clamp(0.0, 2.0);
    if blend <= 1.0 {
        x + (s - x) * blend
    } else {
        let smoother = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        s + (smoother - s) * (blend - 1.0)
    }
}

pub fn hermite_s_curve(t: f64, tension: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    let k = (1.0 - tension.clamp(-1.0, 1.0)) * 0.5;
    let x2 = x * x;
    let x3 = x2 * x;
    let h01 = -2.0 * x3 + 3.0 * x2;
    let h10 = x3 - 2.0 * x2 + x;
    let h11 = x3 - x2;
    (h01 + (h10 + h11) * k).clamp(0.0, 1.0)
}

pub fn quadratic_bezier_point(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * p0 + 2.0 * u * t * p1 + t * t * p2
}

pub fn quadratic_bezier_derivative(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    2.0 * (1.0 - t) * (p1 - p0) + 2.0 * t * (p2 - p1)
}

pub fn quadratic_bezier_eval_y_for_x(cx: f64, cy: f64, target_x: f64) -> f64 {
    let x = target_x.clamp(0.0, 1.0);
    let safe_cx = cx.clamp(0.0, 1.0);
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    let mut u = x;
    for _ in 0..MAX_BEZIER_ITERS {
        let cur_x = quadratic_bezier_point(0.0, safe_cx, 1.0, u);
        let err = cur_x - x;
        if err.abs() < BEZIER_SOLVE_EPS {
            break;
        }
        if err < 0.0 {
            low = u;
        } else {
            high = u;
        }
        let dx = quadratic_bezier_derivative(0.0, safe_cx, 1.0, u);
        if dx.abs() > 1e-6 {
            let candidate = u - err / dx;
            if candidate > low && candidate < high {
                u = candidate;
                continue;
            }
        }
        u = 0.5 * (low + high);
    }
    quadratic_bezier_point(0.0, cy, 1.0, u)
}

pub fn cubic_bezier_point(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    let u2 = u * u;
    let t2 = t * t;
    u2 * u * p0 + 3.0 * u2 * t * p1 + 3.0 * u * t2 * p2 + t2 * t * p3
}

pub fn cubic_bezier_derivative(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * (p1 - p0) + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (p3 - p2)
}

pub fn cubic_bezier_eval_y_for_x(x1: f64, y1: f64, x2: f64, y2: f64, target_x: f64) -> f64 {
    let x = target_x.clamp(0.0, 1.0);
    let safe_x1 = x1.clamp(0.0, 1.0);
    let safe_x2 = x2.clamp(0.0, 1.0);
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    let mut u = x;
    for _ in 0..MAX_BEZIER_ITERS {
        let cur_x = cubic_bezier_point(0.0, safe_x1, safe_x2, 1.0, u);
        let err = cur_x - x;
        if err.abs() < BEZIER_SOLVE_EPS {
            break;
        }
        if err < 0.0 {
            low = u;
        } else {
            high = u;
        }
        let dx = cubic_bezier_derivative(0.0, safe_x1, safe_x2, 1.0, u);
        if dx.abs() > 1e-6 {
            let candidate = u - err / dx;
            if candidate > low && candidate < high {
                u = candidate;
                continue;
            }
        }
        u = 0.5 * (low + high);
    }
    cubic_bezier_point(0.0, y1, y2, 1.0, u)
}

pub fn normalize_tick_from_ppq(raw_tick: u64, source_ppq: u32) -> Result<u64, CcLaneError> {
    scale_tick_between_ppq(raw_tick, source_ppq, DEFAULT_PPQ as u32)
}

pub fn scale_tick_between_ppq(tick: u64, from_ppq: u32, to_ppq: u32) -> Result<u64, CcLaneError> {
    if from_ppq == 0 || from_ppq > 9_600 {
        return Err(CcLaneError::UnsupportedLegacyPpq { ppq: from_ppq });
    }
    if to_ppq == 0 || to_ppq > 9_600 {
        return Err(CcLaneError::UnsupportedLegacyPpq { ppq: to_ppq });
    }
    if from_ppq == to_ppq {
        return Ok(tick);
    }
    let numerator = u128::from(tick) * u128::from(to_ppq);
    let denom = u128::from(from_ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| CcLaneError::TickOverflow { raw_tick: tick })
}

#[derive(Clone, Debug, PartialEq)]
pub struct CcNode {
    pub node_id: u64,
    pub tick: u64,
    pub value: CcValue,
    pub outgoing_curve: CurveShape,
    pub locked: bool,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CcRawEvent {
    pub tick: u64,
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
    pub source_node_id: Option<u64>,
    pub priority: CcEventPriority,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CcPairedEvent {
    pub tick: u64,
    pub key: CcLaneKey,
    pub value: CcValue,
    pub priority: CcEventPriority,
    pub is_endpoint: bool,
    pub is_corner: bool,
}

impl CcPairedEvent {
    pub fn to_raw_events(self, emit_lsb_before_msb: bool) -> Vec<CcRawEvent> {
        let (msb, lsb) = self.value.to_msb_lsb();
        let msb_ev = CcRawEvent {
            tick: self.tick,
            channel: self.key.channel(),
            cc: self.key.cc_msb(),
            value: msb,
            source_node_id: None,
            priority: self.priority,
        };
        match self.key.lsb_cc() {
            Some(lsb_cc) => {
                let lsb_ev = CcRawEvent {
                    tick: self.tick,
                    channel: self.key.channel(),
                    cc: lsb_cc,
                    value: lsb,
                    source_node_id: None,
                    priority: self.priority,
                };
                if emit_lsb_before_msb {
                    vec![lsb_ev, msb_ev]
                } else {
                    vec![msb_ev, lsb_ev]
                }
            }
            None => vec![msb_ev],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledCcLaneLut {
    pub key: CcLaneKey,
    pub start_tick: u64,
    pub end_tick: u64,
    pub default_value: f32,
    pub samples: [f32; COMPILED_LUT_POINTS],
    pub active: bool,
}

impl CompiledCcLaneLut {
    pub fn sample_normalized(&self, t_norm: f32) -> f32 {
        if !self.active {
            return self.default_value;
        }
        let clamped = if t_norm.is_finite() {
            t_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let scaled = clamped * ((COMPILED_LUT_POINTS - 1) as f32);
        let base_idx = scaled as usize;
        let next_idx = (base_idx + 1).min(COMPILED_LUT_POINTS - 1);
        let frac = scaled - (base_idx as f32);
        let a = self.samples[base_idx];
        let b = self.samples[next_idx];
        a + (b - a) * frac
    }

    pub fn sample_at_tick(&self, tick: u64) -> f32 {
        if !self.active || self.end_tick <= self.start_tick {
            return self.default_value;
        }
        if tick <= self.start_tick {
            return self.samples[0];
        }
        if tick >= self.end_tick {
            return self.samples[COMPILED_LUT_POINTS - 1];
        }
        let span = (self.end_tick - self.start_tick) as f64;
        let t = ((tick - self.start_tick) as f64 / span) as f32;
        self.sample_normalized(t)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CcAutomationLane {
    key: CcLaneKey,
    default_value: CcValue,
    nodes: BTreeMap<u64, CcNode>,
    next_node_id: u64,
    muted: bool,
    bypassed: bool,
}

impl CcAutomationLane {
    pub fn new(key: CcLaneKey) -> Self {
        Self {
            key,
            default_value: key.default_center_value(),
            nodes: BTreeMap::new(),
            next_node_id: 1,
            muted: false,
            bypassed: false,
        }
    }

    pub fn with_default_value(key: CcLaneKey, default_value: CcValue) -> Result<Self, CcLaneError> {
        if default_value.resolution() != key.resolution() {
            return Err(CcLaneError::ResolutionMismatch {
                expected: key.resolution(),
                actual: default_value.resolution(),
            });
        }
        Ok(Self {
            key,
            default_value,
            nodes: BTreeMap::new(),
            next_node_id: 1,
            muted: false,
            bypassed: false,
        })
    }

    pub fn key(&self) -> CcLaneKey {
        self.key
    }

    pub fn default_value(&self) -> CcValue {
        self.default_value
    }

    pub fn set_default_value(&mut self, value: CcValue) -> Result<(), CcLaneError> {
        if value.resolution() != self.key.resolution() {
            return Err(CcLaneError::ResolutionMismatch {
                expected: self.key.resolution(),
                actual: value.resolution(),
            });
        }
        self.default_value = value;
        Ok(())
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    pub fn first_node(&self) -> Option<&CcNode> {
        self.nodes.values().next()
    }

    pub fn last_node(&self) -> Option<&CcNode> {
        self.nodes.values().next_back()
    }

    pub fn node_at_tick(&self, tick: u64) -> Option<&CcNode> {
        self.nodes.get(&tick)
    }

    pub fn find_node_by_id(&self, node_id: u64) -> Option<&CcNode> {
        self.nodes.values().find(|n| n.node_id == node_id)
    }

    pub fn all_nodes(&self) -> Vec<&CcNode> {
        self.nodes.values().collect()
    }

    pub fn nodes_in_range(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Vec<&CcNode>, CcLaneError> {
        if start_tick > end_tick {
            return Err(CcLaneError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(self
            .nodes
            .range(start_tick..=end_tick)
            .map(|(_, n)| n)
            .collect())
    }

    pub fn insert_node(
        &mut self,
        tick: u64,
        value: CcValue,
        outgoing_curve: CurveShape,
    ) -> Result<u64, CcLaneError> {
        outgoing_curve.validate()?;
        if value.resolution() != self.key.resolution() {
            return Err(CcLaneError::ResolutionMismatch {
                expected: self.key.resolution(),
                actual: value.resolution(),
            });
        }
        if self.nodes.contains_key(&tick) {
            return Err(CcLaneError::DuplicateTick { tick });
        }
        if self.nodes.len() >= MAX_NODES_PER_LANE {
            return Err(CcLaneError::NodeLimitExceeded {
                current: self.nodes.len(),
                limit: MAX_NODES_PER_LANE,
            });
        }
        let id = self.next_node_id;
        self.next_node_id = self.next_node_id.saturating_add(1);
        self.nodes.insert(
            tick,
            CcNode {
                node_id: id,
                tick,
                value,
                outgoing_curve,
                locked: false,
                selected: false,
            },
        );
        Ok(id)
    }

    pub fn upsert_node(
        &mut self,
        tick: u64,
        value: CcValue,
        outgoing_curve: CurveShape,
    ) -> Result<u64, CcLaneError> {
        outgoing_curve.validate()?;
        if value.resolution() != self.key.resolution() {
            return Err(CcLaneError::ResolutionMismatch {
                expected: self.key.resolution(),
                actual: value.resolution(),
            });
        }
        if let Some(existing) = self.nodes.get_mut(&tick) {
            existing.value = value;
            existing.outgoing_curve = outgoing_curve;
            return Ok(existing.node_id);
        }
        self.insert_node(tick, value, outgoing_curve)
    }

    pub fn remove_node_at_tick(&mut self, tick: u64) -> Result<CcNode, CcLaneError> {
        self.nodes
            .remove(&tick)
            .ok_or(CcLaneError::TickNotFound { tick })
    }

    pub fn remove_node_by_id(&mut self, node_id: u64) -> Result<CcNode, CcLaneError> {
        let target_tick = self
            .nodes
            .iter()
            .find(|(_, n)| n.node_id == node_id)
            .map(|(&t, _)| t)
            .ok_or(CcLaneError::NodeNotFound { node_id })?;
        self.nodes
            .remove(&target_tick)
            .ok_or(CcLaneError::NodeNotFound { node_id })
    }

    pub fn move_node(&mut self, node_id: u64, new_tick: u64) -> Result<(), CcLaneError> {
        let old_tick = self
            .nodes
            .iter()
            .find(|(_, n)| n.node_id == node_id)
            .map(|(&t, _)| t)
            .ok_or(CcLaneError::NodeNotFound { node_id })?;
        if old_tick == new_tick {
            return Ok(());
        }
        if self.nodes.contains_key(&new_tick) {
            return Err(CcLaneError::DuplicateTick { tick: new_tick });
        }
        if let Some(mut node) = self.nodes.remove(&old_tick) {
            node.tick = new_tick;
            self.nodes.insert(new_tick, node);
        }
        Ok(())
    }

    pub fn set_node_curve(&mut self, node_id: u64, curve: CurveShape) -> Result<(), CcLaneError> {
        curve.validate()?;
        let node = self
            .nodes
            .values_mut()
            .find(|n| n.node_id == node_id)
            .ok_or(CcLaneError::NodeNotFound { node_id })?;
        node.outgoing_curve = curve;
        Ok(())
    }

    pub fn set_node_value(&mut self, node_id: u64, value: CcValue) -> Result<(), CcLaneError> {
        if value.resolution() != self.key.resolution() {
            return Err(CcLaneError::ResolutionMismatch {
                expected: self.key.resolution(),
                actual: value.resolution(),
            });
        }
        let node = self
            .nodes
            .values_mut()
            .find(|n| n.node_id == node_id)
            .ok_or(CcLaneError::NodeNotFound { node_id })?;
        node.value = value;
        Ok(())
    }

    pub fn set_selection_in_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        selected: bool,
    ) -> Result<usize, CcLaneError> {
        if start_tick > end_tick {
            return Err(CcLaneError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let mut count = 0usize;
        for (_, node) in self.nodes.range_mut(start_tick..=end_tick) {
            node.selected = selected;
            count += 1;
        }
        Ok(count)
    }

    pub fn clear_selection(&mut self) {
        for node in self.nodes.values_mut() {
            node.selected = false;
        }
    }

    pub fn scale_values_in_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        factor: f64,
        pivot_norm: f64,
    ) -> Result<usize, CcLaneError> {
        if start_tick > end_tick {
            return Err(CcLaneError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if !factor.is_finite() {
            return Err(CcLaneError::InvalidCurveParameter {
                param_name: "factor",
                value: factor,
            });
        }
        if !pivot_norm.is_finite() || !(0.0..=1.0).contains(&pivot_norm) {
            return Err(CcLaneError::InvalidNormalizedValue { value: pivot_norm });
        }
        let mut touched = 0usize;
        for (_, node) in self.nodes.range_mut(start_tick..=end_tick) {
            if node.locked {
                continue;
            }
            let scaled = pivot_norm + (node.value.to_normalized() - pivot_norm) * factor;
            node.value = CcValue::from_normalized_clamped(scaled, self.key.resolution());
            touched += 1;
        }
        Ok(touched)
    }

    pub fn invert_values_in_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<usize, CcLaneError> {
        self.scale_values_in_range(start_tick, end_tick, -1.0, 0.5)
    }

    pub fn shift_ticks(&mut self, delta: i64) -> usize {
        let mut moved = BTreeMap::new();
        let mut count = 0usize;
        let entries: Vec<CcNode> = self.nodes.values().cloned().collect();
        for mut node in entries {
            let shifted = if delta >= 0 {
                node.tick.saturating_add(delta as u64)
            } else {
                node.tick.saturating_sub(delta.unsigned_abs())
            };
            if shifted != node.tick {
                count += 1;
            }
            node.tick = shifted;
            moved.insert(shifted, node);
        }
        self.nodes = moved;
        count
    }

    pub fn evaluate_normalized(&self, tick: u64) -> f64 {
        if self.bypassed || self.nodes.is_empty() {
            return self.default_value.to_normalized();
        }
        let prev = self.nodes.range(..=tick).next_back().map(|(_, n)| n);
        let next = self
            .nodes
            .range((tick.saturating_add(1))..)
            .next()
            .map(|(_, n)| n);
        match (prev, next) {
            (None, Some(first)) => first.value.to_normalized(),
            (Some(last), None) => last.value.to_normalized(),
            (Some(a), Some(b)) => {
                if tick <= a.tick || b.tick <= a.tick {
                    return a.value.to_normalized();
                }
                if a.outgoing_curve.is_step() {
                    return a.value.to_normalized();
                }
                let span = (b.tick - a.tick) as f64;
                let t = ((tick - a.tick) as f64 / span).clamp(0.0, 1.0);
                let shaped = a.outgoing_curve.evaluate(t);
                let v0 = a.value.to_normalized();
                let v1 = b.value.to_normalized();
                (v0 + (v1 - v0) * shaped).clamp(0.0, 1.0)
            }
            (None, None) => self.default_value.to_normalized(),
        }
    }

    pub fn evaluate_value(&self, tick: u64) -> CcValue {
        if let Some(exact) = self.nodes.get(&tick) {
            if !self.bypassed {
                return exact.value;
            }
        }
        CcValue::from_normalized_clamped(self.evaluate_normalized(tick), self.key.resolution())
    }

    pub fn evaluate_range_events(
        &self,
        start_tick: u64,
        end_tick: u64,
        step_ticks: u64,
    ) -> Result<Vec<CcPairedEvent>, CcLaneError> {
        if start_tick > end_tick {
            return Err(CcLaneError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if step_ticks == 0 {
            return Err(CcLaneError::InvalidStepTicks { step_ticks });
        }
        if self.muted {
            return Ok(Vec::new());
        }
        let mut tick_set = BTreeSet::new();
        tick_set.insert(start_tick);
        tick_set.insert(end_tick);
        let mut cursor = start_tick;
        while cursor < end_tick {
            tick_set.insert(cursor);
            let next = cursor.saturating_add(step_ticks);
            if next <= cursor {
                break;
            }
            cursor = next;
        }
        for (&node_tick, node) in self.nodes.range(start_tick..=end_tick) {
            tick_set.insert(node_tick);
            if node.outgoing_curve.is_step() && node_tick > start_tick {
                tick_set.insert(node_tick.saturating_sub(1));
            }
        }
        let priority = self.key.default_priority();
        let last_idx = tick_set.len().saturating_sub(1);
        let mut out = Vec::with_capacity(tick_set.len());
        for (idx, t) in tick_set.into_iter().enumerate() {
            let val = self.evaluate_value(t);
            let is_corner = self.nodes.contains_key(&t);
            out.push(CcPairedEvent {
                tick: t,
                key: self.key,
                value: val,
                priority,
                is_endpoint: idx == 0 || idx == last_idx,
                is_corner,
            });
        }
        Ok(out)
    }

    pub fn compile_lut_for_range(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<CompiledCcLaneLut, CcLaneError> {
        if start_tick > end_tick {
            return Err(CcLaneError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let default_f32 = self.default_value.to_normalized() as f32;
        if self.muted || self.bypassed || self.nodes.is_empty() {
            return Ok(CompiledCcLaneLut {
                key: self.key,
                start_tick,
                end_tick,
                default_value: default_f32,
                samples: [default_f32; COMPILED_LUT_POINTS],
                active: false,
            });
        }
        let mut samples = [default_f32; COMPILED_LUT_POINTS];
        let span = (end_tick - start_tick) as f64;
        for (idx, slot) in samples.iter_mut().enumerate() {
            let frac = idx as f64 / (COMPILED_LUT_POINTS - 1) as f64;
            let tick = start_tick.saturating_add((span * frac).round() as u64);
            *slot = self.evaluate_normalized(tick) as f32;
        }
        Ok(CompiledCcLaneLut {
            key: self.key,
            start_tick,
            end_tick,
            default_value: default_f32,
            samples,
            active: true,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RampSpec {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: CcValue,
    pub end_value: CcValue,
    pub curve: CurveShape,
    pub step_ticks: u64,
}

pub fn build_ramp_events(
    key: CcLaneKey,
    spec: &RampSpec,
) -> Result<Vec<CcPairedEvent>, CcLaneError> {
    if spec.start_tick > spec.end_tick {
        return Err(CcLaneError::InvalidTickRange {
            start_tick: spec.start_tick,
            end_tick: spec.end_tick,
        });
    }
    if spec.step_ticks == 0 {
        return Err(CcLaneError::InvalidStepTicks {
            step_ticks: spec.step_ticks,
        });
    }
    if spec.start_value.resolution() != key.resolution() {
        return Err(CcLaneError::ResolutionMismatch {
            expected: key.resolution(),
            actual: spec.start_value.resolution(),
        });
    }
    if spec.end_value.resolution() != key.resolution() {
        return Err(CcLaneError::ResolutionMismatch {
            expected: key.resolution(),
            actual: spec.end_value.resolution(),
        });
    }
    spec.curve.validate()?;
    let mut lane = CcAutomationLane::new(key);
    lane.insert_node(spec.start_tick, spec.start_value, spec.curve)?;
    if spec.end_tick > spec.start_tick {
        lane.insert_node(spec.end_tick, spec.end_value, CurveShape::Linear)?;
    }
    lane.evaluate_range_events(spec.start_tick, spec.end_tick, spec.step_ticks)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThinningConfig {
    pub epsilon_norm: f64,
    pub time_weight: f64,
    pub preserve_endpoints: bool,
    pub preserve_extrema: bool,
    pub preserve_step_corners: bool,
    pub corner_jump_threshold_norm: f64,
    pub deduplicate_identical_values: bool,
    pub max_gap_ticks: Option<u64>,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self {
            epsilon_norm: 0.004,
            time_weight: 0.05,
            preserve_endpoints: true,
            preserve_extrema: true,
            preserve_step_corners: true,
            corner_jump_threshold_norm: 0.15,
            deduplicate_identical_values: true,
            max_gap_ticks: None,
        }
    }
}

impl ThinningConfig {
    pub fn validate(&self) -> Result<(), CcLaneError> {
        if !self.epsilon_norm.is_finite() || self.epsilon_norm < 0.0 {
            return Err(CcLaneError::InvalidTolerance {
                epsilon: self.epsilon_norm,
            });
        }
        if !self.time_weight.is_finite() || self.time_weight < 0.0 {
            return Err(CcLaneError::InvalidCurveParameter {
                param_name: "time_weight",
                value: self.time_weight,
            });
        }
        if !self.corner_jump_threshold_norm.is_finite()
            || !(0.0..=1.0).contains(&self.corner_jump_threshold_norm)
        {
            return Err(CcLaneError::InvalidNormalizedValue {
                value: self.corner_jump_threshold_norm,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThinningStats {
    pub input_count: usize,
    pub output_count: usize,
    pub removed_duplicates: usize,
    pub removed_dp: usize,
    pub preserved_extrema: usize,
    pub preserved_corners: usize,
    pub inserted_gap_anchors: usize,
    pub max_error_norm: f64,
    pub mean_error_norm: f64,
    pub reduction_ratio: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThinningResult {
    pub events: Vec<CcPairedEvent>,
    pub stats: ThinningStats,
}

pub fn compute_perpendicular_distance(
    point: &CcPairedEvent,
    line_start: &CcPairedEvent,
    line_end: &CcPairedEvent,
    span_ticks: f64,
    time_weight: f64,
) -> f64 {
    let safe_span = if span_ticks > 1e-12 { span_ticks } else { 1.0 };
    let px = (point.tick.saturating_sub(line_start.tick) as f64 / safe_span) * time_weight;
    let py = point.value.to_normalized();
    let ax = 0.0_f64;
    let ay = line_start.value.to_normalized();
    let bx = (line_end.tick.saturating_sub(line_start.tick) as f64 / safe_span) * time_weight;
    let by = line_end.value.to_normalized();
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-18 {
        return (py - ay).abs();
    }
    let numerator = (dy * (px - ax) - dx * (py - ay)).abs();
    numerator / len_sq.sqrt()
}

pub fn detect_local_extrema(events: &[CcPairedEvent]) -> Vec<usize> {
    if events.len() < 3 {
        return Vec::new();
    }
    let mut indices = Vec::new();
    for i in 1..(events.len() - 1) {
        let prev = events[i - 1].value.to_normalized();
        let curr = events[i].value.to_normalized();
        let next = events[i + 1].value.to_normalized();
        let is_peak = curr > prev && curr >= next && (curr - prev).max(curr - next) > 1e-9;
        let is_valley = curr < prev && curr <= next && (prev - curr).max(next - curr) > 1e-9;
        if is_peak || is_valley {
            indices.push(i);
        }
    }
    indices
}

pub fn detect_step_corners(events: &[CcPairedEvent], jump_threshold_norm: f64) -> Vec<usize> {
    if events.len() < 2 {
        return Vec::new();
    }
    let mut indices = Vec::new();
    for i in 1..events.len() {
        let diff = events[i].value.abs_diff_normalized(events[i - 1].value);
        if diff >= jump_threshold_norm {
            indices.push(i - 1);
            indices.push(i);
        }
    }
    indices.sort_unstable();
    indices.dedup();
    indices
}

pub fn compute_thinning_error_metrics(
    original: &[CcPairedEvent],
    thinned: &[CcPairedEvent],
) -> (f64, f64) {
    if original.is_empty() || thinned.is_empty() {
        return (0.0, 0.0);
    }
    let mut max_err = 0.0_f64;
    let mut sum_err = 0.0_f64;
    let mut right_idx = 0usize;
    for orig in original {
        while right_idx + 1 < thinned.len() && thinned[right_idx].tick < orig.tick {
            right_idx += 1;
        }
        let approx = if thinned[right_idx].tick == orig.tick || right_idx == 0 {
            thinned[right_idx].value.to_normalized()
        } else {
            let a = &thinned[right_idx - 1];
            let b = &thinned[right_idx];
            if b.tick <= a.tick {
                b.value.to_normalized()
            } else {
                let t = (orig.tick.saturating_sub(a.tick) as f64) / ((b.tick - a.tick) as f64);
                let va = a.value.to_normalized();
                let vb = b.value.to_normalized();
                va + (vb - va) * t.clamp(0.0, 1.0)
            }
        };
        let err = (orig.value.to_normalized() - approx).abs();
        if err > max_err {
            max_err = err;
        }
        sum_err += err;
    }
    (max_err, sum_err / original.len() as f64)
}

pub fn thin_cc_events(
    events: &[CcPairedEvent],
    config: &ThinningConfig,
) -> Result<ThinningResult, CcLaneError> {
    config.validate()?;
    let input_count = events.len();
    if input_count <= 2 {
        return Ok(ThinningResult {
            events: events.to_vec(),
            stats: ThinningStats {
                input_count,
                output_count: input_count,
                removed_duplicates: 0,
                removed_dp: 0,
                preserved_extrema: 0,
                preserved_corners: 0,
                inserted_gap_anchors: 0,
                max_error_norm: 0.0,
                mean_error_norm: 0.0,
                reduction_ratio: 0.0,
            },
        });
    }

    let mut working = events.to_vec();
    working.sort_by_key(|ev| ev.tick);

    let mut removed_duplicates = 0usize;
    let mut deduped = Vec::with_capacity(working.len());
    let mut last_retained_tick = working[0].tick;
    for (idx, ev) in working.iter().enumerate() {
        let is_first = idx == 0;
        let is_last = idx + 1 == working.len();
        let needs_gap_anchor = match config.max_gap_ticks {
            Some(max_gap) if max_gap > 0 => ev.tick.saturating_sub(last_retained_tick) >= max_gap,
            _ => false,
        };
        if config.deduplicate_identical_values
            && !is_first
            && !is_last
            && !ev.is_corner
            && !needs_gap_anchor
        {
            let prev = working[idx - 1].value;
            let next = working[idx + 1].value;
            if ev.value == prev && ev.value == next {
                removed_duplicates += 1;
                continue;
            }
        }
        last_retained_tick = ev.tick;
        deduped.push(*ev);
    }

    let len = deduped.len();
    if len <= 2 {
        let (max_error_norm, mean_error_norm) = compute_thinning_error_metrics(events, &deduped);
        let ratio = if input_count > 0 {
            1.0 - (len as f64 / input_count as f64)
        } else {
            0.0
        };
        return Ok(ThinningResult {
            events: deduped,
            stats: ThinningStats {
                input_count,
                output_count: len,
                removed_duplicates,
                removed_dp: 0,
                preserved_extrema: 0,
                preserved_corners: 0,
                inserted_gap_anchors: 0,
                max_error_norm,
                mean_error_norm,
                reduction_ratio: ratio,
            },
        });
    }

    let mut keep = vec![false; len];
    if config.preserve_endpoints {
        keep[0] = true;
        keep[len - 1] = true;
    }

    let mut preserved_extrema = 0usize;
    if config.preserve_extrema {
        for idx in detect_local_extrema(&deduped) {
            if !keep[idx] {
                keep[idx] = true;
                preserved_extrema += 1;
            }
        }
    }

    let mut preserved_corners = 0usize;
    if config.preserve_step_corners {
        for idx in detect_step_corners(&deduped, config.corner_jump_threshold_norm) {
            if !keep[idx] {
                keep[idx] = true;
                preserved_corners += 1;
            }
        }
    }
    for (idx, ev) in deduped.iter().enumerate() {
        if ev.is_corner && !keep[idx] {
            keep[idx] = true;
            preserved_corners += 1;
        }
    }

    let span_ticks = deduped[len - 1].tick.saturating_sub(deduped[0].tick) as f64;
    let mut stack = vec![(0usize, len - 1)];
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let mut max_dist = -1.0_f64;
        let mut split_idx = start;
        for i in (start + 1)..end {
            let d = compute_perpendicular_distance(
                &deduped[i],
                &deduped[start],
                &deduped[end],
                span_ticks,
                config.time_weight,
            );
            if d > max_dist {
                max_dist = d;
                split_idx = i;
            }
        }
        if max_dist > config.epsilon_norm {
            keep[split_idx] = true;
            stack.push((start, split_idx));
            stack.push((split_idx, end));
        }
    }

    let mut inserted_gap_anchors = 0usize;
    if let Some(max_gap) = config.max_gap_ticks {
        if max_gap > 0 {
            let mut last_kept_idx = 0usize;
            for i in 1..len {
                if keep[i] {
                    last_kept_idx = i;
                } else if deduped[i].tick.saturating_sub(deduped[last_kept_idx].tick) >= max_gap {
                    keep[i] = true;
                    last_kept_idx = i;
                    inserted_gap_anchors += 1;
                }
            }
        }
    }

    let mut thinned = Vec::with_capacity(len);
    for (idx, ev) in deduped.iter().enumerate() {
        if keep[idx] {
            thinned.push(*ev);
        }
    }
    let output_count = thinned.len();
    let removed_dp = len.saturating_sub(output_count);
    let (max_error_norm, mean_error_norm) = compute_thinning_error_metrics(events, &thinned);
    let reduction_ratio = 1.0 - (output_count as f64 / input_count as f64);

    Ok(ThinningResult {
        events: thinned,
        stats: ThinningStats {
            input_count,
            output_count,
            removed_duplicates,
            removed_dp,
            preserved_extrema,
            preserved_corners,
            inserted_gap_anchors,
            max_error_norm,
            mean_error_norm,
            reduction_ratio,
        },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChasePolicy {
    pub chase_continuous: bool,
    pub chase_switches: bool,
    pub chase_sustain_pedal: bool,
    pub emit_lsb_before_msb: bool,
    pub dedup_unchanged: bool,
    pub reset_absent_to_default: bool,
    pub ignore_muted_lanes: bool,
}

impl Default for ChasePolicy {
    fn default() -> Self {
        Self {
            chase_continuous: true,
            chase_switches: true,
            chase_sustain_pedal: true,
            emit_lsb_before_msb: false,
            dedup_unchanged: true,
            reset_absent_to_default: false,
            ignore_muted_lanes: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseSnapshot {
    pub tick: u64,
    pub values: BTreeMap<CcLaneKey, CcValue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseReport {
    pub target_tick: u64,
    pub paired_events: Vec<CcPairedEvent>,
    pub emitted_events: Vec<CcRawEvent>,
    pub skipped_unchanged: usize,
    pub reset_count: usize,
    pub muted_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CcLaneRack {
    lanes: BTreeMap<CcLaneKey, CcAutomationLane>,
    last_sent: BTreeMap<CcLaneKey, CcValue>,
    history: Vec<ChaseSnapshot>,
}

impl Default for CcLaneRack {
    fn default() -> Self {
        Self::new()
    }
}

impl CcLaneRack {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
            last_sent: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn lane_keys(&self) -> Vec<CcLaneKey> {
        self.lanes.keys().copied().collect()
    }

    pub fn add_lane(&mut self, lane: CcAutomationLane) {
        self.lanes.insert(lane.key(), lane);
    }

    pub fn remove_lane(&mut self, key: &CcLaneKey) -> Option<CcAutomationLane> {
        self.last_sent.remove(key);
        self.lanes.remove(key)
    }

    pub fn lane(&self, key: &CcLaneKey) -> Option<&CcAutomationLane> {
        self.lanes.get(key)
    }

    pub fn lane_mut(&mut self, key: &CcLaneKey) -> Option<&mut CcAutomationLane> {
        self.lanes.get_mut(key)
    }

    pub fn last_sent_value(&self, key: &CcLaneKey) -> Option<CcValue> {
        self.last_sent.get(key).copied()
    }

    pub fn history(&self) -> &[ChaseSnapshot] {
        &self.history
    }

    pub fn record_snapshot(&mut self, snapshot: ChaseSnapshot) {
        if self.history.len() >= MAX_HISTORY_SNAPSHOTS {
            self.history.remove(0);
        }
        self.history.push(snapshot);
    }

    fn should_chase_lane(key: CcLaneKey, policy: &ChasePolicy) -> bool {
        if key.is_sustain_pedal() {
            return policy.chase_sustain_pedal;
        }
        match key.category() {
            CcCategory::Switch => policy.chase_switches,
            CcCategory::ChannelMode => false,
            _ => policy.chase_continuous,
        }
    }

    pub fn snapshot_at_tick(&self, tick: u64, policy: &ChasePolicy) -> ChaseSnapshot {
        let mut values = BTreeMap::new();
        for (&key, lane) in &self.lanes {
            if policy.ignore_muted_lanes && lane.is_muted() {
                continue;
            }
            if !Self::should_chase_lane(key, policy) {
                continue;
            }
            if lane.is_empty() && !policy.reset_absent_to_default {
                continue;
            }
            values.insert(key, lane.evaluate_value(tick));
        }
        ChaseSnapshot { tick, values }
    }

    pub fn chase_to_tick(&self, target_tick: u64, policy: &ChasePolicy) -> ChaseReport {
        let mut paired_events = Vec::new();
        let mut emitted_events = Vec::new();
        let mut skipped_unchanged = 0usize;
        let mut reset_count = 0usize;
        let mut muted_count = 0usize;

        for (&key, lane) in &self.lanes {
            if policy.ignore_muted_lanes && lane.is_muted() {
                muted_count += 1;
                continue;
            }
            if !Self::should_chase_lane(key, policy) {
                continue;
            }
            let target_value = if lane.is_empty() {
                if !policy.reset_absent_to_default {
                    continue;
                }
                reset_count += 1;
                lane.default_value()
            } else {
                lane.evaluate_value(target_tick)
            };
            if policy.dedup_unchanged && self.last_sent.get(&key) == Some(&target_value) {
                skipped_unchanged += 1;
                continue;
            }
            let paired = CcPairedEvent {
                tick: target_tick,
                key,
                value: target_value,
                priority: key.default_priority(),
                is_endpoint: true,
                is_corner: true,
            };
            emitted_events.extend(paired.to_raw_events(policy.emit_lsb_before_msb));
            paired_events.push(paired);
        }

        ChaseReport {
            target_tick,
            paired_events,
            emitted_events,
            skipped_unchanged,
            reset_count,
            muted_count,
        }
    }

    pub fn chase_diff_and_commit(&mut self, target_tick: u64, policy: &ChasePolicy) -> ChaseReport {
        let report = self.chase_to_tick(target_tick, policy);
        for ev in &report.paired_events {
            self.last_sent.insert(ev.key, ev.value);
        }
        let snapshot = self.snapshot_at_tick(target_tick, policy);
        self.record_snapshot(snapshot);
        report
    }

    pub fn apply_reset_all_controllers(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<Vec<CcRawEvent>, CcLaneError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(CcLaneError::InvalidChannel { channel });
        }
        let mut events = Vec::new();
        events.push(CcRawEvent {
            tick,
            channel,
            cc: 121,
            value: 0,
            source_node_id: None,
            priority: CcEventPriority::Critical,
        });
        let keys: Vec<CcLaneKey> = self
            .lanes
            .keys()
            .copied()
            .filter(|k| k.channel() == channel)
            .collect();
        for key in keys {
            if let Some(lane) = self.lanes.get(&key) {
                let default_val = lane.default_value();
                self.last_sent.insert(key, default_val);
            }
        }
        Ok(events)
    }

    pub fn export_all_raw_events(
        &self,
        start_tick: u64,
        end_tick: u64,
        step_ticks: u64,
        thinning: Option<&ThinningConfig>,
        emit_lsb_before_msb: bool,
    ) -> Result<Vec<CcRawEvent>, CcLaneError> {
        let mut all_raw = Vec::new();
        for lane in self.lanes.values() {
            let dense = lane.evaluate_range_events(start_tick, end_tick, step_ticks)?;
            let selected = match thinning {
                Some(cfg) => thin_cc_events(&dense, cfg)?.events,
                None => dense,
            };
            for paired in selected {
                all_raw.extend(paired.to_raw_events(emit_lsb_before_msb));
            }
        }
        all_raw.sort_by_key(|ev| (ev.tick, ev.channel, ev.cc));
        Ok(all_raw)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub window_duration_us: u64,
    pub max_events_per_window_global: u32,
    pub max_events_per_window_per_channel: u32,
    pub max_bytes_per_sec: u64,
    pub min_spacing_ticks_same_lane: u64,
    pub coalesce_pending_same_lane: bool,
    pub bypass_critical_events: bool,
    pub drop_duplicate_emitted_values: bool,
}

impl Default for ThrottleConfig {
    fn default() -> Self {
        Self {
            window_duration_us: DEFAULT_THROTTLE_WINDOW_US,
            max_events_per_window_global: DEFAULT_MAX_EVENTS_GLOBAL,
            max_events_per_window_per_channel: DEFAULT_MAX_EVENTS_CHANNEL,
            max_bytes_per_sec: MIDI_SERIAL_BYTES_PER_SEC,
            min_spacing_ticks_same_lane: 0,
            coalesce_pending_same_lane: true,
            bypass_critical_events: true,
            drop_duplicate_emitted_values: true,
        }
    }
}

impl ThrottleConfig {
    pub fn validate(&self) -> Result<(), CcLaneError> {
        if self.window_duration_us == 0 {
            return Err(CcLaneError::InvalidThrottleConfig {
                reason: "时间窗口长度必须大于 0 微秒",
            });
        }
        if self.max_events_per_window_global == 0 {
            return Err(CcLaneError::InvalidThrottleConfig {
                reason: "全局窗口最大事件数必须大于 0",
            });
        }
        if self.max_events_per_window_per_channel == 0 {
            return Err(CcLaneError::InvalidThrottleConfig {
                reason: "单通道窗口最大事件数必须大于 0",
            });
        }
        if self.max_bytes_per_sec == 0 {
            return Err(CcLaneError::InvalidThrottleConfig {
                reason: "最大带宽字节率必须大于 0",
            });
        }
        Ok(())
    }

    pub fn max_bytes_per_window(&self) -> u64 {
        let product = u128::from(self.max_bytes_per_sec) * u128::from(self.window_duration_us);
        let scaled = product / 1_000_000_u128;
        (scaled as u64).max(u64::from(STANDARD_CC_BYTES))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThrottleStats {
    pub total_submitted: usize,
    pub emitted_count: usize,
    pub bypassed_critical_count: usize,
    pub coalesced_count: usize,
    pub dropped_duplicate_count: usize,
    pub deferred_count: usize,
    pub peak_window_events: u32,
    pub peak_window_bytes: u64,
    pub total_bytes_emitted: u64,
    pub channel_emitted: BTreeMap<u8, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThrottledBatchOutput {
    pub emitted: Vec<CcRawEvent>,
    pub deferred: Vec<CcRawEvent>,
    pub stats: ThrottleStats,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CcThrottleScheduler {
    config: ThrottleConfig,
    stats: ThrottleStats,
    last_emitted_value: BTreeMap<(u8, u8), u8>,
    last_emitted_tick: BTreeMap<(u8, u8), u64>,
    pending_deferred: Vec<CcRawEvent>,
}

impl CcThrottleScheduler {
    pub fn new(config: ThrottleConfig) -> Result<Self, CcLaneError> {
        config.validate()?;
        Ok(Self {
            config,
            stats: ThrottleStats::default(),
            last_emitted_value: BTreeMap::new(),
            last_emitted_tick: BTreeMap::new(),
            pending_deferred: Vec::new(),
        })
    }

    pub fn config(&self) -> &ThrottleConfig {
        &self.config
    }

    pub fn stats(&self) -> &ThrottleStats {
        &self.stats
    }

    pub fn pending_count(&self) -> usize {
        self.pending_deferred.len()
    }

    pub fn reset(&mut self) {
        self.stats = ThrottleStats::default();
        self.last_emitted_value.clear();
        self.last_emitted_tick.clear();
        self.pending_deferred.clear();
    }

    pub fn estimate_wire_duration_us(&self, byte_count: u64) -> u64 {
        let numerator = u128::from(byte_count) * 1_000_000_u128;
        let denom = u128::from(self.config.max_bytes_per_sec);
        ((numerator + denom - 1) / denom) as u64
    }

    pub fn channel_utilization_ratio(&self, window_bytes: u64) -> f64 {
        let cap = self.config.max_bytes_per_window();
        if cap == 0 {
            return 0.0;
        }
        (window_bytes as f64 / cap as f64).min(10.0)
    }

    pub fn process_batch(&mut self, events: &[CcRawEvent]) -> ThrottledBatchOutput {
        let mut emitted = Vec::new();
        let mut deferred = Vec::new();
        let mut window_global_events = 0u32;
        let mut window_bytes = 0u64;
        let mut window_channel_events: BTreeMap<u8, u32> = BTreeMap::new();
        let mut deferred_slot_index: BTreeMap<(u8, u8), usize> = BTreeMap::new();
        let max_bytes = self.config.max_bytes_per_window();

        for ev in events {
            self.stats.total_submitted += 1;
            let key = (ev.channel, ev.cc);

            if self.config.bypass_critical_events && ev.priority.is_critical() {
                emitted.push(*ev);
                self.stats.emitted_count += 1;
                self.stats.bypassed_critical_count += 1;
                self.stats.total_bytes_emitted += u64::from(STANDARD_CC_BYTES);
                *self.stats.channel_emitted.entry(ev.channel).or_insert(0) += 1;
                self.last_emitted_value.insert(key, ev.value);
                self.last_emitted_tick.insert(key, ev.tick);
                continue;
            }

            if self.config.drop_duplicate_emitted_values
                && self.last_emitted_value.get(&key) == Some(&ev.value)
            {
                self.stats.dropped_duplicate_count += 1;
                continue;
            }

            let too_close = if self.config.min_spacing_ticks_same_lane > 0 {
                match self.last_emitted_tick.get(&key) {
                    Some(&last_tick) => {
                        ev.tick.saturating_sub(last_tick) < self.config.min_spacing_ticks_same_lane
                    }
                    None => false,
                }
            } else {
                false
            };

            let ch_count = window_channel_events.get(&ev.channel).copied().unwrap_or(0);
            let next_bytes = window_bytes.saturating_add(u64::from(STANDARD_CC_BYTES));
            let over_global = window_global_events >= self.config.max_events_per_window_global;
            let over_channel = ch_count >= self.config.max_events_per_window_per_channel;
            let over_bandwidth = next_bytes > max_bytes;

            if too_close || over_global || over_channel || over_bandwidth {
                if self.config.coalesce_pending_same_lane {
                    if let Some(&existing_idx) = deferred_slot_index.get(&key) {
                        deferred[existing_idx] = *ev;
                        self.stats.coalesced_count += 1;
                        continue;
                    }
                    let slot = deferred.len();
                    deferred.push(*ev);
                    deferred_slot_index.insert(key, slot);
                    self.stats.deferred_count += 1;
                } else {
                    deferred.push(*ev);
                    self.stats.deferred_count += 1;
                }
                continue;
            }

            emitted.push(*ev);
            window_global_events += 1;
            window_bytes = next_bytes;
            *window_channel_events.entry(ev.channel).or_insert(0) += 1;
            if window_global_events > self.stats.peak_window_events {
                self.stats.peak_window_events = window_global_events;
            }
            if window_bytes > self.stats.peak_window_bytes {
                self.stats.peak_window_bytes = window_bytes;
            }
            self.stats.emitted_count += 1;
            self.stats.total_bytes_emitted += u64::from(STANDARD_CC_BYTES);
            *self.stats.channel_emitted.entry(ev.channel).or_insert(0) += 1;
            self.last_emitted_value.insert(key, ev.value);
            self.last_emitted_tick.insert(key, ev.tick);
        }

        self.pending_deferred = deferred.clone();
        ThrottledBatchOutput {
            emitted,
            deferred,
            stats: self.stats.clone(),
        }
    }

    pub fn flush_deferred(&mut self) -> ThrottledBatchOutput {
        let queued = std::mem::take(&mut self.pending_deferred);
        self.process_batch(&queued)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PipelineConfig {
    pub step_ticks: u64,
    pub thinning: ThinningConfig,
    pub chase: ChasePolicy,
    pub throttle: ThrottleConfig,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            step_ticks: 24,
            thinning: ThinningConfig::default(),
            chase: ChasePolicy::default(),
            throttle: ThrottleConfig::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PipelineReport {
    pub chase_report: ChaseReport,
    pub raw_event_count: usize,
    pub thinned_event_count: usize,
    pub throttled_output: ThrottledBatchOutput,
}

pub fn run_lane_pipeline(
    rack: &mut CcLaneRack,
    start_tick: u64,
    end_tick: u64,
    config: &PipelineConfig,
) -> Result<PipelineReport, CcLaneError> {
    if start_tick > end_tick {
        return Err(CcLaneError::InvalidTickRange {
            start_tick,
            end_tick,
        });
    }
    config.thinning.validate()?;
    config.throttle.validate()?;

    let chase_report = rack.chase_diff_and_commit(start_tick, &config.chase);
    let mut raw_stream = chase_report.emitted_events.clone();
    let mut raw_event_count = 0usize;
    let mut thinned_event_count = 0usize;

    for key in rack.lane_keys() {
        if let Some(lane) = rack.lane(&key) {
            let dense = lane.evaluate_range_events(start_tick, end_tick, config.step_ticks)?;
            raw_event_count += dense.len();
            let thinned = thin_cc_events(&dense, &config.thinning)?;
            thinned_event_count += thinned.events.len();
            for paired in thinned.events {
                raw_stream.extend(paired.to_raw_events(config.chase.emit_lsb_before_msb));
            }
        }
    }

    raw_stream.sort_by_key(|ev| (ev.tick, ev.channel, ev.cc));
    let mut scheduler = CcThrottleScheduler::new(config.throttle.clone())?;
    let throttled_output = scheduler.process_batch(&raw_stream);

    Ok(PipelineReport {
        chase_report,
        raw_event_count,
        thinned_event_count,
        throttled_output,
    })
}

#[cfg(test)]
mod tests;
