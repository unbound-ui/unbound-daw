use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const LN_1000: f64 = 6.907_755_278_982_137;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_BLOCK_SIZE: u32 = 65_536;
const MAX_SMOOTHING_TIME_MS: f64 = 10_000.0;
const DEFAULT_SETTLING_TOLERANCE: f64 = 1.0e-6;
const DEFAULT_ZIPPER_THRESHOLD: f64 = 0.015;
const MIN_DECIBEL_FLOOR: f64 = -180.0;
const MAX_DECIBEL_CEILING: f64 = 48.0;

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationSpecError {
    InvalidParameterId(u32),
    InvalidRange(f64, f64, String),
    NonFiniteValue(&'static str),
    NormalizedOutOfBounds(f64),
    InvalidConfig(String),
    SampleOffsetOutOfRange(u32, u32),
    UnorderedTimestamp(u32, u32),
    BufferFull(usize),
    StaleVersionCommit(u64, u64),
    AudioReadInProgress,
    ParameterRegistryError(String),
    ChecksumMismatch(u64, u64),
}

impl fmt::Display for AutomationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameterId(id) => write!(f, "无效的插件参数标识：{id}（必须大于 0）"),
            Self::InvalidRange(min, max, r) => write!(f, "无效的参数值域 [{min}, {max}]：{r}"),
            Self::NonFiniteValue(k) => write!(f, "字段“{k}”包含非有限浮点数"),
            Self::NormalizedOutOfBounds(v) => write!(f, "归一化参数值 {v} 超出 [0.0, 1.0]"),
            Self::InvalidConfig(m) => write!(f, "参数自动化配置无效：{m}"),
            Self::SampleOffsetOutOfRange(o, b) => write!(f, "采样偏移 {o} 超出块长度 {b}"),
            Self::UnorderedTimestamp(p, c) => write!(f, "时间戳逆序：前序 {p} 大于当前 {c}"),
            Self::BufferFull(c) => write!(f, "无锁快照队列已满（容量 {c}）"),
            Self::StaleVersionCommit(cur, att) => write!(f, "过期版本提交：当前 {cur}，尝试 {att}"),
            Self::AudioReadInProgress => write!(f, "音频线程读取中，禁止并发覆写同一槽位"),
            Self::ParameterRegistryError(m) => write!(f, "参数注册表错误：{m}"),
            Self::ChecksumMismatch(e, a) => {
                write!(f, "快照校验和不匹配：预期 0x{e:016x}，实际 0x{a:016x}")
            }
        }
    }
}

impl std::error::Error for AutomationSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u32);

