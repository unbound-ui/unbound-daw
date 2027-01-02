use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmoothingMode {
    PerSample,
    PerBlock,
    InstantBypass,
}

impl SmoothingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PerSample => "逐采样平滑",
            Self::PerBlock => "逐块等效平滑",
            Self::InstantBypass => "瞬时直通",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SmoothingSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    InvalidSampleRate {
        value: f64,
        min_hz: f64,
        max_hz: f64,
    },
    InvalidBlockSize {
        value: usize,
        min_size: usize,
        max_size: usize,
    },
    InvalidTauMs {
        value: f64,
        min_ms: f64,
        max_ms: f64,
    },
    InvalidCoefficient {
        value: f64,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    InvalidParameterRange {
        min_value: f64,
        max_value: f64,
    },
    ValueOutOfRange {
        field: &'static str,
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    EmptyParameterId,
    DuplicateParameterId {
        parameter_id: String,
    },
    ParameterNotFound {
        parameter_id: String,
    },
    RegistryCapacityExceeded {
        max_count: usize,
    },
    InvalidSettleLimit {
        requested: usize,
        max_blocks: usize,
    },
    PolicyInvalid {
        reason: &'static str,
    },
    ConvergenceFailed {
        parameter_id: String,
        final_error: f64,
        threshold: f64,
    },
    CoefficientConsistencyExceeded {
        diff: f64,
        tolerance: f64,
    },
}

impl fmt::Display for SmoothingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 必须为有限浮点数")
            }
            Self::InvalidSampleRate {
                value,
                min_hz,
                max_hz,
            } => {
                write!(f, "采样率 {value} Hz 超出有效范围 [{min_hz}, {max_hz}]")
            }
            Self::InvalidBlockSize {
                value,
                min_size,
                max_size,
            } => {
                write!(
                    f,
                    "块大小 {value} 采样点超出有效范围 [{min_size}, {max_size}]"
                )
            }
            Self::InvalidTauMs {
                value,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "平滑时间常数 {value} ms 超出有效范围 [{min_ms}, {max_ms}]"
                )
            }
            Self::InvalidCoefficient { value } => {
                write!(f, "平滑极点系数 {value} 非法，必须位于 [0.0, 1.0)")
            }
            Self::InvalidTolerance { field, value } => {
                write!(f, "容差参数 {field}={value} 非法，必须大于 0 且小于 1")
            }
            Self::InvalidParameterRange {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "参数区间 [{min_value}, {max_value}] 无效，下界必须小于上界"
                )
            }
            Self::ValueOutOfRange {
                field,
                value,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "字段 {field}={value} 超出参数范围 [{min_value}, {max_value}]"
                )
            }
            Self::EmptyParameterId => write!(f, "参数标识不能为空或仅含空白字符"),
            Self::DuplicateParameterId { parameter_id } => {
                write!(f, "参数标识 {parameter_id} 已存在，禁止重复注册")
            }
            Self::ParameterNotFound { parameter_id } => {
                write!(f, "未找到参数标识 {parameter_id} 对应的平滑规范")
            }
            Self::RegistryCapacityExceeded { max_count } => {
                write!(f, "平滑参数注册表已达到上限 {max_count}")
            }
            Self::InvalidSettleLimit {
                requested,
                max_blocks,
            } => {
                write!(
                    f,
                    "请求的收敛模拟块数 {requested} 非法，必须在 [1, {max_blocks}] 内"
                )
            }
            Self::PolicyInvalid { reason } => {
                write!(f, "平滑策略配置无效：{reason}")
            }
            Self::ConvergenceFailed {
                parameter_id,
                final_error,
                threshold,
            } => {
                write!(
                    f,
                    "参数 {parameter_id} 未能在限额内收敛：末态误差 {final_error} 超过阈值 {threshold}"
                )
            }
            Self::CoefficientConsistencyExceeded { diff, tolerance } => {
                write!(f, "逐块与逐采样幂次系数偏差 {diff} 超过容差 {tolerance}")
            }
        }
    }
}

