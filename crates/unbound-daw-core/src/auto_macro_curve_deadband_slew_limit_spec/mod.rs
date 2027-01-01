use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroSpecError {
    InvalidMacroInput(f64),
    EmptyTargetId,
    DuplicateTargetId(String),
    InvalidTargetRange {
        target_id: String,
        min_value: f64,
        max_value: f64,
    },
    InvalidSafeBounds {
        target_id: String,
        safe_min: f64,
        safe_max: f64,
    },
    InvalidCurveParameter(String),
    InvalidLut(String),
    InvalidQuantizationSteps(u32),
    InvalidDeadbandConfig(String),
    InvalidSlewRateConfig(String),
    InvalidTimingConfig(String),
    EmptyTargetBindings,
    TargetNotFound(String),
}

impl fmt::Display for MacroSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMacroInput(v) => {
                write!(f, "宏参数输入值无效或超出归一化区间 [0.0, 1.0]：{}", v)
            }
            Self::EmptyTargetId => write!(f, "目标参数标识不能为空"),
            Self::DuplicateTargetId(id) => write!(f, "目标参数标识重复：{}", id),
            Self::InvalidTargetRange {
                target_id,
                min_value,
                max_value,
            } => write!(
                f,
                "目标参数 {} 的映射区间无效：最小值 {} 大于最大值 {} 或包含非有限数值",
                target_id, min_value, max_value
            ),
            Self::InvalidSafeBounds {
                target_id,
                safe_min,
                safe_max,
            } => write!(
                f,
                "目标参数 {} 的安全边界无效：下限 {} 大于上限 {} 或包含非有限数值",
                target_id, safe_min, safe_max
            ),
            Self::InvalidCurveParameter(msg) => write!(f, "响应曲线参数无效：{}", msg),
            Self::InvalidLut(msg) => write!(f, "分段线性查找表配置无效：{}", msg),
            Self::InvalidQuantizationSteps(steps) => {
                write!(f, "离散步进量化级数必须大于等于 2，当前值：{}", steps)
            }
            Self::InvalidDeadbandConfig(msg) => write!(f, "死区与迟滞配置无效：{}", msg),
            Self::InvalidSlewRateConfig(msg) => write!(f, "压摆率限幅配置无效：{}", msg),
            Self::InvalidTimingConfig(msg) => write!(f, "采样率或帧间隔配置无效：{}", msg),
            Self::EmptyTargetBindings => write!(f, "宏参数映射目标列表不能为空"),
            Self::TargetNotFound(id) => write!(f, "未找到指定的目标参数：{}", id),
        }
    }
}

impl std::error::Error for MacroSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LutPoint {
    pub input: f64,
    pub output: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { steepness: f64 },
    SCurve { tension: f64 },
    PiecewiseLinearLut { points: Vec<LutPoint> },
}

impl ResponseCurve {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || *exponent <= 0.0 {
                    return Err(MacroSpecError::InvalidCurveParameter(format!(
                        "指数曲线幂次必须为有限正数，当前值：{}",
                        exponent
                    )));
                }
                Ok(())
            }
            Self::Logarithmic { steepness } => {
                if !steepness.is_finite() || *steepness <= 0.0 {
                    return Err(MacroSpecError::InvalidCurveParameter(format!(
                        "对数曲线陡度系数必须为有限正数，当前值：{}",
                        steepness
                    )));
                }
                Ok(())
            }
            Self::SCurve { tension } => {
                if !tension.is_finite() || *tension <= 0.0 {
                    return Err(MacroSpecError::InvalidCurveParameter(format!(
                        "S 曲线张力系数必须为有限正数，当前值：{}",
                        tension
                    )));
                }
                Ok(())
            }
            Self::PiecewiseLinearLut { points } => {
                if points.len() < 2 {
                    return Err(MacroSpecError::InvalidLut(
                        "查找表至少需要包含 2 个控制点".to_string(),
                    ));
                }
                for point in points {
                    if !point.input.is_finite() || !point.output.is_finite() {
                        return Err(MacroSpecError::InvalidLut(
                            "查找表控制点坐标必须为有限数值".to_string(),
                        ));
                    }
                    if point.input < 0.0 || point.input > 1.0 {
                        return Err(MacroSpecError::InvalidLut(format!(
                            "查找表输入坐标超出 [0.0, 1.0]：{}",
                            point.input
                        )));
                    }
                }
                let first_input = points[0].input;
                let last_input = points[points.len() - 1].input;
                if first_input.abs() > 1e-12 || (last_input - 1.0).abs() > 1e-12 {
                    return Err(MacroSpecError::InvalidLut(
                        "查找表输入坐标必须从 0.0 开始并以 1.0 结束".to_string(),
                    ));
                }
                for idx in 1..points.len() {
                    if points[idx].input <= points[idx - 1].input {
                        return Err(MacroSpecError::InvalidLut(format!(
                            "查找表输入坐标必须严格单调递增，索引 {} 处不满足条件",
                            idx
                        )));
                    }
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, normalized_input: f64) -> Result<f64, MacroSpecError> {
        validate_normalized_input(normalized_input)?;
        self.validate()?;
        let out = match self {
            Self::Linear => normalized_input,
            Self::Exponential { exponent } => normalized_input.powf(*exponent),
            Self::Logarithmic { steepness } => {
                (1.0 + steepness * normalized_input).ln() / (1.0 + steepness).ln()
            }
            Self::SCurve { tension } => {
                if normalized_input <= 0.5 {
                    0.5 * (2.0 * normalized_input).powf(*tension)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - normalized_input)).powf(*tension)
                }
            }
            Self::PiecewiseLinearLut { points } => interpolate_lut(points, normalized_input),
        };
        Ok(canonicalize_zero(out))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetSafeBounds {
    pub safe_min: f64,
    pub safe_max: f64,
}

