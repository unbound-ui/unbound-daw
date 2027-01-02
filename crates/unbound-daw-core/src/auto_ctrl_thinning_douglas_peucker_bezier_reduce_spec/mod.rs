use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningSpecError {
    EmptyPointCloud,
    InsufficientPoints {
        required: usize,
        actual: usize,
    },
    NonFiniteCoordinate {
        index: usize,
        axis: &'static str,
    },
    NonMonotonicTimestamp {
        index: usize,
        prev_sec: f64,
        curr_sec: f64,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    InvalidBudget {
        field: &'static str,
        value: usize,
    },
    InvalidWeight {
        field: &'static str,
        value: f64,
    },
    InvalidTension {
        value: f64,
    },
    InvalidParameterRange {
        min_val: f64,
        max_val: f64,
    },
    InvalidCurveParameter {
        t: f64,
    },
    DuplicateLaneId {
        lane_id: String,
    },
    UnknownLaneId {
        lane_id: String,
    },
    InvalidSegmentOrder {
        segment_index: usize,
    },
    ConvergenceFailed {
        iterations: usize,
        max_error: f64,
    },
    BudgetExceeded {
        max_points: usize,
        actual_points: usize,
    },
    InvalidQuantizationStep {
        step: f64,
    },
    InvalidMergeThreshold {
        value: f64,
    },
    InvalidCornerAngle {
        degrees: f64,
    },
    PolicyViolation {
        detail: String,
    },
}

impl fmt::Display for ThinningSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPointCloud => write!(f, "自动化点云为空，无法执行抽稀与曲线拟合"),
            Self::InsufficientPoints { required, actual } => {
                write!(
                    f,
                    "点云数量不足：至少需要 {} 个采样点，当前仅有 {} 个",
                    required, actual
                )
            }
            Self::NonFiniteCoordinate { index, axis } => {
                write!(f, "采样点索引 {} 的 {} 轴坐标包含非有限数值", index, axis)
            }
            Self::NonMonotonicTimestamp {
                index,
                prev_sec,
                curr_sec,
            } => write!(
                f,
                "采样点索引 {} 的时间戳非单调递增：前值 {:.6} 秒，当前值 {:.6} 秒",
                index, prev_sec, curr_sec
            ),
            Self::InvalidTolerance { field, value } => {
                write!(f, "容差参数 {} 非法：当前值 {:.6}", field, value)
            }
            Self::InvalidBudget { field, value } => {
                write!(f, "预算参数 {} 非法：当前值 {}", field, value)
            }
            Self::InvalidWeight { field, value } => {
                write!(f, "权重参数 {} 非法：当前值 {:.6}", field, value)
            }
            Self::InvalidTension { value } => {
                write!(
                    f,
                    "切线张力参数非法：当前值 {:.6}，要求位于 [0.0, 1.0]",
                    value
                )
            }
            Self::InvalidParameterRange { min_val, max_val } => {
                write!(
                    f,
                    "参数值域无效：最小值 {:.6} 必须严格小于最大值 {:.6}",
                    min_val, max_val
                )
            }
            Self::InvalidCurveParameter { t } => {
                write!(
                    f,
                    "贝塞尔曲线参数 t 非法：当前值 {:.6}，要求位于 [0.0, 1.0]",
                    t
                )
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "批量抽稀任务存在重复的自动化轨道标识：{}", lane_id)
            }
            Self::UnknownLaneId { lane_id } => {
                write!(f, "未找到指定的自动化轨道标识：{}", lane_id)
            }
            Self::InvalidSegmentOrder { segment_index } => {
                write!(f, "贝塞尔曲线段索引 {} 的时间边界顺序非法", segment_index)
            }
            Self::ConvergenceFailed {
                iterations,
                max_error,
            } => write!(
                f,
                "曲线重参数化在 {} 次迭代后未收敛，当前最大误差 {:.6}",
                iterations, max_error
            ),
            Self::BudgetExceeded {
                max_points,
                actual_points,
            } => write!(
                f,
                "输出点数量超出预算上限：上限 {}，实际 {}",
                max_points, actual_points
            ),
            Self::InvalidQuantizationStep { step } => {
                write!(f, "量化步长非法：当前值 {:.6}，必须为非负有限值", step)
            }
            Self::InvalidMergeThreshold { value } => {
                write!(f, "重复时间戳合并阈值非法：当前值 {:.6}", value)
            }
            Self::InvalidCornerAngle { degrees } => {
                write!(
                    f,
                    "拐角检测阈值非法：当前值 {:.2} 度，要求位于 (0.0, 180.0)",
                    degrees
                )
            }
            Self::PolicyViolation { detail } => {
                write!(f, "抽稀策略校验未通过：{}", detail)
            }
        }
    }
}

impl std::error::Error for ThinningSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecordingSourceKind {
    TouchFader,
    MidiCc,
    OscStream,
    MouseDraw,
    MacroMorph,
    ModulationWheel,
    PitchBend,
    Aftertouch,
    PluginParameter,
}

