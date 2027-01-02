use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CC_NUMBER: u8 = 127;
const MAX_CC7_VALUE: u8 = 127;
const MAX_CC14_VALUE: u16 = 16_383;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcSlewError {
    InvalidSampleRate,
    InvalidMidiChannel { channel: u8 },
    InvalidCcNumber { cc: u8 },
    InvalidCcValue { value: u8 },
    InvalidCc14Value { value: u16 },
    InvalidNormalizedValue { value_bits: u64 },
    InvalidTimeConstant { label: &'static str },
    InvalidSlewRate,
    InvalidStepThreshold,
    InvalidBlockSize,
    InvalidDeadband,
    InvalidRampBounds,
    InvalidSnapEpsilon,
    InvalidZipperBudget,
    AuditCapacityZero,
    ChannelNotRegistered { channel: u8, cc: u8 },
    NonMonotonicTimestamp { previous: u64, current: u64 },
    EmptyInput,
}

impl fmt::Display for CcSlewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(
                    f,
                    "采样率无效：必须为有限正数且位于 8000 Hz 至 768000 Hz 之间"
                )
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道编号无效：{channel}，有效范围为 0..=15")
            }
            Self::InvalidCcNumber { cc } => {
                write!(f, "MIDI CC 控制器编号无效：{cc}，有效范围为 0..=127")
            }
            Self::InvalidCcValue { value } => {
                write!(f, "7 位 CC 控制器取值无效：{value}，有效范围为 0..=127")
            }
            Self::InvalidCc14Value { value } => {
                write!(f, "14 位 CC 控制器取值无效：{value}，有效范围为 0..=16383")
            }
            Self::InvalidNormalizedValue { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "归一化控制器值无效：{value}，必须位于 0.0..=1.0 且为有限数"
                )
            }
            Self::InvalidTimeConstant { label } => {
                write!(f, "时间常数 {label} 无效：必须为有限正数")
            }
            Self::InvalidSlewRate => {
                write!(f, "压摆率上限无效：上升与下降速率必须为有限正数")
            }
            Self::InvalidStepThreshold => {
                write!(f, "步阶判定阈值无效：必须为有限非负数且不超过 1.0")
            }
            Self::InvalidBlockSize => {
                write!(f, "音频处理块帧数无效：必须大于 0")
            }
            Self::InvalidDeadband => {
                write!(f, "防抖死区宽度无效：必须为有限数且位于 0.0..=0.5")
            }
            Self::InvalidRampBounds => {
                write!(
                    f,
                    "步阶平滑斜坡采样数区间无效：最小采样数必须大于 0 且不大于最大采样数"
                )
            }
            Self::InvalidSnapEpsilon => {
                write!(f, "收敛吸附容差无效：必须为有限正数且小于 0.1")
            }
            Self::InvalidZipperBudget => {
                write!(f, "防拉链噪声单采样跳变预算无效：必须为有限正数")
            }
            Self::AuditCapacityZero => {
                write!(f, "审计日志容量无效：必须大于 0")
            }
            Self::ChannelNotRegistered { channel, cc } => {
                write!(f, "控制器通道尚未注册：通道 {channel}，CC {cc}")
            }
            Self::NonMonotonicTimestamp { previous, current } => {
                write!(
                    f,
                    "采样时间戳必须单调不减：前值 {previous} 大于当前值 {current}"
                )
            }
            Self::EmptyInput => {
                write!(f, "输入采样序列为空，无法执行防拉链噪声评估")
            }
        }
    }
}

impl std::error::Error for CcSlewError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CcAddress {
    channel: u8,
    cc: u8,
}

