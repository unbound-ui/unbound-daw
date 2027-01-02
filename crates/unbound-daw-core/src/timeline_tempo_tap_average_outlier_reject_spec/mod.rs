use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const MAD_NORMAL_SCALE: f64 = 1.4826;
const MIN_ALLOWED_BPM_FLOOR: f64 = 5.0;
const MAX_ALLOWED_BPM_CEIL: f64 = 999.0;
const MAX_WINDOW_CAPACITY: usize = 128;
const MAX_AUDIT_ENTRIES: usize = 512;
const MAX_UNDO_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum TapTempoError {
    NonFiniteParameter {
        field_zh: &'static str,
    },
    InvalidBpmRange {
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidWindowCapacity {
        capacity: usize,
    },
    InvalidMinTaps {
        min_taps: usize,
        max_taps: usize,
    },
    InvalidTimeoutUs {
        timeout_us: u64,
    },
    InvalidDebounceUs {
        debounce_us: u64,
        timeout_us: u64,
    },
    InvalidWeightParameter {
        detail_zh: &'static str,
    },
    InvalidOutlierThreshold {
        detail_zh: &'static str,
    },
    InvalidQuantizeStep {
        step_bpm: f64,
    },
    InvalidSmoothingAlpha {
        alpha: f64,
    },
    InvalidStabilityThreshold {
        threshold_pct: f64,
    },
    InvalidSubdivisionRatio {
        numerator: u32,
        denominator: u32,
    },
    InvalidVelocity {
        velocity: f64,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    DebounceTooShort {
        interval_us: u64,
        min_interval_us: u64,
    },
    InsufficientTaps {
        count: usize,
        required: usize,
    },
    AllIntervalsRejected {
        total_intervals: usize,
    },
    SessionNotFound(u64),
    DuplicateSessionId(u64),
    RevisionConflict {
        required_rev: u64,
        current_rev: u64,
    },
    NothingToUndo,
    NothingToRedo,
}

impl TapTempoError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteParameter { field_zh } => {
                format!("参数“{}”包含非有限数值（NaN 或无穷大）", field_zh)
            }
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                format!(
                    "有效速度范围无效：下限 {:.2} BPM 至上限 {:.2} BPM 超出允许区间（{:.1} 至 {:.1} BPM）",
                    min_bpm, max_bpm, MIN_ALLOWED_BPM_FLOOR, MAX_ALLOWED_BPM_CEIL
                )
            }
            Self::InvalidWindowCapacity { capacity } => {
                format!(
                    "滑窗容量 {} 无效，必须在 2 至 {} 个间隔之间",
                    capacity, MAX_WINDOW_CAPACITY
                )
            }
            Self::InvalidMinTaps { min_taps, max_taps } => {
                format!(
                    "最小敲击次数 {} 无效，必须在 2 至 {} 之间",
                    min_taps, max_taps
                )
            }
            Self::InvalidTimeoutUs { timeout_us } => {
                format!("超时重置阈值 {} 微秒无效，必须大于 0", timeout_us)
            }
            Self::InvalidDebounceUs {
                debounce_us,
                timeout_us,
            } => {
                format!(
                    "防抖间隔 {} 微秒必须严格小于超时重置阈值 {} 微秒",
                    debounce_us, timeout_us
                )
            }
            Self::InvalidWeightParameter { detail_zh } => {
                format!("加权策略参数无效：{}", detail_zh)
            }
            Self::InvalidOutlierThreshold { detail_zh } => {
                format!("离群值剔除阈值无效：{}", detail_zh)
            }
            Self::InvalidQuantizeStep { step_bpm } => {
                format!("量化步进 {:.4} BPM 无效，必须为有限正数", step_bpm)
            }
            Self::InvalidSmoothingAlpha { alpha } => {
                format!("平滑系数 {:.4} 无效，必须在 (0.0, 1.0] 区间内", alpha)
            }
            Self::InvalidStabilityThreshold { threshold_pct } => {
                format!(
                    "稳定锁定变异系数阈值 {:.4}% 无效，必须在 (0.0, 50.0] 区间内",
                    threshold_pct
                )
            }
            Self::InvalidSubdivisionRatio {
                numerator,
                denominator,
            } => {
                format!(
                    "拍值细分比例 {}/{} 无效，分子与分母均必须大于 0",
                    numerator, denominator
                )
            }
            Self::InvalidVelocity { velocity } => {
                format!("敲击力度 {:.4} 无效，必须在 [0.0, 1.0] 区间内", velocity)
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                format!(
                    "敲击时间戳未单调递增：上一拍 {} 微秒，当前 {} 微秒",
                    previous_us, current_us
                )
            }
            Self::DebounceTooShort {
                interval_us,
                min_interval_us,
            } => {
                format!(
                    "敲击间隔 {} 微秒短于防抖下限 {} 微秒，已判定为硬件抖动",
                    interval_us, min_interval_us
                )
            }
            Self::InsufficientTaps { count, required } => {
                format!(
                    "当前有效敲击次数为 {}，至少需要 {} 次方可估算速度",
                    count, required
                )
            }
            Self::AllIntervalsRejected { total_intervals } => {
                format!(
                    "全部 {} 个敲击间隔均被离群或范围策略剔除，无法计算有效速度",
                    total_intervals
                )
            }
            Self::SessionNotFound(id) => {
                format!("找不到编号为 {} 的敲击测速会话", id)
            }
            Self::DuplicateSessionId(id) => {
                format!("敲击测速会话编号 {} 已存在，禁止重复注册", id)
            }
            Self::RevisionConflict {
                required_rev,
                current_rev,
            } => {
                format!(
                    "测速会话修订号冲突：要求修订号 {}，当前修订号 {}",
                    required_rev, current_rev
                )
            }
            Self::NothingToUndo => String::from("撤销栈为空，无可撤销的测速操作"),
            Self::NothingToRedo => String::from("重做栈为空，无可重做的测速操作"),
        }
    }
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TapTempoError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapWeightingStrategy {
    Uniform,
    LinearRecency { min_weight_ratio: f64 },
    ExponentialDecay { decay_factor: f64 },
    GaussianCentered { sigma_ratio: f64 },
    TriangularRecency,
}

impl TapWeightingStrategy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Uniform => "等权平均",
            Self::LinearRecency { .. } => "线性近因加权",
            Self::ExponentialDecay { .. } => "指数衰减加权",
            Self::GaussianCentered { .. } => "高斯居中加权",
            Self::TriangularRecency => "三角近因加权",
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        match *self {
            Self::Uniform | Self::TriangularRecency => Ok(()),
            Self::LinearRecency { min_weight_ratio } => {
                if !min_weight_ratio.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "线性近因最小权重比",
                    });
                }
                if !(0.05..=1.0).contains(&min_weight_ratio) {
                    return Err(TapTempoError::InvalidWeightParameter {
                        detail_zh: "线性近因最小权重比必须在 [0.05, 1.0] 区间内",
                    });
                }
                Ok(())
            }
            Self::ExponentialDecay { decay_factor } => {
                if !decay_factor.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "指数衰减因子",
                    });
                }
                if !(0.1..=1.0).contains(&decay_factor) {
                    return Err(TapTempoError::InvalidWeightParameter {
                        detail_zh: "指数衰减因子必须在 [0.1, 1.0] 区间内",
                    });
                }
                Ok(())
            }
            Self::GaussianCentered { sigma_ratio } => {
                if !sigma_ratio.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "高斯分布标准差比例",
                    });
                }
                if !(0.1..=2.0).contains(&sigma_ratio) {
                    return Err(TapTempoError::InvalidWeightParameter {
                        detail_zh: "高斯分布标准差比例必须在 [0.1, 2.0] 区间内",
                    });
                }
                Ok(())
            }
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Uniform => 1,
            Self::LinearRecency { .. } => 2,
            Self::ExponentialDecay { .. } => 3,
            Self::GaussianCentered { .. } => 4,
            Self::TriangularRecency => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlierRejectionMethod {
    None,
    MedianAbsoluteDeviation { threshold_sigma: f64 },
    InterquartileRange { fence_multiplier: f64 },
    ZScore { max_z: f64 },
    RelativeMedianBand { max_deviation_ratio: f64 },
    TrimmedMean { trim_fraction: f64 },
}

