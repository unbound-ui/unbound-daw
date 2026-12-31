use std::collections::VecDeque;
use std::error::Error;
use std::fmt;

pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
pub const FNV1A_64_PRIME: u64 = 0x00000100000001b3;
pub const PPM_SCALE: f64 = 1_000_000.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
pub const DEFAULT_MIN_INLIERS: usize = 4;
pub const DEFAULT_MAX_ABS_PPM: f64 = 500.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ClockDriftError {
    EmptyDeviceId,
    InvalidSampleRate {
        rate_hz: f64,
    },
    InvalidElapsedTime {
        elapsed_sec: f64,
    },
    NonFiniteMeasurement {
        field: &'static str,
    },
    InvalidWindowCapacity {
        capacity: usize,
    },
    InvalidOutlierThreshold {
        sigma: f64,
    },
    InvalidMinInliers {
        min_inliers: usize,
        capacity: usize,
    },
    InsufficientSamples {
        actual: usize,
        required: usize,
    },
    DegenerateTimeAxis,
    InsufficientInliers {
        inliers: usize,
        required: usize,
    },
    InvalidBandwidth {
        bandwidth_hz: f64,
    },
    InvalidDampingRatio {
        damping_ratio: f64,
    },
    InvalidLoopPeriod {
        period_sec: f64,
    },
    InvalidMaxCorrectionPpm {
        max_ppm: f64,
    },
    LoopStabilityExceeded {
        product: f64,
        limit: f64,
    },
    InvalidThresholds {
        detail: &'static str,
    },
    InvalidBufferFill {
        current_frames: i64,
        target_frames: i64,
    },
    NonMonotonicTimestamp {
        previous_sec: f64,
        current_sec: f64,
    },
    ZeroDeviceList,
}

impl fmt::Display for ClockDriftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => write!(f, "音频接口标识不能为空"),
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz"
                )
            }
            Self::InvalidElapsedTime { elapsed_sec } => {
                write!(f, "统计时间间隔 {elapsed_sec} 秒必须为有限正数")
            }
            Self::NonFiniteMeasurement { field } => {
                write!(f, "测量字段“{field}”包含非有限数值")
            }
            Self::InvalidWindowCapacity { capacity } => {
                write!(f, "滑动窗口容量 {capacity} 无效，至少需要 4 个样本槽位")
            }
            Self::InvalidOutlierThreshold { sigma } => {
                write!(f, "离群点剔除阈值 {sigma} 必须为有限正数")
            }
            Self::InvalidMinInliers {
                min_inliers,
                capacity,
            } => {
                write!(
                    f,
                    "最小内点数 {min_inliers} 无效，必须在 [3, {capacity}] 范围内"
                )
            }
            Self::InsufficientSamples { actual, required } => {
                write!(f, "样本数量不足：当前 {actual} 个，至少需要 {required} 个")
            }
            Self::DegenerateTimeAxis => write!(f, "时间轴方差过小，无法执行线性回归"),
            Self::InsufficientInliers { inliers, required } => {
                write!(
                    f,
                    "剔除离群点后有效内点不足：当前 {inliers} 个，至少需要 {required} 个"
                )
            }
            Self::InvalidBandwidth { bandwidth_hz } => {
                write!(f, "锁相环环路带宽 {bandwidth_hz} Hz 必须为有限正数")
            }
            Self::InvalidDampingRatio { damping_ratio } => {
                write!(
                    f,
                    "锁相环阻尼比 {damping_ratio} 无效，必须在 (0.1, 4.0] 范围内"
                )
            }
            Self::InvalidLoopPeriod { period_sec } => {
                write!(f, "锁相环更新周期 {period_sec} 秒必须为有限正数")
            }
            Self::InvalidMaxCorrectionPpm { max_ppm } => {
                write!(f, "最大频偏补偿上限 {max_ppm} ppm 必须为有限正数")
            }
            Self::LoopStabilityExceeded { product, limit } => {
                write!(
                    f,
                    "锁相环离散稳定裕度越界：ωn·Ts = {product:.6}，安全上限 {limit:.6}"
                )
            }
            Self::InvalidThresholds { detail } => {
                write!(f, "丢帧或插帧安全阈值配置无效：{detail}")
            }
            Self::InvalidBufferFill {
                current_frames,
                target_frames,
            } => {
                write!(
                    f,
                    "缓冲水位无效：当前 {current_frames} 帧，目标 {target_frames} 帧"
                )
            }
            Self::NonMonotonicTimestamp {
                previous_sec,
                current_sec,
            } => {
                write!(
                    f,
                    "时间戳未单调递增：前一时刻 {previous_sec} 秒，当前时刻 {current_sec} 秒"
                )
            }
            Self::ZeroDeviceList => write!(f, "多接口时钟快照设备列表不能为空"),
        }
    }
}