impl Error for SmoothingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingPolicy {
    pub min_sample_rate_hz: f64,
    pub max_sample_rate_hz: f64,
    pub min_block_size: usize,
    pub max_block_size: usize,
    pub min_tau_ms: f64,
    pub max_tau_ms: f64,
    pub default_relative_tolerance: f64,
    pub default_abs_tolerance: f64,
    pub max_tracked_parameters: usize,
    pub max_settle_blocks: usize,
}

impl Default for SmoothingPolicy {
    fn default() -> Self {
        Self {
            min_sample_rate_hz: 8_000.0,
            max_sample_rate_hz: 384_000.0,
            min_block_size: 1,
            max_block_size: 8_192,
            min_tau_ms: 0.0,
            max_tau_ms: 10_000.0,
            default_relative_tolerance: 0.001,
            default_abs_tolerance: 1e-6,
            max_tracked_parameters: 512,
            max_settle_blocks: 200_000,
        }
    }
}

impl SmoothingPolicy {
    pub fn validate(&self) -> Result<(), SmoothingSpecError> {
        ensure_finite(self.min_sample_rate_hz, "min_sample_rate_hz")?;
        ensure_finite(self.max_sample_rate_hz, "max_sample_rate_hz")?;
        ensure_finite(self.min_tau_ms, "min_tau_ms")?;
        ensure_finite(self.max_tau_ms, "max_tau_ms")?;
        ensure_finite(
            self.default_relative_tolerance,
            "default_relative_tolerance",
        )?;
        ensure_finite(self.default_abs_tolerance, "default_abs_tolerance")?;
        if self.min_sample_rate_hz <= 0.0 || self.min_sample_rate_hz >= self.max_sample_rate_hz {
            return Err(SmoothingSpecError::PolicyInvalid {
                reason: "采样率范围上下界不合法",
            });
        }
        if self.min_block_size == 0 || self.min_block_size > self.max_block_size {
            return Err(SmoothingSpecError::PolicyInvalid {
                reason: "块大小范围上下界不合法",
            });
        }
        if self.min_tau_ms < 0.0 || self.min_tau_ms >= self.max_tau_ms {
            return Err(SmoothingSpecError::PolicyInvalid {
                reason: "时间常数范围上下界不合法",
            });
        }
        if self.default_relative_tolerance <= 0.0 || self.default_relative_tolerance >= 1.0 {
            return Err(SmoothingSpecError::InvalidTolerance {
                field: "default_relative_tolerance",
                value: self.default_relative_tolerance,
            });
        }
        if self.default_abs_tolerance <= 0.0 || self.default_abs_tolerance >= 1.0 {
            return Err(SmoothingSpecError::InvalidTolerance {
                field: "default_abs_tolerance",
                value: self.default_abs_tolerance,
            });
        }
        if self.max_tracked_parameters == 0 || self.max_settle_blocks == 0 {
            return Err(SmoothingSpecError::PolicyInvalid {
                reason: "容量与收敛模拟块数上限必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterRange {
    pub min_value: f64,
    pub max_value: f64,
}

impl ParameterRange {
    pub fn new(min_value: f64, max_value: f64) -> Result<Self, SmoothingSpecError> {
        ensure_finite(min_value, "min_value")?;
        ensure_finite(max_value, "max_value")?;
        if min_value >= max_value {
            return Err(SmoothingSpecError::InvalidParameterRange {
                min_value,
                max_value,
            });
        }
        Ok(Self {
            min_value,
            max_value,
        })
    }

    pub fn validate_value(
        &self,
        value: f64,
        field: &'static str,
    ) -> Result<(), SmoothingSpecError> {
        ensure_finite(value, field)?;
        if value < self.min_value || value > self.max_value {
            return Err(SmoothingSpecError::ValueOutOfRange {
                field,
                value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSmoothingSpec {
    pub parameter_id: String,
    pub tau_ms: f64,
    pub mode: SmoothingMode,
    pub range: ParameterRange,
    pub relative_tolerance: f64,
    pub abs_tolerance: f64,
}

impl ParameterSmoothingSpec {
    pub fn validate(&self, policy: &SmoothingPolicy) -> Result<(), SmoothingSpecError> {
        policy.validate()?;
        if self.parameter_id.trim().is_empty() {
            return Err(SmoothingSpecError::EmptyParameterId);
        }
        validate_tau_ms(self.tau_ms, policy)?;
        ParameterRange::new(self.range.min_value, self.range.max_value)?;
        ensure_finite(self.relative_tolerance, "relative_tolerance")?;
        ensure_finite(self.abs_tolerance, "abs_tolerance")?;
        if self.relative_tolerance <= 0.0 || self.relative_tolerance >= 1.0 {
            return Err(SmoothingSpecError::InvalidTolerance {
                field: "relative_tolerance",
                value: self.relative_tolerance,
            });
        }
        if self.abs_tolerance <= 0.0 || self.abs_tolerance >= 1.0 {
            return Err(SmoothingSpecError::InvalidTolerance {
                field: "abs_tolerance",
                value: self.abs_tolerance,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingCoefficients {
    pub sample_rate_hz: f64,
    pub block_size: usize,
    pub tau_ms: f64,
    pub mode: SmoothingMode,
    pub pole_per_sample: f64,
    pub feed_per_sample: f64,
    pub pole_per_block: f64,
    pub feed_per_block: f64,
    pub time_constant_samples: f64,
    pub time_constant_blocks: f64,
    pub cutoff_hz_approx: f64,
    pub settle_95_samples: usize,
    pub settle_99_samples: usize,
    pub settle_999_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepSample {
    pub block_index: usize,
    pub value: f64,
    pub remaining_error: f64,
    pub relative_error: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConvergenceReport {
    pub parameter_id: String,
    pub initial_value: f64,
    pub target_value: f64,
    pub final_value: f64,
    pub final_abs_error: f64,
    pub final_rel_error: f64,
    pub effective_threshold: f64,
    pub converged: bool,
    pub settle_block_index: Option<usize>,
    pub expected_settle_blocks_upper: usize,
    pub monotonic: bool,
    pub trajectory_samples: Vec<StepSample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchConvergenceSummary {
    pub total_count: usize,
    pub converged_count: usize,
    pub failed_ids: BTreeSet<String>,
    pub reports: BTreeMap<String, ConvergenceReport>,
    pub max_final_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmoothingSpecRegistry {
    policy: SmoothingPolicy,
    specs: BTreeMap<String, ParameterSmoothingSpec>,
    mode_groups: BTreeMap<String, BTreeSet<String>>,
}

impl SmoothingSpecRegistry {
    pub fn new(policy: SmoothingPolicy) -> Result<Self, SmoothingSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            specs: BTreeMap::new(),
            mode_groups: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &SmoothingPolicy {
        &self.policy
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn register(&mut self, spec: ParameterSmoothingSpec) -> Result<(), SmoothingSpecError> {
        spec.validate(&self.policy)?;
        if self.specs.contains_key(&spec.parameter_id) {
            return Err(SmoothingSpecError::DuplicateParameterId {
                parameter_id: spec.parameter_id,
            });
        }
        if self.specs.len() >= self.policy.max_tracked_parameters {
            return Err(SmoothingSpecError::RegistryCapacityExceeded {
                max_count: self.policy.max_tracked_parameters,
            });
        }
        let group_key = spec.mode.label_zh().to_string();
        self.mode_groups
            .entry(group_key)
            .or_default()
            .insert(spec.parameter_id.clone());
        self.specs.insert(spec.parameter_id.clone(), spec);
        Ok(())
    }

    pub fn remove(
        &mut self,
        parameter_id: &str,
    ) -> Result<ParameterSmoothingSpec, SmoothingSpecError> {
        let Some(removed) = self.specs.remove(parameter_id) else {
            return Err(SmoothingSpecError::ParameterNotFound {
                parameter_id: parameter_id.to_string(),
            });
        };
        let group_key = removed.mode.label_zh();
        if let Some(group) = self.mode_groups.get_mut(group_key) {
            group.remove(parameter_id);
            if group.is_empty() {
                self.mode_groups.remove(group_key);
            }
        }
        Ok(removed)
    }

    pub fn get(&self, parameter_id: &str) -> Option<&ParameterSmoothingSpec> {
        self.specs.get(parameter_id)
    }

    pub fn mode_groups(&self) -> &BTreeMap<String, BTreeSet<String>> {
        &self.mode_groups
    }

    pub fn compute_all(
        &self,
        sample_rate_hz: f64,
        block_size: usize,
    ) -> Result<BTreeMap<String, SmoothingCoefficients>, SmoothingSpecError> {
        validate_stream_params(sample_rate_hz, block_size, &self.policy)?;
        let mut results = BTreeMap::new();
        for (id, spec) in &self.specs {
            let coeffs = compute_coefficients(
                sample_rate_hz,
                block_size,
                spec.tau_ms,
                spec.mode,
                &self.policy,
            )?;
            results.insert(id.clone(), coeffs);
        }
        Ok(results)
    }

    pub fn audit_batch_convergence(
        &self,
        sample_rate_hz: f64,
        block_size: usize,
        transitions: &BTreeMap<String, (f64, f64)>,
        max_blocks: usize,
    ) -> Result<BatchConvergenceSummary, SmoothingSpecError> {
        validate_stream_params(sample_rate_hz, block_size, &self.policy)?;
        if max_blocks == 0 || max_blocks > self.policy.max_settle_blocks {
            return Err(SmoothingSpecError::InvalidSettleLimit {
                requested: max_blocks,
                max_blocks: self.policy.max_settle_blocks,
            });
        }
        let mut reports = BTreeMap::new();
        let mut failed_ids = BTreeSet::new();
        let mut converged_count = 0usize;
        let mut max_final_error = 0.0f64;
        for (parameter_id, &(initial_value, target_value)) in transitions {
            let Some(spec) = self.specs.get(parameter_id) else {
                return Err(SmoothingSpecError::ParameterNotFound {
                    parameter_id: parameter_id.clone(),
                });
            };
            let report = simulate_step_convergence(
                spec,
                sample_rate_hz,
                block_size,
                initial_value,
                target_value,
                max_blocks,
                &self.policy,
            )?;
            if report.converged {
                converged_count += 1;
            } else {
                failed_ids.insert(parameter_id.clone());
            }
            if report.final_abs_error > max_final_error {
                max_final_error = report.final_abs_error;
            }
            reports.insert(parameter_id.clone(), report);
        }
        Ok(BatchConvergenceSummary {
            total_count: reports.len(),
            converged_count,
            failed_ids,
            reports,
            max_final_error,
        })
    }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), SmoothingSpecError> {
    if !value.is_finite() {
        return Err(SmoothingSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn validate_tau_ms(tau_ms: f64, policy: &SmoothingPolicy) -> Result<(), SmoothingSpecError> {
    ensure_finite(tau_ms, "tau_ms")?;
    if tau_ms < policy.min_tau_ms || tau_ms > policy.max_tau_ms {
        return Err(SmoothingSpecError::InvalidTauMs {
            value: tau_ms,
            min_ms: policy.min_tau_ms,
            max_ms: policy.max_tau_ms,
        });
    }
    Ok(())
}

pub fn validate_stream_params(
    sample_rate_hz: f64,
    block_size: usize,
    policy: &SmoothingPolicy,
) -> Result<(), SmoothingSpecError> {
    policy.validate()?;
    ensure_finite(sample_rate_hz, "sample_rate_hz")?;
    if sample_rate_hz < policy.min_sample_rate_hz || sample_rate_hz > policy.max_sample_rate_hz {
        return Err(SmoothingSpecError::InvalidSampleRate {
            value: sample_rate_hz,
            min_hz: policy.min_sample_rate_hz,
            max_hz: policy.max_sample_rate_hz,
        });
    }
    if block_size < policy.min_block_size || block_size > policy.max_block_size {
        return Err(SmoothingSpecError::InvalidBlockSize {
            value: block_size,
            min_size: policy.min_block_size,
            max_size: policy.max_block_size,
        });
    }
    Ok(())
}

pub fn compute_coefficients(
    sample_rate_hz: f64,
    block_size: usize,
    tau_ms: f64,
    mode: SmoothingMode,
    policy: &SmoothingPolicy,
) -> Result<SmoothingCoefficients, SmoothingSpecError> {
    validate_stream_params(sample_rate_hz, block_size, policy)?;
    validate_tau_ms(tau_ms, policy)?;
    if mode == SmoothingMode::InstantBypass || tau_ms == 0.0 {
        return Ok(SmoothingCoefficients {
            sample_rate_hz,
            block_size,
            tau_ms: 0.0,
            mode: if mode == SmoothingMode::InstantBypass {
                SmoothingMode::InstantBypass
            } else {
                mode
            },
            pole_per_sample: 0.0,
            feed_per_sample: 1.0,
            pole_per_block: 0.0,
            feed_per_block: 1.0,
            time_constant_samples: 0.0,
            time_constant_blocks: 0.0,
            cutoff_hz_approx: sample_rate_hz * 0.5,
            settle_95_samples: 1,
            settle_99_samples: 1,
            settle_999_samples: 1,
        });
    }
    let tau_s = tau_ms * 0.001;
    let time_constant_samples = tau_s * sample_rate_hz;
    let time_constant_blocks = time_constant_samples / block_size as f64;
    let pole_per_sample = (-1.0 / time_constant_samples).exp();
    let feed_per_sample = 1.0 - pole_per_sample;
    let pole_per_block = (-(block_size as f64) / time_constant_samples).exp();
    let feed_per_block = 1.0 - pole_per_block;
    let cutoff_hz_approx = 1.0 / (2.0 * PI * tau_s);
    let settle_95_samples = (time_constant_samples * 2.995_732_273_553_991).ceil() as usize;
    let settle_99_samples = (time_constant_samples * 4.605_170_185_988_092).ceil() as usize;
    let settle_999_samples = (time_constant_samples * 6.907_755_278_982_137).ceil() as usize;
    Ok(SmoothingCoefficients {
        sample_rate_hz,
        block_size,
        tau_ms,
        mode,
        pole_per_sample,
        feed_per_sample,
        pole_per_block,
        feed_per_block,
        time_constant_samples,
        time_constant_blocks,
        cutoff_hz_approx,
        settle_95_samples: settle_95_samples.max(1),
        settle_99_samples: settle_99_samples.max(1),
        settle_999_samples: settle_999_samples.max(1),
    })
}

pub fn pole_to_tau_ms(
    pole: f64,
    sample_rate_hz: f64,
    block_size: usize,
    mode: SmoothingMode,
) -> Result<f64, SmoothingSpecError> {
    ensure_finite(pole, "pole")?;
    ensure_finite(sample_rate_hz, "sample_rate_hz")?;
    if sample_rate_hz <= 0.0 {
        return Err(SmoothingSpecError::InvalidSampleRate {
            value: sample_rate_hz,
            min_hz: 1.0,
            max_hz: 384_000.0,
        });
    }
    if block_size == 0 {
        return Err(SmoothingSpecError::InvalidBlockSize {
            value: block_size,
            min_size: 1,
            max_size: 8_192,
        });
    }
    if !(0.0..1.0).contains(&pole) {
        return Err(SmoothingSpecError::InvalidCoefficient { value: pole });
    }
    if mode == SmoothingMode::InstantBypass || pole == 0.0 {
        return Ok(0.0);
    }
    let step_samples = match mode {
        SmoothingMode::PerSample => 1.0,
        SmoothingMode::PerBlock => block_size as f64,
        SmoothingMode::InstantBypass => 0.0,
    };
    let tau_s = -step_samples / (sample_rate_hz * pole.ln());
    Ok(tau_s * 1_000.0)
}

pub fn block_coeff_from_sample_coeff(
    sample_pole: f64,
    block_size: usize,
) -> Result<f64, SmoothingSpecError> {
    ensure_finite(sample_pole, "sample_pole")?;
    if !(0.0..1.0).contains(&sample_pole) {
        return Err(SmoothingSpecError::InvalidCoefficient { value: sample_pole });
    }
    if block_size == 0 {
        return Err(SmoothingSpecError::InvalidBlockSize {
            value: block_size,
            min_size: 1,
            max_size: 8_192,
        });
    }
    Ok(sample_pole.powf(block_size as f64))
}

pub fn verify_coefficient_consistency(
    sample_rate_hz: f64,
    block_size: usize,
    tau_ms: f64,
    policy: &SmoothingPolicy,
    abs_tolerance: f64,
) -> Result<f64, SmoothingSpecError> {
    ensure_finite(abs_tolerance, "abs_tolerance")?;
    if abs_tolerance <= 0.0 || abs_tolerance >= 1.0 {
        return Err(SmoothingSpecError::InvalidTolerance {
            field: "abs_tolerance",
            value: abs_tolerance,
        });
    }
    let coeffs = compute_coefficients(
        sample_rate_hz,
        block_size,
        tau_ms,
        SmoothingMode::PerBlock,
        policy,
    )?;
    let powered = block_coeff_from_sample_coeff(coeffs.pole_per_sample, block_size)?;
    let diff = (coeffs.pole_per_block - powered).abs();
    if diff > abs_tolerance {
        return Err(SmoothingSpecError::CoefficientConsistencyExceeded {
            diff,
            tolerance: abs_tolerance,
        });
    }
    Ok(diff)
}

pub fn effective_convergence_threshold(
    step_magnitude: f64,
    abs_tolerance: f64,
    relative_tolerance: f64,
) -> Result<f64, SmoothingSpecError> {
    ensure_finite(step_magnitude, "step_magnitude")?;
    ensure_finite(abs_tolerance, "abs_tolerance")?;
    ensure_finite(relative_tolerance, "relative_tolerance")?;
    if abs_tolerance <= 0.0 || abs_tolerance >= 1.0 {
        return Err(SmoothingSpecError::InvalidTolerance {
            field: "abs_tolerance",
            value: abs_tolerance,
        });
    }
    if relative_tolerance <= 0.0 || relative_tolerance >= 1.0 {
        return Err(SmoothingSpecError::InvalidTolerance {
            field: "relative_tolerance",
            value: relative_tolerance,
        });
    }
    Ok(abs_tolerance.max(step_magnitude.abs() * relative_tolerance))
}

pub fn required_blocks_for_tolerance(
    coeffs: &SmoothingCoefficients,
    step_magnitude: f64,
    abs_tolerance: f64,
    relative_tolerance: f64,
) -> Result<usize, SmoothingSpecError> {
    let threshold =
        effective_convergence_threshold(step_magnitude, abs_tolerance, relative_tolerance)?;
    let mag = step_magnitude.abs();
    if mag <= threshold || coeffs.pole_per_block == 0.0 {
        return Ok(0);
    }
    let ratio = threshold / mag;
    let blocks = (ratio.ln() / coeffs.pole_per_block.ln()).ceil();
    if !blocks.is_finite() || blocks < 0.0 {
        return Err(SmoothingSpecError::InvalidCoefficient {
            value: coeffs.pole_per_block,
        });
    }
    Ok(blocks as usize)
}

pub fn validate_steady_state_sample(
    current_value: f64,
    target_value: f64,
    step_magnitude: f64,
    abs_tolerance: f64,
    relative_tolerance: f64,
) -> Result<bool, SmoothingSpecError> {
    ensure_finite(current_value, "current_value")?;
    ensure_finite(target_value, "target_value")?;
    let threshold =
        effective_convergence_threshold(step_magnitude, abs_tolerance, relative_tolerance)?;
    Ok((target_value - current_value).abs() <= threshold)
}

pub fn simulate_step_convergence(
    spec: &ParameterSmoothingSpec,
    sample_rate_hz: f64,
    block_size: usize,
    initial_value: f64,
    target_value: f64,
    max_blocks: usize,
    policy: &SmoothingPolicy,
) -> Result<ConvergenceReport, SmoothingSpecError> {
    spec.validate(policy)?;
    validate_stream_params(sample_rate_hz, block_size, policy)?;
    spec.range.validate_value(initial_value, "initial_value")?;
    spec.range.validate_value(target_value, "target_value")?;
    if max_blocks == 0 || max_blocks > policy.max_settle_blocks {
        return Err(SmoothingSpecError::InvalidSettleLimit {
            requested: max_blocks,
            max_blocks: policy.max_settle_blocks,
        });
    }
    let coeffs = compute_coefficients(sample_rate_hz, block_size, spec.tau_ms, spec.mode, policy)?;
    let step_magnitude = (target_value - initial_value).abs();
    let threshold = effective_convergence_threshold(
        step_magnitude,
        spec.abs_tolerance,
        spec.relative_tolerance,
    )?;
    let expected_upper = required_blocks_for_tolerance(
        &coeffs,
        step_magnitude,
        spec.abs_tolerance,
        spec.relative_tolerance,
    )?;
    let mut state = initial_value;
    let mut prev_err = step_magnitude;
    let mut monotonic = true;
    let mut settle_block_index = if step_magnitude <= threshold {
        Some(0)
    } else {
        None
    };
    let mut trajectory_samples = Vec::new();
    let record_limit = 64usize;
    for block_idx in 1..=max_blocks {
        if coeffs.mode == SmoothingMode::InstantBypass || coeffs.pole_per_block == 0.0 {
            state = target_value;
        } else {
            state = target_value + (state - target_value) * coeffs.pole_per_block;
        }
        let rem_err = (target_value - state).abs();
        if rem_err > prev_err + 1e-12 {
            monotonic = false;
        }
        prev_err = rem_err;
        let rel_err = if step_magnitude > 0.0 {
            rem_err / step_magnitude
        } else {
            0.0
        };
        let within = rem_err <= threshold;
        if within && settle_block_index.is_none() {
            settle_block_index = Some(block_idx);
        }
        if block_idx <= record_limit || block_idx == max_blocks {
            trajectory_samples.push(StepSample {
                block_index: block_idx,
                value: state,
                remaining_error: rem_err,
                relative_error: rel_err,
                within_tolerance: within,
            });
        }
    }
    let final_abs_error = (target_value - state).abs();
    let final_rel_error = if step_magnitude > 0.0 {
        final_abs_error / step_magnitude
    } else {
        0.0
    };
    Ok(ConvergenceReport {
        parameter_id: spec.parameter_id.clone(),
        initial_value,
        target_value,
        final_value: state,
        final_abs_error,
        final_rel_error,
        effective_threshold: threshold,
        converged: final_abs_error <= threshold,
        settle_block_index,
        expected_settle_blocks_upper: expected_upper,
        monotonic,
        trajectory_samples,
    })
}

pub fn assert_convergence_or_error(report: &ConvergenceReport) -> Result<(), SmoothingSpecError> {
    if !report.converged {
        return Err(SmoothingSpecError::ConvergenceFailed {
            parameter_id: report.parameter_id.clone(),
            final_error: report.final_abs_error,
            threshold: report.effective_threshold,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