impl CcAddress {
    pub fn new(channel: u8, cc: u8) -> Result<Self, CcSlewError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(CcSlewError::InvalidMidiChannel { channel });
        }
        if cc > MAX_CC_NUMBER {
            return Err(CcSlewError::InvalidCcNumber { cc });
        }
        Ok(Self { channel, cc })
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn cc(self) -> u8 {
        self.cc
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcResolution {
    Bit7,
    Bit14,
}

impl CcResolution {
    pub fn normalize_u8(value: u8) -> Result<f64, CcSlewError> {
        if value > MAX_CC7_VALUE {
            return Err(CcSlewError::InvalidCcValue { value });
        }
        Ok(f64::from(value) / f64::from(MAX_CC7_VALUE))
    }

    pub fn normalize_u16(value: u16) -> Result<f64, CcSlewError> {
        if value > MAX_CC14_VALUE {
            return Err(CcSlewError::InvalidCc14Value { value });
        }
        Ok(f64::from(value) / f64::from(MAX_CC14_VALUE))
    }

    pub fn quantize_7bit(value: f64) -> Result<u8, CcSlewError> {
        validate_normalized(value)?;
        let scaled = (value * f64::from(MAX_CC7_VALUE)).round();
        Ok(scaled as u8)
    }

    pub fn quantize_14bit(value: f64) -> Result<u16, CcSlewError> {
        validate_normalized(value)?;
        let scaled = (value * f64::from(MAX_CC14_VALUE)).round();
        Ok(scaled as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmoothingCurve {
    Linear,
    ExponentialOnePole,
    CosineHalf,
    SmoothStepCubic,
    CriticallyDamped,
}

impl SmoothingCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性斜坡",
            Self::ExponentialOnePole => "一阶指数低通",
            Self::CosineHalf => "半余弦缓动",
            Self::SmoothStepCubic => "三次平滑阶跃",
            Self::CriticallyDamped => "临界阻尼弹簧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZipperRiskLevel {
    Safe,
    Caution,
    High,
    Critical,
}

impl ZipperRiskLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::Caution => "轻度关注",
            Self::High => "高风险",
            Self::Critical => "严重拉链噪声",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CcSlewConfig {
    pub sample_rate_hz: f64,
    pub max_rise_per_sec: f64,
    pub max_fall_per_sec: f64,
    pub one_pole_tau_ms: f64,
    pub step_jump_threshold: f64,
    pub deadband: f64,
    pub default_curve: SmoothingCurve,
    pub zipper_delta_budget: f64,
    pub min_ramp_samples: usize,
    pub max_ramp_samples: usize,
    pub snap_epsilon: f64,
    pub audit_capacity: usize,
}

impl CcSlewConfig {
    pub fn default_realtime(sample_rate_hz: f64) -> Result<Self, CcSlewError> {
        let cfg = Self {
            sample_rate_hz,
            max_rise_per_sec: 12.0,
            max_fall_per_sec: 10.0,
            one_pole_tau_ms: 8.0,
            step_jump_threshold: 0.04,
            deadband: 0.0005,
            default_curve: SmoothingCurve::CosineHalf,
            zipper_delta_budget: 0.0025,
            min_ramp_samples: 16,
            max_ramp_samples: 2048,
            snap_epsilon: 0.00001,
            audit_capacity: 128,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn percussive_tight(sample_rate_hz: f64) -> Result<Self, CcSlewError> {
        let cfg = Self {
            sample_rate_hz,
            max_rise_per_sec: 40.0,
            max_fall_per_sec: 30.0,
            one_pole_tau_ms: 2.5,
            step_jump_threshold: 0.06,
            deadband: 0.0002,
            default_curve: SmoothingCurve::Linear,
            zipper_delta_budget: 0.005,
            min_ramp_samples: 8,
            max_ramp_samples: 512,
            snap_epsilon: 0.00002,
            audit_capacity: 128,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn pad_ultra_smooth(sample_rate_hz: f64) -> Result<Self, CcSlewError> {
        let cfg = Self {
            sample_rate_hz,
            max_rise_per_sec: 4.0,
            max_fall_per_sec: 3.5,
            one_pole_tau_ms: 22.0,
            step_jump_threshold: 0.02,
            deadband: 0.001,
            default_curve: SmoothingCurve::SmoothStepCubic,
            zipper_delta_budget: 0.001,
            min_ramp_samples: 32,
            max_ramp_samples: 8192,
            snap_epsilon: 0.000005,
            audit_capacity: 256,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CcSlewError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CcSlewError::InvalidSampleRate);
        }
        if !self.max_rise_per_sec.is_finite()
            || self.max_rise_per_sec <= 0.0
            || !self.max_fall_per_sec.is_finite()
            || self.max_fall_per_sec <= 0.0
        {
            return Err(CcSlewError::InvalidSlewRate);
        }
        if !self.one_pole_tau_ms.is_finite() || self.one_pole_tau_ms <= 0.0 {
            return Err(CcSlewError::InvalidTimeConstant {
                label: "one_pole_tau_ms",
            });
        }
        if !self.step_jump_threshold.is_finite()
            || self.step_jump_threshold < 0.0
            || self.step_jump_threshold > 1.0
        {
            return Err(CcSlewError::InvalidStepThreshold);
        }
        if !self.deadband.is_finite() || self.deadband < 0.0 || self.deadband > 0.5 {
            return Err(CcSlewError::InvalidDeadband);
        }
        if !self.zipper_delta_budget.is_finite() || self.zipper_delta_budget <= 0.0 {
            return Err(CcSlewError::InvalidZipperBudget);
        }
        if self.min_ramp_samples == 0 || self.min_ramp_samples > self.max_ramp_samples {
            return Err(CcSlewError::InvalidRampBounds);
        }
        if !self.snap_epsilon.is_finite() || self.snap_epsilon <= 0.0 || self.snap_epsilon >= 0.1 {
            return Err(CcSlewError::InvalidSnapEpsilon);
        }
        if self.audit_capacity == 0 {
            return Err(CcSlewError::AuditCapacityZero);
        }
        Ok(())
    }

    pub fn max_rise_per_sample(&self) -> f64 {
        self.max_rise_per_sec / self.sample_rate_hz
    }

    pub fn max_fall_per_sample(&self) -> f64 {
        self.max_fall_per_sec / self.sample_rate_hz
    }

    pub fn plan_ramp_samples(&self, step_magnitude: f64) -> usize {
        let abs_step = step_magnitude.abs().clamp(0.0, 1.0);
        let rate_per_sample = self
            .max_rise_per_sample()
            .min(self.max_fall_per_sample())
            .max(1.0e-12);
        let slew_samples = (abs_step / rate_per_sample).ceil() as usize;
        let budget_samples = (abs_step / self.zipper_delta_budget).ceil() as usize;
        slew_samples
            .max(budget_samples)
            .clamp(self.min_ramp_samples, self.max_ramp_samples)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CcEvent {
    pub sample_index: u64,
    pub address: CcAddress,
    pub target_norm: f64,
    pub resolution: CcResolution,
    pub curve_override: Option<SmoothingCurve>,
}

impl CcEvent {
    pub fn from_cc7(sample_index: u64, address: CcAddress, value: u8) -> Result<Self, CcSlewError> {
        let target_norm = CcResolution::normalize_u8(value)?;
        Ok(Self {
            sample_index,
            address,
            target_norm,
            resolution: CcResolution::Bit7,
            curve_override: None,
        })
    }

    pub fn from_cc14(
        sample_index: u64,
        address: CcAddress,
        value: u16,
    ) -> Result<Self, CcSlewError> {
        let target_norm = CcResolution::normalize_u16(value)?;
        Ok(Self {
            sample_index,
            address,
            target_norm,
            resolution: CcResolution::Bit14,
            curve_override: None,
        })
    }

    pub fn from_normalized(
        sample_index: u64,
        address: CcAddress,
        target_norm: f64,
        curve_override: Option<SmoothingCurve>,
    ) -> Result<Self, CcSlewError> {
        validate_normalized(target_norm)?;
        Ok(Self {
            sample_index,
            address,
            target_norm,
            resolution: CcResolution::Bit14,
            curve_override,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlewSampleTelemetry {
    pub sample_index: u64,
    pub target: f64,
    pub smoothed: f64,
    pub instant_delta: f64,
    pub slew_clamped: bool,
    pub zipper_risk: ZipperRiskLevel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipperAuditEntry {
    pub sample_index: u64,
    pub address: CcAddress,
    pub previous_target: f64,
    pub new_target: f64,
    pub step_magnitude: f64,
    pub planned_ramp_samples: usize,
    pub risk_level: ZipperRiskLevel,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipperSummaryReport {
    pub processed_samples: u64,
    pub clamped_samples: u64,
    pub peak_delta: f64,
    pub rms_delta: f64,
    pub max_risk: ZipperRiskLevel,
    pub zipper_violations: u64,
    pub step_events_detected: u64,
    pub converged: bool,
    pub risk_histogram: BTreeMap<ZipperRiskLevel, u64>,
    pub verdict_zh: String,
}

pub fn validate_normalized(value: f64) -> Result<(), CcSlewError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(CcSlewError::InvalidNormalizedValue {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

pub fn classify_zipper_risk(delta: f64, budget: f64) -> ZipperRiskLevel {
    let abs_delta = delta.abs();
    let ratio = abs_delta / budget.max(1.0e-12);
    if ratio <= 1.0 {
        ZipperRiskLevel::Safe
    } else if ratio <= 2.0 {
        ZipperRiskLevel::Caution
    } else if ratio <= 4.0 {
        ZipperRiskLevel::High
    } else {
        ZipperRiskLevel::Critical
    }
}

pub fn compute_one_pole_alpha(sample_rate_hz: f64, tau_ms: f64) -> Result<f64, CcSlewError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(CcSlewError::InvalidSampleRate);
    }
    if !tau_ms.is_finite() || tau_ms <= 0.0 {
        return Err(CcSlewError::InvalidTimeConstant { label: "tau_ms" });
    }
    let tau_sec = tau_ms * 0.001;
    let exponent = -1.0 / (sample_rate_hz * tau_sec);
    let alpha = 1.0 - exponent.exp();
    Ok(alpha.clamp(0.0, 1.0))
}

pub fn evaluate_curve(curve: SmoothingCurve, progress: f64) -> f64 {
    let t = progress.clamp(0.0, 1.0);
    match curve {
        SmoothingCurve::Linear | SmoothingCurve::ExponentialOnePole => t,
        SmoothingCurve::CosineHalf => 0.5 * (1.0 - (core::f64::consts::PI * t).cos()),
        SmoothingCurve::SmoothStepCubic => t * t * (3.0 - 2.0 * t),
        SmoothingCurve::CriticallyDamped => {
            let scaled = 6.0 * t;
            let raw = 1.0 - (1.0 + scaled) * (-scaled).exp();
            let norm = 1.0 - 7.0 * (-6.0_f64).exp();
            (raw / norm).clamp(0.0, 1.0)
        }
    }
}

pub fn evaluate_zipper_guard(
    samples: &[f64],
    budget: f64,
) -> Result<ZipperSummaryReport, CcSlewError> {
    if samples.is_empty() {
        return Err(CcSlewError::EmptyInput);
    }
    if !budget.is_finite() || budget <= 0.0 {
        return Err(CcSlewError::InvalidZipperBudget);
    }
    let mut risk_histogram = BTreeMap::new();
    let mut peak_delta = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut max_risk = ZipperRiskLevel::Safe;
    let mut violations = 0_u64;
    let mut prev = samples[0];
    let mut delta_count = 0_u64;

    for &sample in samples.iter().skip(1) {
        let delta = (sample - prev).abs();
        prev = sample;
        delta_count += 1;
        sum_sq += delta * delta;
        if delta > peak_delta {
            peak_delta = delta;
        }
        let risk = classify_zipper_risk(delta, budget);
        if risk > max_risk {
            max_risk = risk;
        }
        if risk != ZipperRiskLevel::Safe {
            violations += 1;
        }
        *risk_histogram.entry(risk).or_insert(0) += 1;
    }

    let rms_delta = if delta_count == 0 {
        0.0
    } else {
        (sum_sq / delta_count as f64).sqrt()
    };

    let verdict_zh = if violations == 0 {
        "防拉链噪声检测通过：全部相邻采样跳变均在预算内".to_string()
    } else {
        format!(
            "防拉链噪声检测发现 {violations} 处超预算跳变，最高风险等级：{}",
            max_risk.label_zh()
        )
    };

    Ok(ZipperSummaryReport {
        processed_samples: samples.len() as u64,
        clamped_samples: 0,
        peak_delta,
        rms_delta,
        max_risk,
        zipper_violations: violations,
        step_events_detected: 0,
        converged: true,
        risk_histogram,
        verdict_zh,
    })
}

#[derive(Debug, Clone)]
pub struct CcLaneState {
    address: CcAddress,
    config: CcSlewConfig,
    current: f64,
    target: f64,
    velocity: f64,
    last_event_sample: u64,
    has_event: bool,
    ramp_active: bool,
    ramp_start_value: f64,
    ramp_target_value: f64,
    ramp_elapsed: usize,
    ramp_duration: usize,
    active_curve: SmoothingCurve,
    processed_samples: u64,
    clamped_samples: u64,
    peak_delta: f64,
    sum_sq_delta: f64,
    max_risk: ZipperRiskLevel,
    zipper_violations: u64,
    step_events_detected: u64,
    risk_histogram: BTreeMap<ZipperRiskLevel, u64>,
}

impl CcLaneState {
    pub fn new(
        address: CcAddress,
        initial_value: f64,
        config: CcSlewConfig,
    ) -> Result<Self, CcSlewError> {
        validate_normalized(initial_value)?;
        config.validate()?;
        let active_curve = config.default_curve;
        Ok(Self {
            address,
            config,
            current: initial_value,
            target: initial_value,
            velocity: 0.0,
            last_event_sample: 0,
            has_event: false,
            ramp_active: false,
            ramp_start_value: initial_value,
            ramp_target_value: initial_value,
            ramp_elapsed: 0,
            ramp_duration: 0,
            active_curve,
            processed_samples: 0,
            clamped_samples: 0,
            peak_delta: 0.0,
            sum_sq_delta: 0.0,
            max_risk: ZipperRiskLevel::Safe,
            zipper_violations: 0,
            step_events_detected: 0,
            risk_histogram: BTreeMap::new(),
        })
    }

    pub fn address(&self) -> CcAddress {
        self.address
    }

    pub fn current_value(&self) -> f64 {
        self.current
    }

    pub fn target_value(&self) -> f64 {
        self.target
    }

    pub fn is_settled(&self) -> bool {
        (self.current - self.target).abs() <= self.config.snap_epsilon && !self.ramp_active
    }

    pub fn set_target(
        &mut self,
        sample_index: u64,
        target_norm: f64,
        curve_override: Option<SmoothingCurve>,
    ) -> Result<Option<ZipperAuditEntry>, CcSlewError> {
        validate_normalized(target_norm)?;
        if self.has_event && sample_index < self.last_event_sample {
            return Err(CcSlewError::NonMonotonicTimestamp {
                previous: self.last_event_sample,
                current: sample_index,
            });
        }
        self.has_event = true;
        self.last_event_sample = sample_index;

        if (target_norm - self.target).abs() <= self.config.deadband {
            return Ok(None);
        }

        let previous_target = self.target;
        self.target = target_norm;
        self.active_curve = curve_override.unwrap_or(self.config.default_curve);

        let step_magnitude = (target_norm - self.current).abs();
        let is_step = step_magnitude >= self.config.step_jump_threshold;
        if is_step {
            self.step_events_detected += 1;
            let planned_ramp_samples = self.config.plan_ramp_samples(step_magnitude);
            self.ramp_active = self.active_curve != SmoothingCurve::ExponentialOnePole;
            self.ramp_start_value = self.current;
            self.ramp_target_value = target_norm;
            self.ramp_elapsed = 0;
            self.ramp_duration = planned_ramp_samples;

            let risk_level = classify_zipper_risk(step_magnitude, self.config.zipper_delta_budget);
            let summary_zh = format!(
                "通道 {} CC {} 在采样点 {sample_index} 检测到步阶跳变 {:.4}，计划以 {} 平滑 {planned_ramp_samples} 个采样点",
                self.address.channel(),
                self.address.cc(),
                step_magnitude,
                self.active_curve.label_zh()
            );
            return Ok(Some(ZipperAuditEntry {
                sample_index,
                address: self.address,
                previous_target,
                new_target: target_norm,
                step_magnitude,
                planned_ramp_samples,
                risk_level,
                summary_zh,
            }));
        }

        self.ramp_active = false;
        Ok(None)
    }

    pub fn process_sample(&mut self, sample_index: u64) -> SlewSampleTelemetry {
        let previous = self.current;
        let desired = if self.ramp_active && self.ramp_duration > 0 {
            self.ramp_elapsed = self.ramp_elapsed.saturating_add(1);
            let progress = (self.ramp_elapsed as f64 / self.ramp_duration as f64).clamp(0.0, 1.0);
            let shaped = evaluate_curve(self.active_curve, progress);
            if self.ramp_elapsed >= self.ramp_duration {
                self.ramp_active = false;
                self.ramp_target_value
            } else {
                self.ramp_start_value + (self.ramp_target_value - self.ramp_start_value) * shaped
            }
        } else if self.active_curve == SmoothingCurve::ExponentialOnePole {
            let alpha =
                compute_one_pole_alpha(self.config.sample_rate_hz, self.config.one_pole_tau_ms)
                    .unwrap_or(1.0);
            previous + (self.target - previous) * alpha
        } else {
            self.target
        };

        let raw_delta = desired - previous;
        let max_up = self.config.max_rise_per_sample();
        let max_down = self.config.max_fall_per_sample();
        let (limited_delta, slew_clamped) = if raw_delta > max_up {
            (max_up, true)
        } else if raw_delta < -max_down {
            (-max_down, true)
        } else {
            (raw_delta, false)
        };

        let mut next_value = (previous + limited_delta).clamp(0.0, 1.0);
        if (self.target - next_value).abs() <= self.config.snap_epsilon && !self.ramp_active {
            next_value = self.target;
        }

        let applied_delta = next_value - previous;
        self.velocity = applied_delta;
        self.current = next_value;
        self.processed_samples += 1;
        if slew_clamped {
            self.clamped_samples += 1;
        }

        let abs_delta = applied_delta.abs();
        self.sum_sq_delta += abs_delta * abs_delta;
        if abs_delta > self.peak_delta {
            self.peak_delta = abs_delta;
        }

        let zipper_risk = classify_zipper_risk(abs_delta, self.config.zipper_delta_budget);
        if zipper_risk > self.max_risk {
            self.max_risk = zipper_risk;
        }
        if zipper_risk != ZipperRiskLevel::Safe {
            self.zipper_violations += 1;
        }
        *self.risk_histogram.entry(zipper_risk).or_insert(0) += 1;

        SlewSampleTelemetry {
            sample_index,
            target: self.target,
            smoothed: self.current,
            instant_delta: applied_delta,
            slew_clamped,
            zipper_risk,
        }
    }

    pub fn process_block(
        &mut self,
        start_sample: u64,
        block_size: usize,
    ) -> Result<Vec<f64>, CcSlewError> {
        if block_size == 0 {
            return Err(CcSlewError::InvalidBlockSize);
        }
        let mut out = Vec::with_capacity(block_size);
        for offset in 0..block_size {
            let sample_index = start_sample.saturating_add(offset as u64);
            let telemetry = self.process_sample(sample_index);
            out.push(telemetry.smoothed);
        }
        Ok(out)
    }

    pub fn reset(&mut self, initial_value: f64) -> Result<(), CcSlewError> {
        validate_normalized(initial_value)?;
        self.current = initial_value;
        self.target = initial_value;
        self.velocity = 0.0;
        self.has_event = false;
        self.last_event_sample = 0;
        self.ramp_active = false;
        self.ramp_start_value = initial_value;
        self.ramp_target_value = initial_value;
        self.ramp_elapsed = 0;
        self.ramp_duration = 0;
        self.processed_samples = 0;
        self.clamped_samples = 0;
        self.peak_delta = 0.0;
        self.sum_sq_delta = 0.0;
        self.max_risk = ZipperRiskLevel::Safe;
        self.zipper_violations = 0;
        self.step_events_detected = 0;
        self.risk_histogram.clear();
        Ok(())
    }

    pub fn snap_to_target(&mut self) {
        self.current = self.target;
        self.velocity = 0.0;
        self.ramp_active = false;
        self.ramp_elapsed = 0;
        self.ramp_duration = 0;
    }

    pub fn report(&self) -> ZipperSummaryReport {
        let rms_delta = if self.processed_samples == 0 {
            0.0
        } else {
            (self.sum_sq_delta / self.processed_samples as f64).sqrt()
        };
        let converged = self.is_settled();
        let verdict_zh = if self.zipper_violations == 0 && converged {
            format!(
                "通道 {} CC {} 运行平稳且已收敛至目标值",
                self.address.channel(),
                self.address.cc()
            )
        } else if self.zipper_violations == 0 {
            format!(
                "通道 {} CC {} 平滑进行中，未出现超预算拉链噪声",
                self.address.channel(),
                self.address.cc()
            )
        } else {
            format!(
                "通道 {} CC {} 出现 {} 次超预算跳变，最高风险等级：{}",
                self.address.channel(),
                self.address.cc(),
                self.zipper_violations,
                self.max_risk.label_zh()
            )
        };

        ZipperSummaryReport {
            processed_samples: self.processed_samples,
            clamped_samples: self.clamped_samples,
            peak_delta: self.peak_delta,
            rms_delta,
            max_risk: self.max_risk,
            zipper_violations: self.zipper_violations,
            step_events_detected: self.step_events_detected,
            converged,
            risk_histogram: self.risk_histogram.clone(),
            verdict_zh,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CcSlewBank {
    lanes: BTreeMap<CcAddress, CcLaneState>,
    active_lanes: BTreeSet<CcAddress>,
    audit_log: VecDeque<ZipperAuditEntry>,
    audit_capacity: usize,
}

impl CcSlewBank {
    pub fn new(audit_capacity: usize) -> Result<Self, CcSlewError> {
        if audit_capacity == 0 {
            return Err(CcSlewError::AuditCapacityZero);
        }
        Ok(Self {
            lanes: BTreeMap::new(),
            active_lanes: BTreeSet::new(),
            audit_log: VecDeque::new(),
            audit_capacity,
        })
    }

    pub fn register_lane(
        &mut self,
        address: CcAddress,
        initial_value: f64,
        config: CcSlewConfig,
    ) -> Result<(), CcSlewError> {
        let lane = CcLaneState::new(address, initial_value, config)?;
        self.lanes.insert(address, lane);
        self.active_lanes.remove(&address);
        Ok(())
    }

    pub fn unregister_lane(&mut self, address: CcAddress) -> bool {
        self.active_lanes.remove(&address);
        self.lanes.remove(&address).is_some()
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn active_lanes(&self) -> &BTreeSet<CcAddress> {
        &self.active_lanes
    }

    pub fn audit_log(&self) -> &VecDeque<ZipperAuditEntry> {
        &self.audit_log
    }

    pub fn lane(&self, address: CcAddress) -> Option<&CcLaneState> {
        self.lanes.get(&address)
    }

    pub fn submit_event(
        &mut self,
        event: &CcEvent,
    ) -> Result<Option<ZipperAuditEntry>, CcSlewError> {
        let lane = self
            .lanes
            .get_mut(&event.address)
            .ok_or(CcSlewError::ChannelNotRegistered {
                channel: event.address.channel(),
                cc: event.address.cc(),
            })?;
        let audit = lane.set_target(event.sample_index, event.target_norm, event.curve_override)?;
        if !lane.is_settled() {
            self.active_lanes.insert(event.address);
        }
        if let Some(ref entry) = audit {
            if self.audit_log.len() >= self.audit_capacity {
                self.audit_log.pop_front();
            }
            self.audit_log.push_back(entry.clone());
        }
        Ok(audit)
    }

    pub fn render_lane_block(
        &mut self,
        address: CcAddress,
        start_sample: u64,
        block_size: usize,
    ) -> Result<Vec<f64>, CcSlewError> {
        let lane = self
            .lanes
            .get_mut(&address)
            .ok_or(CcSlewError::ChannelNotRegistered {
                channel: address.channel(),
                cc: address.cc(),
            })?;
        let out = lane.process_block(start_sample, block_size)?;
        if lane.is_settled() {
            self.active_lanes.remove(&address);
        } else {
            self.active_lanes.insert(address);
        }
        Ok(out)
    }

    pub fn render_block_with_events(
        &mut self,
        address: CcAddress,
        start_sample: u64,
        block_size: usize,
        events: &[CcEvent],
    ) -> Result<Vec<f64>, CcSlewError> {
        if block_size == 0 {
            return Err(CcSlewError::InvalidBlockSize);
        }
        if !self.lanes.contains_key(&address) {
            return Err(CcSlewError::ChannelNotRegistered {
                channel: address.channel(),
                cc: address.cc(),
            });
        }

        let end_sample = start_sample.saturating_add(block_size as u64);
        let mut cursor = 0_usize;
        let mut out = Vec::with_capacity(block_size);

        for event in events {
            if event.address != address {
                continue;
            }
            if event.sample_index < start_sample {
                self.submit_event(event)?;
                continue;
            }
            if event.sample_index >= end_sample {
                break;
            }
            let target_offset = (event.sample_index - start_sample) as usize;
            while cursor < target_offset {
                let sample_index = start_sample.saturating_add(cursor as u64);
                let lane =
                    self.lanes
                        .get_mut(&address)
                        .ok_or(CcSlewError::ChannelNotRegistered {
                            channel: address.channel(),
                            cc: address.cc(),
                        })?;
                out.push(lane.process_sample(sample_index).smoothed);
                cursor += 1;
            }
            self.submit_event(event)?;
        }

        while cursor < block_size {
            let sample_index = start_sample.saturating_add(cursor as u64);
            let lane = self
                .lanes
                .get_mut(&address)
                .ok_or(CcSlewError::ChannelNotRegistered {
                    channel: address.channel(),
                    cc: address.cc(),
                })?;
            out.push(lane.process_sample(sample_index).smoothed);
            cursor += 1;
        }

        if let Some(lane) = self.lanes.get(&address) {
            if lane.is_settled() {
                self.active_lanes.remove(&address);
            } else {
                self.active_lanes.insert(address);
            }
        }
        Ok(out)
    }

    pub fn global_report(&self) -> ZipperSummaryReport {
        let mut processed_samples = 0_u64;
        let mut clamped_samples = 0_u64;
        let mut peak_delta = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut max_risk = ZipperRiskLevel::Safe;
        let mut zipper_violations = 0_u64;
        let mut step_events_detected = 0_u64;
        let mut all_converged = true;
        let mut risk_histogram = BTreeMap::new();

        for lane in self.lanes.values() {
            processed_samples += lane.processed_samples;
            clamped_samples += lane.clamped_samples;
            sum_sq += lane.sum_sq_delta;
            zipper_violations += lane.zipper_violations;
            step_events_detected += lane.step_events_detected;
            if lane.peak_delta > peak_delta {
                peak_delta = lane.peak_delta;
            }
            if lane.max_risk > max_risk {
                max_risk = lane.max_risk;
            }
            if !lane.is_settled() {
                all_converged = false;
            }
            for (&level, &count) in &lane.risk_histogram {
                *risk_histogram.entry(level).or_insert(0) += count;
            }
        }

        let rms_delta = if processed_samples == 0 {
            0.0
        } else {
            (sum_sq / processed_samples as f64).sqrt()
        };

        let verdict_zh = if zipper_violations == 0 {
            format!(
                "全局防拉链规范汇总：{} 个通道全部安全，收敛状态：{}",
                self.lanes.len(),
                if all_converged {
                    "已收敛"
                } else {
                    "平滑中"
                }
            )
        } else {
            format!(
                "全局防拉链规范汇总：检测到 {zipper_violations} 次超预算跳变，最高风险等级：{}",
                max_risk.label_zh()
            )
        };

        ZipperSummaryReport {
            processed_samples,
            clamped_samples,
            peak_delta,
            rms_delta,
            max_risk,
            zipper_violations,
            step_events_detected,
            converged: all_converged,
            risk_histogram,
            verdict_zh,
        }
    }

    pub fn format_policy_digest(&self) -> String {
        format!(
            "MIDI CC 压摆率限制器与防拉链噪声滤波规范：已注册 {} 个控制器通道，活跃平滑通道 {} 个，累计审计条目 {} 条",
            self.lanes.len(),
            self.active_lanes.len(),
            self.audit_log.len()
        )
    }
}

#[cfg(test)]
mod tests;
