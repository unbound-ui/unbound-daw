use std::error::Error;
use std::fmt;

pub const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
pub const DEFAULT_TOUCH_RETURN_MS: f64 = 150.0;
pub const DEFAULT_EPSILON: f64 = 1e-4;
pub const DEFAULT_RDP_TOLERANCE: f64 = 0.01;
pub const DEFAULT_MAX_PASS_POINTS: usize = 16_384;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum AutomationMode {
    Off,
    #[default]
    Read,
    Write,
    Touch,
    Latch,
    Trim,
}

impl AutomationMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Read => "读取",
            Self::Write => "覆写",
            Self::Touch => "轻触",
            Self::Latch => "锁定",
            Self::Trim => "微调",
        }
    }

    pub const fn allows_recording(self) -> bool {
        matches!(self, Self::Write | Self::Touch | Self::Latch | Self::Trim)
    }

    pub const fn follows_lane(self) -> bool {
        matches!(self, Self::Read | Self::Touch | Self::Latch | Self::Trim)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum AutomationWritePhase {
    #[default]
    Idle,
    Following,
    Touching,
    Returning,
    Latched,
    Overwriting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum AutomationPassState {
    #[default]
    Inactive,
    Recording,
    ReadyToCommit,
    Committed,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum AutomationCurveShape {
    Step,
    #[default]
    Linear,
    Exponential {
        tension: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TrimCombineMode {
    #[default]
    Additive,
    Multiplicative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationEvalSource {
    ManualOverride,
    AutomationLane,
    TrimmedLane,
    Macro,
    StaticParam,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationTargetRef {
    pub lane_id: u64,
    pub target_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationFsmConfig {
    pub touch_return_ms: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub epsilon: f64,
    pub rdp_tolerance: f64,
    pub max_pass_points: usize,
    pub fallback_mode_after_write: AutomationMode,
    pub trim_combine_mode: TrimCombineMode,
    pub sample_rate_hz: f64,
}

impl Default for AutomationFsmConfig {
    fn default() -> Self {
        Self {
            touch_return_ms: DEFAULT_TOUCH_RETURN_MS,
            min_value: 0.0,
            max_value: 1.0,
            epsilon: DEFAULT_EPSILON,
            rdp_tolerance: DEFAULT_RDP_TOLERANCE,
            max_pass_points: DEFAULT_MAX_PASS_POINTS,
            fallback_mode_after_write: AutomationMode::Touch,
            trim_combine_mode: TrimCombineMode::Additive,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        }
    }
}

impl AutomationFsmConfig {
    pub fn validate(&self) -> Result<(), AutomationFsmError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(AutomationFsmError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if !self.touch_return_ms.is_finite() || self.touch_return_ms < 0.0 {
            return Err(AutomationFsmError::InvalidTouchReturnMs(
                self.touch_return_ms,
            ));
        }
        if !self.epsilon.is_finite() || self.epsilon < 0.0 {
            return Err(AutomationFsmError::InvalidEpsilon(self.epsilon));
        }
        if !self.rdp_tolerance.is_finite() || self.rdp_tolerance < 0.0 {
            return Err(AutomationFsmError::InvalidRdpTolerance(self.rdp_tolerance));
        }
        if self.max_pass_points == 0 {
            return Err(AutomationFsmError::InvalidMaxPassPoints);
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(AutomationFsmError::InvalidSampleRate(self.sample_rate_hz));
        }
        if matches!(
            self.fallback_mode_after_write,
            AutomationMode::Write | AutomationMode::Off
        ) {
            return Err(AutomationFsmError::InvalidFallbackMode(
                self.fallback_mode_after_write,
            ));
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        (self.max_value - self.min_value).max(SUBNORMAL_FLUSH_THRESHOLD)
    }

    pub fn sanitize_value(&self, value: f64, fallback: f64) -> f64 {
        let base = if value.is_finite() {
            value
        } else if fallback.is_finite() {
            fallback
        } else {
            self.min_value
        };
        let flushed = if base.abs() < SUBNORMAL_FLUSH_THRESHOLD {
            0.0
        } else {
            base
        };
        flushed.clamp(self.min_value, self.max_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationRecordedPoint {
    pub tick: i64,
    pub value: f64,
    pub curve: AutomationCurveShape,
    pub touch_edge: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPassCommit {
    pub pass_id: u64,
    pub lane_id: u64,
    pub mode: AutomationMode,
    pub start_tick: i64,
    pub end_tick: i64,
    pub raw_point_count: usize,
    pub points: Vec<AutomationRecordedPoint>,
    pub is_trim: bool,
    pub dropped_points: usize,
    pub undo_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLaneSnapshot {
    pub lane_id: u64,
    pub target_key: String,
    pub mode: AutomationMode,
    pub armed: bool,
    pub override_active: bool,
    pub phase: AutomationWritePhase,
    pub pass_state: AutomationPassState,
    pub active_pass_id: Option<u64>,
    pub last_output_value: f64,
    pub trim_offset: f64,
    pub dropped_points: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationEvalInput {
    pub tick: i64,
    pub base_lane_value: Option<f64>,
    pub static_param_value: f64,
    pub macro_value: Option<f64>,
    pub mod_offset: f64,
    pub manual_override_value: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationEvalOutput {
    pub value: f64,
    pub source: AutomationEvalSource,
    pub wrote_point: bool,
    pub phase: AutomationWritePhase,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationFsmError {
    InvalidRange { min: f64, max: f64 },
    InvalidTouchReturnMs(f64),
    InvalidEpsilon(f64),
    InvalidRdpTolerance(f64),
    InvalidMaxPassPoints,
    InvalidSampleRate(f64),
    InvalidFallbackMode(AutomationMode),
    NonFiniteInput,
    LaneNotFound(u64),
    DuplicateLane(u64),
    TickOrderViolation { prev: i64, next: i64 },
}

impl fmt::Display for AutomationFsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { min, max } => {
                write!(f, "自动化值域无效：最小值 {min} 必须严格小于最大值 {max}")
            }
            Self::InvalidTouchReturnMs(ms) => {
                write!(f, "轻触回归时长无效：{ms} 毫秒必须为有限非负数")
            }
            Self::InvalidEpsilon(eps) => {
                write!(f, "变化阈值无效：{eps} 必须为有限非负数")
            }
            Self::InvalidRdpTolerance(tol) => {
                write!(f, "抽稀容差无效：{tol} 必须为有限非负数")
            }
            Self::InvalidMaxPassPoints => {
                write!(f, "单次录制最大点数必须大于零")
            }
            Self::InvalidSampleRate(sr) => {
                write!(f, "采样率无效：{sr} Hz 必须为有限正数")
            }
            Self::InvalidFallbackMode(mode) => {
                write!(
                    f,
                    "覆写结束后的回退模式无效：不允许回退至「{}」模式",
                    mode.label_zh()
                )
            }
            Self::NonFiniteInput => {
                write!(f, "检测到非有限数值输入，已拒绝执行")
            }
            Self::LaneNotFound(lane_id) => {
                write!(f, "未找到指定的自动化轨道：{lane_id}")
            }
            Self::DuplicateLane(lane_id) => {
                write!(f, "自动化轨道编号重复：{lane_id}")
            }
            Self::TickOrderViolation { prev, next } => {
                write!(f, "录制时间戳顺序错误：前一位置 {prev} 大于当前位置 {next}")
            }
        }
    }
}

impl Error for AutomationFsmError {}
