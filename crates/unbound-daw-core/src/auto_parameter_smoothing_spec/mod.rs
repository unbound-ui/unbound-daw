use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum SmoothingSpecError {
    InvalidSampleRate { value: f64 },
    InvalidTimeConstantMs { value: f64 },
    InvalidDampingRatio { value: f64 },
    InvalidSlewRate { value: f64 },
    InvalidRange { min: f64, max: f64 },
    NonFiniteValue { value: f64 },
    InvalidEpsilon { value: f64 },
    InvalidSubBlockSize { size: usize },
    EmptyParamId,
    DuplicateParamId { param_id: String },
    UnknownParamId { param_id: String },
}

impl fmt::Display for SmoothingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率必须为有限正数，当前值为 {value}")
            }
            Self::InvalidTimeConstantMs { value } => {
                write!(f, "平滑时间常数必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidDampingRatio { value } => {
                write!(f, "阻尼比必须为有限正数，当前值为 {value}")
            }
            Self::InvalidSlewRate { value } => {
                write!(f, "最大斜率限制必须为有限正数，当前值为 {value}")
            }
            Self::InvalidRange { min, max } => {
                write!(f, "参数范围无效，下限 {min} 必须小于上限 {max}")
            }
            Self::NonFiniteValue { value } => {
                write!(f, "参数值必须为有限浮点数，当前值为 {value}")
            }
            Self::InvalidEpsilon { value } => {
                write!(f, "收敛容差必须为有限正数，当前值为 {value}")
            }
            Self::InvalidSubBlockSize { size } => {
                write!(f, "子块采样点数必须大于零，当前值为 {size}")
            }
            Self::EmptyParamId => write!(f, "参数标识不能为空"),
            Self::DuplicateParamId { param_id } => {
                write!(f, "参数标识已存在：{param_id}")
            }
            Self::UnknownParamId { param_id } => {
                write!(f, "未找到指定参数标识：{param_id}")
            }
        }
    }
}

impl Error for SmoothingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothingLaw {
    Step,
    OnePoleExponential,
    LinearRamp,
    CriticallyDampedSpring,
    SlewLimited,
}

impl SmoothingLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Step => "瞬时阶跃",
            Self::OnePoleExponential => "一阶指数平滑",
            Self::LinearRamp => "线性斜坡",
            Self::CriticallyDampedSpring => "临界阻尼弹簧",
            Self::SlewLimited => "斜率限幅平滑",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmoothingConfig {
    pub sample_rate_hz: f64,
    pub law: SmoothingLaw,
    pub time_constant_ms: f64,
    pub damping_ratio: f64,
    pub max_slew_per_second: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub settle_epsilon: f64,
    pub sub_block_frames: usize,
}

impl Default for SmoothingConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            law: SmoothingLaw::CriticallyDampedSpring,
            time_constant_ms: 15.0,
            damping_ratio: 1.0,
            max_slew_per_second: 12.0,
            min_value: 0.0,
            max_value: 1.0,
            settle_epsilon: 1.0e-5,
            sub_block_frames: 64,
        }
    }
}

