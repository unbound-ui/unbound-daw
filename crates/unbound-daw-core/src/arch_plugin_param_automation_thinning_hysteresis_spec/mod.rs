use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const EPSILON: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningError {
    InvalidPolicy {
        reason: String,
    },
    InvalidLaneSpec {
        param_id: u64,
        reason: String,
    },
    EmptyAutomationLane {
        param_id: u64,
    },
    NonMonotonicTimestamp {
        param_id: u64,
        index: usize,
        previous: u64,
        current: u64,
    },
    NonFiniteValue {
        param_id: u64,
        index: usize,
        value: f64,
    },
    ValueOutOfRange {
        param_id: u64,
        index: usize,
        value: f64,
        min: f64,
        max: f64,
    },
    DuplicateParamId {
        param_id: u64,
    },
    InvalidDeviationBudget {
        max_allowed: f64,
    },
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { reason } => write!(f, "抽稀策略参数无效：{}", reason),
            Self::InvalidLaneSpec { param_id, reason } => {
                write!(f, "参数通道 {} 配置无效：{}", param_id, reason)
            }
            Self::EmptyAutomationLane { param_id } => {
                write!(f, "参数通道 {} 的自动化采样点列表为空", param_id)
            }
            Self::NonMonotonicTimestamp {
                param_id,
                index,
                previous,
                current,
            } => write!(
                f,
                "参数通道 {} 在索引 {} 处时间戳未严格递增：前值为 {}，当前值为 {}",
                param_id, index, previous, current
            ),
            Self::NonFiniteValue {
                param_id,
                index,
                value,
            } => write!(
                f,
                "参数通道 {} 在索引 {} 处包含非有限数值：{}",
                param_id, index, value
            ),
            Self::ValueOutOfRange {
                param_id,
                index,
                value,
                min,
                max,
            } => write!(
                f,
                "参数通道 {} 在索引 {} 处数值 {} 超出允许范围 [{}, {}]",
                param_id, index, value, min, max
            ),
            Self::DuplicateParamId { param_id } => {
                write!(f, "批量抽稀请求中存在重复的参数通道标识：{}", param_id)
            }
            Self::InvalidDeviationBudget { max_allowed } => {
                write!(f, "最大允许偏差预算无效：{}", max_allowed)
            }
        }
    }
}

impl Error for ThinningError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParameterKind {
    Continuous,
    DiscreteSwitch,
    ToggleBool,
    Stepped { step_count: u32, step_size: f64 },
    EnumChoice { variant_count: u32 },
}

impl ParameterKind {
    pub fn exemption_reason(&self) -> ExemptionReason {
        match self {
            Self::Continuous => ExemptionReason::None,
            Self::DiscreteSwitch => ExemptionReason::DiscreteSwitch,
            Self::ToggleBool => ExemptionReason::ToggleBool,
            Self::Stepped { .. } => ExemptionReason::SteppedTransition,
            Self::EnumChoice { .. } => ExemptionReason::EnumChoice,
        }
    }

    pub fn is_discrete(&self) -> bool {
        !matches!(self, Self::Continuous)
    }