impl OutlierRejectionMethod {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "不剔除离群值",
            Self::MedianAbsoluteDeviation { .. } => "中位数绝对偏差（MAD）",
            Self::InterquartileRange { .. } => "四分位距围栏（IQR）",
            Self::ZScore { .. } => "标准分（Z-Score）",
            Self::RelativeMedianBand { .. } => "相对中位数带宽",
            Self::TrimmedMean { .. } => "双端截尾均值",
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        match *self {
            Self::None => Ok(()),
            Self::MedianAbsoluteDeviation { threshold_sigma } => {
                if !threshold_sigma.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "MAD 离群阈值倍数",
                    });
                }
                if !(0.5..=10.0).contains(&threshold_sigma) {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        detail_zh: "MAD 离群阈值倍数必须在 [0.5, 10.0] 区间内",
                    });
                }
                Ok(())
            }
            Self::InterquartileRange { fence_multiplier } => {
                if !fence_multiplier.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "IQR 围栏倍率",
                    });
                }
                if !(0.5..=5.0).contains(&fence_multiplier) {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        detail_zh: "IQR 围栏倍率必须在 [0.5, 5.0] 区间内",
                    });
                }
                Ok(())
            }
            Self::ZScore { max_z } => {
                if !max_z.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "Z-Score 上限阈值",
                    });
                }
                if !(0.5..=6.0).contains(&max_z) {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        detail_zh: "Z-Score 上限阈值必须在 [0.5, 6.0] 区间内",
                    });
                }
                Ok(())
            }
            Self::RelativeMedianBand {
                max_deviation_ratio,
            } => {
                if !max_deviation_ratio.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "相对中位数最大偏差比",
                    });
                }
                if !(0.02..=0.95).contains(&max_deviation_ratio) {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        detail_zh: "相对中位数最大偏差比必须在 [0.02, 0.95] 区间内",
                    });
                }
                Ok(())
            }
            Self::TrimmedMean { trim_fraction } => {
                if !trim_fraction.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "截尾比例",
                    });
                }
                if !(0.01..=0.40).contains(&trim_fraction) {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        detail_zh: "双端截尾比例必须在 [0.01, 0.40] 区间内",
                    });
                }
                Ok(())
            }
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::None => 1,
            Self::MedianAbsoluteDeviation { .. } => 2,
            Self::InterquartileRange { .. } => 3,
            Self::ZScore { .. } => 4,
            Self::RelativeMedianBand { .. } => 5,
            Self::TrimmedMean { .. } => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapSubdivisionBasis {
    QuarterNote,
    EighthNote,
    DottedQuarter,
    HalfNote,
    Custom { numerator: u32, denominator: u32 },
}