impl TargetSafeBounds {
    pub fn new(safe_min: f64, safe_max: f64) -> Result<Self, MacroSpecError> {
        if !safe_min.is_finite() || !safe_max.is_finite() || safe_min > safe_max {
            return Err(MacroSpecError::InvalidSafeBounds {
                target_id: "未命名目标".to_string(),
                safe_min,
                safe_max,
            });
        }
        Ok(Self {
            safe_min: canonicalize_zero(safe_min),
            safe_max: canonicalize_zero(safe_max),
        })
    }

    pub fn contains(&self, value: f64) -> bool {
        value.is_finite() && value >= self.safe_min && value <= self.safe_max
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroTargetBinding {
    pub target_id: String,
    pub min_value: f64,
    pub max_value: f64,
    pub inverted: bool,
    pub curve: ResponseCurve,
    pub quantization_steps: Option<u32>,
    pub safe_bounds: Option<TargetSafeBounds>,
    pub initial_value: Option<f64>,
    pub slew_override: Option<SlewRateConfig>,
}

impl MacroTargetBinding {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        if self.target_id.trim().is_empty() {
            return Err(MacroSpecError::EmptyTargetId);
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value > self.max_value
        {
            return Err(MacroSpecError::InvalidTargetRange {
                target_id: self.target_id.clone(),
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        self.curve.validate()?;
        if let Some(steps) = self.quantization_steps
            && steps < 2
        {
            return Err(MacroSpecError::InvalidQuantizationSteps(steps));
        }
        if let Some(bounds) = self.safe_bounds
            && (!bounds.safe_min.is_finite()
                || !bounds.safe_max.is_finite()
                || bounds.safe_min > bounds.safe_max)
        {
            return Err(MacroSpecError::InvalidSafeBounds {
                target_id: self.target_id.clone(),
                safe_min: bounds.safe_min,
                safe_max: bounds.safe_max,
            });
        }
        if let Some(init) = self.initial_value
            && !init.is_finite()
        {
            return Err(MacroSpecError::InvalidTargetRange {
                target_id: self.target_id.clone(),
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if let Some(slew) = self.slew_override {
            slew.validate()?;
        }
        Ok(())
    }

    pub fn map_normalized(&self, normalized_input: f64) -> Result<f64, MacroSpecError> {
        validate_normalized_input(normalized_input)?;
        self.validate()?;
        let effective_input = if self.inverted {
            1.0 - normalized_input
        } else {
            normalized_input
        };
        let shaped = self.curve.evaluate(effective_input)?;
        let quantized = match self.quantization_steps {
            Some(steps) => {
                let intervals = (steps - 1) as f64;
                (shaped * intervals).round() / intervals
            }
            None => shaped,
        };
        let mapped = self.min_value + (self.max_value - self.min_value) * quantized;
        Ok(canonicalize_zero(mapped))
    }

    pub fn resolved_initial_value(&self) -> f64 {
        let base = match self.initial_value {
            Some(v) => v,
            None => {
                if self.inverted {
                    self.max_value
                } else {
                    self.min_value
                }
            }
        };
        canonicalize_zero(base)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadbandHysteresisConfig {
    pub deadband_threshold: f64,
    pub hysteresis_band: f64,
    pub edge_snap_epsilon: f64,
}

impl DeadbandHysteresisConfig {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        if !self.deadband_threshold.is_finite()
            || self.deadband_threshold < 0.0
            || self.deadband_threshold > 0.5
        {
            return Err(MacroSpecError::InvalidDeadbandConfig(format!(
                "死区阈值必须位于 [0.0, 0.5]，当前值：{}",
                self.deadband_threshold
            )));
        }
        if !self.hysteresis_band.is_finite()
            || self.hysteresis_band < 0.0
            || self.hysteresis_band > 0.5
        {
            return Err(MacroSpecError::InvalidDeadbandConfig(format!(
                "施密特迟滞带宽必须位于 [0.0, 0.5]，当前值：{}",
                self.hysteresis_band
            )));
        }
        if !self.edge_snap_epsilon.is_finite()
            || self.edge_snap_epsilon < 0.0
            || self.edge_snap_epsilon > 0.1
        {
            return Err(MacroSpecError::InvalidDeadbandConfig(format!(
                "端点吸附容差必须位于 [0.0, 0.1]，当前值：{}",
                self.edge_snap_epsilon
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionDirection {
    Idle,
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadbandFilterResult {
    pub output: f64,
    pub suppressed: bool,
    pub direction: MotionDirection,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeadbandHysteresisFilter {
    config: DeadbandHysteresisConfig,
    initialized: bool,
    stable_value: f64,
    direction: MotionDirection,
    suppressed_points: u64,
}

impl DeadbandHysteresisFilter {
    pub fn new(config: DeadbandHysteresisConfig) -> Result<Self, MacroSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            initialized: false,
            stable_value: 0.0,
            direction: MotionDirection::Idle,
            suppressed_points: 0,
        })
    }

    pub fn process(
        &mut self,
        normalized_input: f64,
    ) -> Result<DeadbandFilterResult, MacroSpecError> {
        validate_normalized_input(normalized_input)?;
        let snapped = apply_edge_snap(normalized_input, self.config.edge_snap_epsilon);
        if !self.initialized {
            self.initialized = true;
            self.stable_value = canonicalize_zero(snapped);
            self.direction = MotionDirection::Idle;
            return Ok(DeadbandFilterResult {
                output: self.stable_value,
                suppressed: false,
                direction: self.direction,
            });
        }
        let delta = snapped - self.stable_value;
        let abs_delta = delta.abs();
        let is_reversing = matches!(
            (self.direction, delta > 0.0, delta < 0.0),
            (MotionDirection::Rising, _, true) | (MotionDirection::Falling, true, _)
        );
        let threshold = if is_reversing {
            self.config.deadband_threshold + self.config.hysteresis_band
        } else {
            self.config.deadband_threshold
        };
        let is_exact_edge_hit = (snapped == 0.0 && self.stable_value > 0.0)
            || (snapped == 1.0 && self.stable_value < 1.0);
        if abs_delta < threshold && !is_exact_edge_hit {
            self.suppressed_points += 1;
            return Ok(DeadbandFilterResult {
                output: self.stable_value,
                suppressed: true,
                direction: self.direction,
            });
        }
        if delta > 0.0 {
            self.direction = MotionDirection::Rising;
        } else if delta < 0.0 {
            self.direction = MotionDirection::Falling;
        }
        self.stable_value = canonicalize_zero(snapped);
        Ok(DeadbandFilterResult {
            output: self.stable_value,
            suppressed: false,
            direction: self.direction,
        })
    }

    pub fn suppressed_points(&self) -> u64 {
        self.suppressed_points
    }

    pub fn stable_value(&self) -> Option<f64> {
        if self.initialized {
            Some(self.stable_value)
        } else {
            None
        }
    }

    pub fn direction(&self) -> MotionDirection {
        self.direction
    }

    pub fn reset(&mut self) {
        self.initialized = false;
        self.stable_value = 0.0;
        self.direction = MotionDirection::Idle;
        self.suppressed_points = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimingConfig {
    SampleRateHz(f64),
    FrameIntervalSeconds(f64),
    BlockTiming {
        sample_rate_hz: f64,
        frames_per_block: u32,
    },
}

impl TimingConfig {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        match self {
            Self::SampleRateHz(hz) => {
                if !hz.is_finite() || *hz <= 0.0 {
                    return Err(MacroSpecError::InvalidTimingConfig(format!(
                        "采样率必须为有限正数，当前值：{}",
                        hz
                    )));
                }
                Ok(())
            }
            Self::FrameIntervalSeconds(dt) => {
                if !dt.is_finite() || *dt <= 0.0 {
                    return Err(MacroSpecError::InvalidTimingConfig(format!(
                        "帧间隔必须为有限正数，当前值：{}",
                        dt
                    )));
                }
                Ok(())
            }
            Self::BlockTiming {
                sample_rate_hz,
                frames_per_block,
            } => {
                if !sample_rate_hz.is_finite() || *sample_rate_hz <= 0.0 {
                    return Err(MacroSpecError::InvalidTimingConfig(format!(
                        "块处理采样率必须为有限正数，当前值：{}",
                        sample_rate_hz
                    )));
                }
                if *frames_per_block == 0 {
                    return Err(MacroSpecError::InvalidTimingConfig(
                        "每块帧数必须大于 0".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn dt_seconds(&self) -> Result<f64, MacroSpecError> {
        self.validate()?;
        let dt = match self {
            Self::SampleRateHz(hz) => 1.0 / *hz,
            Self::FrameIntervalSeconds(dt) => *dt,
            Self::BlockTiming {
                sample_rate_hz,
                frames_per_block,
            } => f64::from(*frames_per_block) / *sample_rate_hz,
        };
        Ok(canonicalize_zero(dt))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewRateConfig {
    pub max_rise_per_sec: f64,
    pub max_fall_per_sec: f64,
}

impl SlewRateConfig {
    pub fn new(max_rise_per_sec: f64, max_fall_per_sec: f64) -> Result<Self, MacroSpecError> {
        let cfg = Self {
            max_rise_per_sec,
            max_fall_per_sec,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        if !self.max_rise_per_sec.is_finite() || self.max_rise_per_sec <= 0.0 {
            return Err(MacroSpecError::InvalidSlewRateConfig(format!(
                "上升压摆率上限必须为有限正数，当前值：{}",
                self.max_rise_per_sec
            )));
        }
        if !self.max_fall_per_sec.is_finite() || self.max_fall_per_sec <= 0.0 {
            return Err(MacroSpecError::InvalidSlewRateConfig(format!(
                "下降压摆率上限必须为有限正数，当前值：{}",
                self.max_fall_per_sec
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlewLimitOutcome {
    PassedThrough,
    RiseLimited,
    FallLimited,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewStepResult {
    pub value: f64,
    pub outcome: SlewLimitOutcome,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlewRateLimiter {
    config: SlewRateConfig,
    dt_seconds: f64,
    initialized: bool,
    current_value: f64,
    rise_limit_triggers: u64,
    fall_limit_triggers: u64,
}

impl SlewRateLimiter {
    pub fn new(config: SlewRateConfig, timing: TimingConfig) -> Result<Self, MacroSpecError> {
        config.validate()?;
        let dt_seconds = timing.dt_seconds()?;
        Ok(Self {
            config,
            dt_seconds,
            initialized: false,
            current_value: 0.0,
            rise_limit_triggers: 0,
            fall_limit_triggers: 0,
        })
    }

    pub fn with_initial_value(
        config: SlewRateConfig,
        timing: TimingConfig,
        initial_value: f64,
    ) -> Result<Self, MacroSpecError> {
        if !initial_value.is_finite() {
            return Err(MacroSpecError::InvalidSlewRateConfig(format!(
                "压摆率限幅器初始值必须为有限数值，当前值：{}",
                initial_value
            )));
        }
        let mut limiter = Self::new(config, timing)?;
        limiter.initialized = true;
        limiter.current_value = canonicalize_zero(initial_value);
        Ok(limiter)
    }

    pub fn step(&mut self, target_value: f64) -> Result<SlewStepResult, MacroSpecError> {
        if !target_value.is_finite() {
            return Err(MacroSpecError::InvalidSlewRateConfig(format!(
                "压摆率限幅器目标值必须为有限数值，当前值：{}",
                target_value
            )));
        }
        if !self.initialized {
            self.initialized = true;
            self.current_value = canonicalize_zero(target_value);
            return Ok(SlewStepResult {
                value: self.current_value,
                outcome: SlewLimitOutcome::PassedThrough,
            });
        }
        let max_rise = self.config.max_rise_per_sec * self.dt_seconds;
        let max_fall = self.config.max_fall_per_sec * self.dt_seconds;
        let delta = target_value - self.current_value;
        let outcome = if delta > max_rise {
            self.current_value = canonicalize_zero(self.current_value + max_rise);
            self.rise_limit_triggers += 1;
            SlewLimitOutcome::RiseLimited
        } else if delta < -max_fall {
            self.current_value = canonicalize_zero(self.current_value - max_fall);
            self.fall_limit_triggers += 1;
            SlewLimitOutcome::FallLimited
        } else {
            self.current_value = canonicalize_zero(target_value);
            SlewLimitOutcome::PassedThrough
        };
        Ok(SlewStepResult {
            value: self.current_value,
            outcome,
        })
    }

    pub fn current_value(&self) -> Option<f64> {
        if self.initialized {
            Some(self.current_value)
        } else {
            None
        }
    }

    pub fn rise_limit_triggers(&self) -> u64 {
        self.rise_limit_triggers
    }

    pub fn fall_limit_triggers(&self) -> u64 {
        self.fall_limit_triggers
    }

    pub fn total_limit_triggers(&self) -> u64 {
        self.rise_limit_triggers + self.fall_limit_triggers
    }

    pub fn dt_seconds(&self) -> f64 {
        self.dt_seconds
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroAutomationConfig {
    pub deadband: DeadbandHysteresisConfig,
    pub default_slew: SlewRateConfig,
    pub timing: TimingConfig,
    pub targets: Vec<MacroTargetBinding>,
}

impl MacroAutomationConfig {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        self.deadband.validate()?;
        self.default_slew.validate()?;
        self.timing.validate()?;
        if self.targets.is_empty() {
            return Err(MacroSpecError::EmptyTargetBindings);
        }
        let mut seen = BTreeSet::new();
        for binding in &self.targets {
            binding.validate()?;
            if !seen.insert(binding.target_id.clone()) {
                return Err(MacroSpecError::DuplicateTargetId(binding.target_id.clone()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetStepReport {
    pub target_id: String,
    pub mapped_value: f64,
    pub output_value: f64,
    pub slew_outcome: SlewLimitOutcome,
    pub rejected_out_of_range: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroFrameOutput {
    pub frame_index: u64,
    pub raw_macro_input: f64,
    pub stabilized_macro_input: f64,
    pub deadband_suppressed: bool,
    pub target_reports: BTreeMap<String, TargetStepReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeterministicSnapshot {
    pub processed_frames: u64,
    pub last_macro_input: f64,
    pub stabilized_macro_input: f64,
    pub target_outputs: BTreeMap<String, f64>,
    pub slew_rise_triggers: u64,
    pub slew_fall_triggers: u64,
    pub deadband_suppressed_points: u64,
    pub out_of_range_rejections: u64,
    pub fnv1a_64: u64,
}

impl DeterministicSnapshot {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.processed_frames);
        hasher.write_f64(self.last_macro_input);
        hasher.write_f64(self.stabilized_macro_input);
        hasher.write_u64(self.slew_rise_triggers);
        hasher.write_u64(self.slew_fall_triggers);
        hasher.write_u64(self.deadband_suppressed_points);
        hasher.write_u64(self.out_of_range_rejections);
        hasher.write_u64(self.target_outputs.len() as u64);
        for (target_id, value) in &self.target_outputs {
            hasher.write_str(target_id);
            hasher.write_f64(*value);
        }
        hasher.finish()
    }

    pub fn verify_fingerprint(&self) -> bool {
        self.fnv1a_64 == self.compute_fingerprint()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticReport {
    pub processed_frames: u64,
    pub slew_rise_triggers: u64,
    pub slew_fall_triggers: u64,
    pub total_slew_triggers: u64,
    pub deadband_suppressed_points: u64,
    pub out_of_range_rejections: u64,
    pub rejections_by_target: BTreeMap<String, u64>,
    pub target_outputs: BTreeMap<String, f64>,
    pub snapshot_fingerprint: u64,
}

impl DiagnosticReport {
    pub fn render_zh_cn(&self) -> String {
        let mut lines = Vec::new();
        lines.push("宏参数自动化诊断报告".to_string());
        lines.push(format!("已处理帧数：{}", self.processed_frames));
        lines.push(format!(
            "压摆率限幅触发总次数：{}（上升限幅：{}，下降限幅：{}）",
            self.total_slew_triggers, self.slew_rise_triggers, self.slew_fall_triggers
        ));
        lines.push(format!(
            "死区与迟滞抑制点数：{}",
            self.deadband_suppressed_points
        ));
        lines.push(format!(
            "越界目标参数拒绝总次数：{}",
            self.out_of_range_rejections
        ));
        if self.rejections_by_target.is_empty() {
            lines.push("越界拒绝明细：无".to_string());
        } else {
            let mut details = Vec::new();
            for (target_id, count) in &self.rejections_by_target {
                details.push(format!("{}={}次", target_id, count));
            }
            lines.push(format!("越界拒绝明细：{}", details.join("，")));
        }
        for (target_id, value) in &self.target_outputs {
            lines.push(format!("目标参数 [{}] 当前输出：{:.6}", target_id, value));
        }
        lines.push(format!(
            "确定性快照指纹（FNV-1a 64 位）：0x{:016x}",
            self.snapshot_fingerprint
        ));
        lines.join("\n")
    }
}

#[derive(Debug, Clone)]
struct TargetChannelState {
    binding: MacroTargetBinding,
    limiter: SlewRateLimiter,
}

#[derive(Debug, Clone)]
pub struct MacroAutomationEngine {
    filter: DeadbandHysteresisFilter,
    channels: BTreeMap<String, TargetChannelState>,
    processed_frames: u64,
    last_macro_input: f64,
    out_of_range_rejections: u64,
    rejections_by_target: BTreeMap<String, u64>,
}

impl MacroAutomationEngine {
    pub fn new(config: MacroAutomationConfig) -> Result<Self, MacroSpecError> {
        config.validate()?;
        let filter = DeadbandHysteresisFilter::new(config.deadband)?;
        let mut channels = BTreeMap::new();
        for binding in config.targets {
            let slew_cfg = match binding.slew_override {
                Some(cfg) => cfg,
                None => config.default_slew,
            };
            let initial = binding.resolved_initial_value();
            let limiter = SlewRateLimiter::with_initial_value(slew_cfg, config.timing, initial)?;
            channels.insert(
                binding.target_id.clone(),
                TargetChannelState { binding, limiter },
            );
        }
        Ok(Self {
            filter,
            channels,
            processed_frames: 0,
            last_macro_input: 0.0,
            out_of_range_rejections: 0,
            rejections_by_target: BTreeMap::new(),
        })
    }

    pub fn process_frame(&mut self, macro_input: f64) -> Result<MacroFrameOutput, MacroSpecError> {
        validate_normalized_input(macro_input)?;
        let filter_res = self.filter.process(macro_input)?;
        self.processed_frames += 1;
        self.last_macro_input = canonicalize_zero(macro_input);

        let mut target_reports = BTreeMap::new();
        for (target_id, channel) in &mut self.channels {
            let mapped = channel.binding.map_normalized(filter_res.output)?;
            let is_within_bounds = match channel.binding.safe_bounds {
                Some(bounds) => bounds.contains(mapped),
                None => true,
            };
            if !is_within_bounds {
                self.out_of_range_rejections += 1;
                let entry = self
                    .rejections_by_target
                    .entry(target_id.clone())
                    .or_insert(0);
                *entry += 1;
                let held_output = match channel.limiter.current_value() {
                    Some(v) => v,
                    None => channel.binding.resolved_initial_value(),
                };
                target_reports.insert(
                    target_id.clone(),
                    TargetStepReport {
                        target_id: target_id.clone(),
                        mapped_value: mapped,
                        output_value: held_output,
                        slew_outcome: SlewLimitOutcome::PassedThrough,
                        rejected_out_of_range: true,
                    },
                );
            } else {
                let step_res = channel.limiter.step(mapped)?;
                target_reports.insert(
                    target_id.clone(),
                    TargetStepReport {
                        target_id: target_id.clone(),
                        mapped_value: mapped,
                        output_value: step_res.value,
                        slew_outcome: step_res.outcome,
                        rejected_out_of_range: false,
                    },
                );
            }
        }

        Ok(MacroFrameOutput {
            frame_index: self.processed_frames,
            raw_macro_input: self.last_macro_input,
            stabilized_macro_input: filter_res.output,
            deadband_suppressed: filter_res.suppressed,
            target_reports,
        })
    }

    pub fn process_sequence(
        &mut self,
        macro_inputs: &[f64],
    ) -> Result<Vec<MacroFrameOutput>, MacroSpecError> {
        let mut outputs = Vec::with_capacity(macro_inputs.len());
        for &input in macro_inputs {
            outputs.push(self.process_frame(input)?);
        }
        Ok(outputs)
    }

    pub fn target_output(&self, target_id: &str) -> Result<f64, MacroSpecError> {
        let Some(channel) = self.channels.get(target_id) else {
            return Err(MacroSpecError::TargetNotFound(target_id.to_string()));
        };
        let value = match channel.limiter.current_value() {
            Some(v) => v,
            None => channel.binding.resolved_initial_value(),
        };
        Ok(value)
    }

    pub fn snapshot(&self) -> DeterministicSnapshot {
        let mut target_outputs = BTreeMap::new();
        let mut slew_rise_triggers = 0_u64;
        let mut slew_fall_triggers = 0_u64;
        for (target_id, channel) in &self.channels {
            let value = match channel.limiter.current_value() {
                Some(v) => v,
                None => channel.binding.resolved_initial_value(),
            };
            target_outputs.insert(target_id.clone(), value);
            slew_rise_triggers += channel.limiter.rise_limit_triggers();
            slew_fall_triggers += channel.limiter.fall_limit_triggers();
        }
        let stabilized_macro_input = match self.filter.stable_value() {
            Some(v) => v,
            None => 0.0,
        };
        let mut snapshot = DeterministicSnapshot {
            processed_frames: self.processed_frames,
            last_macro_input: self.last_macro_input,
            stabilized_macro_input,
            target_outputs,
            slew_rise_triggers,
            slew_fall_triggers,
            deadband_suppressed_points: self.filter.suppressed_points(),
            out_of_range_rejections: self.out_of_range_rejections,
            fnv1a_64: 0,
        };
        snapshot.fnv1a_64 = snapshot.compute_fingerprint();
        snapshot
    }

    pub fn diagnostic_report(&self) -> DiagnosticReport {
        let snap = self.snapshot();
        DiagnosticReport {
            processed_frames: snap.processed_frames,
            slew_rise_triggers: snap.slew_rise_triggers,
            slew_fall_triggers: snap.slew_fall_triggers,
            total_slew_triggers: snap.slew_rise_triggers + snap.slew_fall_triggers,
            deadband_suppressed_points: snap.deadband_suppressed_points,
            out_of_range_rejections: snap.out_of_range_rejections,
            rejections_by_target: self.rejections_by_target.clone(),
            target_outputs: snap.target_outputs,
            snapshot_fingerprint: snap.fnv1a_64,
        }
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_f64(&mut self, value: f64) {
        let canonical = canonicalize_zero(value);
        self.write_u64(canonical.to_bits());
    }

    fn write_str(&mut self, text: &str) {
        self.write_u64(text.len() as u64);
        self.write_bytes(text.as_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

fn validate_normalized_input(value: f64) -> Result<(), MacroSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MacroSpecError::InvalidMacroInput(value));
    }
    Ok(())
}

fn canonicalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn apply_edge_snap(value: f64, epsilon: f64) -> f64 {
    if value <= epsilon {
        0.0
    } else if value >= 1.0 - epsilon {
        1.0
    } else {
        value
    }
}

fn interpolate_lut(points: &[LutPoint], x: f64) -> f64 {
    if x <= points[0].input {
        return points[0].output;
    }
    let last_idx = points.len() - 1;
    if x >= points[last_idx].input {
        return points[last_idx].output;
    }
    for idx in 1..points.len() {
        let left = points[idx - 1];
        let right = points[idx];
        if x <= right.input {
            let span = right.input - left.input;
            let ratio = (x - left.input) / span;
            return left.output + (right.output - left.output) * ratio;
        }
    }
    points[last_idx].output
}

#[cfg(test)]
mod tests;