impl ParameterId {
    pub fn new(raw: u32) -> Result<Self, AutomationSpecError> {
        if raw == 0 {
            return Err(AutomationSpecError::InvalidParameterId(0));
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecibelMappingConfig {
    pub floor_db: f64,
    pub ceiling_db: f64,
    pub unity_norm: f64,
    pub mute_at_zero: bool,
}

impl DecibelMappingConfig {
    pub fn new(
        floor_db: f64,
        ceiling_db: f64,
        unity_norm: f64,
        mute_at_zero: bool,
    ) -> Result<Self, AutomationSpecError> {
        let cfg = Self {
            floor_db,
            ceiling_db,
            unity_norm,
            mute_at_zero,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        ensure_finite(self.floor_db, "floor_db")?;
        ensure_finite(self.ceiling_db, "ceiling_db")?;
        ensure_finite(self.unity_norm, "unity_norm")?;
        let split = self.floor_db < 0.0 && self.ceiling_db > 0.0;
        let bad = self.floor_db < MIN_DECIBEL_FLOOR
            || self.ceiling_db > MAX_DECIBEL_CEILING
            || self.floor_db >= self.ceiling_db
            || if split {
                self.unity_norm <= 0.05 || self.unity_norm >= 0.95
            } else {
                !(0.0..=1.0).contains(&self.unity_norm)
            };
        if bad {
            return Err(AutomationSpecError::InvalidConfig(format!(
                "分贝配置无效：[{}, {}]",
                self.floor_db, self.ceiling_db
            )));
        }
        Ok(())
    }

    pub fn normalized_to_db(&self, norm: f64) -> Result<f64, AutomationSpecError> {
        ensure_normalized(norm)?;
        if self.floor_db < 0.0 && self.ceiling_db > 0.0 {
            if norm <= self.unity_norm {
                Ok(self.floor_db + (-self.floor_db) * (norm / self.unity_norm))
            } else {
                Ok(self.ceiling_db * ((norm - self.unity_norm) / (1.0 - self.unity_norm)))
            }
        } else {
            Ok(self.floor_db + (self.ceiling_db - self.floor_db) * norm)
        }
    }

    pub fn db_to_normalized(&self, db: f64) -> Result<f64, AutomationSpecError> {
        ensure_finite(db, "db")?;
        let c = db.clamp(self.floor_db, self.ceiling_db);
        let n = if self.floor_db < 0.0 && self.ceiling_db > 0.0 {
            if c <= 0.0 {
                (c - self.floor_db) / (-self.floor_db) * self.unity_norm
            } else {
                self.unity_norm + c / self.ceiling_db * (1.0 - self.unity_norm)
            }
        } else {
            (c - self.floor_db) / (self.ceiling_db - self.floor_db)
        };
        Ok(n.clamp(0.0, 1.0))
    }

    pub fn normalized_to_linear_gain(&self, norm: f64) -> Result<f64, AutomationSpecError> {
        ensure_normalized(norm)?;
        if self.mute_at_zero && norm <= 0.0 {
            return Ok(0.0);
        }
        Ok(db_to_linear_gain(self.normalized_to_db(norm)?))
    }

    pub fn linear_gain_to_normalized(&self, gain: f64) -> Result<f64, AutomationSpecError> {
        ensure_finite(gain, "gain")?;
        if gain <= 0.0 {
            return Ok(0.0);
        }
        self.db_to_normalized(linear_gain_to_db(gain, self.floor_db))
    }
}

pub fn db_to_linear_gain(db: f64) -> f64 {
    if db.is_finite() {
        10.0_f64.powf(db / 20.0)
    } else {
        0.0
    }
}

pub fn linear_gain_to_db(gain: f64, floor_db: f64) -> f64 {
    if !gain.is_finite() || gain <= 0.0 {
        floor_db
    } else {
        (20.0 * gain.log10()).max(floor_db)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteppedEnumConfig {
    pub labels: Vec<String>,
}

impl SteppedEnumConfig {
    pub fn new(labels: Vec<String>) -> Result<Self, AutomationSpecError> {
        let cfg = Self { labels };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        if self.labels.len() < 2 || self.labels.iter().any(|l| l.trim().is_empty()) {
            return Err(AutomationSpecError::InvalidConfig(format!(
                "步进枚举标签无效：{}",
                self.labels.len()
            )));
        }
        Ok(())
    }

    pub fn index_to_normalized(&self, index: usize) -> Result<f64, AutomationSpecError> {
        self.validate()?;
        let max_idx = self.labels.len() - 1;
        Ok(index.min(max_idx) as f64 / max_idx as f64)
    }

    pub fn normalized_to_index(&self, norm: f64) -> Result<usize, AutomationSpecError> {
        self.validate()?;
        ensure_normalized(norm)?;
        let max_idx = self.labels.len() - 1;
        Ok(((norm * max_idx as f64).round() as usize).min(max_idx))
    }

    pub fn label_for_normalized(&self, norm: f64) -> Result<&str, AutomationSpecError> {
        let idx = self.normalized_to_index(norm)?;
        self.labels
            .get(idx)
            .map(String::as_str)
            .ok_or_else(|| AutomationSpecError::InvalidConfig(String::from("步进索引越界")))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterCurve {
    Linear { min: f64, max: f64 },
    Logarithmic { min: f64, max: f64 },
    Decibel(DecibelMappingConfig),
    Stepped(SteppedEnumConfig),
}

impl ParameterCurve {
    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        match self {
            Self::Linear { min, max } => {
                ensure_finite(*min, "min")?;
                ensure_finite(*max, "max")?;
                if *min >= *max {
                    return Err(AutomationSpecError::InvalidRange(
                        *min,
                        *max,
                        String::from("线性下限须小于上限"),
                    ));
                }
                Ok(())
            }
            Self::Logarithmic { min, max } => {
                ensure_finite(*min, "min")?;
                ensure_finite(*max, "max")?;
                if *min <= 0.0 || *min >= *max {
                    return Err(AutomationSpecError::InvalidRange(
                        *min,
                        *max,
                        String::from("对数下限须大于 0 且小于上限"),
                    ));
                }
                Ok(())
            }
            Self::Decibel(c) => c.validate(),
            Self::Stepped(c) => c.validate(),
        }
    }

    pub fn normalized_to_plain(&self, norm: f64) -> Result<f64, AutomationSpecError> {
        self.validate()?;
        ensure_normalized(norm)?;
        match self {
            Self::Linear { min, max } => Ok(*min + (*max - *min) * norm),
            Self::Logarithmic { min, max } => Ok(*min * (*max / *min).powf(norm)),
            Self::Decibel(c) => c.normalized_to_db(norm),
            Self::Stepped(c) => Ok(c.normalized_to_index(norm)? as f64),
        }
    }

    pub fn plain_to_normalized(&self, plain: f64) -> Result<f64, AutomationSpecError> {
        self.validate()?;
        ensure_finite(plain, "plain")?;
        match self {
            Self::Linear { min, max } => {
                Ok(((plain.clamp(*min, *max) - *min) / (*max - *min)).clamp(0.0, 1.0))
            }
            Self::Logarithmic { min, max } => {
                Ok(((plain.clamp(*min, *max) / *min).ln() / (*max / *min).ln()).clamp(0.0, 1.0))
            }
            Self::Decibel(c) => c.db_to_normalized(plain),
            Self::Stepped(c) => {
                let max_idx = (c.labels.len() - 1) as f64;
                c.index_to_normalized(plain.round().clamp(0.0, max_idx) as usize)
            }
        }
    }

    pub fn quantize_normalized(&self, norm: f64) -> Result<f64, AutomationSpecError> {
        self.validate()?;
        ensure_normalized(norm)?;
        match self {
            Self::Stepped(c) => c.index_to_normalized(c.normalized_to_index(norm)?),
            _ => Ok(norm),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothingAlgorithm {
    Instant,
    LinearRamp,
    OnePoleExponential,
    CriticallyDampedSecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingPolicy {
    pub algorithm: SmoothingAlgorithm,
    pub time_ms: f64,
    pub settling_tolerance: f64,
    pub max_step_per_sample: Option<f64>,
}

impl SmoothingPolicy {
    pub fn instant() -> Self {
        Self {
            algorithm: SmoothingAlgorithm::Instant,
            time_ms: 0.0,
            settling_tolerance: DEFAULT_SETTLING_TOLERANCE,
            max_step_per_sample: None,
        }
    }

    pub fn new(
        algorithm: SmoothingAlgorithm,
        time_ms: f64,
        max_step_per_sample: Option<f64>,
    ) -> Result<Self, AutomationSpecError> {
        let p = Self {
            algorithm,
            time_ms,
            settling_tolerance: DEFAULT_SETTLING_TOLERANCE,
            max_step_per_sample,
        };
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        let bad_time =
            !self.time_ms.is_finite() || !(0.0..=MAX_SMOOTHING_TIME_MS).contains(&self.time_ms);
        let bad_tol = !self.settling_tolerance.is_finite()
            || self.settling_tolerance <= 0.0
            || self.settling_tolerance >= 0.1;
        let bad_slew = self
            .max_step_per_sample
            .is_some_and(|s| !s.is_finite() || s <= 0.0 || s > 1.0);
        if bad_time || bad_tol || bad_slew {
            return Err(AutomationSpecError::InvalidConfig(String::from(
                "平滑策略参数无效",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDescriptor {
    pub id: ParameterId,
    pub name: String,
    pub curve: ParameterCurve,
    pub default_normalized: f64,
    pub smoothing_policy: SmoothingPolicy,
    pub automatable: bool,
}

impl ParameterDescriptor {
    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        if self.id.raw() == 0 {
            return Err(AutomationSpecError::InvalidParameterId(0));
        }
        if self.name.trim().is_empty() {
            return Err(AutomationSpecError::InvalidConfig(format!(
                "参数 {} 名称为空",
                self.id.raw()
            )));
        }
        self.curve.validate()?;
        ensure_normalized(self.default_normalized)?;
        self.smoothing_policy.validate()
    }

    pub fn roundtrip_error(&self, norm: f64) -> Result<f64, AutomationSpecError> {
        let q = self.curve.quantize_normalized(norm)?;
        Ok((q - self
            .curve
            .plain_to_normalized(self.curve.normalized_to_plain(q)?)?)
        .abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingCoefficients {
    pub ramp_samples: u32,
    pub one_pole_alpha: f64,
}

pub fn compute_smoothing_coefficients(
    policy: &SmoothingPolicy,
    sample_rate_hz: f64,
) -> Result<SmoothingCoefficients, AutomationSpecError> {
    policy.validate()?;
    ensure_sample_rate(sample_rate_hz)?;
    if policy.algorithm == SmoothingAlgorithm::Instant || policy.time_ms <= 0.0 {
        return Ok(SmoothingCoefficients {
            ramp_samples: 0,
            one_pole_alpha: 1.0,
        });
    }
    let time_s = policy.time_ms / 1_000.0;
    let ramp_samples = (time_s * sample_rate_hz)
        .round()
        .clamp(1.0, u32::MAX as f64) as u32;
    let tau_seconds = match policy.algorithm {
        SmoothingAlgorithm::OnePoleExponential => time_s / LN_1000,
        SmoothingAlgorithm::CriticallyDampedSecondOrder => time_s / (LN_1000 * 1.45),
        SmoothingAlgorithm::LinearRamp => time_s,
        SmoothingAlgorithm::Instant => 0.0,
    };
    let one_pole_alpha = if tau_seconds <= 0.0 {
        1.0
    } else {
        (1.0 - (-1.0 / (tau_seconds * sample_rate_hz)).exp()).clamp(1.0e-9, 1.0)
    };
    Ok(SmoothingCoefficients {
        ramp_samples,
        one_pole_alpha,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSmootherState {
    pub current: f64,
    stage_one: f64,
    pub target: f64,
    ramp_start: f64,
    ramp_samples_total: u32,
    ramp_samples_elapsed: u32,
    pub active: bool,
}

impl ParameterSmootherState {
    pub fn new(initial: f64) -> Result<Self, AutomationSpecError> {
        ensure_normalized(initial)?;
        Ok(Self {
            current: initial,
            stage_one: initial,
            target: initial,
            ramp_start: initial,
            ramp_samples_total: 0,
            ramp_samples_elapsed: 0,
            active: false,
        })
    }

    pub fn reset_immediate(&mut self, value: f64) -> Result<(), AutomationSpecError> {
        *self = Self::new(value)?;
        Ok(())
    }

    pub fn set_target(
        &mut self,
        target: f64,
        coeffs: &SmoothingCoefficients,
        policy: &SmoothingPolicy,
    ) -> Result<(), AutomationSpecError> {
        ensure_normalized(target)?;
        self.target = target;
        if policy.algorithm == SmoothingAlgorithm::Instant
            || coeffs.ramp_samples == 0
            || ((self.current - target).abs() <= policy.settling_tolerance
                && (self.stage_one - target).abs() <= policy.settling_tolerance)
        {
            return self.reset_immediate(target);
        }
        self.ramp_start = self.current;
        self.ramp_samples_total = coeffs.ramp_samples;
        self.ramp_samples_elapsed = 0;
        self.active = true;
        Ok(())
    }

    pub fn advance_sample(
        &mut self,
        coeffs: &SmoothingCoefficients,
        policy: &SmoothingPolicy,
    ) -> f64 {
        if !self.active {
            return self.current;
        }
        let prev = self.current;
        let mut next = match policy.algorithm {
            SmoothingAlgorithm::Instant => {
                self.active = false;
                self.stage_one = self.target;
                self.target
            }
            SmoothingAlgorithm::LinearRamp => {
                self.ramp_samples_elapsed = self.ramp_samples_elapsed.saturating_add(1);
                if self.ramp_samples_total == 0
                    || self.ramp_samples_elapsed >= self.ramp_samples_total
                {
                    self.active = false;
                    self.target
                } else {
                    self.ramp_start
                        + (self.target - self.ramp_start)
                            * (self.ramp_samples_elapsed as f64 / self.ramp_samples_total as f64)
                }
            }
            SmoothingAlgorithm::OnePoleExponential => {
                let v = prev + coeffs.one_pole_alpha * (self.target - prev);
                self.stage_one = v;
                v
            }
            SmoothingAlgorithm::CriticallyDampedSecondOrder => {
                self.stage_one += coeffs.one_pole_alpha * (self.target - self.stage_one);
                prev + coeffs.one_pole_alpha * (self.stage_one - prev)
            }
        };
        if let Some(max_step) = policy.max_step_per_sample {
            let delta = next - prev;
            if delta.abs() > max_step {
                next = prev + delta.signum() * max_step;
                self.active = true;
            }
        }
        next = next.clamp(0.0, 1.0);
        let settled_stage = policy.algorithm != SmoothingAlgorithm::CriticallyDampedSecondOrder
            || (self.stage_one - self.target).abs() <= policy.settling_tolerance;
        if (next - self.target).abs() <= policy.settling_tolerance && settled_stage {
            self.current = self.target;
            self.stage_one = self.target;
            self.active = false;
        } else {
            self.current = next;
        }
        self.current
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipperNoiseAudit {
    pub max_sample_delta: f64,
    pub discontinuity_count: usize,
    pub passed: bool,
}

pub fn audit_zipper_noise(
    samples: &[f64],
    threshold: f64,
) -> Result<ZipperNoiseAudit, AutomationSpecError> {
    if !threshold.is_finite() || threshold <= 0.0 {
        return Err(AutomationSpecError::InvalidConfig(format!(
            "拉链噪声阈值 {threshold} 无效"
        )));
    }
    if samples.len() < 2 {
        return Ok(ZipperNoiseAudit {
            max_sample_delta: 0.0,
            discontinuity_count: 0,
            passed: true,
        });
    }
    let (mut max_delta, mut discontinuities) = (0.0_f64, 0usize);
    for pair in samples.windows(2) {
        let delta = (pair[1] - pair[0]).abs();
        max_delta = max_delta.max(delta);
        if delta > threshold {
            discontinuities += 1;
        }
    }
    Ok(ZipperNoiseAudit {
        max_sample_delta: max_delta,
        discontinuity_count: discontinuities,
        passed: discontinuities == 0,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutomationInterpolation {
    Step,
    Linear,
    Exponential { curvature: f64 },
}

impl AutomationInterpolation {
    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        if let Self::Exponential { curvature } = self {
            if !curvature.is_finite() || !(-10.0..=10.0).contains(curvature) {
                return Err(AutomationSpecError::InvalidConfig(format!(
                    "指数曲率 {curvature} 越界"
                )));
            }
        }
        Ok(())
    }

    pub fn interpolate(self, start: f64, end: f64, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Step => {
                if t >= 1.0 {
                    end
                } else {
                    start
                }
            }
            Self::Linear => start + (end - start) * t,
            Self::Exponential { curvature } => {
                if curvature.abs() < 1.0e-6 {
                    start + (end - start) * t
                } else {
                    let shaped =
                        (((curvature * t).exp() - 1.0) / (curvature.exp() - 1.0)).clamp(0.0, 1.0);
                    start + (end - start) * shaped
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEvent {
    pub parameter_id: ParameterId,
    pub sample_offset: u32,
    pub target_normalized: f64,
    pub ramp_duration_samples: u32,
    pub interpolation: AutomationInterpolation,
    pub sequence_id: u64,
}

impl AutomationEvent {
    pub fn validate(&self, block_size: u32) -> Result<(), AutomationSpecError> {
        if self.parameter_id.raw() == 0 {
            return Err(AutomationSpecError::InvalidParameterId(0));
        }
        if self.sample_offset >= block_size {
            return Err(AutomationSpecError::SampleOffsetOutOfRange(
                self.sample_offset,
                block_size,
            ));
        }
        ensure_normalized(self.target_normalized)?;
        self.interpolation.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockSlice {
    pub start_sample: u32,
    pub end_sample: u32,
    pub boundary_events: Vec<AutomationEvent>,
}

impl BlockSlice {
    pub fn sample_count(&self) -> u32 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossBlockRampState {
    pub parameter_id: ParameterId,
    pub start_value: f64,
    pub target_value: f64,
    pub total_samples: u32,
    pub elapsed_samples: u32,
    pub interpolation: AutomationInterpolation,
}

impl CrossBlockRampState {
    pub fn new(
        parameter_id: ParameterId,
        start_value: f64,
        target_value: f64,
        total_samples: u32,
        interpolation: AutomationInterpolation,
    ) -> Result<Self, AutomationSpecError> {
        ensure_normalized(start_value)?;
        ensure_normalized(target_value)?;
        interpolation.validate()?;
        Ok(Self {
            parameter_id,
            start_value,
            target_value,
            total_samples,
            elapsed_samples: 0,
            interpolation,
        })
    }

    pub fn is_complete(&self) -> bool {
        self.total_samples == 0 || self.elapsed_samples >= self.total_samples
    }

    pub fn advance_one_sample(&mut self) -> f64 {
        if self.total_samples == 0 {
            return self.target_value;
        }
        if self.elapsed_samples < self.total_samples {
            self.elapsed_samples += 1;
        }
        self.interpolation
            .interpolate(
                self.start_value,
                self.target_value,
                self.elapsed_samples as f64 / self.total_samples as f64,
            )
            .clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationBlockSlicer {
    pub min_slice_samples: u32,
    pub max_events_per_block: usize,
}

impl AutomationBlockSlicer {
    pub fn new(
        min_slice_samples: u32,
        max_events_per_block: usize,
    ) -> Result<Self, AutomationSpecError> {
        if min_slice_samples == 0 || min_slice_samples > MAX_BLOCK_SIZE || max_events_per_block == 0
        {
            return Err(AutomationSpecError::InvalidConfig(String::from(
                "切片最小长度或事件上限无效",
            )));
        }
        Ok(Self {
            min_slice_samples,
            max_events_per_block,
        })
    }

    pub fn slice_block(
        &self,
        block_size: u32,
        events: &[AutomationEvent],
    ) -> Result<Vec<BlockSlice>, AutomationSpecError> {
        ensure_block_size(block_size)?;
        if events.len() > self.max_events_per_block {
            return Err(AutomationSpecError::InvalidConfig(format!(
                "单块事件数 {} 超出上限 {}",
                events.len(),
                self.max_events_per_block
            )));
        }
        let mut prev_offset = 0u32;
        let mut has_prev = false;
        let mut grouped: BTreeMap<u32, BTreeMap<ParameterId, AutomationEvent>> = BTreeMap::new();
        for event in events {
            event.validate(block_size)?;
            if has_prev && event.sample_offset < prev_offset {
                return Err(AutomationSpecError::UnorderedTimestamp(
                    prev_offset,
                    event.sample_offset,
                ));
            }
            prev_offset = event.sample_offset;
            has_prev = true;
            let q = if self.min_slice_samples <= 1 {
                event.sample_offset
            } else {
                (event.sample_offset / self.min_slice_samples) * self.min_slice_samples
            };
            let bucket = grouped.entry(q).or_default();
            if bucket
                .get(&event.parameter_id)
                .is_none_or(|e| event.sequence_id >= e.sequence_id)
            {
                bucket.insert(event.parameter_id, event.clone());
            }
        }
        if grouped.is_empty() {
            return Ok(vec![BlockSlice {
                start_sample: 0,
                end_sample: block_size,
                boundary_events: Vec::new(),
            }]);
        }
        let mut boundaries: Vec<u32> = grouped.keys().copied().collect();
        if boundaries.first().copied() != Some(0) {
            boundaries.insert(0, 0);
        }
        let mut slices = Vec::with_capacity(boundaries.len());
        for idx in 0..boundaries.len() {
            let start = boundaries[idx];
            let end = boundaries.get(idx + 1).copied().unwrap_or(block_size);
            if start < end {
                let boundary_events = grouped
                    .remove(&start)
                    .map(|m| m.into_values().collect())
                    .unwrap_or_default();
                slices.push(BlockSlice {
                    start_sample: start,
                    end_sample: end,
                    boundary_events,
                });
            }
        }
        Ok(slices)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotVersion(pub u64);

impl SnapshotVersion {
    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitOrigin {
    UiGesture,
    AutomationLane,
    HostPresetLoad,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSnapshot {
    pub version: SnapshotVersion,
    pub origin: CommitOrigin,
    pub host_sample_time: u64,
    pub values: BTreeMap<ParameterId, f64>,
    pub changed_ids: BTreeSet<ParameterId>,
    pub checksum: u64,
}

impl ParameterSnapshot {
    pub fn build(
        version: SnapshotVersion,
        origin: CommitOrigin,
        host_sample_time: u64,
        values: BTreeMap<ParameterId, f64>,
        changed_ids: BTreeSet<ParameterId>,
    ) -> Result<Self, AutomationSpecError> {
        for v in values.values() {
            ensure_normalized(*v)?;
        }
        let checksum = compute_snapshot_checksum(version, host_sample_time, &values);
        Ok(Self {
            version,
            origin,
            host_sample_time,
            values,
            changed_ids,
            checksum,
        })
    }

    pub fn verify_checksum(&self) -> Result<(), AutomationSpecError> {
        let actual = compute_snapshot_checksum(self.version, self.host_sample_time, &self.values);
        if actual != self.checksum {
            return Err(AutomationSpecError::ChecksumMismatch(self.checksum, actual));
        }
        Ok(())
    }
}

pub fn compute_snapshot_checksum(
    version: SnapshotVersion,
    host_sample_time: u64,
    values: &BTreeMap<ParameterId, f64>,
) -> u64 {
    let mut hash = fnv_mix_u64(fnv_mix_u64(FNV_OFFSET_BASIS, version.0), host_sample_time);
    for (id, value) in values {
        hash = fnv_mix_u64(hash, id.raw() as u64);
        let canonical = if *value == 0.0 { 0.0_f64 } else { *value };
        hash = fnv_mix_u64(hash, canonical.to_bits());
    }
    hash
}

fn fnv_mix_u64(mut hash: u64, word: u64) -> u64 {
    for byte in word.to_le_bytes() {
        hash = (hash ^ byte as u64).wrapping_mul(FNV_PRIME);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferSlotState {
    WritableByUi,
    PublishedPendingAudio,
    ActiveInAudio,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DoubleBufferMetrics {
    pub total_ui_commits: u64,
    pub total_audio_acquires: u64,
    pub coalesced_ui_commits: u64,
    pub latest_committed_version: SnapshotVersion,
    pub latest_acquired_version: SnapshotVersion,
}

#[derive(Debug, Clone)]
pub struct DoubleBufferCommitContract {
    slots: [ParameterSnapshot; 2],
    pub slot_states: [BufferSlotState; 2],
    ui_write_index: usize,
    audio_read_index: usize,
    audio_reading: bool,
    pending_swap: bool,
    pending_changed_union: BTreeSet<ParameterId>,
    pub metrics: DoubleBufferMetrics,
}

impl DoubleBufferCommitContract {
    pub fn new(initial_values: BTreeMap<ParameterId, f64>) -> Result<Self, AutomationSpecError> {
        let changed: BTreeSet<ParameterId> = initial_values.keys().copied().collect();
        let snap = ParameterSnapshot::build(
            SnapshotVersion(0),
            CommitOrigin::HostPresetLoad,
            0,
            initial_values,
            changed,
        )?;
        Ok(Self {
            slots: [snap.clone(), snap],
            slot_states: [
                BufferSlotState::ActiveInAudio,
                BufferSlotState::WritableByUi,
            ],
            ui_write_index: 1,
            audio_read_index: 0,
            audio_reading: false,
            pending_swap: false,
            pending_changed_union: BTreeSet::new(),
            metrics: DoubleBufferMetrics::default(),
        })
    }

    pub fn ui_commit_delta(
        &mut self,
        origin: CommitOrigin,
        host_sample_time: u64,
        updates: &BTreeMap<ParameterId, f64>,
        explicit_version: Option<SnapshotVersion>,
    ) -> Result<SnapshotVersion, AutomationSpecError> {
        for v in updates.values() {
            ensure_normalized(*v)?;
        }
        let cur = self.metrics.latest_committed_version;
        let next_ver = match explicit_version {
            Some(v) if v <= cur => return Err(AutomationSpecError::StaleVersionCommit(cur.0, v.0)),
            Some(v) => v,
            None => cur.next(),
        };
        let mut merged = if self.pending_swap {
            self.slots[self.ui_write_index].values.clone()
        } else {
            self.slots[self.audio_read_index].values.clone()
        };
        for (id, value) in updates {
            merged.insert(*id, *value);
            self.pending_changed_union.insert(*id);
        }
        if self.pending_swap {
            self.metrics.coalesced_ui_commits = self.metrics.coalesced_ui_commits.saturating_add(1);
        }
        self.slots[self.ui_write_index] = ParameterSnapshot::build(
            next_ver,
            origin,
            host_sample_time,
            merged,
            self.pending_changed_union.clone(),
        )?;
        self.slot_states[self.ui_write_index] = BufferSlotState::PublishedPendingAudio;
        self.pending_swap = true;
        self.metrics.total_ui_commits = self.metrics.total_ui_commits.saturating_add(1);
        self.metrics.latest_committed_version = next_ver;
        Ok(next_ver)
    }

    pub fn audio_try_acquire_latest(
        &mut self,
    ) -> Result<Option<&ParameterSnapshot>, AutomationSpecError> {
        if self.audio_reading {
            return Err(AutomationSpecError::AudioReadInProgress);
        }
        self.audio_reading = true;
        if !self.pending_swap {
            return Ok(None);
        }
        core::mem::swap(&mut self.audio_read_index, &mut self.ui_write_index);
        self.slot_states[self.audio_read_index] = BufferSlotState::ActiveInAudio;
        self.slot_states[self.ui_write_index] = BufferSlotState::WritableByUi;
        self.pending_swap = false;
        self.pending_changed_union.clear();
        let snap = &self.slots[self.audio_read_index];
        snap.verify_checksum()?;
        self.metrics.total_audio_acquires = self.metrics.total_audio_acquires.saturating_add(1);
        self.metrics.latest_acquired_version = snap.version;
        Ok(Some(snap))
    }

    pub fn audio_release_read(&mut self) {
        self.audio_reading = false;
    }

    pub fn active_audio_snapshot(&self) -> &ParameterSnapshot {
        &self.slots[self.audio_read_index]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueOverflowPolicy {
    RejectNew,
    DropOldest,
    CoalesceLatest,
}

#[derive(Debug, Clone)]
pub struct LockFreeSnapshotQueue {
    pub capacity: usize,
    overflow_policy: QueueOverflowPolicy,
    slots: Vec<Option<ParameterSnapshot>>,
    head: usize,
    tail: usize,
    pub len: usize,
    last_enqueued_version: SnapshotVersion,
    pub enqueued_count: u64,
    pub dropped_count: u64,
    pub coalesced_count: u64,
}

impl LockFreeSnapshotQueue {
    pub fn new(
        capacity: usize,
        overflow_policy: QueueOverflowPolicy,
    ) -> Result<Self, AutomationSpecError> {
        if capacity == 0 || capacity > 4096 {
            return Err(AutomationSpecError::InvalidConfig(format!(
                "无锁快照队列容量 {capacity} 超出 [1, 4096]"
            )));
        }
        Ok(Self {
            capacity,
            overflow_policy,
            slots: vec![None; capacity],
            head: 0,
            tail: 0,
            len: 0,
            last_enqueued_version: SnapshotVersion(0),
            enqueued_count: 0,
            dropped_count: 0,
            coalesced_count: 0,
        })
    }

    pub fn push(&mut self, snapshot: ParameterSnapshot) -> Result<(), AutomationSpecError> {
        snapshot.verify_checksum()?;
        if snapshot.version <= self.last_enqueued_version && self.enqueued_count > 0 {
            return Err(AutomationSpecError::StaleVersionCommit(
                self.last_enqueued_version.0,
                snapshot.version.0,
            ));
        }
        if self.len == self.capacity {
            match self.overflow_policy {
                QueueOverflowPolicy::RejectNew => {
                    return Err(AutomationSpecError::BufferFull(self.capacity));
                }
                QueueOverflowPolicy::DropOldest => {
                    self.slots[self.head] = None;
                    self.head = (self.head + 1) % self.capacity;
                    self.len -= 1;
                    self.dropped_count = self.dropped_count.saturating_add(1);
                }
                QueueOverflowPolicy::CoalesceLatest => {
                    let idx = (self.tail + self.capacity - 1) % self.capacity;
                    let mut union = self.slots[idx]
                        .take()
                        .map(|p| p.changed_ids)
                        .unwrap_or_default();
                    union.extend(snapshot.changed_ids.iter().copied());
                    let ver = snapshot.version;
                    let merged = ParameterSnapshot::build(
                        ver,
                        snapshot.origin,
                        snapshot.host_sample_time,
                        snapshot.values,
                        union,
                    )?;
                    self.slots[idx] = Some(merged);
                    self.last_enqueued_version = ver;
                    self.coalesced_count += 1;
                    self.enqueued_count += 1;
                    return Ok(());
                }
            }
        }
        self.last_enqueued_version = snapshot.version;
        self.slots[self.tail] = Some(snapshot);
        self.tail = (self.tail + 1) % self.capacity;
        self.len += 1;
        self.enqueued_count = self.enqueued_count.saturating_add(1);
        Ok(())
    }

    pub fn pop(&mut self) -> Option<ParameterSnapshot> {
        if self.len == 0 {
            return None;
        }
        let item = self.slots[self.head].take();
        self.head = (self.head + 1) % self.capacity;
        self.len -= 1;
        item
    }

    pub fn drain_latest(&mut self) -> Option<ParameterSnapshot> {
        let mut latest = None;
        let mut merged = BTreeSet::new();
        while let Some(snap) = self.pop() {
            merged.extend(snap.changed_ids.iter().copied());
            latest = Some(snap);
        }
        latest.map(|mut last| {
            last.changed_ids = merged;
            last
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct ParameterAutomationRegistry {
    descriptors: BTreeMap<ParameterId, ParameterDescriptor>,
}

impl ParameterAutomationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, desc: ParameterDescriptor) -> Result<(), AutomationSpecError> {
        desc.validate()?;
        if self.descriptors.contains_key(&desc.id) {
            return Err(AutomationSpecError::ParameterRegistryError(format!(
                "参数 {} 重复注册",
                desc.id.raw()
            )));
        }
        self.descriptors.insert(desc.id, desc);
        Ok(())
    }

    pub fn get(&self, id: ParameterId) -> Result<&ParameterDescriptor, AutomationSpecError> {
        self.descriptors.get(&id).ok_or_else(|| {
            AutomationSpecError::ParameterRegistryError(format!("参数 {} 未注册", id.raw()))
        })
    }

    pub fn default_values(&self) -> BTreeMap<ParameterId, f64> {
        self.descriptors
            .iter()
            .map(|(id, d)| (*id, d.default_normalized))
            .collect()
    }

    pub fn parameter_ids(&self) -> Vec<ParameterId> {
        self.descriptors.keys().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.descriptors.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessingOutput {
    pub slices: Vec<BlockSlice>,
    pub applied_snapshot_version: Option<SnapshotVersion>,
    pub trajectories: BTreeMap<ParameterId, Vec<f64>>,
    pub active_cross_block_ramps: usize,
    pub zipper_audits: BTreeMap<ParameterId, ZipperNoiseAudit>,
}

#[derive(Debug, Clone)]
pub struct AutomationPipelineEngine {
    pub registry: ParameterAutomationRegistry,
    coefficients: BTreeMap<ParameterId, SmoothingCoefficients>,
    smoothers: BTreeMap<ParameterId, ParameterSmootherState>,
    active_ramps: BTreeMap<ParameterId, CrossBlockRampState>,
    slicer: AutomationBlockSlicer,
    pub double_buffer: DoubleBufferCommitContract,
    pub snapshot_queue: LockFreeSnapshotQueue,
    pub host_sample_clock: u64,
    pub zipper_threshold: f64,
}

impl AutomationPipelineEngine {
    pub fn new(
        sample_rate_hz: f64,
        registry: ParameterAutomationRegistry,
        slicer: AutomationBlockSlicer,
        queue_capacity: usize,
        overflow_policy: QueueOverflowPolicy,
    ) -> Result<Self, AutomationSpecError> {
        ensure_sample_rate(sample_rate_hz)?;
        let (mut coefficients, mut smoothers) = (BTreeMap::new(), BTreeMap::new());
        for id in registry.parameter_ids() {
            let desc = registry.get(id)?;
            coefficients.insert(
                id,
                compute_smoothing_coefficients(&desc.smoothing_policy, sample_rate_hz)?,
            );
            smoothers.insert(id, ParameterSmootherState::new(desc.default_normalized)?);
        }
        Ok(Self {
            double_buffer: DoubleBufferCommitContract::new(registry.default_values())?,
            snapshot_queue: LockFreeSnapshotQueue::new(queue_capacity, overflow_policy)?,
            registry,
            coefficients,
            smoothers,
            active_ramps: BTreeMap::new(),
            slicer,
            host_sample_clock: 0,
            zipper_threshold: DEFAULT_ZIPPER_THRESHOLD,
        })
    }

    pub fn ui_commit_parameters(
        &mut self,
        origin: CommitOrigin,
        updates: &BTreeMap<ParameterId, f64>,
    ) -> Result<SnapshotVersion, AutomationSpecError> {
        let mut quantized = BTreeMap::new();
        for (id, value) in updates {
            quantized.insert(
                *id,
                self.registry.get(*id)?.curve.quantize_normalized(*value)?,
            );
        }
        let version =
            self.double_buffer
                .ui_commit_delta(origin, self.host_sample_clock, &quantized, None)?;
        let mut full_values = self.double_buffer.active_audio_snapshot().values.clone();
        full_values.extend(quantized.iter().map(|(k, v)| (*k, *v)));
        let queued = ParameterSnapshot::build(
            version,
            origin,
            self.host_sample_clock,
            full_values,
            quantized.keys().copied().collect(),
        )?;
        self.snapshot_queue.push(queued)?;
        Ok(version)
    }

    pub fn process_audio_block(
        &mut self,
        block_size: u32,
        automation_events: &[AutomationEvent],
    ) -> Result<BlockProcessingOutput, AutomationSpecError> {
        ensure_block_size(block_size)?;
        for event in automation_events {
            let _ = self.registry.get(event.parameter_id)?;
        }
        let applied_snapshot_version = self.acquire_ui_snapshot()?;
        let slices = self.slicer.slice_block(block_size, automation_events)?;
        let param_ids = self.registry.parameter_ids();
        let mut trajectories: BTreeMap<ParameterId, Vec<f64>> = param_ids
            .iter()
            .map(|id| (*id, Vec::with_capacity(block_size as usize)))
            .collect();

        for slice in &slices {
            self.apply_slice_boundary_events(&slice.boundary_events)?;
            self.render_slice_samples(
                &param_ids,
                slice.sample_count() as usize,
                &mut trajectories,
            )?;
        }

        self.host_sample_clock = self.host_sample_clock.saturating_add(block_size as u64);
        let mut zipper_audits = BTreeMap::new();
        for (id, buf) in &trajectories {
            let instant =
                self.registry.get(*id)?.smoothing_policy.algorithm == SmoothingAlgorithm::Instant;
            let audit = if instant {
                ZipperNoiseAudit {
                    max_sample_delta: 0.0,
                    discontinuity_count: 0,
                    passed: true,
                }
            } else {
                audit_zipper_noise(buf, self.zipper_threshold)?
            };
            zipper_audits.insert(*id, audit);
        }
        Ok(BlockProcessingOutput {
            slices,
            applied_snapshot_version,
            trajectories,
            active_cross_block_ramps: self.active_ramps.len(),
            zipper_audits,
        })
    }

    fn acquire_ui_snapshot(&mut self) -> Result<Option<SnapshotVersion>, AutomationSpecError> {
        match self.double_buffer.audio_try_acquire_latest()? {
            Some(snap) => {
                let version = snap.version;
                let changed: Vec<(ParameterId, f64)> = snap
                    .changed_ids
                    .iter()
                    .filter_map(|id| snap.values.get(id).map(|v| (*id, *v)))
                    .collect();
                self.double_buffer.audio_release_read();
                for (id, value) in changed {
                    let desc = self.registry.get(id)?;
                    if let (Some(sm), Some(c)) =
                        (self.smoothers.get_mut(&id), self.coefficients.get(&id))
                    {
                        self.active_ramps.remove(&id);
                        sm.set_target(value, c, &desc.smoothing_policy)?;
                    }
                }
                Ok(Some(version))
            }
            None => {
                self.double_buffer.audio_release_read();
                Ok(None)
            }
        }
    }

    fn apply_slice_boundary_events(
        &mut self,
        events: &[AutomationEvent],
    ) -> Result<(), AutomationSpecError> {
        for event in events {
            let desc = self.registry.get(event.parameter_id)?;
            let target = desc.curve.quantize_normalized(event.target_normalized)?;
            if event.ramp_duration_samples > 0
                && desc.smoothing_policy.algorithm != SmoothingAlgorithm::Instant
            {
                let start = self
                    .smoothers
                    .get(&event.parameter_id)
                    .map(|s| s.current)
                    .unwrap_or(desc.default_normalized);
                let ramp = CrossBlockRampState::new(
                    event.parameter_id,
                    start,
                    target,
                    event.ramp_duration_samples,
                    event.interpolation,
                )?;
                self.active_ramps.insert(event.parameter_id, ramp);
            } else {
                self.active_ramps.remove(&event.parameter_id);
                if let (Some(sm), Some(c)) = (
                    self.smoothers.get_mut(&event.parameter_id),
                    self.coefficients.get(&event.parameter_id),
                ) {
                    sm.set_target(target, c, &desc.smoothing_policy)?;
                }
            }
        }
        Ok(())
    }

    fn render_slice_samples(
        &mut self,
        param_ids: &[ParameterId],
        count: usize,
        trajectories: &mut BTreeMap<ParameterId, Vec<f64>>,
    ) -> Result<(), AutomationSpecError> {
        for id in param_ids {
            let desc = self.registry.get(*id)?;
            let (Some(coeffs), Some(smoother), Some(buf)) = (
                self.coefficients.get(id),
                self.smoothers.get_mut(id),
                trajectories.get_mut(id),
            ) else {
                continue;
            };
            for _ in 0..count {
                let mut done = false;
                let val = if let Some(ramp) = self.active_ramps.get_mut(id) {
                    let target = ramp.advance_one_sample();
                    done = ramp.is_complete();
                    smoother.set_target(target, coeffs, &desc.smoothing_policy)?;
                    smoother.advance_sample(coeffs, &desc.smoothing_policy)
                } else {
                    smoother.advance_sample(coeffs, &desc.smoothing_policy)
                };
                if done {
                    self.active_ramps.remove(id);
                }
                buf.push(val);
            }
        }
        Ok(())
    }
}

fn ensure_finite(v: f64, field: &'static str) -> Result<(), AutomationSpecError> {
    v.is_finite()
        .then_some(())
        .ok_or(AutomationSpecError::NonFiniteValue(field))
}

fn ensure_normalized(v: f64) -> Result<(), AutomationSpecError> {
    ensure_finite(v, "normalized")?;
    (0.0..=1.0)
        .contains(&v)
        .then_some(())
        .ok_or(AutomationSpecError::NormalizedOutOfBounds(v))
}

fn ensure_sample_rate(sr: f64) -> Result<(), AutomationSpecError> {
    (sr.is_finite() && (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr))
        .then_some(())
        .ok_or_else(|| AutomationSpecError::InvalidConfig(format!("采样率 {sr} Hz 无效")))
}

fn ensure_block_size(bs: u32) -> Result<(), AutomationSpecError> {
    (bs > 0 && bs <= MAX_BLOCK_SIZE)
        .then_some(())
        .ok_or_else(|| AutomationSpecError::InvalidConfig(format!("块长度 {bs} 无效")))
}

#[cfg(test)]
mod tests;
