use core::f64::consts::FRAC_PI_2;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_DURATION_MS: f64 = 250.0;
const MIN_DURATION_MS: f64 = 0.0;
const MAX_DURATION_MS: f64 = 60_000.0;
const DEFAULT_DISCRETE_THRESHOLD: f64 = 0.5;
const DEFAULT_MAX_SNAPSHOTS: usize = 256;
const DEFAULT_MAX_PARAMETERS: usize = 4_096;
const DEFAULT_MAX_QUEUE_DEPTH: usize = 32;
const DEFAULT_SNAP_EPSILON: f64 = 1e-9;
const MIN_LOG_FREQ_HZ: f64 = 1e-3;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotCrossfadeError {
    InvalidConfig(String),
    EmptySnapshotId,
    SnapshotNotFound(String),
    DuplicateSnapshotId(String),
    EmptyParameterId,
    ParameterNotFound(String),
    InvalidParameterRange(String),
    NonFiniteValue(String),
    InvalidDuration(String),
    InvalidSampleRate(String),
    InvalidCurveParameter(String),
    InvalidProgress(String),
    EmptyRecallQueue,
    CapacityExceeded { kind: &'static str, max: usize },
}

impl fmt::Display for SnapshotCrossfadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "交叉淡入配置无效：{msg}"),
            Self::EmptySnapshotId => write!(f, "快照标识符不能为空"),
            Self::SnapshotNotFound(id) => write!(f, "未找到混音快照：{id}"),
            Self::DuplicateSnapshotId(id) => write!(f, "混音快照标识符重复：{id}"),
            Self::EmptyParameterId => write!(f, "参数标识符不能为空"),
            Self::ParameterNotFound(id) => write!(f, "未找到混音参数：{id}"),
            Self::InvalidParameterRange(msg) => write!(f, "参数取值范围无效：{msg}"),
            Self::NonFiniteValue(msg) => write!(f, "检测到非有限数值：{msg}"),
            Self::InvalidDuration(msg) => write!(f, "平滑过渡时长无效：{msg}"),
            Self::InvalidSampleRate(msg) => write!(f, "采样率无效：{msg}"),
            Self::InvalidCurveParameter(msg) => write!(f, "过渡曲线参数无效：{msg}"),
            Self::InvalidProgress(msg) => write!(f, "归一化进度无效：{msg}"),
            Self::EmptyRecallQueue => write!(f, "快照召回队列为空"),
            Self::CapacityExceeded { kind, max } => {
                write!(f, "{kind}数量超出上限：{max}")
            }
        }
    }
}