    pub fn quantize(&self, value: f64, min_value: f64, max_value: f64) -> f64 {
        match self {
            Self::Continuous => value,
            Self::DiscreteSwitch | Self::ToggleBool => {
                let midpoint = min_value + (max_value - min_value) * 0.5;
                if value >= midpoint {
                    max_value
                } else {
                    min_value
                }
            }
            Self::Stepped {
                step_count,
                step_size,
            } => {
                if *step_count <= 1 || *step_size <= 0.0 || !step_size.is_finite() {
                    return value;
                }
                let raw_step = ((value - min_value) / *step_size).round();
                let max_step = (*step_count - 1) as f64;
                let clamped_step = raw_step.clamp(0.0, max_step);
                (min_value + clamped_step * *step_size).clamp(min_value, max_value)
            }
            Self::EnumChoice { variant_count } => {
                if *variant_count <= 1 {
                    return min_value;
                }
                let span = max_value - min_value;
                if span <= 0.0 {
                    return min_value;
                }
                let max_idx = (*variant_count - 1) as f64;
                let normalized = ((value - min_value) / span).clamp(0.0, 1.0);
                let idx = (normalized * max_idx).round();
                min_value + (idx / max_idx) * span
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HysteresisMode {
    SymmetricDeadband,
    DirectionalBand,
    SchmittConfirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExemptionReason {
    None,
    DiscreteSwitch,
    ToggleBool,
    SteppedTransition,
    EnumChoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreservationReason {
    FirstPoint,
    LastPoint,
    LocalPeak,
    LocalValley,
    SlopeReversal,
    JumpEdgeBefore,
    JumpEdgeAfter,
    HysteresisBreakout,
    DiscreteTransition,
    ForcedKeyframe,
    DeviationRepair,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub timestamp: u64,
    pub value: f64,
    pub forced: bool,
    pub sequence: u64,
}

impl AutomationPoint {
    pub fn new(timestamp: u64, value: f64, sequence: u64) -> Self {
        Self {
            timestamp,
            value,
            forced: false,
            sequence,
        }
    }

    pub fn forced(timestamp: u64, value: f64, sequence: u64) -> Self {
        Self {
            timestamp,
            value,
            forced: true,
            sequence,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterLaneSpec {
    pub param_id: u64,
    pub name: String,
    pub kind: ParameterKind,
    pub min_value: f64,
    pub max_value: f64,
    pub deadband_override: Option<f64>,
    pub dedup_identical_discrete: bool,
}

impl ParameterLaneSpec {
    pub fn continuous(param_id: u64, name: &str, min_value: f64, max_value: f64) -> Self {
        Self {
            param_id,
            name: name.to_string(),
            kind: ParameterKind::Continuous,
            min_value,
            max_value,
            deadband_override: None,
            dedup_identical_discrete: true,
        }
    }

    pub fn validate(&self) -> Result<(), ThinningError> {
        if self.name.trim().is_empty() {
            return Err(ThinningError::InvalidLaneSpec {
                param_id: self.param_id,
                reason: "参数名称不能为空".to_string(),
            });
        }
        if !self.min_value.is_finite() || !self.max_value.is_finite() {
            return Err(ThinningError::InvalidLaneSpec {
                param_id: self.param_id,
                reason: "参数上下界必须为有限数值".to_string(),
            });
        }
        if self.max_value < self.min_value {
            return Err(ThinningError::InvalidLaneSpec {
                param_id: self.param_id,
                reason: "参数上界不能小于下界".to_string(),
            });
        }
        if let Some(deadband) = self.deadband_override {
            if !deadband.is_finite() || deadband < 0.0 {
                return Err(ThinningError::InvalidLaneSpec {
                    param_id: self.param_id,
                    reason: "通道死区覆盖值必须为非负有限数值".to_string(),
                });
            }
        }
        match self.kind {
            ParameterKind::Stepped {
                step_count,
                step_size,
            } => {
                if step_count < 2 {
                    return Err(ThinningError::InvalidLaneSpec {
                        param_id: self.param_id,
                        reason: "步进参数的步数必须至少为 2".to_string(),
                    });
                }
                if !step_size.is_finite() || step_size <= 0.0 {
                    return Err(ThinningError::InvalidLaneSpec {
                        param_id: self.param_id,
                        reason: "步进参数的步长必须为正有限数值".to_string(),
                    });
                }
            }
            ParameterKind::EnumChoice { variant_count } => {
                if variant_count < 2 {
                    return Err(ThinningError::InvalidLaneSpec {
                        param_id: self.param_id,
                        reason: "枚举参数的候选项数量必须至少为 2".to_string(),
                    });
                }
            }
            ParameterKind::Continuous
            | ParameterKind::DiscreteSwitch
            | ParameterKind::ToggleBool => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningPolicy {
    pub deadband: f64,
    pub exit_margin: f64,
    pub hysteresis_mode: HysteresisMode,
    pub confirm_count: usize,
    pub min_hold_ticks: u64,
    pub jump_edge_threshold: f64,
    pub max_slope_per_tick: f64,
    pub extrema_prominence: f64,
    pub max_allowed_deviation: f64,
    pub min_reduction_ratio: f64,
    pub preserve_endpoints: bool,
    pub enable_deviation_repair: bool,
    pub max_repair_iterations: usize,
}

impl ThinningPolicy {
    pub fn studio_balanced() -> Self {
        Self {
            deadband: 0.015,
            exit_margin: 0.005,
            hysteresis_mode: HysteresisMode::DirectionalBand,
            confirm_count: 1,
            min_hold_ticks: 0,
            jump_edge_threshold: 0.12,
            max_slope_per_tick: 0.05,
            extrema_prominence: 0.01,
            max_allowed_deviation: 0.03,
            min_reduction_ratio: 0.0,
            preserve_endpoints: true,
            enable_deviation_repair: true,
            max_repair_iterations: 64,
        }
    }

    pub fn high_fidelity_mastering() -> Self {
        Self {
            deadband: 0.005,
            exit_margin: 0.002,
            hysteresis_mode: HysteresisMode::SymmetricDeadband,
            confirm_count: 1,
            min_hold_ticks: 0,
            jump_edge_threshold: 0.06,
            max_slope_per_tick: 0.02,
            extrema_prominence: 0.003,
            max_allowed_deviation: 0.01,
            min_reduction_ratio: 0.0,
            preserve_endpoints: true,
            enable_deviation_repair: true,
            max_repair_iterations: 128,
        }
    }

    pub fn ultra_compact() -> Self {
        Self {
            deadband: 0.04,
            exit_margin: 0.015,
            hysteresis_mode: HysteresisMode::SchmittConfirm,
            confirm_count: 2,
            min_hold_ticks: 4,
            jump_edge_threshold: 0.2,
            max_slope_per_tick: 0.1,
            extrema_prominence: 0.025,
            max_allowed_deviation: 0.08,
            min_reduction_ratio: 0.2,
            preserve_endpoints: true,
            enable_deviation_repair: true,
            max_repair_iterations: 32,
        }
    }

    pub fn live_recording_safe() -> Self {
        Self {
            deadband: 0.01,
            exit_margin: 0.004,
            hysteresis_mode: HysteresisMode::DirectionalBand,
            confirm_count: 1,
            min_hold_ticks: 2,
            jump_edge_threshold: 0.1,
            max_slope_per_tick: 0.04,
            extrema_prominence: 0.008,
            max_allowed_deviation: 0.025,
            min_reduction_ratio: 0.0,
            preserve_endpoints: true,
            enable_deviation_repair: true,
            max_repair_iterations: 64,
        }
    }

    pub fn validate(&self) -> Result<(), ThinningError> {
        if !self.deadband.is_finite() || self.deadband < 0.0 {
            return Err(ThinningError::InvalidPolicy {
                reason: "死区阈值必须为非负有限数值".to_string(),
            });
        }
        if !self.exit_margin.is_finite() || self.exit_margin < 0.0 {
            return Err(ThinningError::InvalidPolicy {
                reason: "迟滞脱离裕量必须为非负有限数值".to_string(),
            });
        }
        if self.confirm_count == 0 {
            return Err(ThinningError::InvalidPolicy {
                reason: "越界确认计数必须至少为 1".to_string(),
            });
        }
        if !self.jump_edge_threshold.is_finite() || self.jump_edge_threshold <= 0.0 {
            return Err(ThinningError::InvalidPolicy {
                reason: "跳变沿阈值必须为正有限数值".to_string(),
            });
        }
        if !self.max_slope_per_tick.is_finite() || self.max_slope_per_tick <= 0.0 {
            return Err(ThinningError::InvalidPolicy {
                reason: "最大斜率阈值必须为正有限数值".to_string(),
            });
        }
        if !self.extrema_prominence.is_finite() || self.extrema_prominence < 0.0 {
            return Err(ThinningError::InvalidPolicy {
                reason: "极值显著度阈值必须为非负有限数值".to_string(),
            });
        }
        if !self.max_allowed_deviation.is_finite() || self.max_allowed_deviation < 0.0 {
            return Err(ThinningError::InvalidDeviationBudget {
                max_allowed: self.max_allowed_deviation,
            });
        }
        if !self.min_reduction_ratio.is_finite()
            || self.min_reduction_ratio < 0.0
            || self.min_reduction_ratio > 1.0
        {
            return Err(ThinningError::InvalidPolicy {
                reason: "最小压缩率下限必须位于区间 [0.0, 1.0] 内".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetainedPoint {
    pub timestamp: u64,
    pub value: f64,
    pub source_index: usize,
    pub reasons: BTreeSet<PreservationReason>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviationSample {
    pub timestamp: u64,
    pub source_value: f64,
    pub reconstructed_value: f64,
    pub abs_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompressionMetrics {
    pub input_count: usize,
    pub output_count: usize,
    pub dropped_count: usize,
    pub kept_ratio: f64,
    pub reduction_ratio: f64,
    pub compression_ratio_bps: u32,
    pub max_abs_deviation: f64,
    pub max_deviation_timestamp: Option<u64>,
    pub mean_abs_deviation: f64,
    pub rms_deviation: f64,
    pub peak_count: usize,
    pub valley_count: usize,
    pub jump_edge_count: usize,
    pub hysteresis_breakout_count: usize,
    pub discrete_preserved_count: usize,
    pub repair_inserted_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationViolation {
    pub code: String,
    pub message: String,
    pub timestamp: Option<u64>,
    pub measured: f64,
    pub threshold: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    pub passed: bool,
    pub violations: Vec<ValidationViolation>,
    pub metrics: CompressionMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneThinningResult {
    pub param_id: u64,
    pub name: String,
    pub kind: ParameterKind,
    pub exemption: ExemptionReason,
    pub retained: Vec<RetainedPoint>,
    pub dropped_indices: BTreeSet<usize>,
    pub reason_counts: BTreeMap<PreservationReason, usize>,
    pub metrics: CompressionMetrics,
    pub validation: ValidationReport,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchThinningReport {
    pub lane_results: BTreeMap<u64, LaneThinningResult>,
    pub total_input_points: usize,
    pub total_output_points: usize,
    pub total_dropped_points: usize,
    pub overall_reduction_ratio: f64,
    pub overall_max_deviation: f64,
    pub all_passed: bool,
    pub failed_params: BTreeSet<u64>,
    pub batch_fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HysteresisState {
    pub anchor_value: f64,
    pub anchor_timestamp: u64,
    pub direction: i8,
    pub outside_count: usize,
}

impl HysteresisState {
    pub fn new(anchor_timestamp: u64, anchor_value: f64) -> Self {
        Self {
            anchor_value,
            anchor_timestamp,
            direction: 0,
            outside_count: 0,
        }
    }

    pub fn should_commit(
        &mut self,
        timestamp: u64,
        value: f64,
        deadband: f64,
        exit_margin: f64,
        mode: HysteresisMode,
        confirm_count: usize,
        min_hold_ticks: u64,
    ) -> bool {
        let elapsed = timestamp.saturating_sub(self.anchor_timestamp);
        if elapsed < min_hold_ticks {
            return false;
        }
        let delta = value - self.anchor_value;
        let abs_delta = delta.abs();
        let dir = if delta > EPSILON {
            1
        } else if delta < -EPSILON {
            -1
        } else {
            0
        };
        let threshold = match mode {
            HysteresisMode::SymmetricDeadband => deadband,
            HysteresisMode::DirectionalBand => {
                if self.direction != 0 && dir != 0 && dir != self.direction {
                    deadband + exit_margin
                } else {
                    deadband
                }
            }
            HysteresisMode::SchmittConfirm => {
                if self.direction != 0 && dir != 0 && dir != self.direction {
                    deadband + exit_margin
                } else {
                    deadband
                }
            }
        };
        if abs_delta <= threshold + EPSILON {
            self.outside_count = 0;
            return false;
        }
        self.outside_count = self.outside_count.saturating_add(1);
        let required = if mode == HysteresisMode::SchmittConfirm {
            confirm_count
        } else {
            1
        };
        if self.outside_count >= required {
            self.anchor_value = value;
            self.anchor_timestamp = timestamp;
            if dir != 0 {
                self.direction = dir;
            }
            self.outside_count = 0;
            true
        } else {
            false
        }
    }

    pub fn latch(&mut self, timestamp: u64, value: f64) {
        let delta = value - self.anchor_value;
        if delta > EPSILON {
            self.direction = 1;
        } else if delta < -EPSILON {
            self.direction = -1;
        }
        self.anchor_timestamp = timestamp;
        self.anchor_value = value;
        self.outside_count = 0;
    }
}

pub struct AutomationThinningEngine {
    policy: ThinningPolicy,
}

impl AutomationThinningEngine {
    pub fn new(policy: ThinningPolicy) -> Result<Self, ThinningError> {
        policy.validate()?;
        Ok(Self { policy })
    }

    pub fn policy(&self) -> &ThinningPolicy {
        &self.policy
    }

    pub fn thin_lane(
        &self,
        spec: &ParameterLaneSpec,
        points: &[AutomationPoint],
    ) -> Result<LaneThinningResult, ThinningError> {
        spec.validate()?;
        validate_points(spec, points)?;

        let effective_deadband = spec.deadband_override.unwrap_or(self.policy.deadband);
        let mut reason_map: BTreeMap<usize, BTreeSet<PreservationReason>> = BTreeMap::new();

        if spec.kind.is_discrete() {
            apply_discrete_exemption(spec, points, &mut reason_map);
        } else {
            apply_endpoints_and_forced(points, self.policy.preserve_endpoints, &mut reason_map);
            detect_extrema_and_edges(points, &self.policy, &mut reason_map);
            apply_deadband_hysteresis(points, effective_deadband, &self.policy, &mut reason_map);
            if self.policy.enable_deviation_repair {
                repair_max_deviation(
                    points,
                    spec.kind,
                    self.policy.max_allowed_deviation,
                    self.policy.max_repair_iterations,
                    &mut reason_map,
                );
            }
        }

        let retained = build_retained_points(points, spec, &reason_map);
        let dropped_indices = build_dropped_indices(points.len(), &reason_map);
        let reason_counts = build_reason_counts(&retained);
        let metrics = compute_metrics(points, spec, &retained, &reason_counts);
        let validation = self.validate_lane_result(spec, points, &retained, &metrics);
        let fingerprint = compute_lane_fingerprint(spec.param_id, &retained);

        Ok(LaneThinningResult {
            param_id: spec.param_id,
            name: spec.name.clone(),
            kind: spec.kind,
            exemption: spec.kind.exemption_reason(),
            retained,
            dropped_indices,
            reason_counts,
            metrics,
            validation,
            fingerprint,
        })
    }

    pub fn thin_batch(
        &self,
        lanes: &[(ParameterLaneSpec, Vec<AutomationPoint>)],
    ) -> Result<BatchThinningReport, ThinningError> {
        let mut seen_ids = BTreeSet::new();
        let mut lane_results = BTreeMap::new();
        let mut failed_params = BTreeSet::new();
        let mut total_input = 0usize;
        let mut total_output = 0usize;
        let mut total_dropped = 0usize;
        let mut overall_max_deviation = 0.0f64;

        for (spec, points) in lanes {
            if !seen_ids.insert(spec.param_id) {
                return Err(ThinningError::DuplicateParamId {
                    param_id: spec.param_id,
                });
            }
            let result = self.thin_lane(spec, points)?;
            total_input = total_input.saturating_add(result.metrics.input_count);
            total_output = total_output.saturating_add(result.metrics.output_count);
            total_dropped = total_dropped.saturating_add(result.metrics.dropped_count);
            if result.metrics.max_abs_deviation > overall_max_deviation {
                overall_max_deviation = result.metrics.max_abs_deviation;
            }
            if !result.validation.passed {
                failed_params.insert(spec.param_id);
            }
            lane_results.insert(spec.param_id, result);
        }

        let overall_reduction_ratio = if total_input == 0 {
            0.0
        } else {
            total_dropped as f64 / total_input as f64
        };
        let batch_fingerprint = compute_batch_fingerprint(&lane_results);

        Ok(BatchThinningReport {
            all_passed: failed_params.is_empty(),
            lane_results,
            total_input_points: total_input,
            total_output_points: total_output,
            total_dropped_points: total_dropped,
            overall_reduction_ratio,
            overall_max_deviation,
            failed_params,
            batch_fingerprint,
        })
    }

    pub fn evaluate_reconstruction(
        &self,
        spec: &ParameterLaneSpec,
        points: &[AutomationPoint],
        retained: &[RetainedPoint],
    ) -> Vec<DeviationSample> {
        let mut samples = Vec::with_capacity(points.len());
        if retained.is_empty() {
            return samples;
        }
        let mut cursor = 0usize;
        for pt in points {
            let source_val = if spec.kind.is_discrete() {
                spec.kind.quantize(pt.value, spec.min_value, spec.max_value)
            } else {
                pt.value
            };
            let reconstructed =
                reconstruct_value_at(retained, pt.timestamp, spec.kind, &mut cursor);
            samples.push(DeviationSample {
                timestamp: pt.timestamp,
                source_value: source_val,
                reconstructed_value: reconstructed,
                abs_error: (source_val - reconstructed).abs(),
            });
        }
        samples
    }

    fn validate_lane_result(
        &self,
        spec: &ParameterLaneSpec,
        points: &[AutomationPoint],
        retained: &[RetainedPoint],
        metrics: &CompressionMetrics,
    ) -> ValidationReport {
        let mut violations = Vec::new();
        if self.policy.preserve_endpoints && !points.is_empty() {
            let has_first = retained.iter().any(|p| p.source_index == 0);
            let has_last = retained.iter().any(|p| p.source_index == points.len() - 1);
            if !has_first || !has_last {
                violations.push(ValidationViolation {
                    code: "ENDPOINT_MISSING".to_string(),
                    message: "首尾端点未能完整保留".to_string(),
                    timestamp: None,
                    measured: if has_first || has_last { 1.0 } else { 0.0 },
                    threshold: 2.0,
                });
            }
        }
        if spec.kind.is_discrete() {
            if metrics.max_abs_deviation > EPSILON {
                violations.push(ValidationViolation {
                    code: "DISCRETE_LOSS".to_string(),
                    message: "离散或步进参数出现非零重建偏差，违反免抽稀约束".to_string(),
                    timestamp: metrics.max_deviation_timestamp,
                    measured: metrics.max_abs_deviation,
                    threshold: 0.0,
                });
            }
        } else {
            if metrics.max_abs_deviation > self.policy.max_allowed_deviation + EPSILON {
                violations.push(ValidationViolation {
                    code: "DEVIATION_EXCEEDED".to_string(),
                    message: format!(
                        "最大重建偏差 {:.6} 超过允许上限 {:.6}",
                        metrics.max_abs_deviation, self.policy.max_allowed_deviation
                    ),
                    timestamp: metrics.max_deviation_timestamp,
                    measured: metrics.max_abs_deviation,
                    threshold: self.policy.max_allowed_deviation,
                });
            }
            if metrics.reduction_ratio + EPSILON < self.policy.min_reduction_ratio {
                violations.push(ValidationViolation {
                    code: "COMPRESSION_BELOW_MIN".to_string(),
                    message: format!(
                        "抽稀压缩率 {:.4} 低于策略要求的下限 {:.4}",
                        metrics.reduction_ratio, self.policy.min_reduction_ratio
                    ),
                    timestamp: None,
                    measured: metrics.reduction_ratio,
                    threshold: self.policy.min_reduction_ratio,
                });
            }
        }
        ValidationReport {
            passed: violations.is_empty(),
            violations,
            metrics: metrics.clone(),
        }
    }
}

fn validate_points(
    spec: &ParameterLaneSpec,
    points: &[AutomationPoint],
) -> Result<(), ThinningError> {
    if points.is_empty() {
        return Err(ThinningError::EmptyAutomationLane {
            param_id: spec.param_id,
        });
    }
    let mut prev_ts: Option<u64> = None;
    for (index, pt) in points.iter().enumerate() {
        if let Some(previous) = prev_ts {
            if pt.timestamp <= previous {
                return Err(ThinningError::NonMonotonicTimestamp {
                    param_id: spec.param_id,
                    index,
                    previous,
                    current: pt.timestamp,
                });
            }
        }
        if !pt.value.is_finite() {
            return Err(ThinningError::NonFiniteValue {
                param_id: spec.param_id,
                index,
                value: pt.value,
            });
        }
        if pt.value < spec.min_value - EPSILON || pt.value > spec.max_value + EPSILON {
            return Err(ThinningError::ValueOutOfRange {
                param_id: spec.param_id,
                index,
                value: pt.value,
                min: spec.min_value,
                max: spec.max_value,
            });
        }
        prev_ts = Some(pt.timestamp);
    }
    Ok(())
}

fn insert_reason(
    reason_map: &mut BTreeMap<usize, BTreeSet<PreservationReason>>,
    index: usize,
    reason: PreservationReason,
) {
    reason_map.entry(index).or_default().insert(reason);
}

fn apply_discrete_exemption(
    spec: &ParameterLaneSpec,
    points: &[AutomationPoint],
    reason_map: &mut BTreeMap<usize, BTreeSet<PreservationReason>>,
) {
    let last_idx = points.len() - 1;
    let mut last_quantized: Option<f64> = None;
    for (idx, pt) in points.iter().enumerate() {
        let q = spec.kind.quantize(pt.value, spec.min_value, spec.max_value);
        if idx == 0 {
            insert_reason(reason_map, idx, PreservationReason::FirstPoint);
            insert_reason(reason_map, idx, PreservationReason::DiscreteTransition);
            last_quantized = Some(q);
            continue;
        }
        if idx == last_idx {
            insert_reason(reason_map, idx, PreservationReason::LastPoint);
            if let Some(prev) = last_quantized {
                if (q - prev).abs() > EPSILON || !spec.dedup_identical_discrete {
                    insert_reason(reason_map, idx, PreservationReason::DiscreteTransition);
                }
            }
            continue;
        }
        if pt.forced {
            insert_reason(reason_map, idx, PreservationReason::ForcedKeyframe);
            last_quantized = Some(q);
            continue;
        }
        let changed = match last_quantized {
            Some(prev) => (q - prev).abs() > EPSILON,
            None => true,
        };
        if changed || !spec.dedup_identical_discrete {
            insert_reason(reason_map, idx, PreservationReason::DiscreteTransition);
            last_quantized = Some(q);
        }
    }
}

fn apply_endpoints_and_forced(
    points: &[AutomationPoint],
    preserve_endpoints: bool,
    reason_map: &mut BTreeMap<usize, BTreeSet<PreservationReason>>,
) {
    if preserve_endpoints && !points.is_empty() {
        insert_reason(reason_map, 0, PreservationReason::FirstPoint);
        insert_reason(reason_map, points.len() - 1, PreservationReason::LastPoint);
    }
    for (idx, pt) in points.iter().enumerate() {
        if pt.forced {
            insert_reason(reason_map, idx, PreservationReason::ForcedKeyframe);
        }
    }
}

fn detect_extrema_and_edges(
    points: &[AutomationPoint],
    policy: &ThinningPolicy,
    reason_map: &mut BTreeMap<usize, BTreeSet<PreservationReason>>,
) {
    if points.len() < 2 {
        return;
    }
    for i in 1..points.len() {
        let prev = points[i - 1];
        let curr = points[i];
        let delta = (curr.value - prev.value).abs();
        let dt = curr.timestamp.saturating_sub(prev.timestamp).max(1) as f64;
        let slope = delta / dt;
        if delta >= policy.jump_edge_threshold || slope >= policy.max_slope_per_tick {
            insert_reason(reason_map, i - 1, PreservationReason::JumpEdgeBefore);
            insert_reason(reason_map, i, PreservationReason::JumpEdgeAfter);
        }
    }

    if points.len() < 3 {
        return;
    }
    for i in 1..(points.len() - 1) {
        let prev = points[i - 1].value;
        let curr = points[i].value;
        let next = points[i + 1].value;
        let left_diff = curr - prev;
        let right_diff = next - curr;

        let is_peak = left_diff > EPSILON && right_diff < -EPSILON;
        let is_valley = left_diff < -EPSILON && right_diff > EPSILON;
        let prominence = left_diff.abs().min(right_diff.abs());

        if is_peak && prominence >= policy.extrema_prominence {
            insert_reason(reason_map, i, PreservationReason::LocalPeak);
        } else if is_valley && prominence >= policy.extrema_prominence {
            insert_reason(reason_map, i, PreservationReason::LocalValley);
        } else if (left_diff > EPSILON && right_diff < -EPSILON)
            || (left_diff < -EPSILON && right_diff > EPSILON)
        {
            if left_diff.abs().max(right_diff.abs()) >= policy.extrema_prominence {
                insert_reason(reason_map, i, PreservationReason::SlopeReversal);
            }
        }
    }
}

fn apply_deadband_hysteresis(
    points: &[AutomationPoint],
    deadband: f64,
    policy: &ThinningPolicy,
    reason_map: &mut BTreeMap<usize, BTreeSet<PreservationReason>>,
) {
    if points.is_empty() {
        return;
    }
    let mut state = HysteresisState::new(points[0].timestamp, points[0].value);
    for (idx, pt) in points.iter().enumerate().skip(1) {
        if reason_map.contains_key(&idx) {
            state.latch(pt.timestamp, pt.value);
            continue;
        }
        if state.should_commit(
            pt.timestamp,
            pt.value,
            deadband,
            policy.exit_margin,
            policy.hysteresis_mode,
            policy.confirm_count,
            policy.min_hold_ticks,
        ) {
            insert_reason(reason_map, idx, PreservationReason::HysteresisBreakout);
        }
    }
}

fn repair_max_deviation(
    points: &[AutomationPoint],
    kind: ParameterKind,
    max_allowed_deviation: f64,
    max_iterations: usize,
    reason_map: &mut BTreeMap<usize, BTreeSet<PreservationReason>>,
) {
    if points.len() <= 2 {
        return;
    }
    for _ in 0..max_iterations {
        let indices: Vec<usize> = reason_map.keys().copied().collect();
        if indices.len() < 2 {
            break;
        }
        let mut worst_idx: Option<usize> = None;
        let mut worst_err = max_allowed_deviation;
        for pair in indices.windows(2) {
            let start_i = pair[0];
            let end_i = pair[1];
            if end_i <= start_i + 1 {
                continue;
            }
            let p0 = points[start_i];
            let p1 = points[end_i];
            let span = (p1.timestamp.saturating_sub(p0.timestamp)).max(1) as f64;
            for k in (start_i + 1)..end_i {
                let pk = points[k];
                let approx = if kind.is_discrete() {
                    p0.value
                } else {
                    let t = pk.timestamp.saturating_sub(p0.timestamp) as f64 / span;
                    p0.value + (p1.value - p0.value) * t
                };
                let err = (pk.value - approx).abs();
                if err > worst_err + EPSILON {
                    worst_err = err;
                    worst_idx = Some(k);
                }
            }
        }
        if let Some(idx) = worst_idx {
            insert_reason(reason_map, idx, PreservationReason::DeviationRepair);
        } else {
            break;
        }
    }
}

fn build_retained_points(
    points: &[AutomationPoint],
    spec: &ParameterLaneSpec,
    reason_map: &BTreeMap<usize, BTreeSet<PreservationReason>>,
) -> Vec<RetainedPoint> {
    let mut retained = Vec::with_capacity(reason_map.len());
    for (&idx, reasons) in reason_map {
        if let Some(pt) = points.get(idx) {
            let val = if spec.kind.is_discrete() {
                spec.kind.quantize(pt.value, spec.min_value, spec.max_value)
            } else {
                pt.value
            };
            retained.push(RetainedPoint {
                timestamp: pt.timestamp,
                value: val,
                source_index: idx,
                reasons: reasons.clone(),
            });
        }
    }
    retained
}

fn build_dropped_indices(
    total: usize,
    reason_map: &BTreeMap<usize, BTreeSet<PreservationReason>>,
) -> BTreeSet<usize> {
    let mut dropped = BTreeSet::new();
    for idx in 0..total {
        if !reason_map.contains_key(&idx) {
            dropped.insert(idx);
        }
    }
    dropped
}

fn build_reason_counts(retained: &[RetainedPoint]) -> BTreeMap<PreservationReason, usize> {
    let mut counts = BTreeMap::new();
    for pt in retained {
        for &reason in &pt.reasons {
            *counts.entry(reason).or_insert(0) += 1;
        }
    }
    counts
}

fn reconstruct_value_at(
    retained: &[RetainedPoint],
    timestamp: u64,
    kind: ParameterKind,
    cursor: &mut usize,
) -> f64 {
    if retained.is_empty() {
        return 0.0;
    }
    if timestamp <= retained[0].timestamp {
        return retained[0].value;
    }
    while *cursor + 1 < retained.len() && retained[*cursor + 1].timestamp <= timestamp {
        *cursor += 1;
    }
    let left = &retained[*cursor];
    if *cursor + 1 >= retained.len() || left.timestamp == timestamp {
        return left.value;
    }
    let right = &retained[*cursor + 1];
    if kind.is_discrete() {
        return left.value;
    }
    let span = right.timestamp.saturating_sub(left.timestamp).max(1) as f64;
    let t = timestamp.saturating_sub(left.timestamp) as f64 / span;
    left.value + (right.value - left.value) * t
}

fn compute_metrics(
    points: &[AutomationPoint],
    spec: &ParameterLaneSpec,
    retained: &[RetainedPoint],
    reason_counts: &BTreeMap<PreservationReason, usize>,
) -> CompressionMetrics {
    let input_count = points.len();
    let output_count = retained.len();
    let dropped_count = input_count.saturating_sub(output_count);
    let kept_ratio = if input_count == 0 {
        0.0
    } else {
        output_count as f64 / input_count as f64
    };
    let reduction_ratio = if input_count == 0 {
        0.0
    } else {
        dropped_count as f64 / input_count as f64
    };
    let compression_ratio_bps = (reduction_ratio.clamp(0.0, 1.0) * 10000.0).round() as u32;

    let mut max_abs_deviation = 0.0f64;
    let mut max_deviation_timestamp: Option<u64> = None;
    let mut sum_abs = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut cursor = 0usize;

    for pt in points {
        let src = if spec.kind.is_discrete() {
            spec.kind.quantize(pt.value, spec.min_value, spec.max_value)
        } else {
            pt.value
        };
        let recon = reconstruct_value_at(retained, pt.timestamp, spec.kind, &mut cursor);
        let err = (src - recon).abs();
        sum_abs += err;
        sum_sq += err * err;
        if err > max_abs_deviation {
            max_abs_deviation = err;
            max_deviation_timestamp = Some(pt.timestamp);
        }
    }

    let mean_abs_deviation = if input_count == 0 {
        0.0
    } else {
        sum_abs / input_count as f64
    };
    let rms_deviation = if input_count == 0 {
        0.0
    } else {
        (sum_sq / input_count as f64).sqrt()
    };

    CompressionMetrics {
        input_count,
        output_count,
        dropped_count,
        kept_ratio,
        reduction_ratio,
        compression_ratio_bps,
        max_abs_deviation,
        max_deviation_timestamp,
        mean_abs_deviation,
        rms_deviation,
        peak_count: reason_counts
            .get(&PreservationReason::LocalPeak)
            .copied()
            .unwrap_or(0),
        valley_count: reason_counts
            .get(&PreservationReason::LocalValley)
            .copied()
            .unwrap_or(0),
        jump_edge_count: reason_counts
            .get(&PreservationReason::JumpEdgeAfter)
            .copied()
            .unwrap_or(0),
        hysteresis_breakout_count: reason_counts
            .get(&PreservationReason::HysteresisBreakout)
            .copied()
            .unwrap_or(0),
        discrete_preserved_count: reason_counts
            .get(&PreservationReason::DiscreteTransition)
            .copied()
            .unwrap_or(0),
        repair_inserted_count: reason_counts
            .get(&PreservationReason::DeviationRepair)
            .copied()
            .unwrap_or(0),
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_lane_fingerprint(param_id: u64, retained: &[RetainedPoint]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &param_id.to_le_bytes());
    fnv1a_update(&mut hash, &(retained.len() as u64).to_le_bytes());
    for pt in retained {
        fnv1a_update(&mut hash, &pt.timestamp.to_le_bytes());
        fnv1a_update(&mut hash, &pt.value.to_bits().to_le_bytes());
    }
    hash
}

fn compute_batch_fingerprint(results: &BTreeMap<u64, LaneThinningResult>) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for (&param_id, res) in results {
        fnv1a_update(&mut hash, &param_id.to_le_bytes());
        fnv1a_update(&mut hash, &res.fingerprint.to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