impl RecordingSourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TouchFader => "触控推子",
            Self::MidiCc => "MIDI控制变更",
            Self::OscStream => "OSC数据流",
            Self::MouseDraw => "鼠标手绘",
            Self::MacroMorph => "宏旋钮变形",
            Self::ModulationWheel => "调制轮",
            Self::PitchBend => "弯音轮",
            Self::Aftertouch => "触后压力",
            Self::PluginParameter => "插件参数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterScaleKind {
    Linear,
    LogarithmicFrequency,
    Decibel,
    Exponential,
    BipolarPan,
    NormalizedUnit,
    SteppedDiscrete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThinningAlgorithmKind {
    RamerDouglasPeucker,
    RadialDistance,
    PerpendicularDistance,
    VisvalingamWhyatt,
    HybridRdpBezier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BezierFitMode {
    LinearChord,
    QuadraticConstrained,
    CubicSchneider,
    CubicCatmullRom,
    HybridPiecewise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContinuityClass {
    Discontinuous,
    C0Positional,
    G1Tangent,
    C1Velocity,
    G2Curvature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CornerDetectionMode {
    Disabled,
    DotProductThreshold,
    AngleDegrees,
    VelocityReversal,
    Combined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetricDistanceMode {
    EuclideanNormalized,
    VerticalValueOnly,
    TimeWeightedEuclidean,
    PerceptualDbWeighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThinningStageKind {
    PreSanitize,
    OutlierReject,
    RadialPrefilter,
    CornerAnchor,
    DouglasPeucker,
    VisvalingamTrim,
    BezierFit,
    BudgetClamp,
    PostAudit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QualityGrade {
    Master,
    Studio,
    Standard,
    Draft,
    Rejected,
}

impl QualityGrade {
    pub fn rank(self) -> u8 {
        match self {
            Self::Master => 4,
            Self::Studio => 3,
            Self::Standard => 2,
            Self::Draft => 1,
            Self::Rejected => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Master => "母带级",
            Self::Studio => "棚录级",
            Self::Standard => "标准级",
            Self::Draft => "草稿级",
            Self::Rejected => "不合格",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationWarningKind {
    NonMonotonicFixed,
    DuplicateTimestampMerged,
    OutlierSuppressed,
    BudgetTruncated,
    HighFitResidual,
    SharpCornerSplit,
    FlatRegionCollapsed,
    TangentClamped,
    SteppedSnapApplied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThinningPresetKind {
    LosslessMaster,
    StudioBalanced,
    LiveTouchSmooth,
    MidiCcCompact,
    AggressiveBandwidth,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPoint {
    pub time_sec: f64,
    pub value: f64,
    pub velocity: f64,
    pub pressure: f64,
    pub is_locked_anchor: bool,
    pub source_tag: RecordingSourceKind,
}

impl AutomationPoint {
    pub fn new(time_sec: f64, value: f64) -> Self {
        Self {
            time_sec,
            value,
            velocity: 0.0,
            pressure: 0.0,
            is_locked_anchor: false,
            source_tag: RecordingSourceKind::TouchFader,
        }
    }

    pub fn with_anchor(mut self, locked: bool) -> Self {
        self.is_locked_anchor = locked;
        self
    }

    pub fn with_source(mut self, source: RecordingSourceKind) -> Self {
        self.source_tag = source;
        self
    }

    pub fn with_dynamics(mut self, velocity: f64, pressure: f64) -> Self {
        self.velocity = velocity;
        self.pressure = pressure;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedPoint {
    pub x: f64,
    pub y: f64,
    pub raw_index: usize,
    pub is_anchor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDomain {
    pub min_value: f64,
    pub max_value: f64,
    pub scale_kind: ParameterScaleKind,
    pub unit_label: String,
    pub deadband_ratio: f64,
}

impl ParameterDomain {
    pub fn unit_linear() -> Self {
        Self {
            min_value: 0.0,
            max_value: 1.0,
            scale_kind: ParameterScaleKind::NormalizedUnit,
            unit_label: String::from("unit"),
            deadband_ratio: 0.0,
        }
    }

    pub fn frequency_hz(min_hz: f64, max_hz: f64) -> Self {
        Self {
            min_value: min_hz,
            max_value: max_hz,
            scale_kind: ParameterScaleKind::LogarithmicFrequency,
            unit_label: String::from("Hz"),
            deadband_ratio: 0.0,
        }
    }

    pub fn decibel(min_db: f64, max_db: f64) -> Self {
        Self {
            min_value: min_db,
            max_value: max_db,
            scale_kind: ParameterScaleKind::Decibel,
            unit_label: String::from("dB"),
            deadband_ratio: 0.0,
        }
    }

    pub fn bipolar_pan() -> Self {
        Self {
            min_value: -1.0,
            max_value: 1.0,
            scale_kind: ParameterScaleKind::BipolarPan,
            unit_label: String::from("pan"),
            deadband_ratio: 0.005,
        }
    }

    pub fn validate(&self) -> Result<(), ThinningSpecError> {
        if !self.min_value.is_finite() || !self.max_value.is_finite() {
            return Err(ThinningSpecError::InvalidParameterRange {
                min_val: self.min_value,
                max_val: self.max_value,
            });
        }
        if self.min_value >= self.max_value {
            return Err(ThinningSpecError::InvalidParameterRange {
                min_val: self.min_value,
                max_val: self.max_value,
            });
        }
        if !self.deadband_ratio.is_finite()
            || self.deadband_ratio < 0.0
            || self.deadband_ratio >= 0.5
        {
            return Err(ThinningSpecError::InvalidTolerance {
                field: "deadband_ratio",
                value: self.deadband_ratio,
            });
        }
        if self.scale_kind == ParameterScaleKind::LogarithmicFrequency && self.min_value <= 0.0 {
            return Err(ThinningSpecError::InvalidParameterRange {
                min_val: self.min_value,
                max_val: self.max_value,
            });
        }
        Ok(())
    }

    pub fn normalize_value(&self, value: f64) -> f64 {
        let clamped = value.clamp(self.min_value, self.max_value);
        let span = self.max_value - self.min_value;
        if span <= 1.0e-12 {
            return 0.0;
        }
        let raw_norm = match self.scale_kind {
            ParameterScaleKind::Linear
            | ParameterScaleKind::NormalizedUnit
            | ParameterScaleKind::BipolarPan
            | ParameterScaleKind::SteppedDiscrete => (clamped - self.min_value) / span,
            ParameterScaleKind::LogarithmicFrequency => {
                let lo = self.min_value.max(1.0e-6).ln();
                let hi = self.max_value.max(1.0e-6).ln();
                let cur = clamped.max(1.0e-6).ln();
                if (hi - lo).abs() <= 1.0e-12 {
                    0.0
                } else {
                    (cur - lo) / (hi - lo)
                }
            }
            ParameterScaleKind::Decibel => {
                let lin_norm = (clamped - self.min_value) / span;
                lin_norm.powf(1.25)
            }
            ParameterScaleKind::Exponential => {
                let lin_norm = (clamped - self.min_value) / span;
                lin_norm.sqrt()
            }
        };
        if self.deadband_ratio > 0.0 && self.scale_kind == ParameterScaleKind::BipolarPan {
            let center_dist = (raw_norm - 0.5).abs();
            if center_dist <= self.deadband_ratio {
                return 0.5;
            }
        }
        raw_norm.clamp(0.0, 1.0)
    }

    pub fn denormalize_value(&self, norm: f64) -> f64 {
        let n = norm.clamp(0.0, 1.0);
        let span = self.max_value - self.min_value;
        let value = match self.scale_kind {
            ParameterScaleKind::Linear
            | ParameterScaleKind::NormalizedUnit
            | ParameterScaleKind::BipolarPan
            | ParameterScaleKind::SteppedDiscrete => self.min_value + n * span,
            ParameterScaleKind::LogarithmicFrequency => {
                let lo = self.min_value.max(1.0e-6).ln();
                let hi = self.max_value.max(1.0e-6).ln();
                (lo + n * (hi - lo)).exp()
            }
            ParameterScaleKind::Decibel => self.min_value + n.powf(0.8) * span,
            ParameterScaleKind::Exponential => self.min_value + (n * n) * span,
        };
        value.clamp(self.min_value, self.max_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningConfig {
    pub algorithm: ThinningAlgorithmKind,
    pub bezier_mode: BezierFitMode,
    pub distance_mode: MetricDistanceMode,
    pub corner_mode: CornerDetectionMode,
    pub epsilon: f64,
    pub radial_min_dist: f64,
    pub bezier_max_error: f64,
    pub corner_angle_deg: f64,
    pub time_weight: f64,
    pub value_weight: f64,
    pub max_output_points: usize,
    pub max_reparam_iterations: usize,
    pub preserve_extrema: bool,
    pub preserve_locked_anchors: bool,
    pub preserve_endpoints: bool,
    pub clamp_control_handles: bool,
    pub enforce_monotonic_x: bool,
    pub quantization_step: f64,
    pub outlier_z_threshold: f64,
    pub duplicate_time_epsilon: f64,
    pub tangent_tension: f64,
    pub continuity: ContinuityClass,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self::from_preset(ThinningPresetKind::StudioBalanced)
    }
}

impl ThinningConfig {
    pub fn from_preset(preset: ThinningPresetKind) -> Self {
        match preset {
            ThinningPresetKind::LosslessMaster => Self {
                algorithm: ThinningAlgorithmKind::HybridRdpBezier,
                bezier_mode: BezierFitMode::CubicSchneider,
                distance_mode: MetricDistanceMode::EuclideanNormalized,
                corner_mode: CornerDetectionMode::Combined,
                epsilon: 0.001,
                radial_min_dist: 0.0005,
                bezier_max_error: 0.002,
                corner_angle_deg: 28.0,
                time_weight: 1.0,
                value_weight: 1.0,
                max_output_points: 4096,
                max_reparam_iterations: 6,
                preserve_extrema: true,
                preserve_locked_anchors: true,
                preserve_endpoints: true,
                clamp_control_handles: true,
                enforce_monotonic_x: true,
                quantization_step: 0.0,
                outlier_z_threshold: 4.5,
                duplicate_time_epsilon: 1.0e-5,
                tangent_tension: 0.5,
                continuity: ContinuityClass::G1Tangent,
            },
            ThinningPresetKind::StudioBalanced => Self {
                algorithm: ThinningAlgorithmKind::HybridRdpBezier,
                bezier_mode: BezierFitMode::CubicSchneider,
                distance_mode: MetricDistanceMode::TimeWeightedEuclidean,
                corner_mode: CornerDetectionMode::AngleDegrees,
                epsilon: 0.006,
                radial_min_dist: 0.002,
                bezier_max_error: 0.01,
                corner_angle_deg: 35.0,
                time_weight: 1.0,
                value_weight: 1.25,
                max_output_points: 1024,
                max_reparam_iterations: 5,
                preserve_extrema: true,
                preserve_locked_anchors: true,
                preserve_endpoints: true,
                clamp_control_handles: true,
                enforce_monotonic_x: true,
                quantization_step: 0.0,
                outlier_z_threshold: 3.8,
                duplicate_time_epsilon: 1.0e-4,
                tangent_tension: 0.5,
                continuity: ContinuityClass::G1Tangent,
            },
            ThinningPresetKind::LiveTouchSmooth => Self {
                algorithm: ThinningAlgorithmKind::RamerDouglasPeucker,
                bezier_mode: BezierFitMode::CubicCatmullRom,
                distance_mode: MetricDistanceMode::VerticalValueOnly,
                corner_mode: CornerDetectionMode::DotProductThreshold,
                epsilon: 0.012,
                radial_min_dist: 0.004,
                bezier_max_error: 0.018,
                corner_angle_deg: 42.0,
                time_weight: 0.85,
                value_weight: 1.35,
                max_output_points: 512,
                max_reparam_iterations: 4,
                preserve_extrema: true,
                preserve_locked_anchors: true,
                preserve_endpoints: true,
                clamp_control_handles: true,
                enforce_monotonic_x: true,
                quantization_step: 0.0,
                outlier_z_threshold: 3.2,
                duplicate_time_epsilon: 2.0e-4,
                tangent_tension: 0.45,
                continuity: ContinuityClass::C1Velocity,
            },
            ThinningPresetKind::MidiCcCompact => Self {
                algorithm: ThinningAlgorithmKind::VisvalingamWhyatt,
                bezier_mode: BezierFitMode::QuadraticConstrained,
                distance_mode: MetricDistanceMode::VerticalValueOnly,
                corner_mode: CornerDetectionMode::VelocityReversal,
                epsilon: 0.015,
                radial_min_dist: 0.005,
                bezier_max_error: 0.022,
                corner_angle_deg: 45.0,
                time_weight: 1.0,
                value_weight: 1.0,
                max_output_points: 256,
                max_reparam_iterations: 4,
                preserve_extrema: true,
                preserve_locked_anchors: true,
                preserve_endpoints: true,
                clamp_control_handles: true,
                enforce_monotonic_x: true,
                quantization_step: 1.0 / 127.0,
                outlier_z_threshold: 3.5,
                duplicate_time_epsilon: 5.0e-4,
                tangent_tension: 0.5,
                continuity: ContinuityClass::C0Positional,
            },
            ThinningPresetKind::AggressiveBandwidth => Self {
                algorithm: ThinningAlgorithmKind::HybridRdpBezier,
                bezier_mode: BezierFitMode::CubicSchneider,
                distance_mode: MetricDistanceMode::EuclideanNormalized,
                corner_mode: CornerDetectionMode::AngleDegrees,
                epsilon: 0.03,
                radial_min_dist: 0.01,
                bezier_max_error: 0.04,
                corner_angle_deg: 55.0,
                time_weight: 1.0,
                value_weight: 1.0,
                max_output_points: 128,
                max_reparam_iterations: 4,
                preserve_extrema: false,
                preserve_locked_anchors: true,
                preserve_endpoints: true,
                clamp_control_handles: true,
                enforce_monotonic_x: true,
                quantization_step: 0.0,
                outlier_z_threshold: 3.0,
                duplicate_time_epsilon: 1.0e-3,
                tangent_tension: 0.4,
                continuity: ContinuityClass::C0Positional,
            },
        }
    }

    pub fn validate(&self) -> Result<(), ThinningSpecError> {
        if !self.epsilon.is_finite() || self.epsilon < 0.0 {
            return Err(ThinningSpecError::InvalidTolerance {
                field: "epsilon",
                value: self.epsilon,
            });
        }
        if !self.radial_min_dist.is_finite() || self.radial_min_dist < 0.0 {
            return Err(ThinningSpecError::InvalidTolerance {
                field: "radial_min_dist",
                value: self.radial_min_dist,
            });
        }
        if !self.bezier_max_error.is_finite() || self.bezier_max_error <= 0.0 {
            return Err(ThinningSpecError::InvalidTolerance {
                field: "bezier_max_error",
                value: self.bezier_max_error,
            });
        }
        if !self.corner_angle_deg.is_finite()
            || self.corner_angle_deg <= 0.0
            || self.corner_angle_deg >= 180.0
        {
            return Err(ThinningSpecError::InvalidCornerAngle {
                degrees: self.corner_angle_deg,
            });
        }
        if !self.time_weight.is_finite() || self.time_weight <= 0.0 {
            return Err(ThinningSpecError::InvalidWeight {
                field: "time_weight",
                value: self.time_weight,
            });
        }
        if !self.value_weight.is_finite() || self.value_weight <= 0.0 {
            return Err(ThinningSpecError::InvalidWeight {
                field: "value_weight",
                value: self.value_weight,
            });
        }
        if self.max_output_points < 2 {
            return Err(ThinningSpecError::InvalidBudget {
                field: "max_output_points",
                value: self.max_output_points,
            });
        }
        if self.max_reparam_iterations == 0 || self.max_reparam_iterations > 64 {
            return Err(ThinningSpecError::InvalidBudget {
                field: "max_reparam_iterations",
                value: self.max_reparam_iterations,
            });
        }
        if !self.quantization_step.is_finite() || self.quantization_step < 0.0 {
            return Err(ThinningSpecError::InvalidQuantizationStep {
                step: self.quantization_step,
            });
        }
        if !self.outlier_z_threshold.is_finite() || self.outlier_z_threshold < 0.0 {
            return Err(ThinningSpecError::InvalidTolerance {
                field: "outlier_z_threshold",
                value: self.outlier_z_threshold,
            });
        }
        if !self.duplicate_time_epsilon.is_finite() || self.duplicate_time_epsilon < 0.0 {
            return Err(ThinningSpecError::InvalidMergeThreshold {
                value: self.duplicate_time_epsilon,
            });
        }
        if !self.tangent_tension.is_finite()
            || self.tangent_tension < 0.0
            || self.tangent_tension > 1.0
        {
            return Err(ThinningSpecError::InvalidTension {
                value: self.tangent_tension,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CubicBezierSegment {
    pub start_time: f64,
    pub start_value: f64,
    pub ctrl1_time: f64,
    pub ctrl1_value: f64,
    pub ctrl2_time: f64,
    pub ctrl2_value: f64,
    pub end_time: f64,
    pub end_value: f64,
    pub continuity: ContinuityClass,
    pub fit_error: f64,
    pub source_start_idx: usize,
    pub source_end_idx: usize,
}

impl CubicBezierSegment {
    pub fn evaluate(&self, t: f64) -> Result<(f64, f64), ThinningSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(ThinningSpecError::InvalidCurveParameter { t });
        }
        let u = 1.0 - t;
        let b0 = u * u * u;
        let b1 = 3.0 * u * u * t;
        let b2 = 3.0 * u * t * t;
        let b3 = t * t * t;
        let x =
            b0 * self.start_time + b1 * self.ctrl1_time + b2 * self.ctrl2_time + b3 * self.end_time;
        let y = b0 * self.start_value
            + b1 * self.ctrl1_value
            + b2 * self.ctrl2_value
            + b3 * self.end_value;
        Ok((x, y))
    }

    pub fn derivative(&self, t: f64) -> Result<(f64, f64), ThinningSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(ThinningSpecError::InvalidCurveParameter { t });
        }
        let u = 1.0 - t;
        let dx = 3.0 * u * u * (self.ctrl1_time - self.start_time)
            + 6.0 * u * t * (self.ctrl2_time - self.ctrl1_time)
            + 3.0 * t * t * (self.end_time - self.ctrl2_time);
        let dy = 3.0 * u * u * (self.ctrl1_value - self.start_value)
            + 6.0 * u * t * (self.ctrl2_value - self.ctrl1_value)
            + 3.0 * t * t * (self.end_value - self.ctrl2_value);
        Ok((dx, dy))
    }

    pub fn second_derivative(&self, t: f64) -> Result<(f64, f64), ThinningSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(ThinningSpecError::InvalidCurveParameter { t });
        }
        let u = 1.0 - t;
        let ddx = 6.0 * u * (self.ctrl2_time - 2.0 * self.ctrl1_time + self.start_time)
            + 6.0 * t * (self.end_time - 2.0 * self.ctrl2_time + self.ctrl1_time);
        let ddy = 6.0 * u * (self.ctrl2_value - 2.0 * self.ctrl1_value + self.start_value)
            + 6.0 * t * (self.end_value - 2.0 * self.ctrl2_value + self.ctrl1_value);
        Ok((ddx, ddy))
    }

    pub fn split_at(&self, t: f64) -> Result<(Self, Self), ThinningSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(ThinningSpecError::InvalidCurveParameter { t });
        }
        let p0 = (self.start_time, self.start_value);
        let p1 = (self.ctrl1_time, self.ctrl1_value);
        let p2 = (self.ctrl2_time, self.ctrl2_value);
        let p3 = (self.end_time, self.end_value);
        let p01 = lerp_2d(p0, p1, t);
        let p12 = lerp_2d(p1, p2, t);
        let p23 = lerp_2d(p2, p3, t);
        let p012 = lerp_2d(p01, p12, t);
        let p123 = lerp_2d(p12, p23, t);
        let p0123 = lerp_2d(p012, p123, t);
        let mid_idx = self.source_start_idx + (self.source_end_idx - self.source_start_idx) / 2;
        let left = Self {
            start_time: p0.0,
            start_value: p0.1,
            ctrl1_time: p01.0,
            ctrl1_value: p01.1,
            ctrl2_time: p012.0,
            ctrl2_value: p012.1,
            end_time: p0123.0,
            end_value: p0123.1,
            continuity: self.continuity,
            fit_error: self.fit_error,
            source_start_idx: self.source_start_idx,
            source_end_idx: mid_idx,
        };
        let right = Self {
            start_time: p0123.0,
            start_value: p0123.1,
            ctrl1_time: p123.0,
            ctrl1_value: p123.1,
            ctrl2_time: p23.0,
            ctrl2_value: p23.1,
            end_time: p3.0,
            end_value: p3.1,
            continuity: self.continuity,
            fit_error: self.fit_error,
            source_start_idx: mid_idx,
            source_end_idx: self.source_end_idx,
        };
        Ok((left, right))
    }

    pub fn approximate_arc_length(&self, steps: usize) -> f64 {
        let count = steps.max(4);
        let mut length = 0.0;
        let mut prev = (self.start_time, self.start_value);
        for i in 1..=count {
            let t = i as f64 / count as f64;
            let u = 1.0 - t;
            let b0 = u * u * u;
            let b1 = 3.0 * u * u * t;
            let b2 = 3.0 * u * t * t;
            let b3 = t * t * t;
            let cur = (
                b0 * self.start_time
                    + b1 * self.ctrl1_time
                    + b2 * self.ctrl2_time
                    + b3 * self.end_time,
                b0 * self.start_value
                    + b1 * self.ctrl1_value
                    + b2 * self.ctrl2_value
                    + b3 * self.end_value,
            );
            length += (cur.0 - prev.0).hypot(cur.1 - prev.1);
            prev = cur;
        }
        length
    }

    pub fn is_monotonic_x(&self) -> bool {
        self.start_time <= self.ctrl1_time
            && self.ctrl1_time <= self.ctrl2_time
            && self.ctrl2_time <= self.end_time
    }

    pub fn evaluate_value_at_time(&self, time_sec: f64) -> f64 {
        if time_sec <= self.start_time {
            return self.start_value;
        }
        if time_sec >= self.end_time {
            return self.end_value;
        }
        let span = self.end_time - self.start_time;
        if span <= 1.0e-12 {
            return 0.5 * (self.start_value + self.end_value);
        }
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            let u = 1.0 - mid;
            let x = u * u * u * self.start_time
                + 3.0 * u * u * mid * self.ctrl1_time
                + 3.0 * u * mid * mid * self.ctrl2_time
                + mid * mid * mid * self.end_time;
            if x < time_sec {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let t = 0.5 * (lo + hi);
        let u = 1.0 - t;
        u * u * u * self.start_value
            + 3.0 * u * u * t * self.ctrl1_value
            + 3.0 * u * t * t * self.ctrl2_value
            + t * t * t * self.end_value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CornerAnchor {
    pub index: usize,
    pub time_sec: f64,
    pub value: f64,
    pub angle_deg: f64,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningWarning {
    pub kind: AutomationWarningKind,
    pub point_index: usize,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageTelemetry {
    pub stage: ThinningStageKind,
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub max_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReductionMetrics {
    pub raw_count: usize,
    pub reduced_point_count: usize,
    pub bezier_segment_count: usize,
    pub compression_ratio: f64,
    pub reduction_percent: f64,
    pub max_abs_error: f64,
    pub rmse_error: f64,
    pub mae_error: f64,
    pub mean_signed_error: f64,
    pub p95_abs_error: f64,
    pub area_preservation_ratio: f64,
    pub extrema_preserved: usize,
    pub extrema_total: usize,
    pub estimated_byte_savings: usize,
    pub quality_grade: QualityGrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationThinningResult {
    pub lane_id: String,
    pub domain: ParameterDomain,
    pub reduced_points: Vec<AutomationPoint>,
    pub bezier_segments: Vec<CubicBezierSegment>,
    pub corners: Vec<CornerAnchor>,
    pub kept_indices: Vec<usize>,
    pub warnings: Vec<ThinningWarning>,
    pub stage_telemetry: Vec<StageTelemetry>,
    pub metrics: ReductionMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchThinningLaneInput {
    pub lane_id: String,
    pub domain: ParameterDomain,
    pub points: Vec<AutomationPoint>,
    pub config_override: Option<ThinningConfig>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchThinningSummary {
    pub lane_results: BTreeMap<String, AutomationThinningResult>,
    pub total_raw_points: usize,
    pub total_reduced_points: usize,
    pub total_bezier_segments: usize,
    pub overall_compression_ratio: f64,
    pub worst_max_error: f64,
    pub worst_lane_id: Option<String>,
    pub grade_distribution: BTreeMap<QualityGrade, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToleranceSweepSample {
    pub epsilon: f64,
    pub reduced_count: usize,
    pub bezier_count: usize,
    pub max_error: f64,
    pub rmse: f64,
    pub grade: QualityGrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffComparisonReport {
    pub baseline_count: usize,
    pub candidate_count: usize,
    pub point_delta: isize,
    pub max_value_diff: f64,
    pub rmse_diff: f64,
    pub passes_regression_gate: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningPolicyGuard {
    pub min_compression_ratio: f64,
    pub max_allowed_error: f64,
    pub max_allowed_rmse: f64,
    pub require_endpoint_lock: bool,
    pub min_quality_grade: QualityGrade,
    pub max_points_per_lane: usize,
}

impl Default for ThinningPolicyGuard {
    fn default() -> Self {
        Self {
            min_compression_ratio: 1.0,
            max_allowed_error: 0.05,
            max_allowed_rmse: 0.025,
            require_endpoint_lock: true,
            min_quality_grade: QualityGrade::Standard,
            max_points_per_lane: 2048,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolicyAuditReport {
    pub compliant: bool,
    pub violations: Vec<String>,
    pub checked_lanes: usize,
    pub passed_lanes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneArchiveSnapshot {
    pub schema_version: u32,
    pub lane_id: String,
    pub point_count: usize,
    pub segment_count: usize,
    pub checksum_fnv64: u64,
    pub compression_ratio: f64,
    pub quality_grade: QualityGrade,
}

#[inline]
fn lerp_2d(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

#[inline]
fn vec_sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

#[inline]
fn vec_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

#[inline]
fn vec_scale(v: (f64, f64), s: f64) -> (f64, f64) {
    (v.0 * s, v.1 * s)
}

#[inline]
fn vec_dot(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

#[inline]
fn vec_len(v: (f64, f64)) -> f64 {
    v.0.hypot(v.1)
}

#[inline]
fn vec_normalize(v: (f64, f64)) -> (f64, f64) {
    let len = vec_len(v);
    if len <= 1.0e-12 {
        (1.0, 0.0)
    } else {
        (v.0 / len, v.1 / len)
    }
}

#[inline]
fn vec_dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

pub fn validate_point_cloud(points: &[AutomationPoint]) -> Result<(), ThinningSpecError> {
    if points.is_empty() {
        return Err(ThinningSpecError::EmptyPointCloud);
    }
    for (idx, pt) in points.iter().enumerate() {
        if !pt.time_sec.is_finite() {
            return Err(ThinningSpecError::NonFiniteCoordinate {
                index: idx,
                axis: "time_sec",
            });
        }
        if !pt.value.is_finite() {
            return Err(ThinningSpecError::NonFiniteCoordinate {
                index: idx,
                axis: "value",
            });
        }
        if !pt.velocity.is_finite() {
            return Err(ThinningSpecError::NonFiniteCoordinate {
                index: idx,
                axis: "velocity",
            });
        }
        if !pt.pressure.is_finite() {
            return Err(ThinningSpecError::NonFiniteCoordinate {
                index: idx,
                axis: "pressure",
            });
        }
    }
    Ok(())
}

pub fn sanitize_point_cloud(
    points: &[AutomationPoint],
    config: &ThinningConfig,
    warnings: &mut Vec<ThinningWarning>,
) -> Result<Vec<AutomationPoint>, ThinningSpecError> {
    validate_point_cloud(points)?;
    let mut working = points.to_vec();
    let mut non_monotonic = false;
    for i in 1..working.len() {
        if working[i].time_sec < working[i - 1].time_sec {
            non_monotonic = true;
            break;
        }
    }
    if non_monotonic {
        if config.enforce_monotonic_x {
            working.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
            warnings.push(ThinningWarning {
                kind: AutomationWarningKind::NonMonotonicFixed,
                point_index: 0,
                detail: String::from("检测到非单调时间戳，已按时间升序重排"),
            });
        } else {
            for i in 1..working.len() {
                if working[i].time_sec < working[i - 1].time_sec {
                    return Err(ThinningSpecError::NonMonotonicTimestamp {
                        index: i,
                        prev_sec: working[i - 1].time_sec,
                        curr_sec: working[i].time_sec,
                    });
                }
            }
        }
    }
    if working.len() <= 1 || config.duplicate_time_epsilon <= 0.0 {
        return Ok(working);
    }
    let mut merged: Vec<AutomationPoint> = Vec::with_capacity(working.len());
    let mut idx = 0_usize;
    while idx < working.len() {
        let mut group_end = idx + 1;
        while group_end < working.len()
            && (working[group_end].time_sec - working[idx].time_sec).abs()
                <= config.duplicate_time_epsilon
        {
            group_end += 1;
        }
        if group_end - idx == 1 {
            merged.push(working[idx].clone());
        } else {
            let count = (group_end - idx) as f64;
            let mut sum_t = 0.0;
            let mut sum_v = 0.0;
            let mut sum_vel = 0.0;
            let mut sum_p = 0.0;
            let mut locked = false;
            for pt in &working[idx..group_end] {
                sum_t += pt.time_sec;
                sum_v += pt.value;
                sum_vel += pt.velocity;
                sum_p += pt.pressure;
                locked |= pt.is_locked_anchor;
            }
            merged.push(AutomationPoint {
                time_sec: sum_t / count,
                value: sum_v / count,
                velocity: sum_vel / count,
                pressure: sum_p / count,
                is_locked_anchor: locked,
                source_tag: working[idx].source_tag,
            });
            warnings.push(ThinningWarning {
                kind: AutomationWarningKind::DuplicateTimestampMerged,
                point_index: idx,
                detail: format!("合并了 {} 个时间戳重叠采样点", group_end - idx),
            });
        }
        idx = group_end;
    }
    Ok(merged)
}

pub fn reject_outliers(
    points: &[AutomationPoint],
    domain: &ParameterDomain,
    z_threshold: f64,
    warnings: &mut Vec<ThinningWarning>,
) -> Vec<AutomationPoint> {
    if points.len() < 5 || z_threshold <= 0.0 {
        return points.to_vec();
    }
    let mut residuals = Vec::with_capacity(points.len() - 2);
    for i in 1..(points.len() - 1) {
        let curr = &points[i];
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(points.len() - 1);
        let mut neighbors: Vec<f64> = Vec::with_capacity(4);
        for j in lo..=hi {
            if j != i {
                neighbors.push(points[j].value);
            }
        }
        neighbors.sort_by(|a, b| a.total_cmp(b));
        let expected = neighbors[neighbors.len() / 2];
        let norm_err =
            (domain.normalize_value(curr.value) - domain.normalize_value(expected)).abs();
        residuals.push(norm_err);
    }
    let mut sorted = residuals.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = sorted[sorted.len() / 2];
    let mut abs_devs: Vec<f64> = sorted.iter().map(|r| (r - median).abs()).collect();
    abs_devs.sort_by(|a, b| a.total_cmp(b));
    let mad = abs_devs[abs_devs.len() / 2];
    let scale = (1.4826 * mad).max(0.02);
    let mut kept = Vec::with_capacity(points.len());
    kept.push(points[0].clone());
    for i in 1..(points.len() - 1) {
        let pt = &points[i];
        let res = residuals[i - 1];
        if !pt.is_locked_anchor && (res - median) / scale > z_threshold {
            warnings.push(ThinningWarning {
                kind: AutomationWarningKind::OutlierSuppressed,
                point_index: i,
                detail: format!("抑制异常尖峰点，残差 {:.4}", res),
            });
        } else {
            kept.push(pt.clone());
        }
    }
    kept.push(points[points.len() - 1].clone());
    kept
}

pub fn normalize_points(
    points: &[AutomationPoint],
    domain: &ParameterDomain,
) -> Vec<NormalizedPoint> {
    if points.is_empty() {
        return Vec::new();
    }
    let t_min = points[0].time_sec;
    let t_max = points[points.len() - 1].time_sec;
    let t_span = (t_max - t_min).max(1.0e-9);
    points
        .iter()
        .enumerate()
        .map(|(i, pt)| NormalizedPoint {
            x: ((pt.time_sec - t_min) / t_span).clamp(0.0, 1.0),
            y: domain.normalize_value(pt.value),
            raw_index: i,
            is_anchor: pt.is_locked_anchor,
        })
        .collect()
}

pub fn point_to_segment_distance(
    p: NormalizedPoint,
    a: NormalizedPoint,
    b: NormalizedPoint,
    mode: MetricDistanceMode,
    time_weight: f64,
    value_weight: f64,
) -> f64 {
    match mode {
        MetricDistanceMode::VerticalValueOnly => {
            let dx = b.x - a.x;
            let interp_y = if dx.abs() <= 1.0e-12 {
                0.5 * (a.y + b.y)
            } else {
                let t = ((p.x - a.x) / dx).clamp(0.0, 1.0);
                a.y + (b.y - a.y) * t
            };
            (p.y - interp_y).abs() * value_weight
        }
        MetricDistanceMode::EuclideanNormalized => {
            let ab = (b.x - a.x, b.y - a.y);
            let len_sq = ab.0 * ab.0 + ab.1 * ab.1;
            if len_sq <= 1.0e-18 {
                return (p.x - a.x).hypot(p.y - a.y);
            }
            let t = (((p.x - a.x) * ab.0 + (p.y - a.y) * ab.1) / len_sq).clamp(0.0, 1.0);
            let proj_x = a.x + ab.0 * t;
            let proj_y = a.y + ab.1 * t;
            (p.x - proj_x).hypot(p.y - proj_y)
        }
        MetricDistanceMode::TimeWeightedEuclidean => {
            let px = p.x * time_weight;
            let py = p.y * value_weight;
            let ax = a.x * time_weight;
            let ay = a.y * value_weight;
            let bx = b.x * time_weight;
            let by = b.y * value_weight;
            let abx = bx - ax;
            let aby = by - ay;
            let len_sq = abx * abx + aby * aby;
            if len_sq <= 1.0e-18 {
                return (px - ax).hypot(py - ay);
            }
            let t = (((px - ax) * abx + (py - ay) * aby) / len_sq).clamp(0.0, 1.0);
            let proj_x = ax + abx * t;
            let proj_y = ay + aby * t;
            (px - proj_x).hypot(py - proj_y)
        }
        MetricDistanceMode::PerceptualDbWeighted => {
            let dx = b.x - a.x;
            let interp_y = if dx.abs() <= 1.0e-12 {
                0.5 * (a.y + b.y)
            } else {
                let t = ((p.x - a.x) / dx).clamp(0.0, 1.0);
                a.y + (b.y - a.y) * t
            };
            let perceptual_gain = 1.0 + 0.5 * (1.0 - p.y.clamp(0.0, 1.0));
            (p.y - interp_y).abs() * value_weight * perceptual_gain
        }
    }
}

pub fn radial_distance_filter(
    norm: &[NormalizedPoint],
    min_dist: f64,
    preserve_anchors: bool,
) -> Vec<usize> {
    if norm.len() <= 2 || min_dist <= 0.0 {
        return (0..norm.len()).collect();
    }
    let mut kept = Vec::with_capacity(norm.len());
    kept.push(0);
    let mut prev = norm[0];
    for (idx, pt) in norm.iter().enumerate().take(norm.len() - 1).skip(1) {
        let dist = (pt.x - prev.x).hypot(pt.y - prev.y);
        if (preserve_anchors && pt.is_anchor) || dist >= min_dist {
            kept.push(idx);
            prev = *pt;
        }
    }
    kept.push(norm.len() - 1);
    kept
}

pub fn detect_extrema_indices(norm: &[NormalizedPoint]) -> BTreeSet<usize> {
    let mut extrema = BTreeSet::new();
    if norm.len() < 3 {
        return extrema;
    }
    for i in 1..(norm.len() - 1) {
        let prev = norm[i - 1].y;
        let curr = norm[i].y;
        let next = norm[i + 1].y;
        let is_peak = curr > prev && curr >= next;
        let is_valley = curr < prev && curr <= next;
        if is_peak || is_valley {
            extrema.insert(i);
        }
    }
    extrema
}

pub fn detect_corner_anchors(
    points: &[AutomationPoint],
    norm: &[NormalizedPoint],
    config: &ThinningConfig,
) -> Vec<CornerAnchor> {
    if norm.len() < 3 || config.corner_mode == CornerDetectionMode::Disabled {
        return Vec::new();
    }
    let mut corners = Vec::new();
    for i in 1..(norm.len() - 1) {
        let v1 = vec_sub((norm[i].x, norm[i].y), (norm[i - 1].x, norm[i - 1].y));
        let v2 = vec_sub((norm[i + 1].x, norm[i + 1].y), (norm[i].x, norm[i].y));
        let l1 = vec_len(v1);
        let l2 = vec_len(v2);
        if l1 <= 1.0e-12 || l2 <= 1.0e-12 {
            continue;
        }
        let u1 = (v1.0 / l1, v1.1 / l1);
        let u2 = (v2.0 / l2, v2.1 / l2);
        let dot = vec_dot(u1, u2).clamp(-1.0, 1.0);
        let turn_deg = dot.acos().to_degrees();
        let vel_reversed = (v1.1 * v2.1) < -1.0e-10;
        let hit = match config.corner_mode {
            CornerDetectionMode::Disabled => false,
            CornerDetectionMode::DotProductThreshold => {
                dot < (config.corner_angle_deg.to_radians()).cos()
            }
            CornerDetectionMode::AngleDegrees => turn_deg >= config.corner_angle_deg,
            CornerDetectionMode::VelocityReversal => {
                vel_reversed && turn_deg >= config.corner_angle_deg * 0.6
            }
            CornerDetectionMode::Combined => {
                turn_deg >= config.corner_angle_deg
                    || (vel_reversed && turn_deg >= config.corner_angle_deg * 0.5)
            }
        };
        if hit {
            let reason = if vel_reversed {
                "斜率符号反转拐角"
            } else {
                "切线转角超阈值拐角"
            };
            corners.push(CornerAnchor {
                index: i,
                time_sec: points[i].time_sec,
                value: points[i].value,
                angle_deg: turn_deg,
                reason,
            });
        }
    }
    corners
}

pub fn rdp_keep_indices(
    norm: &[NormalizedPoint],
    epsilon: f64,
    mode: MetricDistanceMode,
    time_weight: f64,
    value_weight: f64,
    mandatory_anchors: &BTreeSet<usize>,
) -> Vec<usize> {
    if norm.len() <= 2 {
        return (0..norm.len()).collect();
    }
    let mut keep = BTreeSet::new();
    keep.insert(0);
    keep.insert(norm.len() - 1);
    for &idx in mandatory_anchors {
        if idx < norm.len() {
            keep.insert(idx);
        }
    }
    let boundaries: Vec<usize> = keep.iter().copied().collect();
    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(boundaries.len().saturating_mul(2));
    for pair in boundaries.windows(2) {
        if pair[1] > pair[0] + 1 {
            stack.push((pair[0], pair[1]));
        }
    }
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let mut max_dist = -1.0_f64;
        let mut split_idx = start;
        let a = norm[start];
        let b = norm[end];
        for (i, pt) in norm.iter().enumerate().take(end).skip(start + 1) {
            let d = point_to_segment_distance(*pt, a, b, mode, time_weight, value_weight);
            if d > max_dist {
                max_dist = d;
                split_idx = i;
            }
        }
        if max_dist > epsilon && split_idx > start && split_idx < end {
            keep.insert(split_idx);
            stack.push((start, split_idx));
            stack.push((split_idx, end));
        }
    }
    keep.into_iter().collect()
}

fn triangle_area(a: NormalizedPoint, b: NormalizedPoint, c: NormalizedPoint) -> f64 {
    0.5 * ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs()
}

pub fn visvalingam_whyatt_keep_indices(
    norm: &[NormalizedPoint],
    target_count: usize,
    area_threshold: f64,
    mandatory_anchors: &BTreeSet<usize>,
) -> Vec<usize> {
    let n = norm.len();
    if n <= 2 || n <= target_count {
        return (0..n).collect();
    }
    let mut prev: Vec<Option<usize>> = (0..n)
        .map(|i| if i == 0 { None } else { Some(i - 1) })
        .collect();
    let mut next: Vec<Option<usize>> = (0..n)
        .map(|i| if i + 1 == n { None } else { Some(i + 1) })
        .collect();
    let mut alive = vec![true; n];
    let mut areas = vec![f64::INFINITY; n];
    let mut queue: BTreeSet<(u64, usize)> = BTreeSet::new();

    for i in 1..(n - 1) {
        if mandatory_anchors.contains(&i) {
            areas[i] = f64::INFINITY;
            continue;
        }
        let area = triangle_area(norm[i - 1], norm[i], norm[i + 1]);
        areas[i] = area;
        queue.insert((area.to_bits(), i));
    }

    let mut remaining = n;
    while remaining > target_count {
        let Some(&(area_bits, idx)) = queue.iter().next() else {
            break;
        };
        queue.remove(&(area_bits, idx));
        if !alive[idx] {
            continue;
        }
        let area = f64::from_bits(area_bits);
        if area >= area_threshold && remaining <= n {
            if area_threshold > 0.0 && target_count == 2 {
                break;
            }
            if area_threshold > 0.0 && remaining <= target_count {
                break;
            }
        }
        if area > area_threshold && remaining <= target_count {
            break;
        }
        if area_threshold > 0.0 && area > area_threshold && target_count <= 2 {
            break;
        }
        let Some(p) = prev[idx] else {
            continue;
        };
        let Some(nx) = next[idx] else {
            continue;
        };
        alive[idx] = false;
        remaining -= 1;
        next[p] = Some(nx);
        prev[nx] = Some(p);

        for neighbor in [p, nx] {
            if neighbor == 0 || neighbor == n - 1 || mandatory_anchors.contains(&neighbor) {
                continue;
            }
            if let (Some(np), Some(nn)) = (prev[neighbor], next[neighbor]) {
                queue.remove(&(areas[neighbor].to_bits(), neighbor));
                let updated = triangle_area(norm[np], norm[neighbor], norm[nn]).max(area);
                areas[neighbor] = updated;
                queue.insert((updated.to_bits(), neighbor));
            }
        }
    }

    let mut result = Vec::with_capacity(remaining);
    for (i, is_alive) in alive.iter().enumerate() {
        if *is_alive {
            result.push(i);
        }
    }
    result
}

fn chord_length_parameterize(pts: &[(f64, f64)]) -> Vec<f64> {
    let mut u = vec![0.0_f64; pts.len()];
    for i in 1..pts.len() {
        u[i] = u[i - 1] + vec_dist(pts[i], pts[i - 1]);
    }
    let total = u[pts.len() - 1];
    if total > 1.0e-12 {
        for v in &mut u {
            *v /= total;
        }
    }
    u
}

fn bezier_point(ctrl: [(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let b0 = u * u * u;
    let b1 = 3.0 * u * u * t;
    let b2 = 3.0 * u * t * t;
    let b3 = t * t * t;
    (
        b0 * ctrl[0].0 + b1 * ctrl[1].0 + b2 * ctrl[2].0 + b3 * ctrl[3].0,
        b0 * ctrl[0].1 + b1 * ctrl[1].1 + b2 * ctrl[2].1 + b3 * ctrl[3].1,
    )
}

fn bezier_deriv1(ctrl: [(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    (
        3.0 * u * u * (ctrl[1].0 - ctrl[0].0)
            + 6.0 * u * t * (ctrl[2].0 - ctrl[1].0)
            + 3.0 * t * t * (ctrl[3].0 - ctrl[2].0),
        3.0 * u * u * (ctrl[1].1 - ctrl[0].1)
            + 6.0 * u * t * (ctrl[2].1 - ctrl[1].1)
            + 3.0 * t * t * (ctrl[3].1 - ctrl[2].1),
    )
}

fn bezier_deriv2(ctrl: [(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    (
        6.0 * u * (ctrl[2].0 - 2.0 * ctrl[1].0 + ctrl[0].0)
            + 6.0 * t * (ctrl[3].0 - 2.0 * ctrl[2].0 + ctrl[1].0),
        6.0 * u * (ctrl[2].1 - 2.0 * ctrl[1].1 + ctrl[0].1)
            + 6.0 * t * (ctrl[3].1 - 2.0 * ctrl[2].1 + ctrl[1].1),
    )
}

fn fit_cubic_schneider_controls(
    pts: &[(f64, f64)],
    u: &[f64],
    t_hat1: (f64, f64),
    t_hat2: (f64, f64),
) -> [(f64, f64); 4] {
    let n = pts.len();
    let p0 = pts[0];
    let p3 = pts[n - 1];
    let mut c00 = 0.0_f64;
    let mut c01 = 0.0_f64;
    let mut c11 = 0.0_f64;
    let mut x0 = 0.0_f64;
    let mut x1 = 0.0_f64;

    for i in 0..n {
        let t = u[i];
        let inv = 1.0 - t;
        let b0 = inv * inv * inv;
        let b1 = 3.0 * inv * inv * t;
        let b2 = 3.0 * inv * t * t;
        let b3 = t * t * t;
        let a1 = vec_scale(t_hat1, b1);
        let a2 = vec_scale(t_hat2, b2);
        c00 += vec_dot(a1, a1);
        c01 += vec_dot(a1, a2);
        c11 += vec_dot(a2, a2);
        let base = vec_add(vec_scale(p0, b0 + b1), vec_scale(p3, b2 + b3));
        let tmp = vec_sub(pts[i], base);
        x0 += vec_dot(a1, tmp);
        x1 += vec_dot(a2, tmp);
    }

    let det_c0_c1 = c00 * c11 - c01 * c01;
    let seg_len = vec_dist(p0, p3);
    let epsilon = 1.0e-6 * seg_len.max(1.0e-6);

    let (mut alpha_l, mut alpha_r) = if det_c0_c1.abs() <= 1.0e-12 {
        (seg_len / 3.0, seg_len / 3.0)
    } else {
        let det_c0_x = c00 * x1 - c01 * x0;
        let det_x_c1 = x0 * c11 - x1 * c01;
        (det_x_c1 / det_c0_c1, det_c0_x / det_c0_c1)
    };

    if alpha_l < epsilon || alpha_r < epsilon || !alpha_l.is_finite() || !alpha_r.is_finite() {
        let fallback = seg_len / 3.0;
        alpha_l = fallback;
        alpha_r = fallback;
    }

    [
        p0,
        vec_add(p0, vec_scale(t_hat1, alpha_l)),
        vec_add(p3, vec_scale(t_hat2, alpha_r)),
        p3,
    ]
}

fn newton_raphson_root(ctrl: [(f64, f64); 4], pt: (f64, f64), u: f64) -> f64 {
    let q = bezier_point(ctrl, u);
    let q1 = bezier_deriv1(ctrl, u);
    let q2 = bezier_deriv2(ctrl, u);
    let diff = vec_sub(q, pt);
    let numerator = vec_dot(diff, q1);
    let denominator = vec_dot(q1, q1) + vec_dot(diff, q2);
    if denominator.abs() <= 1.0e-12 {
        return u;
    }
    (u - numerator / denominator).clamp(0.0, 1.0)
}

fn reparameterize(pts: &[(f64, f64)], u: &[f64], ctrl: [(f64, f64); 4]) -> Vec<f64> {
    pts.iter()
        .zip(u.iter())
        .map(|(&pt, &ui)| newton_raphson_root(ctrl, pt, ui))
        .collect()
}

fn compute_max_curve_error(pts: &[(f64, f64)], u: &[f64], ctrl: [(f64, f64); 4]) -> (f64, usize) {
    let mut max_err = 0.0_f64;
    let mut split = pts.len() / 2;
    for i in 1..(pts.len().saturating_sub(1)) {
        let q = bezier_point(ctrl, u[i]);
        let err = vec_dist(q, pts[i]);
        if err > max_err {
            max_err = err;
            split = i;
        }
    }
    (max_err, split)
}

fn make_segment_from_ctrl(
    ctrl: [(f64, f64); 4],
    continuity: ContinuityClass,
    fit_error: f64,
    src_start: usize,
    src_end: usize,
    clamp_handles: bool,
    warnings: &mut Vec<ThinningWarning>,
) -> CubicBezierSegment {
    let mut c1x = ctrl[1].0;
    let mut c2x = ctrl[2].0;
    if clamp_handles {
        let min_x = ctrl[0].0;
        let max_x = ctrl[3].0;
        let clamped_c1x = c1x.clamp(min_x, max_x);
        let clamped_c2x = c2x.clamp(clamped_c1x, max_x);
        if (clamped_c1x - c1x).abs() > 1.0e-9 || (clamped_c2x - c2x).abs() > 1.0e-9 {
            warnings.push(ThinningWarning {
                kind: AutomationWarningKind::TangentClamped,
                point_index: src_start,
                detail: String::from("已钳制贝塞尔控制柄时间坐标以保持单调递增"),
            });
        }
        c1x = clamped_c1x;
        c2x = clamped_c2x;
    }
    CubicBezierSegment {
        start_time: ctrl[0].0,
        start_value: ctrl[0].1,
        ctrl1_time: c1x,
        ctrl1_value: ctrl[1].1,
        ctrl2_time: c2x,
        ctrl2_value: ctrl[2].1,
        end_time: ctrl[3].0,
        end_value: ctrl[3].1,
        continuity,
        fit_error,
        source_start_idx: src_start,
        source_end_idx: src_end,
    }
}

pub fn fit_cubic_bezier_schneider(
    points: &[AutomationPoint],
    config: &ThinningConfig,
    warnings: &mut Vec<ThinningWarning>,
) -> Result<Vec<CubicBezierSegment>, ThinningSpecError> {
    if points.len() < 2 {
        return Err(ThinningSpecError::InsufficientPoints {
            required: 2,
            actual: points.len(),
        });
    }
    let pts: Vec<(f64, f64)> = points.iter().map(|p| (p.time_sec, p.value)).collect();
    let t_left = vec_normalize(vec_sub(pts[1], pts[0]));
    let t_right = vec_normalize(vec_sub(pts[pts.len() - 2], pts[pts.len() - 1]));

    let mut stack: Vec<(usize, usize, (f64, f64), (f64, f64))> = Vec::new();
    stack.push((0, pts.len() - 1, t_left, t_right));
    let mut raw_segments: Vec<CubicBezierSegment> = Vec::new();

    while let Some((first, last, t_hat1, t_hat2)) = stack.pop() {
        let count = last - first + 1;
        if count <= 2 {
            let d = vec_dist(pts[first], pts[last]) / 3.0;
            let ctrl = [
                pts[first],
                vec_add(pts[first], vec_scale(t_hat1, d)),
                vec_add(pts[last], vec_scale(t_hat2, d)),
                pts[last],
            ];
            raw_segments.push(make_segment_from_ctrl(
                ctrl,
                config.continuity,
                0.0,
                first,
                last,
                config.clamp_control_handles,
                warnings,
            ));
            continue;
        }
        let slice = &pts[first..=last];
        let mut u = chord_length_parameterize(slice);
        let mut ctrl = fit_cubic_schneider_controls(slice, &u, t_hat1, t_hat2);
        let (mut max_err, mut split_local) = compute_max_curve_error(slice, &u, ctrl);

        let iter_limit = config.max_reparam_iterations;
        let max_err_tol = config.bezier_max_error;
        if max_err >= max_err_tol && max_err < max_err_tol * 8.0 {
            for _ in 0..iter_limit {
                let u_prime = reparameterize(slice, &u, ctrl);
                let ctrl_prime = fit_cubic_schneider_controls(slice, &u_prime, t_hat1, t_hat2);
                let (err_prime, split_prime) = compute_max_curve_error(slice, &u_prime, ctrl_prime);
                if err_prime <= max_err {
                    u = u_prime;
                    ctrl = ctrl_prime;
                    max_err = err_prime;
                    split_local = split_prime;
                } else {
                    break;
                }
                if max_err <= max_err_tol {
                    break;
                }
            }
        }

        if max_err <= max_err_tol || count <= 3 || split_local == 0 || split_local >= count - 1 {
            if max_err > max_err_tol * 2.0 {
                warnings.push(ThinningWarning {
                    kind: AutomationWarningKind::HighFitResidual,
                    point_index: first,
                    detail: format!("贝塞尔拟合残差偏高：{:.5}", max_err),
                });
            }
            raw_segments.push(make_segment_from_ctrl(
                ctrl,
                config.continuity,
                max_err,
                first,
                last,
                config.clamp_control_handles,
                warnings,
            ));
        } else {
            let split_idx = first + split_local;
            let t_center_vec = vec_sub(pts[split_idx - 1], pts[split_idx + 1]);
            let t_center = vec_normalize(t_center_vec);
            let t_center_neg = (-t_center.0, -t_center.1);
            stack.push((split_idx, last, t_center_neg, t_hat2));
            stack.push((first, split_idx, t_hat1, t_center));
        }
    }

    raw_segments.sort_by_key(|s| (s.source_start_idx, s.source_end_idx));
    Ok(raw_segments)
}

pub fn fit_catmull_rom_beziers(
    points: &[AutomationPoint],
    tension: f64,
    continuity: ContinuityClass,
    clamp_handles: bool,
    warnings: &mut Vec<ThinningWarning>,
) -> Result<Vec<CubicBezierSegment>, ThinningSpecError> {
    if points.len() < 2 {
        return Err(ThinningSpecError::InsufficientPoints {
            required: 2,
            actual: points.len(),
        });
    }
    let scale = (1.0 - tension * 0.5).clamp(0.1, 1.0) / 6.0;
    let n = points.len();
    let mut segments = Vec::with_capacity(n - 1);
    for i in 0..(n - 1) {
        let p0 = if i == 0 { &points[0] } else { &points[i - 1] };
        let p1 = &points[i];
        let p2 = &points[i + 1];
        let p3 = if i + 2 >= n {
            &points[n - 1]
        } else {
            &points[i + 2]
        };
        let c1 = (
            p1.time_sec + (p2.time_sec - p0.time_sec) * scale,
            p1.value + (p2.value - p0.value) * scale,
        );
        let c2 = (
            p2.time_sec - (p3.time_sec - p1.time_sec) * scale,
            p2.value - (p3.value - p1.value) * scale,
        );
        segments.push(make_segment_from_ctrl(
            [(p1.time_sec, p1.value), c1, c2, (p2.time_sec, p2.value)],
            continuity,
            0.0,
            i,
            i + 1,
            clamp_handles,
            warnings,
        ));
    }
    Ok(segments)
}

pub fn fit_linear_chord_beziers(points: &[AutomationPoint]) -> Vec<CubicBezierSegment> {
    if points.len() < 2 {
        return Vec::new();
    }
    let mut segments = Vec::with_capacity(points.len() - 1);
    for i in 0..(points.len() - 1) {
        let a = &points[i];
        let b = &points[i + 1];
        let dt = b.time_sec - a.time_sec;
        let dv = b.value - a.value;
        segments.push(CubicBezierSegment {
            start_time: a.time_sec,
            start_value: a.value,
            ctrl1_time: a.time_sec + dt / 3.0,
            ctrl1_value: a.value + dv / 3.0,
            ctrl2_time: a.time_sec + 2.0 * dt / 3.0,
            ctrl2_value: a.value + 2.0 * dv / 3.0,
            end_time: b.time_sec,
            end_value: b.value,
            continuity: ContinuityClass::C0Positional,
            fit_error: 0.0,
            source_start_idx: i,
            source_end_idx: i + 1,
        });
    }
    segments
}

pub fn fit_quadratic_elevated_beziers(
    points: &[AutomationPoint],
    continuity: ContinuityClass,
    clamp_handles: bool,
    warnings: &mut Vec<ThinningWarning>,
) -> Vec<CubicBezierSegment> {
    if points.len() < 2 {
        return Vec::new();
    }
    if points.len() == 2 {
        return fit_linear_chord_beziers(points);
    }
    let mut segments = Vec::with_capacity(points.len() - 1);
    for i in 0..(points.len() - 1) {
        let p0 = (points[i].time_sec, points[i].value);
        let p2 = (points[i + 1].time_sec, points[i + 1].value);
        let q = if i + 2 < points.len() {
            let p_next = (points[i + 2].time_sec, points[i + 2].value);
            (0.5 * (p0.0 + p2.0), (p2.1 - 0.15 * (p_next.1 - p0.1)))
        } else {
            (0.5 * (p0.0 + p2.0), 0.5 * (p0.1 + p2.1))
        };
        let c1 = (
            p0.0 + (2.0 / 3.0) * (q.0 - p0.0),
            p0.1 + (2.0 / 3.0) * (q.1 - p0.1),
        );
        let c2 = (
            p2.0 + (2.0 / 3.0) * (q.0 - p2.0),
            p2.1 + (2.0 / 3.0) * (q.1 - p2.1),
        );
        segments.push(make_segment_from_ctrl(
            [p0, c1, c2, p2],
            continuity,
            0.0,
            i,
            i + 1,
            clamp_handles,
            warnings,
        ));
    }
    segments
}

pub fn enforce_segment_continuity(
    segments: &mut [CubicBezierSegment],
    continuity: ContinuityClass,
) {
    if segments.len() < 2 {
        return;
    }
    match continuity {
        ContinuityClass::Discontinuous | ContinuityClass::C0Positional => {}
        ContinuityClass::G1Tangent | ContinuityClass::C1Velocity | ContinuityClass::G2Curvature => {
            for i in 0..(segments.len() - 1) {
                let left_end = (segments[i].end_time, segments[i].end_value);
                let left_c2 = (segments[i].ctrl2_time, segments[i].ctrl2_value);
                let right_c1 = (segments[i + 1].ctrl1_time, segments[i + 1].ctrl1_value);
                let v_in = vec_sub(left_end, left_c2);
                let v_out = vec_sub(right_c1, left_end);
                let l_in = vec_len(v_in);
                let l_out = vec_len(v_out);
                if l_in <= 1.0e-9 || l_out <= 1.0e-9 {
                    continue;
                }
                if continuity == ContinuityClass::C1Velocity {
                    let avg_x = 0.5 * (v_in.0 + v_out.0);
                    let avg_y = 0.5 * (v_in.1 + v_out.1);
                    let clamped_avg_x = avg_x.max(0.0);
                    segments[i].ctrl2_time =
                        (left_end.0 - clamped_avg_x).max(segments[i].start_time);
                    segments[i].ctrl2_value = left_end.1 - avg_y;
                    segments[i + 1].ctrl1_time =
                        (left_end.0 + clamped_avg_x).min(segments[i + 1].end_time);
                    segments[i + 1].ctrl1_value = left_end.1 + avg_y;
                } else {
                    let dir = vec_normalize(vec_add(vec_normalize(v_in), vec_normalize(v_out)));
                    let safe_dir_x = dir.0.max(0.0);
                    let norm_dir = vec_normalize((safe_dir_x, dir.1));
                    segments[i].ctrl2_time =
                        (left_end.0 - norm_dir.0 * l_in).max(segments[i].start_time);
                    segments[i].ctrl2_value = left_end.1 - norm_dir.1 * l_in;
                    segments[i + 1].ctrl1_time =
                        (left_end.0 + norm_dir.0 * l_out).min(segments[i + 1].end_time);
                    segments[i + 1].ctrl1_value = left_end.1 + norm_dir.1 * l_out;
                }
            }
        }
    }
}

pub fn evaluate_piecewise_beziers(segments: &[CubicBezierSegment], time_sec: f64) -> f64 {
    if segments.is_empty() {
        return 0.0;
    }
    if time_sec <= segments[0].start_time {
        return segments[0].start_value;
    }
    let last = &segments[segments.len() - 1];
    if time_sec >= last.end_time {
        return last.end_value;
    }
    let idx = segments
        .binary_search_by(|seg| {
            if seg.end_time < time_sec {
                std::cmp::Ordering::Less
            } else if seg.start_time > time_sec {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .unwrap_or_else(|pos| pos.min(segments.len() - 1));
    segments[idx].evaluate_value_at_time(time_sec)
}

pub fn evaluate_piecewise_linear(points: &[AutomationPoint], time_sec: f64) -> f64 {
    if points.is_empty() {
        return 0.0;
    }
    if time_sec <= points[0].time_sec {
        return points[0].value;
    }
    let last = &points[points.len() - 1];
    if time_sec >= last.time_sec {
        return last.value;
    }
    let pos = points.partition_point(|p| p.time_sec < time_sec);
    let idx = pos.clamp(1, points.len() - 1);
    let a = &points[idx - 1];
    let b = &points[idx];
    let dt = b.time_sec - a.time_sec;
    if dt <= 1.0e-12 {
        return a.value;
    }
    let ratio = ((time_sec - a.time_sec) / dt).clamp(0.0, 1.0);
    a.value + (b.value - a.value) * ratio
}

fn trapezoidal_area(points: &[AutomationPoint], domain: &ParameterDomain) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let mut area = 0.0;
    for pair in points.windows(2) {
        let dt = (pair[1].time_sec - pair[0].time_sec).max(0.0);
        let y0 = domain.normalize_value(pair[0].value);
        let y1 = domain.normalize_value(pair[1].value);
        area += 0.5 * (y0 + y1) * dt;
    }
    area
}

pub fn grade_from_error(max_err: f64, rmse: f64) -> QualityGrade {
    if max_err <= 0.005 && rmse <= 0.0025 {
        QualityGrade::Master
    } else if max_err <= 0.015 && rmse <= 0.008 {
        QualityGrade::Studio
    } else if max_err <= 0.035 && rmse <= 0.018 {
        QualityGrade::Standard
    } else if max_err <= 0.08 && rmse <= 0.04 {
        QualityGrade::Draft
    } else {
        QualityGrade::Rejected
    }
}

pub fn compute_reduction_metrics(
    raw_points: &[AutomationPoint],
    reduced_points: &[AutomationPoint],
    bezier_segments: &[CubicBezierSegment],
    domain: &ParameterDomain,
    kept_indices: &[usize],
) -> ReductionMetrics {
    let raw_count = raw_points.len();
    let reduced_count = reduced_points.len();
    let compression_ratio = if reduced_count == 0 {
        0.0
    } else {
        raw_count as f64 / reduced_count as f64
    };
    let reduction_percent = if raw_count == 0 {
        0.0
    } else {
        ((raw_count.saturating_sub(reduced_count)) as f64 / raw_count as f64) * 100.0
    };

    let mut abs_errors = Vec::with_capacity(raw_count);
    let mut sq_sum = 0.0_f64;
    let mut abs_sum = 0.0_f64;
    let mut signed_sum = 0.0_f64;
    let mut max_abs = 0.0_f64;

    for pt in raw_points {
        let orig_n = domain.normalize_value(pt.value);
        let recon_val = if !bezier_segments.is_empty() {
            evaluate_piecewise_beziers(bezier_segments, pt.time_sec)
        } else {
            evaluate_piecewise_linear(reduced_points, pt.time_sec)
        };
        let recon_n = domain.normalize_value(recon_val);
        let signed = recon_n - orig_n;
        let abs_e = signed.abs();
        if abs_e > max_abs {
            max_abs = abs_e;
        }
        sq_sum += abs_e * abs_e;
        abs_sum += abs_e;
        signed_sum += signed;
        abs_errors.push(abs_e);
    }

    let denom = raw_count.max(1) as f64;
    let rmse = (sq_sum / denom).sqrt();
    let mae = abs_sum / denom;
    let mean_signed = signed_sum / denom;

    abs_errors.sort_by(|a, b| a.total_cmp(b));
    let p95_idx = ((abs_errors.len().saturating_sub(1)) as f64 * 0.95).round() as usize;
    let p95 = abs_errors.get(p95_idx).copied().unwrap_or(0.0);

    let orig_area = trapezoidal_area(raw_points, domain);
    let recon_area = trapezoidal_area(reduced_points, domain);
    let area_ratio = if orig_area <= 1.0e-12 {
        1.0
    } else {
        (recon_area / orig_area).clamp(0.0, 2.0)
    };

    let norm_raw = normalize_points(raw_points, domain);
    let extrema_all = detect_extrema_indices(&norm_raw);
    let kept_set: BTreeSet<usize> = kept_indices.iter().copied().collect();
    let extrema_preserved = extrema_all.iter().filter(|i| kept_set.contains(i)).count();

    let byte_per_point = 32_usize;
    let estimated_byte_savings = raw_count.saturating_sub(reduced_count) * byte_per_point;
    let quality_grade = grade_from_error(max_abs, rmse);

    ReductionMetrics {
        raw_count,
        reduced_point_count: reduced_count,
        bezier_segment_count: bezier_segments.len(),
        compression_ratio,
        reduction_percent,
        max_abs_error: max_abs,
        rmse_error: rmse,
        mae_error: mae,
        mean_signed_error: mean_signed,
        p95_abs_error: p95,
        area_preservation_ratio: area_ratio,
        extrema_preserved,
        extrema_total: extrema_all.len(),
        estimated_byte_savings,
        quality_grade,
    }
}

fn quantize_value(value: f64, domain: &ParameterDomain, step: f64) -> f64 {
    if step <= 0.0 {
        return value;
    }
    let norm = domain.normalize_value(value);
    let snapped = (norm / step).round() * step;
    domain.denormalize_value(snapped.clamp(0.0, 1.0))
}

fn enforce_budget_by_rdp_or_vw(
    norm: &[NormalizedPoint],
    initial_kept: Vec<usize>,
    config: &ThinningConfig,
    mandatory_anchors: &BTreeSet<usize>,
    warnings: &mut Vec<ThinningWarning>,
) -> Vec<usize> {
    if initial_kept.len() <= config.max_output_points {
        return initial_kept;
    }
    warnings.push(ThinningWarning {
        kind: AutomationWarningKind::BudgetTruncated,
        point_index: 0,
        detail: format!(
            "抽稀点数 {} 超出预算上限 {}，启动自适应预算压缩",
            initial_kept.len(),
            config.max_output_points
        ),
    });
    let mut lo = config.epsilon.max(1.0e-5);
    let mut hi = 1.0_f64;
    let mut best = initial_kept;
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        let candidate = rdp_keep_indices(
            norm,
            mid,
            config.distance_mode,
            config.time_weight,
            config.value_weight,
            mandatory_anchors,
        );
        if candidate.len() <= config.max_output_points {
            best = candidate;
            hi = mid;
        } else {
            lo = mid;
        }
    }
    if best.len() > config.max_output_points {
        let target = config.max_output_points.max(2);
        let vw = visvalingam_whyatt_keep_indices(norm, target, f64::INFINITY, &BTreeSet::new());
        return vw;
    }
    best
}

pub fn execute_thinning_pipeline(
    lane_id: &str,
    domain: &ParameterDomain,
    raw_points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<AutomationThinningResult, ThinningSpecError> {
    domain.validate()?;
    config.validate()?;
    if raw_points.is_empty() {
        return Err(ThinningSpecError::EmptyPointCloud);
    }

    let mut warnings = Vec::new();
    let mut telemetry = Vec::new();

    let sanitized = sanitize_point_cloud(raw_points, config, &mut warnings)?;
    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::PreSanitize,
        input_count: raw_points.len(),
        output_count: sanitized.len(),
        removed_count: raw_points.len().saturating_sub(sanitized.len()),
        max_error: 0.0,
    });

    let denoised = reject_outliers(
        &sanitized,
        domain,
        config.outlier_z_threshold,
        &mut warnings,
    );
    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::OutlierReject,
        input_count: sanitized.len(),
        output_count: denoised.len(),
        removed_count: sanitized.len().saturating_sub(denoised.len()),
        max_error: 0.0,
    });

    let norm = normalize_points(&denoised, domain);
    let radial_kept = radial_distance_filter(
        &norm,
        config.radial_min_dist,
        config.preserve_locked_anchors,
    );
    let radial_points: Vec<AutomationPoint> =
        radial_kept.iter().map(|&i| denoised[i].clone()).collect();
    let radial_norm = normalize_points(&radial_points, domain);
    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::RadialPrefilter,
        input_count: denoised.len(),
        output_count: radial_points.len(),
        removed_count: denoised.len().saturating_sub(radial_points.len()),
        max_error: config.radial_min_dist,
    });

    let corners = detect_corner_anchors(&radial_points, &radial_norm, config);
    let mut mandatory_anchors = BTreeSet::new();
    if config.preserve_endpoints && !radial_points.is_empty() {
        mandatory_anchors.insert(0);
        mandatory_anchors.insert(radial_points.len() - 1);
    }
    if config.preserve_locked_anchors {
        for (i, pt) in radial_points.iter().enumerate() {
            if pt.is_locked_anchor {
                mandatory_anchors.insert(i);
            }
        }
    }
    if config.preserve_extrema {
        for idx in detect_extrema_indices(&radial_norm) {
            mandatory_anchors.insert(idx);
        }
    }
    for corner in &corners {
        mandatory_anchors.insert(corner.index);
        warnings.push(ThinningWarning {
            kind: AutomationWarningKind::SharpCornerSplit,
            point_index: corner.index,
            detail: format!("保留尖锐拐角，转角 {:.1} 度", corner.angle_deg),
        });
    }
    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::CornerAnchor,
        input_count: radial_points.len(),
        output_count: mandatory_anchors.len(),
        removed_count: 0,
        max_error: 0.0,
    });

    let kept_local = match config.algorithm {
        ThinningAlgorithmKind::RadialDistance => (0..radial_points.len()).collect(),
        ThinningAlgorithmKind::RamerDouglasPeucker
        | ThinningAlgorithmKind::PerpendicularDistance
        | ThinningAlgorithmKind::HybridRdpBezier => {
            let mode = if config.algorithm == ThinningAlgorithmKind::PerpendicularDistance {
                MetricDistanceMode::EuclideanNormalized
            } else {
                config.distance_mode
            };
            rdp_keep_indices(
                &radial_norm,
                config.epsilon,
                mode,
                config.time_weight,
                config.value_weight,
                &mandatory_anchors,
            )
        }
        ThinningAlgorithmKind::VisvalingamWhyatt => {
            let area_thr = config.epsilon * config.epsilon * 0.5;
            visvalingam_whyatt_keep_indices(
                &radial_norm,
                config.max_output_points.min(radial_points.len()),
                area_thr,
                &mandatory_anchors,
            )
        }
    };
    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::DouglasPeucker,
        input_count: radial_points.len(),
        output_count: kept_local.len(),
        removed_count: radial_points.len().saturating_sub(kept_local.len()),
        max_error: config.epsilon,
    });

    let budgeted_local = enforce_budget_by_rdp_or_vw(
        &radial_norm,
        kept_local.clone(),
        config,
        &mandatory_anchors,
        &mut warnings,
    );
    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::BudgetClamp,
        input_count: kept_local.len(),
        output_count: budgeted_local.len(),
        removed_count: kept_local.len().saturating_sub(budgeted_local.len()),
        max_error: 0.0,
    });

    let mut reduced_points: Vec<AutomationPoint> = budgeted_local
        .iter()
        .map(|&i| radial_points[i].clone())
        .collect();

    if config.quantization_step > 0.0 || domain.scale_kind == ParameterScaleKind::SteppedDiscrete {
        let step = if config.quantization_step > 0.0 {
            config.quantization_step
        } else {
            1.0 / 127.0
        };
        for pt in &mut reduced_points {
            pt.value = quantize_value(pt.value, domain, step);
        }
        warnings.push(ThinningWarning {
            kind: AutomationWarningKind::SteppedSnapApplied,
            point_index: 0,
            detail: format!("已按步长 {:.5} 执行参数值量化", step),
        });
    }

    if reduced_points.len() == 2
        && (reduced_points[0].value - reduced_points[1].value).abs() <= 1.0e-9
    {
        warnings.push(ThinningWarning {
            kind: AutomationWarningKind::FlatRegionCollapsed,
            point_index: 0,
            detail: String::from("平坦自动化区间已折叠为起止双端点"),
        });
    }

    let mut bezier_segments = if reduced_points.len() >= 2 {
        match config.bezier_mode {
            BezierFitMode::LinearChord => fit_linear_chord_beziers(&reduced_points),
            BezierFitMode::QuadraticConstrained => fit_quadratic_elevated_beziers(
                &reduced_points,
                config.continuity,
                config.clamp_control_handles,
                &mut warnings,
            ),
            BezierFitMode::CubicCatmullRom => fit_catmull_rom_beziers(
                &reduced_points,
                config.tangent_tension,
                config.continuity,
                config.clamp_control_handles,
                &mut warnings,
            )?,
            BezierFitMode::CubicSchneider | BezierFitMode::HybridPiecewise => {
                fit_cubic_bezier_schneider(&denoised, config, &mut warnings)?
            }
        }
    } else {
        Vec::new()
    };

    enforce_segment_continuity(&mut bezier_segments, config.continuity);

    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::BezierFit,
        input_count: reduced_points.len(),
        output_count: bezier_segments.len(),
        removed_count: 0,
        max_error: bezier_segments
            .iter()
            .map(|s| s.fit_error)
            .fold(0.0_f64, f64::max),
    });

    let kept_indices: Vec<usize> = budgeted_local
        .iter()
        .filter_map(|&li| radial_kept.get(li).copied())
        .collect();

    let metrics = compute_reduction_metrics(
        &denoised,
        &reduced_points,
        &bezier_segments,
        domain,
        &kept_indices,
    );

    telemetry.push(StageTelemetry {
        stage: ThinningStageKind::PostAudit,
        input_count: reduced_points.len(),
        output_count: reduced_points.len(),
        removed_count: 0,
        max_error: metrics.max_abs_error,
    });

    Ok(AutomationThinningResult {
        lane_id: lane_id.to_string(),
        domain: domain.clone(),
        reduced_points,
        bezier_segments,
        corners,
        kept_indices,
        warnings,
        stage_telemetry: telemetry,
        metrics,
    })
}

pub fn execute_batch_thinning(
    inputs: &[BatchThinningLaneInput],
    default_config: &ThinningConfig,
) -> Result<BatchThinningSummary, ThinningSpecError> {
    default_config.validate()?;
    let mut lane_results: BTreeMap<String, AutomationThinningResult> = BTreeMap::new();
    let mut total_raw = 0_usize;
    let mut total_reduced = 0_usize;
    let mut total_beziers = 0_usize;
    let mut worst_err = -1.0_f64;
    let mut worst_lane = None;
    let mut grades: BTreeMap<QualityGrade, usize> = BTreeMap::new();

    for item in inputs {
        if lane_results.contains_key(&item.lane_id) {
            return Err(ThinningSpecError::DuplicateLaneId {
                lane_id: item.lane_id.clone(),
            });
        }
        let cfg = item.config_override.as_ref().unwrap_or(default_config);
        let result = execute_thinning_pipeline(&item.lane_id, &item.domain, &item.points, cfg)?;
        total_raw += result.metrics.raw_count;
        total_reduced += result.metrics.reduced_point_count;
        total_beziers += result.metrics.bezier_segment_count;
        if result.metrics.max_abs_error > worst_err {
            worst_err = result.metrics.max_abs_error;
            worst_lane = Some(item.lane_id.clone());
        }
        *grades.entry(result.metrics.quality_grade).or_insert(0) += 1;
        lane_results.insert(item.lane_id.clone(), result);
    }

    let overall_ratio = if total_reduced == 0 {
        0.0
    } else {
        total_raw as f64 / total_reduced as f64
    };

    Ok(BatchThinningSummary {
        lane_results,
        total_raw_points: total_raw,
        total_reduced_points: total_reduced,
        total_bezier_segments: total_beziers,
        overall_compression_ratio: overall_ratio,
        worst_max_error: worst_err.max(0.0),
        worst_lane_id: worst_lane,
        grade_distribution: grades,
    })
}

pub fn sweep_epsilon_curve(
    lane_id: &str,
    domain: &ParameterDomain,
    points: &[AutomationPoint],
    base_config: &ThinningConfig,
    epsilons: &[f64],
) -> Result<Vec<ToleranceSweepSample>, ThinningSpecError> {
    let mut samples = Vec::with_capacity(epsilons.len());
    for &eps in epsilons {
        let mut cfg = base_config.clone();
        cfg.epsilon = eps;
        cfg.bezier_max_error = (eps * 1.5).max(1.0e-4);
        let res = execute_thinning_pipeline(lane_id, domain, points, &cfg)?;
        samples.push(ToleranceSweepSample {
            epsilon: eps,
            reduced_count: res.metrics.reduced_point_count,
            bezier_count: res.metrics.bezier_segment_count,
            max_error: res.metrics.max_abs_error,
            rmse: res.metrics.rmse_error,
            grade: res.metrics.quality_grade,
        });
    }
    Ok(samples)
}

pub fn select_optimal_epsilon_for_error(
    samples: &[ToleranceSweepSample],
    max_error_limit: f64,
) -> Option<ToleranceSweepSample> {
    samples
        .iter()
        .filter(|s| s.max_error <= max_error_limit)
        .min_by_key(|s| (s.reduced_count, s.bezier_count))
        .cloned()
}

pub fn compare_thinning_results(
    baseline: &AutomationThinningResult,
    candidate: &AutomationThinningResult,
    max_allowed_regression: f64,
) -> DiffComparisonReport {
    let base_count = baseline.metrics.reduced_point_count;
    let cand_count = candidate.metrics.reduced_point_count;
    let point_delta = cand_count as isize - base_count as isize;
    let max_value_diff = (candidate.metrics.max_abs_error - baseline.metrics.max_abs_error).abs();
    let rmse_diff = candidate.metrics.rmse_error - baseline.metrics.rmse_error;
    let passes = candidate.metrics.max_abs_error
        <= baseline.metrics.max_abs_error + max_allowed_regression
        && candidate.metrics.quality_grade.rank()
            >= baseline.metrics.quality_grade.rank().saturating_sub(1);
    let summary_zh = if passes {
        format!(
            "回归对比通过：点数变化 {:+}，最大误差差值 {:.5}，RMSE 变化 {:+.5}",
            point_delta, max_value_diff, rmse_diff
        )
    } else {
        format!(
            "回归对比未通过：候选误差超限，点数变化 {:+}，最大误差差值 {:.5}",
            point_delta, max_value_diff
        )
    };
    DiffComparisonReport {
        baseline_count: base_count,
        candidate_count: cand_count,
        point_delta,
        max_value_diff,
        rmse_diff,
        passes_regression_gate: passes,
        summary_zh,
    }
}

pub fn audit_batch_against_policy(
    summary: &BatchThinningSummary,
    guard: &ThinningPolicyGuard,
) -> PolicyAuditReport {
    let mut violations = Vec::new();
    let mut passed_lanes = 0_usize;
    for (lane_id, res) in &summary.lane_results {
        let mut lane_ok = true;
        if res.metrics.compression_ratio < guard.min_compression_ratio {
            lane_ok = false;
            violations.push(format!(
                "轨道 {} 压缩比 {:.2} 低于最低要求 {:.2}",
                lane_id, res.metrics.compression_ratio, guard.min_compression_ratio
            ));
        }
        if res.metrics.max_abs_error > guard.max_allowed_error {
            lane_ok = false;
            violations.push(format!(
                "轨道 {} 最大误差 {:.5} 超过上限 {:.5}",
                lane_id, res.metrics.max_abs_error, guard.max_allowed_error
            ));
        }
        if res.metrics.rmse_error > guard.max_allowed_rmse {
            lane_ok = false;
            violations.push(format!(
                "轨道 {} 均方根误差 {:.5} 超过上限 {:.5}",
                lane_id, res.metrics.rmse_error, guard.max_allowed_rmse
            ));
        }
        if res.metrics.quality_grade.rank() < guard.min_quality_grade.rank() {
            lane_ok = false;
            violations.push(format!(
                "轨道 {} 质量等级 {} 低于要求 {}",
                lane_id,
                res.metrics.quality_grade.label_zh(),
                guard.min_quality_grade.label_zh()
            ));
        }
        if res.metrics.reduced_point_count > guard.max_points_per_lane {
            lane_ok = false;
            violations.push(format!(
                "轨道 {} 输出点数 {} 超过单轨上限 {}",
                lane_id, res.metrics.reduced_point_count, guard.max_points_per_lane
            ));
        }
        if guard.require_endpoint_lock && res.reduced_points.len() >= 2 {
            let first_ok = res.kept_indices.first().copied() == Some(0);
            let last_ok =
                res.kept_indices.last().copied().unwrap_or(0) >= res.reduced_points.len() - 1;
            if !first_ok || !last_ok {
                lane_ok = false;
                violations.push(format!("轨道 {} 未完整保留起止端点锚点", lane_id));
            }
        }
        if lane_ok {
            passed_lanes += 1;
        }
    }
    PolicyAuditReport {
        compliant: violations.is_empty(),
        violations,
        checked_lanes: summary.lane_results.len(),
        passed_lanes,
    }
}

pub fn fnv1a_64_hash_lane(result: &AutomationThinningResult) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for byte in result.lane_id.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(prime);
    }
    for pt in &result.reduced_points {
        for byte in pt.time_sec.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(prime);
        }
        for byte in pt.value.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(prime);
        }
    }
    for seg in &result.bezier_segments {
        for byte in seg.ctrl1_time.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(prime);
        }
        for byte in seg.ctrl1_value.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(prime);
        }
        for byte in seg.ctrl2_time.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(prime);
        }
        for byte in seg.ctrl2_value.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(prime);
        }
    }
    hash
}

pub fn build_lane_snapshot(result: &AutomationThinningResult) -> LaneArchiveSnapshot {
    LaneArchiveSnapshot {
        schema_version: 1,
        lane_id: result.lane_id.clone(),
        point_count: result.metrics.reduced_point_count,
        segment_count: result.metrics.bezier_segment_count,
        checksum_fnv64: fnv1a_64_hash_lane(result),
        compression_ratio: result.metrics.compression_ratio,
        quality_grade: result.metrics.quality_grade,
    }
}

pub fn format_result_summary_zh(result: &AutomationThinningResult) -> String {
    format!(
        "轨道 [{}] 抽稀完成：原始 {} 点 -> 精简 {} 点（{} 段贝塞尔曲线），压缩比 {:.2}x，缩减 {:.1}%，最大误差 {:.5}，RMSE {:.5}，质量等级：{}",
        result.lane_id,
        result.metrics.raw_count,
        result.metrics.reduced_point_count,
        result.metrics.bezier_segment_count,
        result.metrics.compression_ratio,
        result.metrics.reduction_percent,
        result.metrics.max_abs_error,
        result.metrics.rmse_error,
        result.metrics.quality_grade.label_zh()
    )
}

#[cfg(test)]
mod tests;