impl Error for ClockDriftError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDeviceRole {
    Master,
    FollowerAsrc,
    FollowerWordClock,
}

impl ClockDeviceRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Master => "主时钟",
            Self::FollowerAsrc => "从属异步重采样",
            Self::FollowerWordClock => "从属字时钟",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Master => 0,
            Self::FollowerAsrc => 1,
            Self::FollowerWordClock => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftAlertLevel {
    Normal,
    Notice,
    Warning,
    Critical,
}

impl DriftAlertLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Notice => "提示",
            Self::Warning => "告警",
            Self::Critical => "严重",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Notice => 1,
            Self::Warning => 2,
            Self::Critical => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropInsertAction {
    Hold,
    SlewAsrc,
    InsertFrames { frames: u32 },
    DropFrames { frames: u32 },
    ForceResync,
}

impl DropInsertAction {
    pub fn code(self) -> u8 {
        match self {
            Self::Hold => 0,
            Self::SlewAsrc => 1,
            Self::InsertFrames { .. } => 2,
            Self::DropFrames { .. } => 3,
            Self::ForceResync => 4,
        }
    }
}

pub fn validate_sample_rate(rate_hz: f64) -> Result<f64, ClockDriftError> {
    if !rate_hz.is_finite() || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(ClockDriftError::InvalidSampleRate { rate_hz });
    }
    Ok(rate_hz)
}

pub fn estimate_ppm_offset(
    nominal_rate_hz: f64,
    observed_frames: f64,
    elapsed_sec: f64,
) -> Result<f64, ClockDriftError> {
    let nominal = validate_sample_rate(nominal_rate_hz)?;
    if !observed_frames.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement {
            field: "observed_frames",
        });
    }
    if !elapsed_sec.is_finite() || elapsed_sec <= 0.0 {
        return Err(ClockDriftError::InvalidElapsedTime { elapsed_sec });
    }
    let observed_rate_hz = observed_frames / elapsed_sec;
    let ppm = ((observed_rate_hz - nominal) / nominal) * PPM_SCALE;
    if !ppm.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement { field: "ppm" });
    }
    Ok(ppm)
}

pub fn nominal_to_actual_hz(nominal_rate_hz: f64, ppm_offset: f64) -> Result<f64, ClockDriftError> {
    let nominal = validate_sample_rate(nominal_rate_hz)?;
    if !ppm_offset.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement {
            field: "ppm_offset",
        });
    }
    let actual = nominal * (1.0 + ppm_offset / PPM_SCALE);
    if !actual.is_finite() || actual <= 0.0 {
        return Err(ClockDriftError::InvalidSampleRate { rate_hz: actual });
    }
    Ok(actual)
}

pub fn drift_frames_per_second(
    nominal_rate_hz: f64,
    ppm_offset: f64,
) -> Result<f64, ClockDriftError> {
    let nominal = validate_sample_rate(nominal_rate_hz)?;
    if !ppm_offset.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement {
            field: "ppm_offset",
        });
    }
    Ok(nominal * ppm_offset / PPM_SCALE)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftSample {
    pub timestamp_sec: f64,
    pub offset_frames: f64,
}