impl TapSubdivisionBasis {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::QuarterNote => "四分音符（1:1）",
            Self::EighthNote => "八分音符（1:2）",
            Self::DottedQuarter => "附点四分音符（3:2）",
            Self::HalfNote => "二分音符（2:1）",
            Self::Custom { .. } => "自定义拍值比例",
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        match *self {
            Self::Custom {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(TapTempoError::InvalidSubdivisionRatio {
                        numerator,
                        denominator,
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn quarter_beat_factor(&self) -> Result<f64, TapTempoError> {
        self.validate()?;
        let factor = match *self {
            Self::QuarterNote => 1.0,
            Self::EighthNote => 0.5,
            Self::DottedQuarter => 1.5,
            Self::HalfNote => 2.0,
            Self::Custom {
                numerator,
                denominator,
            } => f64::from(numerator) / f64::from(denominator),
        };
        Ok(factor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapQuantizeMode {
    Continuous,
    NearestInteger,
    HalfBpm,
    TenthBpm,
    CustomStep { step_bpm: f64 },
}

impl TapQuantizeMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Continuous => "连续浮点",
            Self::NearestInteger => "整拍四舍五入",
            Self::HalfBpm => "0.5 BPM 步进",
            Self::TenthBpm => "0.1 BPM 步进",
            Self::CustomStep { .. } => "自定义步进",
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        match *self {
            Self::CustomStep { step_bpm } => {
                if !step_bpm.is_finite() || step_bpm <= 0.0 || step_bpm > 100.0 {
                    return Err(TapTempoError::InvalidQuantizeStep { step_bpm });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OctaveErrorPolicy {
    Ignore,
    FoldToRange,
    RejectOctaveJump { max_ratio_deviation: f64 },
}

impl OctaveErrorPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Ignore => "不处理倍频跳变",
            Self::FoldToRange => "自动倍频/半频折叠",
            Self::RejectOctaveJump { .. } => "直接剔除连击/漏击倍频跳变",
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        match *self {
            Self::RejectOctaveJump {
                max_ratio_deviation,
            } => {
                if !max_ratio_deviation.is_finite() {
                    return Err(TapTempoError::NonFiniteParameter {
                        field_zh: "倍频跳变判定容差",
                    });
                }
                if !(0.05..=0.45).contains(&max_ratio_deviation) {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        detail_zh: "倍频跳变判定容差必须在 [0.05, 0.45] 区间内",
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapSampleDisposition {
    Accepted,
    RejectedOutlierMad,
    RejectedOutlierIqr,
    RejectedOutlierZScore,
    RejectedOutlierMedianBand,
    RejectedTrimmedTail,
    RejectedOctaveJump,
    RejectedOutOfBpmRange,
}

impl TapSampleDisposition {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Accepted => "已采纳",
            Self::RejectedOutlierMad => "MAD 离群剔除",
            Self::RejectedOutlierIqr => "IQR 离群剔除",
            Self::RejectedOutlierZScore => "Z-Score 离群剔除",
            Self::RejectedOutlierMedianBand => "相对中位数越界剔除",
            Self::RejectedTrimmedTail => "双端截尾丢弃",
            Self::RejectedOctaveJump => "连击/漏击倍频剔除",
            Self::RejectedOutOfBpmRange => "超出有效 BPM 范围",
        }
    }

    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Accepted => 0,
            Self::RejectedOutlierMad => 1,
            Self::RejectedOutlierIqr => 2,
            Self::RejectedOutlierZScore => 3,
            Self::RejectedOutlierMedianBand => 4,
            Self::RejectedTrimmedTail => 5,
            Self::RejectedOctaveJump => 6,
            Self::RejectedOutOfBpmRange => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapSessionState {
    Idle,
    Collecting,
    Locked,
    TimedOut,
}

impl TapSessionState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲待命",
            Self::Collecting => "采集中",
            Self::Locked => "稳定锁定",
            Self::TimedOut => "超时已重置",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Collecting => 1,
            Self::Locked => 2,
            Self::TimedOut => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapConfidenceLevel {
    Insufficient,
    Unstable,
    Moderate,
    High,
    StudioLocked,
}

impl TapConfidenceLevel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Insufficient => "样本不足",
            Self::Unstable => "波动较大",
            Self::Moderate => "基本稳定",
            Self::High => "高度稳定",
            Self::StudioLocked => "棚录级锁定",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Insufficient => 0,
            Self::Unstable => 1,
            Self::Moderate => 2,
            Self::High => 3,
            Self::StudioLocked => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub window_size: usize,
    pub min_taps_for_estimate: usize,
    pub timeout_reset_us: u64,
    pub debounce_min_us: u64,
    pub weighting: TapWeightingStrategy,
    pub outlier_method: OutlierRejectionMethod,
    pub subdivision: TapSubdivisionBasis,
    pub quantize: TapQuantizeMode,
    pub octave_policy: OctaveErrorPolicy,
    pub smoothing_alpha: f64,
    pub stability_cv_threshold_pct: f64,
    pub use_velocity_weighting: bool,
}

impl TapTempoConfig {
    pub fn studio_default() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 320.0,
            window_size: 12,
            min_taps_for_estimate: 3,
            timeout_reset_us: 2_500_000,
            debounce_min_us: 80_000,
            weighting: TapWeightingStrategy::ExponentialDecay { decay_factor: 0.82 },
            outlier_method: OutlierRejectionMethod::MedianAbsoluteDeviation {
                threshold_sigma: 2.5,
            },
            subdivision: TapSubdivisionBasis::QuarterNote,
            quantize: TapQuantizeMode::TenthBpm,
            octave_policy: OctaveErrorPolicy::RejectOctaveJump {
                max_ratio_deviation: 0.18,
            },
            smoothing_alpha: 0.65,
            stability_cv_threshold_pct: 3.0,
            use_velocity_weighting: false,
        }
    }

    pub fn live_performance() -> Self {
        Self {
            min_bpm: 40.0,
            max_bpm: 240.0,
            window_size: 8,
            min_taps_for_estimate: 3,
            timeout_reset_us: 2_000_000,
            debounce_min_us: 100_000,
            weighting: TapWeightingStrategy::ExponentialDecay { decay_factor: 0.70 },
            outlier_method: OutlierRejectionMethod::RelativeMedianBand {
                max_deviation_ratio: 0.22,
            },
            subdivision: TapSubdivisionBasis::QuarterNote,
            quantize: TapQuantizeMode::HalfBpm,
            octave_policy: OctaveErrorPolicy::FoldToRange,
            smoothing_alpha: 0.75,
            stability_cv_threshold_pct: 4.0,
            use_velocity_weighting: true,
        }
    }

    pub fn electronic_tight() -> Self {
        Self {
            min_bpm: 60.0,
            max_bpm: 220.0,
            window_size: 16,
            min_taps_for_estimate: 4,
            timeout_reset_us: 1_800_000,
            debounce_min_us: 90_000,
            weighting: TapWeightingStrategy::LinearRecency {
                min_weight_ratio: 0.35,
            },
            outlier_method: OutlierRejectionMethod::InterquartileRange {
                fence_multiplier: 1.5,
            },
            subdivision: TapSubdivisionBasis::QuarterNote,
            quantize: TapQuantizeMode::NearestInteger,
            octave_policy: OctaveErrorPolicy::RejectOctaveJump {
                max_ratio_deviation: 0.15,
            },
            smoothing_alpha: 0.50,
            stability_cv_threshold_pct: 1.8,
            use_velocity_weighting: false,
        }
    }

    pub fn rubato_adaptive() -> Self {
        Self {
            min_bpm: 25.0,
            max_bpm: 280.0,
            window_size: 10,
            min_taps_for_estimate: 3,
            timeout_reset_us: 3_500_000,
            debounce_min_us: 75_000,
            weighting: TapWeightingStrategy::GaussianCentered { sigma_ratio: 0.55 },
            outlier_method: OutlierRejectionMethod::TrimmedMean {
                trim_fraction: 0.20,
            },
            subdivision: TapSubdivisionBasis::QuarterNote,
            quantize: TapQuantizeMode::Continuous,
            octave_policy: OctaveErrorPolicy::Ignore,
            smoothing_alpha: 0.45,
            stability_cv_threshold_pct: 5.0,
            use_velocity_weighting: false,
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        if !self.min_bpm.is_finite() {
            return Err(TapTempoError::NonFiniteParameter {
                field_zh: "最低速度下限",
            });
        }
        if !self.max_bpm.is_finite() {
            return Err(TapTempoError::NonFiniteParameter {
                field_zh: "最高速度上限",
            });
        }
        if self.min_bpm < MIN_ALLOWED_BPM_FLOOR
            || self.max_bpm > MAX_ALLOWED_BPM_CEIL
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapTempoError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !(2..=MAX_WINDOW_CAPACITY).contains(&self.window_size) {
            return Err(TapTempoError::InvalidWindowCapacity {
                capacity: self.window_size,
            });
        }
        let max_taps = self.window_size.saturating_add(1);
        if self.min_taps_for_estimate < 2 || self.min_taps_for_estimate > max_taps {
            return Err(TapTempoError::InvalidMinTaps {
                min_taps: self.min_taps_for_estimate,
                max_taps,
            });
        }
        if self.timeout_reset_us == 0 {
            return Err(TapTempoError::InvalidTimeoutUs {
                timeout_us: self.timeout_reset_us,
            });
        }
        if self.debounce_min_us >= self.timeout_reset_us {
            return Err(TapTempoError::InvalidDebounceUs {
                debounce_us: self.debounce_min_us,
                timeout_us: self.timeout_reset_us,
            });
        }
        if !self.smoothing_alpha.is_finite() {
            return Err(TapTempoError::NonFiniteParameter {
                field_zh: "平滑系数",
            });
        }
        if !(self.smoothing_alpha > 0.0 && self.smoothing_alpha <= 1.0) {
            return Err(TapTempoError::InvalidSmoothingAlpha {
                alpha: self.smoothing_alpha,
            });
        }
        if !self.stability_cv_threshold_pct.is_finite() {
            return Err(TapTempoError::NonFiniteParameter {
                field_zh: "稳定锁定变异系数阈值",
            });
        }
        if !(self.stability_cv_threshold_pct > 0.0 && self.stability_cv_threshold_pct <= 50.0) {
            return Err(TapTempoError::InvalidStabilityThreshold {
                threshold_pct: self.stability_cv_threshold_pct,
            });
        }
        self.weighting.validate()?;
        self.outlier_method.validate()?;
        self.subdivision.validate()?;
        self.quantize.validate()?;
        self.octave_policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapEvent {
    pub tap_id: u64,
    pub timestamp_us: u64,
    pub velocity_norm: Option<f64>,
    pub source_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapIntervalRecord {
    pub index: usize,
    pub from_tap_id: u64,
    pub to_tap_id: u64,
    pub raw_interval_us: u64,
    pub normalized_interval_us: f64,
    pub instant_bpm: f64,
    pub weight: f64,
    pub disposition: TapSampleDisposition,
    pub deviation_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEstimate {
    pub raw_weighted_bpm: f64,
    pub smoothed_bpm: f64,
    pub quantized_bpm: f64,
    pub weighted_interval_us: f64,
    pub median_interval_us: f64,
    pub mad_us: f64,
    pub std_dev_us: f64,
    pub cv_percent: f64,
    pub accepted_intervals: usize,
    pub rejected_intervals: usize,
    pub total_intervals: usize,
    pub confidence_score: f64,
    pub confidence_level: TapConfidenceLevel,
    pub state: TapSessionState,
    pub interval_records: Vec<TapIntervalRecord>,
    pub rejection_breakdown: BTreeMap<TapSampleDisposition, usize>,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapPhaseAlignment {
    pub last_tap_us: u64,
    pub beat_period_us: f64,
    pub predicted_next_beat_us: u64,
    pub phase_error_us: f64,
    pub phase_error_fraction: f64,
    pub is_in_phase: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapRecordOutcome {
    Debounced {
        timestamp_us: u64,
        interval_us: u64,
    },
    Collecting {
        tap_count: usize,
        required_taps: usize,
        was_timeout_reset: bool,
    },
    Estimated {
        estimate: TapTempoEstimate,
        was_timeout_reset: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapAuditEntry {
    pub seq: u64,
    pub timestamp_us: u64,
    pub summary_zh: String,
    pub state_after: TapSessionState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEngine {
    config: TapTempoConfig,
    taps: Vec<TapEvent>,
    next_tap_id: u64,
    last_estimate: Option<TapTempoEstimate>,
    state: TapSessionState,
    total_taps_received: u64,
    timeout_reset_count: u64,
    debounced_count: u64,
    audit_seq: u64,
    audit_log: Vec<TapAuditEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapRegistryAuditReport {
    pub revision: u64,
    pub total_sessions: usize,
    pub locked_sessions: usize,
    pub collecting_sessions: usize,
    pub idle_sessions: usize,
    pub timed_out_sessions: usize,
    pub session_ids: BTreeSet<u64>,
    pub session_bpm_map: BTreeMap<u64, f64>,
    pub registry_fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
struct TapRegistrySnapshot {
    revision: u64,
    sessions: BTreeMap<u64, TapTempoEngine>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoSessionRegistry {
    revision: u64,
    sessions: BTreeMap<u64, TapTempoEngine>,
    undo_stack: Vec<TapRegistrySnapshot>,
    redo_stack: Vec<TapRegistrySnapshot>,
}

pub fn bpm_to_quarter_note_us(bpm: f64) -> Result<f64, TapTempoError> {
    if !bpm.is_finite() {
        return Err(TapTempoError::NonFiniteParameter {
            field_zh: "速度值"
        });
    }
    if !(MIN_ALLOWED_BPM_FLOOR..=MAX_ALLOWED_BPM_CEIL).contains(&bpm) {
        return Err(TapTempoError::InvalidBpmRange {
            min_bpm: bpm,
            max_bpm: bpm,
        });
    }
    Ok(MICROSECONDS_PER_MINUTE / bpm)
}

pub fn quarter_note_us_to_bpm(us: f64) -> Result<f64, TapTempoError> {
    if !us.is_finite() || us <= 0.0 {
        return Err(TapTempoError::NonFiniteParameter {
            field_zh: "四分音符间隔微秒",
        });
    }
    Ok(MICROSECONDS_PER_MINUTE / us)
}

pub fn quantize_bpm(bpm: f64, mode: TapQuantizeMode) -> Result<f64, TapTempoError> {
    if !bpm.is_finite() {
        return Err(TapTempoError::NonFiniteParameter {
            field_zh: "待量化速度",
        });
    }
    mode.validate()?;
    let quantized = match mode {
        TapQuantizeMode::Continuous => bpm,
        TapQuantizeMode::NearestInteger => bpm.round(),
        TapQuantizeMode::HalfBpm => (bpm * 2.0).round() / 2.0,
        TapQuantizeMode::TenthBpm => (bpm * 10.0).round() / 10.0,
        TapQuantizeMode::CustomStep { step_bpm } => (bpm / step_bpm).round() * step_bpm,
    };
    Ok(sanitize_zero(quantized))
}

pub fn compute_median(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

pub fn compute_quantile(sorted: &[f64], q: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return sorted[0];
    }
    let clamped = q.clamp(0.0, 1.0);
    let pos = clamped * ((n - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - (lo as f64);
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

pub fn compute_mad_scaled(values: &[f64], median: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut abs_devs: Vec<f64> = values.iter().map(|v| (*v - median).abs()).collect();
    sort_f64_slice(&mut abs_devs);
    let raw_mad = compute_median(&abs_devs);
    if raw_mad > 1e-9 {
        raw_mad * MAD_NORMAL_SCALE
    } else {
        let mean_abs = abs_devs.iter().sum::<f64>() / (abs_devs.len() as f64);
        mean_abs * 1.253314
    }
}

pub fn compute_mean_and_std(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values
        .iter()
        .map(|v| {
            let d = *v - mean;
            d * d
        })
        .sum::<f64>()
        / n;
    (mean, variance.sqrt())
}

pub fn compute_recency_weights(
    count: usize,
    strategy: TapWeightingStrategy,
) -> Result<Vec<f64>, TapTempoError> {
    strategy.validate()?;
    if count == 0 {
        return Ok(Vec::new());
    }
    if count == 1 {
        return Ok(vec![1.0]);
    }
    let mut raw = Vec::with_capacity(count);
    let denom = (count - 1) as f64;
    match strategy {
        TapWeightingStrategy::Uniform => {
            for _ in 0..count {
                raw.push(1.0);
            }
        }
        TapWeightingStrategy::LinearRecency { min_weight_ratio } => {
            for idx in 0..count {
                let frac = (idx as f64) / denom;
                let w = min_weight_ratio + (1.0 - min_weight_ratio) * frac;
                raw.push(w);
            }
        }
        TapWeightingStrategy::ExponentialDecay { decay_factor } => {
            for idx in 0..count {
                let age = (count - 1 - idx) as i32;
                raw.push(decay_factor.powi(age));
            }
        }
        TapWeightingStrategy::GaussianCentered { sigma_ratio } => {
            let center = 0.5 * denom;
            let sigma = (sigma_ratio * (count as f64)).max(0.5);
            for idx in 0..count {
                let z = ((idx as f64) - center) / sigma;
                raw.push((-0.5 * z * z).exp());
            }
        }
        TapWeightingStrategy::TriangularRecency => {
            for idx in 0..count {
                raw.push((idx + 1) as f64);
            }
        }
    }
    let sum: f64 = raw.iter().sum();
    if sum <= 0.0 || !sum.is_finite() {
        let uniform = 1.0 / (count as f64);
        return Ok(vec![uniform; count]);
    }
    for w in &mut raw {
        *w /= sum;
    }
    Ok(raw)
}

pub fn compute_phase_alignment(
    last_tap_us: u64,
    estimate: &TapTempoEstimate,
    reference_grid_origin_us: u64,
    in_phase_tolerance_fraction: f64,
) -> Result<TapPhaseAlignment, TapTempoError> {
    if !in_phase_tolerance_fraction.is_finite()
        || !(0.01..=0.5).contains(&in_phase_tolerance_fraction)
    {
        return Err(TapTempoError::InvalidOutlierThreshold {
            detail_zh: "相位对齐容差比例必须在 [0.01, 0.50] 区间内",
        });
    }
    let period = bpm_to_quarter_note_us(estimate.quantized_bpm)?;
    let next_beat_us = last_tap_us.saturating_add(period.round() as u64);
    let rel = (last_tap_us as f64) - (reference_grid_origin_us as f64);
    let beats_elapsed = (rel / period).round();
    let nearest_grid_us = (reference_grid_origin_us as f64) + beats_elapsed * period;
    let phase_error_us = sanitize_zero((last_tap_us as f64) - nearest_grid_us);
    let phase_error_fraction = sanitize_zero(phase_error_us / period);
    let is_in_phase = phase_error_fraction.abs() <= in_phase_tolerance_fraction;
    Ok(TapPhaseAlignment {
        last_tap_us,
        beat_period_us: period,
        predicted_next_beat_us: next_beat_us,
        phase_error_us,
        phase_error_fraction,
        is_in_phase,
    })
}

pub fn estimate_from_taps(
    taps: &[TapEvent],
    config: &TapTempoConfig,
    prev_smoothed_bpm: Option<f64>,
) -> Result<TapTempoEstimate, TapTempoError> {
    config.validate()?;
    if taps.len() < config.min_taps_for_estimate {
        return Err(TapTempoError::InsufficientTaps {
            count: taps.len(),
            required: config.min_taps_for_estimate,
        });
    }

    let beat_factor = config.subdivision.quarter_beat_factor()?;
    let mut raw_intervals = Vec::with_capacity(taps.len() - 1);
    for pair in taps.windows(2) {
        let prev = &pair[0];
        let curr = &pair[1];
        if curr.timestamp_us <= prev.timestamp_us {
            return Err(TapTempoError::NonMonotonicTimestamp {
                previous_us: prev.timestamp_us,
                current_us: curr.timestamp_us,
            });
        }
        let delta_us = curr.timestamp_us - prev.timestamp_us;
        let normalized_us = (delta_us as f64) / beat_factor;
        let vel_factor = if config.use_velocity_weighting {
            match curr.velocity_norm {
                Some(v) => {
                    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                        return Err(TapTempoError::InvalidVelocity { velocity: v });
                    }
                    0.5 + 0.5 * v
                }
                None => 1.0,
            }
        } else {
            1.0
        };
        raw_intervals.push((
            prev.tap_id,
            curr.tap_id,
            delta_us,
            normalized_us,
            vel_factor,
        ));
    }

    let total_intervals = raw_intervals.len();
    let mut sorted_norm: Vec<f64> = raw_intervals.iter().map(|r| r.3).collect();
    sort_f64_slice(&mut sorted_norm);
    let initial_median = compute_median(&sorted_norm);

    let mut working_us = Vec::with_capacity(total_intervals);
    let mut dispositions = vec![TapSampleDisposition::Accepted; total_intervals];
    let mut deviation_scores = vec![0.0_f64; total_intervals];

    for (idx, item) in raw_intervals.iter().enumerate() {
        let mut norm_us = item.3;
        let mut disp = TapSampleDisposition::Accepted;

        match config.octave_policy {
            OctaveErrorPolicy::Ignore => {}
            OctaveErrorPolicy::FoldToRange => {
                norm_us = fold_interval_into_bpm_range(norm_us, config.min_bpm, config.max_bpm);
            }
            OctaveErrorPolicy::RejectOctaveJump {
                max_ratio_deviation,
            } => {
                if initial_median > 0.0 {
                    let ratio = norm_us / initial_median;
                    let is_half_double_tap = (ratio - 0.5).abs() <= max_ratio_deviation;
                    let is_double_missed_beat = (ratio - 2.0).abs() <= (2.0 * max_ratio_deviation);
                    if is_half_double_tap || is_double_missed_beat {
                        disp = TapSampleDisposition::RejectedOctaveJump;
                        deviation_scores[idx] = (ratio - 1.0).abs();
                    }
                }
            }
        }

        if disp.is_accepted() {
            let instant_bpm = MICROSECONDS_PER_MINUTE / norm_us;
            if instant_bpm < config.min_bpm || instant_bpm > config.max_bpm {
                disp = TapSampleDisposition::RejectedOutOfBpmRange;
                deviation_scores[idx] = if instant_bpm < config.min_bpm {
                    config.min_bpm - instant_bpm
                } else {
                    instant_bpm - config.max_bpm
                };
            }
        }

        working_us.push(norm_us);
        dispositions[idx] = disp;
    }

    let eligible_indices: Vec<usize> = (0..total_intervals)
        .filter(|i| dispositions[*i].is_accepted())
        .collect();

    if eligible_indices.is_empty() {
        return Err(TapTempoError::AllIntervalsRejected { total_intervals });
    }

    let eligible_values: Vec<f64> = eligible_indices.iter().map(|i| working_us[*i]).collect();
    let mut sorted_eligible = eligible_values.clone();
    sort_f64_slice(&mut sorted_eligible);
    let median_us = compute_median(&sorted_eligible);
    let mad_us = compute_mad_scaled(&eligible_values, median_us);
    let (mean_us, std_us) = compute_mean_and_std(&eligible_values);

    if eligible_indices.len() >= 3 {
        match config.outlier_method {
            OutlierRejectionMethod::None => {}
            OutlierRejectionMethod::MedianAbsoluteDeviation { threshold_sigma } => {
                let scale = mad_us.max(median_us * 0.005);
                for &idx in &eligible_indices {
                    let score = (working_us[idx] - median_us).abs() / scale;
                    deviation_scores[idx] = score;
                    if score > threshold_sigma {
                        dispositions[idx] = TapSampleDisposition::RejectedOutlierMad;
                    }
                }
            }
            OutlierRejectionMethod::InterquartileRange { fence_multiplier } => {
                let q1 = compute_quantile(&sorted_eligible, 0.25);
                let q3 = compute_quantile(&sorted_eligible, 0.75);
                let iqr = (q3 - q1).max(median_us * 0.005);
                let low = q1 - fence_multiplier * iqr;
                let high = q3 + fence_multiplier * iqr;
                for &idx in &eligible_indices {
                    let val = working_us[idx];
                    let score = if val < low {
                        (low - val) / iqr
                    } else if val > high {
                        (val - high) / iqr
                    } else {
                        0.0
                    };
                    deviation_scores[idx] = score;
                    if val < low || val > high {
                        dispositions[idx] = TapSampleDisposition::RejectedOutlierIqr;
                    }
                }
            }
            OutlierRejectionMethod::ZScore { max_z } => {
                let scale = std_us.max(mean_us * 0.005);
                for &idx in &eligible_indices {
                    let z = (working_us[idx] - mean_us).abs() / scale;
                    deviation_scores[idx] = z;
                    if z > max_z {
                        dispositions[idx] = TapSampleDisposition::RejectedOutlierZScore;
                    }
                }
            }
            OutlierRejectionMethod::RelativeMedianBand {
                max_deviation_ratio,
            } => {
                for &idx in &eligible_indices {
                    let rel = (working_us[idx] - median_us).abs() / median_us.max(1.0);
                    deviation_scores[idx] = rel;
                    if rel > max_deviation_ratio {
                        dispositions[idx] = TapSampleDisposition::RejectedOutlierMedianBand;
                    }
                }
            }
            OutlierRejectionMethod::TrimmedMean { trim_fraction } => {
                let m = eligible_indices.len();
                let trim_each = ((m as f64) * trim_fraction).floor() as usize;
                let effective_trim = if trim_each == 0 && m >= 4 {
                    1
                } else {
                    trim_each.min((m.saturating_sub(1)) / 2)
                };
                if effective_trim > 0 {
                    let mut ranked: Vec<(usize, f64)> = eligible_indices
                        .iter()
                        .map(|&i| (i, working_us[i]))
                        .collect();
                    ranked.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
                    for &(idx, val) in ranked.iter().take(effective_trim) {
                        dispositions[idx] = TapSampleDisposition::RejectedTrimmedTail;
                        deviation_scores[idx] = (val - median_us).abs() / median_us.max(1.0);
                    }
                    for &(idx, val) in ranked.iter().skip(m - effective_trim) {
                        dispositions[idx] = TapSampleDisposition::RejectedTrimmedTail;
                        deviation_scores[idx] = (val - median_us).abs() / median_us.max(1.0);
                    }
                }
            }
        }
    }

    let accepted_indices: Vec<usize> = (0..total_intervals)
        .filter(|i| dispositions[*i].is_accepted())
        .collect();

    if accepted_indices.is_empty() {
        return Err(TapTempoError::AllIntervalsRejected { total_intervals });
    }

    let base_weights = compute_recency_weights(accepted_indices.len(), config.weighting)?;
    let mut combined_weights = Vec::with_capacity(accepted_indices.len());
    let mut weight_sum = 0.0_f64;
    for (pos, &idx) in accepted_indices.iter().enumerate() {
        let w = base_weights[pos] * raw_intervals[idx].4;
        combined_weights.push(w);
        weight_sum += w;
    }
    if weight_sum <= 0.0 || !weight_sum.is_finite() {
        let uniform = 1.0 / (accepted_indices.len() as f64);
        for w in &mut combined_weights {
            *w = uniform;
        }
    } else {
        for w in &mut combined_weights {
            *w /= weight_sum;
        }
    }

    let mut assigned_weights = vec![0.0_f64; total_intervals];
    let mut weighted_interval_us = 0.0_f64;
    let mut accepted_values = Vec::with_capacity(accepted_indices.len());
    for (pos, &idx) in accepted_indices.iter().enumerate() {
        let w = combined_weights[pos];
        assigned_weights[idx] = w;
        weighted_interval_us += w * working_us[idx];
        accepted_values.push(working_us[idx]);
    }

    let raw_weighted_bpm =
        (MICROSECONDS_PER_MINUTE / weighted_interval_us).clamp(config.min_bpm, config.max_bpm);
    let smoothed_bpm = match prev_smoothed_bpm {
        Some(prev) if prev.is_finite() => {
            let blended =
                config.smoothing_alpha * raw_weighted_bpm + (1.0 - config.smoothing_alpha) * prev;
            blended.clamp(config.min_bpm, config.max_bpm)
        }
        _ => raw_weighted_bpm,
    };
    let quantized_bpm =
        quantize_bpm(smoothed_bpm, config.quantize)?.clamp(config.min_bpm, config.max_bpm);

    let (acc_mean, acc_std) = compute_mean_and_std(&accepted_values);
    let cv_percent = if acc_mean > 0.0 {
        (acc_std / acc_mean) * 100.0
    } else {
        0.0
    };
    let mut sorted_accepted = accepted_values.clone();
    sort_f64_slice(&mut sorted_accepted);
    let final_median_us = compute_median(&sorted_accepted);
    let final_mad_us = compute_mad_scaled(&accepted_values, final_median_us);

    let accepted_count = accepted_indices.len();
    let rejected_count = total_intervals - accepted_count;

    let sample_factor = ((accepted_count as f64) / 6.0).clamp(0.0, 1.0);
    let stability_factor =
        (1.0 - (cv_percent / (config.stability_cv_threshold_pct * 3.0))).clamp(0.0, 1.0);
    let retention_factor = (accepted_count as f64) / (total_intervals as f64);
    let confidence_score =
        (0.45 * stability_factor + 0.35 * sample_factor + 0.20 * retention_factor).clamp(0.0, 1.0);

    let confidence_level = if accepted_count < 2 {
        TapConfidenceLevel::Insufficient
    } else if confidence_score >= 0.88 && cv_percent <= config.stability_cv_threshold_pct * 0.5 {
        TapConfidenceLevel::StudioLocked
    } else if confidence_score >= 0.72 && cv_percent <= config.stability_cv_threshold_pct {
        TapConfidenceLevel::High
    } else if confidence_score >= 0.45 {
        TapConfidenceLevel::Moderate
    } else {
        TapConfidenceLevel::Unstable
    };

    let state = if accepted_count >= 3 && cv_percent <= config.stability_cv_threshold_pct {
        TapSessionState::Locked
    } else {
        TapSessionState::Collecting
    };

    let mut interval_records = Vec::with_capacity(total_intervals);
    let mut rejection_breakdown: BTreeMap<TapSampleDisposition, usize> = BTreeMap::new();
    for idx in 0..total_intervals {
        let disp = dispositions[idx];
        let count_entry = rejection_breakdown.entry(disp).or_insert(0);
        *count_entry += 1;
        interval_records.push(TapIntervalRecord {
            index: idx,
            from_tap_id: raw_intervals[idx].0,
            to_tap_id: raw_intervals[idx].1,
            raw_interval_us: raw_intervals[idx].2,
            normalized_interval_us: working_us[idx],
            instant_bpm: MICROSECONDS_PER_MINUTE / working_us[idx],
            weight: assigned_weights[idx],
            disposition: disp,
            deviation_score: deviation_scores[idx],
        });
    }

    let fingerprint_fnv1a = compute_estimate_fingerprint(
        raw_weighted_bpm,
        smoothed_bpm,
        quantized_bpm,
        accepted_count,
        rejected_count,
        state,
        confidence_level,
        &interval_records,
    );

    Ok(TapTempoEstimate {
        raw_weighted_bpm,
        smoothed_bpm,
        quantized_bpm,
        weighted_interval_us,
        median_interval_us: final_median_us,
        mad_us: final_mad_us,
        std_dev_us: acc_std,
        cv_percent,
        accepted_intervals: accepted_count,
        rejected_intervals: rejected_count,
        total_intervals,
        confidence_score,
        confidence_level,
        state,
        interval_records,
        rejection_breakdown,
        fingerprint_fnv1a,
    })
}

impl TapTempoEngine {
    pub fn new(config: TapTempoConfig) -> Result<Self, TapTempoError> {
        config.validate()?;
        Ok(Self {
            config,
            taps: Vec::new(),
            next_tap_id: 1,
            last_estimate: None,
            state: TapSessionState::Idle,
            total_taps_received: 0,
            timeout_reset_count: 0,
            debounced_count: 0,
            audit_seq: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &TapTempoConfig {
        &self.config
    }

    pub fn state(&self) -> TapSessionState {
        self.state
    }

    pub fn taps(&self) -> &[TapEvent] {
        &self.taps
    }

    pub fn current_estimate(&self) -> Option<&TapTempoEstimate> {
        self.last_estimate.as_ref()
    }

    pub fn total_taps_received(&self) -> u64 {
        self.total_taps_received
    }

    pub fn timeout_reset_count(&self) -> u64 {
        self.timeout_reset_count
    }

    pub fn debounced_count(&self) -> u64 {
        self.debounced_count
    }

    pub fn audit_log(&self) -> &[TapAuditEntry] {
        &self.audit_log
    }

    pub fn reset(&mut self) {
        self.taps.clear();
        self.last_estimate = None;
        self.state = TapSessionState::Idle;
        self.push_audit(0, String::from("手动重置敲击测速会话"));
    }

    pub fn check_timeout(&mut self, now_us: u64) -> bool {
        if let Some(last) = self.taps.last()
            && now_us > last.timestamp_us
            && (now_us - last.timestamp_us) > self.config.timeout_reset_us
        {
            self.taps.clear();
            self.last_estimate = None;
            self.state = TapSessionState::TimedOut;
            self.timeout_reset_count += 1;
            self.push_audit(now_us, String::from("敲击间隔超时，会话自动重置"));
            return true;
        }
        false
    }

    pub fn record_tap(
        &mut self,
        timestamp_us: u64,
        velocity_norm: Option<f64>,
        source_label: String,
    ) -> Result<TapRecordOutcome, TapTempoError> {
        if let Some(v) = velocity_norm
            && (!v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err(TapTempoError::InvalidVelocity { velocity: v });
        }

        let mut was_timeout_reset = false;
        if let Some(last) = self.taps.last() {
            if timestamp_us <= last.timestamp_us {
                return Err(TapTempoError::NonMonotonicTimestamp {
                    previous_us: last.timestamp_us,
                    current_us: timestamp_us,
                });
            }
            let delta = timestamp_us - last.timestamp_us;
            if delta < self.config.debounce_min_us {
                self.debounced_count += 1;
                self.push_audit(
                    timestamp_us,
                    format!("拦截硬件抖动敲击：间隔 {} 微秒", delta),
                );
                return Ok(TapRecordOutcome::Debounced {
                    timestamp_us,
                    interval_us: delta,
                });
            }
            if delta > self.config.timeout_reset_us {
                self.taps.clear();
                self.last_estimate = None;
                self.timeout_reset_count += 1;
                was_timeout_reset = true;
                self.push_audit(
                    timestamp_us,
                    format!("距上次敲击 {} 微秒已超时，开启新一轮测速窗口", delta),
                );
            }
        }

        let tap_id = self.next_tap_id;
        self.next_tap_id += 1;
        self.total_taps_received += 1;

        self.taps.push(TapEvent {
            tap_id,
            timestamp_us,
            velocity_norm,
            source_label,
        });

        let max_taps = self.config.window_size + 1;
        if self.taps.len() > max_taps {
            let excess = self.taps.len() - max_taps;
            self.taps.drain(0..excess);
        }

        if self.taps.len() < self.config.min_taps_for_estimate {
            self.state = TapSessionState::Collecting;
            self.push_audit(
                timestamp_us,
                format!(
                    "记录第 {} 次敲击，等待凑足 {} 次以估算速度",
                    self.taps.len(),
                    self.config.min_taps_for_estimate
                ),
            );
            return Ok(TapRecordOutcome::Collecting {
                tap_count: self.taps.len(),
                required_taps: self.config.min_taps_for_estimate,
                was_timeout_reset,
            });
        }

        let prev_smoothed = match &self.last_estimate {
            Some(est) if !was_timeout_reset => Some(est.smoothed_bpm),
            _ => None,
        };
        let estimate = estimate_from_taps(&self.taps, &self.config, prev_smoothed)?;
        self.state = estimate.state;
        self.push_audit(
            timestamp_us,
            format!(
                "测速更新：{:.2} BPM（采纳 {}/{}，变异系数 {:.2}%，{}）",
                estimate.quantized_bpm,
                estimate.accepted_intervals,
                estimate.total_intervals,
                estimate.cv_percent,
                estimate.confidence_level.label_zh()
            ),
        );
        self.last_estimate = Some(estimate.clone());
        Ok(TapRecordOutcome::Estimated {
            estimate,
            was_timeout_reset,
        })
    }

    pub fn record_tap_batch(
        &mut self,
        timestamps_us: &[u64],
    ) -> Result<Vec<TapRecordOutcome>, TapTempoError> {
        let mut outcomes = Vec::with_capacity(timestamps_us.len());
        for &ts in timestamps_us {
            let out = self.record_tap(ts, None, String::from("批量输入"))?;
            outcomes.push(out);
        }
        Ok(outcomes)
    }

    pub fn update_config(
        &mut self,
        new_config: TapTempoConfig,
    ) -> Result<Option<TapTempoEstimate>, TapTempoError> {
        new_config.validate()?;
        self.config = new_config;
        let max_taps = self.config.window_size + 1;
        if self.taps.len() > max_taps {
            let excess = self.taps.len() - max_taps;
            self.taps.drain(0..excess);
        }
        if self.taps.len() < self.config.min_taps_for_estimate {
            self.last_estimate = None;
            self.state = if self.taps.is_empty() {
                TapSessionState::Idle
            } else {
                TapSessionState::Collecting
            };
            self.push_audit(0, String::from("更新测速配置，当前样本数不足以重新估算"));
            return Ok(None);
        }
        let estimate = estimate_from_taps(&self.taps, &self.config, None)?;
        self.state = estimate.state;
        self.last_estimate = Some(estimate.clone());
        self.push_audit(
            0,
            format!(
                "热更新测速配置并重算：{:.2} BPM（{} / {}）",
                estimate.quantized_bpm,
                self.config.weighting.label_zh(),
                self.config.outlier_method.label_zh()
            ),
        );
        Ok(Some(estimate))
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_mix_u64(&mut h, self.next_tap_id);
        fnv_mix_u64(&mut h, self.total_taps_received);
        fnv_mix_u64(&mut h, self.timeout_reset_count);
        fnv_mix_u64(&mut h, self.debounced_count);
        fnv_mix_u8(&mut h, self.state.tag_byte());
        fnv_mix_u8(&mut h, self.config.weighting.tag_byte());
        fnv_mix_u8(&mut h, self.config.outlier_method.tag_byte());
        fnv_mix_u64(&mut h, self.taps.len() as u64);
        for tap in &self.taps {
            fnv_mix_u64(&mut h, tap.tap_id);
            fnv_mix_u64(&mut h, tap.timestamp_us);
        }
        if let Some(est) = &self.last_estimate {
            fnv_mix_u64(&mut h, est.fingerprint_fnv1a);
        }
        h
    }

    fn push_audit(&mut self, timestamp_us: u64, summary_zh: String) {
        self.audit_seq += 1;
        self.audit_log.push(TapAuditEntry {
            seq: self.audit_seq,
            timestamp_us,
            summary_zh,
            state_after: self.state,
        });
        if self.audit_log.len() > MAX_AUDIT_ENTRIES {
            let excess = self.audit_log.len() - MAX_AUDIT_ENTRIES;
            self.audit_log.drain(0..excess);
        }
    }
}

impl TapTempoSessionRegistry {
    pub fn new() -> Self {
        Self {
            revision: 0,
            sessions: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn get_session(&self, session_id: u64) -> Option<&TapTempoEngine> {
        self.sessions.get(&session_id)
    }

    pub fn register_session(
        &mut self,
        session_id: u64,
        config: TapTempoConfig,
        required_rev: Option<u64>,
    ) -> Result<u64, TapTempoError> {
        self.check_revision(required_rev)?;
        if self.sessions.contains_key(&session_id) {
            return Err(TapTempoError::DuplicateSessionId(session_id));
        }
        let engine = TapTempoEngine::new(config)?;
        self.push_undo_snapshot();
        self.sessions.insert(session_id, engine);
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn remove_session(
        &mut self,
        session_id: u64,
        required_rev: Option<u64>,
    ) -> Result<u64, TapTempoError> {
        self.check_revision(required_rev)?;
        if !self.sessions.contains_key(&session_id) {
            return Err(TapTempoError::SessionNotFound(session_id));
        }
        self.push_undo_snapshot();
        self.sessions.remove(&session_id);
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn record_tap(
        &mut self,
        session_id: u64,
        timestamp_us: u64,
        velocity_norm: Option<f64>,
        source_label: String,
        required_rev: Option<u64>,
    ) -> Result<TapRecordOutcome, TapTempoError> {
        self.check_revision(required_rev)?;
        let Some(existing) = self.sessions.get(&session_id) else {
            return Err(TapTempoError::SessionNotFound(session_id));
        };
        let mut staged = existing.clone();
        let outcome = staged.record_tap(timestamp_us, velocity_norm, source_label)?;
        self.push_undo_snapshot();
        self.sessions.insert(session_id, staged);
        self.revision += 1;
        Ok(outcome)
    }

    pub fn undo(&mut self) -> Result<u64, TapTempoError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(TapTempoError::NothingToUndo);
        };
        self.redo_stack.push(TapRegistrySnapshot {
            revision: self.revision,
            sessions: self.sessions.clone(),
        });
        self.revision = prev.revision;
        self.sessions = prev.sessions;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, TapTempoError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(TapTempoError::NothingToRedo);
        };
        self.undo_stack.push(TapRegistrySnapshot {
            revision: self.revision,
            sessions: self.sessions.clone(),
        });
        self.revision = next.revision;
        self.sessions = next.sessions;
        Ok(self.revision)
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_mix_u64(&mut h, self.revision);
        fnv_mix_u64(&mut h, self.sessions.len() as u64);
        for (&id, engine) in &self.sessions {
            fnv_mix_u64(&mut h, id);
            fnv_mix_u64(&mut h, engine.state_fingerprint());
        }
        h
    }

    pub fn audit_registry(&self) -> TapRegistryAuditReport {
        let mut locked = 0usize;
        let mut collecting = 0usize;
        let mut idle = 0usize;
        let mut timed_out = 0usize;
        let mut session_ids = BTreeSet::new();
        let mut session_bpm_map = BTreeMap::new();

        for (&id, engine) in &self.sessions {
            session_ids.insert(id);
            match engine.state() {
                TapSessionState::Locked => locked += 1,
                TapSessionState::Collecting => collecting += 1,
                TapSessionState::Idle => idle += 1,
                TapSessionState::TimedOut => timed_out += 1,
            }
            if let Some(est) = engine.current_estimate() {
                session_bpm_map.insert(id, est.quantized_bpm);
            }
        }

        let registry_fingerprint = self.state_fingerprint();
        let summary_zh = format!(
            "测速会话注册表修订号 {}：共 {} 个会话（锁定 {}、采集中 {}、空闲 {}、超时 {}），指纹 {:016x}",
            self.revision,
            self.sessions.len(),
            locked,
            collecting,
            idle,
            timed_out,
            registry_fingerprint
        );

        TapRegistryAuditReport {
            revision: self.revision,
            total_sessions: self.sessions.len(),
            locked_sessions: locked,
            collecting_sessions: collecting,
            idle_sessions: idle,
            timed_out_sessions: timed_out,
            session_ids,
            session_bpm_map,
            registry_fingerprint,
            summary_zh,
        }
    }

    fn check_revision(&self, required_rev: Option<u64>) -> Result<(), TapTempoError> {
        if let Some(req) = required_rev
            && req != self.revision
        {
            return Err(TapTempoError::RevisionConflict {
                required_rev: req,
                current_rev: self.revision,
            });
        }
        Ok(())
    }

    fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(TapRegistrySnapshot {
            revision: self.revision,
            sessions: self.sessions.clone(),
        });
        if self.undo_stack.len() > MAX_UNDO_DEPTH {
            let excess = self.undo_stack.len() - MAX_UNDO_DEPTH;
            self.undo_stack.drain(0..excess);
        }
        self.redo_stack.clear();
    }
}

impl Default for TapTempoSessionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

fn fold_interval_into_bpm_range(mut interval_us: f64, min_bpm: f64, max_bpm: f64) -> f64 {
    let mut guard = 0usize;
    while guard < 8 {
        let bpm = MICROSECONDS_PER_MINUTE / interval_us;
        if bpm > max_bpm {
            interval_us *= 2.0;
        } else if bpm < min_bpm {
            interval_us *= 0.5;
        } else {
            break;
        }
        guard += 1;
    }
    interval_us
}

fn sort_f64_slice(values: &mut [f64]) {
    values.sort_by(|a, b| a.total_cmp(b));
}

fn sanitize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn fnv_mix_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn fnv_mix_u64(hash: &mut u64, val: u64) {
    for b in val.to_le_bytes() {
        fnv_mix_u8(hash, b);
    }
}

fn fnv_mix_f64_quantized(hash: &mut u64, val: f64) {
    let scaled = (sanitize_zero(val) * 1000.0).round() as i64;
    fnv_mix_u64(hash, scaled as u64);
}

#[allow(clippy::too_many_arguments)]
fn compute_estimate_fingerprint(
    raw_weighted_bpm: f64,
    smoothed_bpm: f64,
    quantized_bpm: f64,
    accepted: usize,
    rejected: usize,
    state: TapSessionState,
    confidence: TapConfidenceLevel,
    records: &[TapIntervalRecord],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv_mix_f64_quantized(&mut h, raw_weighted_bpm);
    fnv_mix_f64_quantized(&mut h, smoothed_bpm);
    fnv_mix_f64_quantized(&mut h, quantized_bpm);
    fnv_mix_u64(&mut h, accepted as u64);
    fnv_mix_u64(&mut h, rejected as u64);
    fnv_mix_u8(&mut h, state.tag_byte());
    fnv_mix_u8(&mut h, confidence.tag_byte());
    for rec in records {
        fnv_mix_u64(&mut h, rec.raw_interval_us);
        fnv_mix_u8(&mut h, rec.disposition.tag_byte());
    }
    h
}

#[cfg(test)]
mod tests;