impl Error for SnapshotCrossfadeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterDomain {
    Linear,
    Decibel,
    FrequencyLog,
    PanBalance,
    DiscreteSwitch,
    BooleanToggle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GlideCurveShape {
    Linear,
    EqualPower,
    SCurveSmoothstep,
    SCurveSmootherstep,
    ExponentialIn,
    ExponentialOut,
    Logarithmic,
    StepAtStart,
    StepAtEnd,
    StepAtMidpoint,
    CustomBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetargetPolicy {
    CrossfadeFromCurrent,
    SnapAndRestart,
    IgnoreWhileActive,
    QueueAfterCurrent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotScopeMode {
    AllParameters,
    OnlyGroups(BTreeSet<String>),
    OnlyParameters(BTreeSet<String>),
    ExcludeParameters(BTreeSet<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterRecallPolicy {
    pub per_param_curve: Option<GlideCurveShape>,
    pub per_param_duration_ms: Option<f64>,
    pub bypass_glide: bool,
    pub recall_safe: bool,
    pub lag_offset_ms: f64,
}

impl Default for ParameterRecallPolicy {
    fn default() -> Self {
        Self {
            per_param_curve: None,
            per_param_duration_ms: None,
            bypass_glide: false,
            recall_safe: false,
            lag_offset_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDescriptor {
    pub id: String,
    pub group: String,
    pub domain: ParameterDomain,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub step_size: Option<f64>,
    pub policy: ParameterRecallPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSnapshot {
    pub id: String,
    pub name: String,
    pub values: BTreeMap<String, f64>,
    pub tags: BTreeSet<String>,
    pub default_glide_ms: Option<f64>,
    pub default_curve: Option<GlideCurveShape>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeConfig {
    pub sample_rate_hz: f64,
    pub default_duration_ms: f64,
    pub min_duration_ms: f64,
    pub max_duration_ms: f64,
    pub default_curve: GlideCurveShape,
    pub retarget_policy: RetargetPolicy,
    pub discrete_switch_threshold: f64,
    pub max_snapshots: usize,
    pub max_parameters: usize,
    pub max_queue_depth: usize,
    pub snap_epsilon: f64,
    pub preserve_recall_safe: bool,
}

impl Default for CrossfadeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            default_duration_ms: DEFAULT_DURATION_MS,
            min_duration_ms: MIN_DURATION_MS,
            max_duration_ms: MAX_DURATION_MS,
            default_curve: GlideCurveShape::EqualPower,
            retarget_policy: RetargetPolicy::CrossfadeFromCurrent,
            discrete_switch_threshold: DEFAULT_DISCRETE_THRESHOLD,
            max_snapshots: DEFAULT_MAX_SNAPSHOTS,
            max_parameters: DEFAULT_MAX_PARAMETERS,
            max_queue_depth: DEFAULT_MAX_QUEUE_DEPTH,
            snap_epsilon: DEFAULT_SNAP_EPSILON,
            preserve_recall_safe: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionPhase {
    Idle,
    PendingDelay,
    Gliding,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveParameterGlide {
    pub param_id: String,
    pub domain: ParameterDomain,
    pub curve: GlideCurveShape,
    pub start_value: f64,
    pub target_value: f64,
    pub current_value: f64,
    pub start_delay_samples: u64,
    pub duration_samples: u64,
    pub elapsed_samples: u64,
    pub min_value: f64,
    pub max_value: f64,
    pub step_size: Option<f64>,
    pub is_completed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecallTransitionState {
    pub source_snapshot_id: Option<String>,
    pub target_snapshot_id: String,
    pub phase: TransitionPhase,
    pub elapsed_samples: u64,
    pub total_samples: u64,
    pub normalized_progress: f64,
    pub active_glides: BTreeMap<String, ActiveParameterGlide>,
    pub skipped_safe_params: BTreeSet<String>,
    pub skipped_unchanged_params: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueuedRecallRequest {
    pub snapshot_id: String,
    pub duration_ms: Option<f64>,
    pub curve: Option<GlideCurveShape>,
    pub scope_override: Option<SnapshotScopeMode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotRecallReport {
    pub target_snapshot_id: String,
    pub started_glides: usize,
    pub skipped_safe: usize,
    pub skipped_unchanged: usize,
    pub effective_duration_samples: u64,
    pub retargeted_from_active: bool,
    pub queued: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceBlockSummary {
    pub frames_processed: u64,
    pub completed_params: usize,
    pub still_gliding_params: usize,
    pub phase_after: TransitionPhase,
    pub dequeued_next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqualPowerGains {
    pub fade_out_gain: f64,
    pub fade_in_gain: f64,
    pub power_sum: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiffEntry {
    pub param_id: String,
    pub from_value: f64,
    pub to_value: f64,
    pub delta: f64,
    pub would_glide: bool,
    pub blocked_by_safe: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiffReport {
    pub source_id: String,
    pub target_id: String,
    pub entries: Vec<SnapshotDiffEntry>,
    pub changed_count: usize,
    pub safe_blocked_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeAuditMetrics {
    pub total_recalls_triggered: u64,
    pub total_retargets: u64,
    pub total_queued: u64,
    pub total_completed_transitions: u64,
    pub total_cancelled_transitions: u64,
    pub total_frames_advanced: u64,
    pub active_parameter_count: usize,
    pub snapshot_count: usize,
}

pub fn validate_config(config: &CrossfadeConfig) -> Result<(), SnapshotCrossfadeError> {
    if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
        return Err(SnapshotCrossfadeError::InvalidSampleRate(format!(
            "{}",
            config.sample_rate_hz
        )));
    }
    if !config.min_duration_ms.is_finite() || config.min_duration_ms < 0.0 {
        return Err(SnapshotCrossfadeError::InvalidDuration(format!(
            "最小时长非法：{}",
            config.min_duration_ms
        )));
    }
    if !config.max_duration_ms.is_finite() || config.max_duration_ms < config.min_duration_ms {
        return Err(SnapshotCrossfadeError::InvalidDuration(format!(
            "最大时长非法：{}",
            config.max_duration_ms
        )));
    }
    if !config.default_duration_ms.is_finite()
        || config.default_duration_ms < config.min_duration_ms
        || config.default_duration_ms > config.max_duration_ms
    {
        return Err(SnapshotCrossfadeError::InvalidDuration(format!(
            "默认时长超出允许区间：{}",
            config.default_duration_ms
        )));
    }
    validate_curve_shape(config.default_curve)?;
    if !config.discrete_switch_threshold.is_finite()
        || config.discrete_switch_threshold < 0.0
        || config.discrete_switch_threshold > 1.0
    {
        return Err(SnapshotCrossfadeError::InvalidConfig(
            "离散参数切换阈值必须位于 0.0 到 1.0 之间".to_string(),
        ));
    }
    if !config.snap_epsilon.is_finite() || config.snap_epsilon < 0.0 {
        return Err(SnapshotCrossfadeError::InvalidConfig(
            "吸附误差阈值必须为非负有限数".to_string(),
        ));
    }
    if config.max_snapshots == 0 || config.max_parameters == 0 {
        return Err(SnapshotCrossfadeError::InvalidConfig(
            "快照与参数容量上限必须大于零".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_curve_shape(curve: GlideCurveShape) -> Result<(), SnapshotCrossfadeError> {
    if let GlideCurveShape::CustomBezier { x1, y1, x2, y2 } = curve {
        if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
            return Err(SnapshotCrossfadeError::InvalidCurveParameter(
                "贝塞尔控制点必须为有限数值".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
            return Err(SnapshotCrossfadeError::InvalidCurveParameter(
                "贝塞尔控制点横坐标必须位于 0.0 到 1.0 之间".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> Result<u64, SnapshotCrossfadeError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(SnapshotCrossfadeError::InvalidSampleRate(format!(
            "{sample_rate_hz}"
        )));
    }
    if !ms.is_finite() || ms < 0.0 {
        return Err(SnapshotCrossfadeError::InvalidDuration(format!("{ms}")));
    }
    let samples = (ms * sample_rate_hz) / 1000.0;
    if !samples.is_finite() || samples > u64::MAX as f64 {
        return Err(SnapshotCrossfadeError::InvalidDuration(
            "换算后的采样点数量溢出".to_string(),
        ));
    }
    Ok(samples.round() as u64)
}

pub fn equal_power_gains(t: f64) -> Result<EqualPowerGains, SnapshotCrossfadeError> {
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(SnapshotCrossfadeError::InvalidProgress(format!("{t}")));
    }
    let angle = t * FRAC_PI_2;
    let fade_out_gain = angle.cos();
    let fade_in_gain = angle.sin();
    let power_sum = fade_out_gain * fade_out_gain + fade_in_gain * fade_in_gain;
    Ok(EqualPowerGains {
        fade_out_gain,
        fade_in_gain,
        power_sum,
    })
}

fn cubic_bezier_sample(p1: f64, p2: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

pub fn evaluate_cubic_bezier(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    t: f64,
) -> Result<f64, SnapshotCrossfadeError> {
    validate_curve_shape(GlideCurveShape::CustomBezier { x1, y1, x2, y2 })?;
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(SnapshotCrossfadeError::InvalidProgress(format!("{t}")));
    }
    if t == 0.0 {
        return Ok(0.0);
    }
    if t == 1.0 {
        return Ok(1.0);
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    let mut mid = t;
    for _ in 0..48 {
        mid = 0.5 * (low + high);
        let x = cubic_bezier_sample(x1, x2, mid);
        if (x - t).abs() <= 1e-9 {
            break;
        }
        if x < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    let y = cubic_bezier_sample(y1, y2, mid);
    if !y.is_finite() {
        return Err(SnapshotCrossfadeError::NonFiniteValue(
            "贝塞尔曲线求值结果非有限".to_string(),
        ));
    }
    Ok(y.clamp(0.0, 1.0))
}

pub fn evaluate_curve_shape(curve: GlideCurveShape, t: f64) -> Result<f64, SnapshotCrossfadeError> {
    validate_curve_shape(curve)?;
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(SnapshotCrossfadeError::InvalidProgress(format!("{t}")));
    }
    let eased = match curve {
        GlideCurveShape::Linear => t,
        GlideCurveShape::EqualPower => (t * FRAC_PI_2).sin(),
        GlideCurveShape::SCurveSmoothstep => t * t * (3.0 - 2.0 * t),
        GlideCurveShape::SCurveSmootherstep => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
        GlideCurveShape::ExponentialIn => t * t * t,
        GlideCurveShape::ExponentialOut => {
            let inv = 1.0 - t;
            1.0 - inv * inv * inv
        }
        GlideCurveShape::Logarithmic => (1.0 + 9.0 * t).ln() / 10.0_f64.ln(),
        GlideCurveShape::StepAtStart => {
            if t > 0.0 {
                1.0
            } else {
                0.0
            }
        }
        GlideCurveShape::StepAtEnd => {
            if t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        GlideCurveShape::StepAtMidpoint => {
            if t >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
        GlideCurveShape::CustomBezier { x1, y1, x2, y2 } => {
            evaluate_cubic_bezier(x1, y1, x2, y2, t)?
        }
    };
    if !eased.is_finite() {
        return Err(SnapshotCrossfadeError::NonFiniteValue(
            "过渡曲线求值结果非有限".to_string(),
        ));
    }
    Ok(eased.clamp(0.0, 1.0))
}

#[allow(clippy::too_many_arguments)]
pub fn interpolate_domain_value(
    domain: ParameterDomain,
    start: f64,
    target: f64,
    eased_t: f64,
    discrete_threshold: f64,
    min_value: f64,
    max_value: f64,
    step_size: Option<f64>,
) -> Result<f64, SnapshotCrossfadeError> {
    if !start.is_finite() || !target.is_finite() || !eased_t.is_finite() {
        return Err(SnapshotCrossfadeError::NonFiniteValue(
            "参数插值输入包含非有限数".to_string(),
        ));
    }
    if !(0.0..=1.0).contains(&eased_t) {
        return Err(SnapshotCrossfadeError::InvalidProgress(format!(
            "{eased_t}"
        )));
    }
    if !min_value.is_finite() || !max_value.is_finite() || max_value < min_value {
        return Err(SnapshotCrossfadeError::InvalidParameterRange(
            "插值区间边界非法".to_string(),
        ));
    }
    let raw = match domain {
        ParameterDomain::Linear | ParameterDomain::PanBalance => start + (target - start) * eased_t,
        ParameterDomain::Decibel => {
            let start_lin = 10.0_f64.powf(start / 20.0);
            let target_lin = 10.0_f64.powf(target / 20.0);
            let mixed_lin = start_lin + (target_lin - start_lin) * eased_t;
            if mixed_lin <= 1e-12 {
                min_value
            } else {
                20.0 * mixed_lin.log10()
            }
        }
        ParameterDomain::FrequencyLog => {
            let s = start.max(MIN_LOG_FREQ_HZ);
            let e = target.max(MIN_LOG_FREQ_HZ);
            let log_val = s.ln() + (e.ln() - s.ln()) * eased_t;
            log_val.exp()
        }
        ParameterDomain::DiscreteSwitch | ParameterDomain::BooleanToggle => {
            if eased_t >= discrete_threshold {
                target
            } else {
                start
            }
        }
    };
    if !raw.is_finite() {
        return Err(SnapshotCrossfadeError::NonFiniteValue(
            "参数插值输出非有限".to_string(),
        ));
    }
    let quantized = if let Some(step) = step_size {
        if step.is_finite() && step > 0.0 {
            let steps = ((raw - min_value) / step).round();
            min_value + steps * step
        } else {
            raw
        }
    } else {
        raw
    };
    Ok(quantized.clamp(min_value, max_value))
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub struct SnapshotRecallCrossfadeEngine {
    config: CrossfadeConfig,
    parameters: BTreeMap<String, ParameterDescriptor>,
    current_values: BTreeMap<String, f64>,
    snapshots: BTreeMap<String, MixerSnapshot>,
    active_snapshot_id: Option<String>,
    active_transition: Option<RecallTransitionState>,
    recall_queue: VecDeque<QueuedRecallRequest>,
    total_recalls_triggered: u64,
    total_retargets: u64,
    total_queued: u64,
    total_completed_transitions: u64,
    total_cancelled_transitions: u64,
    total_frames_advanced: u64,
}

impl SnapshotRecallCrossfadeEngine {
    pub fn new(config: CrossfadeConfig) -> Result<Self, SnapshotCrossfadeError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            parameters: BTreeMap::new(),
            current_values: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            active_snapshot_id: None,
            active_transition: None,
            recall_queue: VecDeque::new(),
            total_recalls_triggered: 0,
            total_retargets: 0,
            total_queued: 0,
            total_completed_transitions: 0,
            total_cancelled_transitions: 0,
            total_frames_advanced: 0,
        })
    }

    pub fn config(&self) -> &CrossfadeConfig {
        &self.config
    }

    pub fn register_parameter(
        &mut self,
        descriptor: ParameterDescriptor,
    ) -> Result<(), SnapshotCrossfadeError> {
        if descriptor.id.trim().is_empty() {
            return Err(SnapshotCrossfadeError::EmptyParameterId);
        }
        if !self.parameters.contains_key(&descriptor.id)
            && self.parameters.len() >= self.config.max_parameters
        {
            return Err(SnapshotCrossfadeError::CapacityExceeded {
                kind: "混音参数",
                max: self.config.max_parameters,
            });
        }
        if !descriptor.min_value.is_finite()
            || !descriptor.max_value.is_finite()
            || !descriptor.default_value.is_finite()
            || descriptor.max_value < descriptor.min_value
        {
            return Err(SnapshotCrossfadeError::InvalidParameterRange(
                descriptor.id.clone(),
            ));
        }
        if descriptor.default_value < descriptor.min_value
            || descriptor.default_value > descriptor.max_value
        {
            return Err(SnapshotCrossfadeError::InvalidParameterRange(format!(
                "参数默认值越界：{}",
                descriptor.id
            )));
        }
        if let Some(step) = descriptor.step_size
            && (!step.is_finite() || step <= 0.0)
        {
            return Err(SnapshotCrossfadeError::InvalidParameterRange(format!(
                "参数步进非法：{}",
                descriptor.id
            )));
        }
        if let Some(curve) = descriptor.policy.per_param_curve {
            validate_curve_shape(curve)?;
        }
        if let Some(ms) = descriptor.policy.per_param_duration_ms
            && (!ms.is_finite()
                || ms < self.config.min_duration_ms
                || ms > self.config.max_duration_ms)
        {
            return Err(SnapshotCrossfadeError::InvalidDuration(format!(
                "参数专属过渡时长非法：{}",
                descriptor.id
            )));
        }
        if !descriptor.policy.lag_offset_ms.is_finite() || descriptor.policy.lag_offset_ms < 0.0 {
            return Err(SnapshotCrossfadeError::InvalidDuration(format!(
                "参数延迟偏移非法：{}",
                descriptor.id
            )));
        }
        let id = descriptor.id.clone();
        let default_val = descriptor.default_value;
        self.parameters.insert(id.clone(), descriptor);
        self.current_values.entry(id).or_insert(default_val);
        Ok(())
    }

    pub fn set_recall_safe(
        &mut self,
        param_id: &str,
        safe: bool,
    ) -> Result<(), SnapshotCrossfadeError> {
        let desc = self
            .parameters
            .get_mut(param_id)
            .ok_or_else(|| SnapshotCrossfadeError::ParameterNotFound(param_id.to_string()))?;
        desc.policy.recall_safe = safe;
        Ok(())
    }

    pub fn set_parameter_value_immediate(
        &mut self,
        param_id: &str,
        value: f64,
    ) -> Result<(), SnapshotCrossfadeError> {
        let desc = self
            .parameters
            .get(param_id)
            .ok_or_else(|| SnapshotCrossfadeError::ParameterNotFound(param_id.to_string()))?;
        if !value.is_finite() {
            return Err(SnapshotCrossfadeError::NonFiniteValue(param_id.to_string()));
        }
        let clamped = value.clamp(desc.min_value, desc.max_value);
        self.current_values.insert(param_id.to_string(), clamped);
        Ok(())
    }

    pub fn current_values(&self) -> &BTreeMap<String, f64> {
        &self.current_values
    }

    pub fn current_value(&self, param_id: &str) -> Result<f64, SnapshotCrossfadeError> {
        self.current_values
            .get(param_id)
            .copied()
            .ok_or_else(|| SnapshotCrossfadeError::ParameterNotFound(param_id.to_string()))
    }

    pub fn store_snapshot(
        &mut self,
        snapshot: MixerSnapshot,
    ) -> Result<(), SnapshotCrossfadeError> {
        if snapshot.id.trim().is_empty() {
            return Err(SnapshotCrossfadeError::EmptySnapshotId);
        }
        if self.snapshots.contains_key(&snapshot.id) {
            return Err(SnapshotCrossfadeError::DuplicateSnapshotId(snapshot.id));
        }
        if self.snapshots.len() >= self.config.max_snapshots {
            return Err(SnapshotCrossfadeError::CapacityExceeded {
                kind: "混音快照",
                max: self.config.max_snapshots,
            });
        }
        if let Some(curve) = snapshot.default_curve {
            validate_curve_shape(curve)?;
        }
        if let Some(ms) = snapshot.default_glide_ms
            && (!ms.is_finite()
                || ms < self.config.min_duration_ms
                || ms > self.config.max_duration_ms)
        {
            return Err(SnapshotCrossfadeError::InvalidDuration(format!(
                "快照默认过渡时长非法：{}",
                snapshot.id
            )));
        }
        for (param_id, val) in &snapshot.values {
            let desc = self
                .parameters
                .get(param_id)
                .ok_or_else(|| SnapshotCrossfadeError::ParameterNotFound(param_id.clone()))?;
            if !val.is_finite() {
                return Err(SnapshotCrossfadeError::NonFiniteValue(param_id.clone()));
            }
            if *val < desc.min_value || *val > desc.max_value {
                return Err(SnapshotCrossfadeError::InvalidParameterRange(format!(
                    "快照 {} 中的参数 {} 取值越界",
                    snapshot.id, param_id
                )));
            }
        }
        self.snapshots.insert(snapshot.id.clone(), snapshot);
        Ok(())
    }

    pub fn capture_snapshot(
        &mut self,
        id: String,
        name: String,
        tags: BTreeSet<String>,
    ) -> Result<MixerSnapshot, SnapshotCrossfadeError> {
        let snapshot = MixerSnapshot {
            id,
            name,
            values: self.current_values.clone(),
            tags,
            default_glide_ms: None,
            default_curve: None,
        };
        self.store_snapshot(snapshot.clone())?;
        Ok(snapshot)
    }

    pub fn remove_snapshot(&mut self, id: &str) -> Result<(), SnapshotCrossfadeError> {
        if self.snapshots.remove(id).is_none() {
            return Err(SnapshotCrossfadeError::SnapshotNotFound(id.to_string()));
        }
        if self.active_snapshot_id.as_deref() == Some(id) {
            self.active_snapshot_id = None;
        }
        Ok(())
    }

    pub fn diff_snapshots(
        &self,
        source_id: &str,
        target_id: &str,
    ) -> Result<SnapshotDiffReport, SnapshotCrossfadeError> {
        let source = self
            .snapshots
            .get(source_id)
            .ok_or_else(|| SnapshotCrossfadeError::SnapshotNotFound(source_id.to_string()))?;
        let target = self
            .snapshots
            .get(target_id)
            .ok_or_else(|| SnapshotCrossfadeError::SnapshotNotFound(target_id.to_string()))?;

        let mut all_keys = BTreeSet::new();
        for key in source.values.keys() {
            all_keys.insert(key.clone());
        }
        for key in target.values.keys() {
            all_keys.insert(key.clone());
        }

        let mut entries = Vec::new();
        let mut changed_count = 0_usize;
        let mut safe_blocked_count = 0_usize;

        for key in all_keys {
            let desc = self
                .parameters
                .get(&key)
                .ok_or_else(|| SnapshotCrossfadeError::ParameterNotFound(key.clone()))?;
            let from_value = source
                .values
                .get(&key)
                .copied()
                .unwrap_or(desc.default_value);
            let to_value = target
                .values
                .get(&key)
                .copied()
                .unwrap_or(desc.default_value);
            let delta = to_value - from_value;
            let changed = delta.abs() > self.config.snap_epsilon;
            let blocked_by_safe =
                changed && self.config.preserve_recall_safe && desc.policy.recall_safe;
            let would_glide = changed && !blocked_by_safe && !desc.policy.bypass_glide;
            if changed {
                changed_count += 1;
            }
            if blocked_by_safe {
                safe_blocked_count += 1;
            }
            entries.push(SnapshotDiffEntry {
                param_id: key,
                from_value,
                to_value,
                delta,
                would_glide,
                blocked_by_safe,
            });
        }

        Ok(SnapshotDiffReport {
            source_id: source_id.to_string(),
            target_id: target_id.to_string(),
            entries,
            changed_count,
            safe_blocked_count,
        })
    }

    fn is_in_scope(desc: &ParameterDescriptor, scope: &SnapshotScopeMode) -> bool {
        match scope {
            SnapshotScopeMode::AllParameters => true,
            SnapshotScopeMode::OnlyGroups(groups) => groups.contains(&desc.group),
            SnapshotScopeMode::OnlyParameters(params) => params.contains(&desc.id),
            SnapshotScopeMode::ExcludeParameters(excluded) => !excluded.contains(&desc.id),
        }
    }

    pub fn trigger_recall(
        &mut self,
        snapshot_id: &str,
        duration_ms_override: Option<f64>,
        curve_override: Option<GlideCurveShape>,
        scope_override: Option<SnapshotScopeMode>,
    ) -> Result<SnapshotRecallReport, SnapshotCrossfadeError> {
        let snapshot = self
            .snapshots
            .get(snapshot_id)
            .ok_or_else(|| SnapshotCrossfadeError::SnapshotNotFound(snapshot_id.to_string()))?
            .clone();

        if let Some(ms) = duration_ms_override
            && (!ms.is_finite()
                || ms < self.config.min_duration_ms
                || ms > self.config.max_duration_ms)
        {
            return Err(SnapshotCrossfadeError::InvalidDuration(format!("{ms}")));
        }
        if let Some(curve) = curve_override {
            validate_curve_shape(curve)?;
        }

        let has_active = self.active_transition.as_ref().is_some_and(|tr| {
            matches!(
                tr.phase,
                TransitionPhase::PendingDelay | TransitionPhase::Gliding
            )
        });

        let mut retargeted_from_active = false;
        if has_active {
            match self.config.retarget_policy {
                RetargetPolicy::IgnoreWhileActive => {
                    return Ok(SnapshotRecallReport {
                        target_snapshot_id: snapshot_id.to_string(),
                        started_glides: 0,
                        skipped_safe: 0,
                        skipped_unchanged: 0,
                        effective_duration_samples: 0,
                        retargeted_from_active: false,
                        queued: false,
                    });
                }
                RetargetPolicy::QueueAfterCurrent => {
                    if self.recall_queue.len() >= self.config.max_queue_depth {
                        return Err(SnapshotCrossfadeError::CapacityExceeded {
                            kind: "召回队列",
                            max: self.config.max_queue_depth,
                        });
                    }
                    self.recall_queue.push_back(QueuedRecallRequest {
                        snapshot_id: snapshot_id.to_string(),
                        duration_ms: duration_ms_override,
                        curve: curve_override,
                        scope_override,
                    });
                    self.total_queued += 1;
                    return Ok(SnapshotRecallReport {
                        target_snapshot_id: snapshot_id.to_string(),
                        started_glides: 0,
                        skipped_safe: 0,
                        skipped_unchanged: 0,
                        effective_duration_samples: 0,
                        retargeted_from_active: false,
                        queued: true,
                    });
                }
                RetargetPolicy::SnapAndRestart => {
                    self.cancel_active(true)?;
                    retargeted_from_active = true;
                    self.total_retargets += 1;
                }
                RetargetPolicy::CrossfadeFromCurrent => {
                    retargeted_from_active = true;
                    self.total_retargets += 1;
                }
            }
        }

        let scope = scope_override.unwrap_or(SnapshotScopeMode::AllParameters);
        let base_duration_ms = duration_ms_override
            .or(snapshot.default_glide_ms)
            .unwrap_or(self.config.default_duration_ms);
        let base_curve = curve_override
            .or(snapshot.default_curve)
            .unwrap_or(self.config.default_curve);

        let mut active_glides = BTreeMap::new();
        let mut skipped_safe_params = BTreeSet::new();
        let mut skipped_unchanged_params = BTreeSet::new();
        let mut max_total_samples = 0_u64;

        for (param_id, target_val) in &snapshot.values {
            let desc = self
                .parameters
                .get(param_id)
                .ok_or_else(|| SnapshotCrossfadeError::ParameterNotFound(param_id.clone()))?;
            if !Self::is_in_scope(desc, &scope) {
                continue;
            }
            if self.config.preserve_recall_safe && desc.policy.recall_safe {
                skipped_safe_params.insert(param_id.clone());
                continue;
            }
            let start_val = self
                .current_values
                .get(param_id)
                .copied()
                .unwrap_or(desc.default_value);
            if (*target_val - start_val).abs() <= self.config.snap_epsilon {
                skipped_unchanged_params.insert(param_id.clone());
                continue;
            }
            let param_duration_ms = if desc.policy.bypass_glide {
                0.0
            } else {
                desc.policy
                    .per_param_duration_ms
                    .unwrap_or(base_duration_ms)
            };
            let param_curve = desc.policy.per_param_curve.unwrap_or(base_curve);
            let delay_samples =
                ms_to_samples(desc.policy.lag_offset_ms, self.config.sample_rate_hz)?;
            let duration_samples = ms_to_samples(param_duration_ms, self.config.sample_rate_hz)?;

            if duration_samples == 0 && delay_samples == 0 {
                self.current_values.insert(param_id.clone(), *target_val);
                active_glides.insert(
                    param_id.clone(),
                    ActiveParameterGlide {
                        param_id: param_id.clone(),
                        domain: desc.domain,
                        curve: param_curve,
                        start_value: start_val,
                        target_value: *target_val,
                        current_value: *target_val,
                        start_delay_samples: 0,
                        duration_samples: 0,
                        elapsed_samples: 0,
                        min_value: desc.min_value,
                        max_value: desc.max_value,
                        step_size: desc.step_size,
                        is_completed: true,
                    },
                );
            } else {
                let finish = delay_samples.saturating_add(duration_samples);
                if finish > max_total_samples {
                    max_total_samples = finish;
                }
                active_glides.insert(
                    param_id.clone(),
                    ActiveParameterGlide {
                        param_id: param_id.clone(),
                        domain: desc.domain,
                        curve: param_curve,
                        start_value: start_val,
                        target_value: *target_val,
                        current_value: start_val,
                        start_delay_samples: delay_samples,
                        duration_samples,
                        elapsed_samples: 0,
                        min_value: desc.min_value,
                        max_value: desc.max_value,
                        step_size: desc.step_size,
                        is_completed: false,
                    },
                );
            }
        }

        let started_glides = active_glides.len();
        let skipped_safe = skipped_safe_params.len();
        let skipped_unchanged = skipped_unchanged_params.len();
        let any_incomplete = active_glides.values().any(|g| !g.is_completed);
        let phase = if !any_incomplete {
            self.total_completed_transitions += 1;
            self.active_snapshot_id = Some(snapshot_id.to_string());
            TransitionPhase::Completed
        } else if active_glides
            .values()
            .all(|g| g.is_completed || g.start_delay_samples > 0)
        {
            TransitionPhase::PendingDelay
        } else {
            TransitionPhase::Gliding
        };

        let transition = RecallTransitionState {
            source_snapshot_id: self.active_snapshot_id.clone(),
            target_snapshot_id: snapshot_id.to_string(),
            phase,
            elapsed_samples: 0,
            total_samples: max_total_samples,
            normalized_progress: if max_total_samples == 0 { 1.0 } else { 0.0 },
            active_glides,
            skipped_safe_params,
            skipped_unchanged_params,
        };
        self.active_transition = Some(transition);
        self.total_recalls_triggered += 1;

        Ok(SnapshotRecallReport {
            target_snapshot_id: snapshot_id.to_string(),
            started_glides,
            skipped_safe,
            skipped_unchanged,
            effective_duration_samples: max_total_samples,
            retargeted_from_active,
            queued: false,
        })
    }

    pub fn advance_frames(
        &mut self,
        frames: u64,
    ) -> Result<AdvanceBlockSummary, SnapshotCrossfadeError> {
        let discrete_threshold = self.config.discrete_switch_threshold;
        let mut completed_params = 0_usize;
        let mut still_gliding_params = 0_usize;
        let mut finished_now = false;
        let mut phase_after = TransitionPhase::Idle;

        if let Some(tr) = self.active_transition.as_mut() {
            if matches!(
                tr.phase,
                TransitionPhase::PendingDelay | TransitionPhase::Gliding
            ) {
                tr.elapsed_samples = tr.elapsed_samples.saturating_add(frames);
                self.total_frames_advanced = self.total_frames_advanced.saturating_add(frames);
                let mut any_gliding = false;
                let mut all_done = true;

                for (param_id, glide) in &mut tr.active_glides {
                    if glide.is_completed {
                        completed_params += 1;
                        continue;
                    }
                    glide.elapsed_samples = tr.elapsed_samples;
                    if glide.elapsed_samples < glide.start_delay_samples {
                        all_done = false;
                        still_gliding_params += 1;
                        continue;
                    }
                    any_gliding = true;
                    let active_elapsed = glide
                        .elapsed_samples
                        .saturating_sub(glide.start_delay_samples);
                    if glide.duration_samples == 0 || active_elapsed >= glide.duration_samples {
                        glide.current_value = glide.target_value;
                        glide.is_completed = true;
                        completed_params += 1;
                        self.current_values
                            .insert(param_id.clone(), glide.target_value);
                    } else {
                        let t = (active_elapsed as f64) / (glide.duration_samples as f64);
                        let eased = evaluate_curve_shape(glide.curve, t.clamp(0.0, 1.0))?;
                        let val = interpolate_domain_value(
                            glide.domain,
                            glide.start_value,
                            glide.target_value,
                            eased,
                            discrete_threshold,
                            glide.min_value,
                            glide.max_value,
                            glide.step_size,
                        )?;
                        glide.current_value = val;
                        self.current_values.insert(param_id.clone(), val);
                        all_done = false;
                        still_gliding_params += 1;
                    }
                }

                if tr.total_samples == 0 {
                    tr.normalized_progress = 1.0;
                } else {
                    tr.normalized_progress =
                        ((tr.elapsed_samples as f64) / (tr.total_samples as f64)).clamp(0.0, 1.0);
                }

                if all_done {
                    tr.phase = TransitionPhase::Completed;
                    self.active_snapshot_id = Some(tr.target_snapshot_id.clone());
                    self.total_completed_transitions += 1;
                    finished_now = true;
                } else if any_gliding {
                    tr.phase = TransitionPhase::Gliding;
                } else {
                    tr.phase = TransitionPhase::PendingDelay;
                }
            }
            phase_after = tr.phase;
        }

        let mut dequeued_next = None;
        if finished_now && let Some(next_req) = self.recall_queue.pop_front() {
            dequeued_next = Some(next_req.snapshot_id.clone());
            self.trigger_recall(
                &next_req.snapshot_id,
                next_req.duration_ms,
                next_req.curve,
                next_req.scope_override,
            )?;
            if let Some(tr) = &self.active_transition {
                phase_after = tr.phase;
            }
        }

        Ok(AdvanceBlockSummary {
            frames_processed: frames,
            completed_params,
            still_gliding_params,
            phase_after,
            dequeued_next,
        })
    }

    pub fn seek_normalized(
        &mut self,
        progress: f64,
    ) -> Result<AdvanceBlockSummary, SnapshotCrossfadeError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SnapshotCrossfadeError::InvalidProgress(format!(
                "{progress}"
            )));
        }
        let target_sample = match &self.active_transition {
            Some(tr) => (tr.total_samples as f64 * progress).round() as u64,
            None => 0,
        };
        if let Some(tr) = self.active_transition.as_mut() {
            tr.elapsed_samples = 0;
            for glide in tr.active_glides.values_mut() {
                glide.is_completed = false;
                glide.elapsed_samples = 0;
                glide.current_value = glide.start_value;
            }
            if tr.phase == TransitionPhase::Completed {
                tr.phase = TransitionPhase::Gliding;
            }
        }
        self.advance_frames(target_sample)
    }

    pub fn cancel_active(&mut self, snap_to_target: bool) -> Result<bool, SnapshotCrossfadeError> {
        let Some(tr) = self.active_transition.as_mut() else {
            return Ok(false);
        };
        if !matches!(
            tr.phase,
            TransitionPhase::PendingDelay | TransitionPhase::Gliding
        ) {
            return Ok(false);
        }
        if snap_to_target {
            for (param_id, glide) in &mut tr.active_glides {
                glide.current_value = glide.target_value;
                glide.is_completed = true;
                self.current_values
                    .insert(param_id.clone(), glide.target_value);
            }
            self.active_snapshot_id = Some(tr.target_snapshot_id.clone());
        }
        tr.phase = TransitionPhase::Cancelled;
        self.total_cancelled_transitions += 1;
        Ok(true)
    }

    pub fn clear_queue(&mut self) {
        self.recall_queue.clear();
    }

    pub fn queue_len(&self) -> usize {
        self.recall_queue.len()
    }

    pub fn active_transition(&self) -> Option<&RecallTransitionState> {
        self.active_transition.as_ref()
    }

    pub fn audit_metrics(&self) -> CrossfadeAuditMetrics {
        let active_parameter_count = self
            .active_transition
            .as_ref()
            .filter(|tr| {
                matches!(
                    tr.phase,
                    TransitionPhase::PendingDelay | TransitionPhase::Gliding
                )
            })
            .map(|tr| {
                tr.active_glides
                    .values()
                    .filter(|g| !g.is_completed)
                    .count()
            })
            .unwrap_or(0);
        CrossfadeAuditMetrics {
            total_recalls_triggered: self.total_recalls_triggered,
            total_retargets: self.total_retargets,
            total_queued: self.total_queued,
            total_completed_transitions: self.total_completed_transitions,
            total_cancelled_transitions: self.total_cancelled_transitions,
            total_frames_advanced: self.total_frames_advanced,
            active_parameter_count,
            snapshot_count: self.snapshots.len(),
        }
    }

    pub fn export_state_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (id, val) in &self.current_values {
            fnv1a_update(&mut hash, id.as_bytes());
            fnv1a_update(&mut hash, &val.to_bits().to_le_bytes());
        }
        for snap_id in self.snapshots.keys() {
            fnv1a_update(&mut hash, snap_id.as_bytes());
        }
        hash
    }
}

#[cfg(test)]
mod tests;