impl SmoothingConfig {
    pub fn validate(&self) -> Result<(), SmoothingSpecError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(SmoothingSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.time_constant_ms.is_finite() || self.time_constant_ms < 0.0 {
            return Err(SmoothingSpecError::InvalidTimeConstantMs {
                value: self.time_constant_ms,
            });
        }
        if !self.damping_ratio.is_finite() || self.damping_ratio <= 0.0 {
            return Err(SmoothingSpecError::InvalidDampingRatio {
                value: self.damping_ratio,
            });
        }
        if !self.max_slew_per_second.is_finite() || self.max_slew_per_second <= 0.0 {
            return Err(SmoothingSpecError::InvalidSlewRate {
                value: self.max_slew_per_second,
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(SmoothingSpecError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if !self.settle_epsilon.is_finite() || self.settle_epsilon <= 0.0 {
            return Err(SmoothingSpecError::InvalidEpsilon {
                value: self.settle_epsilon,
            });
        }
        if self.sub_block_frames == 0 {
            return Err(SmoothingSpecError::InvalidSubBlockSize {
                size: self.sub_block_frames,
            });
        }
        Ok(())
    }

    pub fn clamp_value(&self, value: f64) -> f64 {
        value.clamp(self.min_value, self.max_value)
    }

    pub fn one_pole_alpha(&self) -> f64 {
        if self.time_constant_ms == 0.0 {
            return 1.0;
        }
        let tau_sec = self.time_constant_ms * 0.001;
        let dt = 1.0 / self.sample_rate_hz;
        1.0 - (-dt / tau_sec).exp()
    }

    pub fn natural_omega(&self) -> f64 {
        if self.time_constant_ms == 0.0 {
            return self.sample_rate_hz;
        }
        let tau_sec = self.time_constant_ms * 0.001;
        2.0 / tau_sec
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipperNoiseMetrics {
    pub max_step_delta: f64,
    pub rms_step_delta: f64,
    pub overshoot: f64,
    pub settle_sample: Option<usize>,
    pub sub_block_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CriticallyDampedSmoother {
    config: SmoothingConfig,
    current: f64,
    velocity: f64,
    target: f64,
    remaining_ramp_samples: usize,
    ramp_step: f64,
}

impl CriticallyDampedSmoother {
    pub fn new(config: SmoothingConfig, initial: f64) -> Result<Self, SmoothingSpecError> {
        config.validate()?;
        if !initial.is_finite() {
            return Err(SmoothingSpecError::NonFiniteValue { value: initial });
        }
        let clamped = config.clamp_value(initial);
        Ok(Self {
            config,
            current: clamped,
            velocity: 0.0,
            target: clamped,
            remaining_ramp_samples: 0,
            ramp_step: 0.0,
        })
    }

    pub fn config(&self) -> &SmoothingConfig {
        &self.config
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn velocity(&self) -> f64 {
        self.velocity
    }

    pub fn is_settled(&self) -> bool {
        let diff = (self.target - self.current).abs();
        let vel_limit = self.config.settle_epsilon * self.config.sample_rate_hz;
        diff <= self.config.settle_epsilon && self.velocity.abs() <= vel_limit
    }

    pub fn snap_to(&mut self, value: f64) -> Result<(), SmoothingSpecError> {
        if !value.is_finite() {
            return Err(SmoothingSpecError::NonFiniteValue { value });
        }
        let clamped = self.config.clamp_value(value);
        self.current = clamped;
        self.target = clamped;
        self.velocity = 0.0;
        self.remaining_ramp_samples = 0;
        self.ramp_step = 0.0;
        Ok(())
    }

    pub fn set_target(&mut self, value: f64) -> Result<(), SmoothingSpecError> {
        if !value.is_finite() {
            return Err(SmoothingSpecError::NonFiniteValue { value });
        }
        let clamped = self.config.clamp_value(value);
        self.target = clamped;
        if self.config.law == SmoothingLaw::LinearRamp {
            let samples = ((self.config.time_constant_ms * 0.001) * self.config.sample_rate_hz)
                .round()
                .max(1.0) as usize;
            self.remaining_ramp_samples = samples;
            self.ramp_step = (clamped - self.current) / (samples as f64);
        }
        Ok(())
    }

    pub fn next_sample(&mut self) -> f64 {
        let prev = self.current;
        match self.config.law {
            SmoothingLaw::Step => {
                self.current = self.target;
                self.velocity = 0.0;
            }
            SmoothingLaw::OnePoleExponential => {
                let alpha = self.config.one_pole_alpha();
                self.current = self.current + (self.target - self.current) * alpha;
                if (self.target - self.current).abs() <= self.config.settle_epsilon {
                    self.current = self.target;
                    self.velocity = 0.0;
                } else {
                    self.velocity = (self.current - prev) * self.config.sample_rate_hz;
                }
            }
            SmoothingLaw::LinearRamp => {
                if self.remaining_ramp_samples > 1 {
                    self.current = self.config.clamp_value(self.current + self.ramp_step);
                    self.remaining_ramp_samples -= 1;
                    self.velocity = (self.current - prev) * self.config.sample_rate_hz;
                } else {
                    self.current = self.target;
                    self.remaining_ramp_samples = 0;
                    self.ramp_step = 0.0;
                    self.velocity = 0.0;
                }
            }
            SmoothingLaw::CriticallyDampedSpring => {
                if self.config.time_constant_ms == 0.0 {
                    self.current = self.target;
                    self.velocity = 0.0;
                } else {
                    let dt = 1.0 / self.config.sample_rate_hz;
                    let omega = self.config.natural_omega();
                    let zeta = self.config.damping_ratio;
                    let err = self.current - self.target;
                    let accel = -(omega * omega * err) - (2.0 * zeta * omega * self.velocity);
                    self.velocity += accel * dt;
                    self.current += self.velocity * dt;
                    let max_step = self.config.max_slew_per_second * dt;
                    let step = self.current - prev;
                    if step.abs() > max_step {
                        self.current = prev + step.signum() * max_step;
                        self.velocity = (self.current - prev) * self.config.sample_rate_hz;
                    }
                    self.current = self.config.clamp_value(self.current);
                    if (self.target - self.current).abs() <= self.config.settle_epsilon
                        && self.velocity.abs() <= self.config.settle_epsilon * omega
                    {
                        self.current = self.target;
                        self.velocity = 0.0;
                    }
                }
            }
            SmoothingLaw::SlewLimited => {
                let dt = 1.0 / self.config.sample_rate_hz;
                let max_step = self.config.max_slew_per_second * dt;
                let diff = self.target - self.current;
                if diff.abs() <= max_step {
                    self.current = self.target;
                    self.velocity = 0.0;
                } else {
                    let step = diff.signum() * max_step;
                    self.current = self.config.clamp_value(self.current + step);
                    self.velocity = step * self.config.sample_rate_hz;
                }
            }
        }
        self.current
    }

    pub fn render_block(&mut self, output: &mut [f64]) -> ZipperNoiseMetrics {
        let mut prev = self.current;
        let mut max_step_delta = 0.0_f64;
        let mut sum_sq_delta = 0.0_f64;
        let mut overshoot = 0.0_f64;
        let mut settle_sample = None;
        let initial_sign = (self.target - self.current).signum();

        for (idx, slot) in output.iter_mut().enumerate() {
            let val = self.next_sample();
            *slot = val;
            let delta = (val - prev).abs();
            if delta > max_step_delta {
                max_step_delta = delta;
            }
            sum_sq_delta += delta * delta;
            let signed_over = (val - self.target) * initial_sign;
            if initial_sign != 0.0 && signed_over > overshoot {
                overshoot = signed_over;
            }
            if settle_sample.is_none() && self.is_settled() {
                settle_sample = Some(idx);
            }
            prev = val;
        }

        let rms_step_delta = if output.is_empty() {
            0.0
        } else {
            (sum_sq_delta / (output.len() as f64)).sqrt()
        };
        let sub_block_count = if output.is_empty() {
            0
        } else {
            output.len().div_ceil(self.config.sub_block_frames)
        };

        ZipperNoiseMetrics {
            max_step_delta,
            rms_step_delta,
            overshoot,
            settle_sample,
            sub_block_count,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct ParameterSmoothingBank {
    smoothers: BTreeMap<String, CriticallyDampedSmoother>,
}

impl ParameterSmoothingBank {
    pub fn new() -> Self {
        Self {
            smoothers: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        param_id: &str,
        config: SmoothingConfig,
        initial: f64,
    ) -> Result<(), SmoothingSpecError> {
        if param_id.trim().is_empty() {
            return Err(SmoothingSpecError::EmptyParamId);
        }
        if self.smoothers.contains_key(param_id) {
            return Err(SmoothingSpecError::DuplicateParamId {
                param_id: param_id.to_owned(),
            });
        }
        let smoother = CriticallyDampedSmoother::new(config, initial)?;
        self.smoothers.insert(param_id.to_owned(), smoother);
        Ok(())
    }

    pub fn set_target(&mut self, param_id: &str, value: f64) -> Result<(), SmoothingSpecError> {
        let smoother =
            self.smoothers
                .get_mut(param_id)
                .ok_or_else(|| SmoothingSpecError::UnknownParamId {
                    param_id: param_id.to_owned(),
                })?;
        smoother.set_target(value)
    }

    pub fn advance_all(&mut self) -> BTreeMap<String, f64> {
        let mut snapshot = BTreeMap::new();
        for (id, smoother) in &mut self.smoothers {
            snapshot.insert(id.clone(), smoother.next_sample());
        }
        snapshot
    }

    pub fn len(&self) -> usize {
        self.smoothers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.smoothers.is_empty()
    }
}