impl DriftSample {
    pub fn new(timestamp_sec: f64, offset_frames: f64) -> Result<Self, ClockDriftError> {
        if !timestamp_sec.is_finite() {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "timestamp_sec",
            });
        }
        if !offset_frames.is_finite() {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "offset_frames",
            });
        }
        Ok(Self {
            timestamp_sec,
            offset_frames,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftWindowConfig {
    pub capacity: usize,
    pub nominal_rate_hz: f64,
    pub outlier_sigma: f64,
    pub min_inliers: usize,
}

impl DriftWindowConfig {
    pub fn new(
        capacity: usize,
        nominal_rate_hz: f64,
        outlier_sigma: f64,
        min_inliers: usize,
    ) -> Result<Self, ClockDriftError> {
        if capacity < DEFAULT_MIN_INLIERS {
            return Err(ClockDriftError::InvalidWindowCapacity { capacity });
        }
        let nominal = validate_sample_rate(nominal_rate_hz)?;
        if !outlier_sigma.is_finite() || outlier_sigma <= 0.0 {
            return Err(ClockDriftError::InvalidOutlierThreshold {
                sigma: outlier_sigma,
            });
        }
        if min_inliers < 3 || min_inliers > capacity {
            return Err(ClockDriftError::InvalidMinInliers {
                min_inliers,
                capacity,
            });
        }
        Ok(Self {
            capacity,
            nominal_rate_hz: nominal,
            outlier_sigma,
            min_inliers,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftWindowRegression {
    pub sample_count: usize,
    pub inlier_count: usize,
    pub rejected_count: usize,
    pub slope_frames_per_sec: f64,
    pub intercept_frames: f64,
    pub estimated_ppm: f64,
    pub rmse_frames: f64,
    pub r_squared: f64,
    pub outlier_ratio: f64,
}

#[derive(Debug, Clone)]
pub struct DriftWindowEstimator {
    config: DriftWindowConfig,
    samples: VecDeque<DriftSample>,
}

impl DriftWindowEstimator {
    pub fn new(config: DriftWindowConfig) -> Self {
        Self {
            samples: VecDeque::with_capacity(config.capacity),
            config,
        }
    }

    pub fn config(&self) -> DriftWindowConfig {
        self.config
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn push(&mut self, sample: DriftSample) -> Result<(), ClockDriftError> {
        if !sample.timestamp_sec.is_finite() {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "timestamp_sec",
            });
        }
        if !sample.offset_frames.is_finite() {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "offset_frames",
            });
        }
        if let Some(last) = self.samples.back()
            && sample.timestamp_sec <= last.timestamp_sec
        {
            return Err(ClockDriftError::NonMonotonicTimestamp {
                previous_sec: last.timestamp_sec,
                current_sec: sample.timestamp_sec,
            });
        }
        if self.samples.len() == self.config.capacity {
            let _ = self.samples.pop_front();
        }
        self.samples.push_back(sample);
        Ok(())
    }

    pub fn regress(&self) -> Result<DriftWindowRegression, ClockDriftError> {
        let total = self.samples.len();
        if total < self.config.min_inliers {
            return Err(ClockDriftError::InsufficientSamples {
                actual: total,
                required: self.config.min_inliers,
            });
        }

        let origin = match self.samples.front() {
            Some(first) => first.timestamp_sec,
            None => {
                return Err(ClockDriftError::InsufficientSamples {
                    actual: 0,
                    required: self.config.min_inliers,
                });
            }
        };

        let mut raw_points = Vec::with_capacity(total);
        for item in &self.samples {
            raw_points.push((item.timestamp_sec - origin, item.offset_frames));
        }

        let (init_slope, init_intercept) = fit_ols(&raw_points)?;

        let mut abs_residuals = Vec::with_capacity(total);
        for &(tx, ty) in &raw_points {
            let predicted = init_slope * tx + init_intercept;
            abs_residuals.push((ty - predicted).abs());
        }
        let mad = median(&mut abs_residuals);
        let robust_scale = (1.4826 * mad).max(1e-6);
        let cutoff = self.config.outlier_sigma * robust_scale;

        let mut inliers = Vec::with_capacity(total);
        for &(tx, ty) in &raw_points {
            let predicted = init_slope * tx + init_intercept;
            if (ty - predicted).abs() <= cutoff {
                inliers.push((tx, ty));
            }
        }

        if inliers.len() < self.config.min_inliers {
            return Err(ClockDriftError::InsufficientInliers {
                inliers: inliers.len(),
                required: self.config.min_inliers,
            });
        }

        let (slope, intercept_rel) = fit_ols(&inliers)?;
        let mean_y = inliers.iter().map(|&(_, y)| y).sum::<f64>() / inliers.len() as f64;

        let mut ss_res = 0.0;
        let mut ss_tot = 0.0;
        for &(tx, ty) in &inliers {
            let err = ty - (slope * tx + intercept_rel);
            ss_res += err * err;
            let dy = ty - mean_y;
            ss_tot += dy * dy;
        }

        let rmse_frames = (ss_res / inliers.len() as f64).sqrt();
        let r_squared = if ss_tot <= 1e-18 {
            1.0
        } else {
            (1.0 - ss_res / ss_tot).clamp(0.0, 1.0)
        };
        let estimated_ppm = (slope / self.config.nominal_rate_hz) * PPM_SCALE;
        let rejected_count = total.saturating_sub(inliers.len());
        let outlier_ratio = rejected_count as f64 / total as f64;
        let intercept_frames = intercept_rel - slope * origin;

        Ok(DriftWindowRegression {
            sample_count: total,
            inlier_count: inliers.len(),
            rejected_count,
            slope_frames_per_sec: slope,
            intercept_frames,
            estimated_ppm,
            rmse_frames,
            r_squared,
            outlier_ratio,
        })
    }
}

fn fit_ols(points: &[(f64, f64)]) -> Result<(f64, f64), ClockDriftError> {
    if points.len() < 2 {
        return Err(ClockDriftError::InsufficientSamples {
            actual: points.len(),
            required: 2,
        });
    }
    let count = points.len() as f64;
    let sum_x = points.iter().map(|&(x, _)| x).sum::<f64>();
    let sum_y = points.iter().map(|&(_, y)| y).sum::<f64>();
    let mean_x = sum_x / count;
    let mean_y = sum_y / count;

    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for &(x, y) in points {
        let dx = x - mean_x;
        let dy = y - mean_y;
        sxx += dx * dx;
        sxy += dx * dy;
    }

    if !sxx.is_finite() || sxx <= 1e-12 {
        return Err(ClockDriftError::DegenerateTimeAxis);
    }
    let slope = sxy / sxx;
    if !slope.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement { field: "slope" });
    }
    let intercept = mean_y - slope * mean_x;
    Ok((slope, intercept))
}

fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) * 0.5
    } else {
        values[mid]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllBudgetConfig {
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub loop_period_sec: f64,
    pub max_correction_ppm: f64,
}

impl PllBudgetConfig {
    pub fn new(
        loop_bandwidth_hz: f64,
        damping_ratio: f64,
        loop_period_sec: f64,
        max_correction_ppm: f64,
    ) -> Result<Self, ClockDriftError> {
        if !loop_bandwidth_hz.is_finite() || loop_bandwidth_hz <= 0.0 {
            return Err(ClockDriftError::InvalidBandwidth {
                bandwidth_hz: loop_bandwidth_hz,
            });
        }
        if !damping_ratio.is_finite() || !(0.1..=4.0).contains(&damping_ratio) {
            return Err(ClockDriftError::InvalidDampingRatio { damping_ratio });
        }
        if !loop_period_sec.is_finite() || loop_period_sec <= 0.0 {
            return Err(ClockDriftError::InvalidLoopPeriod {
                period_sec: loop_period_sec,
            });
        }
        if !max_correction_ppm.is_finite() || max_correction_ppm <= 0.0 {
            return Err(ClockDriftError::InvalidMaxCorrectionPpm {
                max_ppm: max_correction_ppm,
            });
        }
        Ok(Self {
            loop_bandwidth_hz,
            damping_ratio,
            loop_period_sec,
            max_correction_ppm,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllBudget {
    pub natural_freq_rad_s: f64,
    pub damping_ratio: f64,
    pub kp: f64,
    pub ki: f64,
    pub loop_period_sec: f64,
    pub max_correction_ppm: f64,
    pub settling_time_sec: f64,
    pub phase_margin_deg: f64,
    pub discrete_product: f64,
}

pub fn compute_pi_pll_budget(config: PllBudgetConfig) -> Result<PllBudget, ClockDriftError> {
    let omega_n = 2.0 * std::f64::consts::PI * config.loop_bandwidth_hz;
    let zeta = config.damping_ratio;
    let discrete_product = omega_n * config.loop_period_sec;
    let limit = 0.5 / zeta.max(0.5);
    if !discrete_product.is_finite() || discrete_product > limit {
        return Err(ClockDriftError::LoopStabilityExceeded {
            product: discrete_product,
            limit,
        });
    }

    let kp = 2.0 * zeta * omega_n;
    let ki = omega_n * omega_n;
    let settling_time_sec = 4.6 / (zeta.min(1.0) * omega_n);
    let two_z2 = 2.0 * zeta * zeta;
    let denom = (1.0 + 4.0 * zeta * zeta).sqrt();
    let ratio = (2.0 * zeta) / (two_z2 + denom - 1.0).max(1e-9).sqrt();
    let phase_margin_deg = ratio.atan().to_degrees().clamp(0.0, 90.0);

    Ok(PllBudget {
        natural_freq_rad_s: omega_n,
        damping_ratio: zeta,
        kp,
        ki,
        loop_period_sec: config.loop_period_sec,
        max_correction_ppm: config.max_correction_ppm,
        settling_time_sec,
        phase_margin_deg,
        discrete_product,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllStepState {
    pub integrator_ppm: f64,
    pub control_ppm: f64,
    pub asrc_ratio: f64,
    pub last_phase_error_sec: f64,
    pub saturated: bool,
}

impl Default for PllStepState {
    fn default() -> Self {
        Self {
            integrator_ppm: 0.0,
            control_ppm: 0.0,
            asrc_ratio: 1.0,
            last_phase_error_sec: 0.0,
            saturated: false,
        }
    }
}

pub fn step_pi_pll(
    budget: &PllBudget,
    state: &mut PllStepState,
    phase_error_sec: f64,
) -> Result<f64, ClockDriftError> {
    if !phase_error_sec.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement {
            field: "phase_error_sec",
        });
    }
    let error_ppm = phase_error_sec * PPM_SCALE;
    let p_term = budget.kp * error_ppm;
    let next_i = (state.integrator_ppm + budget.ki * budget.loop_period_sec * error_ppm)
        .clamp(-budget.max_correction_ppm, budget.max_correction_ppm);
    let raw = p_term + next_i;
    let clamped = raw.clamp(-budget.max_correction_ppm, budget.max_correction_ppm);
    let saturated = (raw - clamped).abs() > 1e-12;

    if !saturated || raw * error_ppm <= 0.0 {
        state.integrator_ppm = next_i;
    }
    state.control_ppm = clamped;
    state.asrc_ratio = 1.0 + clamped / PPM_SCALE;
    state.last_phase_error_sec = phase_error_sec;
    state.saturated = saturated;
    Ok(state.asrc_ratio)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DropInsertThresholds {
    pub notice_fill_error_frames: u32,
    pub warning_fill_error_frames: u32,
    pub critical_fill_error_frames: u32,
    pub warning_abs_ppm: f64,
    pub critical_abs_ppm: f64,
    pub warning_outlier_ratio: f64,
}

impl DropInsertThresholds {
    pub fn new(
        notice_fill_error_frames: u32,
        warning_fill_error_frames: u32,
        critical_fill_error_frames: u32,
        warning_abs_ppm: f64,
        critical_abs_ppm: f64,
        warning_outlier_ratio: f64,
    ) -> Result<Self, ClockDriftError> {
        if notice_fill_error_frames == 0
            || notice_fill_error_frames >= warning_fill_error_frames
            || warning_fill_error_frames >= critical_fill_error_frames
        {
            return Err(ClockDriftError::InvalidThresholds {
                detail: "缓冲水位误差阈值必须满足 0 < 提示 < 告警 < 严重",
            });
        }
        if !warning_abs_ppm.is_finite()
            || !critical_abs_ppm.is_finite()
            || warning_abs_ppm <= 0.0
            || warning_abs_ppm >= critical_abs_ppm
            || critical_abs_ppm > DEFAULT_MAX_ABS_PPM * 10.0
        {
            return Err(ClockDriftError::InvalidThresholds {
                detail: "频偏阈值必须满足 0 < 告警 < 严重 且为有限数值",
            });
        }
        if !warning_outlier_ratio.is_finite() || !(0.0..=1.0).contains(&warning_outlier_ratio) {
            return Err(ClockDriftError::InvalidThresholds {
                detail: "离群点比例阈值必须在 [0.0, 1.0] 范围内",
            });
        }
        Ok(Self {
            notice_fill_error_frames,
            warning_fill_error_frames,
            critical_fill_error_frames,
            warning_abs_ppm,
            critical_abs_ppm,
            warning_outlier_ratio,
        })
    }

    pub fn studio_default() -> Self {
        Self {
            notice_fill_error_frames: 16,
            warning_fill_error_frames: 64,
            critical_fill_error_frames: 256,
            warning_abs_ppm: 120.0,
            critical_abs_ppm: 300.0,
            warning_outlier_ratio: 0.25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafetyEvaluation {
    pub level: DriftAlertLevel,
    pub action: DropInsertAction,
    pub fill_error_frames: i64,
    pub abs_ppm: f64,
    pub outlier_ratio: f64,
}

pub fn evaluate_drop_insert_safety(
    thresholds: &DropInsertThresholds,
    current_fill_frames: i64,
    target_fill_frames: i64,
    estimated_ppm: f64,
    outlier_ratio: f64,
) -> Result<SafetyEvaluation, ClockDriftError> {
    if current_fill_frames < 0 || target_fill_frames <= 0 {
        return Err(ClockDriftError::InvalidBufferFill {
            current_frames: current_fill_frames,
            target_frames: target_fill_frames,
        });
    }
    if !estimated_ppm.is_finite() {
        return Err(ClockDriftError::NonFiniteMeasurement {
            field: "estimated_ppm",
        });
    }
    if !outlier_ratio.is_finite() || !(0.0..=1.0).contains(&outlier_ratio) {
        return Err(ClockDriftError::NonFiniteMeasurement {
            field: "outlier_ratio",
        });
    }

    let fill_error = current_fill_frames - target_fill_frames;
    let abs_err = fill_error.unsigned_abs();
    let abs_ppm = estimated_ppm.abs();

    let mut level = DriftAlertLevel::Normal;
    if abs_err >= u64::from(thresholds.notice_fill_error_frames) {
        level = DriftAlertLevel::Notice;
    }
    if abs_err >= u64::from(thresholds.warning_fill_error_frames)
        || abs_ppm >= thresholds.warning_abs_ppm
        || outlier_ratio >= thresholds.warning_outlier_ratio
    {
        level = DriftAlertLevel::Warning;
    }
    if abs_err >= u64::from(thresholds.critical_fill_error_frames)
        || abs_ppm >= thresholds.critical_abs_ppm
    {
        level = DriftAlertLevel::Critical;
    }

    let action = if abs_err >= u64::from(thresholds.critical_fill_error_frames)
        || abs_ppm >= thresholds.critical_abs_ppm
    {
        DropInsertAction::ForceResync
    } else if abs_err >= u64::from(thresholds.warning_fill_error_frames) {
        let adjust = match u32::try_from(abs_err) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };
        if fill_error < 0 {
            DropInsertAction::InsertFrames { frames: adjust }
        } else {
            DropInsertAction::DropFrames { frames: adjust }
        }
    } else if abs_err >= u64::from(thresholds.notice_fill_error_frames) {
        DropInsertAction::SlewAsrc
    } else {
        DropInsertAction::Hold
    };

    Ok(SafetyEvaluation {
        level,
        action,
        fill_error_frames: fill_error,
        abs_ppm,
        outlier_ratio,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fnv1a64 {
    state: u64,
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}

impl Fnv1a64 {
    pub fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    pub fn update_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    pub fn update_u8(&mut self, value: u8) {
        self.update_bytes(&[value]);
    }

    pub fn update_u32(&mut self, value: u32) {
        self.update_bytes(&value.to_le_bytes());
    }

    pub fn update_u64(&mut self, value: u64) {
        self.update_bytes(&value.to_le_bytes());
    }

    pub fn update_i64(&mut self, value: i64) {
        self.update_bytes(&value.to_le_bytes());
    }

    pub fn update_f64_canonical(&mut self, value: f64) {
        let normalized = if value == 0.0 { 0.0 } else { value };
        self.update_bytes(&normalized.to_le_bytes());
    }

    pub fn update_str(&mut self, text: &str) {
        let bytes = text.as_bytes();
        self.update_u32(bytes.len() as u32);
        self.update_bytes(bytes);
    }

    pub fn finish(self) -> u64 {
        self.state
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceClockSnapshot {
    pub device_id: String,
    pub role: ClockDeviceRole,
    pub nominal_rate_hz: f64,
    pub estimated_ppm: f64,
    pub asrc_ratio: f64,
    pub fill_error_frames: i64,
    pub alert_level: DriftAlertLevel,
    pub dropped_frames_total: u64,
    pub inserted_frames_total: u64,
}

impl DeviceClockSnapshot {
    pub fn validate(&self) -> Result<(), ClockDriftError> {
        if self.device_id.trim().is_empty() {
            return Err(ClockDriftError::EmptyDeviceId);
        }
        let _ = validate_sample_rate(self.nominal_rate_hz)?;
        if !self.estimated_ppm.is_finite() {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "estimated_ppm",
            });
        }
        if !self.asrc_ratio.is_finite() || self.asrc_ratio <= 0.0 {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "asrc_ratio",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemClockDriftSnapshot {
    pub sequence: u64,
    pub timestamp_sec: f64,
    pub devices: Vec<DeviceClockSnapshot>,
    pub checksum_fnv1a64: u64,
}

impl SystemClockDriftSnapshot {
    pub fn build(
        sequence: u64,
        timestamp_sec: f64,
        mut devices: Vec<DeviceClockSnapshot>,
    ) -> Result<Self, ClockDriftError> {
        if !timestamp_sec.is_finite() {
            return Err(ClockDriftError::NonFiniteMeasurement {
                field: "timestamp_sec",
            });
        }
        if devices.is_empty() {
            return Err(ClockDriftError::ZeroDeviceList);
        }
        for device in &devices {
            device.validate()?;
        }
        devices.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        let checksum_fnv1a64 = compute_snapshot_checksum(sequence, timestamp_sec, &devices);
        Ok(Self {
            sequence,
            timestamp_sec,
            devices,
            checksum_fnv1a64,
        })
    }

    pub fn verify_checksum(&self) -> bool {
        compute_snapshot_checksum(self.sequence, self.timestamp_sec, &self.devices)
            == self.checksum_fnv1a64
    }

    pub fn checksum_hex(&self) -> String {
        format!("{:016x}", self.checksum_fnv1a64)
    }

    pub fn highest_alert_level(&self) -> DriftAlertLevel {
        self.devices
            .iter()
            .map(|d| d.alert_level)
            .max()
            .map_or(DriftAlertLevel::Normal, |level| level)
    }
}

fn compute_snapshot_checksum(
    sequence: u64,
    timestamp_sec: f64,
    devices: &[DeviceClockSnapshot],
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.update_str("audio-device-clock-drift-spec-v1");
    hasher.update_u64(sequence);
    hasher.update_f64_canonical(timestamp_sec);
    hasher.update_u32(devices.len() as u32);
    for device in devices {
        hasher.update_str(&device.device_id);
        hasher.update_u8(device.role.code());
        hasher.update_f64_canonical(device.nominal_rate_hz);
        hasher.update_f64_canonical(device.estimated_ppm);
        hasher.update_f64_canonical(device.asrc_ratio);
        hasher.update_i64(device.fill_error_frames);
        hasher.update_u8(device.alert_level.code());
        hasher.update_u64(device.dropped_frames_total);
        hasher.update_u64(device.inserted_frames_total);
    }
    hasher.finish()
}

#[cfg(test)]
mod tests;
